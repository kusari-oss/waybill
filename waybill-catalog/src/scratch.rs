//! Spec 1975 (#2035): the per-scan scratch directory,
//! `<temp>/waybill-scratch-<pid>-<nonce>/`. A child process a reader runs gets
//! a subdirectory of it for anything it would write beside the scanned files
//! (Go's `go.work.sum` and `go.sum`, Gradle's `--project-cache-dir`, a git
//! clone), and [`ScratchRootGuard`] removes the whole directory when the scan
//! ends: a child a caller stopped waiting for may still be running, and its
//! late write then lands in a removed directory and fails harmlessly.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

static SCRATCH_ROOT: OnceLock<PathBuf> = OnceLock::new();

/// The per-scan scratch directory, named on first use.
pub fn scratch_root() -> &'static Path {
    SCRATCH_ROOT.get_or_init(|| {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.subsec_nanos())
            .unwrap_or(0);
        std::env::temp_dir().join(format!("waybill-scratch-{}-{nonce:08x}", std::process::id()))
    })
}

/// The per-scan scratch directory itself, created: a neutral working
/// directory for a `go` child that has no tree of its own (spec 1990's `go
/// env GOMODCACHE`). Removed with the scan, like everything under it.
pub fn scratch_dir() -> Option<&'static Path> {
    let root = scratch_root();
    std::fs::create_dir_all(root).ok()?;
    Some(root)
}

/// A subdirectory of the per-scan scratch directory, removed when dropped.
/// Gradle's `--project-cache-dir` uses one too (spec 1975).
pub fn scratch_subdir(prefix: &str) -> std::io::Result<tempfile::TempDir> {
    let root = scratch_root();
    std::fs::create_dir_all(root)?;
    tempfile::Builder::new().prefix(prefix).tempdir_in(root)
}

/// Removes the per-scan scratch directory when dropped. `scan_cmd::execute`
/// holds one for the whole scan.
#[must_use = "the scratch directory is removed when the guard is dropped"]
pub struct ScratchRootGuard(());

impl ScratchRootGuard {
    // A guard is made where the scan starts, never by default.
    #[allow(clippy::new_without_default)]
    pub fn new() -> ScratchRootGuard {
        ScratchRootGuard(())
    }
}

impl Drop for ScratchRootGuard {
    fn drop(&mut self) {
        if let Some(root) = SCRATCH_ROOT.get() {
            let _ = std::fs::remove_dir_all(root);
        }
    }
}
