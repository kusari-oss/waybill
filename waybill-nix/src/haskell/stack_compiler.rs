//! Spec 1678 (#1790) — the project compiler from a locked Stack project.
//!
//! For each `stack.yaml` with a `stack.yaml.lock` beside it, the compiler
//! comes from the first of these that applies (research R5, confirmed
//! against Stack's documentation in `measurements/stack-rules.md`):
//! 1. a `compiler:` key in `stack.yaml`;
//! 2. a compiler-only `snapshot:`/`resolver:` (`ghc-9.10.3`);
//! 3. a local custom snapshot file's own `compiler:`;
//! 4. the locked remote snapshot's `resolver.compiler`, retrieved over https
//!    and accepted only if its sha256 and size match the lock
//!    (`contracts/stack-snapshot-retrieval.md`).
//!
//! The release versions the boot libraries of the packages the lock governs,
//! from milestone 966's table, at tier `source`. Nothing is guessed: any
//! failure leaves them versionless with C170 `compiler-supplied`, and C219
//! gives the reason.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;

use sha2::{Digest, Sha256};
use waybill_common::resolution::ResolvedComponent;
use waybill_common::types::hash::ContentHash;

use super::{LockedSnapshot, StackProjectView};
use crate::nix::haskell_packages::closure_compilers::GhcRelease;
use crate::nix::haskell_packages::project_compiler::{
    host_system, CompilerOutcome, CompilerSource, NoCompiler, NoCompilerReason, ProjectCompiler,
};
use crate::nix::haskell_packages::{apply_compiler_version, boot_table, ANN_UNRESOLVED_REASON};

/// The cache root override, as `WAYBILL_NIXPKGS_CACHE` is for nixpkgs files.
pub const CACHE_ENV: &str = "WAYBILL_STACK_SNAPSHOT_CACHE";
/// The body cap when the lock records no size. Measured snapshots are
/// 0.6–0.7 MB (lts-19.21: 619,391 bytes; lts-24.35: 728,959).
const DEFAULT_CAP: u64 = 16 * 1024 * 1024;
/// C151 on a boot library this pass could not version (FR-009).
pub const REASON_STACK_BOOT: &str = "supplied by the GHC the Stack snapshot names; compiler not established";

/// Why a retrieval failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FetchFailure {
    Scheme,
    TooLarge,
    Unreachable(String),
}

/// Where snapshot bytes come from. A trait so the rules (scheme, cap,
/// digest, cache, offline) are testable without a network.
pub trait SnapshotSource {
    /// At most `cap` bytes from `url`; more than that is a failure.
    fn fetch(&self, url: &str, cap: u64) -> Result<Vec<u8>, FetchFailure>;
}

/// One bounded HTTPS GET, on its own thread for the reason
/// `nix::haskell_packages::fetch::HttpSource::fetch` gives: the blocking
/// client must not be dropped inside the scan's Tokio runtime.
pub struct HttpSnapshotSource {
    timeout: Duration,
}

impl HttpSnapshotSource {
    pub fn new(timeout_secs: u64) -> Self {
        Self { timeout: Duration::from_secs(timeout_secs) }
    }
}

impl SnapshotSource for HttpSnapshotSource {
    fn fetch(&self, url: &str, cap: u64) -> Result<Vec<u8>, FetchFailure> {
        if !url.starts_with("https://") {
            return Err(FetchFailure::Scheme);
        }
        let timeout = self.timeout;
        std::thread::scope(|scope| {
            scope
                .spawn(move || {
                    // No credentials, by design: a private mirror degrades.
                    let client = reqwest::blocking::Client::builder()
                        .timeout(timeout)
                        .build()
                        .map_err(|e| FetchFailure::Unreachable(e.to_string()))?;
                    let resp = client.get(url).send().map_err(|e| FetchFailure::Unreachable(e.to_string()))?;
                    if !resp.status().is_success() {
                        return Err(FetchFailure::Unreachable(format!("HTTP {}", resp.status())));
                    }
                    read_capped(resp, cap)
                })
                .join()
                .unwrap_or_else(|_| Err(FetchFailure::Unreachable("retrieval thread panicked".to_string())))
        })
    }
}

