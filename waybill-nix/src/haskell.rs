//! Milestone 143 — Haskell ecosystem reader.
//!
//! Discovers Haskell projects via five input artifacts:
//!
//! - `cabal.project.freeze` (cabal-install line-format pinned constraints) —
//!   source-tier per FR-002. Regex-extracted exact-pin entries
//!   (`<name> ==<version>`); flag toggles (`<name> +<flag>`) skipped; range
//!   constraints emit as design-tier with `waybill:requirement-range`.
//!
//! - `stack.yaml.lock` (YAML, Stack 2.1+) — source-tier per FR-003.
//!   Parsed via `serde_yaml` with Q3-style content-shape gate (top-level
//!   `snapshots:` array required). Schema-v1 covers the dominant production
//!   case circa 2026; `extra-deps` Hackage entries emit as
//!   `pkg:hackage/<name>@<version>`; git-source extra-deps warn-and-skip
//!   (deferred to v1.1).
//!
//! - `stack.yaml` (YAML) — resolver identifier source for the Stack
//!   snapshot placeholder per FR-005. Even when `stack.yaml.lock` is
//!   absent, `stack.yaml`'s `resolver:` field drives the snapshot
//!   placeholder emission (with `@unspecified` version when no lockfile
//!   SHA available).
//!
//! - `cabal.project` (cabal-DSL) — multi-package detection signal per
//!   FR-001, AND the authority on which `*.cabal` files belong to the
//!   project (issue #1032).
//!
//!   This reverses research §R7, which took the file as a presence-only
//!   signal and let the filesystem walk claim every `*.cabal` it found.
//!   `haskell-language-server` carries 75 of them: 6 that `cabal.project`
//!   declares, a CI helper, and 68 test fixtures. Emitting all of them put
//!   33 coordinates in the document that exist on no registry, and 4 that
//!   collide with real package names while carrying a fixture's version.
//!   The `packages:` field is the project's own statement of what it
//!   builds, so it is now read and honoured.
//!
//! - `*.cabal` (per-package Cabal-DSL descriptor) — main-module
//!   emission source per FR-013 + design-tier fallback per FR-007.
//!   Multi-stanza extraction (library / executable / test-suite /
//!   benchmark / foreign-library) drives the Q2 main-module `depends`
//!   union with per-stanza `lifecycle-scope` tagging (runtime vs
//!   development); most-binding scope wins on name collision.
//!
//! Five source discriminators per FR-004 + FR-005:
//!
//! - **`hackage-freeze`** — from `cabal.project.freeze` exact-pin entries.
//!   PURL `pkg:hackage/<lc-name>@<version>`.
//! - **`hackage-stack-lock`** — from `stack.yaml.lock` explicit extra-deps.
//!   PURL `pkg:hackage/<lc-name>@<version>` (Stack publishes via Hackage).
//! - **`hackage-snapshot`** — Stackage placeholder per FR-005. PURL
//!   `pkg:generic/stackage-<resolver>@<sha-or-unspecified>` for
//!   `lts-*`/`nightly-*`; `pkg:generic/<resolver>@<sha-or-unspecified>`
//!   for `ghc-*` resolvers (GHC-only, no Stackage bundle).
//! - **`hackage-cabal-design`** — design-tier fallback from `*.cabal`
//!   `build-depends:` when no lockfile present.
//! - **`hackage-main-module`** — per-package main-module from `*.cabal`'s
//!   `name:` + `version:` keywords.
//!
//! Three Q-clarifications drive the design:
//!
//! - **Q1 (GHC-stdlib annotation, FR-014)**: hardcoded ~22-name boot-library
//!   allowlist (`base`, `text`, `bytestring`, `containers`, etc.) emits
//!   `waybill:ghc-stdlib = "true"` on matching components. Informational
//!   — does NOT gate emission. Mirrors milestone-141 OTP-stdlib pattern.
//!
//! - **Q2 (multi-stanza union)**: main-module `depends` unions ALL stanzas'
//!   `build-depends:` (library + executable + test-suite + benchmark +
//!   build-tool-depends) with per-stanza `waybill:lifecycle-scope`
//!   (runtime vs development); most-binding scope wins on name collision.
//!
//! - **Q3 (Hpack detect-and-warn, FR-015)**: when `package.yaml` is found
//!   alongside a generated-by-Hpack `*.cabal` (header-regex match), emit
//!   `tracing::warn!` recommending regeneration. Reader does NOT parse
//!   `package.yaml` directly — avoids second-source-of-truth complexity.
//!
//! `waybill:source-type` value-set follows the milestone-122/137-142
//! prefixed convention with the `hackage-` prefix.
//!
//! Zero new Cargo dependencies — reuses workspace `regex`, `serde_yaml`,
//! `serde_json`, `tracing`, `anyhow`.

// Milestone 1273 (#1278) — the hpack `package.yaml` reader. A sibling module
// rather than more of this file, which is already past 3000 lines; the split
// follows `nix/haskell_packages/`, where parsing, caching, the closure and
// boot libraries each own a file under one module.
mod hpack;
pub mod nix_refs;
pub mod stack_compiler;

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use regex::Regex;
use serde::Deserialize;

use waybill_common::resolution::LifecycleScope;
use waybill_common::types::purl::{encode_purl_segment, Purl};
use waybill_common::types::license::SpdxExpression;

use waybill_catalog::exclude_path::ExclusionSet;
use waybill_catalog::entry::PackageDbEntry;

// Milestone 664 US1 T032: shared-walker migration types.
use waybill_catalog::walk_registry::{
    globset_from_patterns, ReaderId, ReaderRegistration, ReaderRegistryBuilder,
    SharedWalker, SharedWalkerContext,
};
use std::sync::{Arc, Mutex};

const MAX_HASKELL_WALK_DEPTH: usize = 12;

/// Milestone 664 US1 T032: per-scan state passed via
/// `ReaderRegistration.state`. Accumulates discovered paths during the
/// shared walker's traversal; the post-walker `finalize()` step reads
/// these vectors and runs the existing parse-and-emit pipeline
/// (Phases B–G of the pre-milestone `read()`).
#[derive(Default, Debug)]
pub struct HaskellDiscoveredPaths {
    pub cabal_paths: Vec<PathBuf>,
    pub freeze_paths: Vec<PathBuf>,
    pub cabal_project_paths: Vec<PathBuf>,
    pub stack_lock_paths: Vec<PathBuf>,
    pub stack_yaml_paths: Vec<PathBuf>,
    pub package_yaml_paths: Vec<PathBuf>,
}

/// Per-file callback invoked by the shared walker. Dispatches by basename
/// into the appropriate Vec in the reader's state. Mutex-guarded so this
/// is future-compatible with reader parallelism (FR-012's post-milestone
/// follow-on).
fn on_haskell_file(path: &Path, ctx: &SharedWalkerContext<'_>) {
    let Some(state) = ctx.state::<Mutex<HaskellDiscoveredPaths>>(ReaderId::HASKELL) else {
        return;
    };
    let Some(name) = path.file_name().and_then(|s| s.to_str()) else {
        return;
    };
    // Mutex-lock recovery: if a prior reader panicked while holding the
    // lock (contract C4), take the poison and continue.
    let mut guard = match state.lock() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    };
    // Match by exact basename first, then fall through to *.cabal
    // extension. Basenames are mutually exclusive by construction; the
    // *.cabal branch cannot match any exact-name basename because none
    // of them end in `.cabal`.
    match name {
        "cabal.project.freeze" => guard.freeze_paths.push(path.to_path_buf()),
        "cabal.project" => guard.cabal_project_paths.push(path.to_path_buf()),
        "stack.yaml.lock" => guard.stack_lock_paths.push(path.to_path_buf()),
        "stack.yaml" => guard.stack_yaml_paths.push(path.to_path_buf()),
        "package.yaml" => guard.package_yaml_paths.push(path.to_path_buf()),
        _ => {
            if path.extension().and_then(|e| e.to_str()) == Some("cabal") {
                guard.cabal_paths.push(path.to_path_buf());
            }
        }
    }
}

fn parse_summary_json(s: &HaskellParseSummary) -> serde_json::Value {
    serde_json::json!({
        "skipped_entries": s.skipped_entries,
        "hpack_read": s.hpack_read,
        "hpack_unread": s.hpack_unread,
        "root_declared_member_dirs": s.root_declared_member_dirs,
    })
}

/// Spec 1690: the reader's parse summary as a document fact. One per scan
/// (the archive merge keeps the parent's).
pub static PARSE_SUMMARY: waybill_catalog::facts::FactDecl<HaskellParseSummary> =
    waybill_catalog::facts::FactDecl {
        id: "haskell-parse-summary",
        rule: waybill_catalog::facts::Rule::KeepFirst,
        to_json: Some(parse_summary_json),
    };

/// Spec 1722: the parse summary as a document fact. Its rows: C162 (the
/// skipped entries), then C200 when a `package.yaml` was seen. The
/// project-discovery pass amends C200, and each format's graph completeness
/// reads `hpack_unread`, both through the set. An archive member's is
/// dropped and counted (spec 1683's rule).
pub static PARSE_SUMMARY_DOC: waybill_catalog::facts::DocumentFact<HaskellParseSummary> =
    waybill_catalog::facts::DocumentFact {
        id: "haskell-parse-summary",
        keys: &["waybill:cabal-entries-skipped", "waybill:hpack-read-outcome"],
        rows: parse_summary_rows,
        across: waybill_catalog::facts::Across::ParentOnly,
        rebase: None,
    };

fn parse_summary_rows(summary: &HaskellParseSummary) -> Vec<waybill_catalog::facts::Row> {
    use waybill_catalog::facts::Row;
    let mut rows = vec![Row::new("waybill:cabal-entries-skipped", serde_json::json!(summary.skipped_entries.to_string()))];
    if let Some(v) = summary.hpack_read.as_ref() {
        rows.push(Row::new("waybill:hpack-read-outcome", serde_json::json!(v.to_string())));
    }
    rows
}

/// Spec 1689: this reader as a cataloger. The one way it is run.
pub struct HaskellCataloger;

impl waybill_catalog::catalog::Cataloger for HaskellCataloger {
    fn tags(&self) -> &'static [waybill_catalog::catalog::Tag] {
        use waybill_catalog::catalog::Tag::{Ecosystem, Evidence, Tier};
        &[Ecosystem("hackage"), Tier("design"), Tier("source"), Evidence("lockfile"), Evidence("manifest")]
    }

    fn id(&self) -> waybill_catalog::catalog::CatalogerId {
        waybill_catalog::walk_registry::ReaderId::HASKELL
    }

    fn covers(&self) -> &'static [&'static str] {
        &["hackage"]
    }

    fn registration(
        &self,
        _ctx: &waybill_catalog::catalog::CatalogContext<'_>,
    ) -> anyhow::Result<waybill_catalog::walk_registry::ReaderRegistration> {
        registration()
    }

    fn finalize(
        &self,
        ctx: &waybill_catalog::catalog::CatalogContext<'_>,
        registration: &waybill_catalog::walk_registry::ReaderRegistration,
    ) -> Result<waybill_catalog::catalog::CatalogOutput, waybill_catalog::catalog::CatalogError> {
        let (entries, summary) = finalize(ctx.root, extract_paths(registration), ctx.include_dev, ctx.exclude_set);
        let output = waybill_catalog::catalog::CatalogOutput::from_entries(entries);
        Ok(match summary {
            Some(summary) => output.with_fact(&PARSE_SUMMARY, summary),
            None => output,
        })
    }
}

/// Build the `ReaderRegistration` for this reader. Called from
/// `read_all` (or from `build_and_run` for the coexistence-period
/// standalone shortcut).
fn registration() -> anyhow::Result<ReaderRegistration> {
    let patterns = globset_from_patterns(&[
        "**/*.cabal",
        "**/cabal.project",
        "**/cabal.project.freeze",
        "**/stack.yaml",
        "**/stack.yaml.lock",
        "**/package.yaml",
    ])?;
    Ok(ReaderRegistration {
        reader_id: ReaderId::HASKELL,
        state: Some(Arc::new(Mutex::new(HaskellDiscoveredPaths::default()))),
        patterns,
        on_file: Some(on_haskell_file),
        on_dir: None,
        descend_into: None,
    })
}

/// Extract the accumulated per-scan state from a haskell `ReaderRegistration`
/// after the shared walker has run. The registration is left with an
/// empty `HaskellDiscoveredPaths` (via `std::mem::take`) so calling this
/// twice is safe (second call returns empty).
fn extract_paths(registration: &ReaderRegistration) -> HaskellDiscoveredPaths {
    let Some(state_arc) = registration.state.as_ref() else {
        return HaskellDiscoveredPaths::default();
    };
    let Some(mutex) = state_arc.downcast_ref::<Mutex<HaskellDiscoveredPaths>>() else {
        return HaskellDiscoveredPaths::default();
    };
    let mut guard = match mutex.lock() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    };
    std::mem::take(&mut *guard)
}

/// Coexistence-period entry point — build a mini-registry containing
/// only this reader, run the shared walker, and finalize. Direct
/// drop-in replacement for the legacy `read(rootfs, include_dev,
/// exclude_set)` call from `read_all`.
///
/// **Post-T033**: `read_all` uses the consolidated shared walker
/// (`run_shared_walker_pilot`) rather than per-reader `build_and_run`.
/// This fn is retained as a coexistence-period shortcut for tests +
/// future single-reader debugging; `#[allow(dead_code)]` suppresses
/// the not-called-anywhere warning.
#[allow(dead_code)]
pub fn build_and_run(
    rootfs: &Path,
    include_dev: bool,
    exclude_set: &ExclusionSet,
) -> Vec<PackageDbEntry> {
    let reg = match registration() {
        Ok(r) => r,
        Err(err) => {
            tracing::warn!(
                target: "waybill::scan_fs::package_db::haskell",
                error = %err,
                "haskell: registration() failed — falling back to empty output",
            );
            return Vec::new();
        }
    };
    let registry = match ReaderRegistryBuilder::new().register(reg).build() {
        Ok(r) => r,
        Err(err) => {
            tracing::warn!(
                target: "waybill::scan_fs::package_db::haskell",
                error = %err,
                "haskell: ReaderRegistryBuilder::build() failed — falling back to empty output",
            );
            return Vec::new();
        }
    };
    let mut walker = SharedWalker::new(rootfs, &registry, exclude_set)
        .with_max_depth(MAX_HASKELL_WALK_DEPTH);
    walker.run();
    let _ = walker.finish();

    // Extract accumulated paths. Registry outlives `walker.finish()`
    // (the walker only borrows `&registry`), so this is safe.
    let haskell_reg = registry
        .registrations()
        .iter()
        .find(|r| r.reader_id == ReaderId::HASKELL)
        .expect("haskell registration must be present — we just registered it");
    let paths = extract_paths(haskell_reg);

    finalize(rootfs, paths, include_dev, exclude_set).0
}


/// Hardcoded GHC boot-library allowlist per Q1 + FR-014. Allowlisted
/// entries emit as regular `pkg:hackage/<name>@<version>` components AND
/// additionally carry `waybill:ghc-stdlib = "true"`. The annotation is
/// informational — it does NOT gate emission; non-allowlisted entries
/// emit identically except for the additional property. Mirrors the
/// milestone-141 OTP-stdlib pattern.
const GHC_STDLIB_ALLOWLIST: &[&str] = &[
    "base",
    "ghc-prim",
    "template-haskell",
    "integer-gmp",
    "integer-simple",
    "array",
    "bytestring",
    "containers",
    "deepseq",
    "directory",
    "filepath",
    "ghc",
    "mtl",
    "parsec",
    "pretty",
    "process",
    "stm",
    "text",
    "time",
    "transformers",
    "unix",
    "Win32",
];

fn should_skip_descent(name: &str) -> bool {
    matches!(
        name,
        ".git"
            | ".svn"
            | ".hg"
            | "dist-newstyle"
            | "dist"
            | ".stack-work"
            | "node_modules"
            | "target"
            | "_build"
            | ".idea"
            | ".vscode"
    )
}

// -----------------------------------------------------------------------
// Types (T003 + data-model §2)
// -----------------------------------------------------------------------

#[derive(Debug, Clone)]
#[allow(dead_code)]
enum CabalFreezeEntry {
    ExactPin {
        name: String, // lowercased
        version: String,
        /// Spec 1665 (#1736): the `cabal.project.freeze` that pinned it.
        source: PathBuf,
    },
    RangeConstraint {
        name: String,
        range: String, // raw range string preserved verbatim
    },
}

#[derive(Debug, Clone)]
#[allow(dead_code)]
struct StackLockEntry {
    name: String,
    version: String,
    /// Spec 1665 (#1736): the `stack.yaml.lock` that pinned it.
    source: PathBuf,
}

#[derive(Debug, Clone)]
struct StackSnapshot {
    id: SnapshotId,
    sha256: Option<String>,
    /// The lock file or `stack.yaml` that named it (spec 1663 FR-004).
    source: PathBuf,
}

/// What a snapshot is called (spec 1663, research R3–R5).
#[derive(Debug, Clone, PartialEq, Eq)]
enum SnapshotId {
    /// A resolver name: `lts-18.8`, `nightly-2024-05-07`, `ghc-9.6.5`, or a
    /// custom snapshot file named as `resolver:` in `stack.yaml`.
    Resolver(String),
    /// A URL outside the stackage-snapshots layout.
    Url(String),
}

/// Spec 1663 research R3: a stackage-snapshots path, matched on its last
/// segments whatever the host or ref. The repository's paths are not
/// zero-padded (`nightly/2024/5/7.yaml`, measured), Stack's resolver names
/// are (`nightly-2024-05-07`). Every part must be all digits.
fn stackage_name_from_url(url: &str) -> Option<String> {
    let path = url.split(['?', '#']).next().unwrap_or(url);
    let segs: Vec<&str> = path.trim_end_matches('/').rsplit('/').take(4).collect();
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let file = segs.first()?.strip_suffix(".yaml")?;
    match segs.as_slice() {
        [_, major, "lts", ..] if digits(major) && digits(file) => Some(format!("lts-{major}.{file}")),
        [_, month, year, "nightly"] if digits(year) && digits(month) && digits(file) => {
            let (m, d) = (month.parse::<u32>().ok()?, file.parse::<u32>().ok()?);
            Some(format!("nightly-{year}-{m:02}-{d:02}"))
        }
        _ => None,
    }
}

/// Spec 1663 research R5: `original` first (what the project wrote), then
/// `completed.url`. A URL in the stackage layout is named as its resolver
/// (FR-001, FR-002); any other URL keeps the URL (FR-003). `None` when
/// neither says anything: no snapshot is invented, and none is `unknown`.
fn snapshot_identity(original: Option<&StackSnapshotOriginal>, completed_url: Option<&str>) -> Option<SnapshotId> {
    let from_url = |u: &str| stackage_name_from_url(u).map(SnapshotId::Resolver).unwrap_or_else(|| SnapshotId::Url(u.to_string()));
    let nonempty = |s: &String| !s.trim().is_empty();
    match original {
        Some(StackSnapshotOriginal::Resolver(r)) if nonempty(r) => Some(SnapshotId::Resolver(r.trim().to_string())),
        Some(StackSnapshotOriginal::Map { resolver: Some(r), .. }) if nonempty(r) => Some(SnapshotId::Resolver(r.trim().to_string())),
        Some(StackSnapshotOriginal::Map { url: Some(u), .. }) if nonempty(u) => Some(from_url(u.trim())),
        _ => completed_url.map(str::trim).filter(|u| !u.is_empty()).map(from_url),
    }
}

/// Which file a `CabalManifest` was read from (milestone 1273, FR-002).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum ManifestOrigin {
    /// A `*.cabal` file.
    #[default]
    Cabal,
    /// An hpack `package.yaml`, lowered by `hpack::read_manifest`.
    Hpack,
}

#[derive(Debug, Clone, Default)]
struct CabalManifest {
    name: Option<String>,
    version: Option<String>,
    /// The project's own declared license (#954).
    ///
    /// Licenses otherwise reach a component only through enrichment, and the
    /// main module is the LOCAL project — usually not a published package, so
    /// there is no registry record to enrich from. If it is not read here it is
    /// absent from the document permanently, and "what is this licensed under"
    /// is among the first questions an SBOM is asked.
    license: Option<SpdxExpression>,
    stanzas: Vec<CabalStanza>,
    hpack_generated: bool,
    /// Milestone 1273 (FR-002) — which file this manifest was read FROM.
    ///
    /// The choice is recordable rather than implicit, so a suppressed
    /// `*.cabal` is distinguishable from one that was read, and no operator
    /// has to guess which of two files the document describes.
    origin: ManifestOrigin,
    /// Milestone 895 (FR-012a) — dependency entries in this file that could
    /// not be read. Carried on the manifest so the per-file figure survives
    /// to the scan-wide total without a side channel.
    skipped_entries: usize,
    /// Spec 1994 (#1339): a `package.yaml` read partly (a construct outside
    /// the modelled subset), so its declared dependencies may not all be in
    /// the document.
    partly_read: bool,
}

#[derive(Debug, Clone)]
#[allow(dead_code)]
struct CabalStanza {
    kind: StanzaKind,
    label: Option<String>,
    build_depends: Vec<DeclaredDep>,
    build_tool_depends: Vec<DeclaredDep>,
    /// Issue #955 — is this stanza built under the manifest's DEFAULT flag
    /// assignment?
    ///
    /// `false` ONLY when a `buildable: False` applies under the declared flag
    /// defaults. Every other case, including any condition this parser cannot
    /// evaluate, leaves it `true`: see [`stanza_default_buildable`].
    default_buildable: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StanzaKind {
    Library,
    Executable,
    TestSuite,
    Benchmark,
    ForeignLibrary,
}

#[derive(Debug, Clone)]
struct DeclaredDep {
    name: String,          // lowercased per Hackage casing convention
    range: Option<String>, // raw range string when present
    /// Milestone 895 (#891) — for a `build-tool-depends` entry, the
    /// executable named after the colon in `package:executable`.
    ///
    /// Modelled as a field rather than left inside `name` so the
    /// package-and-executable pair cannot flow into a package-name slot
    /// again: `hspec-discover:hspec-discover` was emitted as a Hackage
    /// package name, and no registry resolves it.
    executable: Option<String>,
    /// Every distinct constraint declared for this name across the file,
    /// sorted. A package declared in two stanzas with different constraints
    /// keeps both (FR-007); the identifier no longer distinguishes them.
    all_ranges: Vec<String>,
}

// -----------------------------------------------------------------------
// Q2 lifecycle-scope helpers (T005 + data-model §2.4)
// -----------------------------------------------------------------------

fn stanza_lifecycle_scope(kind: StanzaKind) -> LifecycleScope {
    match kind {
        StanzaKind::Library | StanzaKind::Executable | StanzaKind::ForeignLibrary => {
            LifecycleScope::Runtime
        }
        StanzaKind::TestSuite | StanzaKind::Benchmark => LifecycleScope::Development,
    }
}

/// Q2 most-binding-wins precedence: Runtime beats Development on name collision.
fn merge_scope(existing: LifecycleScope, new: LifecycleScope) -> LifecycleScope {
    match (existing, new) {
        (LifecycleScope::Runtime, _) | (_, LifecycleScope::Runtime) => LifecycleScope::Runtime,
        _ => LifecycleScope::Development,
    }
}

// -----------------------------------------------------------------------
// serde_yaml types for Stack lockfile (T007 + data-model §1.2 + §2.2)
// -----------------------------------------------------------------------

#[derive(Debug, Deserialize, Default)]
#[serde(default)]
#[allow(dead_code)]
struct StackYamlLock {
    snapshots: Vec<StackSnapshotYaml>,
    packages: Vec<StackPackageYaml>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(default)]
#[allow(dead_code)]
struct StackSnapshotYaml {
    completed: Option<StackSnapshotCompleted>,
    original: Option<StackSnapshotOriginal>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(default)]
#[allow(dead_code)]
struct StackSnapshotCompleted {
    sha256: Option<String>,
    size: Option<u64>,
    url: Option<String>,
}

/// Stack writes a snapshot pinned by name as a plain string
/// (`original: lts-24.35`) and one pinned by URL as a map
/// (`original: {url: …}`). Spec 1663 FR-000: the struct-only form rejected the
/// string, and with it the whole lock file.
#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum StackSnapshotOriginal {
    Resolver(String),
    Map {
        #[serde(default)]
        resolver: Option<String>,
        #[serde(default)]
        url: Option<String>,
    },
}

