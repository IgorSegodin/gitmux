use gitmux::cli::{Action, DEFAULT_DEPTH, Mode, parse};

fn strings(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

#[test]
fn no_args_is_status() {
    let opts = parse(Vec::<String>::new()).unwrap();
    assert_eq!(opts.action, Action::Status);
    assert_eq!(opts.depth, DEFAULT_DEPTH);
    assert!(opts.repos.is_empty());
    assert!(!opts.include_current);
}

#[test]
fn first_non_option_starts_the_git_command() {
    let opts = parse(["fetch", "--prune"]).unwrap();
    assert_eq!(opts.action, Action::Run(strings(&["fetch", "--prune"])));
}

#[test]
fn options_after_the_git_command_go_to_git() {
    let opts = parse(["switch", "-c", "feature", "-r", "x", "-h"]).unwrap();
    assert_eq!(
        opts.action,
        Action::Run(strings(&["switch", "-c", "feature", "-r", "x", "-h"]))
    );
    assert!(opts.repos.is_empty());
}

#[test]
fn repo_is_repeatable_and_accepts_both_spellings() {
    let opts = parse([
        "-r",
        "a",
        "--repo",
        "b",
        "--repo=c",
        "reset",
        "--hard",
        "origin/master",
    ])
    .unwrap();
    assert_eq!(opts.repos, strings(&["a", "b", "c"]));
    assert_eq!(
        opts.action,
        Action::Run(strings(&["reset", "--hard", "origin/master"]))
    );
}

#[test]
fn double_dash_passes_everything_after_it() {
    let opts = parse(["-r", "a", "--", "--no-pager", "log"]).unwrap();
    assert_eq!(opts.action, Action::Run(strings(&["--no-pager", "log"])));
}

#[test]
fn double_dash_needs_a_command() {
    assert!(parse(["--"]).is_err());
}

#[test]
fn depth_must_be_positive() {
    assert_eq!(parse(["-d", "3"]).unwrap().depth, 3);
    assert_eq!(parse(["--depth=1"]).unwrap().depth, 1);
    assert!(parse(["-d", "0"]).is_err());
    assert!(parse(["-d", "x"]).is_err());
    assert!(parse(["-d"]).is_err());
}

#[test]
fn dash_c_explains_the_alternative() {
    let err = parse(["-r", "a", "-c", "reset"]).unwrap_err();
    assert!(err.0.contains("--"), "{err}");
}

#[test]
fn unknown_options_are_rejected() {
    assert!(parse(["--prune"]).is_err());
}

#[test]
fn help_and_version() {
    assert_eq!(parse(["-h"]).unwrap().action, Action::Help);
    assert_eq!(parse(["--help"]).unwrap().action, Action::Help);
    assert_eq!(parse(["--list-repos", "-h"]).unwrap().action, Action::Help);
    assert_eq!(parse(["-V"]).unwrap().action, Action::Version);
}

#[test]
fn only_one_action_at_a_time() {
    assert!(parse(["--list-repos", "--list-paths"]).is_err());
    assert!(parse(["--list-repos", "fetch"]).is_err());
}

#[test]
fn completion_actions() {
    assert_eq!(
        parse(["--completion", "bash"]).unwrap().action,
        Action::Completion("bash".into())
    );
    let opts = parse([
        "-r",
        "a",
        "--complete-git",
        "--",
        "for-each-ref",
        "--format=%(refname)",
    ])
    .unwrap();
    assert_eq!(
        opts.action,
        Action::CompleteGit(strings(&["for-each-ref", "--format=%(refname)"]))
    );
    assert_eq!(opts.repos, strings(&["a"]));
}

#[test]
fn parallel_mode() {
    let fetch = strings(&["fetch"]);
    let pull = strings(&["pull"]);
    assert!(Mode::Auto.is_parallel(&fetch));
    assert!(!Mode::Auto.is_parallel(&pull));
    assert!(Mode::Parallel.is_parallel(&pull));
    assert!(!Mode::Sequential.is_parallel(&fetch));
    assert_eq!(parse(["-p", "pull"]).unwrap().mode, Mode::Parallel);
    assert_eq!(parse(["-s", "fetch"]).unwrap().mode, Mode::Sequential);
}

mod sync {
    use gitmux::cli::{Action, Source, SyncCommand, SyncOptions, parse};

    fn sync(args: &[&str]) -> SyncOptions {
        match parse(args.iter().copied()).unwrap().action {
            Action::Sync(s) => s,
            other => panic!("expected sync, got {other:?}"),
        }
    }

    fn pull(source: Source, reset: bool) -> SyncCommand {
        SyncCommand::Pull { source, reset }
    }

    #[test]
    fn pull_sources() {
        assert_eq!(
            sync(&["sync", "pull"]).command,
            pull(Source::Upstream, false)
        );
        assert_eq!(
            sync(&["sync", "pull", "--default"]).command,
            pull(Source::Default, false)
        );
        assert_eq!(
            sync(&["sync", "pull", "--from", "develop"]).command,
            pull(Source::Branch("develop".into()), false)
        );
        assert_eq!(
            sync(&["sync", "pull", "--from=upstream/main", "--reset"]).command,
            pull(Source::Branch("upstream/main".into()), true)
        );
        assert_eq!(
            sync(&["sync", "pull", "--reset"]).command,
            pull(Source::Upstream, true)
        );
    }

    #[test]
    fn push_and_shared_flags() {
        let s = sync(&["sync", "push", "-y", "--dry-run"]);
        assert_eq!(s.command, SyncCommand::Push);
        assert!(s.yes && s.dry_run);
        let s = sync(&["sync", "pull"]);
        assert!(!s.yes && !s.dry_run);
    }

    #[test]
    fn repo_options_before_or_after() {
        let opts = parse(["-r", "a", "sync", "pull", "-r", "b", "-d", "3"]).unwrap();
        assert_eq!(opts.repos, ["a", "b"]);
        assert_eq!(opts.depth, 3);
    }

    #[test]
    fn invalid_combinations() {
        for args in [
            &["sync"][..],
            &["sync", "fetch"],
            &["sync", "pull", "--default", "--from", "x"],
            &["sync", "pull", "--default", "--reset"],
            &["sync", "push", "--reset"],
            &["sync", "push", "--from", "x"],
            &["sync", "pull", "--from"],
            &["sync", "pull", "--bogus"],
        ] {
            assert!(
                parse(args.iter().copied()).is_err(),
                "{args:?} should be rejected"
            );
        }
    }

    #[test]
    fn double_dash_sends_sync_to_git() {
        let opts = parse(["--", "sync", "pull"]).unwrap();
        assert_eq!(opts.action, Action::Run(vec!["sync".into(), "pull".into()]));
    }
}
