//! End-to-end tests: real repositories, the real gitmux binary.

mod common;

use common::{TempDir, git, gitmux, init_repo, stderr, stdout};

/// Two clones of a shared remote plus an unrelated local-only repository:
///
///   origin.git     bare remote (no .git folder, so not listed)
///   ahead          clone with a local commit; not fetched since the remote moved
///   group/behind   clone, fetched, one commit behind origin/main
///   local          no remote
fn workspace() -> TempDir {
    let t = TempDir::new();
    let root = t.path();
    git(root, &["init", "-q", "--bare", "-b", "main", "origin.git"]);
    init_repo(&root.join("seed"));
    git(&root.join("seed"), &["push", "-q", "../origin.git", "main"]);
    git(root, &["clone", "-q", "origin.git", "ahead"]);
    git(root, &["clone", "-q", "origin.git", "group/behind"]);
    let seed = root.join("seed");
    git(&seed, &["commit", "-q", "--allow-empty", "-m", "second"]);
    git(&seed, &["push", "-q", "../origin.git", "main"]);
    std::fs::remove_dir_all(&seed).unwrap();
    git(&root.join("group/behind"), &["fetch", "-q"]);
    git(
        &root.join("ahead"),
        &["commit", "-q", "--allow-empty", "-m", "local work"],
    );
    init_repo(&root.join("local"));
    t
}

fn line_for<'a>(output: &'a str, name: &str) -> &'a str {
    output
        .lines()
        .find(|l| l.starts_with(&format!("{name} ")))
        .unwrap_or_else(|| panic!("no line for {name} in:\n{output}"))
}

#[test]
fn status_shows_tracking_for_every_repository() {
    let t = workspace();
    let out = gitmux(t.path(), &[]);
    assert!(out.status.success(), "{}", stderr(&out));
    let text = stdout(&out);
    assert_eq!(text.lines().count(), 3, "{text}");
    assert!(
        line_for(&text, "ahead").contains("main  1 ahead of origin/main"),
        "{text}"
    );
    assert!(
        line_for(&text, "group/behind").contains("1 behind origin/main"),
        "{text}"
    );
    assert!(line_for(&text, "local").contains("no upstream"), "{text}");
}

#[test]
fn status_shows_ahead_gone_and_unfinished_operations() {
    let t = workspace();
    let ahead = t.path().join("ahead");
    git(&ahead, &["fetch", "-q"]);
    git(&ahead, &["reset", "-q", "--hard", "origin/main"]);
    git(&ahead, &["commit", "-q", "--allow-empty", "-m", "mine"]);

    let behind = t.path().join("group/behind");
    git(
        &behind,
        &["switch", "-q", "-c", "topic", "--track", "origin/main"],
    );
    git(
        &behind,
        &["config", "branch.topic.merge", "refs/heads/deleted"],
    );

    let local = t.path().join("local");
    std::fs::write(local.join("f"), "a").unwrap();
    git(&local, &["add", "f"]);
    git(&local, &["commit", "-q", "-m", "a"]);
    git(&local, &["switch", "-q", "-c", "other"]);
    std::fs::write(local.join("f"), "b").unwrap();
    git(&local, &["commit", "-q", "-am", "b"]);
    git(&local, &["switch", "-q", "main"]);
    std::fs::write(local.join("f"), "c").unwrap();
    git(&local, &["commit", "-q", "-am", "c"]);
    let merge = common::isolate(
        std::process::Command::new("git")
            .args(["merge", "-q", "other"])
            .current_dir(&local),
    )
    .output()
    .unwrap();
    assert!(!merge.status.success(), "the merge should conflict");

    let text = stdout(&gitmux(t.path(), &[]));
    assert!(
        line_for(&text, "ahead").contains("1 ahead of origin/main"),
        "{text}"
    );
    assert!(
        line_for(&text, "group/behind").contains("topic")
            && line_for(&text, "group/behind").contains("is gone"),
        "{text}"
    );
    let local_line = line_for(&text, "local");
    assert!(
        local_line.contains("MERGING") && local_line.contains("uncommitted change"),
        "{text}"
    );
}

