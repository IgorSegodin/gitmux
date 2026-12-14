//! Command-line parsing.
//!
//! gitmux options come first; the first word that is not a gitmux option
//! (or everything after `--`) is the git command, passed through untouched.

use std::fmt;

pub const DEFAULT_DEPTH: usize = 2;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Mode {
    /// Parallel for `fetch`, sequential for everything else.
    Auto,
    Parallel,
    Sequential,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    Help,
    Version,
    Status,
    Run(Vec<String>),
    ListRepos,
    ListPaths,
    /// Print the shell completion script.
    Completion(String),
    /// Run a git query in every repo and print the merged, distinct output.
    /// Used by the completion script.
    CompleteGit(Vec<String>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Options {
    pub repos: Vec<String>,
    pub depth: usize,
    pub include_current: bool,
    pub mode: Mode,
    pub action: Action,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError(pub String);

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl Mode {
    pub fn is_parallel(&self, command: &[String]) -> bool {
        match self {
            Mode::Parallel => true,
            Mode::Sequential => false,
            Mode::Auto => command.first().is_some_and(|c| c == "fetch"),
        }
    }
}

/// Parses the arguments, excluding the program name.
pub fn parse<I, S>(args: I) -> Result<Options, ParseError>
where
    I: IntoIterator<Item = S>,
    S: Into<String>,
{
    let mut args = args.into_iter().map(Into::into);
    let mut opts = Options {
        repos: Vec::new(),
        depth: DEFAULT_DEPTH,
        include_current: false,
        mode: Mode::Auto,
        action: Action::Status,
    };
    let mut action = None;

    while let Some(arg) = args.next() {
        // Split `--name=value` so both spellings are accepted.
        let (name, inline) = match arg.split_once('=') {
            Some((n, v)) if n.starts_with("--") => (n.to_string(), Some(v.to_string())),
            _ => (arg.clone(), None),
        };
        let mut value = |what: &str| -> Result<String, ParseError> {
            inline
                .clone()
                .or_else(|| args.next())
                .ok_or_else(|| ParseError(format!("{name} needs {what}")))
        };

        match name.as_str() {
            "-h" | "--help" => set(&mut action, Action::Help)?,
            "-V" | "--version" => set(&mut action, Action::Version)?,
            "-r" | "--repo" => opts.repos.push(value("a repository name")?),
            "-d" | "--depth" => opts.depth = parse_depth(&value("a number")?)?,
            "-p" | "--parallel" => opts.mode = Mode::Parallel,
            "-s" | "--sequential" => opts.mode = Mode::Sequential,
            "--include-current" => opts.include_current = true,
            "--list-repos" => set(&mut action, Action::ListRepos)?,
            "--list-paths" => set(&mut action, Action::ListPaths)?,
            "--completion" => set(&mut action, Action::Completion(value("a shell name")?))?,
            "--complete-git" => {
                let rest: Vec<String> = args.by_ref().collect();
                let rest = match rest.first() {
                    Some(first) if first == "--" => rest[1..].to_vec(),
                    _ => rest,
                };
                set(&mut action, Action::CompleteGit(rest))?;
            }
            "--" => {
                let rest: Vec<String> = args.by_ref().collect();
                if rest.is_empty() {
                    return Err(ParseError("expected a git command after --".into()));
                }
                set(&mut action, Action::Run(rest))?;
            }
            "-c" | "--command" => {
                return Err(ParseError(
                    "-c is not used: put the git command after the options, or after -- \
                     (e.g. gitmux -r repo1 -- reset --hard origin/master)"
                        .into(),
                ));
            }
            _ if arg.starts_with('-') => {
                return Err(ParseError(format!(
                    "unknown option {arg}; to pass it to git, put it after -- or after the git command"
                )));
            }
            _ => {
                let mut rest = vec![arg];
                rest.extend(args.by_ref());
                set(&mut action, Action::Run(rest))?;
            }
        }
    }

    if let Some(a) = action {
        opts.action = a;
    }
    Ok(opts)
}

fn set(slot: &mut Option<Action>, action: Action) -> Result<(), ParseError> {
    // Help wins over everything, so `gitmux -h --list-repos` still shows help.
    match slot {
        Some(Action::Help) => Ok(()),
        Some(_) if action != Action::Help => {
            Err(ParseError("only one of --list-repos, --list-paths, --completion, --version or a git command can be given".into()))
        }
        _ => {
            *slot = Some(action);
            Ok(())
        }
    }
}

fn parse_depth(s: &str) -> Result<usize, ParseError> {
    match s.parse::<usize>() {
        Ok(n) if n >= 1 => Ok(n),
        _ => Err(ParseError(format!(
            "--depth must be a whole number of 1 or more, got '{s}'"
        ))),
    }
}

pub const HELP: &str = "\
gitmux - run git in every repository below the current folder

USAGE:
    gitmux [OPTIONS]                     show the status of every repository
    gitmux [OPTIONS] <git command...>    run the git command in every repository
    gitmux [OPTIONS] -- <git command...> same, for commands that start with '-'

EXAMPLES:
    gitmux                               status of all repositories
    gitmux fetch --prune                 fetch (and prune) everywhere, in parallel
    gitmux switch -c feature/x           create and switch to a branch everywhere
    gitmux pull --rebase origin master
    gitmux -r repo1 reset --hard origin/master
    gitmux -r repo1 -r nested/repo2 -- status -sb

OPTIONS:
    -r, --repo <NAME>     only use this repository (repeatable). NAME is the path
                          shown by `gitmux --list-repos`, or just the folder name
                          if that is unique
    -d, --depth <N>       how many folder levels to search (default: 2)
        --include-current also use the current folder if it is a repository
    -p, --parallel        run the git command in all repositories at once
    -s, --sequential      run the git command in one repository at a time
                          (default: parallel for fetch, sequential otherwise)
        --list-repos      print the repository names and exit
        --list-paths      print the repository paths and exit
        --completion bash print the bash completion script and exit
    -h, --help            show this help
    -V, --version         show the version

    Everything from the first word that is not a gitmux option is passed to git
    unchanged, so `gitmux reset -h` shows git's help for reset.

SEARCH:
    Folders are searched up to --depth levels down. A folder containing .git is
    a repository and is not searched further. Hidden folders are skipped. The
    current folder is ignored unless --include-current is given.

STATUS:
    For each repository: the branch, whether it is ahead of or behind its
    upstream (as of the last fetch), a missing or deleted upstream, uncommitted
    changes, and an unfinished rebase, merge, cherry-pick, revert, am or bisect.

PARALLEL MODE:
    Output is collected and printed one repository at a time, as each finishes.
    Git cannot ask for input, so commands that need it (an editor, a password,
    an SSH passphrase without an agent) may fail or hang: use --sequential.

AUTOCOMPLETE (bash):
    Add this to ~/.bashrc (needs git's bash completion installed):
        eval \"$(gitmux --completion bash)\"
    With a single -r, completion works exactly as for git in that repository.
    Otherwise branches, remotes and tags are merged from all repositories.

EXIT STATUS:
    0 if git succeeded in every repository, 1 if it failed in any, 2 for usage
    errors.
";
