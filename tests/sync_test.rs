//! Planning for `sync pull` and `sync push`, without git.

use gitmux::cli::Source;
use gitmux::status::Operation;
use gitmux::sync::{Facts, Step, Target, confirm, describe, plan_pull, plan_push, summary};

fn target(remote_branch: &str, ahead: u32, behind: u32) -> Target {
    Target {
        remote: Some("origin".into()),
        remote_branch: remote_branch.into(),
        ahead,
        behind,
        missing: false,
        is_upstream: true,
    }
}

fn facts(branch: &str, t: Target) -> Facts {
    Facts {
        branch: Some(branch.into()),
        default_branch: Some("main".into()),
        target: Ok(t),
        ..Facts::default()
    }
}

fn blocked_reason(step: Step) -> String {
    match step {
        Step::Blocked(why) => why,
        other => panic!("expected blocked, got {other:?}"),
    }
}

mod pull {
    use super::*;

    #[test]
    fn rebases_when_behind() {
        let f = facts("feature", target("main", 2, 3));
        assert_eq!(
            plan_pull(&f, &Source::Default, false),
            Step::Rebase {
                onto: "origin/main".into(),
                ahead: 2,
                behind: 3
            }
        );
    }

    #[test]
    fn up_to_date_when_not_behind() {
        let f = facts("feature", target("feature", 2, 0));
        assert!(matches!(
            plan_pull(&f, &Source::Upstream, false),
            Step::UpToDate(_)
        ));
    }

    #[test]
    fn uncommitted_changes_block_rebase_and_suggest_reset() {
        let mut f = facts("feature", target("feature", 0, 1));
        f.changes = 2;
        assert!(blocked_reason(plan_pull(&f, &Source::Upstream, false)).contains("--reset"));
    }

    #[test]
    fn uncommitted_changes_do_not_block_when_nothing_to_do() {
        let mut f = facts("feature", target("feature", 0, 0));
        f.changes = 2;
        assert!(matches!(
            plan_pull(&f, &Source::Upstream, false),
            Step::UpToDate(_)
        ));
    }

    #[test]
    fn reset_reports_what_is_discarded() {
        let mut f = facts("feature", target("feature", 2, 1));
        f.changes = 3;
        let step = plan_pull(&f, &Source::Upstream, true);
        assert_eq!(
            step,
            Step::Reset {
                to: "origin/feature".into(),
                lost_commits: 2,
                lost_changes: 3,
                behind: 1
            }
        );
        assert!(step.needs_confirmation());
        let (text, _) = describe(&step);
        assert!(
            text.contains("DISCARDS 2 local commits and 3 uncommitted changes"),
            "{text}"
        );
    }

    #[test]
    fn reset_is_a_no_op_when_identical() {
        let f = facts("feature", target("feature", 0, 0));
        assert!(matches!(
            plan_pull(&f, &Source::Upstream, true),
            Step::UpToDate(_)
        ));
    }

    #[test]
    fn rebase_needs_no_confirmation() {
        let f = facts("feature", target("main", 0, 1));
        assert!(!plan_pull(&f, &Source::Default, false).needs_confirmation());
    }

    #[test]
    fn from_skips_default_branch_unless_selected() {
        let develop = Source::Branch("develop".into());
        let mut f = facts("main", target("develop", 0, 1));
        assert!(matches!(plan_pull(&f, &develop, false), Step::Skipped(_)));
        f.selected = true;
        assert!(matches!(
            plan_pull(&f, &develop, false),
            Step::Rebase { .. }
        ));
    }

    #[test]
    fn from_the_default_branch_updates_repos_on_it() {
        let f = facts("main", target("main", 0, 1));
        assert!(matches!(
            plan_pull(&f, &Source::Branch("main".into()), false),
            Step::Rebase { .. }
        ));
    }

    #[test]
    fn from_blocks_when_default_branch_unknown() {
        let mut f = facts("main", target("develop", 0, 1));
        f.default_branch = None;
        assert!(
            blocked_reason(plan_pull(&f, &Source::Branch("develop".into()), false)).contains("-r")
        );
    }

