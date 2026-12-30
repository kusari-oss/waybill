//! Spec 1990 (#2129): the host's Go module cache, used only under
//! `--go-host-cache` on a directory scan (research R1, R2, R6).
//!
//! The scan command exports one decision, `WAYBILL_GO_HOST_CACHE`: `1` only
//! when the flag is given on a directory scan. The reader reads it through
//! `GoOptions`; the `go` children's environment (`scratch.rs`) and the
//! `go mod why` classification, which have no context, read it here.

use std::path::PathBuf;
use std::sync::OnceLock;

/// The variable `scan_cmd` writes on every scan.
pub const ENV: &str = "WAYBILL_GO_HOST_CACHE";

/// Whether this scan may use the host's module cache: the flag, on a
/// directory scan.
pub fn allowed() -> bool {
    std::env::var(ENV).map(|v| v == "1").unwrap_or(false)
}

/// The host's module cache, found as `go` finds it (FR-004): `go env
/// GOMODCACHE` when `go` is on PATH, which honours Go's configuration file;
/// otherwise `$GOMODCACHE` if non-empty, else the first `$GOPATH` entry's
/// `pkg/mod`, else `$HOME/go/pkg/mod`. `go env` runs once per process.
pub fn host_module_cache() -> Option<PathBuf> {
    // Spec 1991 (#2141, research R5): without the gate the cache is only
    // looked for, for the warning, so no `go` child runs: a child with the
    // user's home would write telemetry there, and one with the scan's would
    // report a cache under the scan's directory.
    if !allowed() {
        return from_environment();
    }
    static FROM_GO: OnceLock<Option<PathBuf>> = OnceLock::new();
    FROM_GO.get_or_init(from_go_env).clone().or_else(from_environment)
}

/// `go env GOMODCACHE`, bounded. `GOTOOLCHAIN=local`: never fetch a toolchain.
/// Run in the per-scan scratch directory, not waybill's working directory,
/// whose `go.mod` or `go.work` the child would otherwise see.
fn from_go_env() -> Option<PathBuf> {
    let dir = waybill_catalog::scratch::scratch_dir()?;
    // Only under the gate (`host_module_cache`), with the user's home: `go
    // env` reads the user's configuration file through it.
    let out = waybill_catalog::bounded::run_bounded_program_in(
        dir,
        "go",
        &["env", "GOMODCACHE"],
        &[("GOTOOLCHAIN", "local")],
        std::time::Duration::from_secs(10),
    )
    .ok()?;
    if !out.status_success {
        return None;
    }
    let path = String::from_utf8(out.stdout).ok()?.trim().to_string();
    (!path.is_empty()).then(|| PathBuf::from(path))
}

/// The environment variables alone, in `go`'s order.
pub fn from_environment() -> Option<PathBuf> {
    if let Some(m) = std::env::var_os("GOMODCACHE").filter(|v| !v.is_empty()) {
        return Some(PathBuf::from(m));
    }
    if let Some(first) = std::env::var_os("GOPATH")
        .filter(|v| !v.is_empty())
        .and_then(|v| std::env::split_paths(&v).find(|p| !p.as_os_str().is_empty()))
    {
        return Some(first.join("pkg").join("mod"));
    }
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"))?;
    Some(PathBuf::from(home).join("go").join("pkg").join("mod"))
}

/// FR-009 (research R6): without the gate, after a directory scan that read
/// Go modules, name the flag on stderr when the host has a module cache.
/// Nothing reaches the document.
pub fn warn_if_unread(read_go_modules: bool, directory_scan: bool) {
    if allowed() || !read_go_modules || !directory_scan {
        return;
    }
    if let Some(cache) = host_module_cache().filter(|c| c.is_dir()) {
        tracing::warn!(
            target: "waybill::scan_fs::package_db::golang::host_cache",
            cache = %cache.display(),
            "the host's Go module cache was not read; pass --go-host-cache to use it \
             (the document then records what it contributed in waybill:management-source)"
        );
    }
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;
    use waybill_catalog::env_guard::EnvGuard;

    /// FR-004: the environment, in `go`'s order.
    #[test]
    fn s1990_the_host_cache_from_the_environment() {
        let mut env = EnvGuard::acquire();
        env.set("GOMODCACHE", "/m");
        env.set("GOPATH", "/p");
        env.set("HOME", "/h");
        assert_eq!(from_environment(), Some(PathBuf::from("/m")));
        env.set("GOMODCACHE", "");
        assert_eq!(from_environment(), Some(PathBuf::from("/p").join("pkg").join("mod")));
        let two = std::env::join_paths([PathBuf::from("/first"), PathBuf::from("/second")]).unwrap();
        env.set("GOPATH", two.to_str().unwrap());
        assert_eq!(from_environment(), Some(PathBuf::from("/first").join("pkg").join("mod")));
        env.remove("GOPATH");
        assert_eq!(from_environment(), Some(PathBuf::from("/h").join("go").join("pkg").join("mod")));
    }

    #[test]
    fn s1990_allowed_reads_the_exported_decision() {
        let mut env = EnvGuard::acquire();
        env.remove(ENV);
        assert!(!allowed());
        env.set(ENV, "0");
        assert!(!allowed());
        env.set(ENV, "1");
        assert!(allowed());
    }
}
