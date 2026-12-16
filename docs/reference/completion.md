# Autocomplete

[Back to contents](../index.md)

To turn it on, add this to `~/.bashrc` (see [Installation](../installation.md)):

```sh
eval "$(gitmux --completion bash)"
```

Only bash is supported. The script calls the gitmux binary that printed it,
so it works whether `gitmux` is on PATH or only an alias. If you move the
binary, open a new shell so the script is loaded again.

## What completes

| You type | Tab offers |
|----------|------------|
| `gitmux --de<Tab>` | gitmux options: `--depth` |
| `gitmux -r <Tab>` | Repository names: `nested/repo2  repo1` |
| `gitmux sw<Tab>` | git commands: `switch` (and `sync` for `gitmux sy<Tab>`) |
| `gitmux switch <Tab>` | Branches from **all** repositories, each name once |
| `gitmux -r api switch <Tab>` | Branches from `api` only, exactly as `git switch <Tab>` would offer there |
| `gitmux -r api -r web rebase origin/<Tab>` | Remote branches from both repositories |
| `gitmux fetch --pr<Tab>` | git's own options: `--prune  --prune-tags ...` |
| `gitmux sync <Tab>` | `pull  push` |
| `gitmux sync pull --<Tab>` | `--default  --from  --reset  --yes  --dry-run ...` |
| `gitmux sync pull --from <Tab>` | Remote branch names from the repositories in scope |

`-d` and `--include-current` are taken into account, so `gitmux -d 3 switch <Tab>`
also offers branches from third-level repositories.

## How it works

gitmux doesn't have its own git completion. It reuses the one that comes
with git:

- **One repository (`-r NAME`):** the line is rewritten as
  `git -C <that repository> ...` and handed to git's completion, so the
  behaviour is exactly git's.
- **Several repositories:** git's completion runs every lookup (branches,
  remotes, tags, ...) through one helper. gitmux briefly swaps that helper for
  `gitmux --complete-git`, which runs the same lookup in each repository and
  merges the answers, without duplicates. The helper is put back straight
  afterwards.

So anything git's completion can complete, gitmux can too, across all the
repositories. The cost is one git process per repository for each Tab press,
run in parallel.

## Limits

- git's bash completion must be installed, and bash must be 4 or newer.
- `--repo=NAME` and `--depth=N` (with `=`) are not understood while
  completing; use `-r NAME` and `-d N`.
- git's own completion may list a name twice, for example `main` as a local
  branch and again as a remote one. `git` does the same.