#[derive(Debug, Deserialize, Default)]
#[serde(default)]
#[allow(dead_code)]
struct StackPackageYaml {
    completed: Option<serde_yaml::Value>, // tolerate schema variations
    original: Option<StackPackageOriginal>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(default)]
#[allow(dead_code)]
struct StackPackageOriginal {
    hackage: Option<String>,
    // git/commit fields exist for git-source extra-deps but are out of
    // scope per research §R3 (warn-and-skip in v1).
    git: Option<String>,
}

/// `stack.yaml`'s top-level YAML (only `resolver:` field needed for FR-005
/// fallback when no `stack.yaml.lock` is present).
#[derive(Debug, Deserialize, Default)]
#[serde(default)]
#[allow(dead_code)]
struct StackYaml {
    resolver: Option<String>,
}

// -----------------------------------------------------------------------
// Regex helpers — all hoisted to module scope (T006 + research §R9)
// -----------------------------------------------------------------------

fn constraints_keyword_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"(?ms)^constraints:\s*(.+?)(?:^\w|\z)").expect("static constraints regex")
    })
}

fn exact_pin_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"^([A-Za-z][A-Za-z0-9-]*)\s+==\s*([0-9][0-9\.]*(?:-[A-Za-z0-9]+)?)$")
            .expect("static exact-pin regex")
    })
}

fn flag_toggle_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"^([A-Za-z][A-Za-z0-9-]*)\s+[+-]([A-Za-z][A-Za-z0-9_-]*)$")
            .expect("static flag-toggle regex")
    })
}

fn range_constraint_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"^([A-Za-z][A-Za-z0-9-]*)\s+(.+)$").expect("static range regex")
    })
}

fn cabal_name_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?mi)^name:\s*(\S+)").expect("static cabal-name regex"))
}

fn cabal_version_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?mi)^version:\s*(\S+)").expect("static cabal-version regex"))
}

/// `license:` in a `.cabal` file. Captures to end-of-line rather than `\S+`
/// because an SPDX expression contains spaces — `BSD-3-Clause OR Apache-2.0`
/// would otherwise be truncated to `BSD-3-Clause`, silently narrowing the
/// project's own licensing claim.
fn cabal_license_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?mi)^license:[ \t]*(\S[^\r\n]*)").expect("static cabal-license regex"))
}

fn cabal_stanza_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        // Milestone 895: `[ \t]*$` rather than `\s*$`. `\s` matches newlines,
        // so the greedy trailing `\s*` consumed the line break AND the next
        // line's indentation — which made a stanza whose first line is its
        // dependency field look like a field at column zero, and that field
        // was then skipped. Measured: a `library` stanza starting directly
        // with `build-depends:` emitted nothing at all, while the same stanza
        // with any preceding line emitted normally.
        Regex::new(r"(?mi)^(library|executable|test-suite|benchmark|foreign-library)(?:[ \t]+(\S+))?[ \t\r]*$")
            .expect("static stanza regex")
    })
}

/// Milestone 895 (#891) — extract the body of EVERY `<field>:` block in a
/// stanza, applying the cabal layout rule.
///
/// Replaces two regexes whose terminator alternation was blank line, column
/// zero, or end of file. A cabal field block actually ends at the first
/// subsequent non-blank line indented **at most as far as the field line
/// itself** — measured on two real files with different generators, see
/// `specs/895-fix-cabal-parser/research.md` R1.
///
/// Two things the old rule got wrong, and one it never attempted:
///
/// - It ran past the following field, gluing it onto the last entry. That is
///   #891 defects 2, 3 and 4.
/// - `Regex::captures` is singular, so only the FIRST block in a stanza was
///   considered. Cabal permits a field to repeat, and grouping dependencies
///   under comment headings by repeating `build-depends:` is idiomatic — on
///   `aeson.cabal` that cost 10 of 48 declared dependencies.
/// - Blocks nested inside `if` conditionals were never reached. On the same
///   file, three dependencies are declared only there.
///
/// The reference point is the FIELD line, not the first entry: a block's
/// entries are frequently less indented than its first entry, which is why
/// keying on the first entry's column would be wrong.
fn extract_field_blocks(stanza_body: &str, field: &str) -> Vec<String> {
    fn indent_of(line: &str) -> usize {
        line.len() - line.trim_start_matches([' ', '\t']).len()
    }

    // `.lines()` strips `\n` but leaves `\r`, which otherwise trails every
    // token on a CRLF file and leaks into emitted identifiers.
    let lines: Vec<&str> = stanza_body
        .lines()
        .map(|l| l.strip_suffix('\r').unwrap_or(l))
        .collect();
    let mut blocks: Vec<String> = Vec::new();

    for (i, line) in lines.iter().enumerate() {
        let trimmed = line.trim_start();
        let Some(rest) = trimmed.strip_prefix(field) else {
            continue;
        };
        let Some(rest) = rest.strip_prefix(':') else {
            continue;
        };
        // A field at column zero is a stanza-level field, not one inside the
        // section being scanned.
        let field_indent = indent_of(line);
        if field_indent == 0 {
            continue;
        }

        // Text after the colon is the block's first content — the
        // `cabal init` layout puts the first entry there.
        //
        // Comments are stripped HERE, per source line, before the lines are
        // joined. Stripping after the join truncates the whole block at the
        // first `--` and silently drops every entry that followed it.
        let mut body = String::from(strip_line_comment(rest));
        for next in lines.iter().skip(i + 1) {
            if next.trim().is_empty() {
                // A blank line does not end a block; it is skipped while
                // looking for the terminator.
                continue;
            }
            if indent_of(next) <= field_indent {
                break;
            }
            body.push(' ');
            body.push_str(strip_line_comment(next));
        }
        blocks.push(body);
    }
    blocks
}

/// Strip a trailing `--` line comment from ONE source line.
///
/// Comments at or below the field's indentation already terminate the block
/// under the layout rule, so this handles the deeper case — a comment sitting
/// between two entries.
///
/// Must be applied per line, before the block's lines are joined: applied to
/// an already-joined body it truncates at the first `--` and drops every
/// entry after it.
fn strip_line_comment(line: &str) -> &str {
    match line.find("--") {
        Some(idx) => &line[..idx],
        None => line,
    }
}

fn hpack_header_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"(?m)^-- This file has been generated from package\.yaml by hpack version")
            .expect("static hpack header regex")
    })
}

// -----------------------------------------------------------------------
// Q3 content-shape validation (T008 + research §R3)
// -----------------------------------------------------------------------

fn validate_stack_lock_shape(value: &serde_yaml::Value) -> bool {
    value
        .as_mapping()
        .and_then(|m| m.get("snapshots"))
        .map(|v| v.is_sequence())
        .unwrap_or(false)
}

// -----------------------------------------------------------------------
// pub fn read — entry point
// -----------------------------------------------------------------------

/// Legacy `pub fn read()` — retained for backward compatibility during
/// the FR-004 coexistence window. Post-m664-US1-T032, `read_all` calls
/// `build_and_run()` instead. This fn still discovers via `safe_walk`;
/// `build_and_run()` uses the shared registry.
///
/// Semantics-preserving delegation: the two paths must produce identical
/// output (FR-006 byte-identity gate).
#[allow(dead_code)]
pub fn read(
    rootfs: &Path,
    include_dev: bool,
    exclude_set: &ExclusionSet,
) -> Vec<PackageDbEntry> {
    // Phase A — discover all artifacts via the LEGACY safe_walk path.
    let paths = HaskellDiscoveredPaths {
        cabal_paths: discover_cabal_files(rootfs, exclude_set),
        freeze_paths: discover_cabal_freezes(rootfs, exclude_set),
        cabal_project_paths: discover_cabal_projects(rootfs, exclude_set),
        stack_lock_paths: discover_stack_locks(rootfs, exclude_set),
        stack_yaml_paths: discover_stack_yamls(rootfs, exclude_set),
        package_yaml_paths: discover_package_yamls(rootfs, exclude_set),
    };
    finalize(rootfs, paths, include_dev, exclude_set).0
}

/// Post-walker entry — takes the discovered path lists (from either
/// the legacy `discover_*` or the shared-walker `on_haskell_file`) and
/// runs the parse-and-emit pipeline. Preserves the original `read()`
/// behavior byte-for-byte on the emitted `Vec<PackageDbEntry>`.
/// Milestone 895 (FR-012a/b) — how many dependency entries the scan could
/// not read, and whether a `.cabal` file was read at all.
///
/// `None` when no `.cabal` file was found: a project with no Haskell content
/// must stay byte-identical, and reporting an honest zero everywhere would
/// change every other document in the corpus (SEC-2).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct HaskellParseSummary {
    pub skipped_entries: usize,
    /// Milestone 1273 (FR-003, FR-005, FR-018) — what the hpack reader did,
    /// rendered for the document.
    ///
    /// Folded in here rather than given a side channel: this struct already
    /// carries exactly this kind of reader-outcome fact ("whether a `.cabal`
    /// file was read at all", milestone 895 FR-012a/b) and already reaches all
    /// three emitters. `None` when no `package.yaml` was seen, so a project
    /// with no hpack manifest stays byte-identical.
    pub hpack_read: Option<serde_json::Value>,
    /// Did a `package.yaml` go unread? FR-005's trigger, carried separately
    /// from the rendered value because the completeness pass needs the fact
    /// rather than the prose.
    pub hpack_unread: usize,
    /// Spec 1994 (#1339): how many `package.yaml` files were read partly.
    /// Carried as `hpack_unread` is, for C105 `manifest-partial`. Never
    /// rendered on its own.
    pub hpack_partial: usize,
    /// Spec 1652 (FR-003): the package directories a scan-root `cabal.project`
    /// or `stack.yaml` declares in `packages:` — scan-root-relative,
    /// `/`-separated, `.` for the root, sorted and unique. `--project-discovery
    /// =root-only` makes their main modules in-scope roots.
    ///
    /// **Never rendered.** No emitter reads it, so `all` output is unchanged.
    /// It cannot turn a `None` summary into `Some` either: it is non-empty
    /// only when a root `cabal.project` or `stack.yaml` was found, and either
    /// one already makes this summary `Some` (the early return in `finalize`).
    pub root_declared_member_dirs: Vec<String>,
}

