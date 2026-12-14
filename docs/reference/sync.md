# Sync

[Back to contents](../index.md)

`gitmux sync` keeps feature branches up to date across repositories:

- `gitmux sync pull` brings changes in, by rebasing (or, if you ask, by a hard reset).
- `gitmux sync push` sends the result back, force-pushing feature branches
  but never the default branch.

Both start by fetching, then show a **plan** with one line per repository,
then carry it out. They never stash: a repository that can't be synced
safely is listed as *blocked*, with the reason and what you can do.

```
gitmux [OPTIONS] sync pull [--default | --from <BRANCH>] [--reset] [-y] [-n] [-r NAME]... [-d N]
gitmux [OPTIONS] sync push [-y] [-n] [-r NAME]... [-d N]
```

## sync pull

Rebases each repository's current branch, keeping your local commits on top.

| Option | Rebases onto |
|--------|--------------|
| *(none)* | The branch's upstream, e.g. `feature/x` onto `origin/feature/x`. |
| `--default` | Each repository's default branch (`origin/main`, `origin/master`, ...). The default is found per repository, so mixed `main` and `master` repositories work. |
| `--from <BRANCH>` | That branch on the remote, e.g. `--from develop` means `origin/develop`. A full name such as `--from upstream/main` also works, and that remote is fetched too. |

| Option | Meaning |
|--------|---------|
| `--reset` | Instead of rebasing, **hard reset** to the branch above. This **discards local commits and uncommitted changes** (untracked files are kept). Asks first. Not allowed with `--default`. |
| `-y`, `--yes` | Don't ask for confirmation. |
| `-n`, `--dry-run` | Show the plan and stop. |

Example:

```console
$ gitmux sync pull --default
Fetching 5 repositories...

clash   feature/c  rebase onto origin/main: 1 new commit, 1 local commit replayed
dirty   feature/b  blocked: 1 uncommitted change; commit or stash them, or use --reset to discard them
feat    feature/a  rebase onto origin/main: 1 new commit, 1 local commit replayed
onmain  main       fast-forward to origin/main (1 new commit)
seed    main       up to date with origin/main

clash   feature/c  conflict; resolve it, then: gitmux -r clash -- rebase --continue (or --abort)
    CONFLICT (content): Merge conflict in f
feat    feature/a  rebased onto origin/main
onmain  main       fast-forwarded to origin/main

5 repositories: 2 done, 1 conflict, 1 blocked
```

A plain rebase doesn't ask for confirmation, because it can't lose work: if
it goes wrong, `git rebase --abort` or the reflog gets you back.

### Repositories on the default branch with --from

`--from develop` would rebase a repository sitting on `main` onto `develop`,
which is rarely what you want. So those repositories are **skipped** unless
you name them with `-r`:

```console
$ gitmux sync pull --from develop
...
api     feature/login  rebase onto origin/develop: 2 new commits, 1 local commit replayed
tools   main           skipped: on the default branch; name it with -r to rebase it onto origin/develop

$ gitmux -r tools sync pull --from develop      # include it on purpose
```

When the `--from` branch *is* the default branch (`--from main`),
repositories on `main` are simply updated.

### Resetting

```console
$ gitmux -r dirty sync pull --from main --reset
Fetching 1 repository...

dirty  feature/b  RESET to origin/main, DISCARDS 1 local commit and 1 uncommitted change

Reset 1 repository? [y/N] y

dirty  feature/b  reset to origin/main

1 repository: 1 done
```

The plan says exactly what each reset throws away. Only `y` or `yes`
continues; anything else (including just Enter) stops with nothing changed.

`--reset --default` is refused: rebasing onto the default branch always
keeps your local changes. To reset to the default branch, name it:
`--from main --reset`.

## sync push

Pushes each repository's current branch to its upstream, except the default
branch, which is never pushed.

```console
$ gitmux sync push
Fetching 5 repositories...

clash   feature/c  FORCE push to origin/feature/c: replaces 1 remote commit with 2 local commits
dirty   feature/b  push new branch to origin/feature/b (1 commit)
feat    feature/a  push 1 commit to origin/feature/a
onmain  main       skipped: default branch, not pushed
seed    main       skipped: default branch, not pushed

Push 3 branches? [y/N]
```

- **Force pushes** (after a rebase) use `--force-with-lease --force-if-includes`.
  If someone else has pushed to your branch since you last integrated it, the
  push is **rejected**, not overwritten. That holds even though gitmux
  fetches just before pushing: `--force-if-includes` is what makes it hold.
  Run `gitmux sync pull` to take their commits in, then push again.
- **New branches** are pushed with `--set-upstream`, so they track the remote
  from then on.
- **Branches behind their upstream** with nothing new are blocked rather than
  pushed, because pushing would remove the remote commits.
- Pushes run one repository at a time on the terminal, so credential prompts work.

Every push asks for confirmation (use `-y` to skip), and `-n` shows the plan only.

## Blocked repositories

Neither command stashes or guesses. These are reported as `blocked:` and
left untouched:

| Reason | What to do |
|--------|------------|
| uncommitted changes (pull) | Commit or stash them, or use `--reset` to discard them. |
| a rebase, merge, cherry-pick, ... in progress | Finish or abort it, e.g. `gitmux -r NAME -- rebase --continue`. |
| detached HEAD | Switch to a branch. |
| fetch failed | Check the remote and your network or credentials. |
| no upstream (pull without options) | Use `--default` or `--from <branch>`, or set an upstream. |
| upstream is gone | The remote branch was deleted. Use `--default` or `--from`. |
| no branch `X` on origin (`--from X`) | Check the name; `gitmux fetch` first if it is new. |
| cannot tell the default branch | The remote doesn't say what its default branch is. Use `--from <branch>`, or for `--from`, name the repository with `-r`. |
| behind with nothing new to push (push) | Run `gitmux sync pull` first. |

## Confirmation and scripts

`sync pull --reset` and `sync push` always show the plan first and ask
`[y/N]`. Plain rebases don't ask.

- `-y` / `--yes` skips the question, for scripts.
- If input is not a terminal (a pipe, a CI job) and `-y` was not given,
  nothing is changed and the exit code is 1.
- `-n` / `--dry-run` never changes anything.

## Results and exit code

After the plan is carried out, each changed repository gets a result line,
followed by a summary such as `4 repositories: 2 done, 1 conflict, 1 blocked`.
The exit code is 0 only if nothing failed, conflicted or was blocked.
Repositories that were *skipped* on purpose (the default branch on push, or
with `--from`) don't count as problems.

## Fetching

Each repository's remote is fetched before planning: the branch's remote, or
else `origin`, or else the only remote. With `--from upstream/main`, the
`upstream` remote is fetched too. Fetches run in parallel; put `-s` before
`sync` (`gitmux -s sync pull`) to fetch one at a time, for example when your
SSH key asks for a passphrase.
