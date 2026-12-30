//! Milestone 226: Pants Go reader — BUILD-walker enrichment + `[golang]` toolchain pin.
//!
//! Two entry points:
//! - [`read`] emits ONE design-tier `pkg:generic/go@<version>`
//!   component when `pants.toml` `[golang] expected_version` is set.
//!   Called from `read_all` alongside m225's `pants_shell::read`.
//! - [`enrich`] runs AFTER m191's `reconcile_design_source_tiers`
//!   (before m148 canonicalization) and injects
//!   `waybill:pants-target` annotations onto every existing
//!   `pkg:golang/*` component the Go reader emitted from `go.sum`
//!   entries. **Zero fabrication** (FR-012 / Principle IX): the
//!   enrichment NEVER pushes new components into the vector.
//!
//! See `specs/226-pants-go-reader/` for spec + plan + contracts.

pub mod build_dsl;
pub mod config;
pub mod enrichment;
pub mod ownership_index;

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde_json::json;
use waybill_common::resolution::{LifecycleScope, ResolvedComponent};
use waybill_common::types::purl::{encode_purl_segment, Purl};

use waybill_catalog::exclude_path::ExclusionSet;
use waybill_catalog::entry::PackageDbEntry;

// Milestone 664 US2 T047: shared-walker enrichment-only registration.
use waybill_catalog::walk_registry::{
    globset_from_patterns, ReaderId, ReaderRegistration, SharedWalkerContext,
};

/// The four built-in Pants Go backend target types we recognize.
///
/// All four variants prefix with `Go` because they mirror the
/// upstream Pants target-function names (`go_mod`, `go_binary`, etc.)
/// — that upstream naming is authoritative; clippy's shared-prefix
/// suggestion (`Mod`, `Binary`) would obscure the mapping.
#[allow(clippy::enum_variant_names)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GoTargetKind {
    /// `go_mod(name="mod")` — implicit owner of every go.sum entry in the dir.
    GoMod,
    /// `go_third_party_package(name="X", import_path="example.com/foo")` — one dep.
    GoThirdPartyPackage,
    /// `go_binary(name="X", main="./cmd/foo")` — a buildable Go binary.
    GoBinary,
    /// `go_package(name="X")` — a Go package source directory.
    GoPackage,
}

impl GoTargetKind {
    /// Function-call name (matches the DSL target-function identifier).
    /// Currently used only by unit tests + WARN diagnostics.
    #[allow(dead_code)]
    pub fn as_dsl_name(self) -> &'static str {
        match self {
            Self::GoMod => "go_mod",
            Self::GoThirdPartyPackage => "go_third_party_package",
            Self::GoBinary => "go_binary",
            Self::GoPackage => "go_package",
        }
    }
}

/// One parsed target declaration extracted from a BUILD file.
#[derive(Debug, Clone)]
pub struct GoTargetDeclaration {
    pub kind: GoTargetKind,
    /// `name=` kwarg value. `None` when omitted (Pants defaults:
    /// `"mod"` for go_mod, dir basename for go_package; other kinds
    /// require an explicit name).
    pub name: Option<String>,
    /// `import_path=` kwarg. Only populated for `go_third_party_package`.
    pub import_path: Option<String>,
    /// `main=` kwarg. Path relative to BUILD dir. Only populated for
    /// `go_binary`.
    pub main: Option<String>,
    /// 1-based line number of the target's opening `(` for diagnostics.
    /// Surfaced only through `GoTargetParseError` variants.
    #[allow(dead_code)]
    pub start_line: u32,
}

/// Canonical Pants target address newtype. `<dir>:<name>` for
/// subdirectory BUILDs; bare `<name>` for the root BUILD.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TargetAddress(pub String);

impl std::fmt::Display for TargetAddress {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// The enrichment-pass lookup structure, built once per scan from
/// all parsed BUILD-file Go target declarations.
#[derive(Debug, Default)]
pub struct GoOwnershipIndex {
    /// `go_mod` BUILD directory → target address. Longest-prefix
    /// match against a component's `source_path` wins per R3.
    /// `BTreeMap` gives sorted-key iteration for determinism.
    pub go_mod_roots: BTreeMap<PathBuf, TargetAddress>,
    /// import_path → list of `go_third_party_package` addresses.
    /// Multiple targets can claim the same import path (rare).
    pub import_path_to_addresses: HashMap<String, Vec<TargetAddress>>,
    /// (main_package_absolute_dir, address) for every `go_binary(main=...)`.
    pub main_targets: Vec<(PathBuf, TargetAddress)>,
    /// (package_absolute_dir, address) for every `go_package`.
    pub package_targets: Vec<(PathBuf, TargetAddress)>,
}

/// Parse-time failure modes for a single target declaration.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum GoTargetParseError {
    #[error("target has no name= or required kwarg (line {line})")]
    MissingRequiredKwarg { line: u32 },
    #[error("target has non-string-literal expression at line {line}: {snippet}")]
    NonStringLiteralValue { line: u32, snippet: String },
    #[error("unbalanced parens starting at line {line}")]
    UnbalancedParens { line: u32 },
}

