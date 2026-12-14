# Installation

[Back to contents](index.md)

## Requirements

- Rust (to build), from [rustup.rs](https://rustup.rs)
- git 2.30 or newer (`sync push` uses `--force-if-includes`)
- For autocomplete: bash 4 or newer, and git's own bash completion

## Build and install

From the project folder:

```sh
cargo install --path .
```

This puts `gitmux` in `~/.cargo/bin`. Check it is on your `PATH`:

```console
$ gitmux --version
gitmux 0.1.0
```

To build without installing, run `cargo build --release`; the binary is at
`target/release/gitmux`.

## Turn on autocomplete

Add this line to `~/.bashrc`, then open a new terminal:

```sh
eval "$(gitmux --completion bash)"
```

gitmux reuses git's bash completion rather than duplicating it, so that
must be installed too. It usually is if `git <Tab>` already completes in
your shell. If not:

- **macOS (Homebrew):** `brew install bash bash-completion@2`. Homebrew's
  git installs its completion file automatically. macOS ships bash 3.2, which
  is too old, so use Homebrew's bash.
- **Debian / Ubuntu:** `sudo apt install bash-completion`
- **Fedora:** `sudo dnf install bash-completion`

gitmux looks for git's completion through bash-completion first, then in
the usual file locations. See [Autocomplete](reference/completion.md) for
what it completes.

## Run the tests

```sh
cargo test
```

The autocomplete tests need bash 4+ and git's bash completion. If the
completion file is in an unusual place, set `GIT_COMPLETION_BASH` to its
path. Without them, those tests are skipped with a note.
