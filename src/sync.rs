//! `gitmux sync pull` and `gitmux sync push`.
//!
//! Each runs in three stages: gather facts about every repository (fetching
//! first), plan a step for each one, then, after confirmation where the step
//! can lose work, carry the steps out. Planning is pure so it can be tested
//! without git.

use std::io::{BufRead, IsTerminal, Write};
use std::path::Path;

use crate::cli::{Source, SyncCommand, SyncOptions};
use crate::discover::Repo;
use crate::git;
use crate::status::{Operation, describe_operation, detect_operations};
use crate::style::{Style, Tone};

/// Facts about one repository, gathered after fetching.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Facts {
    /// `None` for a detached HEAD.
    pub branch: Option<String>,
    pub operations: Vec<Operation>,
    pub fetch_error: Option<String>,
    /// Short name of the remote's default branch, e.g. `main`.
    pub default_branch: Option<String>,
    /// Uncommitted changes to tracked files.
    pub changes: usize,
    /// Named with -r.
    pub selected: bool,
    /// The ref to sync with, or why there is none.
    pub target: Result<Target, String>,
}

/// The ref a branch is compared with: the pull source, or the push upstream.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    /// The remote, if the ref is on one.
    pub remote: Option<String>,
    /// The branch name on that remote, e.g. `feature/x`.
    pub remote_branch: String,
    /// Commits only in the local branch.
    pub ahead: u32,
    /// Commits only in the target.
    pub behind: u32,
    /// The target does not exist yet (push of a new branch).
    pub missing: bool,
    /// The local branch tracks this target.
    pub is_upstream: bool,
}

impl Default for Facts {
    fn default() -> Self {
        Facts {
            branch: None,
            operations: Vec::new(),
            fetch_error: None,
            default_branch: None,
            changes: 0,
            selected: false,
            target: Err(String::new()),
        }
    }
}