impl HaskellParseSummary {
    /// Spec 1652 (FR-006, contracts/wire.md) — C200 names the hpack manifests
    /// whose package `--project-discovery` dropped.
    ///
    /// `candidates` are those packages' manifest paths relative to the scan
    /// root, as C200's own entries are since spec 1667, so the comparison holds
    /// however the root was spelled. An entry of `manifests-read` equal to a candidate is listed,
    /// sorted, under `manifests-dropped-by-scope`. `manifests-read` itself is
    /// untouched — the manifest WAS read. Nothing matched inserts nothing, so
    /// every other C200 value is byte-identical.
    pub fn amend_scope_dropped(&mut self, candidates: &[PathBuf]) {
        let Some(serde_json::Value::Object(c200)) = self.hpack_read.as_mut() else {
            return;
        };
        let wanted: BTreeSet<String> =
            candidates.iter().map(|p| hpack::root_relative(Path::new(""), p)).collect();
        let mut dropped: Vec<String> = c200
            .get("manifests-read")
            .and_then(serde_json::Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(serde_json::Value::as_str)
            .filter(|e| wanted.contains(*e))
            .map(str::to_string)
            .collect();
        if dropped.is_empty() {
            return;
        }
        dropped.sort();
        dropped.dedup();
        c200.insert("manifests-dropped-by-scope".to_string(), dropped.into());
    }
}

fn finalize(
    rootfs: &Path,
    paths: HaskellDiscoveredPaths,
    _include_dev: bool,
    exclude_set: &ExclusionSet,
) -> (Vec<PackageDbEntry>, Option<HaskellParseSummary>) {
    let mut out: Vec<PackageDbEntry> = Vec::new();
    let mut seen_purls: HashSet<String> = HashSet::new();
    // Design-tier declarations are keyed per (PURL, manifest) — see the
    // emit loop below for why a PURL-only key loses data (#936).
    let mut seen_design_decls: HashSet<(String, PathBuf)> = HashSet::new();

    let HaskellDiscoveredPaths {
        mut cabal_paths,
        mut freeze_paths,
        mut cabal_project_paths,
        mut stack_lock_paths,
        mut stack_yaml_paths,
        mut package_yaml_paths,
    } = paths;

    // The legacy `discover_*` helpers sort their outputs before
    // returning (see `discover_by_filename` line ~629). The shared
    // walker also emits paths in filesystem-sorted order (contract C3),
    // but the on_file callback dispatches per-basename into disjoint
    // vectors, and cross-directory ordering follows the walker's
    // descent — which is the same lexicographic order for a given
    // rootfs. Sort here defensively to guarantee identical output
    // between the two entry points regardless of dispatch nuance.
    cabal_paths.sort();
    freeze_paths.sort();
    cabal_project_paths.sort();
    stack_lock_paths.sort();
    stack_yaml_paths.sort();
    package_yaml_paths.sort();

    // Spec 1652 (FR-003): what a root declaration names, resolved against
    // every package this walk found — before #1032's filter below, which
    // only removes `.cabal` files a declaration does NOT list.
    // Spec 1668: also the candidates a freeze file's `cabal.project` names
    // (Phase B), so computed before #1032's filter, as membership is.
    let package_dirs: Vec<PathBuf> = cabal_paths
        .iter()
        .chain(package_yaml_paths.iter())
        .filter_map(|p| p.parent().map(Path::to_path_buf))
        .collect();
    let mut root_declared_member_dirs =
        resolve_root_declared_members(rootfs, &cabal_project_paths, &stack_yaml_paths, &package_dirs);

    // Spec 1662 — every `package.yaml` is read once, here, before #1032's
    // filter: the filter needs each manifest's `name:` (its stand-in, below),
    // and the emit loop reuses the result rather than parsing a second time.
    let mut hpack_reads: Vec<(PathBuf, Vec<hpack::IncludeResolution>, hpack::ManifestRead)> =
        package_yaml_paths
            .iter()
            .map(|p| {
                let (includes, read) = hpack::read_manifest(p, rootfs);
                (p.clone(), includes, read)
            })
            .collect();

    // Issue #1032 — drop `.cabal` files the governing `cabal.project` does not
    // declare. Spec 1662 extends it to `package.yaml`: each manifest takes part
    // as its stand-in, the `.cabal` hpack would generate for it
    // (`hpack_stand_in`), so one matcher reaches one verdict per directory
    // whichever file the directory holds.
    //
    // Scoped to the tree each `cabal.project` sits in, and applied only where
    // the file actually declares a `packages:` list. A `.cabal` outside any
    // such tree, or in a repository with no `cabal.project` at all, is
    // untouched — a single-package project has nothing to filter against and
    // must keep behaving exactly as it did.
    //
    // Measured on `haskell-language-server`: 75 `.cabal` files in the tree, 6
    // declared. The other 69 are test fixtures and a CI helper, and emitting
    // them produced 33 coordinates that exist on no registry plus 4 that
    // collide with real package names while carrying a fixture's version.
    // Spec 1664 (#1731) — package directories a `callCabal2nix` on a literal
    // path names, mapped to the `.nix` files naming them. Built at most once,
    // and only if some governing `cabal.project` would drop a manifest.
    let mut nix_index: Option<BTreeMap<PathBuf, BTreeSet<PathBuf>>> = None;
    // Manifest directories Nix admitted that neither `cabal.project` nor
    // `stack.yaml` did (FR-004, R5); the emit tail annotates their components.
    let mut nix_members: BTreeMap<PathBuf, BTreeSet<PathBuf>> = BTreeMap::new();
    {
        let before = cabal_paths.len();
        let mut dropped_total = 0usize;
        let mut dropped_hpack = 0usize;
        for project in &cabal_project_paths {
            let Some(project_dir) = project.parent() else {
                continue;
            };
            let Ok(text) = std::fs::read_to_string(project) else {
                continue;
            };
            let Some(mut entries) = parse_cabal_project_packages(&text) else {
                // Declares no `packages:` — governs nothing rather than
                // governing the empty set.
                continue;
            };
            // Spec 1662 — a `stack.yaml` beside the `cabal.project` is a second
            // build definition for the same tree, and a package either one
            // builds belongs to the project. Measured: hs-opentelemetry's
            // `examples/otlp-demo` is commented out of `cabal.project` but in
            // `stack.yaml`'s `packages:`. Stack entries are plain directories,
            // which the matcher treats exactly like a `cabal.project` directory
            // entry. A `stack.yaml` with no `cabal.project` still governs
            // nothing, as before.
            for stack in stack_yaml_paths.iter().filter(|s| s.parent() == Some(project_dir)) {
                entries.extend(stack_yaml_packages(stack).unwrap_or_default());
            }
            let stand_ins: Vec<PathBuf> = hpack_reads
                .iter()
                .map(|(p, _, read)| hpack_stand_in(p, read))
                .collect();
            let candidates: Vec<PathBuf> =
                cabal_paths.iter().chain(stand_ins.iter()).cloned().collect();
            let mut declared = cabal_files_declared_by(project_dir, &entries, &candidates);
            if declared.is_empty() {
                // Every entry failed to match. More likely a shape this parser
                // does not understand than a project that declares nothing, so
                // keep the tree rather than empty it.
                tracing::debug!(
                    target: "waybill::scan_fs::package_db::haskell",
                    project = %project.display(),
                    "haskell: cabal.project declared packages but none matched; leaving the tree alone"
                );
                continue;
            }
            // Spec 1664 — a candidate the rule would drop is kept when a Nix
            // build reference names its directory.
            let rejected: Vec<&PathBuf> = candidates
                .iter()
                .filter(|c| c.starts_with(project_dir) && !declared.contains(*c))
                .collect();
            let nix_files = || discover_nix_files(rootfs, exclude_set);
            for (c, files) in nix_admit(rootfs, &nix_files, &mut nix_index, &rejected) {
                if let Some(dir) = c.parent() {
                    // R5: `--project-discovery=root-only` takes the same union
                    // for the scan-root `cabal.project`.
                    if project_dir == rootfs {
                        if let Ok(rel) = dir.strip_prefix(rootfs) {
                            let key = rel
                                .components()
                                .map(|c| c.as_os_str().to_string_lossy())
                                .collect::<Vec<_>>()
                                .join("/");
                            root_declared_member_dirs.push(if key.is_empty() { ".".to_string() } else { key });
                        }
                    }
                    nix_members.entry(dir.to_path_buf()).or_default().extend(files);
                }
                declared.insert(c);
            }
            let before_this = cabal_paths.len();
            cabal_paths.retain(|c| !c.starts_with(project_dir) || declared.contains(c));
            dropped_total += before_this - cabal_paths.len();
            let hpack_before = hpack_reads.len();
            hpack_reads.retain(|(p, _, read)| {
                let s = hpack_stand_in(p, read);
                !s.starts_with(project_dir) || declared.contains(&s)
            });
            dropped_hpack += hpack_before - hpack_reads.len();
        }
        if dropped_total > 0 || dropped_hpack > 0 || !nix_members.is_empty() {
            tracing::info!(
                target: "waybill::scan_fs::package_db::haskell",
                dropped = dropped_total,
                dropped_package_yaml = dropped_hpack,
                admitted_by_nix = nix_members.len(),
                kept = cabal_paths.len(),
                found = before,
                "haskell: .cabal and package.yaml files not declared by a governing cabal.project were skipped (#1032, spec 1662)"
            );
        }
    }
    root_declared_member_dirs.sort();
    root_declared_member_dirs.dedup();
    // Downstream readers (the no-op check, `emit_hpack_warnings`) see only the
    // manifests that survived.
    let package_yaml_paths: Vec<PathBuf> = hpack_reads.iter().map(|(p, _, _)| p.clone()).collect();

    // FR-008 / SC-004: no-op when no Haskell artifacts present.
    //
    // Milestone 1273 (#1278) added `package_yaml_paths` to this list, and it
    // is the second half of that defect rather than a tidy-up. A
    // `package.yaml` IS a Haskell artifact; omitting it here returned before
    // Phase D2 could run, so an hpack-only project produced no components AND
    // no diagnostic — and any diagnostic added downstream of this point was
    // unreachable for the one input that needed it. That is the same shape as
    // the defect US1 exists to fix, which is why FR-017 makes reachability a
    // requirement rather than a hope.
    if cabal_paths.is_empty()
        && freeze_paths.is_empty()
        && cabal_project_paths.is_empty()
        && stack_lock_paths.is_empty()
        && stack_yaml_paths.is_empty()
        && package_yaml_paths.is_empty()
    {
        return (out, None);
    }
    // A `.cabal` file was read, so the summary is reported even at zero
    // (FR-012b). Accumulated across every manifest parsed below.
    let mut skipped_entries: usize = 0;

    // Phase B — parse freeze files. Track parse-success per parent dir
    // so design-tier fallback (Phase G) can distinguish "lockfile exists
    // and parsed cleanly" from "lockfile exists but failed to parse"
    // (the FR-009 fallback case).
    //
    // A parse that yields ZERO usable entries counts as the latter. FR-009
    // covers a malformed lockfile; a lockfile that parses and produces
    // nothing is indistinguishable from one for this purpose, and treating
    // it as authoritative deletes every dependency from the document — the
    // suppression below would fire with nothing to replace what it silenced.
    // Canonical lockfile directory -> the set of dependency names that
    // lockfile actually pins (#938). Both cabal freeze files and Stack
    // lockfiles contribute; a directory absent from this map is governed by
    // no lockfile at all.
    let mut pins_by_dir: HashMap<PathBuf, HashSet<String>> = HashMap::new();
    let mut freeze_entries: Vec<CabalFreezeEntry> = Vec::new();
    let mut successful_freeze_dirs: HashSet<PathBuf> = HashSet::new();
    for path in &freeze_paths {
        match parse_cabal_freeze(path) {
            Ok(entries) if entries.is_empty() => {
                // Spec 2007 (#2156): the document says so.
                waybill_catalog::catalog::losses::unreadable(waybill_catalog::walk_registry::ReaderId::HASKELL, path);
                tracing::warn!(
                    target: "waybill::scan_fs::package_db::haskell",
                    path = %path.display(),
                    "haskell: cabal.project.freeze parsed but yielded no usable \
                     constraints; treating as no lockfile and falling back to \
                     design-tier from sibling *.cabal (FR-009)",
                );
            }
            Ok(entries) => {
                // Record WHICH dependencies this lockfile actually pins, not
                // merely that it parsed (#938). Suppression is decided per
                // dependency below, so "a lockfile exists here" is not enough
                // information to decide anything.
                if let Some(dir) = path.parent() {
                    // Spec 1668 (#1744): a freeze file governs every package
                    // its sibling `cabal.project` lists, as a Stack lock does
                    // its `stack.yaml`'s (spec 1663). Measured: `packages:
                    // app` left `app/`'s dependency versionless and the pin
                    // an unreachable `edgeless-lock-pin`.
                    let members = std::fs::read_to_string(dir.join("cabal.project"))
                        .map(|text| cabal_project_members(dir, &text, &package_dirs))
                        .unwrap_or_default();
                    for g in lock_governed_dirs(dir, members) {
                        let slot = pins_by_dir.entry(g).or_default();
                        for e in &entries {
                            // Only an EXACT pin suppresses the manifest's own
                            // declaration. A `RangeConstraint` carries the same
                            // class of information `build-depends` already does —
                            // an acceptable set, not a chosen member — so it is
                            // not grounds for silencing the declaration.
                            if let CabalFreezeEntry::ExactPin { name, .. } = e {
                                slot.insert(name.to_lowercase());
                            }
                        }
                    }
                    successful_freeze_dirs.insert(dir.to_path_buf());
                }
                freeze_entries.extend(entries);
            }
            Err(err) => {
                // Spec 2007 (#2156): the document says so.
                waybill_catalog::catalog::losses::unreadable(waybill_catalog::walk_registry::ReaderId::HASKELL, path);
                tracing::warn!(
                    target: "waybill::scan_fs::package_db::haskell",
                    path = %path.display(),
                    error = %err,
                    "haskell: failed to parse cabal.project.freeze; falling back to design-tier from sibling *.cabal (FR-009)",
                );
            }
        }
    }

    // Phase C — parse Stack lockfiles + extract snapshots from stack.yaml when lockfile absent.
    let mut stack_lock_entries: Vec<StackLockEntry> = Vec::new();
    let mut stack_snapshots: Vec<StackSnapshot> = Vec::new();
    let mut stack_lock_dirs: HashSet<PathBuf> = HashSet::new();
    // Spec 1678 (FR-009) — every directory a Stack lock governs, so the
    // reader never tells a package there that no `stack.yaml.lock` exists.
    let mut stack_locked_dirs: HashSet<PathBuf> = HashSet::new();
    for path in &stack_lock_paths {
        match parse_stack_lock(path) {
            Ok((entries, snapshots)) => {
                if let Some(dir) = path.parent() {
                    // Spec 1663: a `stack.yaml.lock` governs every package
                    // its sibling `stack.yaml` lists, not only one in its own
                    // directory. Measured: hs-opentelemetry's root lock pins
                    // `co-log@0.6.1.2` for `instrumentation/*` packages, and
                    // with the pin confined to the root directory each one
                    // emitted a versionless `co-log` that the edges reached
                    // AND an unreachable, unexplained `co-log@0.6.1.2` (22
                    // I7 failures across hs-opentelemetry and lootbox).
                    for g in lock_governed_dirs(dir, stack_lock_members(dir)) {
                        stack_locked_dirs.insert(g.clone());
                        let slot = pins_by_dir.entry(g).or_default();
                        for e in &entries {
                            // Stack lockfile entries are always exact versions.
                            slot.insert(e.name.to_lowercase());
                        }
                    }
                    stack_lock_dirs.insert(dir.to_path_buf());
                }
                stack_lock_entries.extend(entries);
                stack_snapshots.extend(snapshots);
            }
            Err(err) => {
                // Spec 2007 (#2156): the document says so.
                waybill_catalog::catalog::losses::unreadable(waybill_catalog::walk_registry::ReaderId::HASKELL, path);
                tracing::warn!(
                    target: "waybill::scan_fs::package_db::haskell",
                    path = %path.display(),
                    error = %err,
                    "haskell: failed to parse stack.yaml.lock; falling back per FR-009",
                );
            }
        }
    }
    // F3 remediation: stack.yaml-only fallback when no sibling stack.yaml.lock.
    for stack_yaml_path in &stack_yaml_paths {
        let Some(dir) = stack_yaml_path.parent() else {
            continue;
        };
        if stack_lock_dirs.contains(dir) {
            continue;
        }
        if let Ok(Some(snapshot)) = extract_resolver_from_stack_yaml(stack_yaml_path) {
            stack_snapshots.push(snapshot);
        }
    }

    // Phase D — parse *.cabal manifests.
    let mut cabal_manifests: Vec<(PathBuf, CabalManifest)> = Vec::new();
    // De-dup by directory: alphabetically-first *.cabal wins per Edge Case + FR-013.
    let mut seen_cabal_dirs: HashSet<PathBuf> = HashSet::new();
    for path in &cabal_paths {
        let Some(dir) = path.parent() else { continue };
        if !seen_cabal_dirs.insert(dir.to_path_buf()) {
            // Spec 2007 (#2156): a file skipped by rule, a known gap.
            waybill_catalog::catalog::losses::lost(waybill_catalog::walk_registry::ReaderId::HASKELL, path, waybill_catalog::catalog::losses::Lost::NotRead);
            tracing::warn!(
                target: "waybill::scan_fs::package_db::haskell",
                path = %path.display(),
                "haskell: multiple *.cabal files in same directory; alphabetically-first wins, this one skipped (FR-013 Edge Case)",
            );
            continue;
        }
        match parse_cabal_manifest(path) {
            Ok(manifest) => {
                skipped_entries += manifest.skipped_entries;
                cabal_manifests.push((path.clone(), manifest));
            }
            Err(err) => {
                // Spec 2007 (#2156): the document says so.
                waybill_catalog::catalog::losses::unreadable(waybill_catalog::walk_registry::ReaderId::HASKELL, path);
                tracing::warn!(
                    target: "waybill::scan_fs::package_db::haskell",
                    path = %path.display(),
                    error = %err,
                    "haskell: failed to parse *.cabal; skipping (FR-009)",
                );
            }
        }
    }

    // Phase D2 — read hpack `package.yaml` manifests (milestone 1273, FR-001).
    //
    // Milestone 143's Q3 chose "detect and warn, do not parse", to avoid a
    // second source of truth. FR-001 reverses that in the spec: the cost it
    // avoided is real but smaller than publishing a project's dependency set
    // as empty, which is what it produced for every hpack-only project.
    //
    // FR-002 keeps the thing Q3 was right to fear from happening. Exactly one
    // file is the source of truth per package, and it is the manifest: hpack's
    // own model makes `package.yaml` the source and the `*.cabal` generated
    // output, so the manifest is the more current statement of intent. A
    // sibling carrying the hpack generation header is therefore suppressed
    // rather than merged.
    let mut hpack_outcome = hpack::HpackReadOutcome::default();
    for (path, includes, read) in hpack_reads {
        let path = &path;
        hpack_outcome.seen.push(path.clone());
        let Some(dir) = path.parent() else { continue };
        hpack_outcome.includes.extend(includes);
        match read {
            Ok((mut manifest, unmodelled)) => {
                manifest.partly_read = !unmodelled.is_empty();
                for c in unmodelled {
                    // FR-001b — a knowably partial answer that says so.
                    tracing::warn!(
                        target: "waybill::scan_fs::package_db::haskell",
                        path = %path.display(),
                        construct = c.as_str(),
                        "haskell: package.yaml uses a construct outside the modelled \
                         subset, so its dependency set may be incomplete (FR-001b)",
                    );
                    hpack_outcome.partial.push((path.clone(), c));
                }
                // FR-002 — drop a GENERATED sibling in this directory. A
                // hand-written `*.cabal` is not hpack output, so the manifest
                // is not its source and it is left alone.
                //
                // The warning fires HERE, not in `emit_hpack_warnings`.
                // That function iterates `cabal_manifests` looking for
                // `hpack_generated`, so suppressing the entry removes the
                // very manifest it keys on — fixing FR-002 silently broke
                // FR-004, and the FR-004 test is what caught it. The two
                // paths now partition cleanly: a suppressed sibling warns
                // here, and a generated `*.cabal` whose `package.yaml`
                // could NOT be read still reaches `emit_hpack_warnings`
                // unchanged, so neither case double-warns.
                // Milestone 1273 — carry forward a field the manifest does
                // NOT declare but its generated output does.
                //
                // hpack INFERS the license from a `LICENSE` file and writes
                // it into the `*.cabal`; it is not a `license:` key in the
                // manifest. Suppressing the generated file therefore lost
                // it: `nix-closure-moat` went from `MIT` to no
                // license at all, found by the corpus refresh and not by any
                // fixture here.
                //
                // This is not a second source of truth. FR-002 settles which
                // file answers for the DEPENDENCY SET; a field the manifest
                // never mentions has no competing answer to choose between,
                // and the generated file is that same manifest rendered by
                // the tool that owns it. Milestone 954 added the main
                // module's license precisely because it is usually not a
                // published package, so there is no registry to enrich from
                // and a drop here is permanent.
                let inherited_license = cabal_manifests
                    .iter()
                    .find(|(cp, m)| cp.parent() == Some(dir) && m.hpack_generated)
                    .and_then(|(_, m)| m.license.clone());
                if manifest.license.is_none() {
                    if let Some(l) = inherited_license {
                        tracing::debug!(
                            target: "waybill::scan_fs::package_db::haskell",
                            package_yaml = %path.display(),
                            license = %l,
                            "haskell: package.yaml declares no license; taking the \
                             one hpack inferred into the generated *.cabal"
                        );
                        manifest.license = Some(l);
                    }
                }
                cabal_manifests.retain(|(cabal_path, m)| {
                    let same_dir = cabal_path.parent() == Some(dir);
                    if same_dir && m.hpack_generated {
                        tracing::warn!(
                            target: "waybill::scan_fs::package_db::haskell",
                            package_yaml = %path.display(),
                            generated_cabal = %cabal_path.display(),
                            "haskell: Hpack-generated *.cabal detected alongside \
                             package.yaml — the package.yaml is the source of truth \
                             and the generated file is suppressed (FR-002); if the \
                             two disagree, the document describes the package.yaml",
                        );
                        hpack_outcome.suppressed_cabal.push(cabal_path.clone());
                        false
                    } else {
                        true
                    }
                });
                hpack_outcome.read.push(path.clone());
                cabal_manifests.push((path.clone(), manifest));
            }
            Err(reason) => {
                // FR-003 — name the file and the reason. This must NOT degrade
                // into the silence US1 exists to remove: the outcome is
                // carried to the document, where FR-005 uses it.
                tracing::warn!(
                    target: "waybill::scan_fs::package_db::haskell",
                    path = %path.display(),
                    reason = reason.as_str(),
                    detail = %reason.detail(),
                    "haskell: package.yaml found but could not be read (FR-003)",
                );
                hpack_outcome.unreadable.push((path.clone(), reason));
            }
        }
    }
    // Keep emission order deterministic regardless of discovery order.
    cabal_manifests.sort_by(|a, b| a.0.cmp(&b.0));

    // Phase E — Q3 Hpack detect-and-warn (FR-015), as amended by FR-004a.
    emit_hpack_warnings(&cabal_manifests, &package_yaml_paths);

    // Every package DEFINED in this scan. A `build-depends:` naming one of
    // these is an intra-repository edge to a package that already emits as a
    // main module with a real version — not a Hackage dependency to be
    // invented as a versionless component (#936).
    let local_package_names: HashSet<String> = cabal_manifests
        .iter()
        .filter_map(|(_, m)| m.name.clone())
        .collect();

    // Phase F — emit lockfile-derived components.
    //
    // Spec 1665 (#1736): a PURL several freeze or lock files pin is one
    // component listing every one of them, across both kinds — not the first
    // with the rest dropped. Different versions are different PURLs, so a
    // file is never attributed to a version it did not pin.
    let mut pin_at: HashMap<String, usize> = HashMap::new();
    let lock_components = freeze_entries
        .iter()
        .map(build_freeze_component)
        .chain(stack_lock_entries.iter().map(build_stack_lock_component));
    for component in lock_components {
        let purl_key = component.purl.as_str().to_string();
        if let Some(&i) = pin_at.get(&purl_key) {
            let c: &mut PackageDbEntry = &mut out[i];
            let src = component.source_path;
            // Unsorted here: emission sorts every component's source files
            // (spec 1542), which the fixture's `e/` freeze file tests.
            if !src.is_empty() && src != c.source_path && !c.extra_source_paths.contains(&src) {
                c.extra_source_paths.push(src);
            }
        } else if seen_purls.insert(purl_key.clone()) {
            pin_at.insert(purl_key, out.len());
            out.push(component);
        }
    }
    // Spec 1663 FR-004: a snapshot several lock files name is one component
    // listing every one of them, not the first with the rest dropped.
    let mut snapshot_at: HashMap<String, usize> = HashMap::new();
    for snapshot in &stack_snapshots {
        let component = build_snapshot_placeholder(snapshot);
        let purl_key = component.purl.as_str().to_string();
        if let Some(&i) = snapshot_at.get(&purl_key) {
            let c: &mut PackageDbEntry = &mut out[i];
            let src = component.source_path;
            if src != c.source_path && !c.extra_source_paths.contains(&src) {
                c.extra_source_paths.push(src);
                c.extra_source_paths.sort();
            }
        } else if seen_purls.insert(purl_key.clone()) {
            snapshot_at.insert(purl_key, out.len());
            out.push(component);
        }
    }

    // Phase G — per-*.cabal emit: main-module + design-tier deps when no lockfile.
    // Per FR-009 + sc005 remediation: "successful lockfile parse" determines
    // the fallback path, not mere file presence — malformed freeze files
    // should still trigger design-tier emission.
    //
    // #938 — suppression is decided PER DEPENDENCY, against the lockfile that
    // GOVERNS this `*.cabal`, rather than against a repository-global flag.
    //
    // The global flag was wrong twice over. A lockfile anywhere in the tree
    // suppressed design-tier emission everywhere, so a package in an unrelated
    // directory with no lockfile of its own simply lost its dependencies — the
    // suppression fired with nothing to replace what it silenced. And within a
    // governed directory it was all-or-nothing, so a dependency the lockfile
    // does not mention was dropped too: it got no pin (the lockfile is silent
    // on it) and no fallback (the lockfile suppressed it).
    //
    // A lockfile is authoritative about what it describes and says nothing
    // about anything else. Cabal itself scopes `cabal.project.freeze` to the
    // project that owns it.
    for (cabal_path, manifest) in &cabal_manifests {
        let cabal_dir = cabal_path.parent().map(|d| {
            std::fs::canonicalize(d).unwrap_or_else(|_| d.to_path_buf())
        });
        // The pins supplied by the lockfile governing THIS `*.cabal`, if any.
        let governing_pins: Option<&HashSet<String>> =
            cabal_dir.as_ref().and_then(|d| pins_by_dir.get(d));
        let stack_locked = cabal_dir.as_ref().is_some_and(|d| stack_locked_dirs.contains(d));
        let union_dep_names = collect_design_tier_deps(manifest)
            .into_iter()
            .map(|(dep, _scope)| dep.name.clone())
            .collect::<Vec<_>>();
        if let Some(mut main) = build_main_module(manifest, cabal_path, &union_dep_names) {
            // Spec 1994 (#1339): a partly read manifest's project cannot claim
            // its dependencies complete.
            if manifest.partly_read {
                waybill_catalog::entry::DependenciesUnread::Declarations.mark(&mut main.extra_annotations);
            }
            let purl_key = main.purl.as_str().to_string();
            if seen_purls.insert(purl_key) {
                out.push(main);
            }
        }
        {
            for component in
                build_design_tier_components(
                    manifest,
                    cabal_path,
                    &local_package_names,
                    &stack_yaml_paths,
                    stack_locked,
                )
            {
                // A dependency keeps its design-tier entry unless the
                // governing lockfile actually pins it (#938). With no
                // governing lockfile, nothing is suppressed.
                // Cabal package names are compared case-insensitively here
                // because the freeze parser lowercases the names it extracts
                // while `build-depends:` preserves the declared spelling
                // (`QuickCheck`, `Cabal`).
                if governing_pins
                    .is_some_and(|pins| pins.contains(&component.name.to_lowercase()))
                {
                    continue;
                }
                // Keyed by (PURL, manifest) rather than PURL alone (#936).
                //
                // The same dependency declared in two manifests is two
                // declarations, and they routinely differ: `moat.cabal` pins
                // `base >=4.11 && <4.22` while `examples/readme/readme.cabal`
                // pins `base >=4.14 && <4.15`. A PURL-only key dropped the
                // whole second component — its constraint AND its manifest
                // path — so whichever file sorted first silently defined the
                // dependency for the entire repository, and the m148
                // source-files union had nothing left to union.
                //
                // Emitting one component per declaration lets the existing
                // downstream passes do their job: `canonicalize_source_files_by_purl`
                // unions the manifest paths, and `deduplicate` unions the
                // constraints. Within a single manifest the PURL still
                // collapses, so a dep named in several stanzas of one file
                // stays one component.
                let key = (
                    component.purl.as_str().to_string(),
                    cabal_path.to_path_buf(),
                );
                if seen_design_decls.insert(key) {
                    out.push(component);
                }
            }
        }
    }

    if skipped_entries > 0 {
        tracing::warn!(
            target: "waybill::scan_fs::package_db::haskell",
            skipped_entries,
            "haskell: {} dependency entr(ies) were not valid cabal package \
             names and were skipped; their readable siblings are unaffected",
            skipped_entries,
        );
    }
    // Spec 1664 (FR-004) — a main module Nix admitted names the `.nix` files
    // that admitted it, and says so. Its declared dependencies share its
    // manifest but were not admitted by anything: they carry neither.
    for e in out.iter_mut() {
        if e.source_type.as_deref() != Some("hackage-main-module") {
            continue;
        }
        let Some(files) = Path::new(&e.source_path).parent().and_then(|d| nix_members.get(d)) else {
            continue;
        };
        for f in files {
            let f = f.to_string_lossy().into_owned();
            if f != e.source_path && !e.extra_source_paths.contains(&f) {
                e.extra_source_paths.push(f);
            }
        }
        e.extra_source_paths.sort();
        e.extra_annotations.insert(
            "waybill:membership-source".to_string(),
            serde_json::Value::String("nix-callcabal2nix".to_string()),
        );
    }
    (
        out,
        Some(HaskellParseSummary {
            skipped_entries,
            // `None` when no `package.yaml` was seen, so a project without one
            // emits nothing new and stays byte-identical (FR-015).
            hpack_read: if hpack_outcome.is_empty() {
                None
            } else {
                // Spec 1667 (research R2): the readers join paths to the
                // canonical root; a path spelled from `rootfs` is accepted too.
                let canonical = std::fs::canonicalize(rootfs).unwrap_or_else(|_| rootfs.to_path_buf());
                Some(hpack_outcome.to_document_value(&[&canonical, rootfs]))
            },
            hpack_unread: hpack_outcome.unreadable.len(),
            hpack_partial: hpack_outcome.partial.iter().map(|(p, _)| p).collect::<std::collections::BTreeSet<_>>().len(),
            root_declared_member_dirs,
        }),
    )
}

/// Spec 1652 (FR-003, research R4) — the package directories a scan-root
/// `cabal.project` or `stack.yaml` declares, as `dir_key`s: scan-root-relative,
/// `/`-separated, `.` for the root. Sorted and unique.
///
/// Resolved here, against the package directories this walk discovered, so
/// the scope filter matches directories exactly and never globs.
///
/// - **`cabal.project`** (`packages:` and `optional-packages:`): an entry is a
///   directory, a directory glob, or a `.cabal` path or glob, which names its
///   parent directory. Entries are separated by whitespace or commas
///   (hs-opentelemetry writes `, api` per line). Globs use
///   `literal_separator(true)`, as #1032 requires.
/// - **`stack.yaml`** `packages:`: a list of directories. Stack does not glob
///   them. Absent means Stack's default `[.]`. Read as an untyped value, so a
///   `stack.yaml` in an older layout cannot break the resolver read that
///   `StackYaml` serves.
///
/// Only files whose parent is `rootfs` count. Both kinds are unioned. Nothing
/// matched means nothing is returned, so a shape this parser does not
/// understand leaves `root-only` to fall back rather than empty the document —
/// #1032's rule.
fn resolve_root_declared_members(
    rootfs: &Path,
    cabal_project_paths: &[PathBuf],
    stack_yaml_paths: &[PathBuf],
    package_dirs: &[PathBuf],
) -> Vec<String> {
    let dir_key = |d: &Path| -> Option<String> {
        let rel = d.strip_prefix(rootfs).ok()?;
        let s = rel
            .components()
            .map(|c| c.as_os_str().to_string_lossy())
            .collect::<Vec<_>>()
            .join("/");
        Some(if s.is_empty() { ".".to_string() } else { s })
    };
    let candidates: BTreeSet<String> = package_dirs.iter().filter_map(|d| dir_key(d)).collect();
    let at_root = |p: &PathBuf| p.parent() == Some(rootfs);
    // `./foo/` -> `foo`; `.` / `./` / `` -> `.`.
    let normalise = normalise_member_entry;

    let mut out: BTreeSet<String> = BTreeSet::new();

    for project in cabal_project_paths.iter().filter(|p| at_root(p)) {
        let Ok(text) = std::fs::read_to_string(project) else {
            continue;
        };
        out.extend(cabal_project_member_dirs(&text, &candidates));
    }

    for stack in stack_yaml_paths.iter().filter(|p| at_root(p)) {
        let Some(entries) = stack_yaml_packages(stack) else {
            continue;
        };
        for e in entries {
            let d = normalise(&e);
            if candidates.contains(&d) {
                out.insert(d);
            }
        }
    }

    out.into_iter().collect()
}

/// `./foo/` -> `foo`; `.` / `./` / `` -> `.`.
fn normalise_member_entry(e: &str) -> String {
    let e = e.trim().trim_end_matches('/');
    let e = e.strip_prefix("./").unwrap_or(e);
    if e.is_empty() || e == "." { ".".to_string() } else { e.to_string() }
}

/// The `candidates` a `cabal.project`'s `packages:` and `optional-packages:`
/// name. Candidates are package directories as `/`-joined keys relative to
/// the project's directory (`.` for the directory itself). An entry is a
/// directory, a directory glob, or a `.cabal` path or glob naming its
/// directory; globs use `literal_separator(true)` (#1032). Spec 1668: the one
/// reader of `packages:`, shared by root membership and freeze governance.
fn cabal_project_member_dirs(text: &str, candidates: &BTreeSet<String>) -> BTreeSet<String> {
    use globset::GlobBuilder;

    let mut out = BTreeSet::new();
    let Some(entries) = parse_cabal_project_packages(text) else {
        return out;
    };
    for token in entries.iter().flat_map(|e| e.split(',')) {
        if token.trim().is_empty() {
            continue;
        }
        let entry = normalise_member_entry(token);
        let dir_pattern = if entry.ends_with(".cabal") {
            match entry.rsplit_once('/') {
                Some((dir, _)) => normalise_member_entry(dir),
                None => ".".to_string(),
            }
        } else {
            entry
        };
        if dir_pattern == "." {
            if candidates.contains(".") {
                out.insert(".".to_string());
            }
            continue;
        }
        match GlobBuilder::new(&dir_pattern).literal_separator(true).build() {
            Ok(g) => {
                let m = g.compile_matcher();
                out.extend(candidates.iter().filter(|c| m.is_match(c.as_str())).cloned());
            }
            Err(_) => {
                tracing::debug!(target: "waybill::scan_fs::package_db::haskell", entry = %token, "haskell: unparseable cabal.project packages entry; ignored");
            }
        }
    }
    out
}

/// Spec 1668 (FR-003): the directories a lock file governs — its own, plus
/// the package directories its project file lists — canonical and unique.
/// Freeze files and Stack locks differ only in where `members` come from
/// (`cabal.project` and `stack.yaml`); having two copies of this step is how
/// #1744 arose.
fn lock_governed_dirs(lock_dir: &Path, members: impl IntoIterator<Item = PathBuf>) -> Vec<PathBuf> {
    let canon = |p: PathBuf| std::fs::canonicalize(&p).unwrap_or(p);
    let mut out: Vec<PathBuf> = Vec::new();
    for d in std::iter::once(lock_dir.to_path_buf()).chain(members).map(canon) {
        if !out.contains(&d) {
            out.push(d);
        }
    }
    out
}

/// The package directories the `stack.yaml` beside a lock in `dir` lists
/// (`.` for `dir` itself). The one place Stack membership is read, shared by
/// the reader's pins and spec 1678's compiler pass.
fn stack_lock_members(dir: &Path) -> Vec<PathBuf> {
    let stack_yaml = dir.join("stack.yaml");
    if !stack_yaml.is_file() {
        return Vec::new();
    }
    stack_yaml_packages(&stack_yaml)
        .unwrap_or_default()
        .iter()
        .map(|entry| match normalise_member_entry(entry).as_str() {
            "." => dir.to_path_buf(),
            e => dir.join(e),
        })
        .collect()
}

/// Spec 1678 — a remote snapshot a `stack.yaml.lock` records.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LockedSnapshot {
    pub url: String,
    pub sha256: String,
    pub size: Option<u64>,
}

