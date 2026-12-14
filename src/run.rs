//! Running a git command in many repositories.

use std::io::Write;

use crate::discover::Repo;
use crate::git;
use crate::style::{Style, Tone};

/// Runs `args` in every repo and prints a summary. Returns whether it
/// succeeded everywhere.
pub fn run_all(repos: &[Repo], args: &[String], parallel: bool, style: &Style) -> bool {
    let mut failed = Vec::new();
    if parallel {
        // Captured output is not a terminal, so ask git for colour explicitly.
        let mut args = args.to_vec();
        if style.colour {
            args.splice(0..0, ["-c".to_string(), "color.ui=always".to_string()]);
        }
        git::for_each_parallel(
            repos,
            |repo| git::capture(&repo.path, &args),
            |i, result| {
                let repo = &repos[i];
                let mut out = std::io::stdout().lock();
                let _ = writeln!(out, "{}", header(repo, style));
                let ok = match result {
                    Ok(output) => {
                        let _ = out.write_all(&output.stdout);
                        let _ = out.write_all(&output.stderr);
                        output.status.success()
                    }
                    Err(e) => {
                        let _ = writeln!(out, "cannot run git: {e}");
                        false
                    }
                };
                let _ = writeln!(out);
                if !ok {
                    failed.push(repo.name.clone());
                }
            },
        );
    } else {
        for repo in repos {
            println!("{}", header(repo, style));
            let ok = match git::interactive(&repo.path, args) {
                Ok(ok) => ok,
                Err(e) => {
                    eprintln!("cannot run git: {e}");
                    false
                }
            };
            println!();
            if !ok {
                failed.push(repo.name.clone());
            }
        }
    }
    print!("{}", summary(repos.len(), &failed, style));
    failed.is_empty()
}

fn header(repo: &Repo, style: &Style) -> String {
    style.paint(Tone::Bold, &format!("==> {}", repo.name))
}

/// The closing line, e.g. "3 repositories: 2 ok, 1 failed (repo2)".
pub fn summary(total: usize, failed: &[String], style: &Style) -> String {
    let noun = if total == 1 {
        "repository"
    } else {
        "repositories"
    };
    let ok = style.paint(Tone::Good, &format!("{} ok", total - failed.len()));
    if failed.is_empty() {
        return format!("{total} {noun}: {ok}\n");
    }
    let mut failed = failed.to_vec();
    failed.sort();
    let bad = style.paint(
        Tone::Bad,
        &format!("{} failed ({})", failed.len(), failed.join(", ")),
    );
    format!("{total} {noun}: {ok}, {bad}\n")
}
