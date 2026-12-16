//! Bash completion. The script tests need bash 4+ and git's bash completion;
//! they are skipped (with a note) when either is missing.

mod common;

use std::path::{Path, PathBuf};
use std::process::Command;

use common::{TempDir, git, init_repo};
use gitmux::completion::{merge_distinct, script};

#[test]
fn merge_keeps_first_occurrence_order() {
    assert_eq!(
        merge_distinct(["main\nfeature\n", "main\nhotfix\nfeature\n"]),
        ["main", "feature", "hotfix"]
    );
    assert!(merge_distinct(Vec::<&str>::new()).is_empty());
}

#[test]
fn only_bash_is_supported() {
    assert!(script("bash", None).is_some());
    assert!(script("fish", None).is_none());
}

#[test]
fn script_names_its_own_binary_quoted_for_bash() {
    let bash = script("bash", Some(Path::new("/my tools/it's/gitmux"))).unwrap();
    assert!(
        bash.contains(r"_gitmux_bin='/my tools/it'\''s/gitmux'"),
        "{bash}"
    );
}

fn git_completion_file() -> Option<PathBuf> {
    let from_env = std::env::var_os("GIT_COMPLETION_BASH").map(PathBuf::from);
    let known = [
        "/opt/homebrew/etc/bash_completion.d/git-completion.bash",
        "/usr/local/etc/bash_completion.d/git-completion.bash",
        "/usr/share/bash-completion/completions/git",
        "/usr/share/git/completion/git-completion.bash",
        "/Library/Developer/CommandLineTools/usr/share/git-core/git-completion.bash",
    ];
    from_env
        .into_iter()
        .chain(known.iter().map(PathBuf::from))
        .find(|p| p.is_file())
}

fn bash_is_modern() -> bool {
    Command::new("bash")
        .args(["-c", "(( BASH_VERSINFO[0] >= 4 ))"])
        .status()
        .is_ok_and(|s| s.success())
}