/// Spec 1678 (research R5) — what the Stack compiler pass needs from one
/// `stack.yaml` with a `stack.yaml.lock` beside it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StackProjectView {
    /// The governing `stack.yaml` (never a `stack-*.yaml` alternative).
    pub stack_yaml: PathBuf,
    pub lock: PathBuf,
    /// `compiler:`.
    pub compiler_key: Option<String>,
    /// `snapshot:`, or its deprecated synonym `resolver:`, when a string.
    pub snapshot: Option<String>,
    /// The first snapshot layer the lock completed with a URL and sha256.
    pub remote: Option<LockedSnapshot>,
    /// Canonical directories the lock governs (spec 1668).
    pub governed_dirs: Vec<PathBuf>,
}

/// Spec 1678 — every locked Stack project under `rootfs`. A `stack.yaml`
/// without a lock beside it is not one (out of scope), and neither is a lock
/// without a `stack.yaml`.
pub fn stack_projects(rootfs: &Path, exclude_set: &ExclusionSet) -> Vec<StackProjectView> {
    let mut out = Vec::new();
    let mut yamls = discover_stack_yamls(rootfs, exclude_set);
    yamls.sort();
    for stack_yaml in yamls {
        let Some(dir) = stack_yaml.parent() else { continue };
        let lock = dir.join("stack.yaml.lock");
        if !lock.is_file() {
            continue;
        }
        let yaml: serde_yaml::Value = std::fs::read_to_string(&stack_yaml)
            .ok()
            .and_then(|t| serde_yaml::from_str(&t).ok())
            .unwrap_or(serde_yaml::Value::Null);
        let key = |k: &str| yaml.get(k).and_then(serde_yaml::Value::as_str).map(|v| v.trim().to_string());
        let remote = std::fs::read_to_string(&lock)
            .ok()
            .and_then(|t| serde_yaml::from_str::<StackYamlLock>(&t).ok())
            .and_then(|l| {
                l.snapshots.into_iter().find_map(|s| {
                    let c = s.completed?;
                    Some(LockedSnapshot { url: c.url?, sha256: c.sha256?, size: c.size })
                })
            });
        out.push(StackProjectView {
            compiler_key: key("compiler"),
            snapshot: key("snapshot").or_else(|| key("resolver")),
            remote,
            governed_dirs: lock_governed_dirs(dir, stack_lock_members(dir)),
            lock,
            stack_yaml: stack_yaml.clone(),
        });
    }
    out
}

/// Spec 1668: the package directories a `cabal.project` in `project_dir`
/// lists, among `package_dirs`. A directory outside `project_dir` has no
/// relative key and so is never a member.
fn cabal_project_members(project_dir: &Path, text: &str, package_dirs: &[PathBuf]) -> Vec<PathBuf> {
    let key = |d: &Path| -> Option<String> {
        let rel = d.strip_prefix(project_dir).ok()?;
        let s = rel
            .components()
            .map(|c| c.as_os_str().to_string_lossy())
            .collect::<Vec<_>>()
            .join("/");
        Some(if s.is_empty() { ".".to_string() } else { s })
    };
    let candidates: BTreeSet<String> = package_dirs.iter().filter_map(|d| key(d)).collect();
    cabal_project_member_dirs(text, &candidates)
        .into_iter()
        .map(|k| if k == "." { project_dir.to_path_buf() } else { project_dir.join(k) })
        .collect()
}

// -----------------------------------------------------------------------
// Discovery helpers (T010 + T016 + research §R11)
// -----------------------------------------------------------------------

fn discover_cabal_files(rootfs: &Path, exclude_set: &ExclusionSet) -> Vec<PathBuf> {
    discover_by_extension(rootfs, exclude_set, "cabal")
}

pub fn discover_nix_files(rootfs: &Path, exclude_set: &ExclusionSet) -> Vec<PathBuf> {
    discover_by_extension(rootfs, exclude_set, "nix")
}

fn discover_by_extension(rootfs: &Path, exclude_set: &ExclusionSet, ext: &str) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let cfg = waybill_catalog::walk::WalkConfig {
        max_depth: MAX_HASKELL_WALK_DEPTH,
        should_skip: &|candidate: &Path, _rootfs: &Path| -> bool {
            let Some(name) = candidate.file_name().and_then(|s| s.to_str()) else {
                return true;
            };
            should_skip_descent(name)
        },
        exclude_set,
    };
    waybill_catalog::walk::safe_walk(rootfs, &cfg, |path| {
        if path.is_file()
            && path
                .extension()
                .and_then(|s| s.to_str())
                == Some(ext)
        {
            out.push(path.to_path_buf());
        }
    });
    out.sort();
    out
}

fn discover_cabal_freezes(rootfs: &Path, exclude_set: &ExclusionSet) -> Vec<PathBuf> {
    discover_by_filename(rootfs, exclude_set, "cabal.project.freeze")
}

fn discover_cabal_projects(rootfs: &Path, exclude_set: &ExclusionSet) -> Vec<PathBuf> {
    discover_by_filename(rootfs, exclude_set, "cabal.project")
}

fn discover_stack_locks(rootfs: &Path, exclude_set: &ExclusionSet) -> Vec<PathBuf> {
    discover_by_filename(rootfs, exclude_set, "stack.yaml.lock")
}

fn discover_stack_yamls(rootfs: &Path, exclude_set: &ExclusionSet) -> Vec<PathBuf> {
    discover_by_filename(rootfs, exclude_set, "stack.yaml")
}

fn discover_package_yamls(rootfs: &Path, exclude_set: &ExclusionSet) -> Vec<PathBuf> {
    discover_by_filename(rootfs, exclude_set, "package.yaml")
}

fn discover_by_filename(
    rootfs: &Path,
    exclude_set: &ExclusionSet,
    filename: &str,
) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let cfg = waybill_catalog::walk::WalkConfig {
        max_depth: MAX_HASKELL_WALK_DEPTH,
        should_skip: &|candidate: &Path, _rootfs: &Path| -> bool {
            let Some(name) = candidate.file_name().and_then(|s| s.to_str()) else {
                return true;
            };
            should_skip_descent(name)
        },
        exclude_set,
    };
    waybill_catalog::walk::safe_walk(rootfs, &cfg, |path| {
        if path.is_file() && path.file_name().and_then(|s| s.to_str()) == Some(filename) {
            out.push(path.to_path_buf());
        }
    });
    out.sort();
    out
}

// -----------------------------------------------------------------------
// cabal.project.freeze parsing (T011 + research §R2)
// -----------------------------------------------------------------------

/// Strip cabal's scope qualifier from a constraint entry.
///
/// Real `cabal v2-freeze` output qualifies every constraint by scope:
///
/// ```text
/// constraints: any.aeson ==2.2.3.0,
///              setup.Cabal ==3.10.3.0,
/// ```
///
/// A Cabal package name cannot contain `.`, so a dot inside the first token is
/// unambiguously a qualifier separator. Everything up to and including the last
/// dot of that token is the qualifier.
///
/// This existed as a gap rather than a decision: FR-002 already requires
/// extracting "each `==<version>` exact-pin constraint from the `constraints:`
/// block", and a qualified entry is one of those. Both the unit fixtures and
/// the integration fixture were hand-written with unqualified names, so the
/// parser had never been run against output `cabal` actually produces — and
/// against real output it extracted nothing at all.
fn strip_constraint_qualifier(entry: &str) -> &str {
    let Some(first_token) = entry.split_whitespace().next() else {
        return entry;
    };
    match first_token.rfind('.') {
        // `+1` to drop the dot itself. A trailing dot leaves an empty name,
        // which the regexes then reject — the same outcome as before.
        Some(idx) => &entry[idx + 1..],
        None => entry,
    }
}

fn parse_cabal_freeze(path: &Path) -> anyhow::Result<Vec<CabalFreezeEntry>> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| anyhow::anyhow!("read failed: {e}"))?;
    let constraints_body = match constraints_keyword_re().captures(&text) {
        Some(caps) => caps
            .get(1)
            .map(|m| m.as_str().to_string())
            .unwrap_or_default(),
        None => {
            anyhow::bail!("no `constraints:` keyword found in cabal.project.freeze");
        }
    };

    // Multi-line continuation: collapse whitespace/newlines into single spaces.
    let flattened: String = constraints_body
        .lines()
        .map(|l| l.trim())
        .collect::<Vec<_>>()
        .join(" ");

    let mut out: Vec<CabalFreezeEntry> = Vec::new();
    for entry_str in flattened.split(',') {
        let trimmed = strip_constraint_qualifier(entry_str.trim());
        if trimmed.is_empty() {
            continue;
        }
        // Try exact-pin first (most common in freeze files).
        if let Some(caps) = exact_pin_re().captures(trimmed) {
            // Declared spelling preserved (#943) — Hackage names are
            // case-sensitive. Matching against declarations is done
            // case-insensitively at the comparison site instead.
            let name = caps.get(1).map(|m| m.as_str().to_string());
            let version = caps.get(2).map(|m| m.as_str().to_string());
            if let (Some(name), Some(version)) = (name, version) {
                out.push(CabalFreezeEntry::ExactPin { name, version, source: path.to_path_buf() });
                continue;
            }
        }
        // Then flag toggle — recognize + skip per Edge Case.
        if flag_toggle_re().is_match(trimmed) {
            tracing::debug!(target: "waybill::scan_fs::package_db::haskell", entry = %trimmed, "haskell: skipping flag-toggle constraint (FR-002 + Edge Case)");
            continue;
        }
        // Fall through to range constraint (catch-all).
        if let Some(caps) = range_constraint_re().captures(trimmed) {
            // Declared spelling preserved (#943).
            let name = caps.get(1).map(|m| m.as_str().to_string());
            let range = caps.get(2).map(|m| m.as_str().to_string());
            if let (Some(name), Some(range)) = (name, range) {
                out.push(CabalFreezeEntry::RangeConstraint { name, range });
                continue;
            }
        }
        tracing::debug!(target: "waybill::scan_fs::package_db::haskell", entry = %trimmed, "haskell: skipping unrecognized freeze entry");
    }
    Ok(out)
}

// -----------------------------------------------------------------------
// stack.yaml.lock parsing (T017 + research §R3 + F3 split)
// -----------------------------------------------------------------------

fn parse_stack_lock(
    path: &Path,
) -> anyhow::Result<(Vec<StackLockEntry>, Vec<StackSnapshot>)> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| anyhow::anyhow!("read failed: {e}"))?;
    let raw_value: serde_yaml::Value = serde_yaml::from_str(&text)
        .map_err(|e| anyhow::anyhow!("YAML parse failed: {e}"))?;
    if !validate_stack_lock_shape(&raw_value) {
        anyhow::bail!(
            "Q3 content-shape validation failed — missing top-level snapshots array"
        );
    }
    let lock: StackYamlLock = serde_yaml::from_value(raw_value)
        .map_err(|e| anyhow::anyhow!("typed deserialize failed: {e}"))?;

    let mut snapshots: Vec<StackSnapshot> = Vec::new();
    for snap_yaml in &lock.snapshots {
        let completed_url = snap_yaml.completed.as_ref().and_then(|c| c.url.as_deref());
        let Some(id) = snapshot_identity(snap_yaml.original.as_ref(), completed_url) else {
            tracing::debug!(target: "waybill::scan_fs::package_db::haskell", path = %path.display(), "haskell: a stack.yaml.lock snapshot names nothing; skipped");
            continue;
        };
        let sha256 = snap_yaml.completed.as_ref().and_then(|c| c.sha256.clone());
        snapshots.push(StackSnapshot { id, sha256, source: path.to_path_buf() });
    }

    let mut entries: Vec<StackLockEntry> = Vec::new();
    for pkg_yaml in &lock.packages {
        let Some(orig) = &pkg_yaml.original else {
            continue;
        };
        if let Some(git) = &orig.git {
            // Spec 2007 (#2156): a form this reader does not read, its URL
            // without credentials (spec 1640).
            let manifest = path.display().to_string();
            waybill_catalog::catalog::losses::form_not_read(waybill_catalog::walk_registry::ReaderId::HASKELL, &waybill_catalog::identifiers::sanitize::sanitize_declared_url(git, &manifest), path);
            tracing::warn!(
                target: "waybill::scan_fs::package_db::haskell",
                "haskell: skipping git-source stack extra-dep (out of scope for v1; deferred to v1.1)",
            );
            continue;
        }
        let Some(hackage_coord) = &orig.hackage else {
            continue;
        };
        // Format: "name-version" — split on LAST dash.
        let Some((name, version)) = split_hackage_coord(hackage_coord) else {
            // Spec 2007 (#2156): the document says so.
            waybill_catalog::catalog::losses::unreadable(waybill_catalog::walk_registry::ReaderId::HASKELL, path);
            tracing::warn!(target: "waybill::scan_fs::package_db::haskell", coord = %hackage_coord, "haskell: failed to parse hackage coord");
            continue;
        };
        entries.push(StackLockEntry { name, version, source: path.to_path_buf() });
    }
    Ok((entries, snapshots))
}

/// Split a `<name>-<version>` coord on the LAST dash (since names like
/// `aeson-pretty-0.8.10` would mis-split on the first dash).
fn split_hackage_coord(coord: &str) -> Option<(String, String)> {
    // Stack's `original.hackage` may include a `@sha256:...` suffix; strip it.
    let coord = coord.split('@').next().unwrap_or(coord);
    let dash_idx = coord.rfind('-')?;
    // Declared spelling preserved (#943).
    let name = coord[..dash_idx].to_string();
    let version = coord[dash_idx + 1..].to_string();
    if name.is_empty() || version.is_empty() {
        return None;
    }
    Some((name, version))
}

/// F3 remediation: stack.yaml-only fallback when no sibling lockfile.
fn extract_resolver_from_stack_yaml(path: &Path) -> anyhow::Result<Option<StackSnapshot>> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| anyhow::anyhow!("read failed: {e}"))?;
    let parsed: StackYaml = serde_yaml::from_str(&text)
        .map_err(|e| anyhow::anyhow!("YAML parse failed: {e}"))?;
    Ok(parsed.resolver.map(|r| StackSnapshot {
        id: SnapshotId::Resolver(r),
        sha256: None,
        source: path.to_path_buf(),
    }))
}

// -----------------------------------------------------------------------
// *.cabal parsing (T013 + T022 + research §R4)
// -----------------------------------------------------------------------

fn parse_cabal_manifest(path: &Path) -> anyhow::Result<CabalManifest> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| anyhow::anyhow!("read failed: {e}"))?;

    // Declared spelling preserved (#943).
    let name = cabal_name_re()
        .captures(&text)
        .and_then(|c| c.get(1).map(|m| m.as_str().to_string()));
    let version = cabal_version_re()
        .captures(&text)
        .and_then(|c| c.get(1).map(|m| m.as_str().to_string()));
    let hpack_generated = hpack_header_re().is_match(&text);
    let flag_defaults = parse_flag_defaults(&text);
    let (stanzas, skipped_entries) = extract_stanzas_counting(&text, &flag_defaults);

    // #954 — the project's own declared license.
    //
    // Routed through the shared ladder (FR-008a). #957 implemented Haskell alone
    // and chose to DISCARD a value that would not canonicalise; that is now
    // superseded. The raw declaration is preserved instead, so emission mints a
    // non-listed license reference for it.
    //
    // The invariant #957 got right is kept: an unrecognised string is never
    // emitted *as though* it were a listed identifier. What changed is that it is
    // no longer thrown away — a `.cabal` carrying `AllRightsReserved` is stating
    // the most legally significant thing in the file, and dropping it leaves a
    // consumer unable to tell "no license declared" from "a license we could not
    // parse". Sibling ecosystems make the same case louder: sbt names are
    // free-form, so under drop-on-failure scala would emit nothing for its common
    // shape.
    let license = cabal_license_re()
        .captures(&text)
        .and_then(|c| c.get(1))
        .map(|m| m.as_str().trim())
        .filter(|raw| !raw.is_empty())
        .and_then(|raw| {
            waybill_catalog::declared_license::resolve(raw, path)
                .into_licenses()
                .into_iter()
                .next()
        });

    Ok(CabalManifest {
        name,
        version,
        license,
        stanzas,
        hpack_generated,
        origin: ManifestOrigin::Cabal,
        skipped_entries,
        partly_read: false,
    })
}

/// Issue #955 — flag defaults declared by `flag <name>` blocks.
///
/// Keys are lowercased: Cabal flag names are case-insensitive. A flag block
/// that omits `default:` defaults to **True**, per the Cabal specification —
/// so an absent entry and a `default: True` entry mean the same thing and this
/// map only needs to record what it saw.
fn parse_flag_defaults(text: &str) -> HashMap<String, bool> {
    let mut out = HashMap::new();
    let mut current: Option<(String, usize)> = None;
    for line in text.lines() {
        let indent = line.len() - line.trim_start().len();
        let t = line.trim();
        if t.is_empty() || t.starts_with("--") {
            continue;
        }
        // A line at or left of the `flag` keyword's indent closes the block.
        if let Some((_, flag_indent)) = &current {
            if indent <= *flag_indent {
                current = None;
            }
        }
        let lower = t.to_lowercase();
        if let Some(rest) = lower.strip_prefix("flag ") {
            let name = rest.trim();
            if !name.is_empty() {
                // Absent `default:` means True; recorded now and overwritten
                // below if the block states otherwise.
                out.insert(name.to_string(), true);
                current = Some((name.to_string(), indent));
            }
            continue;
        }
        if let Some((name, _)) = &current {
            if let Some(v) = lower.strip_prefix("default:") {
                match v.trim() {
                    "false" => {
                        out.insert(name.clone(), false);
                    }
                    "true" => {
                        out.insert(name.clone(), true);
                    }
                    _ => {}
                }
            }
        }
    }
    out
}

/// Evaluate a Cabal conditional under default flags.
///
/// `Some(bool)` only for conditions made purely of `flag(...)` terms, which are
/// the ones the declared defaults settle. `None` for everything else —
/// `os(...)`, `arch(...)`, `impl(...)`, and any combination containing them —
/// because those depend on the build environment and evaluating them would be
/// solving, not parsing.
fn eval_cabal_condition(cond: &str, flags: &HashMap<String, bool>) -> Option<bool> {
    let c = cond.trim().trim_end_matches(':').trim();
    // Lowest precedence first, so `a && b || c` groups as `(a && b) || c`.
    if let Some((l, r)) = split_top_level(c, "||") {
        return Some(eval_cabal_condition(&l, flags)? || eval_cabal_condition(&r, flags)?);
    }
    if let Some((l, r)) = split_top_level(c, "&&") {
        return Some(eval_cabal_condition(&l, flags)? && eval_cabal_condition(&r, flags)?);
    }
    let c = c.trim();
    // A fully parenthesised term.
    if let Some(inner) = c.strip_prefix('(').and_then(|r| r.strip_suffix(')')) {
        if split_top_level(inner, "||").is_none() || inner.contains("flag(") {
            return eval_cabal_condition(inner, flags);
        }
    }
    let (negated, body) = match c.strip_prefix('!') {
        Some(rest) => (true, rest.trim()),
        None => (false, c),
    };
    let lower = body.to_lowercase();
    let inner = lower.strip_prefix("flag(")?.strip_suffix(')')?;
    if inner.contains("&&") || inner.contains("||") || inner.contains('(') {
        return None;
    }
    // Cabal's default for an undeclared flag is True.
    let value = *flags.get(inner.trim()).unwrap_or(&true);
    Some(if negated { !value } else { value })
}

/// Split on the first top-level (unparenthesised) occurrence of `op`.
fn split_top_level(s: &str, op: &str) -> Option<(String, String)> {
    let bytes = s.as_bytes();
    let mut depth = 0i32;
    let mut i = 0usize;
    while i < bytes.len() {
        match bytes[i] {
            b'(' => depth += 1,
            b')' => depth -= 1,
            _ => {
                if depth == 0 && s[i..].starts_with(op) {
                    return Some((s[..i].to_string(), s[i + op.len()..].to_string()));
                }
            }
        }
        i += 1;
    }
    None
}

/// Issue #955 — is this stanza built under the manifest's DEFAULT flags?
///
/// Returns `false` ONLY when a `buildable: False` is reached under conditions
/// this parser can evaluate. It is deliberately one-directional: waybill does
/// not evaluate Cabal conditionals in general and should not start — that is a
/// solver, not a parser — so anything it cannot settle leaves the stanza
/// buildable.
///
/// Being wrong in that direction costs an extra component in the document.
/// Being wrong in the other direction marks a dependency the project really
/// does build as conditional, which is the failure mode #937 and #938 both
/// had: a reader quietly saying less than the project declared.
fn stanza_default_buildable(block: &str, flags: &HashMap<String, bool>) -> bool {
    // (indent, branch-is-taken) for each open conditional.
    let mut stack: Vec<(usize, Option<bool>)> = Vec::new();
    // The most recent `if` seen at a given indent, so `else` can negate it.
    let mut last_if: HashMap<usize, Option<bool>> = HashMap::new();
    let mut buildable = true;

    for line in block.lines() {
        let indent = line.len() - line.trim_start().len();
        let t = line.trim();
        if t.is_empty() || t.starts_with("--") {
            continue;
        }
        while stack.last().is_some_and(|(ci, _)| indent <= *ci) {
            stack.pop();
        }
        let lower = t.to_lowercase();
        if let Some(cond) = lower.strip_prefix("if ") {
            let taken = eval_cabal_condition(cond, flags);
            last_if.insert(indent, taken);
            stack.push((indent, taken));
            continue;
        }
        if lower == "else" {
            let taken = last_if.get(&indent).copied().flatten().map(|b| !b);
            stack.push((indent, taken));
            continue;
        }
        if let Some(v) = lower.strip_prefix("buildable:") {
            // An unevaluable condition anywhere above this line means we
            // cannot say whether it applies. Decline rather than guess.
            if stack.iter().any(|(_, c)| c.is_none()) {
                return true;
            }
            if stack.iter().all(|(_, c)| *c == Some(true)) {
                match v.trim() {
                    "false" => buildable = false,
                    "true" => buildable = true,
                    _ => {}
                }
            }
        }
    }
    buildable
}