/// Milestone 664 US2 T047: shared-walker discovery state. Collects
/// `BUILD` file paths during the single-pass descent so `enrich` can
/// reuse the pilot's precomputed set instead of double-walking via
/// `pants_common::discover_build_files`.
#[derive(Default, Debug)]
pub struct PantsGoDiscoveredPaths {
    pub build_files: Vec<PathBuf>,
}

/// Per-file callback. Matches basename exactly `BUILD` (Pants
/// convention — case-sensitive).
fn on_pants_go_file(path: &Path, ctx: &SharedWalkerContext<'_>) {
    if path.file_name().and_then(|s| s.to_str()) != Some("BUILD") {
        return;
    }
    let Some(state) = ctx.state::<Mutex<PantsGoDiscoveredPaths>>(ReaderId::PANTS_GO) else {
        return;
    };
    let mut guard = match state.lock() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    };
    guard.build_files.push(path.to_path_buf());
}

/// Build the `ReaderRegistration`. This reader is enrichment-only: its
/// state is drained AFTER `read_all` returns and threaded to
/// `pants_go::enrich` via `DbScanResult.pants_go_build_files`.
/// Spec 1694: the BUILD files the walk collected, for `enrich`, a later
/// pass over the scan's result. Internal: absolute paths, never serialised.
/// Always returned.
pub static BUILD_FILES: waybill_catalog::facts::FactDecl<Vec<PathBuf>> =
    waybill_catalog::facts::FactDecl {
        id: "pants-go-build-files",
        rule: waybill_catalog::facts::Rule::KeepFirst,
        to_json: None,
    };

/// Spec 1694: this reader as a cataloger. The one way a scan runs it.
pub struct PantsGoCataloger;

impl waybill_catalog::catalog::Cataloger for PantsGoCataloger {
    fn tags(&self) -> &'static [waybill_catalog::catalog::Tag] {
        use waybill_catalog::catalog::Tag::{Ecosystem, Evidence, Tier};
        &[Ecosystem("generic"), Tier("design"), Tier("source"), Evidence("manifest")]
    }

    fn id(&self) -> waybill_catalog::catalog::CatalogerId {
        ReaderId::PANTS_GO
    }

    fn covers(&self) -> &'static [&'static str] {
        // The toolchain pin, `pkg:generic/go@<version>`.
        &["generic"]
    }

    fn registration(
        &self,
        _ctx: &waybill_catalog::catalog::CatalogContext<'_>,
    ) -> anyhow::Result<ReaderRegistration> {
        registration()
    }

    fn finalize(
        &self,
        ctx: &waybill_catalog::catalog::CatalogContext<'_>,
        registration: &ReaderRegistration,
    ) -> Result<waybill_catalog::catalog::CatalogOutput, waybill_catalog::catalog::CatalogError> {
        let build_files = extract_paths(registration).build_files;
        let has_go_targets = declares_go_targets(&build_files);
        Ok(waybill_catalog::catalog::CatalogOutput::from_entries(read(ctx.root, ctx.exclude_set, has_go_targets))
            .with_fact(&BUILD_FILES, build_files))
    }
}

fn registration() -> anyhow::Result<ReaderRegistration> {
    let patterns = globset_from_patterns(&["**/BUILD"])?;
    Ok(ReaderRegistration {
        reader_id: ReaderId::PANTS_GO,
        state: Some(Arc::new(Mutex::new(PantsGoDiscoveredPaths::default()))),
        patterns,
        on_file: Some(on_pants_go_file),
        on_dir: None,
        descend_into: None,
    })
}

fn extract_paths(registration: &ReaderRegistration) -> PantsGoDiscoveredPaths {
    let Some(state_arc) = registration.state.as_ref() else {
        return PantsGoDiscoveredPaths::default();
    };
    let Some(mutex) = state_arc.downcast_ref::<Mutex<PantsGoDiscoveredPaths>>() else {
        return PantsGoDiscoveredPaths::default();
    };
    let mut guard = match mutex.lock() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    };
    std::mem::take(&mut *guard)
}

