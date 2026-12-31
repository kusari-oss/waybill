//! Read Cargo/Rust package metadata from `Cargo.lock`.
//!
//! Supported formats:
//!
//! - **v1**: versionless lockfiles, optional legacy `[root]` entry, and
//!   checksums keyed by full package identity in `[metadata]`.
//! - **v2**: versionless lockfiles with per-package checksums.
//! - **v3** (Cargo ≥ 1.53): `[[package]]` blocks with `name`, `version`,
//!   `source`, `checksum`, `dependencies`.
//! - **v4**: the same package fields as v3.
//!
//! Source-kind classification (R10):
//! - `source = "registry+https://..."` → registry crate. Gets SHA-256
//!   `ContentHash` from `checksum`.
//! - `source = "git+https://..."` → git coord. `source_type = "git"`.
//! - `source = "path+file://..."` → workspace-local. `source_type =
//!   "path"`.
//! - `source` absent → the entry IS the workspace root. `source_type =
//!   "workspace"` (no component emitted at read time; left to the
//!   caller to decide whether to publish).

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::Duration;

use waybill_common::divergence::{
    DivergenceReason, DivergenceRecord, DIVERGENCE_SCHEMA_VERSION,
};
use waybill_common::types::hash::ContentHash;
use waybill_common::types::purl::{encode_purl_segment, Purl};

use waybill_catalog::entry::PackageDbEntry;
use waybill_catalog::declared_license::{self, DeclaredLicense};

mod source;
pub mod sections;
pub mod configured;
pub mod git_checkout;
pub mod host_cache;
pub use source::{from_crates_io, LockSource};

// Milestone 664 US2 T037: shared-walker migration types.
use waybill_catalog::walk_registry::{
    globset_from_patterns, ReaderId, ReaderRegistration, ReaderRegistryBuilder,
    SharedWalker, SharedWalkerContext,
};
use std::sync::{Arc, Mutex};

/// Unknown lockfile versions are fatal rather than silently losing dependencies.
#[derive(Debug, thiserror::Error)]
pub enum CargoError {
    #[error("unsupported Cargo.lock format version {version} at {path}; supported versions: 1-4")]
    LockfileUnsupportedVersion { path: PathBuf, version: u64 },
}

// -----------------------------------------------------------------
// Milestone 205 (#593) — cargo metadata subprocess + fallback types
// -----------------------------------------------------------------

/// Failure classes from `cargo metadata --format-version 1 --offline
/// --locked` shell-out. Every variant maps to the FR-004 fallback
/// path: emit a WARN log naming the workspace + reason, then record
/// the activation set as [`FeatureActivation::Unknown`] — safe over-
/// inclusion, every optional dep classifying Runtime so downstream
/// vuln-scanners never miss shipped deps.
///
/// Until #1272 this comment described the right behaviour and the
/// code did the opposite: the fallback left an empty `HashSet`, which
/// the classifier read as "nothing is activated", so every optional
/// dep classified `Optional` and was emitted `scope: "excluded"`.
/// Three places described the intent and the one place that executed
/// contradicted them. The mechanism is now a type that cannot express
/// the confusion — see [`FeatureActivation`].
///
/// Display strings are wire-stable per data-model E1 (tests grep
/// stderr for them).
#[derive(Debug, thiserror::Error)]
pub(super) enum CargoMetadataResolveFailure {
    #[error("`cargo` binary not found on $PATH")]
    BinaryNotFound,
    #[error("`cargo metadata` exited with code {code}; stderr head: {stderr_head}")]
    NonZeroExit { code: i32, stderr_head: String },
    #[error("`cargo metadata` exceeded {timeout_secs}s timeout")]
    Timeout { timeout_secs: u64 },
    #[error("`cargo metadata` JSON parse failed: {source}")]
    ParseError { source: serde_json::Error },
    #[error("`cargo metadata` I/O error: {0}")]
    IoError(#[from] std::io::Error),
    /// A `resolve.nodes[].deps[].pkg` id with no entry in `packages[]`.
    /// Cargo has never produced one in observation; if it does, the
    /// set would silently lose that dependency, and a lost dependency
    /// classifies as not activated — the false-negative direction. So
    /// it is a failure and takes the no-evidence fallback instead.
    #[error("`cargo metadata` resolve references package id {id} absent from `packages`")]
    UnresolvedPackageId { id: String },
    /// Spec 1975 (#2035, #1303): `Cargo.lock` is out of date with the
    /// manifests. `cargo metadata` would rewrite it, and `--locked` keeps
    /// it from writing into the scanned tree.
    #[error("`Cargo.lock` is out of date with the manifests, and the scan does not rewrite it (`cargo metadata --locked`); stderr head: {stderr_head}")]
    LockfileStale { stderr_head: String },
}

/// What is known about which optional dependencies Cargo's resolved
/// feature set actually activates.
///
/// Three-valued on purpose, and the distinction between the first two
/// values is the whole reason this type exists. `Known(set)` with an
/// empty set means `cargo metadata` ran and activated nothing;
/// `Unknown` means waybill never found out. A bare `HashSet<String>`
/// expressed both as "empty", and the classifier read "empty" as
/// "nothing is activated".
///
/// That conflation is #1272. Under it, every declared-optional
/// dependency classified [`LifecycleScope::Optional`] — emitted
/// `scope: "excluded"` — whenever the subprocess was skipped or
/// failed, which is the common case: `--offline` skips it outright
/// (#771) and a cold registry cache fails it. On the `rust-ripgrep`
/// corpus target that labelled three dependencies the binary actually
/// ships — `log`, `serde` and `serde_json`, two of them declared
/// non-optionally in the workspace root's own `[dependencies]` — as
/// excluded from the build.
///
/// `Unknown` therefore answers "treat as activated" for every name.
/// That is the direction milestone 205's own FR-004 documented, in
/// the words of the module doc above: *safe over-inclusion — every
/// optional dep flips to Runtime so downstream vuln-scanners never
/// miss shipped deps*. The two directions are not symmetric. Over-
/// including a dependency that does not ship costs a false positive
/// in a downstream scanner; under-including one that does ship costs
/// a false negative, and a false negative is the failure this field
/// exists to prevent.
#[derive(Debug, Clone)]
pub(super) enum FeatureActivation {
    /// The activated dependencies are known. An empty set is
    /// meaningful: nothing is activated.
    Known(ActivatedSet),
    /// The subprocess was skipped or failed, so there is no activation
    /// information at all. Distinct from `Known(empty)`.
    ///
    /// Carries *why*, because the three causes call for different
    /// reactions from whoever reads the document: `--offline` is a
    /// choice the operator made, a missing manifest is a property of
    /// the tree, and a failed subprocess is an environment defect to
    /// go and fix. #1300.
    Unknown(NoEvidenceReason),
}

/// The activated dependencies, in whichever identity the evidence
/// carries. Both are Cargo.lock package names, never library names.
#[derive(Debug, Clone)]
pub(super) enum ActivatedSet {
    /// From `cargo metadata`: the `(name, version)` of every package
    /// the resolve graph depends on.
    ///
    /// Versioned because Cargo.lock can hold two versions of a crate
    /// with different answers — one arriving transitively and shipping,
    /// another declared optional and enabled by nothing. A name-only
    /// key gives both the same answer. #1429.
    Packages(HashSet<(String, String)>),
    /// From a manifest's own default-feature closure (#1302): resolved
    /// package names. A manifest names no versions, so this is as
    /// precise as that evidence gets.
    Names(HashSet<String>),
}

impl ActivatedSet {
    fn contains(&self, name: &str, version: &str) -> bool {
        match self {
            ActivatedSet::Packages(set) => set.contains(&(name.to_string(), version.to_string())),
            ActivatedSet::Names(set) => set.contains(name),
        }
    }
}

/// Why waybill has no feature-activation evidence for a cargo
/// workspace. Reaches the emitted document as the C199
/// `waybill:cargo-activation-evidence` value, so the strings are a
/// closed wire vocabulary: changing one is a format change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum NoEvidenceReason {
    /// A `Cargo.lock` with no `Cargo.toml` beside it. There is no
    /// manifest to read features from, so there is nothing to run.
    NoManifest,
    /// The operator passed `--offline` (or set `WAYBILL_OFFLINE`), so
    /// the subprocess was deliberately skipped — see #771 for why it
    /// is skipped outright rather than run with `--offline`.
    Offline,
    /// `cargo metadata` ran and failed: no cargo binary, a cold
    /// registry cache, a resolution error, or a timeout.
    CargoMetadataFailed,
    /// Spec 1975: `Cargo.lock` is out of date with the manifests, so
    /// `cargo metadata --locked` refused rather than rewrite it.
    LockfileStale,
    /// Spec 1990 (#2134): an online scan without `--cargo-host-cache`, so
    /// `cargo metadata`, which resolves against the host's cargo home, did
    /// not run.
    NoHostCache,
}

impl NoEvidenceReason {
    /// The C199 wire value. `absent-` prefixed so a reader can tell
    /// at a glance that the annotation reports a *lack* of evidence
    /// rather than a finding.
    fn as_annotation_value(self) -> &'static str {
        match self {
            NoEvidenceReason::NoManifest => "absent-no-manifest",
            NoEvidenceReason::Offline => "absent-offline",
            NoEvidenceReason::CargoMetadataFailed => "absent-cargo-metadata-failed",
            NoEvidenceReason::LockfileStale => "absent-lockfile-stale",
            NoEvidenceReason::NoHostCache => "absent-no-cargo-host-cache",
        }
    }
}

impl FeatureActivation {
    /// Whether the Cargo.lock package `name`@`version` is to be treated
    /// as activated — i.e. as shipping.
    ///
    /// `Unknown` answers `true` for every package, so the caller's
    /// "declared optional AND not activated" test cannot fire without
    /// evidence. See the type's documentation for why that direction
    /// and not the other.
    fn treats_as_activated(&self, name: &str, version: &str) -> bool {
        match self {
            FeatureActivation::Known(activated) => activated.contains(name, version),
            FeatureActivation::Unknown(_) => true,
        }
    }

    /// `Some(reason)` when there is no activation evidence.
    ///
    /// The classifier uses this to say so in the document. Without it
    /// the two meanings of `Runtime` for a declared-optional
    /// dependency — "the resolved feature set activates this" and
    /// "nobody found out" — are indistinguishable on the wire, which
    /// is #1300.
    fn no_evidence_reason(&self) -> Option<NoEvidenceReason> {
        match self {
            FeatureActivation::Known(_) => None,
            FeatureActivation::Unknown(reason) => Some(*reason),
        }
    }
}

/// Milestone 205 (FR-002 / FR-006): read `WAYBILL_CARGO_METADATA_TIMEOUT_SECS`
/// env var; parse as `u64`; clamp to `[1, 3600]`; default 60 on
/// absent/parse-fail. Mirrors m203's `resolve_render_timeout`
/// posture (silent parse-failure fallback matches every waybill
/// env-var handler since m089).
fn resolve_cargo_metadata_timeout() -> Duration {
    const DEFAULT_SECS: u64 = 60;
    const MIN_SECS: u64 = 1;
    const MAX_SECS: u64 = 3600;
    let secs = std::env::var("WAYBILL_CARGO_METADATA_TIMEOUT_SECS")
        .ok()
        .and_then(|s| s.parse::<u64>().ok())
        .map(|n| n.clamp(MIN_SECS, MAX_SECS))
        .unwrap_or(DEFAULT_SECS);
    Duration::from_secs(secs)
}

/// Spec 1975: whether cargo refused because `--locked` kept it from
/// creating or updating `Cargo.lock`. cargo 1.98.1 says "cannot update
/// the lock file … because --locked was passed to prevent this" (or
/// "cannot create"); older cargo said "… needs to be updated but --locked
/// was passed to prevent this".
fn refused_by_locked(stderr: &str) -> bool {
    stderr.contains("--locked was passed")
}

fn cargo_metadata_cap_stderr_lines(bytes: &[u8], max_lines: usize) -> String {
    let text = String::from_utf8_lossy(bytes);
    text.lines().take(max_lines).collect::<Vec<_>>().join("\n")
}

/// Milestone 205 (#593) — shell out to `cargo metadata --format-
/// version 1 --offline --locked` in `workspace_root`; parse the JSON;
/// return the `(name, version)` of every package Cargo's actual
/// resolver activates under the enabled feature set (see
/// [`activated_packages_from_metadata`]). The classifier in
/// `parse_lockfile` treats this as the ground truth for "which
/// optional deps are truly optional in effect."
///
/// **Flag rationale** (data-model E3 + FR-006):
/// - `--offline` — REQUIRED per FR-006. Blocks cargo from reaching
///   over the wire to update the registry index. Without it a
///   workspace whose Cargo.toml declares a dep whose version isn't
///   in the local index cache would trigger a network fetch.
///
/// - `--locked` — spec 1975 (#2035, #1303). Without it, cargo rewrites
///   a `Cargo.lock` that is out of date with the manifests, writing into
///   the scanned tree (measured: a package version bumped after locking).
///   With it, cargo refuses exactly then, and succeeds on an up-to-date
///   lock without writing (measured, cargo 1.98.1). A refusal is
///   [`CargoMetadataResolveFailure::LockfileStale`], recorded as C199
///   `absent-lockfile-stale`. Milestone 205 left `--locked` off and
///   accepted the rewrite; a scan no longer writes into its input.
///
/// On failure (BinaryNotFound / NonZeroExit / Timeout / ParseError
/// / IoError) → FR-004 fallback handles uniformly.
///
/// Follows the m055 subprocess-with-timeout pattern (thread + mpsc
/// + recv_timeout) verbatim.
pub(super) fn resolve_activated_deps_via_cargo_metadata(
    workspace_root: &Path,
    timeout: Duration,
) -> Result<(HashSet<(String, String)>, sections::MetadataFacts), CargoMetadataResolveFailure> {
    use std::process::Command;
    use std::sync::mpsc;
    use std::thread;

    // Probe: `cargo --version` — fails fast on missing binary.
    match Command::new("cargo").arg("--version").output() {
        Ok(_) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Err(CargoMetadataResolveFailure::BinaryNotFound);
        }
        Err(e) => return Err(CargoMetadataResolveFailure::IoError(e)),
    }

    let (tx, rx) = mpsc::channel();
    let ws_owned = workspace_root.to_path_buf();
    thread::spawn(move || {
        let result = Command::new("cargo")
            .args(["metadata", "--format-version", "1", "--offline", "--locked"])
            .current_dir(&ws_owned)
            .output();
        let _ = tx.send(result);
    });

    let output = match rx.recv_timeout(timeout) {
        Ok(Ok(o)) => o,
        Ok(Err(e)) => return Err(CargoMetadataResolveFailure::IoError(e)),
        Err(_) => {
            return Err(CargoMetadataResolveFailure::Timeout {
                timeout_secs: timeout.as_secs(),
            });
        }
    };

    if !output.status.success() {
        let stderr_head = cargo_metadata_cap_stderr_lines(&output.stderr, 20);
        if refused_by_locked(&String::from_utf8_lossy(&output.stderr)) {
            return Err(CargoMetadataResolveFailure::LockfileStale { stderr_head });
        }
        return Err(CargoMetadataResolveFailure::NonZeroExit {
            code: output.status.code().unwrap_or(-1),
            stderr_head,
        });
    }

    let parsed: serde_json::Value = serde_json::from_slice(&output.stdout)
        .map_err(|source| CargoMetadataResolveFailure::ParseError { source })?;
    // Spec 1976: the same output also says which edges are build-only and
    // which packages are proc-macros (research R4).
    let facts = sections::MetadataFacts::from_metadata(&parsed);
    activated_packages_from_metadata(&parsed).map(|activated| (activated, facts))
}

/// Spec 1976 (#2020): a member's dependency kinds from its own manifest
/// sections (research R4), and its proc-macro mark when its manifest says
/// `[lib] proc-macro = true`.
fn mark_member_kinds(entry: &mut PackageDbEntry, member_sections: Option<&CargoTomlSections>, manifest_path: &Path) {
    if let Some(member) = member_sections {
        let kinds = sections::member_kinds(member, &entry.depends);
        sections::set_kinds(entry, &kinds);
    }
    if sections::manifest_is_proc_macro(manifest_path) {
        entry
            .extra_annotations
            .insert(sections::PROC_MACRO_KEY.to_string(), serde_json::Value::Bool(true));
    }
}

/// #1429 — the `(name, version)` of every package that some
/// `resolve.nodes[].deps[]` entry points at, read through its `pkg` id.
///
/// Not `deps[].name`: that is the dependency's *library* name, in which
/// hyphens become underscores and a `package = "…"` rename appears under
/// the rename. The classifier matches Cargo.lock package names, so a
/// set built from `name` missed `waybill-fixture-hy` (reported as
/// `waybill_fixture_hy`) and every renamed dependency, and emitted them
/// `scope: "excluded"` although the default features turn them on.
fn activated_packages_from_metadata(
    metadata: &serde_json::Value,
) -> Result<HashSet<(String, String)>, CargoMetadataResolveFailure> {
    let mut identity: HashMap<&str, (&str, &str)> = HashMap::new();
    for pkg in metadata
        .get("packages")
        .and_then(|v| v.as_array())
        .into_iter()
        .flatten()
    {
        if let (Some(id), Some(name), Some(version)) = (
            pkg.get("id").and_then(|v| v.as_str()),
            pkg.get("name").and_then(|v| v.as_str()),
            pkg.get("version").and_then(|v| v.as_str()),
        ) {
            identity.insert(id, (name, version));
        }
    }

    let mut activated: HashSet<(String, String)> = HashSet::new();
    let nodes = metadata
        .pointer("/resolve/nodes")
        .and_then(|v| v.as_array())
        .into_iter()
        .flatten();
    for node in nodes {
        let deps = node.get("deps").and_then(|v| v.as_array()).into_iter().flatten();
        for dep in deps {
            let Some(id) = dep.get("pkg").and_then(|v| v.as_str()) else {
                continue;
            };
            let (name, version) = identity
                .get(id)
                .ok_or_else(|| CargoMetadataResolveFailure::UnresolvedPackageId { id: id.to_string() })?;
            activated.insert((name.to_string(), version.to_string()));
        }
    }
    Ok(activated)
}

// Cargo workspaces are shallow by convention: a top-level Cargo.toml
// + per-member subdir + per-target subdir typically max-nests at 3-4
// levels; 6 covers any realistic layout. Defense-in-depth backstop
// for the canonicalize-keyed visited-set primary mechanism. Per
// milestone-054 FR-003.
const MAX_PROJECT_ROOT_DEPTH: usize = 6;

// -------------------------------------------------------------------------
// Milestone 664 US2 T037: shared-walker registration + finalize plumbing.
// See specs/664-single-pass-walker/quickstart.md for the reader-migration
// recipe. Note: cargo does NOT use the sibling-lookup pattern
// (`ctx.dir_index().contains(...)`) even though it fits — direct globset
// matches for BOTH `Cargo.toml` AND `Cargo.lock` are simpler and give
// correctness for orphan-lockfile edge cases (a `Cargo.lock` without a
// sibling `Cargo.toml` is uncommon but well-defined per Cargo docs).
// -------------------------------------------------------------------------

/// Per-scan state carried through `ReaderRegistration.state`. Callback
/// dispatches by basename and pushes each match into the appropriate
/// vector. Post-walker: `finalize()` sorts and iterates.
#[derive(Default, Debug)]
pub struct CargoDiscoveredPaths {
    pub manifest_paths: Vec<PathBuf>,
    pub lockfile_paths: Vec<PathBuf>,
}

/// Per-file callback invoked by the shared walker.
fn on_cargo_file(path: &Path, ctx: &SharedWalkerContext<'_>) {
    let Some(state) = ctx.state::<Mutex<CargoDiscoveredPaths>>(ReaderId::CARGO) else {
        return;
    };
    let Some(name) = path.file_name().and_then(|s| s.to_str()) else {
        return;
    };
    let mut guard = match state.lock() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    };
    match name {
        "Cargo.toml" => guard.manifest_paths.push(path.to_path_buf()),
        "Cargo.lock" => guard.lockfile_paths.push(path.to_path_buf()),
        _ => {}
    }
}

fn divergences_json(records: &Vec<DivergenceRecord>) -> serde_json::Value {
    serde_json::to_value(records).unwrap_or(serde_json::Value::Null)
}

/// Spec 1722: the divergences as a document fact. No row of its own: the
/// scan command builds `waybill:purl-collisions-detected` from them. Present
/// only when there is at least one; an archive member's are dropped and
/// counted (spec 1683's rule).
pub static DIVERGENCES_DOC: waybill_catalog::facts::DocumentFact<Vec<DivergenceRecord>> =
    waybill_catalog::facts::DocumentFact {
        id: "cargo-divergences",
        keys: &[],
        rows: |_| Vec::new(),
        across: waybill_catalog::facts::Across::ParentOnly,
        rebase: None,
    };

/// Spec 1692: the reader's divergent same-PURL collisions (milestone 134)
/// as a document fact. Present only when there is at least one.
pub static DIVERGENCES: waybill_catalog::facts::FactDecl<Vec<DivergenceRecord>> =
    waybill_catalog::facts::FactDecl {
        id: "cargo-divergences",
        rule: waybill_catalog::facts::Rule::KeepFirst,
        to_json: Some(divergences_json),
    };

/// Spec 1692: this reader as a cataloger. The one way it is run.
pub struct CargoCataloger;

impl waybill_catalog::catalog::Cataloger for CargoCataloger {
    fn tags(&self) -> &'static [waybill_catalog::catalog::Tag] {
        use waybill_catalog::catalog::Tag::{Ecosystem, Evidence, Tier};
        &[Ecosystem("cargo"), Tier("source"), Evidence("lockfile")]
    }

    fn id(&self) -> waybill_catalog::catalog::CatalogerId {
        ReaderId::CARGO
    }

    fn covers(&self) -> &'static [&'static str] {
        &["cargo"]
    }

    fn registration(
        &self,
        _ctx: &waybill_catalog::catalog::CatalogContext<'_>,
    ) -> anyhow::Result<ReaderRegistration> {
        registration()
    }

    /// A `Cargo.lock` in a format version this reader does not read is
    /// fatal: the scan stops and writes no document, as it always has.
    fn finalize(
        &self,
        ctx: &waybill_catalog::catalog::CatalogContext<'_>,
        registration: &ReaderRegistration,
    ) -> Result<waybill_catalog::catalog::CatalogOutput, waybill_catalog::catalog::CatalogError> {
        use waybill_catalog::catalog::{CatalogError, CatalogOutput, Reason};
        // Spec 1990 (#2134, research R4): `cargo metadata` resolves against
        // the host's cargo home, so it runs only under `--cargo-host-cache`
        // on a directory scan, as spec 1988's host reads do.
        let metadata_allowed = ctx.scan_mode == waybill_catalog::options::ScanMode::Path && ctx.cargo.host_cache;
        match finalize(extract_paths(registration), ctx.root, ctx.include_dev, ctx.exclude_set, metadata_allowed) {
            Ok(CargoReadOutput { mut entries, divergences, unnamed }) => {
                // Spec 1988 (#2130, #2023): the host's cargo home is read
                // only on a directory scan under `--cargo-host-cache`: a git
                // crate's licence from its checkout (spec 1977), and a
                // crates.io crate's authors from its registry sources.
                if ctx.scan_mode == waybill_catalog::options::ScanMode::Path && ctx.cargo.host_cache {
                    git_checkout::apply(&mut entries);
                    host_cache::registry_src::apply(&mut entries);
                }
                // Spec 1990 (research R6): an online directory scan that
                // skipped `cargo metadata` for want of the flag says so when
                // there is a cargo home it could have read. Stderr only.
                if ctx.scan_mode == waybill_catalog::options::ScanMode::Path
                    && !ctx.cargo.host_cache
                    && std::env::var_os("WAYBILL_OFFLINE").is_none()
                    && !entries.is_empty()
                {
                    if let Some(home) = host_cache::cargo_home().filter(|h| h.is_dir()) {
                        tracing::warn!(
                            target: "waybill::scan_fs::package_db::cargo",
                            cargo_home = %home.display(),
                            "cargo metadata was not run against the host's cargo home; pass \
                             --cargo-host-cache to use it (the document then records what it \
                             decided in waybill:management-source)"
                        );
                    }
                }
                // Spec 1976 (#2021): each operator configuration, applied
                // with cargo's own resolution (research R1, R2).
                let configurations = (!ctx.cargo.configurations.is_empty()).then(|| {
                    configured::apply(&mut entries, &ctx.cargo.configurations, resolve_cargo_metadata_timeout())
                });
                let output = CatalogOutput::from_entries(entries);
                let output = if divergences.is_empty() { output } else { output.with_fact(&DIVERGENCES, divergences) };
                // Spec 1986 (US2): C341, counted by `declarations-unread`.
                let output = if unnamed.is_empty() {
                    output
                } else {
                    output.with_fact(&waybill_catalog::identity_records::UNNAMED_DECLARATIONS, unnamed)
                };
                Ok(match configurations {
                    Some(c) => output.with_fact(&configured::CONFIGURATIONS, c),
                    None => output,
                })
            }
            Err(error) => {
                let CargoError::LockfileUnsupportedVersion { path, .. } = &error;
                Err(CatalogError::fatal(Reason::UnsupportedLockfileVersion, &error).at(path.clone()))
            }
        }
    }
}

/// Build the `ReaderRegistration` for this reader.
fn registration() -> anyhow::Result<ReaderRegistration> {
    let patterns = globset_from_patterns(&["**/Cargo.toml", "**/Cargo.lock"])?;
    Ok(ReaderRegistration {
        reader_id: ReaderId::CARGO,
        state: Some(Arc::new(Mutex::new(CargoDiscoveredPaths::default()))),
        patterns,
        on_file: Some(on_cargo_file),
        on_dir: None,
        descend_into: None,
    })
}

/// Extract the accumulated per-scan state via `std::mem::take`.
fn extract_paths(registration: &ReaderRegistration) -> CargoDiscoveredPaths {
    let Some(state_arc) = registration.state.as_ref() else {
        return CargoDiscoveredPaths::default();
    };
    let Some(mutex) = state_arc.downcast_ref::<Mutex<CargoDiscoveredPaths>>() else {
        return CargoDiscoveredPaths::default();
    };
    let mut guard = match mutex.lock() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    };
    std::mem::take(&mut *guard)
}