/// Spec 1664 (#1731, research R5/R6) — the `rejected` candidates whose
/// directory a `callCabal2nix` on a literal path names, each with the `.nix`
/// files naming it.
///
/// `index` caches every such directory across projects. It is built on the
/// first call that has something to admit, and never when nothing was
/// rejected: `nix_files` walks the tree for `*.nix` only then, so a
/// repository #1032 drops nothing from neither lists nor opens a `.nix` file.
/// The shared walker does not collect them — that would register the Haskell
/// reader as claiming `flake.nix` in the repo report (m924), which it does not.
fn nix_admit(
    rootfs: &Path,
    nix_files: &dyn Fn() -> Vec<PathBuf>,
    index: &mut Option<BTreeMap<PathBuf, BTreeSet<PathBuf>>>,
    rejected: &[&PathBuf],
) -> Vec<(PathBuf, BTreeSet<PathBuf>)> {
    if rejected.is_empty() {
        return Vec::new();
    }
    let index = index.get_or_insert_with(|| {
        let mut idx: BTreeMap<PathBuf, BTreeSet<PathBuf>> = BTreeMap::new();
        for nix in &nix_files() {
            let Ok(text) = std::fs::read_to_string(nix) else {
                continue;
            };
            for (literal, _line) in nix_refs::callcabal2nix_paths(&text) {
                if let Some(dir) = nix_refs::resolve(nix, &literal, rootfs) {
                    idx.entry(dir).or_default().insert(nix.clone());
                }
            }
        }
        idx
    });
    rejected
        .iter()
        .filter_map(|c| {
            let files = index.get(c.parent()?)?;
            Some(((*c).clone(), files.clone()))
        })
        .collect()
}

/// Issue #1032 — the `.cabal` files a `cabal.project` declares as part of the
/// project.
///
/// A repository may carry `.cabal` files that are not packages it ships.
/// `haskell-language-server` has **75**: six that `cabal.project` declares, one
/// CI helper, and **68 test fixtures** under `ghcide-test/data/` and
/// `plugins/*/test/testdata/`. Emitting all of them produced coordinates like
/// `pkg:hackage/a@1.0.0` and `pkg:hackage/FieldSuggestions@0.1.0` — names that
/// exist on no registry, resolve to nothing, and match no advisory. Worse, a
/// fixture whose name collides with a real package (`simple-cabal`, `reload`)
/// yielded a *real* coordinate carrying a fixture's version, which looks
/// legitimate and is wrong.
///
/// This reverses a documented decision. The module header said the walk
/// "catches all `*.cabal`s regardless of the `cabal.project`'s `packages:`
/// field content" and that the body is a presence-only signal (research §R7).
/// The evidence is that the field is exactly the authority needed: it is the
/// project's own statement of which descriptors belong to it.
///
/// Returns `None` when the file declares no `packages:` at all, which means
/// "govern nothing" rather than "govern the empty set" — a `cabal.project` that
/// only sets `index-state` or constraints must not remove every package in the
/// tree.
fn parse_cabal_project_packages(text: &str) -> Option<Vec<String>> {
    let mut entries: Vec<String> = Vec::new();
    let mut seen_field = false;
    // `packages:` and `optional-packages:` both declare membership; an
    // optional package that is present on disk is still part of the project.
    let mut in_field = false;
    for raw in text.lines() {
        let line = raw.split(&['#'][..]).next().unwrap_or("");
        if line.trim().is_empty() {
            continue;
        }
        let indented = line.starts_with(' ') || line.starts_with('\t');
        let lower = line.trim().to_lowercase();
        let field = ["packages:", "optional-packages:"]
            .iter()
            .find(|f| lower.starts_with(*f))
            .copied();
        if let Some(f) = field {
            if !indented || !in_field {
                seen_field = true;
                in_field = true;
                let rest = line.trim()[f.len()..].trim();
                entries.extend(rest.split_whitespace().map(str::to_string));
                continue;
            }
        }
        if in_field && indented {
            // A continuation line of the field's list.
            entries.extend(line.split_whitespace().map(str::to_string));
            continue;
        }
        // Any other unindented field ends the list.
        if !indented {
            in_field = false;
        }
    }
    if !seen_field {
        return None;
    }
    Some(entries)
}

/// The package directories a `stack.yaml` declares: its `packages:` list, or
/// Stack's default `["."]` when the field is absent. Stack does not glob them.
/// `None` when the file can't be read or `packages:` isn't a list. Read as an
/// untyped value, so a `stack.yaml` in an older layout cannot break the
/// resolver read that `StackYaml` serves.
///
/// Shared by spec 1652's root-declared members and, since spec 1662, by
/// #1032's membership filter.
fn stack_yaml_packages(path: &Path) -> Option<Vec<String>> {
    let text = std::fs::read_to_string(path).ok()?;
    let v = serde_yaml::from_str::<serde_yaml::Value>(&text).ok()?;
    match v.get("packages") {
        Some(serde_yaml::Value::Sequence(seq)) => {
            Some(seq.iter().filter_map(|e| e.as_str().map(str::to_string)).collect())
        }
        Some(_) => None,
        None => Some(vec![".".to_string()]),
    }
}

/// Spec 1662 — the `.cabal` file hpack would generate for the `package.yaml`
/// at `path`: `<dir>/<name>.cabal`. Used only to decide membership through
/// #1032's matcher; never emitted.
///
/// hpack 0.38.3 names the file after the manifest's `name:`, and with no
/// `name:` after the directory (measured, research R1). A manifest this
/// reader could not read uses the directory name too.
fn hpack_stand_in(path: &Path, read: &hpack::ManifestRead) -> PathBuf {
    let dir = path.parent().unwrap_or_else(|| Path::new(""));
    let name = read
        .as_ref()
        .ok()
        .and_then(|(m, _)| m.name.clone())
        .or_else(|| dir.file_name().map(|n| n.to_string_lossy().into_owned()))
        .unwrap_or_default();
    dir.join(format!("{name}.cabal"))
}

/// Which of `candidates` the entries of a `cabal.project` at `project_dir`
/// declare.
///
/// Entries name directories (`./`, `./hls-graph`), globs (`./plugins/*`), or
/// `.cabal` files outright. A directory entry claims the `.cabal` files
/// directly inside it — not recursively, which is what keeps a fixture nested
/// under a declared package's `test/testdata/` out.
fn cabal_files_declared_by(
    project_dir: &Path,
    entries: &[String],
    candidates: &[PathBuf],
) -> HashSet<PathBuf> {
    use globset::{GlobBuilder, GlobSetBuilder};

    let mut builder = GlobSetBuilder::new();
    let mut any = false;
    for e in entries {
        let e = e.trim().trim_end_matches('/');
        if e.is_empty() {
            continue;
        }
        // Normalise `./foo` to `foo`, and `.` / `./` to the root itself.
        let rel = e.strip_prefix("./").unwrap_or(e);
        let pattern = if rel.is_empty() || rel == "." {
            "*.cabal".to_string()
        } else if rel.ends_with(".cabal") {
            rel.to_string()
        } else {
            // A directory (possibly containing globs): its own `.cabal`s.
            format!("{rel}/*.cabal")
        };
        // `literal_separator(true)` is load-bearing. globset's default lets
        // `*` span `/`, so the pattern `*.cabal` — what `packages: ./`
        // becomes — matched every `.cabal` anywhere in the tree, including
        // `ghcide-test/data/multi/b/b.cabal`. The filter then retained
        // everything and silently did nothing, which is indistinguishable
        // from working until you count what came out.
        let built = GlobBuilder::new(&pattern)
            .literal_separator(true)
            .build();
        if let Ok(g) = built {
            builder.add(g.compile_matcher().glob().clone());
            any = true;
        } else {
            tracing::debug!(target: "waybill::scan_fs::package_db::haskell", entry = %e, "haskell: unparseable cabal.project packages entry; ignored");
        }
    }
    if !any {
        return HashSet::new();
    }
    let Ok(set) = builder.build() else {
        return HashSet::new();
    };
    candidates
        .iter()
        .filter(|c| {
            c.strip_prefix(project_dir)
                .map(|rel| set.is_match(rel))
                .unwrap_or(false)
        })
        .cloned()
        .collect()
}

/// Extract per-stanza `build-depends:` + `build-tool-depends:` blocks
/// from a *.cabal body. Per research §R4.
/// Stanzas, plus the number of dependency entries that could not be read
/// across all of them (FR-012a).
fn extract_stanzas_counting(
    text: &str,
    flag_defaults: &HashMap<String, bool>,
) -> (Vec<CabalStanza>, usize) {
    let mut out: Vec<CabalStanza> = Vec::new();
    let mut skipped_entries: usize = 0;
    // Collect all stanza openers + their character offsets.
    let opener_matches: Vec<_> = cabal_stanza_re()
        .captures_iter(text)
        .filter_map(|caps| {
            let m = caps.get(0)?;
            let kind = caps.get(1).and_then(|k| {
                Some(match k.as_str().to_lowercase().as_str() {
                    "library" => StanzaKind::Library,
                    "executable" => StanzaKind::Executable,
                    "test-suite" => StanzaKind::TestSuite,
                    "benchmark" => StanzaKind::Benchmark,
                    "foreign-library" => StanzaKind::ForeignLibrary,
                    _ => return None,
                })
            })?;
            let label = caps.get(2).map(|l| l.as_str().to_string());
            Some((m.start(), m.end(), kind, label))
        })
        .collect();

    for (i, (_open_start, open_end, kind, label)) in opener_matches.iter().enumerate() {
        let block_start = *open_end;
        let block_end = opener_matches
            .get(i + 1)
            .map(|(next_start, _, _, _)| *next_start)
            .unwrap_or(text.len());
        let block = &text[block_start..block_end];

        let (build_depends, skipped_deps) = extract_declared_deps(block, "build-depends");
        let (build_tool_depends, skipped_tools) =
            extract_declared_deps(block, "build-tool-depends");
        skipped_entries += skipped_deps + skipped_tools;

        out.push(CabalStanza {
            kind: *kind,
            label: label.clone(),
            build_depends,
            build_tool_depends,
            default_buildable: stanza_default_buildable(block, flag_defaults),
        });
    }
    (out, skipped_entries)
}

/// Every dependency declared by every `<field>:` block in a stanza.
///
/// One block per occurrence (milestone 895) — the previous implementation
/// took `Regex::captures`, singular, and saw only the first.
fn extract_declared_deps(block: &str, field: &str) -> (Vec<DeclaredDep>, usize) {
    let mut deps = Vec::new();
    let mut skipped = 0usize;
    for body in extract_field_blocks(block, field) {
        let (d, s) = parse_dep_list_counting(&body);
        deps.extend(d);
        skipped += s;
    }
    (deps, skipped)
}

/// Parse a comma-separated dep list (potentially multi-line) into
/// `Vec<DeclaredDep>`. Each entry is `<name> [<range>]`; we split on
/// first whitespace to separate name from range.
/// Whether a token is a legal cabal package name.
///
/// Cabal's grammar is alphanumerics and hyphens, with at least one component
/// that is not purely numeric. Without this check anything surviving the
/// comma split became a component — a `!!!not-a-package` entry was emitted as
/// `pkg:hackage/!!!not-a-package`, which no registry resolves and which a
/// consumer cannot distinguish from a real dependency.
fn is_valid_cabal_package_name(name: &str) -> bool {
    !name.is_empty()
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
        && name.chars().any(|c| c.is_ascii_alphabetic())
}

/// Entries, plus the number that could not be read.
///
/// Milestone 895 (FR-012): an unreadable entry yields nothing rather than a
/// guess, and its readable siblings are unaffected. Closing at list
/// granularity instead would delete the siblings — trading an accuracy
/// failure for a larger completeness one, which is the reasoning recorded in
/// the spec's Fail Closed clarification.
fn parse_dep_list_counting(body: &str) -> (Vec<DeclaredDep>, usize) {
    // Flatten multi-line continuations: collapse whitespace + newlines.
    let flattened: String = body
        .lines()
        .map(|l| l.trim())
        .collect::<Vec<_>>()
        .join(" ");
    let mut out: Vec<DeclaredDep> = Vec::new();
    let mut skipped: usize = 0;
    for entry_str in flattened.split(',') {
        let trimmed = entry_str.trim();
        if trimmed.is_empty() {
            continue;
        }
        let (raw_name, range) = match trimmed.split_once(char::is_whitespace) {
            Some((name, rest)) => (name, Some(rest.trim().to_string())),
            None => (trimmed, None),
        };
        // A `build-tool-depends` entry is `package:executable`. The package
        // is the declared name; the executable is carried separately.
        let (name, executable) = match raw_name.split_once(':') {
            Some((pkg, exe)) if !pkg.is_empty() && !exe.is_empty() => {
                (pkg, Some(exe.to_lowercase()))
            }
            _ => (raw_name, None),
        };
        if !is_valid_cabal_package_name(name) {
            skipped += 1;
            tracing::debug!(
                target: "waybill::scan_fs::package_db::haskell",
                entry = %trimmed,
                "haskell: dependency entry is not a valid cabal package name; skipping"
            );
            continue;
        }
        out.push(DeclaredDep {
            // The DECLARED spelling, verbatim (#943).
            //
            // Hackage package names are case-sensitive. Lowercasing produced
            // `pkg:hackage/quickcheck` for `QuickCheck` (which resolves to
            // nothing) and `pkg:hackage/diff` for `Diff` — and `diff` is a
            // real, DIFFERENT package, so that one failed silently with a
            // confident wrong answer rather than a 404.
            //
            // Case folding still happens wherever names are MATCHED (against
            // freeze pins, against local package names); it just no longer
            // happens where identity is MINTED.
            name: name.to_string(),
            range,
            executable,
            all_ranges: Vec::new(),
        });
    }
    (out, skipped)
}

// -----------------------------------------------------------------------
// Q2 union of multi-stanza build-depends (T023 + Q2 most-binding-wins)
// -----------------------------------------------------------------------

fn collect_design_tier_deps(manifest: &CabalManifest) -> Vec<(DeclaredDep, LifecycleScope)> {
    // Milestone 895: the accumulator carries EVERY constraint declared for a
    // name, and every executable, not only the first.
    //
    // The previous shape kept the first `DeclaredDep` and merged only scope,
    // so a package declared in two stanzas with different constraints lost
    // one of them silently. That mattered little while the constraint also
    // appeared in the identifier; now that the identifier is versionless the
    // constraint record is its only carrier (FR-007).
    let mut by_name: HashMap<String, (DeclaredDep, LifecycleScope, BTreeSet<String>, BTreeSet<String>)> =
        HashMap::new();

    let record = |dep: &DeclaredDep, scope: LifecycleScope, map: &mut HashMap<_, _>| {
        let entry = map
            .entry(dep.name.clone())
            .or_insert_with(|| (dep.clone(), scope, BTreeSet::new(), BTreeSet::new()));
        let (_, s, ranges, execs): &mut (DeclaredDep, LifecycleScope, BTreeSet<String>, BTreeSet<String>) = entry;
        *s = merge_scope(*s, scope);
        if let Some(r) = dep.range.as_ref().filter(|r| !r.trim().is_empty()) {
            ranges.insert(r.clone());
        }
        if let Some(e) = dep.executable.as_ref() {
            execs.insert(e.clone());
        }
    };

    for stanza in &manifest.stanzas {
        let scope = stanza_lifecycle_scope(stanza.kind);
        for dep in &stanza.build_depends {
            record(dep, scope, &mut by_name);
        }
        for dep in &stanza.build_tool_depends {
            // A build tool is build-time regardless of the stanza containing
            // it (FR-010).
            record(dep, LifecycleScope::Development, &mut by_name);
        }
    }

    by_name
        .into_values()
        .map(|(mut dep, scope, ranges, execs)| {
            // Fold every distinct constraint into the entry, sorted so the
            // emitted record is byte-stable across runs.
            dep.range = if ranges.is_empty() {
                None
            } else {
                Some(ranges.iter().cloned().collect::<Vec<_>>().join(", "))
            };
            dep.all_ranges = ranges.into_iter().collect();
            dep.executable = execs.into_iter().next();
            (dep, scope)
        })
        .collect()
}

// -----------------------------------------------------------------------
// Component builders (T012 + T018 + T019 + T024)
// -----------------------------------------------------------------------

fn build_freeze_component(entry: &CabalFreezeEntry) -> PackageDbEntry {
    match entry {
        CabalFreezeEntry::ExactPin { name, version, source } => {
            let purl_str = format!("pkg:hackage/{name}@{version}");
            let purl = Purl::new(&purl_str)
                .unwrap_or_else(|_| fallback_purl());
            let mut extra_annotations = base_annotations("hackage-freeze");
            apply_ghc_stdlib_annotation(&mut extra_annotations, name);
            // Spec 1986 (research R2): `cabal.project.freeze` pins versions,
            // not what each package depends on.
            waybill_catalog::entry::DependenciesUnread::List.mark(&mut extra_annotations);
            PackageDbEntry {
                extra_source_paths: Vec::new(),
                depends_ecosystem: None,
                purl,
                name: name.clone(),
                version: version.clone(),
                arch: None,
                source_path: source.to_string_lossy().into_owned(),
                depends: Vec::new(),
                maintainer: None,
                licenses: Vec::new(),
                lifecycle_scope: Some(LifecycleScope::Runtime),
                requirement_ranges: Vec::new(),
                source_type: Some("hackage-freeze".to_string()),
                buildinfo_status: None,
                sbom_tier: Some(waybill_common::types::vocab::SbomTier::Source),
                evidence_kind: Some(waybill_common::types::vocab::EvidenceKind::CabalFreeze),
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
                shade_relocation: None,
                extra_annotations,
                binary_role: None,
                build_inclusion: None,
            }
        }
        CabalFreezeEntry::RangeConstraint { name, range } => {
            // Versionless, like every other design-tier component (#938).
            //
            // This used to sanitise the RANGE into the version slot, producing
            // `pkg:hackage/base@>=4.11_&&_<4.22` — syntactically a PURL,
            // semantically meaningless, resolvable against nothing. m895
            // removed exactly that shape from the `build-depends:` path; the
            // freeze path kept it, and nothing noticed because a range-only
            // freeze entry also suppressed the design-tier component that
            // would have contradicted it.
            //
            // Now that a range no longer suppresses the declaration (FR-007d),
            // the two would BOTH emit, and a fake-versioned PURL is a distinct
            // component from the real versionless one — one dependency, two
            // entries. Dropping the fabricated version makes the PURLs equal,
            // so the m936 union merges them into one component carrying both
            // constraints, which is what the project actually declared.
            let purl_str = format!("pkg:hackage/{name}");
            let purl = Purl::new(&purl_str).unwrap_or_else(|_| fallback_purl());
            let mut extra_annotations = base_annotations("hackage-freeze");
            apply_ghc_stdlib_annotation(&mut extra_annotations, name);
            // Milestone 236 (C151), corrected by #956. This entry came OUT of a
            // freeze file, so telling the operator there is no lockfile to fall
            // back to described the opposite of the situation. The freeze exists
            // and named this package; it gave a range instead of a pin.
            extra_annotations.insert(
                "waybill:unresolved-reason".to_string(),
                serde_json::Value::String(REASON_FREEZE_RANGE_NOT_PIN.to_string()),
            );
            PackageDbEntry {
                extra_source_paths: Vec::new(),
                depends_ecosystem: None,
                purl,
                name: name.clone(),
                version: String::new(),
                arch: None,
                source_path: String::new(),
                depends: Vec::new(),
                maintainer: None,
                licenses: Vec::new(),
                lifecycle_scope: Some(LifecycleScope::Runtime),
                requirement_ranges: vec![range.clone()],
                source_type: Some("hackage-freeze".to_string()),
                buildinfo_status: None,
                sbom_tier: Some(waybill_common::types::vocab::SbomTier::Design),
                evidence_kind: Some(waybill_common::types::vocab::EvidenceKind::CabalFreeze),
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
                shade_relocation: None,
                extra_annotations,
                binary_role: None,
                build_inclusion: None,
            }
        }
    }
}

fn build_stack_lock_component(entry: &StackLockEntry) -> PackageDbEntry {
    let purl_str = format!("pkg:hackage/{}@{}", entry.name, entry.version);
    let purl = Purl::new(&purl_str).unwrap_or_else(|_| fallback_purl());
    let mut extra_annotations = base_annotations("hackage-stack-lock");
    apply_ghc_stdlib_annotation(&mut extra_annotations, &entry.name);
    // Spec 1986 (research R2): `stack.yaml.lock` pins packages, not what
    // each depends on.
    waybill_catalog::entry::DependenciesUnread::List.mark(&mut extra_annotations);
    PackageDbEntry {
        extra_source_paths: Vec::new(),
        depends_ecosystem: None,
        purl,
        name: entry.name.clone(),
        version: entry.version.clone(),
        arch: None,
        source_path: entry.source.to_string_lossy().into_owned(),
        depends: Vec::new(),
        maintainer: None,
        licenses: Vec::new(),
        lifecycle_scope: Some(LifecycleScope::Runtime),
        requirement_ranges: Vec::new(),
        source_type: Some("hackage-stack-lock".to_string()),
        buildinfo_status: None,
        sbom_tier: Some(waybill_common::types::vocab::SbomTier::Source),
        evidence_kind: Some(waybill_common::types::vocab::EvidenceKind::StackYamlLock),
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
        shade_relocation: None,
        extra_annotations,
        binary_role: None,
        build_inclusion: None,
    }
}

fn build_snapshot_placeholder(snapshot: &StackSnapshot) -> PackageDbEntry {
    let version_slot = snapshot
        .sha256
        .clone()
        .unwrap_or_else(|| "unspecified".to_string());
    let (purl_str, name) = match &snapshot.id {
        SnapshotId::Resolver(r) if r.starts_with("lts-") || r.starts_with("nightly-") => {
            (format!("pkg:generic/stackage-{r}@{version_slot}"), r.clone())
        }
        SnapshotId::Resolver(r) => (format!("pkg:generic/{r}@{version_slot}"), r.clone()),
        // Spec 1663 research R4: purl-spec's `download_url` qualifier keeps
        // the URL; the sha256 keeps distinct snapshots distinct.
        SnapshotId::Url(u) => (
            format!("pkg:generic/stack-snapshot@{version_slot}?download_url={}", encode_purl_segment(u)),
            "stack-snapshot".to_string(),
        ),
    };
    let purl = Purl::new(&purl_str).unwrap_or_else(|_| fallback_purl());
    let mut extra_annotations: BTreeMap<String, serde_json::Value> = BTreeMap::new();
    extra_annotations.insert(
        "waybill:source-type".to_string(),
        serde_json::Value::String("hackage-snapshot".to_string()),
    );
    if let SnapshotId::Resolver(r) = &snapshot.id {
        extra_annotations.insert("waybill:stackage-resolver".to_string(), serde_json::Value::String(r.clone()));
    }
    let sbom_tier = if snapshot.sha256.is_some() {
        waybill_common::types::vocab::SbomTier::Source
    } else {
        waybill_common::types::vocab::SbomTier::Design
    };
    PackageDbEntry {
        extra_source_paths: Vec::new(),
        depends_ecosystem: None,
        purl,
        name,
        version: version_slot,
        arch: None,
        source_path: snapshot.source.to_string_lossy().into_owned(),
        depends: Vec::new(),
        maintainer: None,
        licenses: Vec::new(),
        lifecycle_scope: Some(LifecycleScope::Runtime),
        requirement_ranges: Vec::new(),
        source_type: Some("hackage-snapshot".to_string()),
        buildinfo_status: None,
        sbom_tier: Some(sbom_tier),
        evidence_kind: Some(waybill_common::types::vocab::EvidenceKind::StackYamlLock),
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
        shade_relocation: None,
        extra_annotations,
        binary_role: None,
        build_inclusion: None,
    }
}

