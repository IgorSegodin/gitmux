# Use cases

[Back to contents](index.md)

Worked examples of everyday tasks. Each one links to the reference page with
the details.

1. [Start the day: see where everything stands](#1-start-the-day-see-where-everything-stands)
2. [Start a feature in several repositories](#2-start-a-feature-in-several-repositories)
3. [Bring feature branches up to date with the default branch, then push](#3-bring-feature-branches-up-to-date-with-the-default-branch-then-push)
4. [Pick up a colleague's changes to your feature branch](#4-pick-up-a-colleagues-changes-to-your-feature-branch)
5. [Throw away local work and match the remote](#5-throw-away-local-work-and-match-the-remote)
6. [Rebase onto a release or develop branch](#6-rebase-onto-a-release-or-develop-branch)
7. [Tidy up after feature branches are merged](#7-tidy-up-after-feature-branches-are-merged)
8. [Use gitmux from a script](#8-use-gitmux-from-a-script)
9. [Work in a deeper or unusual folder layout](#9-work-in-a-deeper-or-unusual-folder-layout)

---

## 1. Start the day: see where everything stands

```console
$ gitmux fetch --prune
$ gitmux
api            feature/login   2 ahead, 1 behind origin/feature/login
services/web   main            4 behind origin/main
tools          main            up to date with origin/main  1 uncommitted change
```

`gitmux` on its own compares with the last fetch, so fetch first. Here `api`
has diverged from its remote branch, `services/web` needs a pull, and `tools`
has uncommitted work.

See [Status](reference/status.md).

## 2. Start a feature in several repositories

The feature touches `api` and `services/web` only:

```sh
gitmux -r api -r web switch main
gitmux -r api -r web pull --ff-only
gitmux -r api -r web switch -c feature/login
```

After some commits, publish the new branches. `sync push` sets their upstream:

```console
$ gitmux sync push
...
api           feature/login  push new branch to origin/feature/login (3 commits)
services/web  feature/login  push new branch to origin/feature/login (1 commit)
tools         main           skipped: default branch, not pushed

Push 2 branches? [y/N] y
```

See [Selecting repositories](reference/running-git.md#selecting-repositories)
and [sync push](reference/sync.md#sync-push).

## 3. Bring feature branches up to date with the default branch, then push

Some repositories are on a feature branch and some on the default branch.
You want every feature branch rebased onto the latest default branch,
keeping your local commits:

```console
$ gitmux sync pull --default
Fetching 4 repositories...

api           feature/login  rebase onto origin/main: 5 new commits, 3 local commits replayed
billing       feature/pay    blocked: 2 uncommitted changes; commit or stash them, or use --reset to discard them
services/web  feature/login  rebase onto origin/master: 2 new commits, 1 local commit replayed
tools         main           fast-forward to origin/main (1 new commit)

api           feature/login  conflict; resolve it, then: gitmux -r api -- rebase --continue (or --abort)
    CONFLICT (content): Merge conflict in src/auth.rs
services/web  feature/login  rebased onto origin/master
tools         main           fast-forwarded to origin/main

4 repositories: 2 done, 1 conflict, 1 blocked
```

Each repository's own default branch is used (`main` in one, `master` in
another). Repositories already on the default branch are simply brought up
to date.

Deal with what's left over:

```sh
# billing: commit the work in progress (or stash it yourself), then run again
gitmux -r billing -- commit -am "WIP"
gitmux -r billing sync pull --default

# api: fix the conflict in your editor, then
gitmux -r api -- add src/auth.rs
gitmux -r api -- rebase --continue
```

Then push the rebased feature branches. The default branch is never pushed:

```console
$ gitmux sync push
Fetching 4 repositories...

api           feature/login  FORCE push to origin/feature/login: replaces 3 remote commits with 8 local commits
billing       feature/pay    FORCE push to origin/feature/pay: replaces 2 remote commits with 6 local commits
services/web  feature/login  FORCE push to origin/feature/login: replaces 1 remote commit with 3 local commits
tools         main           skipped: default branch, not pushed

Push 3 branches? [y/N] y
```

See [sync pull](reference/sync.md#sync-pull).

## 4. Pick up a colleague's changes to your feature branch

A colleague pushed to `feature/login` in some repositories. Rebase your
local commits on top of theirs:

```sh
gitmux sync pull          # onto each branch's upstream, e.g. origin/feature/login
```

If you forget and run `gitmux sync push` first, the force push is
**rejected** rather than overwriting their commits:

```
api  feature/login  failed: push rejected; if the remote has new commits, run gitmux sync pull first
```

See [sync push](reference/sync.md#sync-push).

## 5. Throw away local work and match the remote

An experiment went nowhere and you want the remote's version back. Look
first with a dry run:

```console
$ gitmux sync pull --reset -n
Fetching 3 repositories...

api           feature/login  RESET to origin/feature/login, DISCARDS 2 local commits and 1 uncommitted change
services/web  feature/login  RESET to origin/feature/login (1 new commit), nothing discarded
tools         main           already at origin/main

Dry run: nothing changed.
```

Then run it for real and answer `y`, or limit it to one repository:

```sh
gitmux -r api sync pull --reset
```

To reset to the default branch rather than the upstream, name it:
`gitmux sync pull --from main --reset`. Untracked files are kept.

The plain-git equivalent, `gitmux reset --hard origin/main`, works too but
doesn't ask, and fails where the branch has another name.

See [Resetting](reference/sync.md#resetting).

## 6. Rebase onto a release or develop branch

Feature branches should go on top of `develop`, not the default branch:

```console
$ gitmux sync pull --from develop
...
api     feature/login  rebase onto origin/develop: 4 new commits, 3 local commits replayed
tools   main           skipped: on the default branch; name it with -r to rebase it onto origin/develop
```

Repositories on their default branch are left alone unless you name them:

```sh
gitmux -r tools sync pull --from develop
```

A branch on another remote works as well, and that remote is fetched first:

```sh
gitmux sync pull --from upstream/main
```

See [Repositories on the default branch with --from](reference/sync.md#repositories-on-the-default-branch-with---from).

## 7. Tidy up after feature branches are merged

Once the pull requests are merged and the remote branches deleted:

```console
$ gitmux fetch --prune
$ gitmux
api           feature/login  upstream origin/feature/login is gone
services/web  feature/login  upstream origin/feature/login is gone
tools         main           up to date with origin/main
```

Go back to the default branch and update it. Where the default branch has
different names, select the repositories:

```sh
gitmux -r api switch main
gitmux -r services/web switch master
gitmux sync pull --default
gitmux -r api -r services/web branch -d feature/login
```

## 8. Use gitmux from a script

Exit codes and the `-y` / `-n` flags make gitmux usable without a person
watching:

```sh
#!/usr/bin/env bash
set -e
cd ~/workspace

# Update everything; stop if any repository needs attention.
if ! gitmux sync pull --default; then
    echo "Some repositories need attention; see above." >&2
    exit 1
fi

# Push feature branches without asking.
gitmux sync push -y
```

- Without a terminal and without `-y`, `--reset` and `push` change nothing
  and exit with 1, so a script can't do a risky step by accident.
- `gitmux --list-paths` gives you the repository paths for your own loops:

```sh
gitmux --list-paths | while read -r repo; do
    du -sh "$repo/.git"
done
```

See [Exit status](reference/options.md#exit-status) and
[Confirmation and scripts](reference/sync.md#confirmation-and-scripts).

## 9. Work in a deeper or unusual folder layout

```sh
gitmux -d 3                   # repositories up to three levels down
gitmux -d 1 fetch             # direct subfolders only
gitmux --include-current      # also the current folder, shown as "."
gitmux --list-repos           # check which repositories are in scope
```

If two repositories have the same folder name (`client/app` and
`server/app`), use the full name with `-r`: `gitmux -r server/app pull`.

See [Finding repositories](reference/options.md#finding-repositories).