/// Coexistence-period entry point — mini-registry per reader.
/// **Post-T033**: `read_all` uses the consolidated shared-walker pilot.
#[allow(dead_code)]
pub fn build_and_run(
    rootfs: &Path,
    include_dev: bool,
    exclude_set: &waybill_catalog::exclude_path::ExclusionSet,
) -> Result<CargoReadOutput, CargoError> {
    let reg = match registration() {
        Ok(r) => r,
        Err(err) => {
            tracing::warn!(target: "waybill::scan_fs::package_db::cargo", error = %err, "cargo: registration() failed");
            return Ok(CargoReadOutput::default());
        }
    };
    let registry = match ReaderRegistryBuilder::new().register(reg).build() {
        Ok(r) => r,
        Err(err) => {
            tracing::warn!(target: "waybill::scan_fs::package_db::cargo", error = %err, "cargo: build() failed");
            return Ok(CargoReadOutput::default());
        }
    };
    let mut walker = SharedWalker::new(rootfs, &registry, exclude_set)
        .with_max_depth(MAX_PROJECT_ROOT_DEPTH);
    walker.run();
    let _ = walker.finish();
    let cargo_reg = registry
        .registrations()
        .iter()
        .find(|r| r.reader_id == ReaderId::CARGO)
        .expect("cargo registration must be present");
    let paths = extract_paths(cargo_reg);
    // No production caller; the behaviour before spec 1990.
    finalize(paths, rootfs, include_dev, exclude_set, true)
}

// ---------------------------------------------------------------------------
// Cargo.lock shape (serde deserialization)
// ---------------------------------------------------------------------------

#[derive(Debug, Default, serde::Deserialize)]
struct CargoLock {
    #[serde(default)]
    version: Option<u64>,
    #[serde(default)]
    package: Vec<CargoPackage>,
    #[serde(default)]
    root: Option<CargoPackage>,
    #[serde(default)]
    metadata: BTreeMap<String, toml::Value>,
}

impl CargoLock {
    fn normalize(mut self, path: &Path) -> Result<Self, CargoError> {
        if let Some(version) = self.version {
            if !(1..=4).contains(&version) {
                return Err(CargoError::LockfileUnsupportedVersion {
                    path: path.to_path_buf(),
                    version,
                });
            }
        }
        if let Some(root) = self.root.take() {
            self.package.push(root);
        }
        for pkg in &mut self.package {
            if pkg.checksum.is_none() {
                if let Some(source) = &pkg.source {
                    // v1 keys include the source to disambiguate registries and git.
                    let key = format!("checksum {} {} ({source})", pkg.name, pkg.version);
                    pkg.checksum = self
                        .metadata
                        .get(&key)
                        .and_then(toml::Value::as_str)
                        .filter(|checksum| *checksum != "<none>")
                        .map(str::to_owned);
                }
            }
        }
        Ok(self)
    }
}

#[derive(Debug, serde::Deserialize)]
struct CargoPackage {
    name: String,
    version: String,
    #[serde(default)]
    source: Option<String>,
    #[serde(default)]
    checksum: Option<String>,
    #[serde(default)]
    dependencies: Vec<String>,
}

// ---------------------------------------------------------------------------
// Conversion
// ---------------------------------------------------------------------------

pub fn build_cargo_purl(name: &str, version: &str) -> Option<Purl> {
    // purl-spec § Character encoding: name + version are
    // percent-encoded strings. `+` in semver build metadata (e.g.
    // `1.0.0+build.123`) MUST encode to `%2B`.
    //
    // Milestone 191 (#558): when version is empty (design-tier
    // component with no source-tier resolution), emit a versionless
    // PURL per purl-spec canonical form — no trailing `@`.
    let purl_str = if version.is_empty() {
        format!("pkg:cargo/{}", encode_purl_segment(name))
    } else {
        format!(
            "pkg:cargo/{}@{}",
            encode_purl_segment(name),
            encode_purl_segment(version),
        )
    };
    Purl::new(&purl_str).ok()
}

fn package_to_entry(pkg: &CargoPackage, source_path: &str) -> Option<PackageDbEntry> {
    // Spec 1971 (#2013): the source decides the package URL, and only a
    // crates.io crate is told anything about crates.io (authors from the
    // local registry cache). A checksum is the crate's own digest, as its
    // registry recorded it, so any registry's is kept.
    let source = LockSource::classify(pkg.source.as_deref(), source_path);
    let purl = source.purl(&pkg.name, &pkg.version)?;
    let source_type = source.source_type().map(str::to_string);
    let from_registry = matches!(source, LockSource::CratesIo | LockSource::Registry { .. });
    let licenses = Vec::new();
    // Dependencies are encoded as `<name>` or `<name> <version>` or
    // `<name> <version> (registry+...)` per the Cargo.lock format
    // contract. Milestone 087 (issue #172): preserve the version when
    // present so that downstream `name_to_purl` lookups in
    // `scan_fs/mod.rs` can disambiguate same-name multi-version
    // crates (e.g. `clap_builder@4.5.21` vs `clap_builder@4.5.9` in
    // the same workspace). Cargo only emits the `<name> <version>`
    // form when ambiguity exists in the lockfile; the bare `<name>`
    // form is preserved for unambiguous deps. Strip only the
    // ` (source)` suffix.
    let depends: Vec<String> = pkg
        .dependencies
        .iter()
        .map(|d| match d.find(" (") {
            Some(idx) => d[..idx].to_string(),
            None => d.clone(),
        })
        .collect();
    let hashes = if from_registry {
        pkg.checksum.as_deref().and_then(checksum_to_content_hash).into_iter().collect()
    } else {
        Vec::new()
    };
    Some(PackageDbEntry {
        extra_source_paths: Vec::new(),
        depends_ecosystem: None,
        build_inclusion: None,
        purl,
        name: pkg.name.clone(),
        version: pkg.version.clone(),
        arch: None,
        source_path: source_path.to_string(),
        depends,
        // Spec 1988: a crates.io crate's authors are read from the host's
        // registry sources only under `--cargo-host-cache`
        // (`host_cache::registry_src`), and never as its supplier.
        maintainer: None,
        licenses,
        lifecycle_scope: None,
        requirement_ranges: Vec::new(),
        source_type,
        buildinfo_status: None,
        evidence_kind: None,
        binary_class: None,
        binary_stripped: None,
        linkage_kind: None,
        detected_go: None,
        confidence: None,
        binary_packed: None,
        raw_version: None,
        parent_purl: None,
        npm_role: None,
        co_owned_by: None,
        hashes,
        sbom_tier: Some(waybill_common::types::vocab::SbomTier::Source),
        shade_relocation: None,
        extra_annotations: Default::default(),
        binary_role: None,
    })
}

/// Spec 1971 (#2013, research R8): the exact package URL of the package a
/// dependency string `name version (source)` names, from the same lockfile.
/// `None` for a string without a source, or when no package matches. The
/// source is compared as written, then by classification (a git source with
/// and without its `#commit`).
fn sourced_dependency(raw: &str, packages: &[CargoPackage], lockfile: &str) -> Option<String> {
    let (head, rest) = raw.split_once(" (")?;
    let source = rest.strip_suffix(')')?;
    let (name, version) = head.split_once(' ')?;
    let same = |p: &&CargoPackage| p.name == name && p.version == version;
    if packages.iter().filter(same).count() < 2 {
        return None;
    }
    let found = packages.iter().filter(same).find(|p| p.source.as_deref() == Some(source)).or_else(|| {
        let want = LockSource::classify(Some(source), lockfile);
        packages.iter().filter(same).find(|p| {
            let have = LockSource::classify(p.source.as_deref(), lockfile);
            match (&want, &have) {
                (LockSource::Git { url: a, .. }, LockSource::Git { url: b, .. }) => a == b,
                _ => want == have,
            }
        })
    })?;
    let source = LockSource::classify(found.source.as_deref(), lockfile);
    source.purl(&found.name, &found.version).map(|p| p.as_str().to_string())
}

/// #1778 — C248 `waybill:membership-source` on a Cargo main module that only a
/// manifest-less `Cargo.lock` makes first-party.
pub const LOCKFILE_WITHOUT_MANIFEST: &str = "cargo-lock-without-manifest";

/// #1778 — the roots of a `Cargo.lock` that has no `Cargo.toml` beside it: its
/// sourceless members (workspace or path crates, so first-party) that no other
/// member depends on. These are the crates the lock was generated for, which a
/// manifest would have made main modules. Marked as such, with C248 naming why.
///
/// A sourceless member another member depends on (a path dependency) is not a
/// root, and keeps its incoming edge; a registry or git crate never is one.
fn mark_lockfile_roots(entries: &mut [PackageDbEntry]) {
    // What the lock's members depend on: a bare name when the lock holds one
    // version of it, `name version` when it holds several (m087).
    let mut names: HashSet<String> = HashSet::new();
    let mut name_versions: HashSet<(String, String)> = HashSet::new();
    for e in entries.iter() {
        for d in &e.depends {
            match d.split_once(' ') {
                Some((n, v)) => {
                    name_versions.insert((n.to_string(), v.to_string()));
                }
                None => {
                    names.insert(d.clone());
                }
            }
        }
    }
    for e in entries.iter_mut() {
        if e.source_type.as_deref() != Some("workspace") {
            continue;
        }
        if names.contains(&e.name) || name_versions.contains(&(e.name.clone(), e.version.clone())) {
            continue;
        }
        e.extra_annotations
            .insert("waybill:component-role".to_string(), serde_json::Value::String("main-module".to_string()));
        e.extra_annotations.insert(
            "waybill:membership-source".to_string(),
            serde_json::Value::String(LOCKFILE_WITHOUT_MANIFEST.to_string()),
        );
    }
}

/// Build a `ContentHash` from a `checksum = "..."` hex string. Cargo
/// always emits SHA-256 so we hard-code the algorithm. Returns `None`
/// when the value isn't a valid SHA-256 hex.
pub fn checksum_to_content_hash(hex: &str) -> Option<ContentHash> {
    ContentHash::sha256(hex).ok()
}

// ---------------------------------------------------------------------------
// Milestone 064 — Cargo source-tree main-module component
// ---------------------------------------------------------------------------

/// Map from absolute workspace-root `Cargo.toml` directory to that
/// workspace's `[workspace.package].version` (when declared). Used to
/// resolve `version.workspace = true` in member-crate manifests per
/// FR-001 + Assumption A2 of milestone 064.
#[derive(Debug, Default)]
pub struct WorkspaceContext {
    versions: HashMap<PathBuf, String>,
    /// Issue #954 — `[workspace.package].license`, for members declaring
    /// `license.workspace = true`. Keyed identically to `versions`, because
    /// license inheritance resolves against the same workspace root by the
    /// same walk-up; only the key differs.
    licenses: HashMap<PathBuf, String>,
    /// Spec 1989 (research R4): `[workspace.package].authors`, for members
    /// declaring `authors.workspace = true`, found by the same walk-up.
    authors: HashMap<PathBuf, Vec<String>>,
}

impl WorkspaceContext {
    /// Build the context by examining every passed manifest path for a
    /// `[workspace.package].version` declaration. Manifest files that
    /// don't declare one (the common case for member crates) contribute
    /// nothing; the resulting map is keyed by the manifest's parent
    /// directory so member-crate lookups via `lookup_for_member` can
    /// walk-up by path-prefix to find the enclosing workspace.
    pub fn build_from_manifests(manifests: &[PathBuf]) -> Self {
        let mut versions = HashMap::new();
        let mut licenses = HashMap::new();
        let mut authors = HashMap::new();
        for manifest_path in manifests {
            let Ok(text) = std::fs::read_to_string(manifest_path) else {
                continue;
            };
            let Ok(parsed) = toml::from_str::<toml::Value>(&text) else {
                continue;
            };
            let Some(parent_dir) = manifest_path.parent() else {
                continue;
            };
            let workspace_package = parsed.get("workspace").and_then(|w| w.get("package"));
            // Issue #954 — collected independently of the version, because a
            // workspace may declare either without the other.
            if let Some(license) = workspace_package
                .and_then(|p| p.get("license"))
                .and_then(|v| v.as_str())
            {
                licenses.insert(parent_dir.to_path_buf(), license.to_string());
            }
            if let Some(list) = workspace_package.and_then(|p| p.get("authors")) {
                authors.insert(parent_dir.to_path_buf(), string_list(list));
            }
            let Some(version) = workspace_package
                .and_then(|p| p.get("version"))
                .and_then(|v| v.as_str())
            else {
                continue;
            };
            versions.insert(parent_dir.to_path_buf(), version.to_string());
        }
        Self { versions, licenses, authors }
    }

    /// Look up the workspace-inherited `[workspace.package].version`
    /// for a member manifest by walking up from the member's manifest
    /// directory until a workspace root is found. Returns `None` if no
    /// enclosing workspace declares the version.
    fn lookup_for_member(&self, member_manifest_dir: &Path) -> Option<&str> {
        let mut cursor = Some(member_manifest_dir);
        while let Some(dir) = cursor {
            if let Some(version) = self.versions.get(dir) {
                return Some(version.as_str());
            }
            cursor = dir.parent();
        }
        None
    }

    /// Issue #954 (FR-011a) — the workspace-inherited
    /// `[workspace.package].license` for a member manifest, found by the same
    /// walk-up as [`Self::lookup_for_member`].
    ///
    /// `None` means the enclosing workspace declares no license, which per
    /// FR-011b is a missing declaration rather than an error.
    /// Spec 1989: the workspace-inherited `[workspace.package].authors`.
    fn lookup_authors_for_member(&self, member_manifest_dir: &Path) -> Option<&[String]> {
        let mut cursor = Some(member_manifest_dir);
        while let Some(dir) = cursor {
            if let Some(authors) = self.authors.get(dir) {
                return Some(authors.as_slice());
            }
            cursor = dir.parent();
        }
        None
    }

    fn lookup_license_for_member(&self, member_manifest_dir: &Path) -> Option<&str> {
        let mut cursor = Some(member_manifest_dir);
        while let Some(dir) = cursor {
            if let Some(license) = self.licenses.get(dir) {
                return Some(license.as_str());
            }
            cursor = dir.parent();
        }
        None
    }
}

/// Resolve the cargo main-module's declared license (issue #954, FR-001).
///
/// `[package].license` is a single SPDX 2.3 expression — verified against the
/// Cargo manifest reference, which states that crates.io "interprets the
/// `license` field as an SPDX 2.3 license expression". It is never a list, so no
/// operator is chosen for cargo and [`declared_license::resolve`] is called
/// directly rather than `resolve_many`.
///
/// Two shapes are accepted:
/// - a literal string, `license = "Apache-2.0"`;
/// - inheritance, `license.workspace = true`, resolved against
///   `[workspace.package].license` (FR-011a). `license` is explicitly among the
///   inheritable keys in the workspace reference.
///
/// `license-file` is deliberately not read: a path is not a license identifier,
/// and resolving it requires reading file content (FR-011, out of scope).
fn resolve_cargo_declared_license(
    manifest_path: &Path,
    manifest_dir: &Path,
    package_table: &toml::Value,
    workspace: &WorkspaceContext,
) -> DeclaredLicense {
    let Some(license) = package_table.get("license") else {
        return DeclaredLicense::Absent;
    };

    if let Some(literal) = license.as_str() {
        return declared_license::resolve(literal, manifest_path);
    }

    let inherits = license
        .get("workspace")
        .and_then(|w| w.as_bool())
        .unwrap_or(false);
    if !inherits {
        return DeclaredLicense::Absent;
    }

    match workspace.lookup_license_for_member(manifest_dir) {
        Some(inherited) => declared_license::resolve(inherited, manifest_path),
        None => {
            // FR-011b — an inheritance nothing satisfies is a missing
            // declaration, not a failure.
            tracing::debug!(
                target: "waybill::scan_fs::package_db::cargo",
                manifest = %manifest_path.display(),
                "cargo: `license.workspace = true` but no enclosing                  [workspace.package].license; no license emitted (#954)"
            );
            DeclaredLicense::Absent
        }
    }
}

/// A TOML array's strings, trimmed, empty ones dropped.
fn string_list(v: &toml::Value) -> Vec<String> {
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(|s| s.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

/// Spec 1989 (#2065, research R4): the main module's own `[package].authors`,
/// or `[workspace.package].authors` when it declares `authors.workspace =
/// true`. Nothing when neither resolves.
fn resolve_cargo_main_module_authors(
    manifest_dir: &Path,
    package_table: &toml::Value,
    workspace: &WorkspaceContext,
) -> Vec<waybill_catalog::authors::Author> {
    use waybill_catalog::authors::Author;
    let declared = package_table.get("authors");
    let strings = match declared {
        Some(v) if v.get("workspace").and_then(|w| w.as_bool()) == Some(true) => {
            workspace.lookup_authors_for_member(manifest_dir).map(<[String]>::to_vec).unwrap_or_default()
        }
        Some(v) => string_list(v),
        None => Vec::new(),
    };
    strings.iter().filter_map(|a| Author::parse(a)).collect()
}

/// Resolve the cargo main-module's version per FR-001 + Assumption A2:
/// 1. If `[package].version` is a literal string → return verbatim.
/// 2. If `[package].version.workspace = true` → look up workspace root.
/// 3. Otherwise → `0.0.0-unknown` placeholder (cross-host determinism).
fn resolve_cargo_main_module_version(
    manifest_dir: &Path,
    package_table: &toml::Value,
    workspace: &WorkspaceContext,
) -> String {
    let version = package_table.get("version");
    if let Some(s) = version.and_then(|v| v.as_str()) {
        return s.to_string();
    }
    if version
        .and_then(|v| v.get("workspace"))
        .and_then(|v| v.as_bool())
        == Some(true)
    {
        if let Some(resolved) = workspace.lookup_for_member(manifest_dir) {
            return resolved.to_string();
        }
    }
    "0.0.0-unknown".to_string()
}


/// Build the cargo main-module entry for a single `Cargo.toml`. Returns
/// `None` when the manifest has no `[package]` table (workspace-only
/// roots — FR-002) or when `name` cannot be resolved. Per FR-001 +
/// FR-001a + FR-004 + FR-005 + FR-006, the entry carries:
/// - PURL `pkg:cargo/<name>@<resolved-version>`
/// - `waybill:component-role: "main-module"` (C40, supplementary)
/// - `sbom_tier = Some("source")` (FR-006)
/// - `parent_purl = None` (top-level — FR-001a)
/// - `licenses` from `[package].license`, resolved through the shared
///   declared-license ladder (#954); empty when the manifest declares none
/// - empty `depends` for now; FR-007 wiring populates direct-dep edges
///   by post-processing each manifest's `[dependencies]` /
///   `[dev-dependencies]` / `[build-dependencies]` tables (currently
///   plumbed via the existing scan_fs/mod.rs edge-emission rather than
///   here, mirroring milestone 053's Go pattern).
fn build_cargo_main_module_entry(
    manifest_path: &Path,
    workspace: &WorkspaceContext,
) -> Option<PackageDbEntry> {
    let text = std::fs::read_to_string(manifest_path).ok()?;
    let parsed: toml::Value = toml::from_str(&text).ok()?;
    let package = parsed.get("package")?;
    let name = package.get("name").and_then(|v| v.as_str())?;
    let manifest_dir = manifest_path.parent()?;
    let version = resolve_cargo_main_module_version(manifest_dir, package, workspace);
    let purl = build_cargo_purl(name, &version)?;
    // Issue #954 — the project's own declared license. This component is the
    // local project, which is usually not a published crate, so enrichment has
    // no registry record to draw on: read here or absent forever.
    let declared = resolve_cargo_declared_license(manifest_path, manifest_dir, package, workspace);
    let mut extra_annotations: std::collections::BTreeMap<String, serde_json::Value> =
        Default::default();
    extra_annotations.insert(
        "waybill:component-role".to_string(),
        serde_json::Value::String("main-module".to_string()),
    );
    waybill_catalog::authors::set(
        &mut extra_annotations,
        &resolve_cargo_main_module_authors(manifest_dir, package, workspace),
    );

    // Milestone 201 (FR-001, closes #587): stamp the workspace-toplevel
    // positive-identifier annotation when this manifest has BOTH a
    // [package] block (already checked above via package.get("name"))
    // AND a [workspace] block. Consumed downstream by scan_fs/mod.rs's
    // is_workspace_root stamping to distinguish workspace-ROOT crates
    // from workspace-MEMBER crates — cargo m064's augment-in-place
    // makes both types share the workspace Cargo.lock path in
    // evidence.source_file_paths, defeating the filesystem-based
    // check. Internal-emission-only: filtered from CDX/SPDX output
    // via is_internal_emission_key at root_selector.rs.
    if parsed.get("workspace").is_some() {
        extra_annotations.insert(
            "waybill:is-cargo-workspace-toplevel".to_string(),
            serde_json::Value::Bool(true),
        );
    }
    // Spec 1695 (#1851): the crate's own directory. Its recorded source
    // file is the workspace's `Cargo.lock`, which every member shares, so
    // the directory of that file is the workspace's, not the crate's.
    // Root selection reads this to tell whether the crate contains a
    // project the scan lost. Never emitted (`is_internal_emission_key`).
    extra_annotations.insert(
        waybill_catalog::entry::MANIFEST_DIR_KEY.to_string(),
        serde_json::Value::String(format!("path+file://{}", manifest_dir.display())),
    );

    // Milestone 116 — produces-binaries extraction per FR-005 (Cargo).
    // Three sources per Cargo's implicit-binary convention:
    //   (a) Explicit `[[bin]]` table entries.
    //   (b) Default-binary inference: `src/main.rs` exists → binary
    //       named after the package's `name` field.
    //   (c) Implicit `src/bin/*.rs` files (depth-1 only per Cargo docs).
    let mut binary_candidates: Vec<String> =
        extract_cargo_bin_table_names(&parsed);
    if manifest_dir.join("src").join("main.rs").is_file() {
        binary_candidates.push(name.to_string());
    }
    binary_candidates.extend(extract_cargo_src_bin_names(manifest_dir));
    waybill_catalog::produces_binaries::stamp_into_annotations(
        &mut extra_annotations,
        binary_candidates,
    );

    let source_path = format!("path+file://{}", manifest_dir.display());
    Some(PackageDbEntry {
        extra_source_paths: Vec::new(),
        depends_ecosystem: None,
        build_inclusion: None,
        purl,
        name: name.to_string(),
        version,
        arch: None,
        source_path,
        depends: Vec::new(),
        maintainer: None,
        licenses: declared.into_licenses(),
        lifecycle_scope: None,
        requirement_ranges: Vec::new(),
        source_type: Some("workspace".to_string()),
        buildinfo_status: None,
        evidence_kind: None,
        binary_class: None,
        binary_stripped: None,
        linkage_kind: None,
        detected_go: None,
        confidence: None,
        binary_packed: None,
        raw_version: None,
        parent_purl: None,
        npm_role: None,
        co_owned_by: None,
        hashes: Vec::new(),
        sbom_tier: Some(waybill_common::types::vocab::SbomTier::Source),
        shade_relocation: None,
        extra_annotations,
        binary_role: None,
    })
}

/// Milestone 116 — extract explicit `[[bin]]` table entries' `name`
/// fields from a parsed `Cargo.toml`. Filters out entries without a
/// `name` field (those use Cargo's default-name-from-filename rule
/// which we cover via the `src/bin/*.rs` walk).
fn extract_cargo_bin_table_names(parsed: &toml::Value) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(arr) = parsed.get("bin").and_then(|v| v.as_array()) {
        for entry in arr {
            if let Some(n) = entry.get("name").and_then(|v| v.as_str()) {
                out.push(n.to_string());
            }
        }
    }
    out
}

/// Milestone 116 — enumerate Cargo's implicit `src/bin/<name>.rs`
/// binaries via `safe_walk` (depth-1 only per Cargo docs; nested
/// subdirectories of `src/bin/` are NOT implicit binaries). Returns
/// the file stems as candidate binary names.
fn extract_cargo_src_bin_names(manifest_dir: &Path) -> Vec<String> {
    let src_bin = manifest_dir.join("src").join("bin");
    if !src_bin.is_dir() {
        return Vec::new();
    }
    let mut out: Vec<String> = Vec::new();
    let exclude_set = waybill_catalog::exclude_path::ExclusionSet::new_empty();
    let cfg = waybill_catalog::walk::WalkConfig {
        max_depth: 1,
        should_skip: &|_p, _root| false,
        exclude_set: &exclude_set,
    };
    waybill_catalog::walk::safe_walk(&src_bin, &cfg, |path| {
        if path.is_file() && path.extension().and_then(|s| s.to_str()) == Some("rs") {
            if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                out.push(stem.to_string());
            }
        }
    });
    out
}

/// Record describing a duplicate main-module dropped during dedup,
/// returned in batch from `dedup_main_modules_by_purl` for
/// caller-side `tracing::warn!` emission per spec Clarifications Q1.
#[derive(Debug, Clone)]
pub struct DroppedDuplicate {
    pub purl: String,
    pub kept_path: String,
    pub dropped_path: String,
}

/// Milestone 134 — per-manifest accumulation for divergent-PURL
/// collision detection. Built alongside each `build_cargo_main_module_
/// entry` call so the dedup step has every colliding manifest's
/// declared dep set (and optional deep-hash) available.
///
/// Stays a private helper in the cargo reader — future ecosystem
/// expansions (npm / maven / pip / gem / go-binary) introduce their
/// own analogous candidate types and converge on the shared
/// [`DivergenceRecord`] at the format-emitter boundary.
#[derive(Debug, Clone)]
pub struct CargoManifestCandidate {
    /// Matches the deduped [`PackageDbEntry::source_path`] (the
    /// `"path+file://<dir>"` form). Used to look up the surviving
    /// entry in [`dedup_main_modules_by_purl`].
    pub entry_source_path: String,
    /// Rootfs-relative path to the manifest file itself (e.g.
    /// `"crates/foo/Cargo.toml"`), forward-slash normalized. This is
    /// the value that lands in the emitted `paths[]` field.
    pub display_path: String,
    /// Captured for symmetry / future ecosystem-agnostic reuse; the
    /// surviving entry's PURL is what drives dedup grouping today.
    #[allow(dead_code)]
    pub purl: Purl,
    /// Union of `[dependencies]` / `[dev-dependencies]` /
    /// `[build-dependencies]` table keys, sorted lex. Used for the
    /// `dep_sets_by_path` map and pairwise compare.
    pub declared_deps: BTreeSet<String>,
    /// Per-manifest deep-hash of the crate directory tree. Populated
    /// only when `--deep-hash` is set; otherwise `None`. Drives the
    /// `hashes_by_path` map and the `HashesDiffer` / `Both` reason
    /// classification when groups disagree.
    pub deep_hash: Option<String>,
}

