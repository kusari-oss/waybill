//! Spec 2025: `git describe` with a timeout, which the Go reader and the gem
//! reader both run for a workspace's version. Here because neither family
//! crate may depend on the other.

use std::path::Path;

/// Spawn `git -C <project_root> <args...>` and return Some(trimmed
/// stdout) on success, None on any failure (binary missing, non-zero
/// exit, timeout, malformed output). Stderr is silenced; stderr output
/// from `git describe` is normal and non-actionable for our flow.
///
/// **m216**: shared so the gem reader can reuse the
/// primitive for its own version-resolution ladder without copying
/// the subprocess-timeout plumbing. The wrapping `resolve_workspace_version`
/// stays Go-specific (Go's convention is a `v` prefix on the placeholder);
/// Ruby applications need a bare `0.0.0-unknown` per m216 FR-004, so
/// gem.rs implements its own thin 3-step ladder over this primitive.
pub fn run_git_describe_with_timeout(
    project_root: &Path,
    args: &[&str],
    timeout: std::time::Duration,
) -> Option<String> {
    use std::process::{Command, Stdio};
    use std::sync::mpsc;
    use std::thread;

    let mut cmd = Command::new("git");
    cmd.arg("-C")
        .arg(project_root)
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .stdin(Stdio::null());

    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(_) => return None,
    };

    // Take stdout BEFORE moving the child into the worker thread, so
    // we can both read stdout (worker) and kill the child (main) if
    // the timeout elapses.
    let stdout = child.stdout.take()?;

    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        use std::io::Read as _;
        let mut buf = Vec::with_capacity(64);
        let mut handle = stdout;
        let _ = handle.read_to_end(&mut buf);
        let _ = tx.send(buf);
    });

    // Wait up to `timeout` for the worker to finish reading stdout. If
    // it doesn't, kill the child and bail. Reading stdout is the
    // bottleneck for `git describe` (the actual git op is fast); a
    // hung subprocess shows up as a stalled stdout-read.
    let output_bytes = match rx.recv_timeout(timeout) {
        Ok(bytes) => bytes,
        Err(_) => {
            let _ = child.kill();
            let _ = child.wait();
            return None;
        }
    };

    // Reap the child so it doesn't become a zombie. Brief secondary
    // wait — the worker has already finished reading stdout so this
    // returns immediately on healthy children; on slow exits we accept
    // a tiny extra wait to clean up.
    let status = match child.wait() {
        Ok(s) => s,
        Err(_) => return None,
    };
    if !status.success() {
        return None;
    }

    let trimmed = String::from_utf8_lossy(&output_bytes).trim().to_string();
    if trimmed.is_empty() {
        return None;
    }
    Some(trimmed)
}
