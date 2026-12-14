//! Repository status: branch, upstream tracking and unfinished operations.

use std::fs;
use std::path::Path;

use crate::discover::Repo;
use crate::git;
use crate::style::{Style, Tone};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Head {
    Branch(String),
    /// Detached HEAD at this (short) commit.
    Detached(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BranchInfo {
    pub head: Head,
    pub upstream: Option<String>,
    /// `None` with an upstream set means the upstream branch no longer exists.
    pub ahead_behind: Option<(u32, u32)>,
    /// Changed, staged or untracked files.
    pub changes: usize,
}

/// An unfinished operation, read from the repository's git folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Operation {
    /// Rebase, with the branch being rebased if known.
    Rebase(Option<String>),
    Am,
    Merge,
    CherryPick,
    Revert,
    Bisect,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepoStatus {
    pub branch: BranchInfo,
    pub operations: Vec<Operation>,
}

/// Parses `git status --porcelain=v2 --branch`.
pub fn parse_porcelain_v2(output: &str) -> BranchInfo {
    let mut info = BranchInfo {
        head: Head::Detached(String::new()),
        upstream: None,
        ahead_behind: None,
        changes: 0,
    };
    let mut oid = String::new();
    let mut branch = None;
    for line in output.lines() {
        if let Some(header) = line.strip_prefix("# ") {
            let (key, value) = header.split_once(' ').unwrap_or((header, ""));
            match key {
                "branch.oid" => oid = value.to_string(),
                "branch.head" if value != "(detached)" => branch = Some(value.to_string()),
                "branch.upstream" => info.upstream = Some(value.to_string()),
                "branch.ab" => info.ahead_behind = parse_ahead_behind(value),
                _ => {}
            }
        } else if !line.is_empty() {
            info.changes += 1;
        }
    }
    info.head = match branch {
        Some(b) => Head::Branch(b),
        None => Head::Detached(oid.chars().take(7).collect()),
    };
    info
}

fn parse_ahead_behind(value: &str) -> Option<(u32, u32)> {
    let (ahead, behind) = value.split_once(' ')?;
    Some((
        ahead.strip_prefix('+')?.parse().ok()?,
        behind.strip_prefix('-')?.parse().ok()?,
    ))
}

/// Detects unfinished operations from the files git leaves in its folder.
pub fn detect_operations(git_dir: &Path) -> Vec<Operation> {
    let mut ops = Vec::new();
    let exists = |name: &str| git_dir.join(name).exists();
    let head_name = |dir: &str| {
        fs::read_to_string(git_dir.join(dir).join("head-name"))
            .ok()
            .map(|s| s.trim().trim_start_matches("refs/heads/").to_string())
            .filter(|s| !s.is_empty() && s != "detached HEAD")
    };
    if exists("rebase-merge") {
        ops.push(Operation::Rebase(head_name("rebase-merge")));
    } else if exists("rebase-apply/applying") {
        ops.push(Operation::Am);
    } else if exists("rebase-apply") {
        ops.push(Operation::Rebase(head_name("rebase-apply")));
    }
    if exists("MERGE_HEAD") {
        ops.push(Operation::Merge);
    }
    if exists("CHERRY_PICK_HEAD") {
        ops.push(Operation::CherryPick);
    }
    if exists("REVERT_HEAD") {
        ops.push(Operation::Revert);
    }
    if exists("BISECT_LOG") {
        ops.push(Operation::Bisect);
    }
    ops
}

/// Reads the status of one repository.
pub fn collect(repo: &Repo) -> Result<RepoStatus, String> {
    let args = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    let status = run(
        repo,
        &args(&[
            "--no-optional-locks",
            "status",
            "--porcelain=v2",
            "--branch",
        ]),
    )?;
    let git_dir = run(repo, &args(&["rev-parse", "--absolute-git-dir"]))?;
    Ok(RepoStatus {
        branch: parse_porcelain_v2(&status),
        operations: detect_operations(Path::new(git_dir.trim())),
    })
}

fn run(repo: &Repo, args: &[String]) -> Result<String, String> {
    let out = git::capture(&repo.path, args).map_err(|e| format!("cannot run git: {e}"))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(err.lines().next().unwrap_or("git failed").to_string());
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Describes how the branch relates to its upstream.
pub fn describe_tracking(info: &BranchInfo) -> (String, Tone) {
    let Some(upstream) = &info.upstream else {
        let tone = if matches!(info.head, Head::Detached(_)) {
            Tone::Dim
        } else {
            Tone::Warn
        };
        return ("no upstream".into(), tone);
    };
    match info.ahead_behind {
        None => (format!("upstream {upstream} is gone"), Tone::Bad),
        Some((0, 0)) => (format!("up to date with {upstream}"), Tone::Good),
        Some((a, 0)) => (format!("{a} ahead of {upstream}"), Tone::Warn),
        Some((0, b)) => (format!("{b} behind {upstream}"), Tone::Warn),
        Some((a, b)) => (format!("{a} ahead, {b} behind {upstream}"), Tone::Bad),
    }
}

pub fn describe_operation(op: &Operation) -> &'static str {
    match op {
        Operation::Rebase(_) => "REBASING",
        Operation::Am => "APPLYING PATCHES",
        Operation::Merge => "MERGING",
        Operation::CherryPick => "CHERRY-PICKING",
        Operation::Revert => "REVERTING",
        Operation::Bisect => "BISECTING",
    }
}

fn describe_head(status: &RepoStatus) -> String {
    let rebased = status.operations.iter().find_map(|op| match op {
        Operation::Rebase(Some(b)) => Some(b.clone()),
        _ => None,
    });
    match (&status.branch.head, rebased) {
        (Head::Branch(b), _) => b.clone(),
        (Head::Detached(_), Some(b)) => b,
        (Head::Detached(oid), None) if oid.is_empty() => "(detached)".into(),
        (Head::Detached(oid), None) => format!("(detached at {oid})"),
    }
}

/// Formats the status table, one line per repository.
pub fn format_table(rows: &[(Repo, Result<RepoStatus, String>)], style: &Style) -> String {
    let name_width = rows
        .iter()
        .map(|(r, _)| r.name.chars().count())
        .max()
        .unwrap_or(0);
    let heads: Vec<String> = rows
        .iter()
        .map(|(_, s)| s.as_ref().map(describe_head).unwrap_or_default())
        .collect();
    let head_width = heads.iter().map(|h| h.chars().count()).max().unwrap_or(0);

    let mut out = String::new();
    for ((repo, status), head) in rows.iter().zip(&heads) {
        let mut line = format!(
            "{}  ",
            style.paint(Tone::Bold, &pad(&repo.name, name_width))
        );
        match status {
            Err(err) => line += &style.paint(Tone::Bad, &format!("error: {err}")),
            Ok(status) => {
                line += &style.paint(Tone::Accent, &pad(head, head_width));
                let (tracking, tone) = describe_tracking(&status.branch);
                line += "  ";
                line += &style.paint(tone, &tracking);
                if status.branch.changes > 0 {
                    let n = status.branch.changes;
                    let text = format!("{n} uncommitted change{}", if n == 1 { "" } else { "s" });
                    line += &format!("  {}", style.paint(Tone::Warn, &text));
                }
                for op in &status.operations {
                    line += &format!("  {}", style.paint(Tone::Alert, describe_operation(op)));
                }
            }
        }
        out += line.trim_end();
        out.push('\n');
    }
    out
}

fn pad(s: &str, width: usize) -> String {
    format!("{s:<width$}")
}
