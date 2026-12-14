# gitmux

Run git in every repository below the current folder.

If your work spans several repositories that sit side by side in one
workspace folder, gitmux lets you treat them as one: see where each one
stands, run the same git command in all of them, and keep feature branches
rebased and pushed, with a single command each time.

```console
$ gitmux
api           feature/login  2 ahead, 1 behind origin/feature/login
services/web  main           4 behind origin/main
tools         main           up to date with origin/main  1 uncommitted change

$ gitmux fetch --prune                 # any git command, in every repository
$ gitmux -r api switch -c feature/x    # ... or only in the ones you name
$ gitmux sync pull --default           # rebase feature branches onto each repo's default branch
$ gitmux sync push                     # force-with-lease push them (never the default branch)
```

## What it can do

- **Status at a glance:** for each repository, its branch, whether it is
  ahead of or behind its upstream, a missing or deleted upstream,
  uncommitted changes, and any unfinished rebase, merge, cherry-pick and so on.
- **Any git command, everywhere:** everything after gitmux's own options goes
  to git unchanged. `fetch` runs in parallel; other commands run one
  repository at a time, so editors and prompts still work.
- **Choose repositories:** `-r` picks particular repositories, and `-d` sets
  how many folder levels down to search (2 by default).
- **Sync feature branches safely:** `sync pull` rebases onto the upstream,
  the default branch or any branch you name, or hard resets to it if you ask.
  `sync push` force-pushes feature branches with `--force-with-lease`. They
  never stash. Anything that can't be done safely is reported with the
  reason, and anything that could lose work asks first.
- **Autocomplete:** bash completion built on git's own, with branch names
  merged across all repositories.

## Install

```sh
cargo install --path .
echo 'eval "$(gitmux --completion bash)"' >> ~/.bashrc
```

Needs git 2.30+; autocomplete needs bash 4+ and git's bash completion.
Details: [Installation](docs/installation.md).

## Documentation

Start at **[docs/index.md](docs/index.md)**, or go straight to:

- [Options](docs/reference/options.md): every flag, and which repositories are found
- [Status](docs/reference/status.md): what each message means
- [Running git commands](docs/reference/running-git.md): selecting repositories, parallel and sequential runs
- [Sync](docs/reference/sync.md): `sync pull` and `sync push`
- [Autocomplete](docs/reference/completion.md)
- [Use cases](docs/use-cases.md): worked examples

`gitmux --help` gives a summary in the terminal.

## Development

Sources are in `src/`, tests in `tests/`. Run them with `cargo test`.
