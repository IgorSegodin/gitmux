mod common;

use std::fs;
use std::path::PathBuf;

use common::TempDir;
use gitmux::discover::Repo;
use gitmux::status::{
    BranchInfo, Head, Operation, RepoStatus, describe_tracking, detect_operations, format_table,
    parse_porcelain_v2,
};
use gitmux::style::Style;

const OID: &str = "1234567890abcdef1234567890abcdef12345678";

fn info(upstream: Option<&str>, ab: Option<(u32, u32)>) -> BranchInfo {
    BranchInfo {
        head: Head::Branch("main".into()),
        upstream: upstream.map(Into::into),
        ahead_behind: ab,
        changes: 0,
    }
}

#[test]
fn parses_branch_with_upstream() {
    let out = format!(
        "# branch.oid {OID}\n# branch.head main\n# branch.upstream origin/main\n# branch.ab +2 -3\n\
         1 .M N... 100644 100644 100644 {OID} {OID} file\n? new.txt\n"
    );
    let info = parse_porcelain_v2(&out);
    assert_eq!(info.head, Head::Branch("main".into()));
    assert_eq!(info.upstream.as_deref(), Some("origin/main"));
    assert_eq!(info.ahead_behind, Some((2, 3)));
    assert_eq!(info.changes, 2);
}

#[test]
fn parses_detached_head_and_gone_upstream() {
    let info = parse_porcelain_v2(&format!("# branch.oid {OID}\n# branch.head (detached)\n"));
    assert_eq!(info.head, Head::Detached("1234567".into()));
    assert_eq!(info.upstream, None);

    let gone = parse_porcelain_v2(&format!(
        "# branch.oid {OID}\n# branch.head x\n# branch.upstream origin/x\n"
    ));
    assert_eq!(gone.upstream.as_deref(), Some("origin/x"));
    assert_eq!(gone.ahead_behind, None);
}

#[test]
fn parses_repository_without_commits() {
    let info = parse_porcelain_v2("# branch.oid (initial)\n# branch.head main\n");
    assert_eq!(info.head, Head::Branch("main".into()));
    assert_eq!(info.changes, 0);
}

#[test]
fn describes_tracking() {
    let text = |i: BranchInfo| describe_tracking(&i).0;
    assert_eq!(text(info(None, None)), "no upstream");
    assert_eq!(
        text(info(Some("origin/main"), None)),
        "upstream origin/main is gone"
    );
    assert_eq!(
        text(info(Some("origin/main"), Some((0, 0)))),
        "up to date with origin/main"
    );
    assert_eq!(
        text(info(Some("origin/main"), Some((2, 0)))),
        "2 ahead of origin/main"
    );
    assert_eq!(
        text(info(Some("origin/main"), Some((0, 4)))),
        "4 behind origin/main"
    );
    assert_eq!(
        text(info(Some("origin/main"), Some((1, 4)))),
        "1 ahead, 4 behind origin/main"
    );
}

#[test]
fn detects_operations_from_git_folder() {
    let t = TempDir::new();
    let dir = t.path();
    assert!(detect_operations(dir).is_empty());

    t.mkdir("rebase-merge");
    fs::write(dir.join("rebase-merge/head-name"), "refs/heads/feature/x\n").unwrap();
    fs::write(dir.join("CHERRY_PICK_HEAD"), OID).unwrap();
    fs::write(dir.join("BISECT_LOG"), "").unwrap();
    assert_eq!(
        detect_operations(dir),
        [
            Operation::Rebase(Some("feature/x".into())),
            Operation::CherryPick,
            Operation::Bisect
        ]
    );
}

#[test]
fn tells_am_from_apply_rebase() {
    let t = TempDir::new();
    t.mkdir("rebase-apply");
    assert_eq!(detect_operations(t.path()), [Operation::Rebase(None)]);
    fs::write(t.path().join("rebase-apply/applying"), "").unwrap();
    assert_eq!(detect_operations(t.path()), [Operation::Am]);
}

#[test]
fn detects_merge_and_revert() {
    let t = TempDir::new();
    fs::write(t.path().join("MERGE_HEAD"), OID).unwrap();
    fs::write(t.path().join("REVERT_HEAD"), OID).unwrap();
    assert_eq!(
        detect_operations(t.path()),
        [Operation::Merge, Operation::Revert]
    );
}

#[test]
fn formats_aligned_table() {
    let repo = |name: &str| Repo {
        name: name.into(),
        path: PathBuf::from(name),
    };
    let mut dirty = info(Some("origin/main"), Some((1, 0)));
    dirty.changes = 3;
    let rebasing = BranchInfo {
        head: Head::Detached("abc1234".into()),
        ..info(None, None)
    };
    let rows = vec![
        (
            repo("a"),
            Ok(RepoStatus {
                branch: dirty,
                operations: vec![],
            }),
        ),
        (
            repo("nested/b"),
            Ok(RepoStatus {
                branch: rebasing,
                operations: vec![Operation::Rebase(Some("feat".into()))],
            }),
        ),
        (
            repo("c"),
            Ok(RepoStatus {
                branch: BranchInfo {
                    head: Head::Detached("abc1234".into()),
                    ..info(None, None)
                },
                operations: vec![],
            }),
        ),
        (repo("d"), Err("not a git repository".into())),
    ];
    // Columns: name padded to 8, branch padded to the widest, 21 characters.
    let expected = [
        "a         main                   1 ahead of origin/main  3 uncommitted changes",
        "nested/b  feat                   no upstream  REBASING",
        "c         (detached at abc1234)  no upstream",
        "d         error: not a git repository",
    ];
    assert_eq!(
        format_table(&rows, &Style::plain()),
        expected.join("\n") + "\n"
    );
}
