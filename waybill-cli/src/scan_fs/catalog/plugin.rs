//! Spec 1959 (#453): running a cataloger plugin.
//!
//! `sbom scan --plugin <PATH>[@sha256:<HEX>]` runs a program the operator
//! names, once per scan, on the scan root. Its stdout is one cataloger
//! document, handled exactly as an imported file (spec 1958). A plugin is
//! arbitrary code that runs with the operator's permissions; plugins are
//! trusted, and the checks here catch mistakes.
//!
//! The program is the named file itself, resolved against the working
//! directory (never `PATH`). It gets the scan root as its one argument, a
//! one-line context document on stdin, waybill's environment, and waybill's
//! stderr. Its run is bounded by a time budget that covers its output too.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use anyhow::{anyhow, bail, Context};
use serde::Serialize;
use sha2::{Digest, Sha256};

use super::import::{parse_document, ImportedDocument, SIZE_LIMIT};
use crate::scan_fs::ScanMode;

/// `--plugin-timeout-secs`' default (research R5): the Gradle tier's, for
/// a program that reads the operator's tree. The example plugin runs in
/// about 0.05 s; the budget stops a plugin that hangs.
pub(crate) const DEFAULT_TIMEOUT_SECS: u64 = 300;

/// How often a running plugin is checked.
const POLL: Duration = Duration::from_millis(20);

/// A plugin as named on the command line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Plugin {
    /// The path as named, without the pin. Used in every message.
    pub(crate) named: String,
    /// Lower-case hex SHA-256 the file must have, when pinned.
    pub(crate) pin: Option<String>,
}

impl Plugin {
    /// `<path>` or `<path>@sha256:<64 hex digits>` (research R3).
    pub(crate) fn parse(value: &str) -> Result<Plugin, String> {
        match value.rsplit_once("@sha256:") {
            None => Ok(Plugin { named: value.to_string(), pin: None }),
            Some((path, hex)) if !path.is_empty() && hex.len() == 64 && hex.chars().all(|c| c.is_ascii_hexdigit()) => {
                Ok(Plugin { named: path.to_string(), pin: Some(hex.to_ascii_lowercase()) })
            }
            Some(_) => Err(format!("--plugin: {value}: the pin must be @sha256: and 64 hex digits")),
        }
    }

    fn label(&self) -> String {
        format!("--plugin: {}", self.named)
    }
}

/// The program to run, and its file's digest.
struct Resolved {
    program: PathBuf,
    sha256: String,
}

/// Canonicalise against the working directory (so a bare name is never
/// looked up on `PATH`), refuse a directory, digest the file, and compare
/// the pin (FR-002, FR-003).
fn resolve(plugin: &Plugin) -> anyhow::Result<Resolved> {
    let label = plugin.label();
    let program = std::fs::canonicalize(&plugin.named).map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => anyhow!("{label}: no such file"),
        _ => anyhow!("{label}: cannot be resolved: {e}"),
    })?;
    if program.is_dir() {
        bail!("{label}: is a directory, not a program");
    }
    let bytes = std::fs::read(&program).with_context(|| format!("{label}: cannot be read for its digest"))?;
    let sha256 = data_encoding::HEXLOWER.encode(&Sha256::digest(&bytes));
    if let Some(pin) = &plugin.pin {
        if *pin != sha256 {
            bail!("{label}: its sha256 is {sha256}, not the pinned {pin}");
        }
    }
    Ok(Resolved { program, sha256 })
}

/// The context document on a plugin's stdin (research R4). Fields in this
/// order; a later version may add some.
#[derive(Serialize)]
struct ContextDoc<'a> {
    schema: &'static str,
    root: std::borrow::Cow<'a, str>,
    scan_mode: &'static str,
    offline: bool,
}

/// One line of JSON, ending in a newline.
pub(crate) fn context_line(root: &Path, scan_mode: ScanMode, offline: bool) -> String {
    let context = ContextDoc {
        schema: "waybill-plugin-context/v1",
        root: root.to_string_lossy(),
        scan_mode: match scan_mode {
            ScanMode::Path => "path",
            ScanMode::Image => "image",
        },
        offline,
    };
    // A struct of strings and a bool always serialises.
    format!("{}\n", serde_json::to_string(&context).unwrap_or_default())
}

/// Why a run produced no document.
#[derive(Debug)]
pub(crate) enum RunError {
    Spawn(std::io::Error),
    Exit(ExitStatus),
    /// Past the budget: still running, or its output still open.
    Budget,
    OverLimit,
}

