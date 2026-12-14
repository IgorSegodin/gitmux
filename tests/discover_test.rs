mod common;

use std::fs;

use common::TempDir;
use gitmux::discover::{Repo, find_repos, select};

/// The layout from the specification, plus a few awkward cases.
fn workspace() -> TempDir {
    let t = TempDir::new();
    t.mkdir(".git");
    t.mkdir("repo1/.git");
    t.mkdir("nested/repo2/.git");
    t.mkdir("deep-nested-1/deep-nested-2/repo3/.git");
    t.mkdir("not_a_repo/some_folder");
    t.mkdir(".hidden/repo4/.git");
    t.mkdir("repo1/inner/.git"); // inside a repo: not searched
    t.mkdir("worktree");
    fs::write(t.path().join("worktree/.git"), "gitdir: elsewhere\n").unwrap();
    fs::write(t.path().join("file.txt"), "").unwrap();
    t
}

fn names(repos: &[Repo]) -> Vec<&str> {
    repos.iter().map(|r| r.name.as_str()).collect()
}

#[test]
fn finds_two_levels_by_default_and_skips_the_current_folder() {
    let t = workspace();
    let repos = find_repos(t.path(), 2, false);
    assert_eq!(names(&repos), ["nested/repo2", "repo1", "worktree"]);
    assert_eq!(repos[1].path, t.path().join("repo1"));
}

#[test]
fn deeper_search_finds_third_level() {
    let t = workspace();
    let repos = find_repos(t.path(), 3, false);
    assert_eq!(
        names(&repos),
        [
            "deep-nested-1/deep-nested-2/repo3",
            "nested/repo2",
            "repo1",
            "worktree"
        ]
    );
}

#[test]
fn depth_one_is_direct_children_only() {
    let t = workspace();
    assert_eq!(
        names(&find_repos(t.path(), 1, false)),
        ["repo1", "worktree"]
    );
}

#[test]
fn current_folder_can_be_included() {
    let t = workspace();
    let repos = find_repos(t.path(), 1, true);
    assert_eq!(names(&repos), [".", "repo1", "worktree"]);
}

#[test]
fn include_current_ignored_when_not_a_repo() {
    let t = TempDir::new();
    t.mkdir("a/.git");
    assert_eq!(names(&find_repos(t.path(), 2, true)), ["a"]);
}

#[test]
fn select_by_full_name_or_unique_folder_name() {
    let t = workspace();
    let repos = find_repos(t.path(), 2, false);
    let wanted = |w: &[&str]| w.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    assert_eq!(
        names(&select(&repos, &wanted(&["repo2"])).unwrap()),
        ["nested/repo2"]
    );
    assert_eq!(
        names(&select(&repos, &wanted(&["nested/repo2/"])).unwrap()),
        ["nested/repo2"]
    );
    assert_eq!(
        names(&select(&repos, &wanted(&["repo1", "repo2", "repo1"])).unwrap()),
        ["nested/repo2", "repo1"]
    );
    assert_eq!(select(&repos, &[]).unwrap(), repos);
}

#[test]
fn select_reports_missing_and_ambiguous_names() {
    let t = TempDir::new();
    t.mkdir("a/app/.git");
    t.mkdir("b/app/.git");
    let repos = find_repos(t.path(), 2, false);
    let err = select(&repos, &["app".to_string()]).unwrap_err();
    assert!(err.contains("a/app") && err.contains("b/app"), "{err}");
    let err = select(&repos, &["nope".to_string()]).unwrap_err();
    assert!(err.contains("no repository named 'nope'"), "{err}");
    assert_eq!(
        names(&select(&repos, &["b/app".to_string()]).unwrap()),
        ["b/app"]
    );
}
