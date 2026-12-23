//! The one way the scan runs `git` in a scanned repository (spec 1530,
//! research R1; spec 1977, research R1).
//!
//! The repository is untrusted. Spec 1530 measured `git ls-files`,
//! `git status` and `git describe --dirty` running the program the
//! repository's `core.fsmonitor` names. Spec 1977 measured `git status` and
//! `git diff-index` still running a `filter.<name>.clean` program the
//! repository's configuration names, with `core.fsmonitor` and hooks
//! disabled. So nothing here loads the index. The commands used are
//! `ls-tree`, `rev-parse`, `config --get`, `cat-file`,
//! `hash-object --no-filters` and `check-ignore --no-index`, each measured
//! not to run a program the repository names
//! (`specs/1977-repository-document/measurements/git_status_safety.txt`).
//!
//! Every call still disables `core.fsmonitor` and hooks, so that a later
//! change to an argument list cannot reopen the hole quietly. The
//! refusals are checked at the call site, not only in a test.

use std::ffi::{OsStr, OsString};
use std::io::Write;
use std::path::Path;
use std::process::Stdio;
use std::time::Duration;

use crate::scan_fs::package_db::nix::eval::invoke::{run_bounded_program_with_stdin, BoundedBytes};
use crate::scan_fs::package_db::nix::eval::reason::DegradationReason;

/// Budget per `git` call. Spec 1530 research R4 measured `ls-tree -r` at a
/// 0.314 s median on a 227,970-entry tree.
pub(crate) const GIT_BUDGET: Duration = Duration::from_secs(30);

/// Why `git` produced nothing usable for a repository.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum GitError {
    /// `git` is absent or could not run.
    Unavailable(String),
    /// A call ran past its budget.
    TimedOut,
    /// git refused the repository: "detected dubious ownership"
    /// (`safe.directory`, spec 1530 research R2). Never overridden here.
    Refused,
    /// Any other failure, with git's first stderr line.
    Failed(String),
}

#[cfg(unix)]
const EMPTY_HOOKS: &str = "core.hooksPath=/dev/null";
#[cfg(not(unix))]
const EMPTY_HOOKS: &str = "core.hooksPath=NUL";

/// The hardening every invocation carries.
fn base_args(repo: &Path) -> Vec<OsString> {
    vec![
        OsString::from("-C"),
        repo.as_os_str().to_os_string(),
        OsString::from("-c"),
        OsString::from("core.fsmonitor=false"),
        OsString::from("-c"),
        OsString::from(EMPTY_HOOKS),
        OsString::from("--no-pager"),
    ]
}

const ENVS: &[(&str, &str)] = &[("GIT_TERMINAL_PROMPT", "0"), ("GIT_OPTIONAL_LOCKS", "0")];

/// Commands that load the index, and so can run a program the repository
/// names, or that write.
pub(crate) const INDEX_READING: &[&str] = &[
    "ls-files",
    "status",
    "diff",
    "diff-index",
    "diff-files",
    "add",
    "commit",
    "checkout",
    "describe",
    "update-index",
    "stash",
    "reset",
];

/// Why an argument list is refused, or `None` when it may run.
pub(crate) fn refusal(args: &[&str]) -> Option<&'static str> {
    if args.iter().any(|a| INDEX_READING.contains(a)) {
        return Some("an index-reading git command");
    }
    if args.contains(&"hash-object") && (!args.contains(&"--no-filters") || args.contains(&"-w")) {
        return Some("`hash-object` without `--no-filters`, or with `-w`");
    }
    if args.contains(&"check-ignore") && !args.contains(&"--no-index") {
        return Some("`check-ignore` without `--no-index`");
    }
    None
}

