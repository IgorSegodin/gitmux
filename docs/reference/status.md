# Status

[Back to contents](../index.md)

Run `gitmux` with no git command to see one line per repository:

```console
$ gitmux
api            feature/login          2 ahead of origin/feature/login
billing        feature/invoices       1 ahead, 3 behind origin/feature/invoices  2 uncommitted changes
services/web   main                   1 behind origin/main
services/auth  feature/tokens         no upstream
tools          main                   up to date with origin/main
legacy         (detached at 4f2c1ab)  no upstream
reports        feature/export         upstream origin/feature/export is gone
shared         feature/types          no upstream  1 uncommitted change  REBASING
```

The columns are the repository name, the branch, how the branch relates to
its upstream, and then any warnings.

The usual options apply, for example `gitmux -r api -r tools` or `gitmux -d 3`.

## Branch

| Shown | Meaning |
|-------|---------|
| `main`, `feature/login` | The current branch. |
| `(detached at 4f2c1ab)` | No branch is checked out (detached HEAD) at that commit. |
| a branch, with `REBASING` | During a rebase git is detached, so gitmux shows the branch being rebased. |

## Upstream

| Shown | Meaning |
|-------|---------|
| `up to date with origin/main` | Same commits as the upstream. |
| `2 ahead of origin/main` | 2 local commits that are not on the upstream. |
| `3 behind origin/main` | 3 upstream commits that you don't have yet. |
| `1 ahead, 3 behind origin/main` | Both: the branches have diverged. A rebase (and then a force push) is needed. |
| `no upstream` | The branch doesn't track a remote branch. |
| `upstream origin/x is gone` | The branch tracks `origin/x`, but that no longer exists. It was usually deleted after merging; you see this after `gitmux fetch --prune`. |

**Ahead and behind compare with the last fetch.** `gitmux` doesn't contact
the remote, so it's fast but can be out of date. Run `gitmux fetch` first
for a current picture.

## Warnings

| Shown | Meaning |
|-------|---------|
| `3 uncommitted changes` | Files that are changed, staged or untracked. |
| `REBASING` | A rebase stopped part-way, usually at a conflict. |
| `MERGING` | A merge stopped at a conflict. |
| `CHERRY-PICKING`, `REVERTING` | A cherry-pick or revert stopped at a conflict. |
| `APPLYING PATCHES` | A `git am` stopped part-way. |
| `BISECTING` | A `git bisect` session is running. |

To finish or abandon one, run the git command in that repository, for
example `gitmux -r shared -- rebase --continue` or
`gitmux -r shared -- rebase --abort`.

If git can't read a repository, its line shows `error:` and git's message.