/// Read at most `cap` bytes; one more is a failure, not a truncation.
fn read_capped(r: impl Read, cap: u64) -> Result<Vec<u8>, FetchFailure> {
    let mut body = Vec::new();
    r.take(cap.saturating_add(1))
        .read_to_end(&mut body)
        .map_err(|e| FetchFailure::Unreachable(e.to_string()))?;
    if body.len() as u64 > cap {
        return Err(FetchFailure::TooLarge);
    }
    Ok(body)
}

fn cache_root() -> Option<PathBuf> {
    if let Ok(dir) = std::env::var(CACHE_ENV) {
        if !dir.is_empty() {
            return Some(PathBuf::from(dir));
        }
    }
    let home = std::env::var_os("HOME")?;
    Some(PathBuf::from(home).join(".cache").join("waybill").join("stack-snapshots"))
}

fn sha256_hex(bytes: &[u8]) -> String {
    data_encoding::HEXLOWER.encode(&Sha256::digest(bytes))
}

/// Whether `body` is the file the lock names.
fn matches(body: &[u8], digest: &ContentHash, size: Option<u64>) -> bool {
    sha256_hex(body) == digest.value.as_str() && size.is_none_or(|s| body.len() as u64 == s)
}

fn cache_read(digest: &ContentHash, size: Option<u64>) -> Option<Vec<u8>> {
    let path = cache_root()?.join(format!("{}.yaml", digest.value.as_str()));
    let body = std::fs::read(&path).ok()?;
    if matches(&body, digest, size) {
        return Some(body);
    }
    // A corrupt entry is discarded, never trusted.
    let _ = std::fs::remove_file(&path);
    None
}

fn cache_write(digest: &ContentHash, body: &[u8]) {
    let Some(root) = cache_root() else { return };
    if std::fs::create_dir_all(&root).is_err() {
        return;
    }
    let path = root.join(format!("{}.yaml", digest.value.as_str()));
    let tmp = root.join(format!(".{}.{}.tmp", digest.value.as_str(), std::process::id()));
    if std::fs::write(&tmp, body).is_ok() && std::fs::rename(&tmp, &path).is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
}

/// The verified bytes of a locked snapshot (the contract's table).
fn retrieve(snap: &LockedSnapshot, source: &dyn SnapshotSource, offline: bool) -> Result<Vec<u8>, NoCompilerReason> {
    let digest = ContentHash::sha256(&snap.sha256).map_err(|_| NoCompilerReason::SnapshotUnreachable)?;
    if let Some(body) = cache_read(&digest, snap.size) {
        return Ok(body);
    }
    if offline {
        return Err(NoCompilerReason::Offline);
    }
    let cap = snap.size.unwrap_or(DEFAULT_CAP);
    let body = source.fetch(&snap.url, cap).map_err(|e| {
        tracing::info!(target: "waybill::scan_fs::package_db::haskell::stack_compiler", url = %snap.url, failure = ?e, "stack-compiler: snapshot not retrieved");
        NoCompilerReason::SnapshotUnreachable
    })?;
    if !matches(&body, &digest, snap.size) {
        tracing::warn!(target: "waybill::scan_fs::package_db::haskell::stack_compiler", url = %snap.url, "stack-compiler: snapshot does not match the lock's sha256 and size; not used");
        return Err(NoCompilerReason::SnapshotSha256Mismatch);
    }
    cache_write(&digest, &body);
    Ok(body)
}

/// The compiler a snapshot file names: `resolver.compiler`, else a top-level
/// `compiler`.
pub fn snapshot_compiler(text: &str) -> Option<String> {
    #[derive(serde::Deserialize, Default)]
    #[serde(default)]
    struct Resolver {
        compiler: Option<String>,
    }
    #[derive(serde::Deserialize, Default)]
    #[serde(default)]
    struct Snapshot {
        resolver: Option<serde_yaml::Value>,
        compiler: Option<String>,
    }
    let s: Snapshot = serde_yaml::from_str(text).ok()?;
    s.resolver
        .and_then(|r| serde_yaml::from_value::<Resolver>(r).ok())
        .and_then(|r| r.compiler)
        .or(s.compiler)
}