fn run(repo: &Path, args: &[&str], budget: Duration, stdin: Stdio) -> Result<Vec<u8>, GitError> {
    if let Some(why) = refusal(args) {
        debug_assert!(false, "git must not run {why}: {args:?}");
        return Err(GitError::Failed(format!("refused to run {why}")));
    }
    let mut argv = base_args(repo);
    argv.extend(args.iter().map(OsString::from));
    let out: BoundedBytes =
        run_bounded_program_with_stdin("git", &argv.iter().map(|a| a.as_os_str()).collect::<Vec<&OsStr>>(), ENVS, budget, stdin)
            .map_err(|e| match e {
                DegradationReason::ToolAbsent => GitError::Unavailable("git not found".into()),
                DegradationReason::BudgetExceeded { .. } => GitError::TimedOut,
                other => GitError::Unavailable(format!("{other:?}")),
            })?;
    if out.status_success {
        return Ok(out.stdout);
    }
    let stderr = String::from_utf8_lossy(&out.stderr);
    // `check-ignore` exits 1, printing nothing, when no path is ignored.
    if args.contains(&"check-ignore") && stderr.trim().is_empty() {
        return Ok(out.stdout);
    }
    if stderr.contains("detected dubious ownership") {
        return Err(GitError::Refused);
    }
    Err(GitError::Failed(stderr.lines().next().unwrap_or("").trim().to_string()))
}

/// Run `git` in `repo` with stdin null.
pub(crate) fn run_git(repo: &Path, args: &[&str], budget: Duration) -> Result<Vec<u8>, GitError> {
    run(repo, args, budget, Stdio::null())
}

/// Run `git` in `repo` with `input` as stdin. The input goes through a file
/// in the scan's scratch directory (spec 1975), never the scanned tree, and
/// the file is removed when the call returns.
pub(crate) fn run_git_with_input(repo: &Path, args: &[&str], input: &[u8], budget: Duration) -> Result<Vec<u8>, GitError> {
    let dir = crate::scan_fs::package_db::golang::scratch::scratch_subdir("git-")
        .map_err(|e| GitError::Unavailable(format!("scratch directory: {e}")))?;
    let path = dir.path().join("stdin");
    let mut file = std::fs::File::create(&path).map_err(|e| GitError::Unavailable(format!("scratch file: {e}")))?;
    file.write_all(input).map_err(|e| GitError::Unavailable(format!("scratch file: {e}")))?;
    drop(file);
    let file = std::fs::File::open(&path).map_err(|e| GitError::Unavailable(format!("scratch file: {e}")))?;
    run(repo, args, budget, Stdio::from(file))
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;

    #[test]
    fn s1530_index_reading_commands_are_refused_at_the_call_site() {
        for cmd in ["ls-files", "status", "describe", "diff", "diff-index"] {
            assert!(refusal(&["--quiet", cmd]).is_some(), "{cmd}");
        }
        for args in [&["ls-tree", "-r", "HEAD"][..], &["rev-parse", "HEAD"], &["config", "--get", "x"], &["cat-file", "blob", "x"]] {
            assert_eq!(refusal(args), None, "{args:?}");
        }
    }

    #[test]
    fn s1977_hash_object_needs_no_filters_and_no_write() {
        assert!(refusal(&["hash-object", "--stdin-paths"]).is_some());
        assert!(refusal(&["hash-object", "--no-filters", "-w", "--stdin-paths"]).is_some());
        assert_eq!(refusal(&["hash-object", "--no-filters", "--stdin-paths"]), None);
    }

    #[test]
    fn s1977_check_ignore_needs_no_index() {
        assert!(refusal(&["check-ignore", "--stdin", "-z"]).is_some());
        assert_eq!(refusal(&["check-ignore", "--no-index", "--stdin", "-z"]), None);
    }

    /// The control: an allowed call runs, and stdin reaches it.
    #[test]
    fn s1977_an_allowed_call_runs_with_its_input() {
        // Spec 1991 (#2140): removes the scratch root this test's `go` or
        // filter children create; only `scan_cmd` holds one otherwise.
        let _scratch = crate::scan_fs::package_db::golang::scratch::ScratchRootGuard::new();
        let dir = tempfile::tempdir().unwrap();
        let ok = std::process::Command::new("git").args(["init", "-q"]).current_dir(dir.path()).status();
        if !matches!(ok, Ok(s) if s.success()) {
            eprintln!("S1977-GIT-ABSENT");
            return;
        }
        std::fs::write(dir.path().join("a.txt"), "one\n").unwrap();
        let out = run_git_with_input(dir.path(), &["hash-object", "--no-filters", "--stdin-paths"], b"a.txt\n", GIT_BUDGET).unwrap();
        // `git hash-object` of "one\n".
        assert_eq!(String::from_utf8(out).unwrap().trim(), "5626abf0f72e58d7a153368ba57db4c673c0e171");
    }
}