fn build_main_module(
    manifest: &CabalManifest,
    cabal_path: &Path,
    union_dep_names: &[String],
) -> Option<PackageDbEntry> {
    let name = manifest
        .name
        .clone()
        .or_else(|| {
            cabal_path
                .parent()
                .and_then(|p| p.file_name())
                .and_then(|s| s.to_str())
                // Directory name used verbatim (#943); folding its case
                // would be one more guess on top of the fallback itself.
                .map(|s| s.to_string())
        })
        .unwrap_or_else(|| "unknown".to_string());
    if name.is_empty() {
        return None;
    }
    // Milestone 197 US3 (#567): emit versionless canonical PURL per
    // purl-spec when the .cabal / stack.yaml manifest has no `version:` —
    // matches m191 fix pattern.
    let raw_version = manifest.version.clone();
    let version = raw_version
        .clone()
        .unwrap_or_else(|| "0.0.0-unknown".to_string());

    let purl_str = if raw_version.as_deref().unwrap_or("").is_empty() {
        format!("pkg:hackage/{name}")
    } else {
        format!("pkg:hackage/{name}@{version}")
    };
    let purl = Purl::new(&purl_str).ok()?;

    // Filter union_dep_names to exclude self-ref (the main-module's own name).
    let depends: Vec<String> = union_dep_names
        .iter()
        .filter(|n| *n != &name)
        .cloned()
        .collect();

    let mut extra_annotations: BTreeMap<String, serde_json::Value> = BTreeMap::new();
    extra_annotations.insert(
        "waybill:component-role".to_string(),
        serde_json::Value::String("main-module".to_string()),
    );
    extra_annotations.insert(
        "waybill:source-type".to_string(),
        serde_json::Value::String("hackage-main-module".to_string()),
    );
    // #1786 — the project's own manifest establishes its version, with or
    // without a lockfile, as Cargo, pip and npm main modules are `source`.
    // Its dependencies keep their own tier.
    let sbom_tier = waybill_common::types::vocab::SbomTier::Source;

    Some(PackageDbEntry {
        extra_source_paths: Vec::new(),
        depends_ecosystem: None,
        purl,
        name,
        version,
        arch: None,
        source_path: cabal_path.to_string_lossy().into_owned(),
        depends,
        maintainer: None,
        // #954 — the project's own declared license. This component is the
        // local project, which is usually not a published package, so
        // enrichment has no registry record to draw on: read here or absent
        // forever.
        licenses: manifest.license.iter().cloned().collect(),
        lifecycle_scope: None,
        requirement_ranges: Vec::new(),
        source_type: Some("hackage-main-module".to_string()),
        buildinfo_status: None,
        sbom_tier: Some(sbom_tier),
        // FR-002 — the document records WHICH file was the source of truth.
        // An operator filtering on evidence can tell a project described from
        // its hpack manifest from one described from a `*.cabal`, which is the
        // whole point of resolving the two-sources question in one direction.
        evidence_kind: Some(
            match manifest.origin {
                ManifestOrigin::Hpack => waybill_common::types::vocab::EvidenceKind::HpackManifest,
                ManifestOrigin::Cabal => waybill_common::types::vocab::EvidenceKind::CabalPkgDescriptor,
            },
        ),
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
        shade_relocation: None,
        extra_annotations,
        binary_role: None,
        build_inclusion: None,
    })
}

/// Issue #955 — dependency names declared by at least one stanza that IS built
/// under the manifest's default flags.
///
/// `None` when every stanza is default-buildable, which is the overwhelmingly
/// common case and the byte-identity guarantee: with nothing proven
/// unbuildable there is nothing to classify, and the caller skips the pass
/// entirely rather than computing a set it would compare everything against.
fn names_in_default_build(manifest: &CabalManifest) -> Option<HashSet<String>> {
    if manifest.stanzas.iter().all(|s| s.default_buildable) {
        return None;
    }
    Some(
        manifest
            .stanzas
            .iter()
            .filter(|s| s.default_buildable)
            .flat_map(|s| s.build_depends.iter().chain(s.build_tool_depends.iter()))
            .map(|d| d.name.to_lowercase())
            .collect(),
    )
}

/// Issue #956 — the C151 reason a Haskell design-tier component carries.
///
/// Milestone 236 gave this reader one string, `declared in stack.yaml /
/// .cabal; no stack.yaml.lock fallback`, and used it for every situation. The
/// annotation exists to tell an operator why a component has no resolved
/// version so they know what to do about it, and one string cannot do that for
/// two toolchains: a cabal-only project was told to look for a
/// `stack.yaml.lock` in a repository that has no `stack.yaml`, has never had
/// one, and would not gain versions by acquiring one. Its actual remedy is
/// `cabal freeze`, which the message did not mention.
const REASON_STACK_NO_LOCK: &str = "declared in stack.yaml / .cabal; no stack.yaml.lock fallback";
/// Spec 1678 (FR-009): a `stack.yaml.lock` governs this package, and does not
/// pin this dependency because the snapshot sets its version. The lock is
/// present, so the string above would be false. Non-boot snapshot versions
/// are out of the spec's scope, and the string says so.
pub const REASON_STACK_SNAPSHOT: &str =
    "declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read";
const REASON_CABAL_NO_FREEZE: &str =
    "declared in .cabal / package.yaml; no cabal.project.freeze fallback";
/// A freeze file exists and named this package, but with a range rather than a
/// pin. Neither string above fits: the project HAS the lockfile both of them
/// tell the operator to go and produce.
const REASON_FREEZE_RANGE_NOT_PIN: &str =
    "declared in cabal.project.freeze as a version range, not a pin";

/// Whether a `stack.yaml` governs this `.cabal`, i.e. sits in its directory or
/// any ancestor of it — the standard Stack layout, where one `stack.yaml` at
/// the project root governs the packages beneath it.
///
/// Path-shape only. A `stack.yaml` elsewhere in the scan (a sibling project in
/// a monorepo) does not make this package a Stack package, which is the case
/// that produced the wrong message.
fn stack_governs(cabal_path: &Path, stack_yaml_paths: &[PathBuf]) -> bool {
    let Some(cabal_dir) = cabal_path.parent() else {
        return false;
    };
    stack_yaml_paths.iter().any(|sy| {
        sy.parent()
            .is_some_and(|stack_dir| cabal_dir.starts_with(stack_dir))
    })
}

fn build_design_tier_components(
    manifest: &CabalManifest,
    cabal_path: &Path,
    local_package_names: &HashSet<String>,
    stack_yaml_paths: &[PathBuf],
    stack_locked: bool,
) -> Vec<PackageDbEntry> {
    let reason = if stack_locked {
        REASON_STACK_SNAPSHOT
    } else if stack_governs(cabal_path, stack_yaml_paths) {
        REASON_STACK_NO_LOCK
    } else {
        REASON_CABAL_NO_FREEZE
    };
    let mut out = Vec::new();
    // Filter out self-ref: the main-module's own package name doesn't emit
    // as a separate dep component (would collide via PURL dedup anyway).
    //
    // The filter spans EVERY package defined in this scan, not just this
    // manifest's own name (#936). A `build-depends:` on a sibling package in
    // the same repository names a local package, which already emits as a
    // main module carrying its real version. Emitting it again from the
    // dependant's manifest produces a second, VERSIONLESS component for the
    // same package — a phantom that is unreachable from the root and drags
    // `waybill:graph-completeness` to `partial` for a reason that is an
    // artifact of the scan rather than a property of the project.
    let main_name = manifest.name.clone().unwrap_or_default();
    // Issue #955 — names that survive into the default build. `None` means
    // every stanza is built, so nothing is reclassified.
    let default_build_names = names_in_default_build(manifest);
    for (dep, mut scope) in collect_design_tier_deps(manifest) {
        // A dependency declared ONLY by stanzas that are not built under the
        // declared flag defaults. It stays in the document — dropping a
        // declared dependency because one configuration excludes it is its own
        // wrong answer, and a reader that silently omits what the project
        // declared is the failure #937 and #938 both had. It is marked instead,
        // so a consumer filtering to a default build can exclude it and one
        // auditing what the project can build still sees it.
        //
        // Narrowed to deps that would otherwise be RUNTIME. `LifecycleScope`
        // is a flat enum, so `Optional` replaces rather than refines: a dep
        // exclusive to a disabled test-suite would go `Development ->
        // Optional`, losing the more specific scope in order to say something
        // the Development scope already implied, since both are non-runtime
        // and both emit CDX `scope: "excluded"`. The classification is only
        // worth making where it changes the answer — a library or executable
        // stanza whose dep would otherwise read as a runtime dependency of the
        // project, which is the case the issue reported.
        let conditional = default_build_names
            .as_ref()
            .is_some_and(|built| !built.contains(&dep.name.to_lowercase()))
            && scope == LifecycleScope::Runtime;
        if conditional {
            scope = LifecycleScope::Optional;
        }
        // Compared case-insensitively (#943): identity now preserves the
        // declared spelling, and two manifests in one repository may spell the
        // same local package differently.
        if dep.name.eq_ignore_ascii_case(&main_name)
            || local_package_names
                .iter()
                .any(|l| l.eq_ignore_ascii_case(&dep.name))
        {
            continue;
        }
        // Milestone 895 (#891) — a declared dependency has no RESOLVED version,
        // so the identifier carries no version segment.
        //
        // Previously the declared CONSTRAINT was sanitised into the version
        // slot, producing `pkg:hackage/base@>=4.11_&&_<4.22` — syntactically
        // a PURL, semantically meaningless, resolvable against nothing. A
        // constraint describes an acceptable set; a version names one member
        // of it, and the formats model only the latter. The `unspecified`
        // sentinel the fallback used was the same error in milder form.
        //
        // The constraint is not lost: it is carried in
        // `waybill:requirement-ranges` below, catalogued as C20, which is now
        // its sole carrier.
        //
        // Matches the convention the cargo, gem, pip, nuget, cmake and vcpkg
        // readers already use for the same situation. The `ghc` / stackage
        // resolver placeholders are a different code path and keep theirs.
        let purl_str = format!("pkg:hackage/{}", dep.name);
        let purl = match Purl::new(&purl_str) {
            Ok(p) => p,
            Err(_) => continue,
        };
        let mut extra_annotations = base_annotations("hackage-cabal-design");
        if conditional {
            // C122's open enum of mechanisms that produced `LifecycleScope::
            // Optional`. No new catalog row: the row exists to say WHICH
            // construct made a dependency optional, and "declared only by a
            // stanza that `buildable: False` excludes from the default build"
            // is one of those constructs.
            extra_annotations.insert(
                "waybill:optional-derivation".to_string(),
                serde_json::Value::String("cabal-flag-disabled-stanza".to_string()),
            );
        }
        // `waybill:requirement-ranges` is NOT written into the annotation bag.
        //
        // It used to be written here AND into the typed `requirement_ranges`
        // field below, and the emitters render both — so every component
        // carried the property twice (#940). Worse than redundant: only the
        // typed field participates in the cross-manifest union, so once a
        // dependency was declared in two manifests the annotation copy held a
        // stale subset of the constraints while the typed copy held the truth.
        // Two properties of the same name disagreeing is a worse document than
        // either alone.
        //
        // The typed field is the carrier, as it is for every other reader
        // (dart, cocoapods, composer, scala, pip, npm). The emitter maps it to
        // C20 `waybill:requirement-ranges` across all three formats, so the
        // wire contract is unchanged.
        // Milestone 895 (#891) — the executable a `build-tool-depends` entry
        // names. The identifier carries the package alone so it resolves
        // against the registry; this keeps the pair the project declared
        // recoverable (FR-010b).
        if let Some(exe) = dep.executable.as_ref() {
            extra_annotations.insert(
                "waybill:cabal-build-tool-executable".to_string(),
                serde_json::Value::String(exe.clone()),
            );
        }
        apply_ghc_stdlib_annotation(&mut extra_annotations, &dep.name);
        // Milestone 236 (C151), corrected by #956: the reason names the
        // toolchain this package actually uses.
        extra_annotations.insert(
            "waybill:unresolved-reason".to_string(),
            serde_json::Value::String(reason.to_string()),
        );
        out.push(PackageDbEntry {
            extra_source_paths: Vec::new(),
            depends_ecosystem: None,
            purl,
            name: dep.name.clone(),
            // No resolved version, and the constraint is not one — it lives
            // in `requirement_ranges` below (milestone 895).
            version: String::new(),
            arch: None,
            source_path: cabal_path.to_string_lossy().into_owned(),
            depends: Vec::new(),
            maintainer: None,
            licenses: Vec::new(),
            lifecycle_scope: Some(scope),
            // Every distinct constraint declared for this name (FR-007).
            requirement_ranges: if dep.all_ranges.is_empty() {
                dep.range.clone().into_iter().collect()
            } else {
                dep.all_ranges.clone()
            },
            source_type: Some("hackage-cabal-design".to_string()),
            buildinfo_status: None,
            sbom_tier: Some(waybill_common::types::vocab::SbomTier::Design),
            // FR-002, as above: the evidence names the file kind it came from.
            evidence_kind: Some(
                match manifest.origin {
                    ManifestOrigin::Hpack => waybill_common::types::vocab::EvidenceKind::HpackManifest,
                    ManifestOrigin::Cabal => waybill_common::types::vocab::EvidenceKind::CabalPkgDescriptor,
                },
            ),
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
            shade_relocation: None,
            extra_annotations,
            binary_role: None,
            build_inclusion: None,
        });
    }
    out
}

// -----------------------------------------------------------------------
// Q3 Hpack detect-and-warn (T026 + FR-015)
// -----------------------------------------------------------------------

fn emit_hpack_warnings(
    cabal_manifests: &[(PathBuf, CabalManifest)],
    package_yaml_paths: &[PathBuf],
) {
    let package_yaml_dirs: HashSet<PathBuf> = package_yaml_paths
        .iter()
        .filter_map(|p| p.parent().map(|d| d.to_path_buf()))
        .collect();
    for (cabal_path, manifest) in cabal_manifests {
        if !manifest.hpack_generated {
            continue;
        }
        let Some(cabal_dir) = cabal_path.parent() else {
            continue;
        };
        if !package_yaml_dirs.contains(cabal_dir) {
            continue;
        }
        let package_yaml = cabal_dir.join("package.yaml");
        tracing::warn!(
            target: "waybill::scan_fs::package_db::haskell",
            cabal_path = %cabal_path.display(),
            package_yaml = %package_yaml.display(),
            // FR-004a — the old text ended "run 'hpack' to regenerate before
            // scanning if package.yaml has been edited". That was sound while
            // the generated file was the only thing read: regenerating it was
            // the operator's only way to be described accurately. Under FR-002
            // waybill reads the manifest, so regenerating changes nothing
            // about the document — and instructing an operator to perform a
            // step that cannot affect the output is worse than silence,
            // because it looks like a remedy.
            "haskell: Hpack-generated *.cabal detected alongside package.yaml — \
             the package.yaml is the source of truth and the generated file is \
             suppressed (FR-002); if the two disagree, the document describes \
             the package.yaml",
        );
    }
}

// -----------------------------------------------------------------------
// Helpers — annotations + utilities
// -----------------------------------------------------------------------

fn base_annotations(source_type: &str) -> BTreeMap<String, serde_json::Value> {
    let mut m: BTreeMap<String, serde_json::Value> = BTreeMap::new();
    m.insert(
        "waybill:source-type".to_string(),
        serde_json::Value::String(source_type.to_string()),
    );
    m
}

fn apply_ghc_stdlib_annotation(
    annotations: &mut BTreeMap<String, serde_json::Value>,
    name: &str,
) {
    if GHC_STDLIB_ALLOWLIST
        .iter()
        .any(|s| s.eq_ignore_ascii_case(name))
    {
        annotations.insert(
            "waybill:ghc-stdlib".to_string(),
            serde_json::Value::String("true".to_string()),
        );
    }
}

fn fallback_purl() -> Purl {
    Purl::new("pkg:hackage/unknown@unknown").expect("fallback PURL")
}

