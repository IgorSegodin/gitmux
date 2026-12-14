//! Finding repositories below a folder.

use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Repo {
    /// Path relative to the search root, with `/` separators ("." for the root).
    pub name: String,
    pub path: PathBuf,
}

/// A folder is a repository if it contains `.git` (a folder, or a file for
/// worktrees and submodules).
pub fn is_repo(dir: &Path) -> bool {
    dir.join(".git").exists()
}

/// Finds repositories up to `depth` levels below `root`, sorted by name.
/// A repository is not searched further. Hidden folders are skipped.
pub fn find_repos(root: &Path, depth: usize, include_current: bool) -> Vec<Repo> {
    let mut repos = Vec::new();
    if include_current && is_repo(root) {
        repos.push(Repo {
            name: ".".into(),
            path: root.to_path_buf(),
        });
    }
    walk(root, "", depth, &mut repos);
    repos.sort_by(|a, b| a.name.cmp(&b.name));
    repos
}

fn walk(dir: &Path, prefix: &str, levels_left: usize, repos: &mut Vec<Repo>) {
    if levels_left == 0 {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let file_name = entry.file_name();
        let Some(file_name) = file_name.to_str() else {
            continue;
        };
        if file_name.starts_with('.') {
            continue;
        }
        let path = entry.path();
        // fs::metadata follows symlinks, so linked repositories are found too.
        if !fs::metadata(&path).is_ok_and(|m| m.is_dir()) {
            continue;
        }
        let name = format!("{prefix}{file_name}");
        if is_repo(&path) {
            repos.push(Repo { name, path });
        } else {
            walk(&path, &format!("{name}/"), levels_left - 1, repos);
        }
    }
}

/// Picks the repositories named in `wanted`, matching the full name first and
/// then a unique folder name. Keeps the order of `repos` and drops duplicates.
pub fn select(repos: &[Repo], wanted: &[String]) -> Result<Vec<Repo>, String> {
    if wanted.is_empty() {
        return Ok(repos.to_vec());
    }
    let mut picked = vec![false; repos.len()];
    for want in wanted {
        let want = want.trim_end_matches('/');
        let exact: Vec<usize> = (0..repos.len())
            .filter(|&i| repos[i].name == want)
            .collect();
        let matches = if exact.is_empty() {
            (0..repos.len())
                .filter(|&i| base_name(&repos[i].name) == want)
                .collect()
        } else {
            exact
        };
        match matches.as_slice() {
            [i] => picked[*i] = true,
            [] => return Err(format!("no repository named '{want}'{}", available(repos))),
            many => {
                let names: Vec<&str> = many.iter().map(|&i| repos[i].name.as_str()).collect();
                return Err(format!(
                    "'{want}' matches several repositories: {}",
                    names.join(", ")
                ));
            }
        }
    }
    Ok(repos
        .iter()
        .zip(picked)
        .filter(|(_, p)| *p)
        .map(|(r, _)| r.clone())
        .collect())
}

fn base_name(name: &str) -> &str {
    name.rsplit('/').next().unwrap_or(name)
}

fn available(repos: &[Repo]) -> String {
    if repos.is_empty() {
        return String::new();
    }
    let names: Vec<&str> = repos.iter().map(|r| r.name.as_str()).collect();
    format!("; found: {}", names.join(", "))
}