/// Dedup main-module entries by PURL, preserving the first occurrence
/// (deterministic on the existing walker order — `discover_workspace_
/// manifests` returns root-then-members in declaration order). Returns
/// the list of dropped duplicates for caller-side `tracing::warn!`
/// emission per FR-001 + spec Clarifications Q1. Non-main-module
/// entries (the predicate is C40-tag-driven) are left untouched even
/// if their PURLs would collide with each other.
///
/// Milestone 134 note: divergence detection runs in a separate
/// helper, [`detect_divergent_collisions`], because milestone-064's
/// augment-in-place loop already collapses same-PURL Cargo.toml
/// files before this function sees `entries` — so the dedup function
/// rarely observes cargo same-PURL drops, and divergence has to be
/// detected against the candidates map directly.
pub fn dedup_main_modules_by_purl(
    entries: &mut Vec<PackageDbEntry>,
) -> Vec<DroppedDuplicate> {
    let mut dropped: Vec<DroppedDuplicate> = Vec::new();
    let mut seen: HashMap<String, (usize, String)> = HashMap::new();
    let mut keep: Vec<PackageDbEntry> = Vec::with_capacity(entries.len());
    for entry in std::mem::take(entries) {
        let is_main = entry
            .extra_annotations
            .get("waybill:component-role")
            .and_then(|v| v.as_str())
            == Some("main-module");
        if !is_main {
            keep.push(entry);
            continue;
        }
        let purl = entry.purl.as_str().to_string();
        if let Some((at, kept_path)) = seen.get(&purl) {
            // Spec 2010 (#2150): folded into the first, not dropped.
            waybill_catalog::entry::fold_same_purl_project(&mut keep[*at], &entry);
            dropped.push(DroppedDuplicate {
                purl: purl.clone(),
                kept_path: kept_path.clone(),
                dropped_path: entry.source_path.clone(),
            });
        } else {
            seen.insert(purl, (keep.len(), entry.source_path.clone()));
            keep.push(entry);
        }
    }
    *entries = keep;
    dropped
}

/// Milestone 134 — compute divergence records over the per-manifest
/// candidates collected during Phase A AND stamp the per-component
/// `waybill:duplicate-purl-divergent` annotation on the deduped
/// surviving entry.
///
/// Runs independently of [`dedup_main_modules_by_purl`] because
/// milestone-064's Phase A augment-in-place loop already collapses
/// same-PURL Cargo.toml files into one `PackageDbEntry` before this
/// function sees them — so the divergence detector cannot rely on
/// the dedup function's drop list. Instead we group every collected
/// `CargoManifestCandidate` by PURL and emit a `DivergenceRecord`
/// for every group with 2+ candidates whose declared dep sets (or
/// deep hashes) differ.
pub fn detect_divergent_collisions(
    entries: &mut [PackageDbEntry],
    candidates: &[CargoManifestCandidate],
) -> Vec<DivergenceRecord> {
    let mut by_purl: BTreeMap<String, Vec<&CargoManifestCandidate>> = BTreeMap::new();
    for c in candidates {
        by_purl
            .entry(c.purl.as_str().to_string())
            .or_default()
            .push(c);
    }
    let mut divergences: Vec<DivergenceRecord> = Vec::new();
    for (purl_str, mut group) in by_purl {
        if group.len() < 2 {
            continue;
        }
        // Determinism: sort by display path (lex) for stable wire
        // output across runs.
        group.sort_by(|a, b| a.display_path.cmp(&b.display_path));
        let display_paths: Vec<String> =
            group.iter().map(|c| c.display_path.clone()).collect();

        let mut dep_sets: BTreeMap<String, Vec<String>> = BTreeMap::new();
        let mut hashes: BTreeMap<String, String> = BTreeMap::new();
        let mut all_have_hashes = true;
        for c in &group {
            dep_sets.insert(
                c.display_path.clone(),
                c.declared_deps.iter().cloned().collect::<Vec<_>>(),
            );
            if let Some(h) = &c.deep_hash {
                hashes.insert(c.display_path.clone(), h.clone());
            } else {
                all_have_hashes = false;
            }
        }
        let dep_values: Vec<&Vec<String>> = display_paths
            .iter()
            .filter_map(|p| dep_sets.get(p))
            .collect();
        let deps_differ = dep_values.windows(2).any(|w| w[0] != w[1]);
        let hashes_differ = if all_have_hashes && hashes.len() == display_paths.len() {
            let hash_values: Vec<&String> = display_paths
                .iter()
                .filter_map(|p| hashes.get(p))
                .collect();
            hash_values.windows(2).any(|w| w[0] != w[1])
        } else {
            false
        };
        if !deps_differ && !hashes_differ {
            continue;
        }
        let reason = match (deps_differ, hashes_differ) {
            (true, true) => DivergenceReason::Both,
            (true, false) => DivergenceReason::DepsDiffer,
            (false, true) => DivergenceReason::HashesDiffer,
            (false, false) => unreachable!("guarded above"),
        };
        let Ok(purl) = Purl::new(&purl_str) else {
            continue;
        };
        let record = DivergenceRecord {
            v: DIVERGENCE_SCHEMA_VERSION,
            purl,
            reason,
            paths: display_paths,
            dep_sets_by_path: if matches!(
                reason,
                DivergenceReason::DepsDiffer | DivergenceReason::Both
            ) {
                Some(dep_sets)
            } else {
                None
            },
            hashes_by_path: if matches!(
                reason,
                DivergenceReason::HashesDiffer | DivergenceReason::Both
            ) {
                Some(hashes)
            } else {
                None
            },
        };
        debug_assert!(record.validate().is_ok(), "{:?}", record.validate());

        // Stamp the per-component annotation on the surviving entry
        // (matched by PURL).
        if let Some(entry) = entries.iter_mut().find(|e| e.purl.as_str() == purl_str) {
            let value = serde_json::to_value(&record)
                .expect("DivergenceRecord serializes infallibly");
            entry.extra_annotations.insert(
                "waybill:duplicate-purl-divergent".to_string(),
                value,
            );
        }
        divergences.push(record);
    }
    divergences
}

// ---------------------------------------------------------------------------
// Milestone 051 — Cargo.toml dev/build-dep classification (T004-T008)
// ---------------------------------------------------------------------------

/// Crate names declared in a single `Cargo.toml`'s three dependency
/// sections (plus the `target.<cfg>.*` variants of each). Drives the
/// milestone-051 dev-vs-prod classification: a crate appearing ONLY in
/// `dev_deps` or `build_deps` (and not in `prod_deps`) is tagged
/// `waybill:dev-dependency = true` after BFS expansion through the
/// resolved Cargo.lock graph.
#[derive(Debug, Default, Clone)]
pub struct CargoTomlSections {
    pub prod_deps: HashSet<String>,
    pub dev_deps: HashSet<String>,
    pub build_deps: HashSet<String>,
    /// Milestone 179 US3 — names declared in `[dependencies]` (or
    /// `[target.<cfg>.dependencies]`) with `optional = true`. These
    /// are feature-gated: they only participate in a build when a
    /// `[features]` entry activates them via `dep:<name>`. waybill
    /// tags matching resolved components with
    /// [`LifecycleScope::Optional`] so SPDX 2.3 emits
    /// `OPTIONAL_DEPENDENCY_OF` and CDX emits `scope: "excluded"`.
    /// Companion annotation: `waybill:optional-derivation =
    /// cargo-optional-true`.
    pub optional_deps: HashSet<String>,
    /// Milestone 200 (FR-001, closes #585) — root `[package].name`
    /// values collected from every parseable workspace `Cargo.toml`.
    /// Used at the classifier cascade to short-circuit workspace-root
    /// [[package]] entries to `LifecycleScope::Runtime` regardless of
    /// prod-set BFS membership. NOT added to `prod_deps` because
    /// Cargo.lock's per-[[package]] `dependencies = [...]` list
    /// unifies runtime + dev + build deps — walking BFS from the root's
    /// name would pull dev/build deps into `prod_set`, violating
    /// FR-003. The classifier check `pkg.source.is_none() && pkg.name
    /// ∈ root_names` targets the workspace-root [[package]] itself
    /// without affecting its transitive closure.
    pub root_names: HashSet<String>,
    /// #1302 — resolved names of the `optional = true` dependencies
    /// that this manifest's own `default` feature closure activates.
    ///
    /// Positive evidence only, and only about *this* manifest. Read
    /// without cargo, a registry or a network, which is the whole
    /// point: `cargo metadata --offline` cannot resolve without a
    /// populated registry index, and the environments that lack one
    /// are exactly where the reader has no evidence at all.
    pub feature_activated_optional: HashSet<String>,
    /// #1302 — whether this manifest declares `[workspace] members`.
    ///
    /// Gates the one direction of the inference that is not free. See
    /// `manifest_activation_is_complete`.
    pub declares_workspace_members: bool,
}

impl CargoTomlSections {
    /// Union with another sections set — used to merge the workspace
    /// root + every member crate into a single workspace-wide
    /// classification view.
    fn union(&mut self, other: &CargoTomlSections) {
        self.prod_deps.extend(other.prod_deps.iter().cloned());
        self.dev_deps.extend(other.dev_deps.iter().cloned());
        self.build_deps.extend(other.build_deps.iter().cloned());
        self.optional_deps.extend(other.optional_deps.iter().cloned());
        self.root_names.extend(other.root_names.iter().cloned());
        self.feature_activated_optional
            .extend(other.feature_activated_optional.iter().cloned());
        self.declares_workspace_members |= other.declares_workspace_members;
    }
}

/// Parse a `Cargo.toml` file and extract the three dependency sections
/// (plus their `target.<cfg>.*` counterparts). Returns `None` on parse
/// failure (warn-and-skip per plan R3 — a malformed Cargo.toml in some
/// workspace member shouldn't abort the whole scan).
pub fn parse_cargo_toml(path: &Path) -> Option<CargoTomlSections> {
    let text = std::fs::read_to_string(path).ok()?;
    let parsed: toml::Value = match toml::from_str(&text) {
        Ok(v) => v,
        Err(e) => {
            tracing::warn!(
                target: "waybill::scan_fs::package_db::cargo",
                path = %path.display(),
                error = %e,
                "Cargo.toml parse failed — skipping dev/build classification \
                 for this manifest",
            );
            return None;
        }
    };
    let mut out = CargoTomlSections::default();
    collect_section_keys(&parsed, "dependencies", &mut out.prod_deps);
    collect_section_keys(&parsed, "dev-dependencies", &mut out.dev_deps);
    collect_section_keys(&parsed, "build-dependencies", &mut out.build_deps);
    // Milestone 179 US3 — track `optional = true` entries within
    // `[dependencies]`. Only the runtime table can carry the flag;
    // Cargo disallows it (or ignores it) in `[dev-dependencies]` and
    // `[build-dependencies]`. This is FR-015 precedence enforced at
    // the reader boundary: if the manifest already classified the dep
    // as dev/build, the optional flag inside that table doesn't
    // reclassify it.
    collect_optional_dep_keys(&parsed, "dependencies", &mut out.optional_deps);
    // Walk every `target.<cfg>` table for its three section variants.
    if let Some(target_table) = parsed.get("target").and_then(|v| v.as_table()) {
        for (_cfg, target_value) in target_table {
            collect_section_keys(target_value, "dependencies", &mut out.prod_deps);
            collect_section_keys(target_value, "dev-dependencies", &mut out.dev_deps);
            collect_section_keys(target_value, "build-dependencies", &mut out.build_deps);
            collect_optional_dep_keys(target_value, "dependencies", &mut out.optional_deps);
        }
    }
    // Milestone 200 (FR-001, closes #585): record the manifest's root
    // `[package].name` in the `root_names` set for later classifier
    // short-circuit. This is DELIBERATELY separate from `prod_deps` —
    // seeding the prod-set BFS from `[package].name` would over-reach
    // because Cargo.lock's per-[[package]] `dependencies = [...]` list
    // unifies runtime + dev + build deps, so BFS-walking the root
    // would pull dev/build deps into `prod_set` (FR-003 violation).
    // The classifier at cargo.rs:1099+ checks `pkg.source.is_none() &&
    // pkg.name ∈ root_names` and short-circuits to Runtime WITHOUT
    // affecting the BFS closure. Virtual workspaces (no [package] block)
    // no-op via the None arm; single-crate projects and multi-crate
    // workspace roots both get their name recorded here.
    if let Some(root_name) = parsed
        .get("package")
        .and_then(|v| v.as_table())
        .and_then(|t| t.get("name"))
        .and_then(|v| v.as_str())
    {
        out.root_names.insert(root_name.to_string());
    }
    // #1302 — feature-activation evidence the manifest already holds.
    out.feature_activated_optional = default_activated_optional_deps(&parsed);
    out.declares_workspace_members = parsed
        .get("workspace")
        .and_then(|v| v.as_table())
        .map(|t| t.contains_key("members"))
        .unwrap_or(false);
    Some(out)
}

/// #1302 — whether a manifest set's feature evidence is complete
/// enough to assert that an optional dependency is **not** in the
/// build.
///
/// The two directions are not equally sound. "In the default closure,
/// therefore ships" is free: at worst it agrees with the no-evidence
/// over-inclusion. "Not in the closure, therefore does not ship" is
/// the one worth having and the one that can be wrong, because a
/// sibling workspace member can activate another member's optional
/// feature through a path dependency's `features = [...]`, and a
/// transitive crate's feature selection is not visible in the
/// workspace at all.
///
/// So the predicate is deliberately narrow: one manifest, declaring a
/// `[package]`, with no `[workspace] members`. For that shape the
/// root's default closure *is* the build, and completeness is
/// structural rather than inferred. Multi-member workspaces keep the
/// existing fallback until member-to-member activation is modelled —
/// asserting inactivity we cannot support would reintroduce #1272's
/// false negatives while looking like evidence, which is worse than
/// having none.
fn manifest_activation_is_complete(
    manifest_count: usize,
    sections: &CargoTomlSections,
) -> bool {
    manifest_count == 1 && !sections.declares_workspace_members && !sections.root_names.is_empty()
}

/// #1302 — map every `optional = true` dependency's **local key** to
/// the **resolved** package name, across `[dependencies]` and every
/// `[target.<cfg>.dependencies]`.
///
/// Both halves are needed because they are different namespaces and
/// the difference is silent. `[features]` entries name the local key;
/// `optional_deps` stores the resolved name, honouring
/// `package = "..."` renames (see `collect_optional_dep_keys`). For
/// `foo = { package = "real-foo", optional = true }` the feature is
/// `foo` and the stored name is `real-foo`, so matching feature
/// entries straight against `optional_deps` never fires — and the
/// result looks exactly like a crate that activates no optionals.
fn optional_local_to_resolved(parsed: &toml::Value) -> HashMap<String, String> {
    let mut out = HashMap::new();
    let mut from_section = |value: &toml::Value| {
        let Some(table) = value.get("dependencies").and_then(|v| v.as_table()) else {
            return;
        };
        for (key, dep) in table {
            let Some(dep_table) = dep.as_table() else { continue };
            if !dep_table
                .get("optional")
                .and_then(|v| v.as_bool())
                .unwrap_or(false)
            {
                continue;
            }
            let resolved = dep_table
                .get("package")
                .and_then(|v| v.as_str())
                .unwrap_or(key.as_str())
                .to_string();
            out.insert(key.clone(), resolved);
        }
    };
    from_section(parsed);
    if let Some(targets) = parsed.get("target").and_then(|v| v.as_table()) {
        for (_cfg, target_value) in targets {
            from_section(target_value);
        }
    }
    out
}

/// #1302 — the optional dependencies a default `cargo build` of this
/// manifest activates, as resolved package names.
///
/// Walks the `[features]` graph from `default`. The four entry forms
/// carry different meanings and getting one wrong is worse than having
/// no evidence, because the result would look like evidence:
///
/// | entry          | effect                                            |
/// |----------------|---------------------------------------------------|
/// | `other`        | feature -> feature, or an optional dep's implicit feature |
/// | `dep:foo`      | activates `foo`                                   |
/// | `foo/bar`      | activates `foo` and its feature `bar`             |
/// | `foo?/bar`     | **weak**: enables `bar` only if `foo` is already activated, and never activates `foo` |
///
/// A manifest with no `[features]` table activates nothing, which is
/// sound rather than a degenerate case: with no features there is no
/// way for an optional dependency to be switched on.
///
/// `dep:foo` also suppresses `foo`'s implicit feature in cargo, and
/// that rule needs no code here. It can only change the answer when a
/// bare `foo` entry is reachable, `dep:foo` exists, and `foo` is not
/// itself a declared feature — which cargo rejects outright ("feature
/// `x` includes `foo`, but `foo` is not a feature"). For every
/// manifest cargo accepts, recursing into a declared feature named
/// after the dep reaches the same `dep:foo` and gives the same
/// result. A guard for it was written, found to be unfalsifiable, and
/// removed: on a manifest cargo would reject it would have
/// *under*-activated, and under-activation is the false-negative
/// direction this reader exists to avoid.
fn default_activated_optional_deps(parsed: &toml::Value) -> HashSet<String> {
    let local_to_resolved = optional_local_to_resolved(parsed);
    if local_to_resolved.is_empty() {
        return HashSet::new();
    }
    let features: HashMap<String, Vec<String>> = parsed
        .get("features")
        .and_then(|v| v.as_table())
        .map(|t| {
            t.iter()
                .map(|(name, list)| {
                    let entries = list
                        .as_array()
                        .map(|a| {
                            a.iter()
                                .filter_map(|e| e.as_str().map(str::to_string))
                                .collect()
                        })
                        .unwrap_or_default();
                    (name.clone(), entries)
                })
                .collect()
        })
        .unwrap_or_default();

    let mut activated_local: HashSet<String> = HashSet::new();
    let mut seen: HashSet<String> = HashSet::new();
    let mut work: Vec<String> = vec!["default".to_string()];
    while let Some(feature) = work.pop() {
        if !seen.insert(feature.clone()) {
            continue;
        }
        let Some(entries) = features.get(&feature) else {
            continue;
        };
        for entry in entries {
            if let Some(name) = entry.strip_prefix("dep:") {
                if local_to_resolved.contains_key(name) {
                    activated_local.insert(name.to_string());
                }
                continue;
            }
            if let Some((dep, _feat)) = entry.split_once('/') {
                // `foo?/bar` is weak and must not activate `foo`.
                if let Some(strong) = dep.strip_suffix('?') {
                    let _ = strong;
                    continue;
                }
                if local_to_resolved.contains_key(dep) {
                    activated_local.insert(dep.to_string());
                }
                continue;
            }
            // A bare name can be a feature, an optional dep's implicit
            // feature, or both; `battery = ["starship-battery"]` is the
            // second reached through the first.
            if local_to_resolved.contains_key(entry) {
                activated_local.insert(entry.clone());
            }
            if features.contains_key(entry) {
                work.push(entry.clone());
            }
        }
    }

    activated_local
        .iter()
        .filter_map(|local| local_to_resolved.get(local).cloned())
        .collect()
}

/// Milestone 179 US3 — variant of [`collect_section_keys`] that
/// records only entries with `optional = true`. Called against the
/// `[dependencies]` and `[target.<cfg>.dependencies]` tables (the
/// runtime dep tables); dev/build tables are excluded per FR-015.
fn collect_optional_dep_keys(parsed: &toml::Value, section: &str, out: &mut HashSet<String>) {
    let Some(table) = parsed.get(section).and_then(|v| v.as_table()) else {
        return;
    };
    for (key, value) in table {
        // A dep is optional iff its value is an inline table
        // containing `optional = true`. The short `foo = "1.0.0"`
        // string form and inline tables without the flag are
        // regular runtime deps.
        let is_optional = value
            .as_table()
            .and_then(|t| t.get("optional"))
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        if !is_optional {
            continue;
        }
        // Honor the `package = "..."` rename same as
        // collect_section_keys — the resolved lockfile name is what
        // downstream tags against.
        let resolved_name = value
            .as_table()
            .and_then(|t| t.get("package"))
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
            .unwrap_or_else(|| key.clone());
        out.insert(resolved_name);
    }
}

fn collect_section_keys(parsed: &toml::Value, section: &str, out: &mut HashSet<String>) {
    let Some(table) = parsed.get(section).and_then(|v| v.as_table()) else {
        return;
    };
    for (key, value) in table {
        // Cargo allows `foo = { package = "real-name", version = "1" }`.
        // The renamed key in the TOML doesn't match the resolved
        // `[[package]] name` in Cargo.lock; the inline `package = "..."`
        // override does. Honor it when present.
        let resolved_name = value
            .as_table()
            .and_then(|t| t.get("package"))
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
            .unwrap_or_else(|| key.clone());
        out.insert(resolved_name);
    }
}

/// Discover every `Cargo.toml` reachable from the lockfile's project
/// root: the immediate sibling, plus any workspace members declared
/// via `[workspace] members = [...]` (with simple glob expansion for
/// `crate-*` / `crates/*` patterns). Returns absolute paths in
/// deterministic insertion order.
///
/// Per plan R1 fallback: if a glob escalates beyond simple star
/// matching, we just include every directory under the matched parent
/// — same effective semantic for typical layouts.
pub fn discover_workspace_manifests(lockfile: &Path) -> Vec<PathBuf> {
    let Some(project_root) = lockfile.parent() else {
        return Vec::new();
    };
    let root_manifest = project_root.join("Cargo.toml");
    if !root_manifest.is_file() {
        return Vec::new();
    }
    let mut out = vec![root_manifest.clone()];
    // Read the root manifest's `[workspace] members = [...]` array.
    let Ok(text) = std::fs::read_to_string(&root_manifest) else {
        return out;
    };
    let Ok(parsed) = toml::from_str::<toml::Value>(&text) else {
        return out;
    };
    let Some(members) = parsed
        .get("workspace")
        .and_then(|w| w.get("members"))
        .and_then(|m| m.as_array())
    else {
        return out;
    };
    for member in members {
        let Some(pattern) = member.as_str() else {
            continue;
        };
        expand_workspace_member(project_root, pattern, &mut out);
    }
    out
}

fn expand_workspace_member(project_root: &Path, pattern: &str, out: &mut Vec<PathBuf>) {
    if let Some(prefix) = pattern.strip_suffix("/*") {
        // Glob `<prefix>/*`: include every immediate subdirectory of
        // `<project_root>/<prefix>` whose Cargo.toml exists.
        let parent = project_root.join(prefix);
        let Ok(read_dir) = std::fs::read_dir(&parent) else {
            return;
        };
        for entry in read_dir.flatten() {
            let dir = entry.path();
            if dir.is_dir() {
                let manifest = dir.join("Cargo.toml");
                if manifest.is_file() {
                    out.push(manifest);
                }
            }
        }
    } else if pattern.contains('*') {
        // Plan R1 fallback: more complex glob → include every
        // descendant Cargo.toml under the pattern's leading literal
        // prefix. Conservative; over-includes but never misses.
        let leading = pattern.split('*').next().unwrap_or("");
        let parent = project_root.join(leading);
        find_descendant_manifests(&parent, 0, out);
    } else {
        // Literal path.
        let manifest = project_root.join(pattern).join("Cargo.toml");
        if manifest.is_file() {
            out.push(manifest);
        }
    }
}

fn find_descendant_manifests(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    if depth >= MAX_PROJECT_ROOT_DEPTH {
        return;
    }
    let manifest = dir.join("Cargo.toml");
    if manifest.is_file() {
        out.push(manifest);
    }
    let Ok(read_dir) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in read_dir.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let Some(name) = path.file_name().and_then(|s| s.to_str()) else {
            continue;
        };
        if should_skip_descent(name) {
            continue;
        }
        find_descendant_manifests(&path, depth + 1, out);
    }
}

/// Compute the prod-reachable closure of `(name, version)` tuples by
/// BFS-walking `Cargo.lock`'s resolved dep graph from the direct-prod
/// crate names of the workspace.
///
/// Cargo.lock encodes per-package dep edges as
/// `dependencies = ["bar 1.0.0 (registry+https://...)"]`. Each string
/// is `<name> [<version>] [(<source>)]`; we extract the name +
/// (when present) version to look up the next package node.
///
/// Production-wins-over-dev (FR-003): a crate reachable from BOTH a
/// prod and a dev edge lands in this set, so the classifier correctly
/// retains it as production. Same precedence rule as Go US2 / npm.
fn compute_cargo_prod_set(
    lock: &CargoLock,
    direct_prod: &HashSet<String>,
) -> HashSet<(String, String)> {
    cargo_bfs_closure(lock, direct_prod)
}

/// Milestone 052/part-2: BFS-walk Cargo.lock from a set of seed crate
/// names through the resolved `[[package]] dependencies = [...]` graph.
/// Same algorithm as `compute_cargo_prod_set` — extracted as a shared
/// helper now that we walk multiple seed sets (prod-direct AND
/// build-direct).
fn cargo_bfs_closure(
    lock: &CargoLock,
    direct_seeds: &HashSet<String>,
) -> HashSet<(String, String)> {
    // Build a quick (name, version) → CargoPackage index for BFS
    // traversal. When multiple `[[package]]` rows share a name (rare
    // but legal — workspace members + transitive multi-version
    // resolutions), keep them all.
    let mut by_name: HashMap<&str, Vec<&CargoPackage>> = HashMap::new();
    for pkg in &lock.package {
        by_name.entry(pkg.name.as_str()).or_default().push(pkg);
    }
    let mut visited: HashSet<(String, String)> = HashSet::new();
    let mut frontier: Vec<(&str, Option<&str>)> = direct_seeds
        .iter()
        .map(|name| (name.as_str(), None::<&str>))
        .collect();
    while let Some((name, version)) = frontier.pop() {
        // Resolve to one or more concrete package nodes.
        let Some(candidates) = by_name.get(name) else {
            continue;
        };
        for pkg in candidates {
            if let Some(target_version) = version {
                if pkg.version != target_version {
                    continue;
                }
            }
            let key = (pkg.name.clone(), pkg.version.clone());
            if !visited.insert(key) {
                continue;
            }
            for dep in &pkg.dependencies {
                let mut parts = dep.split_whitespace();
                let dep_name = match parts.next() {
                    Some(n) => n,
                    None => continue,
                };
                let dep_version = parts.next().filter(|p| !p.starts_with('('));
                frontier.push((dep_name, dep_version));
            }
        }
    }
    visited
}

