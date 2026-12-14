# gitmux documentation

gitmux runs git in every repository below the current folder. It's for
workspaces where several related repositories sit side by side and you
usually want to do the same thing to all of them: check where they stand,
fetch, switch branch, rebase feature branches, push.

```console
$ gitmux                          # where does every repository stand?
api           feature/login  2 ahead of origin/feature/login
services/web  main           1 behind origin/main
tools         main           up to date with origin/main  1 uncommitted change

$ gitmux fetch --prune            # any git command, in every repository
$ gitmux -r api switch main       # ... or only in the ones you name
$ gitmux sync pull --default      # rebase all feature branches onto their default branch
$ gitmux sync push                # force-with-lease push of the rebased feature branches
```

## Contents

| Page | What it covers |
|------|----------------|
| [Installation](installation.md) | Building, installing, turning on autocomplete |
| [Options](reference/options.md) | Every flag, how arguments are read, which repositories are found, exit codes |
| [Status](reference/status.md) | What `gitmux` with no arguments shows, and what each message means |
| [Running git commands](reference/running-git.md) | Passing any git command to every repository, selecting repositories, parallel and sequential runs |
| [Sync](reference/sync.md) | `gitmux sync pull` and `gitmux sync push`: rebasing, resetting and pushing feature branches safely |
| [Autocomplete](reference/completion.md) | How bash completion works and what it completes |
| [Use cases](use-cases.md) | Worked examples of everyday tasks |

## The main ideas

- **Which repositories:** folders up to two levels below the current folder
  that contain `.git`. The current folder itself is not used. See
  [Finding repositories](reference/options.md#finding-repositories).
- **Everything else goes to git:** the first word that isn't a gitmux option
  starts the git command, and that command is passed on unchanged. `sync` is
  the only command gitmux handles itself.
- **Nothing risky without asking:** `sync pull --reset` and `sync push` show
  a plan and wait for `y`. Nothing is stashed: repositories that can't be
  synced safely are listed as *blocked*, with the reason.