// -----------------------------------------------------------------------
// Unit tests
// -----------------------------------------------------------------------

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;

    #[test]
    fn merge_scope_runtime_wins() {
        assert_eq!(
            merge_scope(LifecycleScope::Runtime, LifecycleScope::Development),
            LifecycleScope::Runtime
        );
        assert_eq!(
            merge_scope(LifecycleScope::Development, LifecycleScope::Runtime),
            LifecycleScope::Runtime
        );
    }

    #[test]
    fn merge_scope_development_idempotent() {
        assert_eq!(
            merge_scope(LifecycleScope::Development, LifecycleScope::Development),
            LifecycleScope::Development
        );
    }

    #[test]
    fn stanza_scope_mappings() {
        assert_eq!(stanza_lifecycle_scope(StanzaKind::Library), LifecycleScope::Runtime);
        assert_eq!(stanza_lifecycle_scope(StanzaKind::Executable), LifecycleScope::Runtime);
        assert_eq!(stanza_lifecycle_scope(StanzaKind::ForeignLibrary), LifecycleScope::Runtime);
        assert_eq!(stanza_lifecycle_scope(StanzaKind::TestSuite), LifecycleScope::Development);
        assert_eq!(stanza_lifecycle_scope(StanzaKind::Benchmark), LifecycleScope::Development);
    }

    #[test]
    fn parse_cabal_freeze_exact_pins() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("cabal.project.freeze");
        std::fs::write(
            &p,
            "constraints: aeson ==2.2.0.0,\n             text ==2.0.2,\n             base ==4.18.0.0\n",
        )
        .unwrap();
        let entries = parse_cabal_freeze(&p).unwrap();
        assert_eq!(entries.len(), 3);
        match &entries[0] {
            CabalFreezeEntry::ExactPin { name, version, source } => {
                assert_eq!(name, "aeson");
                assert_eq!(version, "2.2.0.0");
                // Spec 1665 (#1736): the pin names the file that pinned it.
                assert_eq!(source, &p);
            }
            _ => panic!("expected ExactPin"),
        }
    }

    #[test]
    fn parse_cabal_freeze_skips_flag_toggles() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("cabal.project.freeze");
        std::fs::write(
            &p,
            "constraints: foo +bar, baz ==1.0.0",
        )
        .unwrap();
        let entries = parse_cabal_freeze(&p).unwrap();
        assert_eq!(entries.len(), 1);
        match &entries[0] {
            CabalFreezeEntry::ExactPin { name, .. } => assert_eq!(name, "baz"),
            _ => panic!("expected ExactPin"),
        }
    }

    #[test]
    fn parse_cabal_freeze_range_constraint_emits_design_tier_variant() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("cabal.project.freeze");
        std::fs::write(&p, "constraints: text >=2.0 && <2.1").unwrap();
        let entries = parse_cabal_freeze(&p).unwrap();
        assert_eq!(entries.len(), 1);
        match &entries[0] {
            CabalFreezeEntry::RangeConstraint { name, range } => {
                assert_eq!(name, "text");
                assert_eq!(range, ">=2.0 && <2.1");
            }
            _ => panic!("expected RangeConstraint"),
        }
    }

    #[test]
    fn parse_stack_lock_schema_v1_extracts_snapshot_and_extras() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("stack.yaml.lock");
        std::fs::write(
            &p,
            r#"# Lock file, version 1
snapshots:
  - completed:
      sha256: abc123
      size: 100
      url: https://example.com/lts.yaml
    original:
      resolver: lts-22.0
packages:
  - completed:
      hackage: aeson-2.2.0.0@sha256:def,200
    original:
      hackage: aeson-2.2.0.0
  - completed:
      hackage: lens-5.2.3@sha256:ghi,300
    original:
      hackage: lens-5.2.3
"#,
        )
        .unwrap();
        let (entries, snapshots) = parse_stack_lock(&p).unwrap();
        assert_eq!(snapshots.len(), 1);
        assert_eq!(snapshots[0].id, SnapshotId::Resolver("lts-22.0".to_string()));
        assert_eq!(snapshots[0].sha256.as_deref(), Some("abc123"));
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].name, "aeson");
        assert_eq!(entries[0].version, "2.2.0.0");
        assert_eq!(entries[1].name, "lens");
        assert_eq!(entries[1].version, "5.2.3");
        // Spec 1665 (#1736): every pin names the lock that pinned it.
        assert!(entries.iter().all(|e| e.source == p), "{entries:?}");
    }

    #[test]
    fn validate_stack_lock_shape_rejects_missing_snapshots() {
        let v: serde_yaml::Value = serde_yaml::from_str("packages: []").unwrap();
        assert!(!validate_stack_lock_shape(&v));
    }

    #[test]
    fn validate_stack_lock_shape_accepts_valid() {
        let v: serde_yaml::Value = serde_yaml::from_str("snapshots: []\npackages: []").unwrap();
        assert!(validate_stack_lock_shape(&v));
    }

    /// Spec 1663 FR-000 (research R1): Stack writes a resolver as a plain
    /// string, `original: lts-24.35`, in hs-opentelemetry's root lock and
    /// lootbox's. The struct-only form rejected the whole file, packages too.
    #[test]
    fn parse_stack_lock_reads_a_string_original() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("stack.yaml.lock");
        std::fs::write(
            &p,
            "snapshots:\n\
             - completed:\n    sha256: 6406d803\n    size: 728959\n    url: https://raw.githubusercontent.com/commercialhaskell/stackage-snapshots/master/lts/24/35.yaml\n  original: lts-24.35\n\
             packages:\n\
             - completed:\n    hackage: aeson-2.2.0.0@sha256:def,200\n  original:\n    hackage: aeson-2.2.0.0\n",
        )
        .unwrap();
        let (entries, snapshots) = parse_stack_lock(&p).unwrap();
        assert_eq!(snapshots.len(), 1);
        assert_eq!(snapshots[0].id, SnapshotId::Resolver("lts-24.35".to_string()));
        assert_eq!(snapshots[0].source, p);
        assert_eq!(snapshots[0].sha256.as_deref(), Some("6406d803"));
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].name, "aeson");
    }

    #[test]
    fn parse_stack_lock_rejects_invalid_shape() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("stack.yaml.lock");
        std::fs::write(&p, "unrelated: data\nno_snapshots: true\n").unwrap();
        let result = parse_stack_lock(&p);
        assert!(result.is_err());
    }

    #[test]
    fn split_hackage_coord_handles_multi_dash_names() {
        let (name, version) = split_hackage_coord("aeson-pretty-0.8.10").unwrap();
        assert_eq!(name, "aeson-pretty");
        assert_eq!(version, "0.8.10");
    }

    #[test]
    fn split_hackage_coord_strips_sha_suffix() {
        let (name, version) =
            split_hackage_coord("aeson-2.2.0.0@sha256:abc,200").unwrap();
        assert_eq!(name, "aeson");
        assert_eq!(version, "2.2.0.0");
    }

    #[test]
    fn extract_resolver_from_stack_yaml_basic() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("stack.yaml");
        std::fs::write(&p, "resolver: lts-22.0\npackages:\n- .\n").unwrap();
        let snap = extract_resolver_from_stack_yaml(&p).unwrap().unwrap();
        assert_eq!(snap.id, SnapshotId::Resolver("lts-22.0".to_string()));
        assert!(snap.sha256.is_none());
    }

    #[test]
    fn parse_cabal_manifest_basic() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("my-app.cabal");
        std::fs::write(
            &p,
            r#"name: my-app
version: 1.2.3
license: BSD-3-Clause

library
  build-depends: base, text, aeson
"#,
        )
        .unwrap();
        let m = parse_cabal_manifest(&p).unwrap();
        assert_eq!(m.name.as_deref(), Some("my-app"));
        assert_eq!(m.version.as_deref(), Some("1.2.3"));
        assert!(!m.hpack_generated);
        assert_eq!(m.stanzas.len(), 1);
        assert_eq!(m.stanzas[0].kind, StanzaKind::Library);
        assert_eq!(m.stanzas[0].build_depends.len(), 3);
    }

    #[test]
    fn parse_cabal_manifest_multi_stanza() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("my-app.cabal");
        std::fs::write(
            &p,
            r#"name: my-app
version: 0.1.0

library
  build-depends: base, text

executable cli
  build-depends: base, optparse-applicative

test-suite spec
  build-depends: base, hspec

benchmark perf
  build-depends: base, criterion
"#,
        )
        .unwrap();
        let m = parse_cabal_manifest(&p).unwrap();
        assert_eq!(m.stanzas.len(), 4);
        assert_eq!(m.stanzas[0].kind, StanzaKind::Library);
        assert_eq!(m.stanzas[1].kind, StanzaKind::Executable);
        assert_eq!(m.stanzas[2].kind, StanzaKind::TestSuite);
        assert_eq!(m.stanzas[3].kind, StanzaKind::Benchmark);
    }

    #[test]
    fn parse_cabal_manifest_detects_hpack_header() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("my-app.cabal");
        std::fs::write(
            &p,
            r#"-- This file has been generated from package.yaml by hpack version 0.36.0.
name: my-app
version: 0.1.0
"#,
        )
        .unwrap();
        let m = parse_cabal_manifest(&p).unwrap();
        assert!(m.hpack_generated);
    }

    #[test]
    fn collect_design_tier_deps_q2_union_with_scope_merge() {
        let manifest = CabalManifest {
            name: Some("my-app".to_string()),
            version: Some("0.1.0".to_string()),
            license: None,
            stanzas: vec![
                CabalStanza {
                    kind: StanzaKind::Library,
                    label: None,
                    build_depends: vec![
                        DeclaredDep { name: "base".to_string(), range: None, executable: None, all_ranges: Vec::new() },
                        DeclaredDep { name: "text".to_string(), range: None, executable: None, all_ranges: Vec::new() },
                    ],
                    build_tool_depends: vec![],
                    default_buildable: true,
                },
                CabalStanza {
                    kind: StanzaKind::TestSuite,
                    label: Some("spec".to_string()),
                    build_depends: vec![
                        DeclaredDep { name: "base".to_string(), range: None, executable: None, all_ranges: Vec::new() },
                        DeclaredDep { name: "hspec".to_string(), range: None, executable: None, all_ranges: Vec::new() },
                    ],
                    build_tool_depends: vec![],
                    default_buildable: true,
                },
            ],
            hpack_generated: false,
            partly_read: false,
            origin: ManifestOrigin::Cabal,
            skipped_entries: 0,
        };
        let unioned: HashMap<String, LifecycleScope> = collect_design_tier_deps(&manifest)
            .into_iter()
            .map(|(d, s)| (d.name, s))
            .collect();
        // Q2 most-binding-wins: `base` appears in library + test, resolves to Runtime
        assert_eq!(unioned.get("base"), Some(&LifecycleScope::Runtime));
        // text only in library → Runtime
        assert_eq!(unioned.get("text"), Some(&LifecycleScope::Runtime));
        // hspec only in test-suite → Development
        assert_eq!(unioned.get("hspec"), Some(&LifecycleScope::Development));
    }

    #[test]
    fn build_freeze_component_purl_shape() {
        let entry = CabalFreezeEntry::ExactPin {
            name: "aeson".to_string(),
            version: "2.2.0.0".to_string(),
            source: PathBuf::from("cabal.project.freeze"),
        };
        let c = build_freeze_component(&entry);
        assert_eq!(c.purl.as_str(), "pkg:hackage/aeson@2.2.0.0");
    }

    #[test]
    fn build_freeze_component_ghc_stdlib_annotation_applied() {
        let entry = CabalFreezeEntry::ExactPin {
            name: "base".to_string(),
            version: "4.18.0.0".to_string(),
            source: PathBuf::from("cabal.project.freeze"),
        };
        let c = build_freeze_component(&entry);
        assert_eq!(
            c.extra_annotations.get("waybill:ghc-stdlib"),
            Some(&serde_json::Value::String("true".to_string()))
        );
    }

    #[test]
    fn build_freeze_component_no_ghc_stdlib_on_non_boot_lib() {
        let entry = CabalFreezeEntry::ExactPin {
            name: "aeson".to_string(),
            version: "2.2.0.0".to_string(),
            source: PathBuf::from("cabal.project.freeze"),
        };
        let c = build_freeze_component(&entry);
        assert!(!c.extra_annotations.contains_key("waybill:ghc-stdlib"));
    }

    // ------------------------------------------------------------------
    // Spec 1663: snapshot identity (research R3–R5)
    // ------------------------------------------------------------------

    const SS: &str = "https://raw.githubusercontent.com/commercialhaskell/stackage-snapshots/master";

    fn res(s: &str) -> Option<SnapshotId> {
        Some(SnapshotId::Resolver(s.to_string()))
    }

    fn map_url(u: &str) -> StackSnapshotOriginal {
        StackSnapshotOriginal::Map { resolver: None, url: Some(u.to_string()) }
    }

    #[test]
    fn spec1663_a_stackage_url_is_named_as_its_resolver() {
        assert_eq!(snapshot_identity(Some(&map_url(&format!("{SS}/lts/18/8.yaml"))), None), res("lts-18.8"));
        // The repository's nightly paths are unpadded; Stack's names are padded.
        assert_eq!(snapshot_identity(Some(&map_url(&format!("{SS}/nightly/2026/4/4.yaml"))), None), res("nightly-2026-04-04"));
        assert_eq!(snapshot_identity(Some(&map_url(&format!("{SS}/nightly/2024/11/23.yaml"))), None), res("nightly-2024-11-23"));
        // A mirror or another ref: matched on the path's last segments.
        assert_eq!(snapshot_identity(Some(&map_url("https://mirror.invalid/snaps/lts/22/44.yaml")), None), res("lts-22.44"));
    }

    #[test]
    fn spec1663_any_other_url_keeps_the_url() {
        for u in [
            "https://example.invalid/waybill-fixture-snap.yaml",
            "https://example.invalid/lts/x/8.yaml",
            "https://example.invalid/nightly/2024/may/7.yaml",
            "https://example.invalid/lts/18/8.yml",
        ] {
            assert_eq!(snapshot_identity(Some(&map_url(u)), None), Some(SnapshotId::Url(u.to_string())), "{u}");
        }
    }

    #[test]
    fn spec1663_which_field_names_the_snapshot() {
        let s = StackSnapshotOriginal::Resolver("lts-24.35".to_string());
        assert_eq!(snapshot_identity(Some(&s), Some(&format!("{SS}/lts/18/8.yaml"))), res("lts-24.35"));
        let m = StackSnapshotOriginal::Map { resolver: Some("lts-22.0".to_string()), url: None };
        assert_eq!(snapshot_identity(Some(&m), None), res("lts-22.0"));
        // `original.url` wins over a differing `completed.url`.
        assert_eq!(snapshot_identity(Some(&map_url(&format!("{SS}/lts/18/8.yaml"))), Some(&format!("{SS}/lts/19/2.yaml"))), res("lts-18.8"));
        // Neither in `original`: `completed.url`.
        let empty = StackSnapshotOriginal::Map { resolver: None, url: None };
        assert_eq!(snapshot_identity(Some(&empty), Some(&format!("{SS}/lts/19/2.yaml"))), res("lts-19.2"));
        assert_eq!(snapshot_identity(None, None), None);
        assert_eq!(snapshot_identity(Some(&StackSnapshotOriginal::Resolver("  ".to_string())), None), None);
    }

    #[test]
    fn spec1663_a_url_snapshot_purl_keeps_its_url() {
        let snap = StackSnapshot {
            id: SnapshotId::Url("https://example.invalid/waybill-fixture-snap.yaml".to_string()),
            sha256: Some("abc123".to_string()),
            source: PathBuf::from("pkg/stack.yaml.lock"),
        };
        let c = build_snapshot_placeholder(&snap);
        let purl = c.purl.as_str();
        assert!(purl.starts_with("pkg:generic/stack-snapshot@abc123?download_url="), "{purl}");
        assert!(purl.contains("example.invalid"), "{purl}");
        assert!(!c.extra_annotations.contains_key("waybill:stackage-resolver"));
        assert_eq!(c.source_path, "pkg/stack.yaml.lock");
    }

    #[test]
    fn build_snapshot_placeholder_lts_purl_shape() {
        let snap = StackSnapshot {
            id: SnapshotId::Resolver("lts-22.0".to_string()),
            sha256: Some("abc123".to_string()),
            source: PathBuf::from("stack.yaml.lock"),
        };
        let c = build_snapshot_placeholder(&snap);
        assert_eq!(c.purl.as_str(), "pkg:generic/stackage-lts-22.0@abc123");
    }

    #[test]
    fn build_snapshot_placeholder_nightly_purl_shape() {
        let snap = StackSnapshot {
            id: SnapshotId::Resolver("nightly-2024-01-15".to_string()),
            sha256: Some("xyz789".to_string()),
            source: PathBuf::from("stack.yaml.lock"),
        };
        let c = build_snapshot_placeholder(&snap);
        assert_eq!(c.purl.as_str(), "pkg:generic/stackage-nightly-2024-01-15@xyz789");
    }

    #[test]
    fn build_snapshot_placeholder_ghc_no_stackage_prefix() {
        let snap = StackSnapshot {
            id: SnapshotId::Resolver("ghc-9.6.4".to_string()),
            sha256: None,
            source: PathBuf::from("stack.yaml.lock"),
        };
        let c = build_snapshot_placeholder(&snap);
        assert_eq!(c.purl.as_str(), "pkg:generic/ghc-9.6.4@unspecified");
    }

    // ------------------------------------------------------------------
    // Issue #956 — the reason names the toolchain the project actually uses
    // ------------------------------------------------------------------


    /// A manifest that actually declares dependencies. The first version of
    /// these tests used `CabalManifest { name, ..Default::default() }`, which
    /// declares none — so `build_design_tier_components` returned an empty vec
    /// and the per-component assertions below iterated over nothing. The
    /// control assertion in each test is what caught that.
    fn manifest_with_deps(name: &str) -> CabalManifest {
        CabalManifest {
            name: Some(name.to_string()),
            version: Some("0.1.0".to_string()),
            license: None,
            stanzas: vec![CabalStanza {
                kind: StanzaKind::Library,
                label: None,
                build_depends: vec![
                    DeclaredDep { name: "aeson".to_string(), range: None, executable: None, all_ranges: Vec::new() },
                    DeclaredDep { name: "text".to_string(), range: None, executable: None, all_ranges: Vec::new() },
                ],
                build_tool_depends: vec![],
                default_buildable: true,
            }],
            hpack_generated: false,
            partly_read: false,
            origin: ManifestOrigin::Cabal,
            skipped_entries: 0,
        }
    }

    #[test]
    fn stack_governs_only_an_ancestor_stack_yaml() {
        let root = Path::new("/repo");
        let cabal = Path::new("/repo/pkgs/thing/thing.cabal");
        // Same directory, and an ancestor: both govern.
        assert!(stack_governs(
            cabal,
            &[PathBuf::from("/repo/pkgs/thing/stack.yaml")]
        ));
        assert!(stack_governs(cabal, &[root.join("stack.yaml")]));
        // A sibling project's stack.yaml does NOT. This is the case that
        // produced the wrong message: one Stack project anywhere in a scan
        // must not make every other package a Stack package.
        assert!(!stack_governs(
            cabal,
            &[PathBuf::from("/repo/other/stack.yaml")]
        ));
        assert!(!stack_governs(cabal, &[]));
    }

    /// The defect: a cabal-only project told to produce a `stack.yaml.lock`.
    #[test]
    fn cabal_only_project_is_told_about_cabal_freeze_not_stack() {
        let manifest = manifest_with_deps("moat");
        let cabal = Path::new("/repo/moat.cabal");
        let comps = build_design_tier_components(
            &manifest,
            cabal,
            &HashSet::new(),
            /* no stack.yaml anywhere */ &[],
            false,
        );
        // Control: if the manifest declares nothing, the assertions below
        // would pass by examining nothing at all.
        assert!(
            !comps.is_empty(),
            "fixture declares no dependencies, so this test proves nothing"
        );
        for c in &comps {
            let got = c.extra_annotations["waybill:unresolved-reason"]
                .as_str()
                .unwrap();
            assert_eq!(got, REASON_CABAL_NO_FREEZE, "component {}", c.name);
            assert!(
                !got.contains("stack"),
                "a cabal-only project must not be told about Stack: {got}"
            );
        }
    }

    /// The other half: a Stack project keeps the original string, so the fix
    /// is a split rather than a replacement.
    #[test]
    fn stack_project_keeps_the_stack_reason() {
        let manifest = manifest_with_deps("thing");
        let cabal = Path::new("/repo/thing.cabal");
        let comps = build_design_tier_components(
            &manifest,
            cabal,
            &HashSet::new(),
            &[PathBuf::from("/repo/stack.yaml")],
            false,
        );
        assert!(!comps.is_empty(), "fixture declares no dependencies");
        for c in &comps {
            assert_eq!(
                c.extra_annotations["waybill:unresolved-reason"]
                    .as_str()
                    .unwrap(),
                REASON_STACK_NO_LOCK,
                "component {}",
                c.name
            );
        }
    }

    /// Spec 1678 (FR-009, SC-003): a package a `stack.yaml.lock` governs is
    /// never told the lock is missing. The same manifest without the lock
    /// keeps the old string, so the change is the lock's.
    #[test]
    fn s1678_reason_lock_governed_says_snapshot() {
        let manifest = manifest_with_deps("thing");
        let cabal = Path::new("/repo/thing.cabal");
        let stack = [PathBuf::from("/repo/stack.yaml")];
        let locked = build_design_tier_components(&manifest, cabal, &HashSet::new(), &stack, true);
        assert!(!locked.is_empty(), "fixture declares no dependencies");
        for c in &locked {
            let got = c.extra_annotations["waybill:unresolved-reason"].as_str().unwrap();
            assert_eq!(got, REASON_STACK_SNAPSHOT, "component {}", c.name);
            assert!(!got.contains("no stack.yaml.lock"), "{got}");
        }
        let unlocked = build_design_tier_components(&manifest, cabal, &HashSet::new(), &stack, false);
        assert!(unlocked
            .iter()
            .all(|c| c.extra_annotations["waybill:unresolved-reason"] == REASON_STACK_NO_LOCK));
    }

    /// A component that came out of a freeze file was being told there was no
    /// lockfile to fall back to — the opposite of its situation.
    #[test]
    fn freeze_range_entry_says_the_freeze_gave_a_range() {
        let entry = CabalFreezeEntry::RangeConstraint {
            name: "base".to_string(),
            range: ">=4.11 && <4.22".to_string(),
        };
        let c = build_freeze_component(&entry);
        let got = c.extra_annotations["waybill:unresolved-reason"]
            .as_str()
            .unwrap();
        assert_eq!(got, REASON_FREEZE_RANGE_NOT_PIN);
        assert!(
            !got.contains("no stack.yaml.lock fallback"),
            "the project has a freeze file; it is not missing a lockfile: {got}"
        );
    }
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod buildable_tests {
    //! Issue #955 — a stanza excluded from the default build by `buildable:`
    //! has its exclusive dependencies marked, not dropped.

    use super::*;

    /// The shape from the issue: an executable gated behind a flag that
    /// defaults off, declaring two dependencies nothing else declares.
    const SLACK_SHAPE: &str = r#"
name: slack-web
version: 2.0.0

flag cli
  description: Build a CLI client for testing.
  default:     False
  manual:      True

library
  build-depends:
      base, text, servant-client-core

executable slack-web-cli
  if flag(cli)
    buildable: True
  else
    buildable: False
  build-depends:
      base, butcher, monad-loops, text
"#;

    fn manifest_from(text: &str) -> CabalManifest {
        let flags = parse_flag_defaults(text);
        let (stanzas, skipped) = extract_stanzas_counting(text, &flags);
        CabalManifest {
            name: Some("slack-web".to_string()),
            version: Some("2.0.0".to_string()),
            license: None,
            stanzas,
            hpack_generated: false,
            partly_read: false,
            origin: ManifestOrigin::Cabal,
            skipped_entries: skipped,
        }
    }

    fn components(text: &str) -> Vec<PackageDbEntry> {
        let m = manifest_from(text);
        build_design_tier_components(&m, Path::new("/repo/slack-web.cabal"), &HashSet::new(), &[], false)
    }

    #[test]
    fn flag_defaults_are_read_including_the_absent_case() {
        let f = parse_flag_defaults(SLACK_SHAPE);
        assert_eq!(f.get("cli"), Some(&false));
        // Cabal's default for a flag block with no `default:` is True.
        let f2 = parse_flag_defaults("flag extras\n  description: x\n");
        assert_eq!(f2.get("extras"), Some(&true));
    }

    #[test]
    fn a_flag_gated_stanza_is_not_built_under_defaults() {
        let m = manifest_from(SLACK_SHAPE);
        let exe = m
            .stanzas
            .iter()
            .find(|s| s.kind == StanzaKind::Executable)
            .expect("executable stanza parsed");
        let lib = m
            .stanzas
            .iter()
            .find(|s| s.kind == StanzaKind::Library)
            .expect("library stanza parsed");
        assert!(!exe.default_buildable, "flag(cli) defaults False -> else -> buildable: False");
        assert!(lib.default_buildable, "the library has no buildable: and is built");
    }

    #[test]
    fn exclusive_dependencies_of_a_disabled_stanza_are_marked_not_dropped() {
        let comps = components(SLACK_SHAPE);
        let by: std::collections::HashMap<&str, &PackageDbEntry> =
            comps.iter().map(|c| (c.name.as_str(), c)).collect();

        // Still present. Dropping a declared dependency is the failure this
        // policy exists to avoid.
        for n in ["butcher", "monad-loops"] {
            let c = by.get(n).unwrap_or_else(|| panic!("{n} must still be emitted"));
            assert_eq!(c.lifecycle_scope, Some(LifecycleScope::Optional), "{n}");
            assert_eq!(
                c.extra_annotations["waybill:optional-derivation"].as_str(),
                Some("cabal-flag-disabled-stanza"),
                "{n}",
            );
        }

        // Declared by the library too, so it is in the default build and must
        // NOT be reclassified — this is what makes the rule "exclusive to a
        // disabled stanza" rather than "mentioned by one".
        for n in ["base", "text"] {
            let c = by.get(n).unwrap_or_else(|| panic!("{n} must be emitted"));
            assert_ne!(
                c.lifecycle_scope,
                Some(LifecycleScope::Optional),
                "{n} is declared by the library and is built",
            );
            assert!(!c.extra_annotations.contains_key("waybill:optional-derivation"), "{n}");
        }
    }

    /// The byte-identity guarantee: a manifest with nothing proven unbuildable
    /// is untouched.
    #[test]
    fn an_ordinary_manifest_is_not_reclassified() {
        let text = "name: ordinary\nversion: 1.0\n\nlibrary\n  build-depends:\n      base, text\n";
        let comps = components(text);
        assert!(!comps.is_empty(), "fixture declares no dependencies");
        for c in &comps {
            assert_ne!(c.lifecycle_scope, Some(LifecycleScope::Optional), "{}", c.name);
            assert!(!c.extra_annotations.contains_key("waybill:optional-derivation"));
        }
    }

    /// The conservative direction. waybill does not evaluate os/arch/impl
    /// conditions and must not guess: an unevaluable condition leaves the
    /// stanza buildable, costing an extra component rather than silently
    /// downgrading one the project does build.
    #[test]
    fn an_unevaluable_condition_leaves_the_stanza_buildable() {
        let flags = HashMap::new();
        assert!(stanza_default_buildable("  if os(windows)\n    buildable: False\n", &flags));
        assert!(stanza_default_buildable("  if impl(ghc < 9.4)\n    buildable: False\n", &flags));
        assert!(stanza_default_buildable(
            "  if flag(a) && os(linux)\n    buildable: False\n",
            &flags
        ));
        assert_eq!(eval_cabal_condition("os(windows)", &flags), None);
    }

    /// The simple case the issue calls out as also unhandled.
    #[test]
    fn an_unconditional_buildable_false_is_honoured() {
        let flags = HashMap::new();
        assert!(!stanza_default_buildable("  buildable: False\n", &flags));
        assert!(stanza_default_buildable("  buildable: True\n", &flags));
    }

    /// Boolean combinations of flag terms, taken verbatim from
    /// `haskell-language-server.cabal` — the most common real shape. Without
    /// this the parser declines on every HLS plugin stanza and reaches the
    /// right answer only because declining also means "buildable".
    #[test]
    fn flag_only_boolean_conditions_are_evaluated() {
        let mut flags = HashMap::new();
        flags.insert("cabal".to_string(), true);
        flags.insert("cabalfmt".to_string(), true);
        flags.insert("off".to_string(), false);

        // HLS: plugins are on by default, so the disabling branch is not taken.
        assert_eq!(eval_cabal_condition("!flag(cabalfmt) || !flag(cabal)", &flags), Some(false));
        assert_eq!(eval_cabal_condition("!flag(cabal)", &flags), Some(true).map(|_| false));
        assert!(stanza_default_buildable(
            "  if !flag(cabalfmt) || !flag(cabal)\n    buildable: False\n",
            &flags
        ));

        // The same shape with a flag that defaults off DOES disable it.
        assert_eq!(eval_cabal_condition("!flag(off) || !flag(cabal)", &flags), Some(true));
        assert!(!stanza_default_buildable(
            "  if !flag(off) || !flag(cabal)\n    buildable: False\n",
            &flags
        ));

        assert_eq!(eval_cabal_condition("flag(cabal) && flag(cabalfmt)", &flags), Some(true));
        assert_eq!(eval_cabal_condition("flag(cabal) && flag(off)", &flags), Some(false));

        // Short-circuiting is sound and deliberately kept: a disjunction with
        // a true term is true whatever the rest says, so an unevaluable
        // `os(...)` beside it does not make the answer unknown. Same for a
        // conjunction with a false term.
        assert_eq!(eval_cabal_condition("!flag(off) || os(windows)", &flags), Some(true));
        assert_eq!(eval_cabal_condition("flag(off) && os(windows)", &flags), Some(false));

        // Where the unevaluable term actually decides the answer, it declines.
        assert_eq!(eval_cabal_condition("flag(off) || os(windows)", &flags), None);
        assert_eq!(eval_cabal_condition("flag(cabal) && os(windows)", &flags), None);
    }

    /// A dep exclusive to a DISABLED TEST-SUITE keeps `Development`.
    ///
    /// `LifecycleScope` is flat, so marking it `Optional` would replace the
    /// more specific scope rather than refine it — and say nothing new, since
    /// Development is already non-runtime and already emits CDX
    /// `scope: "excluded"`. The reclassification is only made where it changes
    /// the answer.
    #[test]
    fn a_disabled_test_suites_exclusive_dep_stays_development() {
        let text = r#"
name: thing
version: 1.0

flag slowtests
  default: False

library
  build-depends:
      base

test-suite thing-slow
  if !flag(slowtests)
    buildable: False
  build-depends:
      base, tasty-bench
"#;
        let comps = components(text);
        let by: std::collections::HashMap<&str, &PackageDbEntry> =
            comps.iter().map(|c| (c.name.as_str(), c)).collect();
        let bench = by
            .get("tasty-bench")
            .expect("a disabled stanza's dep is still emitted");
        assert_eq!(
            bench.lifecycle_scope,
            Some(LifecycleScope::Development),
            "a test-suite dep must keep its Development scope, not be flattened to Optional",
        );
        assert!(
            !bench
                .extra_annotations
                .contains_key("waybill:optional-derivation"),
            "no optional-derivation annotation when the scope was not changed",
        );
    }
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod cabal_project_packages_tests {
    //! Issue #1032 — `cabal.project`'s `packages:` decides which `.cabal`
    //! files belong to the project.

    use super::*;

    /// The real shape from `haskell-language-server`.
    const HLS: &str = r#"packages:
         ./
         ./shake-bench
         ./hls-graph
         ./ghcide
         ./hls-plugin-api
         ./hls-test-utils

index-state: 2026-08-26T00:00:00Z

tests: True
"#;

    #[test]
    fn a_multi_line_packages_block_is_read_and_ends_at_the_next_field() {
        let e = parse_cabal_project_packages(HLS).expect("declares packages");
        assert_eq!(
            e,
            vec!["./", "./shake-bench", "./hls-graph", "./ghcide", "./hls-plugin-api", "./hls-test-utils"],
        );
    }

    #[test]
    fn same_line_and_optional_packages_are_both_membership() {
        let e = parse_cabal_project_packages("packages: ./ ./extra\noptional-packages: ./maybe\n")
            .unwrap();
        assert_eq!(e, vec!["./", "./extra", "./maybe"]);
    }

    #[test]
    fn comments_are_stripped() {
        let e = parse_cabal_project_packages("packages:\n  ./a  # the a package\n").unwrap();
        assert_eq!(e, vec!["./a"]);
    }

    /// A `cabal.project` that sets only `index-state` or constraints governs
    /// NOTHING. Returning an empty list instead would remove every package in
    /// the tree.
    #[test]
    fn a_project_file_with_no_packages_field_governs_nothing() {
        assert!(parse_cabal_project_packages("index-state: 2026-01-01T00:00:00Z\n").is_none());
        assert!(parse_cabal_project_packages("").is_none());
    }

    fn paths(root: &Path, rels: &[&str]) -> Vec<PathBuf> {
        rels.iter().map(|r| root.join(r)).collect()
    }

    /// The trap. globset lets `*` span `/` by default, so `packages: ./`
    /// becomes `*.cabal` and matched EVERY `.cabal` in the tree — the filter
    /// retained all 74 files on HLS and silently did nothing. Indistinguishable
    /// from working until you count what came out.
    #[test]
    fn a_directory_entry_claims_only_its_own_cabal_files() {
        let root = Path::new("/repo");
        let all = paths(
            root,
            &[
                "haskell-language-server.cabal",
                "hls-graph/hls-graph.cabal",
                "ghcide-test/data/multi/b/b.cabal",
                "plugins/hls-cabal-plugin/test/testdata/x/FieldSuggestions.cabal",
            ],
        );
        let entries = parse_cabal_project_packages(HLS).unwrap();
        let got = cabal_files_declared_by(root, &entries, &all);
        assert!(got.contains(&root.join("haskell-language-server.cabal")));
        assert!(got.contains(&root.join("hls-graph/hls-graph.cabal")));
        assert!(
            !got.contains(&root.join("ghcide-test/data/multi/b/b.cabal")),
            "`packages: ./` must not claim a .cabal nested deeper in the tree",
        );
        assert!(!got.contains(&root.join("plugins/hls-cabal-plugin/test/testdata/x/FieldSuggestions.cabal")));
        assert_eq!(got.len(), 2);
    }

    /// Spec 1662 (FR-002, research R2) — for one `packages:` entry, whether a
    /// directory holding only a `.cabal` and a directory holding only a
    /// `package.yaml` are declared. Both go through the same matcher; the
    /// `package.yaml` through its stand-in.
    ///
    /// The fixture lives at `<tmp>/modules/<dir>/`, and both files are named
    /// after `name` (the `.cabal` as hpack would generate it).
    fn both_verdicts(entry: &str, dir: &str, yaml: &str, name: &str) -> (bool, bool) {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let d = root.join(dir);
        std::fs::create_dir_all(&d).unwrap();
        let yaml_path = d.join("package.yaml");
        std::fs::write(&yaml_path, yaml).unwrap();
        let (_, read) = hpack::read_manifest(&yaml_path, root);
        let stand_in = hpack_stand_in(&yaml_path, &read);
        let real = d.join(format!("{name}.cabal"));
        let entries = vec![entry.to_string()];
        let cabal_verdict = cabal_files_declared_by(root, &entries, std::slice::from_ref(&real)).contains(&real);
        let yaml_verdict =
            cabal_files_declared_by(root, &entries, std::slice::from_ref(&stand_in)).contains(&stand_in);
        (cabal_verdict, yaml_verdict)
    }

    const NAMED: &str = "name: waybill-fixture-m\nversion: 0.1.0\nlibrary: {}\n";

    #[test]
    fn spec1662_every_entry_form_gives_a_package_yaml_the_cabal_verdict() {
        // (entry, directory, expected verdict)
        let cases: &[(&str, &str, bool)] = &[
            ("modules/m", "modules/m", true),
            ("./modules/m", "modules/m", true),
            ("modules/m/", "modules/m", true),
            ("modules/*", "modules/m", true),
            ("other/*", "modules/m", false),
            ("modules/m/waybill-fixture-m.cabal", "modules/m", true),
            ("modules/m/other.cabal", "modules/m", false),
            ("modules/*/*.cabal", "modules/m", true),
            ("*/*.cabal", "modules/m", false),
            // `.`, `./` and empty name the root only — never a nested package.
            (".", "modules/m", false),
            ("./", "modules/m", false),
            (".", ".", true),
            ("./", ".", true),
            ("*.cabal", ".", true),
        ];
        for (entry, dir, want) in cases {
            let (c, y) = both_verdicts(entry, dir, NAMED, "waybill-fixture-m");
            assert_eq!((c, y), (*want, *want), "entry {entry:?}, dir {dir:?}: .cabal={c}, package.yaml={y}");
        }
    }

    /// hpack with no `name:` names the file after the directory (R1). The
    /// reader rejects such a manifest as not-a-manifest, so the stand-in
    /// falls back to the directory name — which is hpack's own answer.
    #[test]
    fn spec1662_an_unnamed_or_unreadable_manifest_stands_in_under_its_directory_name() {
        for yaml in ["version: 0.1.0\nlibrary: {}\n", "{{ not yaml"] {
            let (c, y) = both_verdicts("modules/m/m.cabal", "modules/m", yaml, "m");
            assert_eq!((c, y), (true, true), "{yaml:?}");
            let (c, y) = both_verdicts("modules/m/waybill-fixture-m.cabal", "modules/m", yaml, "m");
            assert_eq!((c, y), (false, false), "{yaml:?}");
        }
    }

    /// A directory entry does not recurse: a `package.yaml` under a declared
    /// package's test data is not claimed, as for a `.cabal` there.
    #[test]
    fn spec1662_a_package_yaml_nested_under_a_declared_package_is_not_claimed() {
        let (c, y) = both_verdicts("modules/m", "modules/m/test/data/x", NAMED, "waybill-fixture-m");
        assert_eq!((c, y), (false, false));
    }

    #[test]
    fn an_explicit_cabal_file_entry_matches_it() {
        let root = Path::new("/repo");
        let all = paths(root, &["ignore-fatal.cabal", "other/other.cabal"]);
        let got = cabal_files_declared_by(root, &["ignore-fatal.cabal".to_string()], &all);
        assert_eq!(got, [root.join("ignore-fatal.cabal")].into_iter().collect());
    }

    #[test]
    fn a_glob_entry_claims_each_matching_directory() {
        let root = Path::new("/repo");
        let all = paths(
            root,
            &["plugins/one/one.cabal", "plugins/two/two.cabal", "plugins/two/test/data/f.cabal", "elsewhere/e.cabal"],
        );
        let got = cabal_files_declared_by(root, &["./plugins/*".to_string()], &all);
        assert!(got.contains(&root.join("plugins/one/one.cabal")));
        assert!(got.contains(&root.join("plugins/two/two.cabal")));
        assert!(
            !got.contains(&root.join("plugins/two/test/data/f.cabal")),
            "a glob over directories must not reach a fixture nested inside one",
        );
        assert!(!got.contains(&root.join("elsewhere/e.cabal")));
    }

    #[test]
    fn a_cabal_file_outside_the_project_dir_is_never_claimed() {
        let got = cabal_files_declared_by(
            Path::new("/repo/sub"),
            &["./".to_string()],
            &[PathBuf::from("/repo/top.cabal")],
        );
        assert!(got.is_empty());
    }
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod root_declared_members_tests {
    //! Spec 1652 (FR-003, research R4).
    use super::*;

    /// A tempdir tree: every `dirs` entry gets a `package.yaml`, `cabal` and
    /// `stack` (when given) are written at the root, and each `nested` pair is
    /// written as `(path, text)`.
    struct Tree {
        t: tempfile::TempDir,
        package_dirs: Vec<PathBuf>,
        cabal_projects: Vec<PathBuf>,
        stack_yamls: Vec<PathBuf>,
    }

    fn tree(dirs: &[&str], cabal: Option<&str>, stack: Option<&str>, nested: &[(&str, &str)]) -> Tree {
        let t = tempfile::tempdir().unwrap();
        let root = t.path().to_path_buf();
        let mut package_dirs = Vec::new();
        for d in dirs {
            let dir = if *d == "." { root.clone() } else { root.join(d) };
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join("package.yaml"), "name: waybill-fixture-x\n").unwrap();
            package_dirs.push(dir);
        }
        let mut cabal_projects = Vec::new();
        let mut stack_yamls = Vec::new();
        if let Some(c) = cabal {
            std::fs::write(root.join("cabal.project"), c).unwrap();
            cabal_projects.push(root.join("cabal.project"));
        }
        if let Some(s) = stack {
            std::fs::write(root.join("stack.yaml"), s).unwrap();
            stack_yamls.push(root.join("stack.yaml"));
        }
        for (p, text) in nested {
            let path = root.join(p);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, text).unwrap();
            if p.ends_with("cabal.project") {
                cabal_projects.push(path);
            } else {
                stack_yamls.push(path);
            }
        }
        Tree { t, package_dirs, cabal_projects, stack_yamls }
    }

    fn resolve(tr: &Tree) -> Vec<String> {
        resolve_root_declared_members(tr.t.path(), &tr.cabal_projects, &tr.stack_yamls, &tr.package_dirs)
    }

    fn v(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    const PKGS: &[&str] = &["local-packages/a", "local-packages/b", "tools/e"];

    #[test]
    fn a_directory_glob() {
        let tr = tree(PKGS, Some("packages: local-packages/*\n"), None, &[]);
        assert_eq!(resolve(&tr), v(&["local-packages/a", "local-packages/b"]));
    }

    #[test]
    fn plain_directories_with_dot_slash() {
        let tr = tree(PKGS, Some("packages: ./local-packages/a ./tools/e/\n"), None, &[]);
        assert_eq!(resolve(&tr), v(&["local-packages/a", "tools/e"]));
    }

    #[test]
    fn cabal_file_globs_name_their_directory() {
        let tr = tree(&["code/x", "code/y", "other/z"], Some("packages: code/*/*.cabal\n"), None, &[]);
        assert_eq!(resolve(&tr), v(&["code/x", "code/y"]));
        let tr = tree(&["a", "b", "deep/c"], Some("packages: */*.cabal\n"), None, &[]);
        assert_eq!(resolve(&tr), v(&["a", "b"]), "`*` does not span `/`");
    }

    #[test]
    fn dot_is_the_root_package() {
        let tr = tree(&[".", "sub"], Some("packages: .\n"), None, &[]);
        assert_eq!(resolve(&tr), v(&["."]));
    }

    /// hs-opentelemetry's layout.
    #[test]
    fn leading_comma_list() {
        let tr = tree(
            &["api-types", "api", "sdk", "exporters/otlp"],
            Some("packages:\n    api-types\n  , api\n  , sdk\n  , exporters/otlp\n"),
            None,
            &[],
        );
        assert_eq!(resolve(&tr), v(&["api", "api-types", "exporters/otlp", "sdk"]));
        let tr = tree(&["a", "b"], Some("packages: a, b\n"), None, &[]);
        assert_eq!(resolve(&tr), v(&["a", "b"]));
    }

    #[test]
    fn optional_packages_count() {
        let tr = tree(PKGS, Some("packages: local-packages/a\noptional-packages: tools/e\n"), None, &[]);
        assert_eq!(resolve(&tr), v(&["local-packages/a", "tools/e"]));
    }

    #[test]
    fn no_packages_field_declares_nothing() {
        let tr = tree(PKGS, Some("index-state: 2024-01-01T00:00:00Z\n"), None, &[]);
        assert!(resolve(&tr).is_empty());
    }

    #[test]
    fn entries_matching_nothing_give_nothing() {
        let tr = tree(PKGS, Some("packages: nowhere/*\n"), None, &[]);
        assert!(resolve(&tr).is_empty());
    }

    #[test]
    fn a_nested_declaration_is_not_a_root_declaration() {
        let tr = tree(PKGS, None, None, &[("tools/cabal.project", "packages: e\n"), ("tools/stack.yaml", "packages: [e]\n")]);
        assert!(resolve(&tr).is_empty());
    }

    #[test]
    fn stack_yaml_directories() {
        let tr = tree(PKGS, None, Some("resolver: lts-22.0\npackages:\n- local-packages/a\n- ./local-packages/b/\n- missing\n"), &[]);
        assert_eq!(resolve(&tr), v(&["local-packages/a", "local-packages/b"]));
    }

    /// Stack's default is `[.]`: the root package only, nothing nested.
    #[test]
    fn stack_yaml_without_packages_is_the_root() {
        let tr = tree(PKGS, None, Some("resolver: lts-22.0\n"), &[]);
        assert!(resolve(&tr).is_empty(), "no root package to name");
        let tr = tree(&[".", "local-packages/a"], None, Some("resolver: lts-22.0\n"), &[]);
        assert_eq!(resolve(&tr), v(&["."]));
    }

    /// An older layout (`- location: …`) is not a string list; it is skipped,
    /// and does not disturb anything else.
    #[test]
    fn stack_yaml_mapping_entries_are_skipped() {
        let tr = tree(PKGS, None, Some("packages:\n- location: local-packages/a\n- local-packages/b\n"), &[]);
        assert_eq!(resolve(&tr), v(&["local-packages/b"]));
    }

    #[test]
    fn both_files_union() {
        let tr = tree(PKGS, Some("packages: local-packages/a\n"), Some("packages: [tools/e]\n"), &[]);
        assert_eq!(resolve(&tr), v(&["local-packages/a", "tools/e"]));
    }

    /// The summary carries the directories only when a root declaration
    /// exists, and a root declaration always makes the summary `Some`, so the
    /// field never turns a `None` summary into `Some` (T011).
    #[test]
    fn summary_is_some_whenever_a_root_declaration_resolves() {
        let tr = tree(&["local-packages/a"], Some("packages: local-packages/*\n"), None, &[]);
        let paths = HaskellDiscoveredPaths {
            cabal_project_paths: tr.cabal_projects.clone(),
            package_yaml_paths: vec![tr.package_dirs[0].join("package.yaml")],
            ..Default::default()
        };
        let (_, summary) = finalize(tr.t.path(), paths, false, &ExclusionSet::new_empty());
        let summary = summary.expect("a root cabal.project makes the summary Some");
        assert_eq!(summary.root_declared_member_dirs, v(&["local-packages/a"]));
    }

    // ---------------- spec 1652: C200 `manifests-dropped-by-scope` (FR-006) ----------------

    fn summary_with_read(read: &[&str]) -> HaskellParseSummary {
        HaskellParseSummary {
            hpack_read: Some(serde_json::json!({
                "manifests-read": read,
                "manifests-seen": read,
            })),
            ..Default::default()
        }
    }

    #[test]
    fn amend_with_nothing_matched_is_byte_identical() {
        let mut s = summary_with_read(&["a/package.yaml"]);
        let before = s.hpack_read.as_ref().unwrap().to_string();
        s.amend_scope_dropped(&[]);
        s.amend_scope_dropped(&[PathBuf::from("zzz/package.yaml")]);
        assert_eq!(s.hpack_read.as_ref().unwrap().to_string(), before);
    }

    #[test]
    fn amend_lists_the_dropped_subset_sorted_and_keeps_read() {
        let mut s = summary_with_read(&["a/package.yaml", "b/package.yaml", "c/package.yaml"]);
        s.amend_scope_dropped(&[
            PathBuf::from("c/package.yaml"),
            PathBuf::from("zzz/c/package.yaml"),
            PathBuf::from("a").join("package.yaml"),
        ]);
        let v = s.hpack_read.as_ref().unwrap();
        assert_eq!(v["manifests-dropped-by-scope"], serde_json::json!(["a/package.yaml", "c/package.yaml"]));
        assert_eq!(v["manifests-read"].as_array().unwrap().len(), 3, "read is untouched");
    }

    #[test]
    fn amend_without_c200_is_a_no_op() {
        let mut s = HaskellParseSummary::default();
        s.amend_scope_dropped(&[PathBuf::from("a/package.yaml")]);
        assert!(s.hpack_read.is_none());
    }

    /// Spec 1667 (research R2, U1): every C200 path `finalize` writes is
    /// relative, with no host prefix and no `..`. On macOS the tempdir is
    /// `/var/…`, a symlink to `/private/var/…`, and the paths here are spelled
    /// from the uncanonical root, so this also pins the second-spelling case.
    #[test]
    fn s1667_finalize_writes_every_c200_path_under_the_canonical_root() {
        let tr = tree(&["local-packages/a"], None, None, &[]);
        let pkg = tr.package_dirs[0].join("package.yaml");
        std::fs::write(&pkg, "name: waybill-fixture-a\nversion: 0.1.0\nlibrary:\n  dependencies: [base]\n")
            .unwrap();
        let paths = HaskellDiscoveredPaths { package_yaml_paths: vec![pkg], ..Default::default() };
        let (_, summary) = finalize(tr.t.path(), paths, false, &ExclusionSet::new_empty());
        let v = summary.and_then(|s| s.hpack_read).expect("a package.yaml was seen");
        assert_eq!(v["manifests-read"], serde_json::json!(["local-packages/a/package.yaml"]), "{v}");
    }
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod nix_admit_tests {
    //! Spec 1664 (research R6): `.nix` files are opened only when #1032's rule
    //! rejected something.
    use super::*;

    fn tree() -> (tempfile::TempDir, PathBuf, PathBuf) {
        let t = tempfile::tempdir().unwrap();
        let root = t.path().to_path_buf();
        let nix = root.join("nix/p.nix");
        std::fs::create_dir_all(nix.parent().unwrap()).unwrap();
        std::fs::write(&nix, "x: x.callCabal2nix \"p\" ../tools/p { }\n").unwrap();
        (t, root, nix)
    }

    #[test]
    fn nothing_rejected_reads_no_nix_file() {
        let (_t, root, nix) = tree();
        let listed = std::cell::Cell::new(false);
        let files = || {
            listed.set(true);
            vec![nix.clone()]
        };
        let mut index = None;
        assert!(nix_admit(&root, &files, &mut index, &[]).is_empty());
        assert!(!listed.get() && index.is_none(), "the tree was searched for .nix files with nothing to admit");
    }

    #[test]
    fn a_rejected_manifest_the_nix_file_builds_is_admitted() {
        let (_t, root, nix) = tree();
        let cand = root.join("tools/p/p.cabal");
        let mut index = None;
        let files = || vec![nix.clone()];
        let got = nix_admit(&root, &files, &mut index, &[&cand]);
        assert_eq!(got, vec![(cand, BTreeSet::from([nix]))]);
    }
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod s1668_governed_dirs_tests {
    use super::*;

    #[test]
    fn no_members_governs_only_the_lock_dir() {
        let t = tempfile::tempdir().unwrap();
        let c = std::fs::canonicalize(t.path()).unwrap();
        assert_eq!(lock_governed_dirs(t.path(), Vec::new()), vec![c]);
    }

    #[test]
    fn members_are_canonical_and_unique() {
        let t = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(t.path().join("app")).unwrap();
        let c = std::fs::canonicalize(t.path()).unwrap();
        let got = lock_governed_dirs(
            t.path(),
            vec![t.path().join("app"), t.path().join("app/../app"), t.path().to_path_buf()],
        );
        assert_eq!(got, vec![c.clone(), c.join("app")]);
    }

    fn dirs(root: &Path, rel: &[&str]) -> Vec<PathBuf> {
        rel.iter().map(|r| if r.is_empty() { root.to_path_buf() } else { root.join(r) }).collect()
    }

    #[test]
    fn cabal_project_members_reads_every_packages_form() {
        let root = Path::new("/p");
        let pkgs = dirs(root, &["", "app", "libs/x", "libs/y", "other"]);
        let m = |text: &str| cabal_project_members(root, text, &pkgs);
        assert_eq!(m("packages: app\n"), vec![root.join("app")]);
        assert_eq!(m("packages: ./app/\n"), vec![root.join("app")]);
        assert_eq!(m("packages: app/a.cabal\n"), vec![root.join("app")]);
        assert_eq!(m("packages: libs/*\n"), vec![root.join("libs/x"), root.join("libs/y")]);
        assert_eq!(m("packages: .\n"), vec![root.to_path_buf()]);
        assert_eq!(m("packages: ../outside\n"), Vec::<PathBuf>::new());
    }

    #[test]
    fn cabal_project_members_ignores_directories_outside_the_project() {
        let pkgs = vec![PathBuf::from("/p/app"), PathBuf::from("/q/app")];
        assert_eq!(cabal_project_members(Path::new("/p"), "packages: */app\n", &pkgs), Vec::<PathBuf>::new());
        assert_eq!(cabal_project_members(Path::new("/p"), "packages: app\n", &pkgs), vec![PathBuf::from("/p/app")]);
    }
}