    #[test]
    fn problems_that_block() {
        let mut f = facts("feature", target("main", 0, 1));
        f.fetch_error = Some("could not read from remote".into());
        assert!(blocked_reason(plan_pull(&f, &Source::Default, false)).contains("fetch failed"));

        let mut f = facts("feature", target("main", 0, 1));
        f.operations = vec![Operation::Rebase(Some("feature".into()))];
        assert!(blocked_reason(plan_pull(&f, &Source::Default, false)).contains("in progress"));

        let mut f = facts("feature", target("main", 0, 1));
        f.branch = None;
        assert!(blocked_reason(plan_pull(&f, &Source::Default, false)).contains("detached"));

        let mut f = facts("feature", target("main", 0, 1));
        f.target = Err("no upstream; use --default or --from <branch>".into());
        assert!(blocked_reason(plan_pull(&f, &Source::Upstream, false)).contains("no upstream"));
    }
}

mod push {
    use super::*;

    #[test]
    fn default_branch_is_never_pushed() {
        let f = facts("main", target("main", 3, 0));
        assert!(matches!(plan_push(&f), Step::Skipped(_)));
    }

    #[test]
    fn unknown_default_branch_blocks() {
        let mut f = facts("feature", target("feature", 1, 0));
        f.default_branch = None;
        assert!(matches!(plan_push(&f), Step::Blocked(_)));
    }

    #[test]
    fn pushes_ahead_and_force_pushes_diverged() {
        let ahead = plan_push(&facts("feature", target("feature", 2, 0)));
        assert!(matches!(ahead, Step::Push { .. }) && ahead.needs_confirmation());
        assert!(!describe(&ahead).0.contains("FORCE"));

        let diverged = plan_push(&facts("feature", target("feature", 2, 1)));
        assert!(
            describe(&diverged)
                .0
                .starts_with("FORCE push to origin/feature: replaces 1 remote commit")
        );
    }

    #[test]
    fn new_branch() {
        let mut t = target("feature", 4, 0);
        t.missing = true;
        t.is_upstream = false;
        let step = plan_push(&facts("feature", t));
        assert!(
            describe(&step)
                .0
                .starts_with("push new branch to origin/feature")
        );
    }

    #[test]
    fn up_to_date_or_behind() {
        assert!(matches!(
            plan_push(&facts("feature", target("feature", 0, 0))),
            Step::UpToDate(_)
        ));
        let behind = plan_push(&facts("feature", target("feature", 0, 2)));
        assert!(blocked_reason(behind).contains("sync pull"));
    }

    #[test]
    fn unfinished_rebase_blocks() {
        let mut f = facts("feature", target("feature", 2, 1));
        f.operations = vec![Operation::Rebase(None)];
        assert!(matches!(plan_push(&f), Step::Blocked(_)));
    }
}

#[test]
fn confirmation_needs_an_explicit_yes() {
    for (answer, expected) in [
        ("y\n", true),
        ("YES\n", true),
        (" y \n", true),
        ("\n", false),
        ("n\n", false),
        ("", false),
        ("yep\n", false),
    ] {
        let mut out = Vec::new();
        assert_eq!(
            confirm("Go?", &mut answer.as_bytes(), &mut out),
            expected,
            "{answer:?}"
        );
        assert_eq!(String::from_utf8(out).unwrap(), "Go? [y/N] ");
    }
}

#[test]
fn summary_leaves_out_zeros() {
    assert_eq!(summary(3, 3, 0, 0, 0), "3 repositories: 3 done\n");
    assert_eq!(
        summary(4, 1, 1, 1, 1),
        "4 repositories: 1 done, 1 conflict, 1 failed, 1 blocked\n"
    );
    assert_eq!(
        summary(1, 0, 2, 0, 0),
        "1 repository: 0 done, 2 conflicts\n"
    );
}