impl Target {
    /// Display name, e.g. `origin/main`.
    pub fn name(&self) -> String {
        match &self.remote {
            Some(r) => format!("{r}/{}", self.remote_branch),
            None => self.remote_branch.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// Cannot be done; the user has to act (or use a flag).
    Blocked(String),
    /// Deliberately left alone.
    Skipped(String),
    UpToDate(String),
    Rebase {
        onto: String,
        ahead: u32,
        behind: u32,
    },
    Reset {
        to: String,
        lost_commits: u32,
        lost_changes: usize,
        behind: u32,
    },
    Push {
        target: Target,
    },
}

impl Step {
    /// Whether carrying it out can lose work locally or on the remote.
    pub fn needs_confirmation(&self) -> bool {
        matches!(self, Step::Reset { .. } | Step::Push { .. })
    }

    fn is_action(&self) -> bool {
        matches!(
            self,
            Step::Rebase { .. } | Step::Reset { .. } | Step::Push { .. }
        )
    }
}

fn plural(n: impl Into<u64>, word: &str) -> String {
    let n = n.into();
    if n == 1 {
        return format!("1 {word}");
    }
    match word.strip_suffix('y') {
        Some(stem) => format!("{n} {stem}ies"),
        None if word.ends_with("ch") => format!("{n} {word}es"),
        None => format!("{n} {word}s"),
    }
}

/// Checks shared by pull and push. Returns the branch name if it can go on.
fn check_repo(facts: &Facts) -> Result<&str, Step> {
    if let Some(e) = &facts.fetch_error {
        return Err(Step::Blocked(format!("fetch failed: {e}")));
    }
    if let Some(op) = facts.operations.first() {
        let what = describe_operation(op).to_lowercase();
        return Err(Step::Blocked(format!(
            "{what} in progress; finish or abort it first"
        )));
    }
    facts
        .branch
        .as_deref()
        .ok_or_else(|| Step::Blocked("detached HEAD; switch to a branch first".into()))
}

/// Decides what `sync pull` does with one repository.
pub fn plan_pull(facts: &Facts, source: &Source, reset: bool) -> Step {
    let branch = match check_repo(facts) {
        Ok(b) => b,
        Err(step) => return step,
    };
    let target = match &facts.target {
        Ok(t) => t,
        Err(e) => return Step::Blocked(e.clone()),
    };

    // --from: a repository on its default branch is only moved onto another
    // branch when asked for by name.
    if matches!(source, Source::Branch(_)) && !facts.selected {
        match &facts.default_branch {
            None => {
                return Step::Blocked(
                    "cannot tell the default branch; name the repository with -r to include it"
                        .into(),
                );
            }
            Some(d) if d == branch && target.remote_branch != *d => {
                return Step::Skipped(format!(
                    "on the default branch; name it with -r to rebase it onto {}",
                    target.name()
                ));
            }
            _ => {}
        }
    }

    let (ahead, behind, to) = (target.ahead, target.behind, target.name());
    if reset {
        if ahead == 0 && behind == 0 && facts.changes == 0 {
            return Step::UpToDate(format!("already at {to}"));
        }
        return Step::Reset {
            to,
            lost_commits: ahead,
            lost_changes: facts.changes,
            behind,
        };
    }
    if behind == 0 {
        return Step::UpToDate(match ahead {
            0 => format!("up to date with {to}"),
            n => format!(
                "up to date with {to} ({} on top)",
                plural(n, "local commit")
            ),
        });
    }
    if facts.changes > 0 {
        return Step::Blocked(format!(
            "{}; commit or stash them, or use --reset to discard them",
            plural(facts.changes as u64, "uncommitted change")
        ));
    }
    Step::Rebase {
        onto: to,
        ahead,
        behind,
    }
}

/// Decides what `sync push` does with one repository.
pub fn plan_push(facts: &Facts) -> Step {
    let branch = match check_repo(facts) {
        Ok(b) => b,
        Err(step) => return step,
    };
    match &facts.default_branch {
        None => return Step::Blocked("cannot tell the default branch, so not pushing".into()),
        Some(d) if d == branch => return Step::Skipped("default branch, not pushed".into()),
        _ => {}
    }
    let target = match &facts.target {
        Ok(t) => t,
        Err(e) => return Step::Blocked(e.clone()),
    };
    let name = target.name();
    match (target.missing, target.ahead, target.behind) {
        (true, _, _) => Step::Push {
            target: target.clone(),
        },
        (false, 0, 0) => Step::UpToDate(format!("up to date with {name}")),
        (false, 0, behind) => Step::Blocked(format!(
            "{behind} behind {name} with nothing new to push; run gitmux sync pull first"
        )),
        _ => Step::Push {
            target: target.clone(),
        },
    }
}

/// Describes a step for the plan.
pub fn describe(step: &Step) -> (String, Tone) {
    match step {
        Step::Blocked(why) => (format!("blocked: {why}"), Tone::Bad),
        Step::Skipped(why) => (format!("skipped: {why}"), Tone::Dim),
        Step::UpToDate(what) => (what.clone(), Tone::Good),
        Step::Rebase {
            onto,
            ahead: 0,
            behind,
        } => (
            format!("fast-forward to {onto} ({})", plural(*behind, "new commit")),
            Tone::Accent,
        ),
        Step::Rebase {
            onto,
            ahead,
            behind,
        } => (
            format!(
                "rebase onto {onto}: {}, {} replayed",
                plural(*behind, "new commit"),
                plural(*ahead, "local commit")
            ),
            Tone::Accent,
        ),
        Step::Reset {
            to,
            lost_commits,
            lost_changes,
            behind,
        } => {
            let mut lost = Vec::new();
            if *lost_commits > 0 {
                lost.push(plural(*lost_commits, "local commit"));
            }
            if *lost_changes > 0 {
                lost.push(plural(*lost_changes as u64, "uncommitted change"));
            }
            let mut text = format!("RESET to {to}");
            if *behind > 0 {
                text += &format!(" ({})", plural(*behind, "new commit"));
            }
            if lost.is_empty() {
                (text + ", nothing discarded", Tone::Warn)
            } else {
                (
                    format!("{text}, DISCARDS {}", lost.join(" and ")),
                    Tone::Alert,
                )
            }
        }
        Step::Push { target } if target.missing => (
            format!(
                "push new branch to {} ({})",
                target.name(),
                plural(target.ahead, "commit")
            ),
            Tone::Accent,
        ),
        Step::Push { target } if target.behind == 0 => (
            format!(
                "push {} to {}",
                plural(target.ahead, "commit"),
                target.name()
            ),
            Tone::Accent,
        ),
        Step::Push { target } => (
            format!(
                "FORCE push to {}: replaces {} with {}",
                target.name(),
                plural(target.behind, "remote commit"),
                plural(target.ahead, "local commit")
            ),
            Tone::Alert,
        ),
    }
}

/// Asks a yes/no question; only `y` or `yes` counts as yes.
pub fn confirm(question: &str, input: &mut impl BufRead, output: &mut impl Write) -> bool {
    let _ = write!(output, "{question} [y/N] ");
    let _ = output.flush();
    let mut answer = String::new();
    if input.read_line(&mut answer).is_err() {
        return false;
    }
    matches!(answer.trim().to_lowercase().as_str(), "y" | "yes")
}

// ---- Gathering facts -------------------------------------------------------

fn remote_for(dir: &Path, branch: Option<&str>) -> Option<String> {
    let configured =
        branch.and_then(|b| git::query(dir, &["config", &format!("branch.{b}.remote")]));
    let remotes = git::query(dir, &["remote"]).unwrap_or_default();
    let remotes: Vec<&str> = remotes.lines().collect();
    match configured {
        Some(r) if remotes.contains(&r.as_str()) => Some(r),
        _ if remotes.contains(&"origin") => Some("origin".into()),
        _ if remotes.len() == 1 => Some(remotes[0].to_string()),
        _ => None,
    }
}

/// Fetches `remote`; returns the error, if any.
fn fetch(dir: &Path, remote: &str) -> Option<String> {
    let args = vec![
        "fetch".to_string(),
        "--quiet".to_string(),
        remote.to_string(),
    ];
    match git::capture(dir, &args) {
        Ok(out) if out.status.success() => None,
        Ok(out) => {
            let err = String::from_utf8_lossy(&out.stderr);
            Some(err.lines().next().unwrap_or("git fetch failed").to_string())
        }
        Err(e) => Some(e.to_string()),
    }
}

fn default_branch(dir: &Path, remote: &str) -> Option<String> {
    let prefix = format!("{remote}/");
    if let Some(head) = git::query(
        dir,
        &["rev-parse", "--abbrev-ref", &format!("{remote}/HEAD")],
    ) && let Some(name) = head.strip_prefix(&prefix)
    {
        return Some(name.to_string());
    }
    // origin/HEAD is not always set locally; ask the remote.
    let out = git::query(dir, &["ls-remote", "--symref", remote, "HEAD"])?;
    out.lines()
        .find_map(|l| l.strip_prefix("ref: refs/heads/"))
        .and_then(|l| l.split('\t').next())
        .map(String::from)
}

fn ahead_behind(dir: &Path, target_ref: &str) -> Option<(u32, u32)> {
    let out = git::query(
        dir,
        &[
            "rev-list",
            "--left-right",
            "--count",
            &format!("HEAD...{target_ref}"),
        ],
    )?;
    let mut parts = out.split_whitespace().map(|n| n.parse().ok());
    Some((parts.next()??, parts.next()??))
}

fn ref_exists(dir: &Path, name: &str) -> bool {
    git::query(
        dir,
        &[
            "rev-parse",
            "--verify",
            "--quiet",
            &format!("{name}^{{commit}}"),
        ],
    )
    .is_some()
}

/// The branch's upstream as (remote, branch on the remote), from its config.
fn upstream_config(dir: &Path, branch: &str) -> Option<(String, String)> {
    let remote = git::query(dir, &["config", &format!("branch.{branch}.remote")])?;
    let merge = git::query(dir, &["config", &format!("branch.{branch}.merge")])?;
    Some((remote, merge.trim_start_matches("refs/heads/").to_string()))
}

fn make_target(
    dir: &Path,
    remote: Option<&str>,
    remote_branch: &str,
    is_upstream: bool,
) -> Option<Target> {
    let name = match remote {
        Some(r) if r != "." => format!("refs/remotes/{r}/{remote_branch}"),
        _ => format!("refs/heads/{remote_branch}"),
    };
    let (ahead, behind) = ahead_behind(dir, &name)?;
    Some(Target {
        remote: remote.filter(|r| *r != ".").map(String::from),
        remote_branch: remote_branch.to_string(),
        ahead,
        behind,
        missing: false,
        is_upstream,
    })
}

fn pull_target(
    dir: &Path,
    branch: &str,
    remote: Option<&str>,
    source: &Source,
    default: Option<&str>,
) -> Result<Target, String> {
    match source {
        Source::Upstream => {
            let Some((up_remote, up_branch)) = upstream_config(dir, branch) else {
                return Err("no upstream; use --default or --from <branch>".into());
            };
            make_target(dir, Some(&up_remote), &up_branch, true).ok_or_else(|| {
                format!(
                    "upstream {up_remote}/{up_branch} is gone; use --default or --from <branch>"
                )
            })
        }
        Source::Default => {
            let remote = remote.ok_or("no remote")?;
            let d = default.ok_or_else(|| {
                format!("cannot tell the default branch of {remote}; use --from <branch>")
            })?;
            make_target(dir, Some(remote), d, false)
                .ok_or_else(|| format!("{remote}/{d} not found"))
        }
        Source::Branch(name) => {
            if let Some(r) = remote
                && ref_exists(dir, &format!("refs/remotes/{r}/{name}"))
            {
                return make_target(dir, Some(r), name, false)
                    .ok_or_else(|| "cannot compare branches".into());
            }
            // A full remote branch name such as upstream/main.
            if let Some((r, b)) = name.split_once('/')
                && ref_exists(dir, &format!("refs/remotes/{r}/{b}"))
            {
                return make_target(dir, Some(r), b, false)
                    .ok_or_else(|| "cannot compare branches".into());
            }
            Err(format!(
                "no branch '{name}' on {}",
                remote.unwrap_or("any remote")
            ))
        }
    }
}

fn push_target(dir: &Path, branch: &str, remote: Option<&str>) -> Result<Target, String> {
    let (remote, remote_branch, is_upstream) = match upstream_config(dir, branch) {
        Some((r, b)) if r != "." => (r, b, true),
        _ => (
            remote.ok_or("no remote to push to")?.to_string(),
            branch.to_string(),
            false,
        ),
    };
    if let Some(t) = make_target(dir, Some(&remote), &remote_branch, is_upstream) {
        return Ok(t);
    }
    // Commits the remote does not have yet.
    let not_on_remote = format!("--remotes={remote}");
    let ahead = git::query(
        dir,
        &["rev-list", "--count", "HEAD", "--not", &not_on_remote],
    )
    .and_then(|n| n.parse().ok())
    .unwrap_or(0);
    Ok(Target {
        remote: Some(remote),
        remote_branch,
        ahead,
        behind: 0,
        missing: true,
        is_upstream,
    })
}

/// Fetches and gathers the facts for one repository.
pub fn gather(repo: &Repo, command: &SyncCommand, selected: bool) -> Facts {
    let dir = repo.path.as_path();
    let branch = git::query(dir, &["symbolic-ref", "--quiet", "--short", "HEAD"]);
    let operations = git::query(dir, &["rev-parse", "--absolute-git-dir"])
        .map(|d| detect_operations(Path::new(&d)))
        .unwrap_or_default();
    let remote = remote_for(dir, branch.as_deref());

    // Fetch the branch's remote, and the remote named in --from (upstream/main).
    let mut to_fetch: Vec<String> = remote.iter().cloned().collect();
    if let SyncCommand::Pull {
        source: Source::Branch(name),
        ..
    } = command
        && let Some((r, _)) = name.split_once('/')
        && !to_fetch.iter().any(|f| f == r)
        && git::query(dir, &["remote"]).is_some_and(|out| out.lines().any(|l| l == r))
    {
        to_fetch.push(r.to_string());
    }
    let fetch_error = to_fetch.iter().find_map(|r| fetch(dir, r));

    let default = remote.as_deref().and_then(|r| default_branch(dir, r));
    let changes = git::query(dir, &["status", "--porcelain", "--untracked-files=no"])
        .map(|s| s.lines().count())
        .unwrap_or(0);
    let target = match (&branch, command) {
        (None, _) => Err("detached HEAD".into()),
        (Some(b), SyncCommand::Pull { source, .. }) => {
            pull_target(dir, b, remote.as_deref(), source, default.as_deref())
        }
        (Some(b), SyncCommand::Push) => push_target(dir, b, remote.as_deref()),
    };
    Facts {
        branch,
        operations,
        fetch_error,
        default_branch: default,
        changes,
        selected,
        target,
    }
}

// ---- Carrying out ----------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Done(String),
    /// Stopped with a conflict, left for the user to resolve.
    Conflict(String),
    Failed(String),
}

fn git_output(out: &std::process::Output) -> String {
    let mut text = String::from_utf8_lossy(&out.stdout).into_owned();
    text += &String::from_utf8_lossy(&out.stderr);
    text
}

fn carry_out(repo: &Repo, step: &Step, branch: &str) -> Outcome {
    let dir = repo.path.as_path();
    let strings = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    match step {
        Step::Rebase { onto, ahead, .. } => {
            match git::capture(dir, &strings(&["rebase", "--no-autostash", onto])) {
                Ok(out) if out.status.success() && *ahead == 0 => {
                    Outcome::Done(format!("fast-forwarded to {onto}"))
                }
                Ok(out) if out.status.success() => Outcome::Done(format!("rebased onto {onto}")),
                Ok(out) => {
                    let in_rebase = git::query(dir, &["rev-parse", "--absolute-git-dir"])
                        .is_some_and(|d| !detect_operations(Path::new(&d)).is_empty());
                    let conflicts: Vec<String> = git_output(&out)
                        .lines()
                        .filter(|l| l.starts_with("CONFLICT"))
                        .map(String::from)
                        .collect();
                    if in_rebase {
                        Outcome::Conflict(format!(
                            "conflict; resolve it, then: gitmux -r {} -- rebase --continue (or --abort)\n{}",
                            repo.name,
                            conflicts.join("\n")
                        ))
                    } else {
                        Outcome::Failed(git_output(&out).trim().to_string())
                    }
                }
                Err(e) => Outcome::Failed(e.to_string()),
            }
        }
        Step::Reset { to, .. } => {
            match git::capture(dir, &strings(&["reset", "--hard", "--quiet", to])) {
                Ok(out) if out.status.success() => Outcome::Done(format!("reset to {to}")),
                Ok(out) => Outcome::Failed(git_output(&out).trim().to_string()),
                Err(e) => Outcome::Failed(e.to_string()),
            }
        }
        Step::Push { target } => {
            let remote = target.remote.clone().unwrap_or_default();
            let refspec = format!("{branch}:{}", target.remote_branch);
            let mut args = vec!["push"];
            if !target.missing {
                args.extend(["--force-with-lease", "--force-if-includes"]);
            }
            if !target.is_upstream {
                args.push("--set-upstream");
            }
            args.extend([remote.as_str(), refspec.as_str()]);
            // Attached to the terminal, so credential prompts work.
            match git::interactive(dir, &strings(&args)) {
                Ok(true) => Outcome::Done(format!("pushed to {}", target.name())),
                Ok(false) => Outcome::Failed(
                    "push rejected; if the remote has new commits, run gitmux sync pull first"
                        .into(),
                ),
                Err(e) => Outcome::Failed(e.to_string()),
            }
        }
        _ => Outcome::Done(String::new()),
    }
}

// ---- The command -----------------------------------------------------------

fn table_line(
    name: &str,
    name_w: usize,
    branch: &str,
    branch_w: usize,
    text: &str,
    tone: Tone,
    style: &Style,
) -> String {
    format!(
        "{}  {}  {}",
        style.paint(Tone::Bold, &format!("{name:<name_w$}")),
        style.paint(Tone::Accent, &format!("{branch:<branch_w$}")),
        style.paint(tone, text)
    )
}

/// Runs `sync pull` or `sync push`. Returns whether every repository ended
/// up done or deliberately left alone. `parallel` is for the fetch stage.
pub fn run(
    repos: &[Repo],
    opts: &SyncOptions,
    selected: bool,
    parallel: bool,
    style: &Style,
) -> bool {
    println!("Fetching {}...", plural(repos.len() as u64, "repository"));
    let facts: Vec<Facts> = if parallel {
        let mut facts = vec![Facts::default(); repos.len()];
        git::for_each_parallel(
            repos,
            |r| gather(r, &opts.command, selected),
            |i, f| facts[i] = f,
        );
        facts
    } else {
        repos
            .iter()
            .map(|r| gather(r, &opts.command, selected))
            .collect()
    };

    let steps: Vec<Step> = facts
        .iter()
        .map(|f| match &opts.command {
            SyncCommand::Pull { source, reset } => plan_pull(f, source, *reset),
            SyncCommand::Push => plan_push(f),
        })
        .collect();

    let branches: Vec<String> = facts
        .iter()
        .map(|f| {
            let rebasing = f.operations.iter().find_map(|op| match op {
                Operation::Rebase(Some(b)) => Some(b.clone()),
                _ => None,
            });
            f.branch
                .clone()
                .or(rebasing)
                .unwrap_or_else(|| "(detached)".into())
        })
        .collect();
    let name_w = repos
        .iter()
        .map(|r| r.name.chars().count())
        .max()
        .unwrap_or(0);
    let branch_w = branches
        .iter()
        .map(|b| b.chars().count())
        .max()
        .unwrap_or(0);
    println!();
    for ((repo, step), branch) in repos.iter().zip(&steps).zip(&branches) {
        let (text, tone) = describe(step);
        println!(
            "{}",
            table_line(&repo.name, name_w, branch, branch_w, &text, tone, style)
        );
    }
    println!();

    let blocked = steps
        .iter()
        .filter(|s| matches!(s, Step::Blocked(_)))
        .count();
    let actions = steps.iter().filter(|s| s.is_action()).count();
    if actions == 0 {
        println!("Nothing to do.");
        return blocked == 0;
    }
    if opts.dry_run {
        println!("Dry run: nothing changed.");
        return blocked == 0;
    }
    let risky = steps.iter().filter(|s| s.needs_confirmation()).count();
    if risky > 0 && !opts.yes {
        if !std::io::stdin().is_terminal() {
            println!(
                "Not changing anything: confirmation needed, but input is not a terminal. Use -y to proceed without asking."
            );
            return false;
        }
        let question = match &opts.command {
            SyncCommand::Push => format!("Push {}?", plural(risky as u64, "branch")),
            SyncCommand::Pull { .. } => format!("Reset {}?", plural(risky as u64, "repository")),
        };
        if !confirm(
            &question,
            &mut std::io::stdin().lock(),
            &mut std::io::stdout(),
        ) {
            println!("Stopped; nothing changed.");
            return false;
        }
        println!();
    }

    let (mut failed, mut conflicts) = (0, 0);
    for ((repo, step), branch) in repos.iter().zip(&steps).zip(&branches) {
        if !step.is_action() {
            continue;
        }
        if matches!(step, Step::Push { .. }) {
            println!("{}", style.paint(Tone::Bold, &format!("==> {}", repo.name)));
        }
        let (text, tone, detail) = match carry_out(repo, step, branch) {
            Outcome::Done(t) => (t, Tone::Good, String::new()),
            Outcome::Conflict(t) => {
                conflicts += 1;
                let (first, rest) = t.split_once('\n').unwrap_or((&t, ""));
                (first.to_string(), Tone::Alert, rest.to_string())
            }
            Outcome::Failed(t) => {
                failed += 1;
                let (first, rest) = t.split_once('\n').unwrap_or((&t, ""));
                (format!("failed: {first}"), Tone::Bad, rest.to_string())
            }
        };
        println!(
            "{}",
            table_line(&repo.name, name_w, branch, branch_w, &text, tone, style)
        );
        for line in detail.lines().filter(|l| !l.trim().is_empty()) {
            println!("    {line}");
        }
    }

    println!();
    print!(
        "{}",
        summary(
            repos.len(),
            actions - failed - conflicts,
            conflicts,
            failed,
            blocked
        )
    );
    failed == 0 && conflicts == 0 && blocked == 0
}

/// The closing line, e.g. "4 repositories: 2 done, 1 conflict, 1 blocked".
pub fn summary(
    total: usize,
    done: usize,
    conflicts: usize,
    failed: usize,
    blocked: usize,
) -> String {
    let mut parts = vec![format!("{done} done")];
    if conflicts > 0 {
        parts.push(plural(conflicts as u64, "conflict"));
    }
    if failed > 0 {
        parts.push(format!("{failed} failed"));
    }
    if blocked > 0 {
        parts.push(format!("{blocked} blocked"));
    }
    format!(
        "{}: {}\n",
        plural(total as u64, "repository"),
        parts.join(", ")
    )
}