#[test]
fn runs_git_in_every_repository() {
    let t = workspace();
    for args in [
        &["rev-parse", "--abbrev-ref", "HEAD"][..],
        &["-s", "rev-parse", "--abbrev-ref", "HEAD"],
        &["-p", "rev-parse", "--abbrev-ref", "HEAD"],
    ] {
        let out = gitmux(t.path(), args);
        assert!(out.status.success(), "{}", stderr(&out));
        let text = stdout(&out);
        for name in ["ahead", "group/behind", "local"] {
            assert!(
                text.contains(&format!("==> {name}\nmain\n")),
                "{args:?}:\n{text}"
            );
        }
        assert!(text.ends_with("3 repositories: 3 ok\n"), "{text}");
    }
}

#[test]
fn fetch_runs_in_parallel_and_updates_tracking() {
    let t = workspace();
    let out = gitmux(t.path(), &["fetch", "--prune"]);
    assert!(out.status.success(), "{}", stderr(&out));
    let text = stdout(&gitmux(t.path(), &[]));
    assert!(
        line_for(&text, "ahead").contains("1 ahead, 1 behind origin/main"),
        "{text}"
    );
}

#[test]
fn selected_repositories_only() {
    let t = workspace();
    let out = gitmux(
        t.path(),
        &[
            "-r", "behind", "-r", "local", "--", "switch", "-q", "-c", "feature",
        ],
    );
    assert!(out.status.success(), "{}", stderr(&out));
    assert!(stdout(&out).ends_with("2 repositories: 2 ok\n"));
    assert_eq!(
        git(
            &t.path().join("group/behind"),
            &["branch", "--show-current"]
        ),
        "feature\n"
    );
    assert_eq!(
        git(&t.path().join("local"), &["branch", "--show-current"]),
        "feature\n"
    );
    assert_eq!(
        git(&t.path().join("ahead"), &["branch", "--show-current"]),
        "main\n"
    );
}

#[test]
fn failure_in_one_repository_sets_exit_code() {
    let t = workspace();
    let out = gitmux(t.path(), &["rev-parse", "--verify", "-q", "origin/main"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(
        stdout(&out).ends_with("3 repositories: 2 ok, 1 failed (local)\n"),
        "{}",
        stdout(&out)
    );
}

#[test]
fn usage_errors_exit_with_two() {
    let t = workspace();
    let out = gitmux(t.path(), &["-r", "missing"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(stderr(&out).contains("no repository named 'missing'"));
    assert_eq!(gitmux(t.path(), &["--bogus"]).status.code(), Some(2));
}

#[test]
fn current_folder_and_depth() {
    let t = TempDir::new();
    init_repo(t.path());
    init_repo(&t.path().join("a/b/c"));
    assert!(stdout(&gitmux(t.path(), &[])).starts_with("No git repositories found"));
    assert_eq!(
        stdout(&gitmux(t.path(), &["-d", "3", "--list-repos"])),
        "a/b/c\n"
    );
    assert_eq!(
        stdout(&gitmux(t.path(), &["--include-current", "--list-repos"])),
        ".\n"
    );
}

#[test]
fn help_lists_the_options() {
    let t = TempDir::new();
    let text = stdout(&gitmux(t.path(), &["--help"]));
    for word in [
        "--repo",
        "--depth",
        "--parallel",
        "--sequential",
        "--completion",
    ] {
        assert!(text.contains(word), "help is missing {word}");
    }
}

#[test]
fn complete_git_merges_distinct_lines() {
    let t = workspace();
    git(&t.path().join("local"), &["branch", "only-local"]);
    let out = gitmux(
        t.path(),
        &[
            "--complete-git",
            "--",
            "for-each-ref",
            "--format=%(refname:short)",
            "refs/heads",
        ],
    );
    assert_eq!(stdout(&out), "main\nonly-local\n");
}
