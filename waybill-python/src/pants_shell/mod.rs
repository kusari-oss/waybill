//! Milestone 225: Pants shell reader — BUILD-file walker + tool-pin discovery.
//!
//! Discovers `BUILD` files under the scan root (via `safe_walk`),
//! extracts `shell_source` / `shell_sources` / `shunit2_test` /
//! `shunit2_tests` target declarations via a regex-scoped Pants-DSL
//! parser (Constitution Principle I — no embedded Python interpreter),
//! resolves each target's `source=` / `sources=[glob...]` expression
//! against the BUILD file's own directory, and emits one
//! `pkg:generic/*` file-tier component per resolved `.sh` file with a
//! SHA-256 fingerprint and a `waybill:pants-target=<address>`
//! annotation.
//!
//! Also parses `pants.toml` at the scan root for `[shellcheck]` /
//! `[shfmt]` / `[shunit2]` `version = "..."` pins and emits each as
//! a design-tier `pkg:generic/*` build-tool component.
//!
//! Fail-open contract: per-file AND per-target corruption logs a
//! WARN and is skipped; standalone coursier lockfiles / non-Pants
//! BUILD files log INFO and are skipped; the whole scan never aborts
//! on shell-reader issues.
//!
//! See `specs/225-pants-shell-reader/` for spec + plan + contracts.

pub mod build_dsl;
pub mod component_emit;
pub mod config;
pub mod target_resolver;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use waybill_common::resolution::LifecycleScope;

use waybill_catalog::exclude_path::ExclusionSet;
use crate::pants_common;
use waybill_catalog::entry::PackageDbEntry;

// Milestone 664 US2 T046: shared-walker migration types.
use waybill_catalog::walk_registry::{
    globset_from_patterns, ReaderId, ReaderRegistration, SharedWalkerContext,
};

/// The four built-in Pants shell backend target types we recognize.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShellTargetKind {
    /// `shell_source(name=..., source="a.sh")` — single file, runtime.
    ShellSource,
    /// `shell_sources(name=..., sources=["*.sh"])` — glob, runtime.
    ShellSources,
    /// `shunit2_test(name=..., source="a_test.sh")` — single file, dev.
    Shunit2Test,
    /// `shunit2_tests(name=..., sources=["*_test.sh"])` — glob, dev.
    Shunit2Tests,
}

impl ShellTargetKind {
    /// FR-008 lifecycle-scope classification: shunit2 variants tag
    /// Development; shell_source variants tag Runtime.
    pub fn lifecycle_scope(self) -> LifecycleScope {
        match self {
            Self::Shunit2Test | Self::Shunit2Tests => LifecycleScope::Development,
            Self::ShellSource | Self::ShellSources => LifecycleScope::Runtime,
        }
    }

    /// Function-call name (matches the DSL target-function identifier).
    /// Diagnostic helper; not currently invoked from production paths.
    #[allow(dead_code)]
    pub fn as_dsl_name(self) -> &'static str {
        match self {
            Self::ShellSource => "shell_source",
            Self::ShellSources => "shell_sources",
            Self::Shunit2Test => "shunit2_test",
            Self::Shunit2Tests => "shunit2_tests",
        }
    }
}

/// One parsed target declaration extracted from a BUILD file.
#[derive(Debug, Clone)]
pub struct TargetDeclaration {
    /// Which of the 4 built-in shell target types this declaration invokes.
    pub kind: ShellTargetKind,
    /// The `name=` kwarg value. `None` for `shell_sources` /
    /// `shunit2_tests` when omitted (Pants defaults to the dir name);
    /// the resolver fills that in as the parent directory's basename.
    pub name: Option<String>,
    /// The source expression — either a single string literal or a
    /// list of glob patterns.
    pub source: TargetSource,
    /// 1-based line number of the target's opening `(` for diagnostics.
    /// Currently surfaced only in `TargetParseError` variants.
    #[allow(dead_code)]
    pub start_line: u32,
}

