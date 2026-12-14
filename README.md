# gitmux

Run git in every repository below the current folder.

```console
$ gitmux                                  # status of every repository
conflict      main       no upstream  1 uncommitted change  REBASING
nested/repo2  feature/x  2 ahead of origin/feature/x
repo1         main       up to date with origin/main

$ gitmux fetch --prune                    # in every repository (in parallel)
$ gitmux switch -c feature/x
$ gitmux -r repo1 reset --hard origin/master
$ gitmux -r repo1 -r repo2 -- log --oneline -3
```

Repositories are searched two folder levels down (`-d N` to change). The
current folder is ignored unless `--include-current` is given. See
`gitmux --help` for everything.

## Install

```sh
cargo install --path .
echo 'eval "$(gitmux --completion bash)"' >> ~/.bashrc
```

Completion needs git's own bash completion to be installed (it is reused
rather than duplicated). With a single `-r` it behaves exactly like git's
completion in that repository; otherwise branches, remotes and tags are
merged from all repositories.

## Design notes

- **No `-c`.** The git command starts at the first word that is not a gitmux
  option, so `-c` is not needed (and would clash with git's own `-c`). Use
  `--` before commands that start with `-`.
- **Parallel or sequential.** `fetch` runs in parallel (up to 8 at a time,
  output printed per repository as each finishes). Everything else runs one
  repository at a time attached to the terminal, so editors and prompts
  work. `-p` / `-s` override this. In parallel mode git cannot ask for input,
  so an SSH key passphrase without an agent may hang or fail: use `-s`.
- **Ahead/behind** compares with the last fetch; run `gitmux fetch` first for
  an up-to-date picture.

## Development

Sources are in `src/`, tests in `tests/` (`cargo test`). The completion tests
need bash 4+ and git's bash completion (set `GIT_COMPLETION_BASH` to its path
if it is not found); they are skipped otherwise.