/// Public entry — emits the design-tier `pkg:generic/go@<version>`
/// component when `pants.toml` `[golang] expected_version` is set.
/// Returns `Vec::new()` otherwise. Called from `read_all`.
///
/// The `exclude_set` parameter is unused here (kept for API symmetry
/// with the other Pants-family readers).
/// Spec 2007 (#2156, FR-006): whether a BUILD file declares a Go target,
/// the inputs this reader has besides `pants.toml`.
fn declares_go_targets(build_files: &[PathBuf]) -> bool {
    static GO_TARGET: std::sync::OnceLock<Option<regex::Regex>> = std::sync::OnceLock::new();
    let Some(re) = GO_TARGET
        .get_or_init(|| regex::Regex::new(r"(?m)(?:^|[^A-Za-z0-9_])go_(?:binary|mod|package|third_party_package)\s*\(").ok())
        .as_ref()
    else {
        return false;
    };
    build_files.iter().any(|f| std::fs::read_to_string(f).is_ok_and(|text| re.is_match(&text)))
}

fn read(scan_root: &Path, _exclude_set: &ExclusionSet, has_go_targets: bool) -> Vec<PackageDbEntry> {
    let pants_toml = scan_root.join("pants.toml");
    if !pants_toml.is_file() {
        return Vec::new();
    }
    let bytes = match std::fs::read(&pants_toml) {
        Ok(b) => b,
        Err(e) => {
            // Spec 2007 (#2156, FR-006): the document says so, when this
            // reader has Go targets to lose a toolchain for.
            if has_go_targets {
                waybill_catalog::catalog::losses::unreadable(waybill_catalog::walk_registry::ReaderId::PANTS_GO, &pants_toml);
            }
            tracing::warn!(
                target: "waybill::scan_fs::package_db::pants_go",
                pants_toml = %pants_toml.display(),
                error = %e,
                "pants-go reader: pants.toml could not be read; skipping toolchain-pin emission"
            );
            return Vec::new();
        }
    };
    let cfg = match config::parse(&bytes) {
        Some(c) => c,
        None => {
            // Spec 2007 (#2156, FR-006): as above.
            if has_go_targets {
                waybill_catalog::catalog::losses::unreadable(waybill_catalog::walk_registry::ReaderId::PANTS_GO, &pants_toml);
            }
            tracing::warn!(
                target: "waybill::scan_fs::package_db::pants_go",
                pants_toml = %pants_toml.display(),
                "pants-go reader: pants.toml could not be parsed as TOML; skipping toolchain-pin emission"
            );
            return Vec::new();
        }
    };
    let Some(golang) = cfg.golang else {
        return Vec::new();
    };
    let Some(version) = golang.expected_version.as_deref().filter(|s| !s.is_empty()) else {
        return Vec::new();
    };
    let purl_str = format!("pkg:generic/go@{}", encode_purl_segment(version));
    let purl = match Purl::new(&purl_str) {
        Ok(p) => p,
        Err(e) => {
            // Spec 2007 (#2156): the document says so.
            waybill_catalog::catalog::losses::unnamed(waybill_catalog::walk_registry::ReaderId::PANTS_GO, &format!("go {version}"), &pants_toml);
            tracing::warn!(
                target: "waybill::scan_fs::package_db::pants_go",
                version = %version,
                error = %e,
                "pants-go reader: PURL construction failed for [golang] expected_version; skipping"
            );
            return Vec::new();
        }
    };
    let rel = pants_toml
        .strip_prefix(scan_root)
        .map(|p| p.to_string_lossy().replace('\\', "/"))
        .unwrap_or_else(|_| "pants.toml".to_string());
    let mut extra_annotations = BTreeMap::new();
    extra_annotations.insert("waybill:source-file".to_string(), json!(rel));
    // Milestone 236 (C151): pants_go expected_version design-tier reason.
    extra_annotations.insert(
        "waybill:unresolved-reason".to_string(),
        json!("pants_go expected_version declared; no matching go corpus component"),
    );
    vec![PackageDbEntry {
        extra_source_paths: Vec::new(),
        depends_ecosystem: None,
        purl,
        name: "go".to_string(),
        version: version.to_string(),
        arch: None,
        source_path: pants_toml.display().to_string(),
        depends: Vec::new(),
        maintainer: None,
        lifecycle_scope: Some(LifecycleScope::Development),
        requirement_ranges: Vec::new(),
        source_type: None,
        licenses: Vec::new(),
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
        sbom_tier: Some(waybill_common::types::vocab::SbomTier::Design),
        shade_relocation: None,
        extra_annotations,
        binary_role: None,
        build_inclusion: None,
    }]
}