/// Source expression: single-string vs list of glob patterns.
#[derive(Debug, Clone)]
pub enum TargetSource {
    /// From `source="path.sh"`.
    Single(String),
    /// From `sources=["*.sh", ...]`. Empty vec = operator omitted the
    /// `sources=` kwarg (Pants default applies — R1 says `["*.sh", "*.bash"]`).
    Globs(Vec<String>),
}

/// Fully-resolved target: address + on-disk files.
#[derive(Debug, Clone)]
pub struct ResolvedTarget {
    /// Canonical Pants target address (`<dir>:<name>` — bare `<name>`
    /// for root-BUILD-file targets).
    pub address: String,
    /// Preserved so the emit layer knows which lifecycle scope to tag.
    pub kind: ShellTargetKind,
    /// Zero or more `.sh` files that survive existence check on disk.
    /// Empty for globs with no matches (INFO diagnostic, not a WARN).
    pub files: Vec<PathBuf>,
}

/// Parse-time failure modes for a single target declaration.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum TargetParseError {
    #[error("target has no name= or source= kwarg (line {line})")]
    MissingRequiredKwarg { line: u32 },
    #[error("target has non-string-literal source expression at line {line}: {snippet}")]
    NonStringLiteralSource { line: u32, snippet: String },
    #[error("unbalanced parens starting at line {line}")]
    UnbalancedParens { line: u32 },
}

/// Milestone 664 US2 T046: shared-walker discovery state — collects
/// `BUILD` file paths during the single-pass descent, replacing the
/// m225 `pants_common::discover_build_files` call inside `read()`.
#[derive(Default, Debug)]
pub struct PantsShellDiscoveredPaths {
    pub build_files: Vec<PathBuf>,
}

/// Per-file callback. Matches basename exactly `BUILD` (case-sensitive
/// per Pants convention — `BUILD.py` / `Build` / `build` are NOT Pants
/// BUILD files).
fn on_pants_shell_file(path: &Path, ctx: &SharedWalkerContext<'_>) {
    if path.file_name().and_then(|s| s.to_str()) != Some("BUILD") {
        return;
    }
    let Some(state) = ctx.state::<Mutex<PantsShellDiscoveredPaths>>(ReaderId::PANTS_SHELL)
    else {
        return;
    };
    let mut guard = match state.lock() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    };
    guard.build_files.push(path.to_path_buf());
}

/// Spec 1689: this reader as a cataloger. The one way it is run.
pub struct PantsShellCataloger;

impl waybill_catalog::catalog::Cataloger for PantsShellCataloger {
    fn tags(&self) -> &'static [waybill_catalog::catalog::Tag] {
        use waybill_catalog::catalog::Tag::{Ecosystem, Evidence, Tier};
        &[Ecosystem("generic"), Tier("design"), Tier("source"), Evidence("manifest")]
    }

    fn id(&self) -> waybill_catalog::catalog::CatalogerId {
        waybill_catalog::walk_registry::ReaderId::PANTS_SHELL
    }

    fn covers(&self) -> &'static [&'static str] {
        &["generic"]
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
        Ok(waybill_catalog::catalog::CatalogOutput::from_entries(finalize(extract_paths(registration), ctx.root, ctx.exclude_set)))
    }
}

/// Build the `ReaderRegistration`.
fn registration() -> anyhow::Result<ReaderRegistration> {
    let patterns = globset_from_patterns(&["**/BUILD"])?;
    Ok(ReaderRegistration {
        reader_id: ReaderId::PANTS_SHELL,
        state: Some(Arc::new(Mutex::new(PantsShellDiscoveredPaths::default()))),
        patterns,
        on_file: Some(on_pants_shell_file),
        on_dir: None,
        descend_into: None,
    })
}

fn extract_paths(registration: &ReaderRegistration) -> PantsShellDiscoveredPaths {
    let Some(state_arc) = registration.state.as_ref() else {
        return PantsShellDiscoveredPaths::default();
    };
    let Some(mutex) = state_arc.downcast_ref::<Mutex<PantsShellDiscoveredPaths>>() else {
        return PantsShellDiscoveredPaths::default();
    };
    let mut guard = match mutex.lock() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    };
    std::mem::take(&mut *guard)
}