/// Milestone 052/part-2: BFS-walk from `[build-dependencies]` direct
/// seeds. A crate reachable through the build-dep graph but NOT
/// through the prod-dep graph is tagged `LifecycleScope::Build`
/// (compile-time only, not in the runtime artifact). Production wins:
/// a crate in BOTH graphs ends up in `prod_set` (computed first) and
/// the build-set classification doesn't apply. Same call shape as
/// `compute_cargo_prod_set` for consistency.
fn compute_cargo_build_set(
    lock: &CargoLock,
    direct_build: &HashSet<String>,
) -> HashSet<(String, String)> {
    cargo_bfs_closure(lock, direct_build)
}

// ---------------------------------------------------------------------------
// Reader
// ---------------------------------------------------------------------------

/// Parse one `Cargo.lock` file into a flattened entry list for v1-v4.
/// Unknown versions return a typed error. When `prod_set` is
/// non-empty (a Cargo.toml was found alongside the lockfile), entries
/// whose `(name, version)` is NOT in the set are tagged
/// `is_dev = Some(true)` per milestone 051. When `prod_set` is empty
/// (lockfile-only, no Cargo.toml beside it) entries pass through with
/// `is_dev = None` — we can't classify without dep-section info.
fn parse_lockfile(
    path: &Path,
    prod_set: &HashSet<(String, String)>,
    build_set: &HashSet<(String, String)>,
    optional_names: &HashSet<String>,
    activation: &FeatureActivation,
    root_names: &HashSet<String>,
) -> Result<Vec<PackageDbEntry>, CargoError> {
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) => {
            tracing::warn!(target: "waybill::scan_fs::package_db::cargo", path = %path.display(), error = %e, "Cargo.lock read failed");
            return Ok(Vec::new());
        }
    };
    let doc: CargoLock = match toml::from_str(&text) {
        Ok(d) => d,
        Err(e) => {
            tracing::warn!(
                target: "waybill::scan_fs::package_db::cargo",
                path = %path.display(),
                error = %e,
                "Cargo.lock parse failed — emitting zero cargo components",
            );
            return Ok(Vec::new());
        }
    };
    let doc = doc.normalize(path)?;
    let source_path = path.to_string_lossy().into_owned();
    let mut out: Vec<PackageDbEntry> = Vec::new();
    for pkg in &doc.package {
        // Milestone 087 (issue #172): emit source=None entries
        // (workspace root + workspace members + path deps) as
        // PackageDbEntry rows. The original conformance-bug-2 fix
        // skipped them to avoid a self-referential FP for the
        // workspace root, but milestone-064's main-module emission
        // (Phase A below) now augments the workspace root in-place
        // with the C40 supplementary tag, so the FP no longer
        // exists. Emitting workspace MEMBERS is required so that
        // multi-version-same-name lookups (e.g. `clap_builder
        // 4.5.21` in clap-rs/clap's workspace) resolve correctly
        // via the dual-key insert in `scan_fs/mod.rs`.
        if let Some(mut entry) = package_to_entry(pkg, &source_path) {
            // Spec 1971: a dependency written with its source names the
            // package from that source, when two packages share its name and
            // version (version 1 lockfiles write a source on every
            // dependency; the others only then).
            for (dep, raw) in entry.depends.iter_mut().zip(&pkg.dependencies) {
                if let Some(exact) = sourced_dependency(raw, &doc.package, &source_path) {
                    *dep = exact;
                }
            }
            entry.source_path = source_path.clone();
            // Milestone 052/part-2: 4-way classifier. Production wins
            // over Build wins over Development per FR-005's priority
            // hierarchy. When prod_set is empty (no Cargo.toml found
            // alongside the lockfile) leave lifecycle_scope = None —
            // we can't classify without dep-section info.
            if !prod_set.is_empty() {
                use waybill_common::resolution::LifecycleScope;
                let key = (pkg.name.clone(), pkg.version.clone());
                // Milestone 179 US3 — Optional wins over Runtime for
                // direct optional-declared deps. The name-only match
                // scopes to direct deps (name matches a manifest
                // `[dependencies].<name>` with `optional = true`);
                // transitives-of-optional-deps stay Runtime because
                // Cargo resolves them regardless of feature flags.
                // Precedence per FR-015: manifest-declared dev/build
                // scope still wins (Cargo disallows `optional = true`
                // inside `[dev-dependencies]` / `[build-dependencies]`
                // per the reader-boundary guard in
                // `collect_optional_dep_keys`).
                // Milestone 200 (FR-002, closes #585): workspace-root
                // [[package]] entries — those with `source = None` AND
                // whose name matches a manifest `[package].name` — get
                // Runtime unconditionally. They ARE the workspace's
                // deliverable, never build-plumbing. This short-circuit
                // targets ONLY the root entry itself; the BFS closure is
                // untouched, so dev/build classification of other entries
                // remains correct per FR-003.
                let is_workspace_root =
                    pkg.source.is_none() && root_names.contains(&pkg.name);
                if is_workspace_root {
                    entry.lifecycle_scope = Some(LifecycleScope::Runtime);
                } else if prod_set.contains(&key)
                    && optional_names.contains(&pkg.name)
                    && !activation.treats_as_activated(&pkg.name, &pkg.version)
                {
                    // Milestone 205 (#593): dep is TRULY Optional iff
                    // declared `optional = true` in some workspace
                    // manifest AND NOT activated by the resolved
                    // feature set (per `cargo metadata --format-
                    // version 1 --offline --locked`
                    // `resolve.nodes[].deps[]`).
                    //
                    // Both halves are now required to be *known*.
                    // When cargo metadata was skipped or failed the
                    // caller passes `FeatureActivation::Unknown`,
                    // which treats every name as activated, so this
                    // branch does not fire — the safe over-inclusion
                    // FR-004 always described. #1272 is what happened
                    // while this comment claimed that and the code
                    // left an empty set instead: the branch fired for
                    // every declared-optional dep on every `--offline`
                    // scan, emitting `scope: "excluded"` for
                    // dependencies the artifact ships.
                    //
                    // The other half is still name-only: `optional_names`
                    // is a union across every workspace manifest, so one
                    // member declaring `optional = true` taints that name
                    // for members that declare it non-optionally. On
                    // `rust-ripgrep` that is how `log` and `serde_json`
                    // reached this branch at all, both being plain
                    // `[dependencies]` of the workspace root. Tracked
                    // separately; this branch no longer fires without
                    // activation evidence, which is what made the taint
                    // observable. #1284.
                    entry.lifecycle_scope = Some(LifecycleScope::Optional);
                    entry.extra_annotations.insert(
                        "waybill:optional-derivation".to_string(),
                        serde_json::Value::String("cargo-optional-true".to_string()),
                    );
                } else if prod_set.contains(&key) {
                    entry.lifecycle_scope = Some(LifecycleScope::Runtime);
                    // #1300 — say so when this `Runtime` is a default
                    // rather than a finding.
                    //
                    // A declared-optional dep lands here in exactly two
                    // situations: the resolved feature set activates it,
                    // or there was no resolved feature set to consult.
                    // The arm above has already taken everything that
                    // was *known* to be inactive, so reaching here with
                    // no evidence means the preceding condition could
                    // not be evaluated — not that it was evaluated and
                    // came out false. Those are different claims and the
                    // document used to make them look identical.
                    //
                    // Only the declared-optional names are marked. A dep
                    // nobody declared optional is `Runtime` for reasons
                    // that have nothing to do with activation, so
                    // annotating it would say nothing and would put a
                    // property on most components in the document.
                    if let Some(reason) = activation.no_evidence_reason() {
                        if optional_names.contains(&pkg.name) {
                            entry.extra_annotations.insert(
                                "waybill:cargo-activation-evidence".to_string(),
                                serde_json::Value::String(
                                    reason.as_annotation_value().to_string(),
                                ),
                            );
                        }
                    }
                } else if build_set.contains(&key) {
                    entry.lifecycle_scope = Some(LifecycleScope::Build);
                } else {
                    // Reachable from neither prod nor build closures —
                    // it's in the lockfile because it's a dev-dep
                    // (criterion, proptest, etc.).
                    entry.lifecycle_scope = Some(LifecycleScope::Development);
                }
            }
            out.push(entry);
        }
    }
    Ok(out)
}

/// Public entry point — walks `rootfs` for `Cargo.lock` files, parses
/// each, and returns the flattened entry list. Unknown format versions
/// short-circuit with the typed error.
///
/// Milestone 051: per-lockfile, parses sibling/workspace `Cargo.toml`
/// files to identify dev/build deps, BFS-expands the prod closure
/// against the lockfile, and tags entries outside that closure with
/// `is_dev = Some(true)`. When `include_dev = false`, tagged entries
/// are dropped (mirrors maven.rs:1786 + go-source-set filter).
/// Output of [`read`]. `entries` is the standard `PackageDbEntry`
/// list (unchanged contract). `divergences` carries milestone-134's
/// per-collision [`DivergenceRecord`]s — empty when no divergent
/// same-PURL collisions were detected. The orchestrator in
/// `package_db/mod.rs::read_all` aggregates these into a
/// [`CollisionsSummary`] for the document-scope annotation channel.
#[derive(Debug, Default)]
pub struct CargoReadOutput {
    pub entries: Vec<PackageDbEntry>,
    pub divergences: Vec<DivergenceRecord>,
    /// Spec 1986 (US2): the dependencies of manifests no `Cargo.lock` in the
    /// scan root governs, which gave no component (C341).
    pub unnamed: Vec<waybill_catalog::identity_records::UnnamedDeclaration>,
}

/// Legacy `pub fn read()` — retained during FR-004 coexistence.
/// Post-m664-US2-T037, `read_all` calls the consolidated shared-walker
/// pilot which invokes `finalize()` directly with precomputed paths.
#[allow(dead_code)]
pub fn read(
    rootfs: &Path,
    include_dev: bool,
    exclude_set: &waybill_catalog::exclude_path::ExclusionSet,
) -> Result<CargoReadOutput, CargoError> {
    let paths = CargoDiscoveredPaths {
        manifest_paths: find_cargo_manifests(rootfs, exclude_set),
        lockfile_paths: find_cargo_lockfiles(rootfs, exclude_set),
    };
    // No production caller (unit tests); the behaviour before spec 1990.
    finalize(paths, rootfs, include_dev, exclude_set, true)
}

/// Post-walker entry — takes discovered manifest + lockfile paths and
/// runs the existing read pipeline (Phase A workspace context + Phase B
/// per-lockfile emission + main-module tagging).
/// Lockfile `(name, version)` pairs.
type NameVersionSet = HashSet<(String, String)>;

/// Spec 1990 (#2134, research R5): `cargo metadata` resolved against the
/// host's cargo home, so each crate whose lifecycle scope or build inclusion
/// its feature activation decided is tagged for C345 (the scope derivation
/// writes the record, `resolve/cargo_scope.rs`). "Decided" is measured: the
/// lockfile is parsed again with the activation the scan would have had
/// without the subprocess, and each crate that then differs is tagged.
fn record_cargo_metadata_scopes(
    entries: &mut [PackageDbEntry],
    lock_path: &Path,
    (prod_set, build_set): (&NameVersionSet, &NameVersionSet),
    workspace_sections: &CargoTomlSections,
    manifest_count: usize,
    skip_reason: NoEvidenceReason,
) {
    let fallback = if manifest_activation_is_complete(manifest_count, workspace_sections) {
        FeatureActivation::Known(ActivatedSet::Names(workspace_sections.feature_activated_optional.clone()))
    } else {
        FeatureActivation::Unknown(skip_reason)
    };
    let Ok(without) = parse_lockfile(
        lock_path,
        prod_set,
        build_set,
        &workspace_sections.optional_deps,
        &fallback,
        &workspace_sections.root_names,
    ) else {
        return;
    };
    let before: HashMap<&str, _> = without
        .iter()
        .map(|e| (e.purl.as_str(), (e.lifecycle_scope, e.build_inclusion)))
        .collect();
    for e in entries.iter_mut() {
        let now = (e.lifecycle_scope, e.build_inclusion);
        if before.get(e.purl.as_str()).is_some_and(|b| *b != now) {
            sections::tag_metadata_fact(e, "activation");
        }
    }
}

fn finalize(
    paths: CargoDiscoveredPaths,
    rootfs: &Path,
    include_dev: bool,
    exclude_set: &waybill_catalog::exclude_path::ExclusionSet,
    // Spec 1990: whether an online scan may run `cargo metadata`.
    metadata_allowed: bool,
) -> Result<CargoReadOutput, CargoError> {
    // Silence unused-arg warnings for the two params consumed only
    // indirectly by helpers below (safe_walk-based inner walkers still
    // use exclude_set / rootfs for m051 dep classification etc.).
    let _ = (rootfs, exclude_set);
    // Defensive sort — legacy find_* sorted before returning; the shared
    // walker sorts per-dir but cross-dir order depends on descent, so
    // re-sort here for FR-006 byte-identity across both entry points.
    let CargoDiscoveredPaths {
        mut manifest_paths,
        mut lockfile_paths,
    } = paths;
    manifest_paths.sort();
    lockfile_paths.sort();

    // Milestone 134 — gate per-manifest deep-hash via env var so the
    // candidate-accumulation loop doesn't add cost on the default path.
    // Plumbed in from `scan_fs::scan_path` (which reads the `--deep-hash`
    // CLI flag) the same way `WAYBILL_INCLUDE_VENDORED` is plumbed for
    // the C/C++ readers — avoids churning the 75-callsite `cargo::read`
    // signature for an opt-in observability feature.
    let deep_hash_enabled = std::env::var("WAYBILL_DEEP_HASH")
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false);
    let mut out: Vec<PackageDbEntry> = Vec::new();
    let mut seen_purls: HashSet<String> = HashSet::new();
    let mut tagged_dev = 0usize;
    let mut dropped = 0usize;
    let mut main_modules_emitted = 0usize;

    // Milestone 064 — Phase A: discover EVERY Cargo.toml under rootfs
    // (independent of Cargo.lock presence — library crates without a
    // committed lockfile must still emit their project-self component
    // per FR-001). Build the WorkspaceContext from the same set so
    // version.workspace=true resolution finds the workspace root.
    // We collect main-module PURLs in a set so Phase B (lockfile
    // emission) can merge the C40 supplementary tag onto same-PURL
    // entries WITHOUT losing their lockfile-derived `depends` list.
    // Order matters: Phase B FIRST (builds the dep graph), Phase A
    // SECOND (adds main-modules for crates not seen in any lockfile,
    // and tags lockfile-derived workspace-member entries with C40).
    let all_manifests = manifest_paths;
    let workspace_ctx = WorkspaceContext::build_from_manifests(&all_manifests);

    // Milestone 064 — Phase B: per-lockfile dependency emission
    // (existing milestone-051 flow). The workspace_sections are
    // rebuilt per-lockfile using `discover_workspace_manifests`
    // (which honors `[workspace] members = [...]` rather than walking
    // the filesystem) so dev/build classification works exactly as
    // before. Phase A's main-module emission is layered on top below.
    // Spec 1986 (US2): the manifests some `Cargo.lock` in the scan root
    // governs; any other declares dependencies the scan cannot emit.
    let canon = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    let mut governed: HashSet<PathBuf> = HashSet::new();
    let mut unnamed: Vec<waybill_catalog::identity_records::UnnamedDeclaration> = Vec::new();
    for lock_path in lockfile_paths {
        let manifests = discover_workspace_manifests(&lock_path);
        governed.extend(manifests.iter().map(|m| canon(m)));
        let mut workspace_sections = CargoTomlSections::default();
        for manifest_path in &manifests {
            if let Some(sections) = parse_cargo_toml(manifest_path) {
                workspace_sections.union(&sections);
            }
        }
        // Re-read the lockfile structurally to drive the BFS prod-set
        // and build-set computations. parse_lockfile_doc returns the
        // typed CargoLock (lighter than re-running parse_lockfile,
        // which converts to PackageDbEntry).
        let (prod_set, build_set) = match parse_lockfile_doc(&lock_path) {
            Ok(Some(doc)) => {
                let prod = compute_cargo_prod_set(&doc, &workspace_sections.prod_deps);
                let build = compute_cargo_build_set(&doc, &workspace_sections.build_deps);
                (prod, build)
            }
            _ => (HashSet::new(), HashSet::new()),
        };

        // Milestone 205 (#593): resolve Cargo's actual feature-
        // activation set via `cargo metadata --format-version 1
        // --offline`. Fallback per FR-004: on failure (cargo absent,
        // timeout, non-zero exit, missing Cargo.toml), record
        // `FeatureActivation::Unknown` — no evidence, so the
        // classifier's "declared optional AND not activated" test
        // cannot fire and declared-optional deps classify Runtime.
        // WARN log names the workspace + failure class so operators
        // see when they're in reduced-fidelity mode.
        //
        // #1272 corrected the direction of this fallback. It used to
        // leave an empty set, which the classifier could not tell from
        // "cargo metadata ran and activated nothing", so the degraded
        // path emitted `scope: "excluded"` for dependencies that ship.
        // The goal stated here was "strictly zero-regression — nobody
        // who worked before m205 is broken by the fallback", and that
        // goal is what displaced FR-004's own stated goal of safe
        // over-inclusion. Matching pre-m205 output is not worth
        // asserting that a shipped dependency is excluded; the two
        // error directions are not symmetric. The reporter's case
        // (#593, `test-vaultwarden`) has a warm cargo cache, so
        // `cargo metadata --offline` succeeds → fix applies. Cold-
        // cache environments (fresh CI runners, lockfile-only test
        // fixtures) classify declared-optional deps Runtime, with a
        // WARN log naming the reason. The WARN is the operator-visible signal of reduced
        // fidelity per Constitution Principle X (transparency).
        //
        // Skip-gate: if no Cargo.toml exists in workspace_root,
        // cargo metadata can't run meaningfully. Skip silently
        // (no WARN — this is a legit lockfile-only test-fixture
        // scenario, not a failure). Same fallback semantic.
        //
        // Offline-gate (#771): even under `cargo metadata --offline`,
        // rustup can intercept before cargo runs — a `rust-toolchain.toml`
        // triggers channel-sync + component-download that rustup does not
        // honor `--offline` for. Real-world impact: scanning a Rust project
        // with `waybill --offline` blocks 3-36s per lockfile on rustup's
        // network dance. When the operator has set `--offline` (bridged
        // via `WAYBILL_OFFLINE` at main.rs:302 per m055 T010), skip the
        // subprocess entirely and fall directly through to the pre-m205
        // name-only classification (safe over-inclusion; matches the
        // existing failure-path behavior on the online branch below).
        // Log a single INFO — this is expected under `--offline`, not a
        // fidelity regression the operator should investigate.
        let workspace_root = lock_path.parent().unwrap_or(&lock_path);
        let cargo_metadata_timeout = resolve_cargo_metadata_timeout();
        let mut metadata_facts: Option<sections::MetadataFacts> = None;
        let offline = std::env::var("WAYBILL_OFFLINE").is_ok();
        // Spec 1990 (FR-006): online without `--cargo-host-cache`, the
        // subprocess is skipped as it is offline; C199 names which.
        let skipped = offline || !metadata_allowed;
        let skip_reason = if offline { NoEvidenceReason::Offline } else { NoEvidenceReason::NoHostCache };
        let skipped_by = if offline { "--offline" } else { "the absence of --cargo-host-cache" };
        let activation: FeatureActivation = if !workspace_root
            .join("Cargo.toml")
            .exists()
        {
            // Lockfile with no manifest beside it — a legitimate
            // test-fixture shape, not a failure, so no log. There is
            // no manifest to read features from, hence no evidence.
            FeatureActivation::Unknown(NoEvidenceReason::NoManifest)
        } else if skipped && manifest_activation_is_complete(manifests.len(), &workspace_sections) {
            // #1302 — `--offline` skips the subprocess outright (#771),
            // so this branch had no evidence by construction. The
            // manifest's feature table needs no network, which makes
            // this the case the manifest resolver helps most.
            tracing::info!(
                target: "waybill::scan_fs::package_db::cargo",
                workspace = %workspace_root.display(),
                activated = workspace_sections.feature_activated_optional.len(),
                "cargo metadata skipped under {skipped_by}; derived feature activation \
                 from the manifest's own default-feature closure instead \
                 (single-package workspace, so the closure is the build)"
            );
            FeatureActivation::Known(ActivatedSet::Names(
                workspace_sections.feature_activated_optional.clone(),
            ))
        } else if skipped {
            tracing::info!(
                target: "waybill::scan_fs::package_db::cargo",
                workspace = %workspace_root.display(),
                "cargo metadata skipped under {skipped_by}; no feature-activation \
                 evidence, so declared-optional dependencies classify Runtime \
                 (safe over-inclusion — run online with --cargo-host-cache for the \
                 resolved feature set)"
            );
            FeatureActivation::Unknown(skip_reason)
        } else {
            match resolve_activated_deps_via_cargo_metadata(
                workspace_root,
                cargo_metadata_timeout,
            ) {
                Ok((packages, facts)) => {
                    metadata_facts = Some(facts);
                    FeatureActivation::Known(ActivatedSet::Packages(packages))
                }
                Err(e) => {
                    let stale = matches!(e, CargoMetadataResolveFailure::LockfileStale { .. });
                    if stale {
                        tracing::warn!(
                            target: "waybill::scan_fs::package_db::cargo",
                            workspace = %workspace_root.display(),
                            lock = %lock_path.display(),
                            "Cargo.lock is out of date with its manifests; the scan does not \
                             rewrite it (`cargo metadata --locked`, spec 1975), so there is \
                             no feature-activation evidence for its declared-optional \
                             dependencies"
                        );
                    }
                    tracing::warn!(
                        target: "waybill::scan_fs::package_db::cargo",
                        workspace = %workspace_root.display(),
                        reason = %e,
                        // "cargo metadata" and "falling back" are both
                        // asserted by the FR-004 test (data-model E5
                        // wording); keep them if this is reworded.
                        "cargo metadata failed; falling back to safe over-inclusion \
                         — no feature-activation evidence, so declared-optional \
                         dependencies classify Runtime (install cargo binary + \
                         populate registry cache to distinguish activated from \
                         non-activated optionals)"
                    );
                    // #1302 — the manifest's own feature table is
                    // evidence, and needs neither cargo nor a registry.
                    // The WARN above still fires either way: a failing
                    // subprocess is an environment defect the operator
                    // should hear about even when the reader recovers,
                    // and silencing it would hide the thing worth
                    // fixing behind a successful scan.
                    if manifest_activation_is_complete(manifests.len(), &workspace_sections) {
                        tracing::info!(
                            target: "waybill::scan_fs::package_db::cargo",
                            workspace = %workspace_root.display(),
                            activated = workspace_sections.feature_activated_optional.len(),
                            "recovered feature activation from the manifest's own \
                             default-feature closure (single-package workspace, so \
                             the closure is the build)"
                        );
                        FeatureActivation::Known(ActivatedSet::Names(
                            workspace_sections.feature_activated_optional.clone(),
                        ))
                    } else if stale {
                        FeatureActivation::Unknown(NoEvidenceReason::LockfileStale)
                    } else {
                        FeatureActivation::Unknown(NoEvidenceReason::CargoMetadataFailed)
                    }
                }
            }
        };

        let mut entries = parse_lockfile(
            &lock_path,
            &prod_set,
            &build_set,
            &workspace_sections.optional_deps,
            &activation,
            &workspace_sections.root_names,
        )?;
        // #1778: a lockfile with no manifest beside it (a Nix build's
        // vendored `cargoLock.lockFile`). No Cargo.toml will make its roots
        // main modules in Phase A, so its own top members are marked here.
        if !workspace_root.join("Cargo.toml").exists() {
            mark_lockfile_roots(&mut entries);
        }
        if let Some(facts) = &metadata_facts {
            facts.apply(&mut entries);
            record_cargo_metadata_scopes(
                &mut entries,
                &lock_path,
                (&prod_set, &build_set),
                &workspace_sections,
                manifests.len(),
                skip_reason,
            );
        }
        for entry in entries {
            // Spec 1676 (#1761): one entry per PURL per lockfile.
            let purl_key = entry.purl.as_str().to_string();
            // Drop dev entries when --include-dev is off.
            if waybill_common::resolution::lifecycle_scope_is_legacy_dev(&entry.lifecycle_scope) {
                tagged_dev += 1;
                if !include_dev {
                    dropped += 1;
                    continue;
                }
            }
            if waybill_catalog::lock_scope::first_in_lockfile(&mut seen_purls, &purl_key, &entry.source_path) {
                out.push(entry);
            }
        }
    }

    // Milestone 065 (#126): collect workspace-root `dependencies = [...]`
    // declarations from every lockfile in scope. parse_lockfile skips
    // workspace-root [[package]] entries (source = None) to prevent
    // self-referential FPs, but their dep lists ARE the canonical
    // direct-dep set for the project. We re-read the lockfiles here
    // and harvest them for milestone-064 main-module population.
    let mut workspace_root_deps: HashMap<(String, String), Vec<String>> =
        HashMap::new();
    for lock_path in find_cargo_lockfiles(rootfs, exclude_set) {
        if let Ok(Some(doc)) = parse_lockfile_doc(&lock_path) {
            for pkg in &doc.package {
                if pkg.source.is_some() {
                    continue;
                }
                // Milestone 087 (issue #172): preserve `<name> <version>`
                // form (strip only the ` (source)` suffix) so the
                // `name_to_purl` lookup in `scan_fs/mod.rs` can
                // disambiguate same-name multi-version crates. Same
                // logic as `package_to_entry` above.
                let lockfile = lock_path.to_string_lossy();
                let dep_names: Vec<String> = pkg
                    .dependencies
                    .iter()
                    .map(|d| {
                        // Spec 1971: a dependency named with its source, when
                        // two packages share its name and version, is that
                        // source's package.
                        if let Some(exact) = sourced_dependency(d, &doc.package, &lockfile) {
                            return exact;
                        }
                        match d.find(" (") {
                            Some(idx) => d[..idx].to_string(),
                            None => d.clone(),
                        }
                    })
                    .collect();
                workspace_root_deps
                    .entry((pkg.name.clone(), pkg.version.clone()))
                    .or_default()
                    .extend(dep_names);
            }
        }
    }

    // Milestone 064 — Phase A (deferred): main-module emission.
    // For each Cargo.toml with [package], either:
    //   (a) augment an existing same-PURL lockfile-derived entry with
    //       the C40 supplementary tag (preserving its `depends` list,
    //       which the lockfile resolved correctly); OR
    //   (b) emit a new main-module entry (for crates without a
    //       Cargo.lock in scope — library crates, fixture mins).
    // This ordering avoids losing lockfile-derived dep lists for
    // workspace members.
    //
    // Milestone 065 (#126): also populate `depends` from
    // `workspace_root_deps` — the lockfile's `[[package]]` block
    // for the workspace-root entry carries the project's direct-dep
    // set even though parse_lockfile skipped emitting that entry.
    // Milestone 134 — accumulate per-manifest dep sets (and optional
    // deep-hash) keyed by the `PackageDbEntry.source_path` form so
    // the dedup step can compute divergence records.
    let mut candidates_by_entry_source: HashMap<String, CargoManifestCandidate> =
        HashMap::new();
    // Spec 2010 (#2150): the package URLs a `Cargo.toml` in this loop made or
    // augmented, so a second manifest with one is told from a lock entry it
    // augments. `true` when the entry was made from the manifest, so its
    // paths are manifest directories; a lock entry's are its locks', which
    // already name each project.
    let mut manifest_purls: HashMap<String, bool> = HashMap::new();
    for manifest_path in &all_manifests {
        let Some(mut synthesized) =
            build_cargo_main_module_entry(manifest_path, &workspace_ctx)
        else {
            continue;
        };
        // Pull in workspace-root's dependency list from the lockfile
        // (#126). Keyed by (name, version) — same shape as
        // workspace_root_deps's entries.
        let lookup_key = (synthesized.name.clone(), synthesized.version.clone());
        if let Some(deps) = workspace_root_deps.get(&lookup_key) {
            synthesized.depends.extend(deps.iter().cloned());
        }

        // Milestone 134 — accumulate this manifest's candidate before
        // dedup. `declared_deps` is the union of [dependencies] +
        // [dev-dependencies] + [build-dependencies] (FR-002).
        let member_sections = parse_cargo_toml(manifest_path);
        let declared_deps: BTreeSet<String> =
            member_sections
                .as_ref()
                .map(|s| {
                    let mut all: BTreeSet<String> = BTreeSet::new();
                    all.extend(s.prod_deps.iter().cloned());
                    all.extend(s.dev_deps.iter().cloned());
                    all.extend(s.build_deps.iter().cloned());
                    all
                })
                .unwrap_or_default();
        let display_path =
            waybill_catalog::sbom_path::normalize_sbom_path_relative(
                &manifest_path.to_string_lossy(),
                Some(rootfs),
            );
        let deep_hash = if deep_hash_enabled {
            manifest_path
                .parent()
                .and_then(compute_cargo_crate_deep_hash)
        } else {
            None
        };
        let candidate = CargoManifestCandidate {
            entry_source_path: synthesized.source_path.clone(),
            display_path,
            purl: synthesized.purl.clone(),
            declared_deps,
            deep_hash,
        };
        candidates_by_entry_source
            .insert(candidate.entry_source_path.clone(), candidate);

        let purl_key = synthesized.purl.as_str().to_string();
        if let Some(existing) = out.iter_mut().find(|e| e.purl.as_str() == purl_key) {
            // Spec 2010 (#2150): a second `Cargo.toml` with this package URL,
            // not a lock entry: one component with the first, keeping its
            // manifest and, with no lock governing it, its declarations.
            let first = manifest_purls.get(&purl_key).copied();
            manifest_purls.entry(purl_key.clone()).or_insert(false);
            if let Some(from_manifest) = first {
                if from_manifest {
                    waybill_catalog::entry::fold_same_purl_project(existing, &synthesized);
                } else {
                    for d in &synthesized.depends {
                        if !existing.depends.contains(d) {
                            existing.depends.push(d.clone());
                        }
                    }
                }
                if !governed.contains(&canon(manifest_path)) {
                    let declared = declarations_as_written(manifest_path, include_dev);
                    let file = waybill_catalog::root_path::portable_relative(manifest_path, rootfs);
                    unnamed.extend(declared.into_iter().map(|declaration| waybill_catalog::identity_records::UnnamedDeclaration {
                        file: file.clone(),
                        declaration,
                        reason: waybill_catalog::identity_records::UnnamedReason::CargoLockAbsent,
                    }));
                }
            }
            // (a) augment in-place with C40 + sbom_tier:source
            for (k, v) in synthesized.extra_annotations.iter() {
                existing
                    .extra_annotations
                    .entry(k.clone())
                    .or_insert_with(|| v.clone());
            }
            if existing.sbom_tier.is_none() {
                existing.sbom_tier = synthesized.sbom_tier;
            }
            // Merge workspace-root deps into existing entry. Dedup
            // against existing depends — lockfile-resolved transitive
            // deps may already include some of these names.
            let existing_deps: HashSet<String> =
                existing.depends.iter().cloned().collect();
            for d in &synthesized.depends {
                if !existing_deps.contains(d) {
                    existing.depends.push(d.clone());
                }
            }
            // Mark as top-level (main-modules are linker roots, never
            // children of another component).
            existing.parent_purl = None;
            // Spec 1976 (#2020): each dependency's kind from this member's
            // own manifest sections, and its proc-macro mark.
            mark_member_kinds(existing, member_sections.as_ref(), manifest_path);
            // Issue #954 — carry the manifest-declared license across.
            //
            // This branch augments a lockfile-derived entry with the facts only
            // the manifest knows, and it copies exactly the fields it names.
            // The license was not among them, so a workspace WITH a Cargo.lock
            // emitted no license while the same crate WITHOUT one emitted it:
            // branch (b) below pushes the synthesized entry whole, this branch
            // keeps `existing` and drops the rest. A lockfile does not record a
            // license, so `existing.licenses` is empty here in practice; the
            // guard is for the case where some other reader already supplied
            // one, which should not be overwritten by a second view.
            if existing.licenses.is_empty() {
                existing.licenses = std::mem::take(&mut synthesized.licenses);
            }
            main_modules_emitted += 1;
        } else if seen_purls.insert(purl_key.clone()) {
            manifest_purls.insert(purl_key, true);
            // (b) net-new main-module (no lockfile entry collided)
            mark_member_kinds(&mut synthesized, member_sections.as_ref(), manifest_path);
            // Spec 1986 (US2, research R5): no lock governs this manifest, so
            // its declarations gave no component; record them and the
            // project's unproven list.
            if !governed.contains(&canon(manifest_path)) {
                let declared = declarations_as_written(manifest_path, include_dev);
                if !declared.is_empty() {
                    let file = waybill_catalog::root_path::portable_relative(manifest_path, rootfs);
                    unnamed.extend(declared.into_iter().map(|declaration| waybill_catalog::identity_records::UnnamedDeclaration {
                        file: file.clone(),
                        declaration,
                        reason: waybill_catalog::identity_records::UnnamedReason::CargoLockAbsent,
                    }));
                    waybill_catalog::entry::DependenciesUnread::Declarations.mark(&mut synthesized.extra_annotations);
                }
            }
            out.push(synthesized);
            main_modules_emitted += 1;
        }
    }

    // Milestone 064 same-PURL dedup. Collapses same-PURL collisions
    // (vendored copies, examples/ mirrors, target/package extractions)
    // per FR-001 + Q1. Non-main-module entries are untouched
    // (already deduped by `seen_purls`).
    let dedup_drops = dedup_main_modules_by_purl(&mut out);
    // Milestone 134 — divergence detection runs over the accumulated
    // candidates, NOT the dedup drop list. Phase A's augment-in-place
    // loop above already collapses same-PURL Cargo.toml files into
    // one `PackageDbEntry`, so the dedup function rarely sees
    // duplicates from cargo. The candidates_by_entry_source map
    // carries every Cargo.toml's dep set independently, which is the
    // ground truth for divergence comparison.
    let candidate_vec: Vec<CargoManifestCandidate> =
        candidates_by_entry_source.values().cloned().collect();
    let divergences = detect_divergent_collisions(&mut out, &candidate_vec);
    // FR-008 — divergent-PURL collisions emit a `tracing::warn!`
    // alongside the new annotation so existing log-watching
    // automation that filters on cargo same-PURL events keeps
    // working. Pre-milestone-134 the warn only fired for
    // dedup_drops; milestone-064's augment-in-place loop already
    // collapses same-PURL Cargo.toml files in `out`, so the
    // divergence detector is the only place divergent collisions
    // surface.
    for d in &divergences {
        tracing::warn!(
            target: "waybill::scan_fs::package_db::cargo",
            purl = %d.purl.as_str(),
            reason = ?d.reason,
            paths = ?d.paths,
            "cargo: detected divergent same-PURL Cargo.toml collision",
        );
    }
    if !dedup_drops.is_empty() {
        let dropped_paths: Vec<String> = dedup_drops
            .iter()
            .map(|d| d.dropped_path.clone())
            .collect();
        let kept_path = dedup_drops
            .first()
            .map(|d| d.kept_path.clone())
            .unwrap_or_default();
        let example_purl = dedup_drops
            .first()
            .map(|d| d.purl.clone())
            .unwrap_or_default();
        tracing::warn!(
            target: "waybill::scan_fs::package_db::cargo",
            count = dedup_drops.len(),
            example_purl = %example_purl,
            kept = %kept_path,
            dropped = ?dropped_paths,
            "cargo: deduped same-PURL Cargo.toml files",
        );
    }
    if !out.is_empty() {
        tracing::info!(
            target: "waybill::scan_fs::package_db::cargo",
            rootfs = %rootfs.display(),
            entries = out.len(),
            main_modules_emitted,
            same_purl_duplicates_dropped = dedup_drops.len(),
            tagged_dev,
            dropped_when_no_include_dev = dropped,
            include_dev,
            divergent_purl_collisions = divergences.len(),
            "parsed Cargo lockfiles",
        );
    }
    Ok(CargoReadOutput {
        entries: out,
        divergences,
        unnamed,
    })
}

