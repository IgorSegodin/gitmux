# Options

[Back to contents](../index.md)

```
gitmux [OPTIONS]                       show the status of every repository
gitmux [OPTIONS] <git command...>      run the git command in every repository
gitmux [OPTIONS] -- <git command...>   same, for commands that start with '-'
gitmux [OPTIONS] sync pull [PULL OPTIONS]
gitmux [OPTIONS] sync push [PUSH OPTIONS]
```

## How arguments are read

gitmux reads its own options from the left. The **first word that is not a
gitmux option** starts the git command, and everything from there on goes to
git unchanged:

```console
$ gitmux -r api reset --hard origin/main
         └────┘ └─────────────────────────┘
         gitmux   passed to git
```

So options after the git command belong to git:

| You type | gitmux runs, in each repository |
|----------|------------------------------|
| `gitmux fetch --prune` | `git fetch --prune` |
| `gitmux switch -c feature/x` | `git switch -c feature/x` |
| `gitmux reset -h` | `git reset -h` (git's help for reset) |
| `gitmux -- --no-pager log -1` | `git --no-pager log -1` |

Use `--` when the git command itself starts with `-`, as in the last row.
Anything that starts with `-` before the git command must be a gitmux option;
otherwise gitmux stops with an error rather than guessing.

`sync` is the one exception: it is gitmux's own command (see [Sync](sync.md)).
To reach a git command or alias called `sync`, write `gitmux -- sync`.

There is no `-c` option for marking the git command. The first non-option
word already marks it, and `-c` would be confused with git's own
`git -c key=value`.

## Options

| Option | Meaning |
|--------|---------|
| `-r`, `--repo <NAME>` | Only use this repository. Repeat it for several. `NAME` is the name shown by `gitmux --list-repos` (e.g. `nested/repo2`), or just the folder name (`repo2`) if no other repository has that folder name. |
| `-d`, `--depth <N>` | Search `N` folder levels down instead of 2. Must be 1 or more. |
| `--include-current` | Also use the current folder, if it is a repository. Its name is `.`. |
| `-p`, `--parallel` | Run the git command in all repositories at once. |
| `-s`, `--sequential` | Run the git command in one repository at a time. For `sync`, fetch one at a time. |
| `--list-repos` | Print the names of the repositories that would be used, one per line, and stop. |
| `--list-paths` | Print their full paths, one per line, and stop. |
| `--completion bash` | Print the bash completion script and stop. See [Autocomplete](completion.md). |
| `-h`, `--help` | Show the built-in help. |
| `-V`, `--version` | Show the version. |

Options that take a value accept both `--depth 3` and `--depth=3`.

By default `fetch` runs in parallel and every other command runs
sequentially; see [Parallel or sequential](running-git.md#parallel-or-sequential).

The options of `sync pull` and `sync push` are described in [Sync](sync.md).
`-r` and `-d` may also come after `sync pull` / `sync push`.

## Finding repositories

Starting from the current folder, gitmux looks at each subfolder:

- If it contains `.git` (a folder, or a file, as in worktrees and submodules),
  it is a repository. gitmux uses it and does not look inside it.
- Otherwise gitmux looks inside it, until `--depth` levels have been searched.

Hidden folders (names starting with `.`) are skipped. Symbolic links to
folders are followed. Repositories are listed by their path relative to the
current folder, sorted by name.

With this layout and the default depth of 2:

```
workspace/              <- current folder: not used, even though it is a repository
├── .git/
├── repo1/.git          <- used (level 1)
├── nested/
│   └── repo2/.git      <- used (level 2)
├── deep-nested-1/
│   └── deep-nested-2/
│       └── repo3/.git  <- not used; found with -d 3
└── not_a_repo/
    └── some_folder/    <- searched, nothing found, search stops
```

```console
$ gitmux --list-repos
nested/repo2
repo1
$ gitmux -d 3 --list-repos
deep-nested-1/deep-nested-2/repo3
nested/repo2
repo1
$ gitmux --include-current --list-repos
.
nested/repo2
repo1
```

## Exit status

| Code | Meaning |
|------|---------|
| 0 | Success in every repository. |
| 1 | git failed in at least one repository. For `sync`: also when a repository was blocked, hit a conflict, or a confirmation was declined or could not be asked. |
| 2 | Usage error: an unknown option, a bad value, or an unknown repository name. |