/// Run `program` with `root` as its one argument, `stdin` on its stdin,
/// waybill's environment and stderr. Returns its stdout, at most `limit`
/// bytes (research R2). The deadline covers the output too: a plugin that
/// exits and leaves a process holding its stdout is past the budget
/// (analyze U1). On the budget or the limit the program is killed; a
/// process it started is not.
pub(crate) fn run_program(program: &Path, root: &Path, stdin: &[u8], budget: Duration, limit: u64) -> Result<Vec<u8>, RunError> {
    let mut child = Command::new(program)
        .arg(root)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()
        .map_err(RunError::Spawn)?;
    if let Some(mut pipe) = child.stdin.take() {
        let bytes = stdin.to_vec();
        // A plugin may exit, or never read: a failed write is not the
        // run's outcome. The pipe closes when the thread ends.
        std::thread::spawn(move || {
            let _ = pipe.write_all(&bytes);
        });
    }
    let (tx, rx) = mpsc::channel::<std::io::Result<Vec<u8>>>();
    if let Some(out) = child.stdout.take() {
        std::thread::spawn(move || {
            let mut buf = Vec::new();
            let read = out.take(limit.saturating_add(1)).read_to_end(&mut buf);
            let _ = tx.send(read.map(|_| buf));
        });
    } else {
        drop(tx);
    }

    let deadline = Instant::now() + budget;
    let mut output: Option<Vec<u8>> = None;
    let stop = |child: &mut std::process::Child| {
        let _ = child.kill();
        let _ = child.wait();
    };
    let status = loop {
        if output.is_none() {
            if let Ok(read) = rx.try_recv() {
                let buf = read.unwrap_or_default();
                if buf.len() as u64 > limit {
                    stop(&mut child);
                    return Err(RunError::OverLimit);
                }
                output = Some(buf);
            }
        }
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() >= deadline => {
                stop(&mut child);
                return Err(RunError::Budget);
            }
            Ok(None) => std::thread::sleep(POLL),
            Err(e) => {
                stop(&mut child);
                return Err(RunError::Spawn(e));
            }
        }
    };
    let output = match output {
        Some(buf) => buf,
        None => match rx.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
            Ok(read) => read.unwrap_or_default(),
            Err(mpsc::RecvTimeoutError::Timeout) => return Err(RunError::Budget),
            Err(mpsc::RecvTimeoutError::Disconnected) => Vec::new(),
        },
    };
    if !status.success() {
        return Err(RunError::Exit(status));
    }
    if output.len() as u64 > limit {
        return Err(RunError::OverLimit);
    }
    Ok(output)
}

/// Run one plugin for a scan and read its document (FR-004 to FR-010).
pub(crate) fn run(plugin: &Plugin, root: &Path, scan_mode: ScanMode, offline: bool, budget: Duration) -> anyhow::Result<ImportedDocument> {
    let resolved = resolve(plugin)?;
    // FR-009, before the run, so a hang is attributed.
    tracing::warn!(
        "running plugin {} (sha256 {}) with your permissions, unsandboxed; its output is accepted as written",
        plugin.named,
        resolved.sha256
    );
    let label = plugin.label();
    let context = context_line(root, scan_mode, offline);
    let output = run_program(&resolved.program, root, context.as_bytes(), budget, SIZE_LIMIT).map_err(|e| match e {
        RunError::Spawn(e) if e.kind() == std::io::ErrorKind::PermissionDenied => anyhow!("{label}: is not executable"),
        RunError::Spawn(e) => anyhow!("{label}: cannot be run: {e}"),
        RunError::Exit(status) => anyhow!("{label}: exited with {status}"),
        RunError::Budget => {
            anyhow!("{label}: ran past its {}-second budget (--plugin-timeout-secs) and was stopped", budget.as_secs())
        }
        RunError::OverLimit => anyhow!("{label}: wrote more than {SIZE_LIMIT} bytes"),
    })?;
    let mut doc = parse_document(&output, &label, Path::new(&plugin.named))?;
    doc.plugin = Some(resolved.sha256);
    Ok(doc)
}