/// `path` relative to `root`, `/`-separated, for C219 `evidence`.
fn relative(root: &Path, path: &Path) -> String {
    let rel = path.strip_prefix(root).unwrap_or(path);
    rel.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/")
}

/// Research R5's order, for one locked project.
pub fn resolve(
    project: &StackProjectView,
    root: &Path,
    source: &dyn SnapshotSource,
    offline: bool,
) -> CompilerOutcome {
    let established = |label: &str, src: CompilerSource, evidence: &Path| -> CompilerOutcome {
        match GhcRelease::from_label(label.trim()) {
            Some(release) => Ok(ProjectCompiler {
                release,
                source: src,
                system: host_system(),
                evidence: Some(relative(root, evidence)),
                sets: Vec::new(),
            }),
            None => Err(NoCompiler::new(NoCompilerReason::ReleaseUnparseable)),
        }
    };
    if let Some(k) = &project.compiler_key {
        return established(k, CompilerSource::StackCompilerKey, &project.stack_yaml);
    }
    if let Some(snap) = &project.snapshot {
        if snap.starts_with("ghc-") {
            return established(snap, CompilerSource::StackCompilerResolver, &project.stack_yaml);
        }
        if snap.ends_with(".yaml") && !snap.contains("://") {
            if let Some(dir) = project.stack_yaml.parent() {
                let local = dir.join(snap);
                let own = std::fs::read_to_string(&local)
                    .ok()
                    .and_then(|t| serde_yaml::from_str::<serde_yaml::Value>(&t).ok())
                    .and_then(|v| v.get("compiler").and_then(serde_yaml::Value::as_str).map(str::to_string));
                if let Some(c) = own {
                    return established(&c, CompilerSource::StackCompilerKey, &local);
                }
            }
        }
    }
    let Some(remote) = &project.remote else {
        return Err(NoCompiler::new(NoCompilerReason::SnapshotUnreachable));
    };
    let body = retrieve(remote, source, offline).map_err(NoCompiler::new)?;
    let Some(label) = std::str::from_utf8(&body).ok().and_then(snapshot_compiler) else {
        return Err(NoCompiler::new(NoCompilerReason::SnapshotNamesNoCompiler));
    };
    established(&label, CompilerSource::StackSnapshot, &project.lock)
}

/// The canonical directories of a component's declaring manifests.
fn manifest_dirs(c: &ResolvedComponent, root: &Path) -> Vec<PathBuf> {
    c.evidence
        .source_file_paths
        .iter()
        .filter(|p| !p.is_empty())
        .filter_map(|p| {
            let p = Path::new(p);
            let abs = if p.is_absolute() { p.to_path_buf() } else { root.join(p) };
            abs.parent().map(|d| std::fs::canonicalize(d).unwrap_or_else(|_| d.to_path_buf()))
        })
        .collect()
}

/// Mark a boot library this pass could not version (FR-009).
fn mark_compiler_supplied(c: &mut ResolvedComponent) {
    c.extra_annotations
        .insert(ANN_UNRESOLVED_REASON.to_string(), serde_json::Value::String("compiler-supplied".to_string()));
    c.extra_annotations
        .insert("waybill:unresolved-reason".to_string(), serde_json::Value::String(REASON_STACK_BOOT.to_string()));
}

/// What the pass did, for C219 and for milestone 1276's scope exemption.
#[derive(Debug, Default)]
pub struct StackApplied {
    /// One per locked project, in `projects` order.
    pub outcomes: Vec<CompilerOutcome>,
    /// The names this pass classified as boot libraries, versioned or not.
    /// They join the nixpkgs pass's `boot_libraries`, so a reader's
    /// non-runtime scope on a library the compiler supplies is withdrawn here
    /// as it is there (invariant I9).
    pub boot_names: std::collections::BTreeSet<String>,
}