/// Legacy public entry — retained during FR-004 coexistence. Callers
/// outside the shared-walker pilot still route through here.
#[allow(dead_code)]
pub fn read(scan_root: &Path, exclude_set: &ExclusionSet) -> Vec<PackageDbEntry> {
    let paths = PantsShellDiscoveredPaths {
        build_files: pants_common::discover_build_files(scan_root, exclude_set),
    };
    finalize(paths, scan_root, exclude_set)
}

/// Post-walker entry — takes precomputed BUILD paths + runs the full
/// m225 pipeline: regex extraction, target resolution, component emit,
/// and `pants.toml` tool-pin discovery at scan root. Returns
/// `Vec::new()` and emits NO log line when zero BUILD files were
/// discovered AND no `pants.toml` is present at the scan root
/// (byte-identity guarantee per FR-011 / SC-003).
fn finalize(
    paths: PantsShellDiscoveredPaths,
    scan_root: &Path,
    _exclude_set: &ExclusionSet,
) -> Vec<PackageDbEntry> {
    // Defensive sort — shared walker sorts per-dir but cross-dir order
    // depends on descent. Legacy safe_walk returned in OS-natural order
    // (unsorted), but m225's downstream pipeline (BTreeMap-keyed file
    // dedup + sorted-address emission) makes final output order
    // deterministic regardless of input order. Sort here to keep the
    // per-BUILD-file `tracing::warn!` diagnostic order deterministic
    // across pilot vs legacy paths.
    let mut build_files = paths.build_files;
    build_files.sort();
    let pants_toml_path = scan_root.join("pants.toml");
    let pants_toml_present = pants_toml_path.is_file();
    if build_files.is_empty() && !pants_toml_present {
        return Vec::new();
    }

    let build_files_discovered = build_files.len();
    let mut build_files_parsed_ok: usize = 0;
    let mut build_files_skipped_corrupt: usize = 0;
    let mut shell_targets_found: usize = 0;

    // File-path → (kind, [owning target addresses])
    // Multiple targets may resolve to the same file (SC-006 dedup).
    let mut file_to_owners: BTreeMap<
        PathBuf,
        (ShellTargetKind, Vec<String>),
    > = BTreeMap::new();

    for build_file in &build_files {
        let bytes = match std::fs::read(build_file) {
            Ok(b) => b,
            Err(e) => {
                // Spec 2007 (#2156): the document says so.
                waybill_catalog::catalog::losses::unreadable(waybill_catalog::walk_registry::ReaderId::PANTS_SHELL, build_file);
                tracing::warn!(
                    target: "waybill::scan_fs::package_db::pants_shell",
                    build_file = %build_file.display(),
                    error = %e,
                    "pants-shell reader: could not read BUILD file; skipping"
                );
                build_files_skipped_corrupt += 1;
                continue;
            }
        };
        let results = build_dsl::extract_targets(&bytes);
        if results.is_empty() {
            // No recognized shell targets in this BUILD file — this is
            // legal (BUILD files can carry other target types like
            // python_source, resource, etc.). NOT a skip.
            build_files_parsed_ok += 1;
            continue;
        }
        let mut any_ok = false;
        let mut any_err = false;
        for r in results {
            match r {
                Ok(decl) => {
                    any_ok = true;
                    shell_targets_found += 1;
                    let resolved =
                        target_resolver::resolve_target(&decl, build_file, scan_root);
                    for f in resolved.files {
                        let canonical =
                            std::fs::canonicalize(&f).unwrap_or_else(|_| f.clone());
                        let entry = file_to_owners
                            .entry(canonical)
                            .or_insert_with(|| (resolved.kind, Vec::new()));
                        // Lifecycle-scope wins for Development if ANY
                        // owning target is a shunit2 (dev-scope wins
                        // over runtime for shared files — dev is the
                        // safer default per contracts §"Lifecycle-
                        // scope on merged targets").
                        if resolved.kind.lifecycle_scope() == LifecycleScope::Development {
                            entry.0 = resolved.kind;
                        }
                        entry.1.push(resolved.address.clone());
                    }
                }
                Err(e) => {
                    any_err = true;
                    // Spec 2007 (#2156): the document says so. A `source=`
                    // that is not a string literal is a form this reader
                    // does not evaluate; any other fault, a target not read.
                    match &e {
                        TargetParseError::NonStringLiteralSource { snippet, .. } => {
                            waybill_catalog::catalog::losses::form_not_read(waybill_catalog::walk_registry::ReaderId::PANTS_SHELL, snippet, build_file)
                        }
                        _ => waybill_catalog::catalog::losses::unreadable(waybill_catalog::walk_registry::ReaderId::PANTS_SHELL, build_file),
                    }
                    tracing::warn!(
                        target: "waybill::scan_fs::package_db::pants_shell",
                        build_file = %build_file.display(),
                        error = %e,
                        "pants-shell reader: target parse error; skipping this target"
                    );
                }
            }
        }
        // Per-file counts: parsed_ok if at least one target parsed;
        // skipped_corrupt only when EVERY target failed AND we found
        // no successes (rare — happens on totally-broken BUILD files).
        if any_ok {
            build_files_parsed_ok += 1;
        } else if any_err {
            build_files_skipped_corrupt += 1;
        }
    }

    // Emit one component per unique file, with all owning targets
    // merged into the annotation.
    let mut components: Vec<PackageDbEntry> = Vec::new();
    for (file, (kind, mut addresses)) in file_to_owners {
        addresses.sort();
        addresses.dedup();
        if let Some(pkg) = component_emit::script_to_package_db_entry(
            &file, &addresses, kind, scan_root,
        ) {
            components.push(pkg);
        }
    }
    let script_components_emitted = components.len();

    // pants.toml tool pins.
    let mut tool_components_emitted: usize = 0;
    if pants_toml_present {
        if let Ok(bytes) = std::fs::read(&pants_toml_path) {
            match config::parse(&bytes) {
                Some(cfg) => {
                    let mut emit_tool = |name: &str, section: Option<&config::ExternalToolSection>| {
                        if let Some(sec) = section {
                            if let Some(v) = sec.version.as_deref() {
                                if !v.is_empty() {
                                    if let Some(pkg) = component_emit::tool_to_package_db_entry(
                                        name,
                                        v,
                                        &pants_toml_path,
                                        scan_root,
                                    ) {
                                        components.push(pkg);
                                        tool_components_emitted += 1;
                                    }
                                }
                            }
                        }
                    };
                    emit_tool("shellcheck", cfg.shellcheck.as_ref());
                    emit_tool("shfmt", cfg.shfmt.as_ref());
                    emit_tool("shunit2", cfg.shunit2.as_ref());
                }
                None => {
                    // Spec 2007 (#2156, FR-006): the document says so, when
                    // this reader has shell targets of its own.
                    if shell_targets_found > 0 {
                        waybill_catalog::catalog::losses::unreadable(waybill_catalog::walk_registry::ReaderId::PANTS_SHELL, &pants_toml_path);
                    }
                    tracing::warn!(
                        target: "waybill::scan_fs::package_db::pants_shell",
                        pants_toml = %pants_toml_path.display(),
                        "pants-shell reader: pants.toml could not be parsed as TOML; skipping tool-pin extraction"
                    );
                }
            }
        } else {
            // Spec 2007 (#2156, FR-006): as above.
            if shell_targets_found > 0 {
                waybill_catalog::catalog::losses::unreadable(waybill_catalog::walk_registry::ReaderId::PANTS_SHELL, &pants_toml_path);
            }
            tracing::warn!(
                target: "waybill::scan_fs::package_db::pants_shell",
                pants_toml = %pants_toml_path.display(),
                "pants-shell reader: pants.toml could not be read; skipping tool-pin extraction"
            );
        }
    }

    tracing::info!(
        target: "waybill::scan_fs::package_db::pants_shell",
        build_files_discovered,
        build_files_parsed_ok,
        build_files_skipped_corrupt,
        shell_targets_found,
        script_components_emitted,
        tool_components_emitted,
        "pants-shell reader complete"
    );

    components
}
