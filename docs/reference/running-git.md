# Running git commands

[Back to contents](../index.md)

Anything after the gitmux options is run as a git command in every
repository (see [How arguments are read](options.md#how-arguments-are-read)):

```console
$ gitmux switch -c feature/login
==> api
Switched to a new branch 'feature/login'

==> services/web
Switched to a new branch 'feature/login'

==> tools
fatal: a branch named 'feature/login' already exists

3 repositories: 2 ok, 1 failed (tools)
```

Each repository's output comes after a `==> name` header. The last line
summarises the results, and the exit code is 1 if git failed anywhere.

Commands you'll use most:

```sh
gitmux fetch                          # fetch everywhere (in parallel)
gitmux fetch --prune                  # ... and remove deleted remote branches
gitmux switch feature/x               # switch everywhere
gitmux switch -c feature/x            # create and switch everywhere
gitmux pull --rebase origin master    # pull with rebase from origin/master
gitmux rebase origin/master           # rebase onto origin/master
gitmux reset --hard origin/master     # reset to origin/master (no confirmation!)
gitmux -- status -sb                  # short status from git itself
```

These are plain git commands, so git's usual rules apply. For example,
`gitmux rebase origin/master` fails in repositories whose default branch is
`main`, and `gitmux reset --hard` discards local work **without asking**.
For rebasing feature branches and pushing them, [`gitmux sync`](sync.md)
works out the right branch for each repository and asks before risky steps.

## Selecting repositories

`-r NAME` limits the command to that repository; repeat it for more:

```sh
gitmux -r api reset --hard origin/main
gitmux -r api -r services/web switch main
gitmux -r web -- log --oneline -3        # 'web' is enough if it is unique
```

If a name matches nothing, or a folder name matches several repositories
(`a/app` and `b/app`), gitmux lists the candidates and runs nothing.

## Parallel or sequential

| Mode | Used for | Output | Input |
|------|----------|--------|-------|
| Parallel (up to 8 at once) | `fetch`, or any command with `-p` | Collected, printed per repository as each finishes | None: git cannot ask questions |
| Sequential | Everything else, or any command with `-s` | Live, straight to the terminal | Works: editors, prompts, pagers |

```sh
gitmux -p pull --ff-only          # quick pulls in parallel
gitmux -s fetch                   # fetch one at a time
```

Use sequential mode for anything that may ask for input: an editor (for
example `commit` without `-m`), a password, or an SSH key passphrase when no
SSH agent is running. In parallel mode those may fail or hang.

In parallel mode git's output is captured rather than shown on a terminal,
so gitmux asks git for colour explicitly when your terminal supports it.
Set `NO_COLOR=1` to turn colour off.
