//! Running git processes.

use std::path::Path;
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

/// How many git processes run at once in parallel mode.
pub const MAX_JOBS: usize = 8;

/// Runs git in `dir` with output captured and no input, so it cannot prompt.
pub fn capture(dir: &Path, args: &[String]) -> std::io::Result<Output> {
    Command::new("git")
        .args(args)
        .current_dir(dir)
        .stdin(Stdio::null())
        .env("GIT_TERMINAL_PROMPT", "0")
        .output()
}

/// Runs git in `dir` attached to the terminal. Returns whether it succeeded.
pub fn interactive(dir: &Path, args: &[String]) -> std::io::Result<bool> {
    Ok(Command::new("git")
        .args(args)
        .current_dir(dir)
        .status()?
        .success())
}

/// Calls `job` for every item on up to `MAX_JOBS` threads and hands each
/// result to `done` as soon as it is ready (in completion order).
pub fn for_each_parallel<T, R, J, D>(items: &[T], job: J, mut done: D)
where
    T: Sync,
    R: Send,
    J: Fn(&T) -> R + Sync,
    D: FnMut(usize, R),
{
    let next = AtomicUsize::new(0);
    let (tx, rx) = std::sync::mpsc::channel();
    thread::scope(|scope| {
        for _ in 0..MAX_JOBS.min(items.len()) {
            let tx = tx.clone();
            let (next, job) = (&next, &job);
            scope.spawn(move || {
                loop {
                    let i = next.fetch_add(1, Ordering::SeqCst);
                    let Some(item) = items.get(i) else { break };
                    if tx.send((i, job(item))).is_err() {
                        break;
                    }
                }
            });
        }
        drop(tx);
        for (i, result) in rx {
            done(i, result);
        }
    });
}

/// Runs a git query in `dir`; returns its trimmed output if it succeeded.
pub fn query(dir: &Path, args: &[&str]) -> Option<String> {
    let args: Vec<String> = args.iter().map(|s| s.to_string()).collect();
    let out = capture(dir, &args).ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}
