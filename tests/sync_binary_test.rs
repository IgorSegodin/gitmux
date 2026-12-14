//! End-to-end tests for `gitmux sync`, against a real bare remote.

mod common;

use std::fs;
use std::path::Path;

use common::{TempDir, git, gitmux, stdout};

/// A remote with `main` and `develop`, and clones:
///
///   feat     feature/a, pushed
///   onmain   main
///   dirty    feature/b, not pushed, with an uncommitted change
///   clash    feature/c, pushed, conflicts with the next commit on main
///
/// After cloning, `main` on the remote gets a commit changing `f`.
fn workspace() -> TempDir {
    let t = TempDir::new();
    let root = t.path();
    git(root, &["init", "-q", "--bare", "-b", "main", "remote.git"]);
    let seed = root.join("seed");
    git(root, &["clone", "-q", "remote.git", "seed"]);
    commit(&seed, "f", "base");
    git(&seed, &["push", "-q", "origin", "main"]);
    git(&seed, &["switch", "-q", "-c", "develop"]);
    commit(&seed, "d", "develop");
    git(&seed, &["push", "-q", "origin", "develop"]);
    git(&seed, &["switch", "-q", "main"]);

    for name in ["feat", "onmain", "dirty", "clash"] {
        git(root, &["clone", "-q", "remote.git", name]);
    }
    let feat = root.join("feat");
    git(&feat, &["switch", "-q", "-c", "feature/a"]);
    commit(&feat, "a", "a");
    git(&feat, &["push", "-q", "-u", "origin", "feature/a"]);

    let dirty = root.join("dirty");
    git(&dirty, &["switch", "-q", "-c", "feature/b"]);
    commit(&dirty, "b", "b");
    fs::write(dirty.join("f"), "uncommitted").unwrap();

    let clash = root.join("clash");
    git(&clash, &["switch", "-q", "-c", "feature/c"]);
    commit(&clash, "f", "mine");
    git(&clash, &["push", "-q", "-u", "origin", "feature/c"]);

    commit(&seed, "f", "theirs");
    git(&seed, &["push", "-q", "origin", "main"]);
    fs::remove_dir_all(&seed).unwrap();
    t
}

fn commit(dir: &Path, file: &str, content: &str) {
    fs::write(dir.join(file), content).unwrap();
    git(dir, &["add", file]);
    git(dir, &["commit", "-q", "-m", content]);
}

fn line_for<'a>(text: &'a str, name: &str) -> Vec<&'a str> {
    text.lines()
        .filter(|l| l.starts_with(&format!("{name} ")))
        .collect()
}

fn head(dir: &Path, rev: &str) -> String {
    git(dir, &["rev-parse", rev])
}

#[test]
fn pull_default_rebases_blocks_dirty_and_leaves_conflicts() {
    let t = workspace();
    let root = t.path();
    let out = gitmux(root, &["sync", "pull", "--default"]);
    let text = stdout(&out);
    assert_eq!(out.status.code(), Some(1), "{text}");

    assert_eq!(
        head(&root.join("feat"), "HEAD~1"),
        head(&root.join("feat"), "origin/main"),
        "{text}"
    );
    assert_eq!(
        head(&root.join("onmain"), "HEAD"),
        head(&root.join("onmain"), "origin/main")
    );
    assert!(
        line_for(&text, "onmain")
            .last()
            .unwrap()
            .contains("fast-forwarded"),
        "{text}"
    );

    assert!(
        line_for(&text, "dirty")[0].contains("blocked: 1 uncommitted change"),
        "{text}"
    );
    assert_eq!(
        fs::read_to_string(root.join("dirty/f")).unwrap(),
        "uncommitted",
        "no stash, no change"
    );

    assert!(
        line_for(&text, "clash")
            .last()
            .unwrap()
            .contains("gitmux -r clash -- rebase --continue"),
        "{text}"
    );
    assert!(
        text.contains("CONFLICT (content): Merge conflict in f"),
        "{text}"
    );
    assert!(
        text.ends_with("4 repositories: 2 done, 1 conflict, 1 blocked\n"),
        "{text}"
    );
}

#[test]
fn pull_upstream_needs_upstream() {
    let t = workspace();
    let text = stdout(&gitmux(t.path(), &["-r", "dirty", "sync", "pull"]));
    assert!(
        text.contains("blocked: no upstream; use --default or --from"),
        "{text}"
    );
}

#[test]
fn pull_from_skips_default_branch_unless_named() {
    let t = workspace();
    let root = t.path();
    let text = stdout(&gitmux(root, &["sync", "pull", "--from", "develop", "-n"]));
    assert!(
        line_for(&text, "onmain")[0].contains("skipped: on the default branch"),
        "{text}"
    );
    assert!(
        line_for(&text, "feat")[0].contains("rebase onto origin/develop"),
        "{text}"
    );
    assert!(text.contains("Dry run: nothing changed."));

    let out = gitmux(root, &["-r", "onmain", "sync", "pull", "--from", "develop"]);
    assert!(out.status.success(), "{}", stdout(&out));
    // No local commits on main, so this is a fast-forward.
    assert_eq!(
        head(&root.join("onmain"), "HEAD"),
        head(&root.join("onmain"), "origin/develop")
    );
}