/// Public enrichment entry — walks BUILD files, builds the ownership
/// index, and injects `waybill:pants-target` onto every matching
/// `pkg:golang/*` component in `components`. Called from
/// `scan_fs/mod.rs` at line ~1001 (post-m191, pre-m148). Runs on
/// the already-reconciled component set.
///
/// Spec 1717 (#1889): the BUILD files are the `pants_go` cataloger's, read
/// as an input. It never walks the tree for them: when `pants_go` was
/// deselected, lost or did not run, the input is not there and nothing is
/// annotated, so a scan never carries output of a cataloger it did not run.
///
/// **Zero fabrication** (FR-012 / Principle IX): NEVER pushes new
/// components; only mutates `extra_annotations` in place.
pub fn enrich(
    scan_root: &Path,
    components: &mut [ResolvedComponent],
    build_files: &waybill_catalog::catalog::inputs::Input<'_, Vec<PathBuf>>,
) {
    use waybill_catalog::catalog::inputs::Input;
    let mut build_files = match build_files {
        Input::Present(files) => (*files).clone(),
        Input::NotProduced | Input::Unavailable => return,
    };
    // Sorted so the WARN emission order is stable (m226 R3: the ownership
    // index and the annotation are order-invariant).
    build_files.sort();
    // Spec 1717 (FR-007, SC-004): where the BUILD files came from.
    tracing::debug!(
        target: "waybill::pants_go::enrich",
        source = "cataloger",
        found = build_files.len(),
        "pants_go enrichment input",
    );
    let pants_toml_present = scan_root.join("pants.toml").is_file();
    if build_files.is_empty() && !pants_toml_present {
        return;
    }

    let build_files_discovered = build_files.len();
    let mut build_files_parsed_ok: usize = 0;
    let mut build_files_skipped_corrupt: usize = 0;
    let mut go_targets_found: usize = 0;

    let mut all_decls: Vec<(PathBuf, GoTargetDeclaration)> = Vec::new();

    for build_file in &build_files {
        let bytes = match std::fs::read(build_file) {
            Ok(b) => b,
            Err(e) => {
                tracing::warn!(
                    target: "waybill::scan_fs::package_db::pants_go",
                    build_file = %build_file.display(),
                    error = %e,
                    "pants-go reader: could not read BUILD file; skipping"
                );
                build_files_skipped_corrupt += 1;
                continue;
            }
        };
        let results = build_dsl::extract_targets(&bytes);
        if results.is_empty() {
            // No recognized Go targets — legal (BUILD files carry
            // many other target types). Counts as parsed_ok, not skip.
            build_files_parsed_ok += 1;
            continue;
        }
        let mut any_ok = false;
        let mut any_err = false;
        for r in results {
            match r {
                Ok(decl) => {
                    any_ok = true;
                    go_targets_found += 1;
                    all_decls.push((build_file.clone(), decl));
                }
                Err(e) => {
                    any_err = true;
                    tracing::warn!(
                        target: "waybill::scan_fs::package_db::pants_go",
                        build_file = %build_file.display(),
                        error = %e,
                        "pants-go reader: target parse error; skipping this target"
                    );
                }
            }
        }
        if any_ok {
            build_files_parsed_ok += 1;
        } else if any_err {
            build_files_skipped_corrupt += 1;
        }
    }

    let index = ownership_index::build_index(&all_decls, scan_root);

    // Enrichment pass: iterate every pkg:golang/* component and
    // inject the annotation when the ownership index has matches.
    let mut components_annotated: usize = 0;
    let mut matched_import_paths: std::collections::HashSet<String> =
        std::collections::HashSet::new();

    for c in components.iter_mut() {
        if c.purl.ecosystem() != "golang" {
            continue;
        }
        let addresses = enrichment::collect_addresses_for_component(c, &index, scan_root);
        if addresses.is_empty() {
            continue;
        }
        // Track which import_paths were matched for the FR-012 orphan diagnostic.
        let import_path = match c.purl.namespace() {
            Some(ns) => format!("{ns}/{}", c.purl.name()),
            None => c.purl.name().to_string(),
        };
        matched_import_paths.insert(import_path);

        let joined = addresses
            .iter()
            .map(|a| a.0.clone())
            .collect::<Vec<_>>()
            .join(",");
        c.extra_annotations
            .insert("waybill:pants-target".to_string(), json!(joined));
        components_annotated += 1;
    }

    // FR-012 orphan diagnostic: named import_paths with no matching go.sum entry.
    for import_path in index.import_path_to_addresses.keys() {
        if !matched_import_paths.contains(import_path) {
            tracing::info!(
                target: "waybill::scan_fs::package_db::pants_go",
                import_path = %import_path,
                "pants-go reader: go_third_party_package named an import_path with no matching pkg:golang/* component; not fabricated"
            );
        }
    }

    // Toolchain-component-emitted signal — read()'s return already
    // pushed one into the components vector, so look for it.
    let toolchain_component_emitted = components
        .iter()
        .any(|c| c.purl.as_str().starts_with("pkg:generic/go@"))
        as usize;

    tracing::info!(
        target: "waybill::scan_fs::package_db::pants_go",
        build_files_discovered,
        build_files_parsed_ok,
        build_files_skipped_corrupt,
        go_targets_found,
        components_annotated,
        toolchain_component_emitted,
        "pants-go enrichment complete"
    );
}