/// Version the boot libraries of every package a lock governs, and report
/// each locked project's outcome for C219. Renames are recorded so edges
/// can be rewritten (#980).
pub fn apply(
    components: &mut [ResolvedComponent],
    root: &Path,
    projects: &[StackProjectView],
    source: &dyn SnapshotSource,
    offline: bool,
    renames: &mut Vec<(String, String)>,
) -> StackApplied {
    let outcomes: Vec<CompilerOutcome> = projects.iter().map(|p| resolve(p, root, source, offline)).collect();
    let mut boot_names = std::collections::BTreeSet::new();
    let table = boot_table::table();
    let union = table.all_names();
    let mut versioned = 0usize;
    let mut supplied = 0usize;
    for c in components.iter_mut() {
        if !c.purl.as_str().starts_with("pkg:hackage/") || !c.version.is_empty() {
            continue;
        }
        let dirs = manifest_dirs(c, root);
        let governing: Vec<&CompilerOutcome> = projects
            .iter()
            .zip(&outcomes)
            .filter(|(p, _)| dirs.iter().any(|d| p.governed_dirs.contains(d)))
            .map(|(_, o)| o)
            .collect();
        if governing.is_empty() {
            continue;
        }
        // One release, from every governing lock, that the table has.
        let releases: std::collections::BTreeSet<&GhcRelease> =
            governing.iter().filter_map(|o| o.as_ref().ok()).map(|p| &p.release).collect();
        let usable = match (releases.len(), governing.iter().all(|o| o.is_ok())) {
            (1, true) => governing.first().and_then(|o| o.as_ref().ok()).filter(|p| table.has_release(&p.release.version)),
            _ => None,
        };
        match usable {
            Some(p) => {
                let Some(names) = table.names(&p.release.version) else { continue };
                if !names.contains(&c.name) {
                    continue;
                }
                boot_names.insert(c.name.clone());
                match table.version_of(&p.release.version, &c.name, &p.system) {
                    Some(v) => {
                        apply_compiler_version(c, &p.release, v, false, renames);
                        versioned += 1;
                    }
                    // `Win32` off Windows: shipped by the release, not here.
                    None => {
                        mark_compiler_supplied(c);
                        supplied += 1;
                    }
                }
            }
            None if union.contains(&c.name) => {
                boot_names.insert(c.name.clone());
                mark_compiler_supplied(c);
                supplied += 1;
            }
            None => {}
        }
    }
    if !projects.is_empty() {
        tracing::info!(
            target: "waybill::scan_fs::package_db::haskell::stack_compiler",
            projects = projects.len(),
            established = outcomes.iter().filter(|o| o.is_ok()).count(),
            versioned,
            compiler_supplied = supplied,
            "stack-compiler: boot libraries of Stack-locked packages (spec 1678)"
        );
    }
    StackApplied { outcomes, boot_names }
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;
    use waybill_catalog::env_guard::EnvGuard;
    use std::cell::RefCell;

    const BODY: &str = "packages: []\nresolver:\n  compiler: ghc-9.10.3\n";

    struct Stub {
        body: Result<Vec<u8>, FetchFailure>,
        calls: RefCell<u32>,
    }

    impl Stub {
        fn ok(body: &str) -> Self {
            Self { body: Ok(body.as_bytes().to_vec()), calls: RefCell::new(0) }
        }
    }

    impl SnapshotSource for Stub {
        fn fetch(&self, _url: &str, cap: u64) -> Result<Vec<u8>, FetchFailure> {
            *self.calls.borrow_mut() += 1;
            let body = self.body.clone()?;
            read_capped(body.as_slice(), cap)
        }
    }

    fn locked(body: &str) -> LockedSnapshot {
        LockedSnapshot {
            url: "https://waybill-fixture.invalid/lts/24/35.yaml".to_string(),
            sha256: sha256_hex(body.as_bytes()),
            size: Some(body.len() as u64),
        }
    }

    fn cache() -> (tempfile::TempDir, EnvGuard) {
        let dir = tempfile::tempdir().unwrap();
        let guard = EnvGuard::setup(&[(CACHE_ENV, Some(dir.path().to_str().unwrap()))]);
        (dir, guard)
    }

    #[test]
    fn s1678_snapshot_verified_body_is_cached_and_parsed() {
        let (_d, _g) = cache();
        let s = Stub::ok(BODY);
        assert_eq!(retrieve(&locked(BODY), &s, false).unwrap(), BODY.as_bytes());
        assert_eq!(*s.calls.borrow(), 1);
        // A hit makes no call, offline too.
        assert_eq!(retrieve(&locked(BODY), &s, true).unwrap(), BODY.as_bytes());
        assert_eq!(*s.calls.borrow(), 1);
        assert_eq!(snapshot_compiler(BODY).as_deref(), Some("ghc-9.10.3"));
    }

    #[test]
    fn s1678_snapshot_wrong_digest_or_length_is_refused_and_not_cached() {
        let (_d, _g) = cache();
        let mut snap = locked(BODY);
        snap.sha256 = sha256_hex(b"something else");
        assert_eq!(retrieve(&snap, &Stub::ok(BODY), false), Err(NoCompilerReason::SnapshotSha256Mismatch));
        let mut snap = locked(BODY);
        snap.size = Some(BODY.len() as u64 - 1);
        // The cap stops one byte short of the body: refused before hashing.
        assert_eq!(retrieve(&snap, &Stub::ok(BODY), false), Err(NoCompilerReason::SnapshotUnreachable));
        let mut snap = locked(BODY);
        snap.size = Some(BODY.len() as u64 + 1);
        assert_eq!(retrieve(&snap, &Stub::ok(BODY), false), Err(NoCompilerReason::SnapshotSha256Mismatch));
        // Nothing was cached: offline now misses.
        assert_eq!(retrieve(&locked(BODY), &Stub::ok(BODY), true), Err(NoCompilerReason::Offline));
    }

    #[test]
    fn s1678_snapshot_body_over_the_cap_is_aborted() {
        assert_eq!(read_capped(&b"0123456789"[..], 9), Err(FetchFailure::TooLarge));
        assert_eq!(read_capped(&b"0123456789"[..], 10).unwrap().len(), 10);
    }

    #[test]
    fn s1678_snapshot_http_is_refused_without_a_request() {
        let s = HttpSnapshotSource::new(1);
        assert_eq!(s.fetch("http://127.0.0.1:9/x.yaml", 10), Err(FetchFailure::Scheme));
        assert_eq!(s.fetch("file:///etc/passwd", 10), Err(FetchFailure::Scheme));
    }

    #[test]
    fn s1678_snapshot_corrupt_cache_entry_is_discarded() {
        let (d, _g) = cache();
        let snap = locked(BODY);
        std::fs::write(d.path().join(format!("{}.yaml", snap.sha256)), "tampered").unwrap();
        let s = Stub::ok(BODY);
        assert_eq!(retrieve(&snap, &s, false).unwrap(), BODY.as_bytes());
        assert_eq!(*s.calls.borrow(), 1, "the corrupt entry was not trusted");
    }

    #[test]
    fn s1678_snapshot_offline_miss_makes_no_call() {
        let (_d, _g) = cache();
        let s = Stub::ok(BODY);
        assert_eq!(retrieve(&locked(BODY), &s, true), Err(NoCompilerReason::Offline));
        assert_eq!(*s.calls.borrow(), 0);
        let bad = LockedSnapshot { sha256: "not-hex".into(), ..locked(BODY) };
        assert_eq!(retrieve(&bad, &s, false), Err(NoCompilerReason::SnapshotUnreachable));
    }

    fn project(dir: &Path, stack_yaml: &str, remote: Option<LockedSnapshot>) -> StackProjectView {
        std::fs::write(dir.join("stack.yaml"), stack_yaml).unwrap();
        let v: serde_yaml::Value = serde_yaml::from_str(stack_yaml).unwrap();
        let key = |k: &str| v.get(k).and_then(serde_yaml::Value::as_str).map(str::to_string);
        StackProjectView {
            stack_yaml: dir.join("stack.yaml"),
            lock: dir.join("stack.yaml.lock"),
            compiler_key: key("compiler"),
            snapshot: key("snapshot").or_else(|| key("resolver")),
            remote,
            governed_dirs: vec![dir.to_path_buf()],
        }
    }

    #[test]
    fn s1678_stack_order() {
        let (_d, _g) = cache();
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let unusable = Stub { body: Err(FetchFailure::Unreachable("down".into())), calls: RefCell::new(0) };
        let label = |o: &CompilerOutcome| o.as_ref().map(|p| (p.release.label.clone(), p.source, p.evidence.clone())).map_err(|e| e.reason);

        // 1. `compiler:` wins over everything, with no retrieval.
        let p = project(root, "resolver: lts-24.35\ncompiler: ghc-9.6.6\n", Some(locked(BODY)));
        assert_eq!(label(&resolve(&p, root, &unusable, false)), Ok(("ghc-9.6.6".into(), CompilerSource::StackCompilerKey, Some("stack.yaml".into()))));
        // 2. A compiler-only snapshot, under either key.
        for y in ["resolver: ghc-9.8.4\n", "snapshot: ghc-9.8.4\n"] {
            let p = project(root, y, Some(locked(BODY)));
            assert_eq!(label(&resolve(&p, root, &unusable, false)), Ok(("ghc-9.8.4".into(), CompilerSource::StackCompilerResolver, Some("stack.yaml".into()))), "{y}");
        }
        assert_eq!(*unusable.calls.borrow(), 0);
        // 3. A local custom snapshot's own `compiler:`.
        std::fs::write(root.join("snapshot.yaml"), "resolver: lts-24.35\ncompiler: ghc-9.6.6\n").unwrap();
        let p = project(root, "resolver: snapshot.yaml\n", Some(locked(BODY)));
        assert_eq!(label(&resolve(&p, root, &unusable, false)), Ok(("ghc-9.6.6".into(), CompilerSource::StackCompilerKey, Some("snapshot.yaml".into()))));
        // ... and without one, the locked snapshot.
        std::fs::write(root.join("snapshot.yaml"), "resolver: lts-24.35\n").unwrap();
        let p = project(root, "resolver: snapshot.yaml\n", Some(locked(BODY)));
        assert_eq!(label(&resolve(&p, root, &Stub::ok(BODY), false)), Ok(("ghc-9.10.3".into(), CompilerSource::StackSnapshot, Some("stack.yaml.lock".into()))));
        // 4. Failures give reasons, never a release.
        // (A body this test has not already cached, so offline misses.)
        let uncached = "resolver:\n  compiler: ghc-9.12.2\n";
        let p = project(root, "resolver: lts-24.35\n", Some(locked(uncached)));
        assert_eq!(label(&resolve(&p, root, &unusable, true)), Err(NoCompilerReason::Offline));
        let p = project(root, "resolver: lts-24.35\n", Some(locked("packages: []\n")));
        assert_eq!(label(&resolve(&p, root, &Stub::ok("packages: []\n"), false)), Err(NoCompilerReason::SnapshotNamesNoCompiler));
        let p = project(root, "compiler: ghc-9.13.20250101.1\n", None);
        assert_eq!(label(&resolve(&p, root, &unusable, false)), Err(NoCompilerReason::ReleaseUnparseable));
        let p = project(root, "resolver: lts-24.35\n", None);
        assert_eq!(label(&resolve(&p, root, &unusable, false)), Err(NoCompilerReason::SnapshotUnreachable));
    }

    #[test]
    fn s1678_snapshot_compiler_reads_both_layouts() {
        assert_eq!(snapshot_compiler("compiler: ghc-8.10.7\npackages: []\n").as_deref(), Some("ghc-8.10.7"));
        assert_eq!(snapshot_compiler("resolver:\n  compiler: ghc-9.0.2\n").as_deref(), Some("ghc-9.0.2"));
        assert_eq!(snapshot_compiler("packages: []\n"), None);
        assert_eq!(snapshot_compiler(": : not yaml"), None);
    }
}