#[cfg(all(test, unix))]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;

    /// An executable `#!/bin/sh` script in `dir`.
    pub(super) fn script(dir: &Path, name: &str, body: &str) -> PathBuf {
        use std::os::unix::fs::PermissionsExt;
        let p = dir.join(name);
        std::fs::write(&p, format!("#!/bin/sh\n{body}\n")).unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
        p
    }

    const BUDGET: Duration = Duration::from_secs(10);

    #[test]
    fn s1959_parse_names_and_pins() {
        assert_eq!(Plugin::parse("a/b.sh").unwrap(), Plugin { named: "a/b.sh".into(), pin: None });
        let hex = "AB".repeat(32);
        assert_eq!(Plugin::parse(&format!("a/b.sh@sha256:{hex}")).unwrap(), Plugin { named: "a/b.sh".into(), pin: Some("ab".repeat(32)) });
        for bad in [format!("a@sha256:{}", "a".repeat(63)), format!("a@sha256:{}g", "a".repeat(63)), format!("@sha256:{}", "a".repeat(64))] {
            let e = Plugin::parse(&bad).unwrap_err();
            assert!(e.contains("the pin must be @sha256: and 64 hex digits"), "{e}");
        }
    }

    #[test]
    fn s1959_the_context_line() {
        assert_eq!(
            context_line(Path::new("/waybill-fixture-root"), ScanMode::Path, false),
            "{\"schema\":\"waybill-plugin-context/v1\",\"root\":\"/waybill-fixture-root\",\"scan_mode\":\"path\",\"offline\":false}\n"
        );
        assert_eq!(
            context_line(Path::new("/x"), ScanMode::Image, true),
            "{\"schema\":\"waybill-plugin-context/v1\",\"root\":\"/x\",\"scan_mode\":\"image\",\"offline\":true}\n"
        );
    }

    #[test]
    fn s1959_a_plugin_writes_its_stdout() {
        let dir = tempfile::tempdir().unwrap();
        let p = script(dir.path(), "p.sh", "echo waybill-fixture-out");
        assert_eq!(run_program(&p, dir.path(), b"ctx\n", BUDGET, 1024).unwrap(), b"waybill-fixture-out\n");
    }

    #[test]
    fn s1959_a_plugin_gets_the_root_and_the_context() {
        let dir = tempfile::tempdir().unwrap();
        let p = script(dir.path(), "p.sh", "cat > \"$1/context.txt\"\necho done");
        let out = run_program(&p, dir.path(), b"waybill-fixture-context\n", BUDGET, 1024).unwrap();
        assert_eq!(out, b"done\n");
        assert_eq!(std::fs::read(dir.path().join("context.txt")).unwrap(), b"waybill-fixture-context\n");
    }

    #[test]
    fn s1959_a_plugin_may_ignore_stdin() {
        let dir = tempfile::tempdir().unwrap();
        let p = script(dir.path(), "p.sh", "echo done");
        let big = vec![b'x'; 1 << 20];
        assert_eq!(run_program(&p, dir.path(), &big, BUDGET, 1024).unwrap(), b"done\n");
    }

    // US2 (T009): every failure.

    #[test]
    fn s1959_runner_failures() {
        let dir = tempfile::tempdir().unwrap();
        let one = Duration::from_secs(1);
        let exit3 = script(dir.path(), "exit3.sh", "exit 3");
        assert!(matches!(run_program(&exit3, dir.path(), b"", BUDGET, 1024), Err(RunError::Exit(s)) if s.code() == Some(3)));

        // `exec`, so the process stopped is the `sleep` and nothing is left
        // running after the test (nextest reports that as a leak).
        let slow = script(dir.path(), "slow.sh", "exec sleep 5");
        let t = Instant::now();
        assert!(matches!(run_program(&slow, dir.path(), b"", one, 1024), Err(RunError::Budget)));
        assert!(t.elapsed() < Duration::from_secs(3), "took {:?}", t.elapsed());

        // Analyze U1: exits, but a process of its own still holds stdout.
        let held = script(dir.path(), "held.sh", "sleep 2 &\necho partial");
        let t = Instant::now();
        assert!(matches!(run_program(&held, dir.path(), b"", one, 1024), Err(RunError::Budget)));
        assert!(t.elapsed() < Duration::from_millis(1900), "took {:?}", t.elapsed());
        // The `sleep` it left behind is the point of this case; let it end
        // before the test does, so nothing leaks past it.
        std::thread::sleep(Duration::from_millis(2500).saturating_sub(t.elapsed()));

        let loud = script(dir.path(), "loud.sh", "exec printf '%s' 0123456789abcdefXYZ");
        assert!(matches!(run_program(&loud, dir.path(), b"", BUDGET, 16), Err(RunError::OverLimit)));
        // Past the limit and still running: stopped at once, not at the
        // budget (mutation x2).
        let keeps = script(dir.path(), "keeps.sh", "printf '%s' 0123456789abcdefXYZ\nexec sleep 5");
        let t = Instant::now();
        assert!(matches!(run_program(&keeps, dir.path(), b"", BUDGET, 16), Err(RunError::OverLimit)));
        assert!(t.elapsed() < Duration::from_secs(3), "took {:?}", t.elapsed());
        // Past the limit only after it exited, from a process it left
        // behind: still refused (mutation x3).
        let late = script(dir.path(), "late.sh", "(sleep 0.5; printf '%s' 0123456789abcdefXYZ) &\nexit 0");
        assert!(matches!(run_program(&late, dir.path(), b"", BUDGET, 16), Err(RunError::OverLimit)));
        let quiet = script(dir.path(), "quiet.sh", "exec printf '%s' 0123456789abcdef");
        assert_eq!(run_program(&quiet, dir.path(), b"", BUDGET, 16).unwrap().len(), 16, "exactly the limit passes");

        let plain = dir.path().join("plain.sh");
        std::fs::write(&plain, "#!/bin/sh\necho x\n").unwrap();
        assert!(matches!(run_program(&plain, dir.path(), b"", BUDGET, 1024), Err(RunError::Spawn(e)) if e.kind() == std::io::ErrorKind::PermissionDenied));

        let no_shebang = dir.path().join("no-shebang");
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::write(&no_shebang, b"\x7fNOT-AN-EXECUTABLE").unwrap();
            std::fs::set_permissions(&no_shebang, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        // An executable with no `#!` line never succeeds, but how it fails
        // depends on the platform. Measured on macOS: it is run with /bin/sh
        // (an execvp-style fallback) and fails on its exit status. On Linux
        // (CI) that expectation failed; by glibc's posix_spawn it fails to
        // spawn (inference). A success would fail this assertion and print.
        let result = run_program(&no_shebang, dir.path(), b"", BUDGET, 1024);
        assert!(matches!(result, Err(RunError::Exit(_)) | Err(RunError::Spawn(_))), "{result:?}");
    }

    #[test]
    fn s1959_resolve_failures() {
        let dir = tempfile::tempdir().unwrap();
        let err = |named: &str, pin: Option<String>| format!("{:#}", resolve(&Plugin { named: named.into(), pin }).err().unwrap());
        let missing = dir.path().join("waybill-fixture-absent.sh");
        let e = err(missing.to_str().unwrap(), None);
        assert!(e.contains("waybill-fixture-absent.sh: no such file"), "{e}");
        let e = err(dir.path().to_str().unwrap(), None);
        assert!(e.contains("is a directory, not a program"), "{e}");

        let p = script(dir.path(), "p.sh", "echo x");
        let digest = data_encoding::HEXLOWER.encode(&Sha256::digest(std::fs::read(&p).unwrap()));
        assert_eq!(resolve(&Plugin { named: p.to_str().unwrap().into(), pin: Some(digest.clone()) }).unwrap().sha256, digest);
        let wrong = "0".repeat(64);
        let e = err(p.to_str().unwrap(), Some(wrong.clone()));
        assert!(e.contains(&format!("its sha256 is {digest}, not the pinned {wrong}")), "{e}");
    }

    /// R6: what each failure says, through `run`.
    #[test]
    fn s1959_messages() {
        let dir = tempfile::tempdir().unwrap();
        let msg = |body: &str, budget: u64| {
            let p = script(dir.path(), "m.sh", body);
            let plugin = Plugin { named: p.to_str().unwrap().into(), pin: None };
            format!("{:#}", run(&plugin, dir.path(), ScanMode::Path, false, Duration::from_secs(budget)).unwrap_err())
        };
        let e = msg("exit 3", 10);
        assert!(e.contains("m.sh: exited with exit status: 3"), "{e}");
        let e = msg("exec sleep 5", 1);
        assert!(e.contains("ran past its 1-second budget (--plugin-timeout-secs) and was stopped"), "{e}");
        let e = msg("echo not-json", 10);
        assert!(e.contains("m.sh: not a cataloger document"), "{e}");
        let e = msg("true", 10);
        assert!(e.contains("m.sh: not a cataloger document"), "writes nothing: {e}");
    }
}
