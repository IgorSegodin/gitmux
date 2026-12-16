use std::process::ExitCode;

use gitmux::cli::{self, Action};
use gitmux::style::Style;
use gitmux::{completion, discover, git, run, status, sync};

fn main() -> ExitCode {
    let opts = match cli::parse(std::env::args().skip(1)) {
        Ok(opts) => opts,
        Err(e) => {
            eprintln!("gitmux: {e}\nRun 'gitmux --help' for usage.");
            return ExitCode::from(2);
        }
    };

    match &opts.action {
        Action::Help => {
            print!("{}", cli::HELP);
            return ExitCode::SUCCESS;
        }
        Action::Version => {
            println!("gitmux {}", env!("CARGO_PKG_VERSION"));
            return ExitCode::SUCCESS;
        }
        Action::Completion(shell) => {
            return match completion::script(shell, std::env::current_exe().ok().as_deref()) {
                Some(script) => {
                    print!("{script}");
                    ExitCode::SUCCESS
                }
                None => {
                    eprintln!("gitmux: no completion for '{shell}' (supported: bash)");
                    ExitCode::from(2)
                }
            };
        }
        _ => {}
    }

    let root = match std::env::current_dir() {
        Ok(dir) => dir,
        Err(e) => {
            eprintln!("gitmux: cannot read the current folder: {e}");
            return ExitCode::FAILURE;
        }
    };
    let found = discover::find_repos(&root, opts.depth, opts.include_current);
    let repos = match discover::select(&found, &opts.repos) {
        Ok(repos) => repos,
        Err(e) => {
            eprintln!("gitmux: {e}");
            return ExitCode::from(2);
        }
    };

    let style = Style::detect();
    match &opts.action {
        Action::ListRepos => repos.iter().for_each(|r| println!("{}", r.name)),
        Action::ListPaths => repos.iter().for_each(|r| println!("{}", r.path.display())),
        Action::CompleteGit(args) => match completion::complete_git(&repos, args) {
            Some(lines) => lines.iter().for_each(|l| println!("{l}")),
            None => return ExitCode::FAILURE,
        },
        _ if repos.is_empty() => {
            println!(
                "No git repositories found within {} level(s) of {}",
                opts.depth,
                root.display()
            );
        }
        Action::Status => {
            let mut rows: Vec<_> = repos
                .iter()
                .map(|r| (r.clone(), Err(String::new())))
                .collect();
            git::for_each_parallel(&repos, status::collect, |i, s| rows[i].1 = s);
            print!("{}", status::format_table(&rows, &style));
        }
        Action::Run(args) => {
            if !run::run_all(&repos, args, opts.mode.is_parallel(args), &style) {
                return ExitCode::FAILURE;
            }
        }
        Action::Sync(sync_opts) => {
            let parallel = opts.mode != cli::Mode::Sequential;
            if !sync::run(&repos, sync_opts, !opts.repos.is_empty(), parallel, &style) {
                return ExitCode::FAILURE;
            }
        }
        Action::Help | Action::Version | Action::Completion(_) => unreachable!(),
    }
    ExitCode::SUCCESS
}