/// Completes each line in a fresh bash in `dir`, with gitmux on PATH, and
/// returns the sorted, distinct candidates per line.
fn complete(dir: &Path, lines: &[&str]) -> Option<Vec<Vec<String>>> {
    let bin_dir = Path::new(env!("CARGO_BIN_EXE_gitmux")).parent().unwrap();
    complete_with(
        dir,
        &format!(r#"export PATH="{}:$PATH""#, bin_dir.display()),
        lines,
    )
}

/// Like `complete`, with `setup` making the gitmux command available.
fn complete_with(dir: &Path, setup: &str, lines: &[&str]) -> Option<Vec<Vec<String>>> {
    let Some(git_completion) = git_completion_file() else {
        eprintln!("skipped: git bash completion not found (set GIT_COMPLETION_BASH)");
        return None;
    };
    if !bash_is_modern() {
        eprintln!("skipped: bash 4 or newer is needed");
        return None;
    }
    let mut test_script = format!(
        r#"
        {setup}
        source "{git_completion}"
        eval "$(gitmux --completion bash)"
        original=$(declare -f __git)
        t() {{
            COMP_LINE="$1"; COMP_POINT=${{#COMP_LINE}}
            read -ra COMP_WORDS <<<"$COMP_LINE"
            [[ $COMP_LINE == *" " ]] && COMP_WORDS+=("")
            COMP_CWORD=$(( ${{#COMP_WORDS[@]}} - 1 ))
            COMPREPLY=()
            _gitmux
            printf '%s\n' "${{COMPREPLY[@]}}" | sed 's/ *$//' | sort -u | paste -sd, -
        }}
        "#,
        git_completion = git_completion.display(),
    );
    for line in lines {
        test_script += &format!("t '{line}'\n");
    }
    test_script += "[[ $(declare -f __git) == \"$original\" ]] || echo '__git was not restored'\n";

    let out = common::isolate(
        Command::new("bash")
            .args(["--norc", "--noprofile", "-c", &test_script])
            .current_dir(dir),
    )
    .output()
    .unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(!text.contains("__git was not restored"), "{text}");
    Some(
        text.lines()
            .map(|l| {
                l.split(',')
                    .filter(|s| !s.is_empty())
                    .map(String::from)
                    .collect()
            })
            .collect(),
    )
}

fn workspace() -> TempDir {
    let t = TempDir::new();
    init_repo(&t.path().join("one"));
    init_repo(&t.path().join("nested/two"));
    git(&t.path().join("one"), &["branch", "only-in-one"]);
    git(&t.path().join("nested/two"), &["branch", "only-in-two"]);
    t
}

#[test]
fn completes_branches_from_all_or_selected_repositories() {
    let t = workspace();
    let Some(results) = complete(
        t.path(),
        &[
            "gitmux switch only",
            "gitmux -r one switch only",
            "gitmux -r one -r two -- rebase only",
            "gitmux -d 1 switch only",
        ],
    ) else {
        return;
    };
    assert_eq!(results[0], ["only-in-one", "only-in-two"]);
    assert_eq!(results[1], ["only-in-one"]);
    assert_eq!(results[2], ["only-in-one", "only-in-two"]);
    assert_eq!(results[3], ["only-in-one"]);
}

#[test]
fn completes_gitmux_options_repos_and_git_commands() {
    let t = workspace();
    let Some(results) = complete(
        t.path(),
        &[
            "gitmux --dep",
            "gitmux -r ",
            "gitmux -r one -r n",
            "gitmux swi",
            "gitmux fetch --pru",
        ],
    ) else {
        return;
    };
    assert_eq!(results[0], ["--depth"]);
    assert_eq!(results[1], ["nested/two", "one"]);
    assert_eq!(results[2], ["nested/two"]);
    assert_eq!(results[3], ["switch"]);
    assert_eq!(results[4], ["--prune", "--prune-tags"]);
}

#[test]
fn completes_sync_commands_options_and_branches() {
    let t = workspace();
    let one = t.path().join("one");
    git(
        t.path(),
        &["init", "-q", "--bare", "-b", "main", "remote.git"],
    );
    git(&one, &["remote", "add", "origin", "../remote.git"]);
    git(&one, &["push", "-q", "origin", "main", "only-in-one"]);
    let Some(results) = complete(
        t.path(),
        &[
            "gitmux sy",
            "gitmux sync ",
            "gitmux sync pull --d",
            "gitmux sync push -",
            "gitmux sync pull --from ",
            "gitmux sync pull -r ",
        ],
    ) else {
        return;
    };
    assert_eq!(results[0], ["sync"]);
    assert_eq!(results[1], ["pull", "push"]);
    assert_eq!(results[2], ["--default", "--depth", "--dry-run"]);
    assert_eq!(
        results[3],
        [
            "--depth",
            "--dry-run",
            "--repo",
            "--yes",
            "-d",
            "-n",
            "-r",
            "-y"
        ]
    );
    assert_eq!(results[4], ["main", "only-in-one"]);
    assert_eq!(results[5], ["nested/two", "one"]);
}

#[test]
fn completes_when_gitmux_is_only_an_alias() {
    let t = workspace();
    let setup = format!(
        "shopt -s expand_aliases\nalias gitmux='{}'",
        env!("CARGO_BIN_EXE_gitmux")
    );
    let Some(results) = complete_with(
        t.path(),
        &setup,
        &[
            "gitmux swi",
            "gitmux switch only",
            "gitmux -r ",
            "gitmux sync pull -r ",
        ],
    ) else {
        return;
    };
    assert_eq!(results[0], ["switch"]);
    assert_eq!(results[1], ["only-in-one", "only-in-two"]);
    assert_eq!(results[2], ["nested/two", "one"]);
    assert_eq!(results[3], ["nested/two", "one"]);
}