/// Spec 1986 (US2, research R5): each dependency a manifest declares, as
/// written (`name = <value>` on one line), for C341 when no `Cargo.lock` in
/// the scan root governs it. Development dependencies only with
/// `include_dev`, as a lockfile's would be emitted.
fn declarations_as_written(path: &Path, include_dev: bool) -> Vec<String> {
    let Some(parsed) = std::fs::read_to_string(path).ok().and_then(|t| toml::from_str::<toml::Value>(&t).ok()) else {
        return Vec::new();
    };
    let mut sections: Vec<&toml::Value> = vec![&parsed];
    if let Some(targets) = parsed.get("target").and_then(|v| v.as_table()) {
        sections.extend(targets.values());
    }
    let mut tables = vec!["dependencies", "build-dependencies"];
    if include_dev {
        tables.push("dev-dependencies");
    }
    let mut out = Vec::new();
    for section in sections {
        for table in &tables {
            for (name, value) in section.get(*table).and_then(|v| v.as_table()).into_iter().flatten() {
                out.push(format!("{name} = {}", render_toml_value(value)));
            }
        }
    }
    out
}

/// One TOML value on one line: strings quoted, tables inline.
fn render_toml_value(v: &toml::Value) -> String {
    match v {
        toml::Value::String(s) => format!("{s:?}"),
        toml::Value::Array(a) => format!("[{}]", a.iter().map(render_toml_value).collect::<Vec<_>>().join(", ")),
        toml::Value::Table(t) => {
            format!("{{ {} }}", t.iter().map(|(k, v)| format!("{k} = {}", render_toml_value(v))).collect::<Vec<_>>().join(", "))
        }
        other => other.to_string(),
    }
}

/// Milestone 134 US2 helper — deterministic SHA-256 of every file
/// under `crate_dir`, exclusive of build output. Walks the directory
/// via `safe_walk`, sorts by relative path, concatenates per-file
/// SHA-256s, returns the SHA-256 of the concatenation as a hex string.
///
/// Used ONLY when `--deep-hash` is set (the `WAYBILL_DEEP_HASH=1`
/// env-var gate). Returns `None` when the dir is unreadable or empty,
/// so the calling code falls back to the dep-set-only divergence
/// path. Excludes `target/` and dotfiles to stay deterministic across
/// developer machines (the same `cargo build` on two hosts can leave
/// different debug-info bytes in `target/`).
fn compute_cargo_crate_deep_hash(crate_dir: &Path) -> Option<String> {
    use sha2::{Digest, Sha256};
    let mut files: Vec<(String, std::path::PathBuf)> = Vec::new();
    let exclude_set = waybill_catalog::exclude_path::ExclusionSet::new_empty();
    let cfg = waybill_catalog::walk::WalkConfig {
        max_depth: 16,
        should_skip: &|path, _root| {
            // Skip target/ and any dotfile/dotdir — keeps the hash
            // stable across "did developer run `cargo build`" noise.
            if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                if name == "target" || name.starts_with('.') {
                    return true;
                }
            }
            false
        },
        exclude_set: &exclude_set,
    };
    waybill_catalog::walk::safe_walk(crate_dir, &cfg, |path| {
        if path.is_file() {
            let rel = path
                .strip_prefix(crate_dir)
                .unwrap_or(path)
                .to_string_lossy()
                .replace('\\', "/");
            files.push((rel, path.to_path_buf()));
        }
    });
    if files.is_empty() {
        return None;
    }
    files.sort_by(|a, b| a.0.cmp(&b.0));
    let mut outer = Sha256::new();
    for (rel, path) in &files {
        let Ok(bytes) = std::fs::read(path) else {
            continue;
        };
        let inner = Sha256::digest(&bytes);
        outer.update(rel.as_bytes());
        outer.update(b"\0");
        outer.update(inner);
    }
    let digest = outer.finalize();
    Some(hex_encode(&digest))
}

fn hex_encode(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

/// Parse a `Cargo.lock` file into the typed `CargoLock` document
/// without converting to `PackageDbEntry`. Used by the milestone-051
/// prod-set BFS — needs raw `[[package]] dependencies = [...]` edges
/// before the per-entry classification + drop logic runs.
///
/// Returns `Ok(None)` on read/parse failure, `Err` on an unsupported
/// lockfile version. Silent by design: multiple passes call this helper;
/// the once-per-lockfile diagnostic belongs in `parse_lockfile`.
fn parse_lockfile_doc(path: &Path) -> Result<Option<CargoLock>, CargoError> {
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(_) => return Ok(None),
    };
    let doc: CargoLock = match toml::from_str(&text) {
        Ok(d) => d,
        Err(_) => return Ok(None),
    };
    doc.normalize(path).map(Some)
}

/// Milestone 114: delegates to the shared `scan_fs::walk::safe_walk`
/// helper. Pre-114 this was a hand-rolled recursive walker; the
/// canonicalize-keyed visited-set + depth bound + milestone-113
/// ExclusionSet check now all live in the helper.
fn find_cargo_lockfiles(
    rootfs: &Path,
    exclude_set: &waybill_catalog::exclude_path::ExclusionSet,
) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let cfg = waybill_catalog::walk::WalkConfig {
        max_depth: MAX_PROJECT_ROOT_DEPTH,
        should_skip: &|candidate: &Path, _rootfs: &Path| -> bool {
            candidate
                .file_name()
                .and_then(|s| s.to_str())
                .map(should_skip_descent)
                .unwrap_or(true)
        },
        exclude_set,
    };
    waybill_catalog::walk::safe_walk(rootfs, &cfg, |path| {
        if path.is_dir() {
            let lock = path.join("Cargo.lock");
            if lock.is_file() {
                out.push(lock);
            }
        }
    });
    // Pre-114 walker sorted children by name before iterating to
    // ensure cross-platform deterministic walk order (the dedup-by-
    // PURL convention relies on first-discovered-wins per FR-001).
    // Post-114 we preserve that by sorting the output Vec — the lex
    // order of full paths matches the pre-order DFS sorted-children
    // order for any plausible monorepo layout.
    out.sort();
    out
}

/// Walk for every `Cargo.toml` reachable from `rootfs` (subject to
/// `should_skip_descent` — `vendor/`, `target/`, etc. are pruned).
/// Used by milestone 064 main-module emission, which is NOT gated on
/// `Cargo.lock` presence: library crates with no committed lockfile
/// must still emit a project-self component per FR-001.
///
/// Milestone 114: delegates to `scan_fs::walk::safe_walk`. Output is
/// sorted lex by path for cross-platform determinism (matches pre-114
/// pre-order DFS sorted-children order).
fn find_cargo_manifests(
    rootfs: &Path,
    exclude_set: &waybill_catalog::exclude_path::ExclusionSet,
) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let cfg = waybill_catalog::walk::WalkConfig {
        max_depth: MAX_PROJECT_ROOT_DEPTH,
        should_skip: &|candidate: &Path, _rootfs: &Path| -> bool {
            candidate
                .file_name()
                .and_then(|s| s.to_str())
                .map(should_skip_descent)
                .unwrap_or(true)
        },
        exclude_set,
    };
    waybill_catalog::walk::safe_walk(rootfs, &cfg, |path| {
        if path.is_dir() {
            let manifest = path.join("Cargo.toml");
            if manifest.is_file() {
                out.push(manifest);
            }
        }
    });
    out.sort();
    out
}