#[test]
fn reset_asks_first_and_discards_only_with_yes() {
    let t = workspace();
    let dirty = t.path().join("dirty");
    let before = head(&dirty, "HEAD");

    // Not a terminal and no -y: nothing happens.
    let out = gitmux(
        t.path(),
        &["-r", "dirty", "sync", "pull", "--from", "main", "--reset"],
    );
    let text = stdout(&out);
    assert_eq!(out.status.code(), Some(1));
    assert!(
        text.contains("RESET to origin/main")
            && text.contains("DISCARDS 1 local commit and 1 uncommitted change"),
        "{text}"
    );
    assert!(text.contains("Use -y"), "{text}");
    assert_eq!(head(&dirty, "HEAD"), before);

    let out = gitmux(
        t.path(),
        &[
            "-r", "dirty", "sync", "pull", "--from", "main", "--reset", "-y",
        ],
    );
    assert!(out.status.success(), "{}", stdout(&out));
    assert_eq!(head(&dirty, "HEAD"), head(&dirty, "origin/main"));
    assert_eq!(
        git(&dirty, &["status", "--porcelain", "--untracked-files=no"]),
        ""
    );
}

#[test]
fn push_skips_default_force_pushes_rebased_and_sets_upstream() {
    let t = workspace();
    let root = t.path();
    fs::write(root.join("dirty/f"), "theirs").unwrap(); // tidy up so the rebase can run
    git(&root.join("dirty"), &["checkout", "-q", "--", "f"]);
    let out = gitmux(
        root,
        &["-r", "feat", "-r", "dirty", "sync", "pull", "--default"],
    );
    assert!(out.status.success(), "{}", stdout(&out));

    // Asks first.
    let out = gitmux(root, &["sync", "push"]);
    let text = stdout(&out);
    assert_eq!(out.status.code(), Some(1));
    assert!(
        line_for(&text, "onmain")[0].contains("skipped: default branch"),
        "{text}"
    );
    assert!(
        line_for(&text, "feat")[0].contains("FORCE push to origin/feature/a"),
        "{text}"
    );
    assert!(
        line_for(&text, "dirty")[0].contains("push new branch to origin/feature/b (1 commit)"),
        "{text}"
    );
    assert!(line_for(&text, "clash")[0].contains("up to date"), "{text}");

    let out = gitmux(root, &["sync", "push", "-y"]);
    assert!(out.status.success(), "{}", stdout(&out));
    let feat = root.join("feat");
    assert_eq!(head(&feat, "HEAD"), head(&feat, "origin/feature/a"));
    let dirty = root.join("dirty");
    assert_eq!(
        git(&dirty, &["rev-parse", "--abbrev-ref", "@{u}"]),
        "origin/feature/b\n"
    );
    let remote_main = git(
        &root.join("remote.git"),
        &["log", "-1", "--format=%s", "main"],
    );
    assert_eq!(remote_main, "theirs\n", "main must not be pushed");

    let text = stdout(&gitmux(root, &["sync", "push", "-y"]));
    assert!(text.contains("Nothing to do."), "{text}");
}

#[test]
fn push_refuses_to_overwrite_commits_it_has_not_seen() {
    let t = workspace();
    let root = t.path();
    // A colleague pushes to feature/a while we rewrite it locally.
    git(
        root,
        &["clone", "-q", "-b", "feature/a", "remote.git", "colleague"],
    );
    let colleague = root.join("colleague");
    commit(&colleague, "c", "colleague's work");
    git(&colleague, &["push", "-q", "origin", "feature/a"]);
    fs::remove_dir_all(&colleague).unwrap();
    git(
        &root.join("feat"),
        &["commit", "-q", "--amend", "-m", "rewritten"],
    );

    // The fetch before pushing sees their commit; --force-if-includes rejects
    // the push because it was never integrated locally.
    let out = gitmux(root, &["-r", "feat", "sync", "push", "-y"]);
    let text = stdout(&out);
    assert_eq!(out.status.code(), Some(1), "{text}");
    assert!(text.contains("push rejected"), "{text}");
    let remote_log = git(
        &root.join("remote.git"),
        &["log", "--format=%s", "feature/a"],
    );
    assert!(remote_log.contains("colleague's work"), "{remote_log}");
}

#[test]
fn from_a_second_remote_is_fetched() {
    let t = workspace();
    let root = t.path();
    let feat = root.join("feat");
    git(root, &["init", "-q", "--bare", "-b", "main", "fork.git"]);
    git(&feat, &["remote", "add", "upstream", "../fork.git"]);
    // The fork has the latest main, which feat has not fetched from anywhere.
    git(
        &root.join("remote.git"),
        &["push", "-q", "../fork.git", "main"],
    );

    // Only gitmux fetches `upstream`, so the plan proves it did.
    let out = gitmux(
        root,
        &[
            "-s",
            "-r",
            "feat",
            "sync",
            "pull",
            "--from",
            "upstream/main",
            "-n",
        ],
    );
    let text = stdout(&out);
    assert!(text.contains("rebase onto upstream/main"), "{text}");
}
