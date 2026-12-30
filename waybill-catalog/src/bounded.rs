//! Spec 1530 (research R15), moved from `nix::eval::invoke` for spec 2025:
//! running a program under a wall-clock budget. On expiry the child is
//! killed, not abandoned, and stdout and stderr are drained on their own
//! threads, so a child that fills its pipes cannot deadlock the wait. The
//! Nix evaluator, git and the Go reader run their programs with it.

use std::io::Read;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// How often the budget is checked while waiting.
const POLL: Duration = Duration::from_millis(50);

/// Why a bounded run gave no output. `waybill-cli`'s Nix evaluator maps each
/// to the `DegradationReason` of the same name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RunFailure {
    /// The program is not on `PATH`.
    ToolAbsent,
    /// It could not be started or waited on.
    ToolUnusable(String),
    /// It ran past its budget and was killed.
    BudgetExceeded { budget_secs: u64 },
}

/// Captured result of a bounded run of any program, as raw bytes.
#[derive(Debug)]
pub struct BoundedBytes {
    pub status_success: bool,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
}

/// Run `program` under a wall-clock budget, with the same kill-on-expiry and
/// drain-on-threads behaviour as `nix::eval::invoke::run_bounded` in
/// `waybill-cli` (spec 1530, research R15).
///
/// Output is returned as bytes: `git ls-tree -z` separates entries with NUL
/// and paths need not be UTF-8. `envs` are added to the inherited
/// environment. stdin is null.
pub fn run_bounded_program<S: AsRef<std::ffi::OsStr>>(
    program: &str,
    args: &[S],
    envs: &[(&str, &str)],
    budget: Duration,
) -> Result<BoundedBytes, RunFailure> {
    run_bounded_program_with_stdin(program, args, envs, budget, Stdio::null())
}

/// [`run_bounded_program`] with a caller-chosen stdin, for a program that
/// reads its input from it (spec 1977: `git hash-object --stdin-paths` and
/// `git check-ignore --stdin`, given a file).
pub fn run_bounded_program_with_stdin<S: AsRef<std::ffi::OsStr>>(
    program: &str,
    args: &[S],
    envs: &[(&str, &str)],
    budget: Duration,
    stdin: Stdio,
) -> Result<BoundedBytes, RunFailure> {
    run_bounded_in(program, args, envs, budget, stdin, None)
}

/// [`run_bounded_program`] run in `dir`, for a program that must not see
/// the caller's working directory (spec 1990: `go env` reads a `go.mod` or
/// `go.work` there).
pub fn run_bounded_program_in<S: AsRef<std::ffi::OsStr>>(
    dir: &std::path::Path,
    program: &str,
    args: &[S],
    envs: &[(&str, &str)],
    budget: Duration,
) -> Result<BoundedBytes, RunFailure> {
    run_bounded_in(program, args, envs, budget, Stdio::null(), Some(dir))
}

fn run_bounded_in<S: AsRef<std::ffi::OsStr>>(
    program: &str,
    args: &[S],
    envs: &[(&str, &str)],
    budget: Duration,
    stdin: Stdio,
    dir: Option<&std::path::Path>,
) -> Result<BoundedBytes, RunFailure> {
    let mut command = Command::new(program);
    if let Some(dir) = dir {
        command.current_dir(dir);
    }
    command
        .args(args)
        .stdin(stdin)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for (k, v) in envs {
        command.env(k, v);
    }
    let mut child = command.spawn().map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => RunFailure::ToolAbsent,
        _ => RunFailure::ToolUnusable(e.to_string()),
    })?;

    fn drain<R: Read + Send + 'static>(pipe: Option<R>) -> Option<std::thread::JoinHandle<Vec<u8>>> {
        pipe.map(|mut p| {
            std::thread::spawn(move || {
                let mut buf = Vec::new();
                let _ = p.read_to_end(&mut buf);
                buf
            })
        })
    }
    let out_thread = drain(child.stdout.take());
    let err_thread = drain(child.stderr.take());

    let deadline = Instant::now() + budget;
    // Spec 1977: the wait between checks grows from 1 ms to `POLL`, so a
    // program that exits at once (most `git` calls) costs about its own
    // run time, not a whole `POLL`; a long run is checked as before.
    let mut wait = Duration::from_millis(1);
    let status = loop {
        match child.try_wait() {
            Ok(Some(s)) => break s,
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(RunFailure::BudgetExceeded {
                        budget_secs: budget.as_secs(),
                    });
                }
                std::thread::sleep(wait);
                wait = (wait * 2).min(POLL);
            }
            Err(e) => {
                let _ = child.kill();
                return Err(RunFailure::ToolUnusable(e.to_string()));
            }
        }
    };

    let join = |t: Option<std::thread::JoinHandle<Vec<u8>>>| {
        t.and_then(|h| h.join().ok()).unwrap_or_default()
    };
    Ok(BoundedBytes {
        status_success: status.success(),
        stdout: join(out_thread),
        stderr: join(err_thread),
    })
}