fn should_skip_descent(name: &str) -> bool {
    if name.starts_with('.') {
        return true;
    }
    matches!(
        name,
        "target" | "vendor" | "node_modules" | "dist" | "__pycache__"
    )
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;

    #[test]
    fn cargo_optional_true_populates_optional_deps() {
        // Milestone 179 US3 (T023) — `optional = true` in the
        // `[dependencies]` table populates the new `optional_deps`
        // set on `CargoTomlSections`. Downstream this drives
        // `LifecycleScope::Optional` + `waybill:optional-derivation
        // = "cargo-optional-true"` on the resolved component.
        let text = r#"
[package]
name = "my-app"
version = "0.1.0"

[dependencies]
serde = "1"
foo = { version = "1", optional = true }

[features]
foo-support = ["dep:foo"]
"#;
        let tmp = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(tmp.path(), text).unwrap();
        let sections = parse_cargo_toml(tmp.path()).expect("parse succeeds");
        assert!(sections.prod_deps.contains("foo"));
        assert!(sections.prod_deps.contains("serde"));
        // FR-008: only `foo` is optional; `serde` is a regular runtime dep.
        assert!(sections.optional_deps.contains("foo"));
        assert!(!sections.optional_deps.contains("serde"));
        assert!(sections.dev_deps.is_empty());
        assert!(sections.build_deps.is_empty());
    }

    #[test]
    fn cargo_dev_dependencies_with_optional_stays_development() {
        // Milestone 179 US3 (T024 / FR-015) — a dep declared inside
        // `[dev-dependencies]` with `optional = true` MUST stay
        // classified as Development at the reader boundary. The
        // `collect_optional_dep_keys` helper only scans
        // `[dependencies]` (and `[target.<cfg>.dependencies]`), not
        // the dev/build tables — enforcing the manifest-scope
        // precedence in FR-015 before it reaches the classifier at
        // parse_lockfile.
        let text = r#"
[package]
name = "my-app"
version = "0.1.0"

[dev-dependencies]
baz = { version = "1", optional = true }
"#;
        let tmp = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(tmp.path(), text).unwrap();
        let sections = parse_cargo_toml(tmp.path()).expect("parse succeeds");
        // baz is dev-scope; NOT tagged as optional (FR-015 precedence).
        assert!(sections.dev_deps.contains("baz"));
        assert!(!sections.optional_deps.contains("baz"));
        assert!(sections.prod_deps.is_empty());
        // Milestone 200: [package].name = "my-app" recorded in root_names
        // (separate set — dev/build classification of baz is unaffected).
        assert!(sections.root_names.contains("my-app"));
    }

    #[test]
    fn cargo_optional_with_package_rename_uses_resolved_name() {
        // Milestone 179 US3 — Cargo allows `foo = { package = "real-foo",
        // version = "1", optional = true }`. The lockfile records the
        // resolved name (`real-foo`), not the manifest key. The
        // `optional_deps` set MUST use the resolved name so the
        // downstream `optional_names.contains(&pkg.name)` check in
        // parse_lockfile matches the lockfile entry.
        let text = r#"
[package]
name = "my-app"
version = "0.1.0"

[dependencies]
foo = { package = "real-foo", version = "1", optional = true }
"#;
        let tmp = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(tmp.path(), text).unwrap();
        let sections = parse_cargo_toml(tmp.path()).expect("parse succeeds");
        assert!(sections.optional_deps.contains("real-foo"));
        assert!(!sections.optional_deps.contains("foo"));
    }

    #[test]
    fn lockfile_unsupported_version_display_matches_contract() {
        let err = CargoError::LockfileUnsupportedVersion {
            path: PathBuf::from("/tmp/Cargo.lock"),
            version: 5,
        };
        assert_eq!(
            err.to_string(),
            "unsupported Cargo.lock format version 5 at /tmp/Cargo.lock; supported versions: 1-4"
        );
    }

    fn write_lockfile(dir: &Path, body: &str) -> PathBuf {
        let p = dir.join("Cargo.lock");
        std::fs::write(&p, body).unwrap();
        p
    }

    #[test]
    fn parses_v3_lockfile() {
        let dir = tempfile::tempdir().unwrap();
        let body = r#"
version = 3

[[package]]
name = "serde"
version = "1.0.197"
source = "registry+https://github.com/rust-lang/crates.io-index"
checksum = "3fb1c753d2daa1c9a31c65b0c2e1b8b3f6eafbbaa32a9c0b48da3b0b4e2b92d7"
dependencies = ["serde_derive"]

[[package]]
name = "serde_derive"
version = "1.0.197"
source = "registry+https://github.com/rust-lang/crates.io-index"
checksum = "0000000000000000000000000000000000000000000000000000000000000001"
"#;
        let path = write_lockfile(dir.path(), body);
        let entries = parse_lockfile(&path, &HashSet::new(), &HashSet::new(), &HashSet::new(), &FeatureActivation::Unknown(NoEvidenceReason::CargoMetadataFailed), &HashSet::new()).unwrap();
        assert_eq!(entries.len(), 2);
        assert!(entries.iter().any(|e| e.name == "serde"));
        let serde = entries.iter().find(|e| e.name == "serde").unwrap();
        assert_eq!(serde.depends, vec!["serde_derive".to_string()]);
        assert_eq!(serde.sbom_tier, Some(waybill_common::types::vocab::SbomTier::Source));
        assert_eq!(serde.source_type, None); // registry source
    }

    #[test]
    fn parses_v4_lockfile() {
        let dir = tempfile::tempdir().unwrap();
        let body = r#"
version = 4

[[package]]
name = "anyhow"
version = "1.0.80"
source = "registry+https://github.com/rust-lang/crates.io-index"
checksum = "5ad32ce52e4161730f7098c077cd2ed6229b5804ccf99e5366be1ab72a98b4e1"
"#;
        let path = write_lockfile(dir.path(), body);
        let entries = parse_lockfile(&path, &HashSet::new(), &HashSet::new(), &HashSet::new(), &FeatureActivation::Unknown(NoEvidenceReason::CargoMetadataFailed), &HashSet::new()).unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].name, "anyhow");
    }

    #[test]
    fn git_source_gets_source_type_property() {
        let dir = tempfile::tempdir().unwrap();
        let body = r#"
version = 3

[[package]]
name = "my-fork"
version = "0.1.0"
source = "git+https://github.com/me/my-fork?branch=main#abc123"
"#;
        let path = write_lockfile(dir.path(), body);
        let entries = parse_lockfile(&path, &HashSet::new(), &HashSet::new(), &HashSet::new(), &FeatureActivation::Unknown(NoEvidenceReason::CargoMetadataFailed), &HashSet::new()).unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].source_type.as_deref(), Some("git"));
    }

    #[test]
    fn parses_v1_root_dependencies_and_metadata_checksums() {
        let dir = tempfile::tempdir().unwrap();
        // v1 lockfiles have [root] and no version = field.
        let body = r#"
[root]
name = "app"
version = "0.1.0"
dependencies = ["x 0.1.0 (registry+https://github.com/rust-lang/crates.io-index)"]

[[package]]
name = "x"
version = "0.1.0"
source = "registry+https://github.com/rust-lang/crates.io-index"
dependencies = ["x 0.2.0 (registry+https://github.com/rust-lang/crates.io-index)"]

[[package]]
name = "x"
version = "0.2.0"
source = "registry+https://github.com/rust-lang/crates.io-index"

[[package]]
name = "fork"
version = "0.1.0"
source = "git+https://example.com/fork#abc123"

[metadata]
"checksum x 0.1.0 (registry+https://github.com/rust-lang/crates.io-index)" = "0000000000000000000000000000000000000000000000000000000000000001"
"checksum x 0.2.0 (registry+https://github.com/rust-lang/crates.io-index)" = "0000000000000000000000000000000000000000000000000000000000000002"
"checksum x 0.1.0 (registry+https://other.example/index)" = "0000000000000000000000000000000000000000000000000000000000000003"
"checksum fork 0.1.0 (git+https://example.com/fork#abc123)" = "<none>"
"#;
        let path = write_lockfile(dir.path(), body);
        let doc = parse_lockfile_doc(&path).unwrap().unwrap();
        let prod = compute_cargo_prod_set(&doc, &HashSet::from(["app".to_string()]));
        assert_eq!(prod.len(), 3, "legacy root participates in transitive traversal");
        let entries = parse_lockfile(&path, &prod, &HashSet::new(), &HashSet::new(), &FeatureActivation::Unknown(NoEvidenceReason::CargoMetadataFailed), &HashSet::new()).unwrap();
        assert_eq!(entries.len(), 4);
        let app = entries.iter().find(|e| e.name == "app").unwrap();
        assert_eq!(app.depends, ["x 0.1.0"]);
        assert_eq!(app.source_type.as_deref(), Some("workspace"));
        for (version, digit) in [("0.1.0", "1"), ("0.2.0", "2")] {
            let entry = entries.iter().find(|e| e.name == "x" && e.version == version).unwrap();
            assert_eq!(entry.hashes, vec![ContentHash::sha256(&format!("{digit:0>64}")).unwrap()]);
            assert_eq!(entry.lifecycle_scope, Some(waybill_common::resolution::LifecycleScope::Runtime));
        }
        let first = entries.iter().find(|e| e.name == "x" && e.version == "0.1.0").unwrap();
        assert_eq!(first.depends, ["x 0.2.0"]);
        let fork = entries.iter().find(|e| e.name == "fork").unwrap();
        assert!(fork.hashes.is_empty());
        assert_eq!(fork.source_type.as_deref(), Some("git"));
    }

    #[test]
    fn parses_v2_inline_checksums() {
        let dir = tempfile::tempdir().unwrap();
        // v2 lockfiles have [[package]] but no version = key.
        let body = r#"
[[package]]
name = "x"
version = "0.1.0"
source = "registry+https://github.com/rust-lang/crates.io-index"
checksum = "0000000000000000000000000000000000000000000000000000000000000000"
"#;
        for header in ["", "version = 1\n", "version = 2\n"] {
            let path = write_lockfile(dir.path(), &format!("{header}{body}"));
            let entries = parse_lockfile(&path, &HashSet::new(), &HashSet::new(), &HashSet::new(), &FeatureActivation::Unknown(NoEvidenceReason::CargoMetadataFailed), &HashSet::new()).unwrap();
            assert_eq!(entries.len(), 1);
            assert_eq!(entries[0].purl.as_str(), "pkg:cargo/x@0.1.0");
            assert_eq!(entries[0].hashes, vec![ContentHash::sha256(&"0".repeat(64)).unwrap()]);
        }
    }

    #[test]
    fn legacy_metadata_does_not_override_inline_checksum_or_invent_hashes() {
        let dir = tempfile::tempdir().unwrap();
        let body = r#"
[[package]]
name = "inline"
version = "1.0.0"
source = "registry+https://example.com/index"
checksum = "0000000000000000000000000000000000000000000000000000000000000001"

[[package]]
name = "missing"
version = "1.0.0"
source = "registry+https://example.com/index"

[[package]]
name = "invalid"
version = "1.0.0"
source = "registry+https://example.com/index"

[[package]]
name = "none"
version = "1.0.0"
source = "registry+https://example.com/index"

[metadata]
"checksum inline 1.0.0 (registry+https://example.com/index)" = "0000000000000000000000000000000000000000000000000000000000000002"
"checksum invalid 1.0.0 (registry+https://example.com/index)" = "not-a-hash"
"checksum none 1.0.0 (registry+https://example.com/index)" = "<none>"
"unrelated" = { value = true }
"checksum wrong-version 2.0.0 (registry+https://example.com/index)" = "0000000000000000000000000000000000000000000000000000000000000003"
"#;
        let path = write_lockfile(dir.path(), body);
        let entries = parse_lockfile(&path, &HashSet::new(), &HashSet::new(), &HashSet::new(), &FeatureActivation::Unknown(NoEvidenceReason::CargoMetadataFailed), &HashSet::new()).unwrap();
        assert_eq!(entries.len(), 4);
        assert_eq!(entries[0].hashes, vec![ContentHash::sha256(&format!("{:0>64}", "1")).unwrap()]);
        assert!(entries[1..].iter().all(|entry| entry.hashes.is_empty()));
    }

    #[test]
    fn unknown_lockfile_version_reports_path_and_version() {
        let dir = tempfile::tempdir().unwrap();
        for version in [0, 5] {
            let path = write_lockfile(dir.path(), &format!("version = {version}\n"));
            for err in [
                parse_lockfile_doc(&path).unwrap_err(),
                parse_lockfile(&path, &HashSet::new(), &HashSet::new(), &HashSet::new(), &FeatureActivation::Unknown(NoEvidenceReason::CargoMetadataFailed), &HashSet::new()).unwrap_err(),
            ] {
                assert!(err.to_string().contains(&path.display().to_string()));
                assert!(matches!(err, CargoError::LockfileUnsupportedVersion { version: actual, .. } if actual == version));
            }
        }
    }

    #[test]
    fn read_walks_nested_workspace() {
        // Verifies the walker descends into subdirectories to find
        // Cargo.lock. Per milestone 087 (issue #172), source=None
        // entries (workspace root + workspace members + path deps)
        // are emitted as PackageDbEntry rows so that multi-version-
        // same-name lookups in `scan_fs/mod.rs` can resolve to the
        // correct PURL. Milestone-064's Phase A augment-in-place
        // merge (cargo.rs::read) handles workspace-root labeling.
        let dir = tempfile::tempdir().unwrap();
        let sub = dir.path().join("services").join("api");
        std::fs::create_dir_all(&sub).unwrap();
        let body = r#"
version = 3

[[package]]
name = "api-crate"
version = "0.1.0"

[[package]]
name = "serde"
version = "1.0.0"
source = "registry+https://github.com/rust-lang/crates.io-index"
checksum = "9e8eabd0c76a9f2678a5e1a5c0c7b8b8c99999999999999999999999999999999"
"#;
        std::fs::write(sub.join("Cargo.lock"), body).unwrap();
        let entries = read(dir.path(), false, &Default::default()).unwrap().entries;
        // Walk found the nested Cargo.lock and emitted the registry dep.
        assert!(entries.iter().any(|e| e.name == "serde"));
        // Milestone 087: workspace root IS now emitted (was filtered
        // pre-087); enables version-disambiguation lookups.
        assert!(entries.iter().any(|e| e.name == "api-crate"));
    }

    #[test]
    fn parse_lockfile_emits_workspace_root() {
        // A Cargo.lock with a workspace root (no source) and one
        // registry dep yields BOTH entries. Milestone 087 (issue
        // #172): the workspace root is emitted as a PackageDbEntry
        // with source_type = "workspace". The original conformance-
        // bug-2 self-referential FP is no longer produced because
        // milestone-064's Phase A augment-in-place merge labels the
        // workspace root with the C40 supplementary tag.
        let dir = tempfile::tempdir().unwrap();
        let body = r#"
version = 3

[[package]]
name = "my-app"
version = "0.1.0"

[[package]]
name = "serde"
version = "1.0.0"
source = "registry+https://github.com/rust-lang/crates.io-index"
checksum = "0102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f20"
"#;
        std::fs::write(dir.path().join("Cargo.lock"), body).unwrap();
        let entries = read(dir.path(), false, &Default::default()).unwrap().entries;
        assert_eq!(entries.len(), 2, "expected 2 entries, got {entries:?}");
        let app = entries
            .iter()
            .find(|e| e.name == "my-app")
            .expect("workspace root must be emitted");
        assert_eq!(app.source_type.as_deref(), Some("workspace"));
        assert!(entries.iter().any(|e| e.name == "serde"));
    }

    #[test]
    fn parse_lockfile_emits_all_workspace_members() {
        // Multi-crate workspace: per milestone 087 (issue #172), all
        // source = None entries (workspace root + workspace members)
        // are emitted so multi-version-same-name lookups can resolve
        // to the correct PURL. Each member gets source_type =
        // "workspace".
        let dir = tempfile::tempdir().unwrap();
        let body = r#"
version = 3

[[package]]
name = "my-app"
version = "0.1.0"

[[package]]
name = "my-lib"
version = "0.1.0"

[[package]]
name = "my-cli"
version = "0.1.0"

[[package]]
name = "anyhow"
version = "1.0.80"
source = "registry+https://github.com/rust-lang/crates.io-index"
checksum = "0a1b1c1d1e1f202122232425262728292a2b2c2d2e2f303132333435363738393"
"#;
        std::fs::write(dir.path().join("Cargo.lock"), body).unwrap();
        let entries = read(dir.path(), false, &Default::default()).unwrap().entries;
        assert_eq!(entries.len(), 4, "all four entries should be present");
        assert!(entries.iter().any(|e| e.name == "my-app"));
        assert!(entries.iter().any(|e| e.name == "my-lib"));
        assert!(entries.iter().any(|e| e.name == "my-cli"));
        assert!(entries.iter().any(|e| e.name == "anyhow"));
    }

    #[test]
    fn read_empty_rootfs_returns_zero() {
        let dir = tempfile::tempdir().unwrap();
        assert!(read(dir.path(), false, &Default::default())
            .unwrap()
            .entries
            .is_empty());
    }

    #[test]
    fn read_v1_emits_legacy_root() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("Cargo.lock"),
            "[root]\nname = \"x\"\nversion = \"0.1.0\"\ndependencies = []\n",
        )
        .unwrap();
        let entries = read(dir.path(), false, &Default::default()).unwrap().entries;
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].purl.as_str(), "pkg:cargo/x@0.1.0");
    }

    // ---- Milestone 051 — Cargo.toml dev/build classification ----

    #[test]
    fn parse_cargo_toml_extracts_three_sections() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Cargo.toml");
        std::fs::write(
            &path,
            r#"
[package]
name = "demo"
version = "0.1.0"

[dependencies]
serde = "1"
tokio = { version = "1", features = ["full"] }

[dev-dependencies]
criterion = "0.5"
proptest = "1"

[build-dependencies]
cc = "1"
"#,
        )
        .unwrap();
        let sections = parse_cargo_toml(&path).expect("parsed");
        assert!(sections.prod_deps.contains("serde"));
        assert!(sections.prod_deps.contains("tokio"));
        assert!(sections.dev_deps.contains("criterion"));
        assert!(sections.dev_deps.contains("proptest"));
        assert!(sections.build_deps.contains("cc"));
        assert_eq!(sections.prod_deps.len(), 2);
        assert_eq!(sections.dev_deps.len(), 2);
        assert_eq!(sections.build_deps.len(), 1);
        // Milestone 200 (FR-001): [package].name recorded in root_names
        // (NOT prod_deps — separate set avoids over-reaching the BFS
        // closure per data-model E2 regression risk).
        assert!(sections.root_names.contains("demo"));
    }

    #[test]
    fn parse_cargo_toml_walks_target_cfg_tables() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Cargo.toml");
        std::fs::write(
            &path,
            r#"
[package]
name = "demo"
version = "0.1.0"

[target."cfg(unix)".dev-dependencies]
nix = "0.27"

[target."cfg(windows)".build-dependencies]
winres = "0.1"
"#,
        )
        .unwrap();
        let sections = parse_cargo_toml(&path).expect("parsed");
        assert!(sections.dev_deps.contains("nix"));
        assert!(sections.build_deps.contains("winres"));
        assert!(sections.prod_deps.is_empty());
        // Milestone 200: [package].name recorded in root_names.
        assert!(sections.root_names.contains("demo"));
    }

    #[test]
    fn parse_cargo_toml_returns_none_on_malformed() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Cargo.toml");
        std::fs::write(&path, "this is = not valid [[ toml\n").unwrap();
        assert!(parse_cargo_toml(&path).is_none());
    }

    #[test]
    fn parse_cargo_toml_absent_sections_yield_empty_sets() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Cargo.toml");
        std::fs::write(
            &path,
            "[package]\nname = \"x\"\nversion = \"0.1.0\"\n",
        )
        .unwrap();
        let sections = parse_cargo_toml(&path).expect("parsed");
        assert!(sections.prod_deps.is_empty());
        assert!(sections.dev_deps.is_empty());
        assert!(sections.build_deps.is_empty());
        // Milestone 200: [package].name = "x" recorded in root_names.
        assert!(sections.root_names.contains("x"));
    }

    // ---- Milestone 200 (issue #585) — workspace-root [package] seed ----

    /// FR-001: `parse_cargo_toml` records the root `[package].name` into
    /// `CargoTomlSections.root_names` (separate from `prod_deps` to avoid
    /// over-reaching the BFS closure). The classifier at `parse_lockfile`
    /// short-circuits workspace-root [[package]] entries to Runtime by
    /// checking `pkg.source.is_none() && pkg.name ∈ root_names`.
    #[test]
    fn parse_cargo_toml_seeds_root_package_name_into_root_names_m200() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Cargo.toml");
        std::fs::write(
            &path,
            r#"
[package]
name = "myapp"
version = "0.1.0"

[dependencies]
foo = "1.0"
"#,
        )
        .unwrap();
        let sections = parse_cargo_toml(&path).expect("parsed");
        // Existing behavior preserved: [dependencies] key in prod_deps.
        assert!(sections.prod_deps.contains("foo"));
        // Milestone 200 new behavior: [package].name in root_names only.
        assert!(sections.root_names.contains("myapp"));
        assert!(
            !sections.prod_deps.contains("myapp"),
            "root name MUST NOT leak into prod_deps — that would over-reach BFS closure (FR-003)"
        );
    }

    /// FR-004: virtual workspace (no `[package]` block, only `[workspace]`)
    /// MUST NOT synthetic-seed any name into root_names or prod_deps.
    #[test]
    fn parse_cargo_toml_virtual_workspace_omits_root_package_seed_m200() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Cargo.toml");
        std::fs::write(&path, "[workspace]\nmembers = [\"a\", \"b\"]\n").unwrap();
        let sections = parse_cargo_toml(&path).expect("parsed");
        assert!(
            sections.prod_deps.is_empty(),
            "virtual workspace must NOT synthetic-seed prod_deps; got {:?}",
            sections.prod_deps
        );
        assert!(
            sections.root_names.is_empty(),
            "virtual workspace must NOT synthetic-seed root_names; got {:?}",
            sections.root_names
        );
    }

    /// FR-005: two independent workspace-root Cargo.toml files parsed via
    /// separate `parse_cargo_toml` invocations MUST NOT cross-seed each
    /// other's `[package].name`. Verifies per-manifest boundary isolation.
    #[test]
    fn parse_cargo_toml_isolates_root_package_across_independent_workspaces_m200() {
        let dir = tempfile::tempdir().unwrap();
        let path_a = dir.path().join("app-a.toml");
        let path_b = dir.path().join("app-b.toml");
        std::fs::write(
            &path_a,
            "[package]\nname = \"app-a\"\nversion = \"0.1.0\"\n",
        )
        .unwrap();
        std::fs::write(
            &path_b,
            "[package]\nname = \"app-b\"\nversion = \"0.1.0\"\n",
        )
        .unwrap();
        let sections_a = parse_cargo_toml(&path_a).expect("parsed a");
        let sections_b = parse_cargo_toml(&path_b).expect("parsed b");
        assert!(sections_a.root_names.contains("app-a"));
        assert!(!sections_a.root_names.contains("app-b"));
        assert!(sections_b.root_names.contains("app-b"));
        assert!(!sections_b.root_names.contains("app-a"));
    }

    #[test]
    fn parse_cargo_toml_honors_package_rename() {
        // `foo = { package = "real-name", version = "1" }` resolves
        // to crate `real-name` in Cargo.lock, not `foo`.
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Cargo.toml");
        std::fs::write(
            &path,
            r#"
[package]
name = "demo"
version = "0.1.0"

[dependencies]
foo = { package = "real-name", version = "1" }
"#,
        )
        .unwrap();
        let sections = parse_cargo_toml(&path).expect("parsed");
        assert!(sections.prod_deps.contains("real-name"));
        assert!(!sections.prod_deps.contains("foo"));
    }

    fn lock_pkg(name: &str, version: &str, deps: &[&str]) -> CargoPackage {
        CargoPackage {
            name: name.to_string(),
            version: version.to_string(),
            source: Some("registry+https://github.com/rust-lang/crates.io-index".to_string()),
            checksum: None,
            dependencies: deps.iter().map(|s| s.to_string()).collect(),
        }
    }

    #[test]
    fn compute_prod_set_returns_just_direct_when_no_transitives() {
        let lock = CargoLock {
            version: Some(3),
            package: vec![lock_pkg("foo", "1.0.0", &[])],
            ..Default::default()
        };
        let mut direct = HashSet::new();
        direct.insert("foo".to_string());
        let prod = compute_cargo_prod_set(&lock, &direct);
        assert_eq!(prod.len(), 1);
        assert!(prod.contains(&("foo".to_string(), "1.0.0".to_string())));
    }

    #[test]
    fn compute_prod_set_walks_three_level_chain() {
        let lock = CargoLock {
            version: Some(3),
            package: vec![
                lock_pkg("a", "1.0.0", &["b 2.0.0"]),
                lock_pkg("b", "2.0.0", &["c 3.0.0"]),
                lock_pkg("c", "3.0.0", &[]),
            ],
            ..Default::default()
        };
        let mut direct = HashSet::new();
        direct.insert("a".to_string());
        let prod = compute_cargo_prod_set(&lock, &direct);
        assert_eq!(prod.len(), 3);
        assert!(prod.contains(&("a".to_string(), "1.0.0".to_string())));
        assert!(prod.contains(&("b".to_string(), "2.0.0".to_string())));
        assert!(prod.contains(&("c".to_string(), "3.0.0".to_string())));
    }

    #[test]
    fn compute_prod_set_production_wins_over_dev() {
        // `shared` is reachable from BOTH the prod root `a` and (in
        // a real workspace) a dev root. From the BFS perspective —
        // which is seeded from prod-direct only — `shared` lands
        // in the prod set when reachable through prod chain.
        let lock = CargoLock {
            version: Some(3),
            package: vec![
                lock_pkg("a", "1.0.0", &["shared 1.0.0"]),
                lock_pkg("dev-only", "1.0.0", &["shared 1.0.0"]),
                lock_pkg("shared", "1.0.0", &[]),
            ],
            ..Default::default()
        };
        let mut direct = HashSet::new();
        direct.insert("a".to_string());
        let prod = compute_cargo_prod_set(&lock, &direct);
        assert!(prod.contains(&("shared".to_string(), "1.0.0".to_string())));
        // dev-only is NOT in the prod set — exactly what we want.
        assert!(!prod.contains(&("dev-only".to_string(), "1.0.0".to_string())));
    }

    #[test]
    fn compute_prod_set_empty_seed_returns_empty() {
        let lock = CargoLock {
            version: Some(3),
            package: vec![lock_pkg("foo", "1.0.0", &[])],
            ..Default::default()
        };
        let prod = compute_cargo_prod_set(&lock, &HashSet::new());
        assert!(prod.is_empty());
    }

    #[test]
    fn discover_workspace_manifests_includes_root_only_when_no_workspace() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("Cargo.toml"),
            "[package]\nname = \"solo\"\nversion = \"0.1.0\"\n",
        )
        .unwrap();
        std::fs::write(dir.path().join("Cargo.lock"), "version = 3\n").unwrap();
        let manifests = discover_workspace_manifests(&dir.path().join("Cargo.lock"));
        assert_eq!(manifests.len(), 1);
        assert!(manifests[0].ends_with("Cargo.toml"));
    }

    /// #1284 — manifest discovery follows the root manifest's
    /// `[workspace] members`, and does not walk the tree.
    ///
    /// This is load-bearing in a way the function itself does not
    /// advertise. `CargoTomlSections` unions `optional_deps` by name
    /// across every manifest this returns, with no record of which
    /// manifest declared what, so a member saying `optional = true`
    /// makes that name a candidate for `LifecycleScope::Optional`
    /// workspace-wide. What keeps that from mislabelling a dependency
    /// something else depends on unconditionally is that the
    /// classifier also requires the name to be absent from the
    /// activation set — and the activation set comes from `cargo
    /// metadata` run at this same root, which resolves exactly the
    /// manifests this function returns.
    ///
    /// Union a manifest cargo's resolve does not cover and that
    /// argument breaks: its plain declaration would not reach the
    /// activation set, while its `optional = true` sibling would still
    /// taint the name. Tree-walking discovery is the obvious way to
    /// introduce that, which is why it is pinned here rather than left
    /// to be true by accident.
    ///
    /// The end-to-end half is
    /// `issue_1284_a_plain_declaration_in_another_member_keeps_it_runtime`
    /// in `tests/cargo_optional_feature_resolve.rs`.
    #[test]
    fn discover_workspace_manifests_is_scoped_to_the_declared_workspace() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("Cargo.toml"),
            "[workspace]\nmembers = [\"a\"]\n",
        )
        .unwrap();
        std::fs::write(dir.path().join("Cargo.lock"), "version = 3\n").unwrap();
        std::fs::create_dir_all(dir.path().join("a")).unwrap();
        std::fs::write(
            dir.path().join("a/Cargo.toml"),
            "[package]\nname = \"a\"\nversion = \"0.1.0\"\n",
        )
        .unwrap();
        // A crate sitting in the tree that the workspace does not
        // declare. Cargo would not resolve it from this root, so its
        // declarations must not be unioned either.
        std::fs::create_dir_all(dir.path().join("unrelated")).unwrap();
        std::fs::write(
            dir.path().join("unrelated/Cargo.toml"),
            "[package]\nname = \"unrelated\"\nversion = \"0.1.0\"\n\n\
             [dependencies]\nonce_cell = \"1\"\n",
        )
        .unwrap();

        let manifests = discover_workspace_manifests(&dir.path().join("Cargo.lock"));
        let names: Vec<String> = manifests
            .iter()
            .map(|m| m.to_string_lossy().into_owned())
            .collect();
        assert!(
            names.iter().any(|n| n.ends_with("a/Cargo.toml")),
            "the declared member is discovered: {names:?}"
        );
        assert!(
            !names.iter().any(|n| n.contains("unrelated")),
            "a manifest the workspace does not declare MUST NOT be unioned, or the \
             optional-name union can outrun what cargo metadata resolves (#1284): \
             {names:?}"
        );
        assert_eq!(manifests.len(), 2, "root + one declared member: {names:?}");
    }

    #[test]
    fn discover_workspace_manifests_expands_glob_members() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("Cargo.toml"),
            "[workspace]\nmembers = [\"crates/*\"]\n",
        )
        .unwrap();
        std::fs::write(dir.path().join("Cargo.lock"), "version = 3\n").unwrap();
        std::fs::create_dir_all(dir.path().join("crates/foo")).unwrap();
        std::fs::create_dir_all(dir.path().join("crates/bar")).unwrap();
        std::fs::write(
            dir.path().join("crates/foo/Cargo.toml"),
            "[package]\nname = \"foo\"\nversion = \"0.1.0\"\n",
        )
        .unwrap();
        std::fs::write(
            dir.path().join("crates/bar/Cargo.toml"),
            "[package]\nname = \"bar\"\nversion = \"0.1.0\"\n",
        )
        .unwrap();
        let manifests = discover_workspace_manifests(&dir.path().join("Cargo.lock"));
        // Root + 2 members.
        assert_eq!(manifests.len(), 3);
    }

    /// Milestone 054 SC-002 + FR-009: walker terminates promptly on
    /// a synthesized minimal symlink-loop fixture instead of hanging.
    ///
    /// Milestone 100: `#[cfg(unix)]` — POSIX-only symlink API.
    #[cfg(unix)]
    #[test]
    fn walks_symlink_loop_without_hanging() {
        let tmp = tempfile::tempdir().unwrap();
        let loop_dir = tmp.path().join("loop");
        std::fs::create_dir_all(&loop_dir).unwrap();
        std::os::unix::fs::symlink(&loop_dir, loop_dir.join("link")).unwrap();
        let result =
            find_cargo_lockfiles(tmp.path(), &waybill_catalog::exclude_path::ExclusionSet::new_empty());
        // No Cargo.lock in the synthesized fixture; the test only
        // asserts the call returned (didn't hang).
        assert!(result.is_empty());
    }

    // -------------------------------------------------------------------
    // Milestone 064 — main-module emission helpers (T013)
    // -------------------------------------------------------------------

    fn write_manifest(dir: &Path, contents: &str) -> PathBuf {
        std::fs::create_dir_all(dir).unwrap();
        let path = dir.join("Cargo.toml");
        std::fs::write(&path, contents).unwrap();
        path
    }

    #[test]
    fn workspace_context_records_workspace_package_version() {
        let tmp = tempfile::tempdir().unwrap();
        let root_path = write_manifest(
            tmp.path(),
            r#"
[workspace]
members = ["a"]

[workspace.package]
version = "1.0.0"
"#,
        );
        let ctx = WorkspaceContext::build_from_manifests(std::slice::from_ref(&root_path));
        assert_eq!(
            ctx.lookup_for_member(tmp.path()).map(|s| s.to_string()),
            Some("1.0.0".to_string()),
        );
    }

    #[test]
    fn workspace_context_walks_up_for_member() {
        let tmp = tempfile::tempdir().unwrap();
        let root_manifest = write_manifest(
            tmp.path(),
            r#"
[workspace]
members = ["a"]

[workspace.package]
version = "2.5.0"
"#,
        );
        let member_dir = tmp.path().join("a");
        std::fs::create_dir_all(&member_dir).unwrap();
        let ctx = WorkspaceContext::build_from_manifests(&[root_manifest]);
        // Member crate dir walks up to the workspace root.
        assert_eq!(
            ctx.lookup_for_member(&member_dir).map(|s| s.to_string()),
            Some("2.5.0".to_string()),
        );
    }

    #[test]
    fn workspace_context_returns_none_when_no_workspace_package_version() {
        let tmp = tempfile::tempdir().unwrap();
        let root = write_manifest(
            tmp.path(),
            r#"
[workspace]
members = ["a"]
"#,
        );
        let ctx = WorkspaceContext::build_from_manifests(&[root]);
        assert!(ctx.lookup_for_member(tmp.path()).is_none());
    }

    #[test]
    fn resolve_version_uses_literal_string() {
        let pkg: toml::Value = toml::from_str(r#"name = "x"
version = "3.4.5"
"#).unwrap();
        let ctx = WorkspaceContext::default();
        let resolved =
            resolve_cargo_main_module_version(Path::new("/tmp/x"), &pkg, &ctx);
        assert_eq!(resolved, "3.4.5");
    }

    #[test]
    fn resolve_version_resolves_workspace_inheritance() {
        let pkg: toml::Value = toml::from_str(r#"name = "x"
version = { workspace = true }
"#).unwrap();
        let mut ctx = WorkspaceContext::default();
        ctx.versions.insert(
            PathBuf::from("/tmp/myproject"),
            "0.7.2".to_string(),
        );
        let resolved = resolve_cargo_main_module_version(
            Path::new("/tmp/myproject/crates/x"),
            &pkg,
            &ctx,
        );
        assert_eq!(resolved, "0.7.2");
    }

    #[test]
    fn resolve_version_falls_back_to_placeholder_when_unresolvable() {
        let pkg: toml::Value = toml::from_str(r#"name = "x"
version = { workspace = true }
"#).unwrap();
        let ctx = WorkspaceContext::default();
        let resolved =
            resolve_cargo_main_module_version(Path::new("/tmp/x"), &pkg, &ctx);
        assert_eq!(resolved, "0.0.0-unknown");
    }

    #[test]
    fn m954_literal_license_reaches_the_entry() {
        let tmp = tempfile::tempdir().unwrap();
        let manifest = write_manifest(
            tmp.path(),
            r#"
[package]
name = "waybill-fixture-licensed"
version = "1.0.0"
license = "Apache-2.0"
"#,
        );
        let ctx = WorkspaceContext::default();
        let entry = build_cargo_main_module_entry(&manifest, &ctx).unwrap();
        assert_eq!(entry.licenses.len(), 1, "expected exactly one license");
        assert_eq!(entry.licenses[0].as_str(), "Apache-2.0");
    }

    #[test]
    fn m954_compound_expression_is_not_split() {
        // The common dual-licensed cargo shape. One expression, not two
        // entries -- splitting would hand the operator choice downstream.
        let tmp = tempfile::tempdir().unwrap();
        let manifest = write_manifest(
            tmp.path(),
            r#"
[package]
name = "waybill-fixture-dual"
version = "1.0.0"
license = "MIT OR Apache-2.0"
"#,
        );
        let ctx = WorkspaceContext::default();
        let entry = build_cargo_main_module_entry(&manifest, &ctx).unwrap();
        assert_eq!(entry.licenses.len(), 1);
        assert_eq!(entry.licenses[0].as_str(), "MIT OR Apache-2.0");
    }

    #[test]
    fn m954_uncanonicalisable_license_is_preserved_not_dropped() {
        // FR-004. Supersedes the drop-on-failure behaviour of #957.
        let tmp = tempfile::tempdir().unwrap();
        let manifest = write_manifest(
            tmp.path(),
            r#"
[package]
name = "waybill-fixture-odd"
version = "1.0.0"
license = "AllRightsReserved"
"#,
        );
        let ctx = WorkspaceContext::default();
        let entry = build_cargo_main_module_entry(&manifest, &ctx).unwrap();
        assert_eq!(
            entry.licenses.len(),
            1,
            "an unrecognised declaration must be preserved, not discarded"
        );
        assert_eq!(entry.licenses[0].as_str(), "AllRightsReserved");
    }

    #[test]
    fn m954_workspace_inherited_license_resolves() {
        // FR-011a. This is the shape both of waybill's own member crates use,
        // so without it the feature returns nothing for this repository.
        let tmp = tempfile::tempdir().unwrap();
        let root_manifest = write_manifest(
            tmp.path(),
            r#"
[workspace]
members = ["member"]

[workspace.package]
version = "9.9.9"
license = "Apache-2.0"
"#,
        );
        let member_dir = tmp.path().join("member");
        std::fs::create_dir_all(&member_dir).unwrap();
        let member_manifest = write_manifest(
            &member_dir,
            r#"
[package]
name = "waybill-fixture-member"
version.workspace = true
license.workspace = true
"#,
        );
        let ctx = WorkspaceContext::build_from_manifests(&[root_manifest, member_manifest.clone()]);
        let entry = build_cargo_main_module_entry(&member_manifest, &ctx).unwrap();
        assert_eq!(entry.version, "9.9.9", "control: version inheritance works");
        assert_eq!(
            entry.licenses.len(),
            1,
            "license.workspace = true must resolve against [workspace.package]"
        );
        assert_eq!(entry.licenses[0].as_str(), "Apache-2.0");
    }

    #[test]
    fn m954_unresolvable_inheritance_yields_no_license_and_no_failure() {
        // FR-011b -- the workspace declares a version but no license, so the
        // member inherits nothing. Must be absent, and must not fail.
        let tmp = tempfile::tempdir().unwrap();
        let root_manifest = write_manifest(
            tmp.path(),
            r#"
[workspace]
members = ["member"]

[workspace.package]
version = "9.9.9"
"#,
        );
        let member_dir = tmp.path().join("member");
        std::fs::create_dir_all(&member_dir).unwrap();
        let member_manifest = write_manifest(
            &member_dir,
            r#"
[package]
name = "waybill-fixture-orphan"
version.workspace = true
license.workspace = true
"#,
        );
        let ctx = WorkspaceContext::build_from_manifests(&[root_manifest, member_manifest.clone()]);
        let entry = build_cargo_main_module_entry(&member_manifest, &ctx)
            .expect("an unresolvable license inheritance must not drop the component");
        assert_eq!(entry.version, "9.9.9", "control: version still inherits");
        assert!(
            entry.licenses.is_empty(),
            "an inheritance nothing satisfies is a missing declaration"
        );
    }

    #[test]
    fn m954_license_file_alone_is_not_treated_as_an_identifier() {
        // FR-011 -- a path is not a license identifier.
        let tmp = tempfile::tempdir().unwrap();
        let manifest = write_manifest(
            tmp.path(),
            r#"
[package]
name = "waybill-fixture-filelicense"
version = "1.0.0"
license-file = "LICENSE.txt"
"#,
        );
        let ctx = WorkspaceContext::default();
        let entry = build_cargo_main_module_entry(&manifest, &ctx).unwrap();
        assert!(
            entry.licenses.is_empty(),
            "license-file is a path, not an expression"
        );
    }

    #[test]
    fn m954_malformed_license_value_does_not_drop_the_component() {
        // FR-007 -- the manifest parses for identity; the license field is the
        // wrong TOML type. The component must still be emitted.
        let tmp = tempfile::tempdir().unwrap();
        let manifest = write_manifest(
            tmp.path(),
            r#"
[package]
name = "waybill-fixture-badtype"
version = "1.0.0"
license = 42
"#,
        );
        let ctx = WorkspaceContext::default();
        let entry = build_cargo_main_module_entry(&manifest, &ctx)
            .expect("a malformed license must not cost the component");
        assert_eq!(entry.name, "waybill-fixture-badtype");
        assert!(entry.licenses.is_empty());
    }

    /// Spec 1695 (#1851): a crate records its own directory for root
    /// selection, as a directory marker. Its recorded source file is the
    /// workspace's shared `Cargo.lock`, which does not locate it.
    #[test]
    fn s1695_a_crate_records_its_manifest_directory() {
        let tmp = tempfile::tempdir().unwrap();
        let manifest = write_manifest(tmp.path(), "[package]\nname = \"waybill-fixture-crate\"\nversion = \"0.1.0\"\n");
        let entry = build_cargo_main_module_entry(&manifest, &WorkspaceContext::default()).unwrap();
        assert_eq!(
            entry.extra_annotations.get(waybill_catalog::entry::MANIFEST_DIR_KEY).and_then(|v| v.as_str()),
            Some(format!("path+file://{}", manifest.parent().unwrap().display()).as_str())
        );
    }

    #[test]
    fn build_cargo_main_module_entry_basic_package() {
        let tmp = tempfile::tempdir().unwrap();
        let manifest = write_manifest(
            tmp.path(),
            r#"
[package]
name = "foo"
version = "1.2.3"
edition = "2021"
"#,
        );
        let ctx = WorkspaceContext::default();
        let entry = build_cargo_main_module_entry(&manifest, &ctx).unwrap();
        assert_eq!(entry.purl.as_str(), "pkg:cargo/foo@1.2.3");
        assert_eq!(entry.name, "foo");
        assert_eq!(entry.version, "1.2.3");
        assert_eq!(entry.parent_purl, None);
        assert_eq!(entry.sbom_tier, Some(waybill_common::types::vocab::SbomTier::Source));
        // Issue #954 (FR-006): this manifest declares no license, so empty is
        // the correct outcome and absence is not an error. The positive cases
        // live in the m954_* tests below — before #954 there was no positive
        // case at all, so this assertion was the only license coverage cargo
        // had and it pointed the wrong way.
        assert!(entry.licenses.is_empty());
        assert_eq!(
            entry
                .extra_annotations
                .get("waybill:component-role")
                .and_then(|v| v.as_str()),
            Some("main-module"),
        );
    }

    #[test]
    fn build_cargo_main_module_entry_workspace_only_returns_none() {
        let tmp = tempfile::tempdir().unwrap();
        let manifest = write_manifest(
            tmp.path(),
            r#"
[workspace]
members = ["a"]
"#,
        );
        let ctx = WorkspaceContext::default();
        assert!(build_cargo_main_module_entry(&manifest, &ctx).is_none());
    }

    #[test]
    fn build_cargo_main_module_entry_resolves_workspace_version() {
        let tmp = tempfile::tempdir().unwrap();
        let root_manifest = write_manifest(
            tmp.path(),
            r#"
[workspace]
members = ["a"]

[workspace.package]
version = "0.5.0"
"#,
        );
        let member_dir = tmp.path().join("a");
        let member_manifest = write_manifest(
            &member_dir,
            r#"
[package]
name = "a"
version.workspace = true
"#,
        );
        let ctx = WorkspaceContext::build_from_manifests(&[
            root_manifest,
            member_manifest.clone(),
        ]);
        let entry =
            build_cargo_main_module_entry(&member_manifest, &ctx).unwrap();
        assert_eq!(entry.purl.as_str(), "pkg:cargo/a@0.5.0");
    }

    #[test]
    fn build_cargo_main_module_entry_preserves_hyphenated_name() {
        let tmp = tempfile::tempdir().unwrap();
        let manifest = write_manifest(
            tmp.path(),
            r#"
[package]
name = "foo-bar"
version = "1.0.0"
"#,
        );
        let ctx = WorkspaceContext::default();
        let entry = build_cargo_main_module_entry(&manifest, &ctx).unwrap();
        assert_eq!(entry.purl.as_str(), "pkg:cargo/foo-bar@1.0.0");
        assert_eq!(entry.name, "foo-bar");
    }

    #[test]
    fn build_cargo_main_module_entry_preserves_pre_release_version() {
        let tmp = tempfile::tempdir().unwrap();
        let manifest = write_manifest(
            tmp.path(),
            r#"
[package]
name = "x"
version = "0.1.0-alpha.11"
"#,
        );
        let ctx = WorkspaceContext::default();
        let entry = build_cargo_main_module_entry(&manifest, &ctx).unwrap();
        // Pre-release and build-metadata SemVer parts pass through PURL
        // segment encoding intact (`-` and `.` are unreserved).
        assert!(entry.purl.as_str().contains("0.1.0-alpha.11"));
    }

    // ---- Milestone 201 (issue #587) — `waybill:is-cargo-workspace-toplevel` ----

    /// FR-001: cargo m064 stamps the workspace-toplevel positive-
    /// identifier annotation when the manifest has BOTH [package] AND
    /// [workspace] blocks. This is the signal the m201 fix propagates
    /// through to scan_fs/mod.rs's is_workspace_root stamping.
    #[test]
    fn build_cargo_main_module_entry_stamps_workspace_toplevel_annotation_m201() {
        let tmp = tempfile::tempdir().unwrap();
        let manifest = write_manifest(
            tmp.path(),
            r#"
[package]
name = "app"
version = "0.1.0"

[workspace]
members = ["helper"]
"#,
        );
        let ctx = WorkspaceContext::default();
        let entry = build_cargo_main_module_entry(&manifest, &ctx).unwrap();
        let annot = entry
            .extra_annotations
            .get("waybill:is-cargo-workspace-toplevel")
            .and_then(|v| v.as_bool());
        assert_eq!(annot, Some(true));
    }

    /// FR-001 corollary: workspace MEMBER Cargo.tomls (only `[package]`,
    /// no `[workspace]`) MUST NOT get the annotation. This is what
    /// distinguishes root from member post-m201.
    #[test]
    fn build_cargo_main_module_entry_omits_workspace_toplevel_for_member_crate_m201() {
        let tmp = tempfile::tempdir().unwrap();
        let manifest = write_manifest(
            tmp.path(),
            r#"
[package]
name = "helper"
version = "0.1.0"
"#,
        );
        let ctx = WorkspaceContext::default();
        let entry = build_cargo_main_module_entry(&manifest, &ctx).unwrap();
        assert!(
            !entry
                .extra_annotations
                .contains_key("waybill:is-cargo-workspace-toplevel"),
            "workspace-member Cargo.toml MUST NOT get the toplevel annotation"
        );
    }

    /// FR-004 preservation: standalone single-crate cargo projects (no
    /// `[workspace]` block) MUST NOT get the annotation. Their root
    /// election falls through to a different m127 ladder branch that
    /// still picks the single crate as metadata.component.
    #[test]
    fn build_cargo_main_module_entry_omits_workspace_toplevel_for_single_crate_m201() {
        let tmp = tempfile::tempdir().unwrap();
        let manifest = write_manifest(
            tmp.path(),
            r#"
[package]
name = "single"
version = "0.1.0"
"#,
        );
        let ctx = WorkspaceContext::default();
        let entry = build_cargo_main_module_entry(&manifest, &ctx).unwrap();
        assert!(
            !entry
                .extra_annotations
                .contains_key("waybill:is-cargo-workspace-toplevel"),
            "single-crate cargo project MUST NOT get the toplevel annotation \
             (would over-stamp if [workspace] absence isn't checked)"
        );
    }

    fn make_main_module_entry(
        name: &str,
        version: &str,
        source_path: &str,
    ) -> PackageDbEntry {
        let purl = build_cargo_purl(name, version).unwrap();
        let mut extra: std::collections::BTreeMap<String, serde_json::Value> =
            Default::default();
        extra.insert(
            "waybill:component-role".to_string(),
            serde_json::Value::String("main-module".to_string()),
        );
        PackageDbEntry {
            extra_source_paths: Vec::new(),
            depends_ecosystem: None,
            build_inclusion: None,
            purl,
            name: name.to_string(),
            version: version.to_string(),
            arch: None,
            source_path: source_path.to_string(),
            depends: Vec::new(),
            maintainer: None,
            licenses: Vec::new(),
            lifecycle_scope: None,
            requirement_ranges: Vec::new(),
            source_type: None,
            buildinfo_status: None,
            evidence_kind: None,
            binary_class: None,
            binary_stripped: None,
            linkage_kind: None,
            detected_go: None,
            confidence: None,
            binary_packed: None,
            raw_version: None,
            parent_purl: None,
            npm_role: None,
            co_owned_by: None,
            hashes: Vec::new(),
            sbom_tier: Some(waybill_common::types::vocab::SbomTier::Source),
            shade_relocation: None,
            extra_annotations: extra,
            binary_role: None,
        }
    }

    fn make_regular_entry(name: &str, version: &str) -> PackageDbEntry {
        let purl = build_cargo_purl(name, version).unwrap();
        PackageDbEntry {
            extra_source_paths: Vec::new(),
            depends_ecosystem: None,
            build_inclusion: None,
            purl,
            name: name.to_string(),
            version: version.to_string(),
            arch: None,
            source_path: String::new(),
            depends: Vec::new(),
            maintainer: None,
            licenses: Vec::new(),
            lifecycle_scope: None,
            requirement_ranges: Vec::new(),
            source_type: None,
            buildinfo_status: None,
            evidence_kind: None,
            binary_class: None,
            binary_stripped: None,
            linkage_kind: None,
            detected_go: None,
            confidence: None,
            binary_packed: None,
            raw_version: None,
            parent_purl: None,
            npm_role: None,
            co_owned_by: None,
            hashes: Vec::new(),
            sbom_tier: None,
            shade_relocation: None,
            extra_annotations: Default::default(),
            binary_role: None,
        }
    }

    #[test]
    fn dedup_no_collisions_returns_empty() {
        let mut entries = vec![
            make_main_module_entry("a", "1.0.0", "/tmp/a"),
            make_main_module_entry("b", "1.0.0", "/tmp/b"),
        ];
        let drops = dedup_main_modules_by_purl(&mut entries);
        assert_eq!(entries.len(), 2);
        assert!(drops.is_empty());
    }

    #[test]
    fn dedup_two_same_purl_keeps_first() {
        let mut entries = vec![
            make_main_module_entry("foo", "1.2.3", "/tmp/crates/foo"),
            make_main_module_entry("foo", "1.2.3", "/tmp/vendor/foo"),
        ];
        let drops = dedup_main_modules_by_purl(&mut entries);
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].source_path, "/tmp/crates/foo");
        assert_eq!(drops.len(), 1);
        assert_eq!(drops[0].purl, "pkg:cargo/foo@1.2.3");
        assert_eq!(drops[0].kept_path, "/tmp/crates/foo");
        assert_eq!(drops[0].dropped_path, "/tmp/vendor/foo");
    }

    #[test]
    fn dedup_three_same_purl_drops_two() {
        let mut entries = vec![
            make_main_module_entry("foo", "1.2.3", "/tmp/a/foo"),
            make_main_module_entry("foo", "1.2.3", "/tmp/b/foo"),
            make_main_module_entry("foo", "1.2.3", "/tmp/c/foo"),
        ];
        let drops = dedup_main_modules_by_purl(&mut entries);
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].source_path, "/tmp/a/foo");
        assert_eq!(drops.len(), 2);
    }

    #[test]
    fn dedup_does_not_touch_non_main_module_entries() {
        let mut entries = vec![
            make_regular_entry("foo", "1.2.3"),
            make_regular_entry("foo", "1.2.3"),
        ];
        let drops = dedup_main_modules_by_purl(&mut entries);
        assert_eq!(entries.len(), 2);
        assert!(drops.is_empty());
    }

    // -------- Milestone 134 — divergence detection unit tests --------

    fn make_candidate(
        display_path: &str,
        purl_str: &str,
        deps: &[&str],
        deep_hash: Option<&str>,
    ) -> CargoManifestCandidate {
        let mut dep_set: BTreeSet<String> = BTreeSet::new();
        for d in deps {
            dep_set.insert(d.to_string());
        }
        CargoManifestCandidate {
            entry_source_path: format!("path+file:///fake/{display_path}"),
            display_path: display_path.to_string(),
            purl: Purl::new(purl_str).unwrap(),
            declared_deps: dep_set,
            deep_hash: deep_hash.map(|s| s.to_string()),
        }
    }

    #[test]
    fn divergence_deps_differ_emits_record_and_stamps_annotation() {
        let mut entries = vec![make_main_module_entry(
            "foo",
            "1.2.3",
            "path+file:///tmp/crates/foo",
        )];
        let candidates = vec![
            make_candidate(
                "crates/foo/Cargo.toml",
                "pkg:cargo/foo@1.2.3",
                &["serde", "tokio"],
                None,
            ),
            make_candidate(
                "vendor/foo/Cargo.toml",
                "pkg:cargo/foo@1.2.3",
                &["anyhow", "serde", "tokio"],
                None,
            ),
        ];
        let divergences = detect_divergent_collisions(&mut entries, &candidates);
        assert_eq!(divergences.len(), 1);
        let rec = &divergences[0];
        assert_eq!(rec.purl.as_str(), "pkg:cargo/foo@1.2.3");
        assert_eq!(rec.reason, DivergenceReason::DepsDiffer);
        assert_eq!(
            rec.paths,
            vec![
                "crates/foo/Cargo.toml".to_string(),
                "vendor/foo/Cargo.toml".to_string(),
            ]
        );
        assert!(entries[0]
            .extra_annotations
            .contains_key("waybill:duplicate-purl-divergent"));
    }

    #[test]
    fn divergence_identical_deps_emits_no_record() {
        let mut entries = vec![make_main_module_entry(
            "foo",
            "1.2.3",
            "path+file:///tmp/crates/foo",
        )];
        let candidates = vec![
            make_candidate(
                "crates/foo/Cargo.toml",
                "pkg:cargo/foo@1.2.3",
                &["serde", "tokio"],
                None,
            ),
            make_candidate(
                "vendor/foo/Cargo.toml",
                "pkg:cargo/foo@1.2.3",
                &["serde", "tokio"],
                None,
            ),
        ];
        let divergences = detect_divergent_collisions(&mut entries, &candidates);
        assert!(divergences.is_empty());
        assert!(!entries[0]
            .extra_annotations
            .contains_key("waybill:duplicate-purl-divergent"));
    }

    #[test]
    fn divergence_hashes_differ_emits_record() {
        let mut entries = vec![make_main_module_entry(
            "foo",
            "1.2.3",
            "path+file:///tmp/a/foo",
        )];
        let candidates = vec![
            make_candidate(
                "a/foo/Cargo.toml",
                "pkg:cargo/foo@1.2.3",
                &["serde"],
                Some(&"aa".repeat(32)),
            ),
            make_candidate(
                "b/foo/Cargo.toml",
                "pkg:cargo/foo@1.2.3",
                &["serde"],
                Some(&"bb".repeat(32)),
            ),
        ];
        let divergences = detect_divergent_collisions(&mut entries, &candidates);
        assert_eq!(divergences.len(), 1);
        assert_eq!(divergences[0].reason, DivergenceReason::HashesDiffer);
        assert!(divergences[0].hashes_by_path.is_some());
    }

    #[test]
    fn divergence_both_when_deps_and_hashes_diverge() {
        let mut entries = vec![make_main_module_entry(
            "foo",
            "1.2.3",
            "path+file:///tmp/a/foo",
        )];
        let candidates = vec![
            make_candidate(
                "a/foo/Cargo.toml",
                "pkg:cargo/foo@1.2.3",
                &["serde"],
                Some(&"aa".repeat(32)),
            ),
            make_candidate(
                "b/foo/Cargo.toml",
                "pkg:cargo/foo@1.2.3",
                &["serde", "tokio"],
                Some(&"bb".repeat(32)),
            ),
        ];
        let divergences = detect_divergent_collisions(&mut entries, &candidates);
        assert_eq!(divergences.len(), 1);
        assert_eq!(divergences[0].reason, DivergenceReason::Both);
        assert!(divergences[0].dep_sets_by_path.is_some());
        assert!(divergences[0].hashes_by_path.is_some());
    }

    // Milestone 087 (issue #172): regression for the multi-version
    // disambiguation bug. `package_to_entry` MUST preserve the
    // `<name> <version>` form when Cargo emits it (multi-version
    // ambiguity); the bare `<name>` form is preserved for
    // unambiguous deps. The ` (source)` suffix MUST be stripped.
    #[test]
    fn package_to_entry_preserves_version_disambiguation() {
        let pkg = CargoPackage {
            name: "demo".to_string(),
            version: "1.0.0".to_string(),
            source: Some("registry+https://github.com/rust-lang/crates.io-index".to_string()),
            checksum: None,
            dependencies: vec![
                "foo".to_string(),
                "bar 1.0.0".to_string(),
                "baz 2.0.0 (registry+https://github.com/rust-lang/crates.io-index)".to_string(),
            ],
        };
        let entry = package_to_entry(&pkg, "/tmp/Cargo.lock").unwrap();
        assert_eq!(
            entry.depends,
            vec![
                "foo".to_string(),
                "bar 1.0.0".to_string(),
                "baz 2.0.0".to_string(),
            ],
        );
    }

    // ── Milestone 191 (#558) — build_cargo_purl versionless shape ──

    #[test]
    fn build_cargo_purl_empty_version_emits_versionless_shape() {
        let p = build_cargo_purl("serde", "").expect("empty-version permitted");
        assert_eq!(p.as_str(), "pkg:cargo/serde");
    }

    #[test]
    fn build_cargo_purl_nonempty_version_byte_identical_to_pre_m191() {
        let p = build_cargo_purl("serde", "1.0.203").expect("non-empty");
        assert_eq!(p.as_str(), "pkg:cargo/serde@1.0.203");
    }

    // ── T007 m205 (#593) — cargo metadata resolver + failure enum ──
    //
    // Env-var-mutating tests use the workspace-shared `EnvGuard` at
    // `waybill-catalog/src/env_guard.rs` — the guard holds a
    // process-global mutex that serializes every env-var-mutating
    // test in the `waybill` bin. Fixes the m205 flake documented by
    // memory `reference_m205_cargo_metadata_env_flake`.

    #[test]
    fn resolve_cargo_metadata_timeout_default_when_env_var_absent_m205() {
        let mut g = waybill_catalog::env_guard::EnvGuard::acquire();
        g.remove("WAYBILL_CARGO_METADATA_TIMEOUT_SECS");
        assert_eq!(resolve_cargo_metadata_timeout(), Duration::from_secs(60));
    }

    #[test]
    fn resolve_cargo_metadata_timeout_honors_env_var_m205() {
        let mut g = waybill_catalog::env_guard::EnvGuard::acquire();
        g.set("WAYBILL_CARGO_METADATA_TIMEOUT_SECS", "42");
        assert_eq!(resolve_cargo_metadata_timeout(), Duration::from_secs(42));
    }

    #[test]
    fn resolve_cargo_metadata_timeout_clamps_below_min_m205() {
        let mut g = waybill_catalog::env_guard::EnvGuard::acquire();
        g.set("WAYBILL_CARGO_METADATA_TIMEOUT_SECS", "0");
        assert_eq!(resolve_cargo_metadata_timeout(), Duration::from_secs(1));
    }

    #[test]
    fn resolve_cargo_metadata_timeout_clamps_above_max_m205() {
        let mut g = waybill_catalog::env_guard::EnvGuard::acquire();
        g.set("WAYBILL_CARGO_METADATA_TIMEOUT_SECS", "99999");
        assert_eq!(resolve_cargo_metadata_timeout(), Duration::from_secs(3600));
    }

    #[test]
    fn resolve_cargo_metadata_timeout_ignores_parse_error_m205() {
        let mut g = waybill_catalog::env_guard::EnvGuard::acquire();
        g.set("WAYBILL_CARGO_METADATA_TIMEOUT_SECS", "notanumber");
        assert_eq!(resolve_cargo_metadata_timeout(), Duration::from_secs(60));
    }

    #[test]
    fn cargo_metadata_resolve_failure_display_formats_all_variants_m205() {
        let e = CargoMetadataResolveFailure::BinaryNotFound;
        assert_eq!(format!("{e}"), "`cargo` binary not found on $PATH");

        let e = CargoMetadataResolveFailure::NonZeroExit {
            code: 101,
            stderr_head: "the lock file needs to be updated".into(),
        };
        assert_eq!(
            format!("{e}"),
            "`cargo metadata` exited with code 101; stderr head: the lock file needs to be updated"
        );

        let e = CargoMetadataResolveFailure::Timeout { timeout_secs: 60 };
        assert_eq!(format!("{e}"), "`cargo metadata` exceeded 60s timeout");

        let src = serde_json::from_str::<serde_json::Value>("not json").unwrap_err();
        let e = CargoMetadataResolveFailure::ParseError { source: src };
        assert!(
            format!("{e}").starts_with("`cargo metadata` JSON parse failed: "),
            "actual: {e}",
        );

        let io_err = std::io::Error::new(std::io::ErrorKind::PermissionDenied, "nope");
        let e = CargoMetadataResolveFailure::from(io_err);
        assert_eq!(format!("{e}"), "`cargo metadata` I/O error: nope");
    }

    #[test]
    fn s1975_a_locked_refusal_is_recognised() {
        // cargo 1.98.1's two messages, measured; and an older cargo's.
        assert!(refused_by_locked(
            "error: cannot update the lock file /w/Cargo.lock because --locked was passed to prevent this\nhelp: to generate the lock file without accessing the network, remove the --locked flag"
        ));
        assert!(refused_by_locked("error: cannot create the lock file /w/Cargo.lock because --locked was passed to prevent this"));
        assert!(refused_by_locked("error: the lock file /w/Cargo.lock needs to be updated but --locked was passed to prevent this"));
        assert!(!refused_by_locked("error: failed to load manifest for workspace member"));
        assert_eq!(NoEvidenceReason::LockfileStale.as_annotation_value(), "absent-lockfile-stale");
    }

    #[test]
    fn cargo_metadata_cap_stderr_lines_truncates_at_max_m205() {
        let bytes = b"line1\nline2\nline3\nline4\nline5";
        assert_eq!(cargo_metadata_cap_stderr_lines(bytes, 3), "line1\nline2\nline3");
        assert_eq!(cargo_metadata_cap_stderr_lines(b"only", 20), "only");
    }

    // ---------------------------------------------------------------
    // #1272 — Unknown activation is not "nothing is activated"
    // ---------------------------------------------------------------

    use waybill_common::resolution::LifecycleScope;

    /// A workspace with one declared-optional dependency that pulls one
    /// exclusive transitive. `shipped` stands for a dependency declared
    /// `optional = true`; `shipped-core` is reachable only through it,
    /// which is the `ryu`/`itoa` shape from #1272.
    fn optional_dep_lockfile(dir: &Path) -> PathBuf {
        write_lockfile(
            dir,
            r#"
version = 3

[[package]]
name = "app"
version = "0.1.0"
dependencies = ["shipped 1.0.0 (registry+https://github.com/rust-lang/crates.io-index)"]

[[package]]
name = "shipped"
version = "1.0.0"
source = "registry+https://github.com/rust-lang/crates.io-index"
dependencies = ["shipped-core 1.0.0 (registry+https://github.com/rust-lang/crates.io-index)"]

[[package]]
name = "shipped-core"
version = "1.0.0"
source = "registry+https://github.com/rust-lang/crates.io-index"
"#,
        )
    }

    /// Classify `optional_dep_lockfile` under a given activation state,
    /// returning `(scope of shipped, scope of shipped-core)`.
    /// #1302 helper — the resolved optional-dep names a manifest's
    /// `default` closure activates.
    fn activated_in(manifest: &str) -> Vec<String> {
        let parsed: toml::Value = toml::from_str(manifest).unwrap();
        let mut out: Vec<String> =
            default_activated_optional_deps(&parsed).into_iter().collect();
        out.sort();
        out
    }

    /// #1302 — the shape that motivated this: two optional deps reached
    /// through default features, one gated behind a non-default one.
    ///
    /// Taken from `starship`'s manifest, which is where the cost showed
    /// up: with no activation evidence all three classified Runtime, so
    /// the emitted document carried `schemars` and its closure for a
    /// build that does not compile them.
    #[test]
    fn default_closure_separates_activated_optionals_from_gated_ones() {
        assert_eq!(
            activated_in(
                r#"
                [package]
                name = "starship"
                [features]
                default = ["battery", "notify"]
                battery = ["starship-battery"]
                config-schema = ["schemars"]
                notify = ["notify-rust"]
                [dependencies]
                notify-rust = { version = "4", optional = true }
                starship-battery = { version = "0.11", optional = true }
                schemars = { version = "1", optional = true }
                "#
            ),
            vec!["notify-rust".to_string(), "starship-battery".to_string()],
            "`config-schema` is not in `default`, so `schemars` must not be \
             reported as activated — that is the whole difference between a \
             document that is nearly right and one that is right"
        );
    }

    /// #1302 — both routes to an optional dep activate it: `dep:foo`
    /// reached from `default`, and a declared feature named after the
    /// dep that wraps `dep:foo`.
    ///
    /// The second shape is why no implicit-feature suppression rule is
    /// needed. Cargo drops the implicit `foo` feature once `dep:foo`
    /// appears, but a manifest that does that and still wants
    /// `--features foo` declares `foo = ["dep:foo"]`, and recursing
    /// into it reaches the same place. The only case where a
    /// suppression guard would change the answer is one cargo rejects;
    /// see `default_activated_optional_deps`.
    #[test]
    fn both_routes_to_an_optional_dep_activate_it() {
        assert_eq!(
            activated_in(
                r#"
                [package]
                name = "p"
                [features]
                default = ["json"]
                json = ["dep:serde_json"]
                [dependencies]
                serde_json = { version = "1", optional = true }
                "#
            ),
            vec!["serde_json".to_string()],
            "`dep:` reached from default activates the dep"
        );
        assert_eq!(
            activated_in(
                r#"
                [package]
                name = "p"
                [features]
                default = ["serde_json"]
                serde_json = ["dep:serde_json"]
                [dependencies]
                serde_json = { version = "1", optional = true }
                "#
            ),
            vec!["serde_json".to_string()],
            "a declared feature sharing the dep's name is reached by recursion"
        );
        assert!(
            activated_in(
                r#"
                [package]
                name = "p"
                [features]
                default = []
                json = ["dep:serde_json"]
                [dependencies]
                serde_json = { version = "1", optional = true }
                "#
            )
            .is_empty(),
            "an unreached feature activates nothing"
        );
    }

    /// #1302 — a weak `foo?/bar` must not activate `foo`.
    ///
    /// This is the one error that would be worse than having no
    /// evidence: it reports an activation that cargo would not perform,
    /// and it reports it as evidence rather than as the blanket
    /// over-inclusion the no-evidence path is honest about.
    #[test]
    fn weak_dependency_feature_does_not_activate_the_dependency() {
        assert!(
            activated_in(
                r#"
                [package]
                name = "p"
                [features]
                default = ["fast"]
                fast = ["serde?/derive"]
                [dependencies]
                serde = { version = "1", optional = true }
                "#
            )
            .is_empty(),
            "`serde?/derive` enables `derive` only if something else already \
             activated `serde`; on its own it activates nothing"
        );
        assert_eq!(
            activated_in(
                r#"
                [package]
                name = "p"
                [features]
                default = ["fast"]
                fast = ["serde/derive"]
                [dependencies]
                serde = { version = "1", optional = true }
                "#
            ),
            vec!["serde".to_string()],
            "the same entry without `?` is strong and does activate it"
        );
    }

    /// #1302 — the local/resolved namespace split.
    ///
    /// `[features]` names the local key; `optional_deps` stores the
    /// resolved name. A resolver that matched feature entries straight
    /// against the stored names would never fire for a renamed dep, and
    /// the failure is invisible: it looks exactly like a crate that
    /// activates no optionals.
    #[test]
    fn package_rename_is_translated_to_the_resolved_name() {
        assert_eq!(
            activated_in(
                r#"
                [package]
                name = "p"
                [features]
                default = ["foo"]
                [dependencies]
                foo = { version = "1", package = "real-foo", optional = true }
                "#
            ),
            vec!["real-foo".to_string()],
            "the feature is named `foo`; the component is named `real-foo`"
        );
    }

    /// #1302 — a manifest with no `[features]` table activates nothing,
    /// and a feature cycle terminates.
    #[test]
    fn no_feature_table_activates_nothing_and_cycles_terminate() {
        assert!(
            activated_in(
                r#"
                [package]
                name = "p"
                [dependencies]
                serde = { version = "1", optional = true }
                "#
            )
            .is_empty(),
            "with no features there is no way to switch an optional dep on"
        );
        assert_eq!(
            activated_in(
                r#"
                [package]
                name = "p"
                [features]
                default = ["a"]
                a = ["b"]
                b = ["a", "serde"]
                [dependencies]
                serde = { version = "1", optional = true }
                "#
            ),
            vec!["serde".to_string()],
            "a -> b -> a must not loop"
        );
    }

    /// #1302 — the wiring, through `read()`.
    ///
    /// The unit tests above prove the closure walk is right. They do
    /// not prove anything calls it, and a resolver that is never
    /// reached looks exactly like one that found nothing. This drives
    /// the real entry point with `WAYBILL_OFFLINE` set, which is the
    /// branch where the subprocess is skipped outright (#771) and the
    /// reader previously had no evidence at all.
    ///
    /// Shape is starship's: two optional deps activated by `default`,
    /// one gated behind a feature that is not.
    #[test]
    fn read_derives_activation_from_the_manifest_when_offline() {
        let mut g = waybill_catalog::env_guard::EnvGuard::acquire();
        g.set("WAYBILL_OFFLINE", "1");

        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("Cargo.toml"),
            r#"
[package]
name = "app"
version = "0.1.0"

[features]
default = ["battery", "notify"]
battery = ["starship-battery"]
config-schema = ["schemars"]
notify = ["notify-rust"]

[dependencies]
notify-rust = { version = "4", optional = true }
starship-battery = { version = "0.11", optional = true }
schemars = { version = "1", optional = true }
"#,
        )
        .unwrap();
        std::fs::write(
            dir.path().join("Cargo.lock"),
            r#"
version = 3

[[package]]
name = "app"
version = "0.1.0"
dependencies = ["notify-rust", "schemars", "starship-battery"]

[[package]]
name = "notify-rust"
version = "4.18.1"
source = "registry+https://github.com/rust-lang/crates.io-index"

[[package]]
name = "starship-battery"
version = "0.11.1"
source = "registry+https://github.com/rust-lang/crates.io-index"

[[package]]
name = "schemars"
version = "1.2.2"
source = "registry+https://github.com/rust-lang/crates.io-index"
"#,
        )
        .unwrap();

        let out = read(
            dir.path(),
            false,
            &waybill_catalog::exclude_path::ExclusionSet::new_empty(),
        )
        .unwrap();
        let scope_of = |name: &str| {
            out.entries
                .iter()
                .find(|e| e.name == name)
                .unwrap_or_else(|| panic!("{name} present in {:?}", out.entries))
                .lifecycle_scope
        };

        assert_eq!(
            scope_of("notify-rust"),
            Some(LifecycleScope::Runtime),
            "`notify` is a default feature, so notify-rust ships — this is the \
             half the pre-#1272 behaviour got wrong, excluding crates the \
             binary really contains"
        );
        assert_eq!(
            scope_of("starship-battery"),
            Some(LifecycleScope::Runtime),
            "`battery` is a default feature too"
        );
        assert_eq!(
            scope_of("schemars"),
            Some(LifecycleScope::Optional),
            "`config-schema` is NOT in `default`, so schemars does not ship. \
             Without the manifest resolver this was Runtime: the whole point \
             of the change, and the assertion that fails if nothing calls it"
        );

        let marker = out
            .entries
            .iter()
            .find(|e| e.name == "schemars")
            .and_then(|e| e.extra_annotations.get("waybill:cargo-activation-evidence"))
            .cloned();
        assert_eq!(
            marker, None,
            "#1300's absence marker must disappear once there is evidence; \
             leaving it would tell a consumer the classification was a default \
             when it was a finding"
        );
    }

    /// #1302 — the completeness predicate refuses the shapes where
    /// "not in the closure" is not evidence of anything.
    ///
    /// A multi-member workspace can activate one member's optional
    /// feature from another member's `features = [...]`, which this
    /// manifest-only view cannot see. Asserting inactivity there would
    /// reintroduce #1272's false negatives while looking like evidence.
    #[test]
    fn completeness_predicate_admits_only_the_single_package_shape() {
        let single: CargoTomlSections = {
            let parsed: toml::Value =
                toml::from_str("[package]\nname = \"p\"\n").unwrap();
            let mut sections = CargoTomlSections::default();
            sections.root_names.insert("p".to_string());
            sections.declares_workspace_members = parsed
                .get("workspace")
                .and_then(|v| v.as_table())
                .map(|t| t.contains_key("members"))
                .unwrap_or(false);
            sections
        };
        assert!(
            manifest_activation_is_complete(1, &single),
            "one manifest declaring a package and no members is the provable case"
        );
        assert!(
            !manifest_activation_is_complete(2, &single),
            "a second manifest can activate the first's optionals unseen"
        );

        let mut with_members = single.clone();
        with_members.declares_workspace_members = true;
        assert!(
            !manifest_activation_is_complete(1, &with_members),
            "`[workspace] members` means members exist whether or not this \
             lockfile's discovery returned them"
        );

        let mut virtual_ws = single.clone();
        virtual_ws.root_names.clear();
        assert!(
            !manifest_activation_is_complete(1, &virtual_ws),
            "a virtual manifest has no package, so it has no default closure \
             that could be the build"
        );
    }

    /// #1300 — the C199 `waybill:cargo-activation-evidence` value for
    /// `shipped` (declared optional) and `shipped-core` (not declared
    /// optional anywhere), under one activation state.
    ///
    /// Returning both is what makes the assertions below non-vacuous:
    /// a bug that annotated every component, or none, is visible in
    /// the pair where it is invisible in either alone.
    fn evidence_annotation_under(
        activation: &FeatureActivation,
    ) -> (Option<String>, Option<String>) {
        let dir = tempfile::tempdir().unwrap();
        let path = optional_dep_lockfile(dir.path());
        let doc = parse_lockfile_doc(&path).unwrap().unwrap();
        let prod = compute_cargo_prod_set(&doc, &HashSet::from(["app".to_string()]));
        let optional_names = HashSet::from(["shipped".to_string()]);
        let entries = parse_lockfile(
            &path,
            &prod,
            &HashSet::new(),
            &optional_names,
            activation,
            &HashSet::from(["app".to_string()]),
        )
        .unwrap();
        let marker_of = |name: &str| -> Option<String> {
            entries
                .iter()
                .find(|e| e.name == name)
                .unwrap_or_else(|| panic!("{name} present in {entries:?}"))
                .extra_annotations
                .get("waybill:cargo-activation-evidence")
                .and_then(|v| v.as_str())
                .map(str::to_string)
        };
        (marker_of("shipped"), marker_of("shipped-core"))
    }

    /// #1300 — each no-evidence cause reaches the document under its
    /// own name.
    ///
    /// The three are distinguished because they ask different things
    /// of whoever reads the document: `--offline` was a choice, a
    /// missing manifest is a property of the tree, and a failed
    /// subprocess is an environment defect to go and fix. Collapsing
    /// them to one "no evidence" string would make the artifact unable
    /// to tell an operator which.
    #[test]
    fn each_no_evidence_cause_names_itself_in_the_document() {
        for (reason, expected) in [
            (NoEvidenceReason::NoManifest, "absent-no-manifest"),
            (NoEvidenceReason::Offline, "absent-offline"),
            (
                NoEvidenceReason::CargoMetadataFailed,
                "absent-cargo-metadata-failed",
            ),
            (NoEvidenceReason::NoHostCache, "absent-no-cargo-host-cache"),
        ] {
            let (shipped, core) =
                evidence_annotation_under(&FeatureActivation::Unknown(reason));
            assert_eq!(
                shipped.as_deref(),
                Some(expected),
                "{reason:?} must reach the document as `{expected}`"
            );
            assert_eq!(
                core, None,
                "`shipped-core` is not declared optional anywhere, so its \
                 Runtime classification has nothing to do with activation \
                 evidence and must carry no marker ({reason:?})"
            );
        }
    }

    /// #1300's negative control: with evidence, no marker.
    ///
    /// Without this the test above passes just as well against an
    /// implementation that annotates unconditionally, which would
    /// assert the opposite of what C199 means — that every cargo
    /// `Runtime` is unverified.
    ///
    /// Both halves of `Known` are covered, because they take different
    /// branches. `Known(["shipped"])` activates it, so it lands in the
    /// same `Runtime` arm the marker is emitted from and is the case
    /// that could regress. `Known([])` knows it is inactive, so it
    /// classifies `Optional` and never reaches that arm.
    #[test]
    fn evidence_present_emits_no_absence_marker() {
        let activated =
            FeatureActivation::Known(ActivatedSet::Names(HashSet::from(["shipped".to_string()])));
        assert_eq!(
            evidence_annotation_under(&activated),
            (None, None),
            "`shipped` is Runtime because the resolved feature set activates \
             it — a finding, not a default, so there is no absence to report"
        );

        let nothing_activated = FeatureActivation::Known(ActivatedSet::Names(HashSet::new()));
        assert_eq!(
            evidence_annotation_under(&nothing_activated),
            (None, None),
            "`Known([])` is evidence that nothing is activated: `shipped` \
             classifies Optional with its C122 marker and must not also claim \
             its evidence was absent"
        );
    }

    fn classify_under(
        activation: &FeatureActivation,
    ) -> (Option<LifecycleScope>, Option<LifecycleScope>) {
        let dir = tempfile::tempdir().unwrap();
        let path = optional_dep_lockfile(dir.path());
        let doc = parse_lockfile_doc(&path).unwrap().unwrap();
        let prod = compute_cargo_prod_set(&doc, &HashSet::from(["app".to_string()]));
        let optional_names = HashSet::from(["shipped".to_string()]);
        let entries = parse_lockfile(
            &path,
            &prod,
            &HashSet::new(),
            &optional_names,
            activation,
            &HashSet::from(["app".to_string()]),
        )
        .unwrap();
        let scope_of = |name: &str| {
            entries
                .iter()
                .find(|e| e.name == name)
                .unwrap_or_else(|| panic!("{name} present in {entries:?}"))
                .lifecycle_scope
        };
        (scope_of("shipped"), scope_of("shipped-core"))
    }

    /// #1272: with no activation evidence, a declared-optional
    /// dependency must classify `Runtime`, not `Optional`.
    ///
    /// This is the defect's direction. `--offline` skips the cargo
    /// metadata subprocess (#771) and a cold registry cache fails it,
    /// so this is the common path, not an edge case — and under it
    /// `rust-ripgrep` emitted `scope: "excluded"` for three
    /// dependencies the binary ships.
    #[test]
    fn unknown_activation_classifies_a_declared_optional_dep_runtime() {
        let (shipped, core) = classify_under(&FeatureActivation::Unknown(NoEvidenceReason::CargoMetadataFailed));
        assert_eq!(
            shipped,
            Some(LifecycleScope::Runtime),
            "with no activation evidence a declared-optional dep must not be \
             asserted non-runtime; that assertion is a false negative for every \
             downstream scanner"
        );
        assert_eq!(
            core,
            Some(LifecycleScope::Runtime),
            "its exclusive transitive follows it"
        );
    }

    /// The control, and the reason [`FeatureActivation`] exists rather
    /// than an `Option`-free set: `Known` with an empty set is real
    /// evidence that nothing is activated, and must still classify
    /// `Optional`.
    ///
    /// Without this test, `treats_as_activated` could return `true`
    /// unconditionally and nothing above would notice — the fix would
    /// have deleted the branch rather than gated it.
    #[test]
    fn known_empty_activation_still_classifies_it_optional() {
        let (shipped, _core) = classify_under(&FeatureActivation::Known(ActivatedSet::Names(HashSet::new())));
        assert_eq!(
            shipped,
            Some(LifecycleScope::Optional),
            "an empty Known set is evidence, not absence of evidence"
        );
    }

    /// m205 US1 at unit level: named in the activation set, so it
    /// ships, so `Runtime`.
    #[test]
    fn known_activation_naming_the_dep_classifies_it_runtime() {
        let (shipped, _core) = classify_under(&FeatureActivation::Known(ActivatedSet::Names(
            HashSet::from(["shipped".to_string()]),
        )));
        assert_eq!(shipped, Some(LifecycleScope::Runtime));
    }

    /// #1429 — `cargo metadata` evidence matches the Cargo.lock
    /// version, not just the name. The lockfile holds `shipped 1.0.0`;
    /// evidence that `shipped 2.0.0` is activated says nothing about it.
    #[test]
    fn package_activation_matches_the_lockfile_version() {
        let packages = |version: &str| {
            FeatureActivation::Known(ActivatedSet::Packages(HashSet::from([(
                "shipped".to_string(),
                version.to_string(),
            )])))
        };
        assert_eq!(classify_under(&packages("1.0.0")).0, Some(LifecycleScope::Runtime));
        assert_eq!(
            classify_under(&packages("2.0.0")).0,
            Some(LifecycleScope::Optional),
            "another version of the crate being activated must not activate this one"
        );
    }

    /// The shape `cargo metadata --format-version 1` emitted (cargo
    /// 1.98.1) for a manifest with a hyphenated optional dep and a
    /// renamed one, both in `default`, plus a crate pulled in at a second
    /// version transitively — the fixtures of
    /// `tests/cargo_activated_dep_identity.rs`, combined. Ids shortened,
    /// fields trimmed; as observed, `packages[]` holds only what the
    /// resolve activated.
    const METADATA_1429: &str = r#"{
      "packages": [
        {"id": "path+file:///ws#probe@0.1.0", "name": "probe", "version": "0.1.0"},
        {"id": "registry+crates-io#waybill-fixture-hy@1.0.0", "name": "waybill-fixture-hy", "version": "1.0.0"},
        {"id": "registry+crates-io#waybill-fixture-real@1.0.0", "name": "waybill-fixture-real", "version": "1.0.0"},
        {"id": "registry+crates-io#waybill-fixture-mid@1.0.0", "name": "waybill-fixture-mid", "version": "1.0.0"},
        {"id": "registry+crates-io#waybill-fixture-dup@1.0.0", "name": "waybill-fixture-dup", "version": "1.0.0"}
      ],
      "resolve": {"nodes": [
        {"id": "path+file:///ws#probe@0.1.0", "deps": [
          {"name": "waybill_fixture_hy", "pkg": "registry+crates-io#waybill-fixture-hy@1.0.0"},
          {"name": "alias", "pkg": "registry+crates-io#waybill-fixture-real@1.0.0"},
          {"name": "waybill_fixture_mid", "pkg": "registry+crates-io#waybill-fixture-mid@1.0.0"}
        ]},
        {"id": "registry+crates-io#waybill-fixture-mid@1.0.0", "deps": [
          {"name": "waybill_fixture_dup", "pkg": "registry+crates-io#waybill-fixture-dup@1.0.0"}
        ]}
      ]}
    }"#;

    /// #1429 — the set is keyed by package identity, not by the
    /// library name `deps[].name` carries.
    #[test]
    fn metadata_activation_is_keyed_by_package_not_library_name() {
        let metadata: serde_json::Value = serde_json::from_str(METADATA_1429).unwrap();
        let activated = activated_packages_from_metadata(&metadata).unwrap();
        let pair = |n: &str, v: &str| (n.to_string(), v.to_string());
        assert_eq!(
            activated,
            HashSet::from([
                pair("waybill-fixture-hy", "1.0.0"),
                pair("waybill-fixture-real", "1.0.0"),
                pair("waybill-fixture-mid", "1.0.0"),
                pair("waybill-fixture-dup", "1.0.0"),
            ]),
            "hyphens kept, the rename `alias` resolved to its package, and \
             the workspace root absent because nothing depends on it"
        );
    }

    /// A dependency id `packages[]` cannot resolve is a failure, not a
    /// silent omission: an omitted dependency classifies as inactive,
    /// which is the false-negative direction, whereas a failure takes
    /// the no-evidence fallback.
    #[test]
    fn unresolvable_package_id_is_a_failure_not_an_omission() {
        let mut metadata: serde_json::Value = serde_json::from_str(METADATA_1429).unwrap();
        metadata["packages"].as_array_mut().unwrap().remove(1);
        let err = activated_packages_from_metadata(&metadata).unwrap_err();
        assert!(
            matches!(
                &err,
                CargoMetadataResolveFailure::UnresolvedPackageId { id }
                    if id == "registry+crates-io#waybill-fixture-hy@1.0.0"
            ),
            "got {err:?}"
        );
    }

    /// #1778 — which members of a manifest-less lock become its roots.
    #[test]
    fn i1778_lockfile_roots_are_unreferenced_sourceless_members() {
        let pkg = |name: &str, version: &str, source: Option<&str>, deps: &[&str]| CargoPackage {
            name: name.to_string(),
            version: version.to_string(),
            source: source.map(str::to_string),
            checksum: None,
            dependencies: deps.iter().map(|s| s.to_string()).collect(),
        };
        let reg = Some("registry+https://github.com/rust-lang/crates.io-index");
        let mut entries: Vec<PackageDbEntry> = [
            // Two versions of a path crate, so the lock names them
            // `name version` (m087); each has a dependent.
            pkg("tool", "0.1.0", None, &["pathdep 0.1.0", "shared 2.0.0"]),
            pkg("pathdep", "0.1.0", None, &["shared 1.0.0"]),
            pkg("pathdep", "0.2.0", None, &[]),
            pkg("shared", "1.0.0", reg, &[]),
            pkg("shared", "2.0.0", reg, &[]),
            // A registry crate nothing depends on is still not first-party.
            pkg("stray", "1.0.0", reg, &[]),
            // A second unreferenced sourceless member is a second root.
            pkg("other-tool", "0.2.0", None, &["pathdep 0.2.0", "lone"]),
            // A bare-named dependency.
            pkg("lone", "1.0.0", None, &[]),
        ]
        .iter()
        .filter_map(|p| package_to_entry(p, "/x/Cargo.lock"))
        .collect();
        mark_lockfile_roots(&mut entries);
        let roots: Vec<String> = entries
            .iter()
            .filter(|e| e.extra_annotations.get("waybill:component-role").and_then(|v| v.as_str()) == Some("main-module"))
            .map(|e| format!("{}@{}", e.name, e.version))
            .collect();
        assert_eq!(roots, vec!["tool@0.1.0", "other-tool@0.2.0"]);
        for e in &entries {
            let marked = e.extra_annotations.get("waybill:membership-source").and_then(|v| v.as_str());
            let is_root = roots.contains(&format!("{}@{}", e.name, e.version));
            assert_eq!(marked, is_root.then_some(LOCKFILE_WITHOUT_MANIFEST), "{}", e.name);
        }
    }
}
