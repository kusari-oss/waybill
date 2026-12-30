//! Milestone 223: Pants pex-lockfile reader — orchestrator entry.
//!
//! Discovers Pex lockfiles (default glob `3rdparty/python/*.lock` +
//! optional `pants.toml`-declared path per FR-004), parses each,
//! and emits one `PackageDbEntry` per locked distribution.
//!
//! Fail-open per contract: any per-file corruption logs a WARN and
//! is skipped; the whole scan never aborts on Pex-lockfile issues.
//!
//! See `specs/223-pants-pex-reader/` for spec + plan + contracts.

pub mod config;
pub mod lockfile;
pub mod resolve_classifier;

use std::path::{Path, PathBuf};

use waybill_catalog::entry::PackageDbEntry;

/// Milestone 672 + 673: where a discovered lockfile came from.
/// Drives the FR-009 map-wins-on-dedup logic — when two
/// `DiscoveredLockfile`s share the same canonicalized path, the one
/// with `origin == PythonResolvesMap` REPLACES the sibling because
/// the pants.toml map key is authoritative over the file-stem-derived
/// name. `PythonLockfileSingular` wins over the auto-discovery peers.
/// The three auto-discovery peers (`DefaultGlob`, `RepoRootGlob`,
/// `LockfilesGlob` from m673) fall to a lex-min `resolve_name`
/// tie-break (see `dedup_by_canonical_path`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DiscoverySource {
    /// Found via the `3rdparty/python/*.lock` default glob (m223).
    /// Resolve name derived from `path.file_stem()`.
    DefaultGlob,
    /// Found via `pants.toml` `[python].lockfile` singular key
    /// (legacy Pants shape). Resolve name derived from
    /// `path.file_stem()` (matches m223 behavior).
    PythonLockfileSingular,
    /// Found via `pants.toml` `[python.resolves]` map (m672).
    /// Resolve name is the map's KEY (authoritative over file-stem
    /// derivation per FR-009).
    PythonResolvesMap,
    /// Milestone 673 FR-001: found via `<scan_root>/*.lock`
    /// enumeration (Pants 2.31+ default layout — no `3rdparty/python/`).
    /// Gated by `is_pex_lockfile_content` content-detection per FR-003;
    /// files that fail the gate silent-skip per FR-004. Resolve name
    /// derived from `path.file_stem()`.
    RepoRootGlob,
    /// Milestone 673 FR-002: found via `<scan_root>/lockfiles/*.lock`
    /// enumeration (Pants convention for dedicated lockfile directories,
    /// e.g. `pantsbuild/example-django`). Non-recursive per FR-009.
    /// Gated by `is_pex_lockfile_content`; silent-skip on gate failure.
    /// Resolve name derived from `path.file_stem()`.
    LockfilesGlob,
}

/// Discovered lockfile: absolute path + resolve name (derived from
/// the filename stem, e.g., `3rdparty/python/mypy.lock` → `mypy`).
#[derive(Clone)]
struct DiscoveredLockfile {
    path: PathBuf,
    resolve_name: String,
    /// Milestone 672: source of the discovery. See [`DiscoverySource`].
    origin: DiscoverySource,
}

/// Milestone 672 FR-013: count how many lockfiles in this scan
/// carried the pre-Pants-2.30 `//`-comment metadata block (i.e., the
/// prefix stripper actually consumed at least one `//` line before
/// handing bytes to the JSON parser). Log-line only in v1 (per 2026-
/// 09-01 clarify Q1); a v2 milestone may promote this to a
/// document-scope annotation.
#[derive(Debug, Default)]
struct LegacyShapeCounter {
    count: usize,
}

impl LegacyShapeCounter {
    /// Record that a lockfile was parsed after the stripper consumed
    /// `stripped_bytes > 0` bytes of leading `//` comments. A zero
    /// value means the file was clean JSON (no increment).
    fn record_stripped(&mut self, stripped_bytes: usize) {
        if stripped_bytes > 0 {
            self.count += 1;
        }
    }

    /// Value emitted into the reader-complete INFO log's
    /// `legacy_shape_lockfiles` field.
    fn as_log_value(&self) -> usize {
        self.count
    }
}

/// Enumerate lockfile candidates: the default `3rdparty/python/*.lock`
/// glob PLUS, if `pants.toml` declares a `[python].lockfile` path,
/// that path (relative to `scan_root`).
///
/// Missing / malformed `pants.toml` gracefully falls through per
/// FR-004; the caller does not need to distinguish "no pants.toml"
/// from "invalid pants.toml".
fn discover_lockfiles(scan_root: &Path) -> Vec<DiscoveredLockfile> {
    let mut out = Vec::new();

    // Default glob: 3rdparty/python/*.lock.
    let default_dir = scan_root.join("3rdparty").join("python");
    if let Ok(read_dir) = std::fs::read_dir(&default_dir) {
        for entry in read_dir.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) == Some("lock") {
                let resolve_name = path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("default")
                    .to_string();
                out.push(DiscoveredLockfile {
                    path,
                    resolve_name,
                    origin: DiscoverySource::DefaultGlob,
                });
            }
        }
    }

    // pants.toml override: [python].lockfile.
    let pants_toml = scan_root.join("pants.toml");
    // Spec 2007 (#2156, FR-006): a `pants.toml` that does not read or parse
    // is recorded below, only if this reader found a lockfile of its own.
    let mut pants_toml_lost = false;
    if pants_toml.exists() {
        match std::fs::read(&pants_toml) {
            Ok(bytes) => {
                if let Some(cfg) = config::parse(&bytes) {
                    if let Some(custom_path) = cfg.python.lockfile {
                        let resolved = scan_root.join(&custom_path);
                        if resolved.exists() {
                            let resolve_name = resolved
                                .file_stem()
                                .and_then(|s| s.to_str())
                                .unwrap_or("default")
                                .to_string();
                            // Avoid duplicating a path we already found via glob.
                            if !out.iter().any(|d| d.path == resolved) {
                                out.push(DiscoveredLockfile {
                                    path: resolved,
                                    resolve_name,
                                    origin: DiscoverySource::PythonLockfileSingular,
                                });
                            }
                        } else {
                            // Spec 2007 (#2156, D2): the document says so.
                            waybill_catalog::catalog::losses::unreadable(waybill_catalog::walk_registry::ReaderId::PANTS, &resolved);
                            tracing::warn!(
                                target: "waybill::scan_fs::package_db::pants",
                                pants_toml = %pants_toml.display(),
                                declared_path = %custom_path,
                                "pants-pex reader: pants.toml declares [python].lockfile path that does not exist on disk; falling back to default glob"
                            );
                        }
                    }
                    // Milestone 672 T012 (US2): walk `[python.resolves]`
                    // bare-string entries per FR-005 + contract C1/C2/C3.
                    // Non-bare-string entries WARN + skip (FR-007);
                    // missing-path entries WARN + skip (FR-008). Other
                    // entries in the same map remain honored.
                    for (resolve_name, value) in &cfg.python.resolves {
                        let Some(path_str) = value.as_str() else {
                            // Spec 2007 (#2156): the document says so.
                            waybill_catalog::catalog::losses::form_not_read(waybill_catalog::walk_registry::ReaderId::PANTS, &format!("{resolve_name} = {value}"), &pants_toml);
                            tracing::warn!(
                                target: "waybill::scan_fs::package_db::pants",
                                pants_toml = %pants_toml.display(),
                                resolve = %resolve_name,
                                observed_type = value.type_str(),
                                "pants-pex reader: `[python.resolves]` entry has non-string value; skipping. m672 v1 supports bare-string values only. File a follow-up issue if table-shape parsing is needed."
                            );
                            continue;
                        };
                        let joined = scan_root.join(path_str);
                        if !joined.exists() {
                            // Spec 2007 (#2156, D2): the document says so.
                            waybill_catalog::catalog::losses::unreadable(waybill_catalog::walk_registry::ReaderId::PANTS, &joined);
                            tracing::warn!(
                                target: "waybill::scan_fs::package_db::pants",
                                pants_toml = %pants_toml.display(),
                                resolve = %resolve_name,
                                declared_path = %path_str,
                                "pants-pex reader: `[python.resolves]` entry names a path that does not exist on disk; skipping"
                            );
                            continue;
                        }
                        out.push(DiscoveredLockfile {
                            path: joined,
                            resolve_name: resolve_name.clone(),
                            origin: DiscoverySource::PythonResolvesMap,
                        });
                    }
                } else {
                    pants_toml_lost = true;
                    tracing::warn!(
                        target: "waybill::scan_fs::package_db::pants",
                        pants_toml = %pants_toml.display(),
                        "pants-pex reader: pants.toml could not be parsed as TOML; falling back to default glob"
                    );
                }
            }
            Err(e) => {
                pants_toml_lost = true;
                tracing::warn!(
                    target: "waybill::scan_fs::package_db::pants",
                    pants_toml = %pants_toml.display(),
                    error = %e,
                    "pants-pex reader: pants.toml could not be read; falling back to default glob"
                );
            }
        }
    }

    // Milestone 673 T004 (US1, FR-001): enumerate `<scan_root>/*.lock`
    // (Pants 2.31+ default layout — `<resolve>.lock` at repo root).
    // Non-recursive. Files gated by `is_pex_lockfile_content`
    // (contract C3); files that FAIL the gate silent-skip per FR-004
    // (no WARN, no counter). Files that PASS append as candidates
    // with `origin: RepoRootGlob` and resolve name from file stem.
    if let Ok(read_dir) = std::fs::read_dir(scan_root) {
        for entry in read_dir.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("lock") {
                continue;
            }
            let Ok(bytes) = std::fs::read(&path) else {
                // Read failure is silent-skip on wide-scope paths
                // (may be a directory named `*.lock`, permission
                // denied on an unrelated file, etc. — FR-004).
                continue;
            };
            if !lockfile::is_pex_lockfile_content(&bytes) {
                // FR-004 silent-skip — this is a non-PEX `.lock` file
                // (Cargo, Poetry, bun, etc.) or a corrupted PEX shape.
                continue;
            }
            let resolve_name = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("default")
                .to_string();
            out.push(DiscoveredLockfile {
                path,
                resolve_name,
                origin: DiscoverySource::RepoRootGlob,
            });
        }
    }

    // Milestone 673 T008 (US2, FR-002): enumerate
    // `<scan_root>/lockfiles/*.lock` (Pants convention for dedicated
    // multi-resolve lockfile directories, e.g. `pantsbuild/example-django`).
    // Non-recursive per FR-009 — only immediate children of the
    // `lockfiles/` directory are candidates. Gate + silent-skip
    // semantics identical to the repo-root loop above.
    let lockfiles_dir = scan_root.join("lockfiles");
    if let Ok(read_dir) = std::fs::read_dir(&lockfiles_dir) {
        for entry in read_dir.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("lock") {
                continue;
            }
            let Ok(bytes) = std::fs::read(&path) else {
                continue;
            };
            if !lockfile::is_pex_lockfile_content(&bytes) {
                continue;
            }
            let resolve_name = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("default")
                .to_string();
            out.push(DiscoveredLockfile {
                path,
                resolve_name,
                origin: DiscoverySource::LockfilesGlob,
            });
        }
    }

    // Milestone 672 T013 (US2): canonicalize + dedup per FR-009.
    // Two candidates that resolve to the same file on disk are
    // parsed exactly once. When dedup fires, the `PythonResolvesMap`
    // entry wins (the pants.toml map key is authoritative over
    // file-stem-derived names). Ties within the same origin fall to
    // the lexically-first `resolve_name`.
    if pants_toml_lost && !out.is_empty() {
        waybill_catalog::catalog::losses::unreadable(waybill_catalog::walk_registry::ReaderId::PANTS, &pants_toml);
    }
    dedup_by_canonical_path(out)
}

/// Milestone 672 T013 (US2, FR-009) + m673 T002 (extended for
/// `RepoRootGlob`/`LockfilesGlob`): canonicalize every candidate's
/// path via `std::fs::canonicalize` (follows symlinks per m672
/// research.md §R4) then group by canonical form. For each collision
/// group, apply the precedence rule:
///
/// 1. Any entry with `origin == PythonResolvesMap` wins
///    (pants.toml map key is authoritative — m672 FR-009).
/// 2. Else any entry with `origin == PythonLockfileSingular` wins
///    (m223 explicit `[python].lockfile` beats auto-discovery).
/// 3. Else the entry with the lexically-first `resolve_name` wins
///    (deterministic tie-break among the three auto-discovery
///    peers: `DefaultGlob`, `RepoRootGlob`, `LockfilesGlob`).
///
/// Paths that fail `canonicalize` (rare — e.g. race with a delete
/// between discovery and here) are dropped with a WARN.
fn dedup_by_canonical_path(candidates: Vec<DiscoveredLockfile>) -> Vec<DiscoveredLockfile> {
    use std::collections::BTreeMap;

    // Group by canonical path. Values are candidate entries that
    // share the same canonical path.
    let mut buckets: BTreeMap<PathBuf, Vec<DiscoveredLockfile>> = BTreeMap::new();
    for candidate in candidates {
        let canonical = match std::fs::canonicalize(&candidate.path) {
            Ok(p) => p,
            Err(e) => {
                // Spec 2007 (#2156): the document says so.
                waybill_catalog::catalog::losses::unreadable(waybill_catalog::walk_registry::ReaderId::PANTS, &candidate.path);
                tracing::warn!(
                    target: "waybill::scan_fs::package_db::pants",
                    path = %candidate.path.display(),
                    error = %e,
                    "pants-pex reader: could not canonicalize discovered lockfile path; skipping"
                );
                continue;
            }
        };
        buckets.entry(canonical).or_default().push(candidate);
    }

    let mut out: Vec<DiscoveredLockfile> = Vec::with_capacity(buckets.len());
    for (canonical, group) in buckets {
        let winner = if let Some(map_entry) = group
            .iter()
            .find(|d| d.origin == DiscoverySource::PythonResolvesMap)
        {
            // Precedence tier 1: `[python.resolves]` map key.
            map_entry.clone()
        } else if let Some(singular_entry) = group
            .iter()
            .find(|d| d.origin == DiscoverySource::PythonLockfileSingular)
        {
            // Precedence tier 2: `[python].lockfile` singular
            // (m673 extension per research.md §R4).
            singular_entry.clone()
        } else {
            // Precedence tier 3: lex-min `resolve_name` among the
            // three auto-discovery peers (`DefaultGlob`,
            // `RepoRootGlob`, `LockfilesGlob`).
            group
                .iter()
                .min_by(|a, b| a.resolve_name.cmp(&b.resolve_name))
                .cloned()
                .expect("group is non-empty by construction")
        };
        // Replace the path with the canonicalized form so downstream
        // reads / logs / dedup operate on the same address space.
        out.push(DiscoveredLockfile {
            path: canonical,
            ..winner
        });
    }
    out
}

/// Public entry — orchestrates lockfile discovery + parsing + entry
/// emission.
///
/// Milestone 672 T019 (US3, FR-010/FR-011/FR-012): the empty-candidates
/// path is Pants-signal-gated. When AT LEAST ONE Pants signal is
/// present (either `3rdparty/python/` OR `pants.toml`) but discovery
/// found zero lockfiles, emit a single-line INFO diagnostic naming the
/// outcome + the two supported override keys so operators can self-
/// diagnose. When NO Pants signal is present, remain silent — this
/// preserves byte-identity for non-Pants repos per m223 SC-003.
/// Milestone 868 (#887) — what the scan learned about resolve OWNERSHIP,
/// as opposed to resolve contents.
///
/// Emitted document-scope so an auditor can see how much of the
/// classification rests on evidence and how much on convention, without
/// re-deriving it from the component set. Both counts are always present
/// when this struct is present, including zero: "nothing needed guessing"
/// and "the field is missing" are different claims, and the distinction is
/// exactly what an auditor needs (FR-003c).
///
/// `None` rather than a zeroed struct when no Pex lockfile was found at all,
/// which is what keeps non-Pants scans byte-identical (contract A-7).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PantsResolveSummary {
    /// Resolves whose lifecycle was decided by the name allowlist or the
    /// runtime default rather than by a `install_from_resolve` declaration.
    pub weak_classification_count: usize,
    /// Lockfiles discovered by glob that `[python.resolves]` does not name.
    /// Their packages have no declarable owner, so they get no resolve
    /// component and no anchor edge — a filename stem is a convention, not
    /// a declaration (FR-003).
    pub unanchored_lockfile_count: usize,
    /// Issue #911 (#902 item 3) — the resolves `[python.resolves]` NAMES,
    /// lexically sorted. Anchored.
    pub declared_resolves: Vec<String>,
    /// Issue #911 — the resolves found by filename convention, lexically
    /// sorted. Not anchored, and deliberately so (FR-009): naming them is
    /// information, not an ownership claim the repository never made.
    ///
    /// A count told a consumer HOW MANY resolves it could not walk from. It
    /// could not tell them WHICH, so it could not tell them whether the
    /// repository was partitionable at all.
    pub discovered_resolves: Vec<String>,
}

/// Milestone 1064 (#924) — one reader's contribution to the repository-wide
/// statement, with bare resolve names. [`PantsResolveSummary::merge`]
/// qualifies them, so no reader has to know about the other namespace.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolveSummaryPart {
    pub namespace: waybill_catalog::pants_resolve::LanguageNamespace,
    pub declared: Vec<String>,
    pub discovered: Vec<String>,
    pub weak_classification: usize,
    pub unanchored_lockfiles: usize,
}

fn resolve_part_json(p: &ResolveSummaryPart) -> serde_json::Value {
    serde_json::json!({
        "namespace": p.namespace.as_str(),
        "declared": p.declared,
        "discovered": p.discovered,
        "weak_classification": p.weak_classification,
        "unanchored_lockfiles": p.unanchored_lockfiles,
    })
}

/// Spec 1690: one language namespace's part of the resolve summary, as a
/// document fact. Every part is kept; `PantsResolveSummary::merge` makes
/// the one summary (the archive merge then keeps the parent's).
pub static RESOLVE_PART: waybill_catalog::facts::FactDecl<ResolveSummaryPart> =
    waybill_catalog::facts::FactDecl {
        id: "pants-resolve-part",
        rule: waybill_catalog::facts::Rule::KeepAll,
        to_json: Some(resolve_part_json),
    };

/// Spec 1722: the merged summary as a document fact. `read_all` derives it
/// from every [`RESOLVE_PART`]; its one row is `waybill:resolve-ownership`,
/// an object. SPDX 2.3 and 3 carry it as a real object in their envelopes;
/// CycloneDX, whose `properties[].value` holds only a string, carries its
/// compact form (`Row::cdx_value`). Membership (C143) is carried the same
/// way, and C161 matching it is the point: two structured doc-scope values
/// should not be encoded differently. An archive member's is dropped and
/// counted (spec 1683's rule).
pub static RESOLVE_SUMMARY_DOC: waybill_catalog::facts::DocumentFact<PantsResolveSummary> =
    waybill_catalog::facts::DocumentFact {
        id: "pants-resolve-summary",
        keys: &["waybill:resolve-ownership"],
        rows: resolve_summary_rows,
        across: waybill_catalog::facts::Across::ParentOnly,
        rebase: None,
    };

fn resolve_summary_rows(summary: &PantsResolveSummary) -> Vec<waybill_catalog::facts::Row> {
    vec![waybill_catalog::facts::Row::new("waybill:resolve-ownership", summary.as_wire_value())]
}

impl PantsResolveSummary {
    /// Milestone 1064 (#924) — one statement for the whole repository.
    ///
    /// Names become `<namespace>:<name>` (C163's form), both lists are
    /// sorted and deduplicated over the qualified string, and counts are
    /// summed. `None` when no reader found a lockfile, which is what keeps a
    /// non-Pants scan byte-identical (FR-014).
    pub fn merge(parts: impl IntoIterator<Item = ResolveSummaryPart>) -> Option<Self> {
        let mut any = false;
        let mut out = Self::default();
        for part in parts {
            any = true;
            let q = |n: &String| waybill_catalog::pants_resolve::qualify(part.namespace, n);
            out.declared_resolves.extend(part.declared.iter().map(q));
            out.discovered_resolves.extend(part.discovered.iter().map(q));
            out.weak_classification_count += part.weak_classification;
            out.unanchored_lockfile_count += part.unanchored_lockfiles;
        }
        if !any {
            return None;
        }
        out.declared_resolves.sort();
        out.declared_resolves.dedup();
        out.discovered_resolves.sort();
        out.discovered_resolves.dedup();
        Some(out)
    }

    /// Wire form for the `waybill:resolve-ownership` annotation.
    ///
    /// Issue #911 replaced the `key=value;key=value` string with a JSON
    /// object. A flat scalar cannot carry a list without inventing a second
    /// delimiter level, and JSON is the encoding every other plural value
    /// here already uses.
    ///
    /// An existing reader of the count form breaks **loudly** — the value is
    /// no longer `k=v` at all — which is the right failure for a format
    /// change a consumer has to notice. Both name lists are lexically sorted
    /// so the value is byte-stable across runs.
    pub fn as_wire_value(&self) -> serde_json::Value {
        serde_json::json!({
            "declared": self.declared_resolves,
            "discovered": self.discovered_resolves,
            "weak_classification": self.weak_classification_count,
            "unanchored_lockfiles": self.unanchored_lockfile_count,
        })
    }
}

pub fn read_with_summary(scan_root: &Path) -> (Vec<PackageDbEntry>, Option<ResolveSummaryPart>) {
    // Milestone 868 (#887) — read the configuration's own statements about
    // resolves once, up front.
    //
    // `declared_resolve_names` is every resolve `[python.resolves]` names: the
    // full registry, application and tool lockfiles alike. Only these get an
    // owning component, because only these have an ownership the project
    // actually declared.
    //
    // `tool_declared` is the narrower set a tool section back-references via
    // `install_from_resolve`. Knowingly partial — on the measured target it
    // covers five of nine, while `towncrier` and `pants-plugins` are tooling
    // nothing declares — so absence means "fall back visibly", never "infer
    // from the name".
    let (declared_resolve_names, tool_declared_resolves) = {
        let toml_path = scan_root.join("pants.toml");
        match std::fs::read(&toml_path).ok().and_then(|b| config::parse(&b)) {
            Some(cfg) => (
                cfg.python.resolves.keys().cloned().collect::<std::collections::BTreeSet<_>>(),
                cfg.tool_declared_resolves(),
            ),
            None => Default::default(),
        }
    };
    let mut unanchored_lockfiles: usize = 0;
    // #911 — the same branch that counts now records WHICH.
    let mut declared_seen: Vec<String> = Vec::new();
    let mut discovered_seen: Vec<String> = Vec::new();
    let mut weak_classification: usize = 0;
    let default_dir_exists = scan_root.join("3rdparty").join("python").exists();
    let pants_toml_exists = scan_root.join("pants.toml").exists();
    // Milestone 673 T009 (US2, FR-006): the `<scan_root>/lockfiles/`
    // directory counts as a Pants signal so the m672 US3 zero-
    // discovered diagnostic INFO log fires for repos that use ONLY
    // the `lockfiles/` convention (no `pants.toml`, no
    // `3rdparty/python/`). Directory-existence check only — its
    // contents don't matter for the signal.
    let lockfiles_dir_exists = scan_root.join("lockfiles").exists();
    let pants_signal_present =
        default_dir_exists || pants_toml_exists || lockfiles_dir_exists;

    let mut candidates = discover_lockfiles(scan_root);
    // Milestone 1064 (#924, research R2): Pants's built-in default. With a
    // `pants.toml` and no `[python].resolves`, Pants itself declares
    // `{"python-default": "3rdparty/python/default.lock"}`; name the resolve
    // as Pants does and treat it as declared.
    let mut builtin_default: Option<String> = None;
    if waybill_catalog::pants_resolve::builtin_default_applies(
        scan_root,
        waybill_catalog::pants_resolve::LanguageNamespace::Python,
    ) {
        let (name, rel) = waybill_catalog::pants_resolve::pants_builtin_default(
            waybill_catalog::pants_resolve::LanguageNamespace::Python,
        );
        // Candidates carry canonical paths (m672 FR-009), so the default
        // path must be canonical too. Comparing the raw join missed whenever
        // the scan root went through a symlink (macOS `/var` tempdirs) or
        // on Windows, where canonical paths gain a `\\?\` prefix.
        let joined = scan_root.join(rel);
        let default_path = std::fs::canonicalize(&joined).unwrap_or(joined);
        if let Some(c) = candidates.iter_mut().find(|c| c.path == default_path) {
            c.resolve_name = name.to_string();
            builtin_default = Some(name.to_string());
        }
    }
    if candidates.is_empty() {
        if pants_signal_present {
            tracing::info!(
                target: "waybill::scan_fs::package_db::pants",
                lockfiles_discovered = 0_usize,
                hint = "supply lockfile paths via `[python.resolves]` or `[python].lockfile` in pants.toml",
                "pants-pex reader complete"
            );
        }
        // Zero lockfiles found: no ownership was learned, so the doc-scope
        // summary stays absent rather than reporting two honest zeroes that
        // would change every non-Pants document (contract A-7).
        return (Vec::new(), None);
    }

    let lockfiles_discovered = candidates.len();
    let mut lockfiles_parsed_ok: usize = 0;
    let mut lockfiles_skipped_corrupt: usize = 0;
    // Milestone 672 T007 FR-013: count how many parsed lockfiles
    // carried the `//`-comment legacy shape.
    let mut legacy_counter = LegacyShapeCounter::default();
    let mut components: Vec<PackageDbEntry> = Vec::new();

    for candidate in &candidates {
        let bytes = match std::fs::read(&candidate.path) {
            Ok(b) => b,
            Err(e) => {
                // Spec 2007 (#2156): the document says so.
                waybill_catalog::catalog::losses::unreadable(waybill_catalog::walk_registry::ReaderId::PANTS, &candidate.path);
                tracing::warn!(
                    target: "waybill::scan_fs::package_db::pants",
                    lockfile = %candidate.path.display(),
                    error = %e,
                    "pants-pex reader: could not read lockfile bytes; skipping"
                );
                lockfiles_skipped_corrupt += 1;
                continue;
            }
        };
        let Some((lock, was_legacy_shape)) = lockfile::parse(&bytes) else {
            // Milestone 674 FR-002 (Pants uv-backend fallback): if the
            // PEX parse failed, try to parse as a uv.lock. Modern
            // Pants can use `uv` as its Python resolver backend and
            // generates uv-shape TOML lockfiles at Pants-declared
            // paths. When uv.lock parse succeeds, emit its components
            // with the Pants resolve-name annotation preserved.
            //
            // Spec 2007 (#2156, D3): what pip's parser records about this
            // file is pants's, as the file is.
            let (uv_parsed, pip_losses) = waybill_catalog::catalog::losses::during(|| {
                crate::pip::uv_lock::parse_uv_lock_bytes(
                    &bytes,
                    &candidate.path.display().to_string(),
                    &candidate.resolve_name,
                )
            });
            waybill_catalog::catalog::losses::record_as(waybill_catalog::walk_registry::ReaderId::PANTS, pip_losses);
            if let Some(uv_entries) = uv_parsed {
                let n = uv_entries.len();
                tracing::info!(
                    target: "waybill::scan_fs::package_db::pants",
                    lockfile = %candidate.path.display(),
                    packages = n,
                    resolve = %candidate.resolve_name,
                    "uv-lock reader: recognized as uv.lock format after Pex parse rejection"
                );
                components.extend(uv_entries);
                lockfiles_parsed_ok += 1;
                continue;
            }
            // Neither PEX nor uv — genuine parse failure. lockfile::parse
            // already emitted a WARN with the PEX reason;
            // parse_uv_lock_bytes emitted its own WARN (or silent None
            // on non-JSON/TOML). Skip the file.
            // Spec 2007 (#2156): the document says so.
            waybill_catalog::catalog::losses::unreadable(waybill_catalog::walk_registry::ReaderId::PANTS, &candidate.path);
            tracing::warn!(
                target: "waybill::scan_fs::package_db::pants",
                lockfile = %candidate.path.display(),
                "pants-pex reader: parse failed for the file above; skipping"
            );
            lockfiles_skipped_corrupt += 1;
            continue;
        };
        lockfiles_parsed_ok += 1;
        // T007: record legacy-shape lockfiles. The stripper returns a
        // (potentially shortened) slice; `was_legacy_shape` is true
        // iff at least one leading `//` line was consumed. Pass a
        // non-zero sentinel so `record_stripped` increments the count
        // (the counter tracks files, not bytes — see T005 tests).
        if was_legacy_shape {
            legacy_counter.record_stripped(1);
        }
        // Milestone 868 (#887) — read the declaration ONCE per lockfile, so
        // this resolve's packages and its owning component cannot end up
        // classified from different evidence.
        let declared_by_tool = tool_declared_resolves.contains(&candidate.resolve_name);
        for resolve in &lock.locked_resolves {
            let active = lockfile::active_extras(&lock, resolve);
            for req in &resolve.locked_requirements {
                if let Some(entry) = lockfile::locked_req_to_entry(
                    req,
                    &candidate.path,
                    &candidate.resolve_name,
                    declared_by_tool,
                    &active,
                ) {
                    components.push(entry);
                }
            }
        }
        // Milestone 868 (#887) — the component that owns this resolve.
        // Emitted only for a resolve the project's configuration NAMES: a
        // lockfile found by glob carries a name derived from its filename
        // stem, which is a convention rather than a declaration of
        // ownership, so it stays unanchored and is counted (FR-003).
        let declaration = if declared_resolve_names.contains(&candidate.resolve_name) {
            waybill_catalog::pants_resolve::Declaration::Configured
        } else if builtin_default.as_deref() == Some(candidate.resolve_name.as_str()) {
            waybill_catalog::pants_resolve::Declaration::PantsDefault
        } else {
            waybill_catalog::pants_resolve::Declaration::Discovered
        };
        if declaration.is_declared() {
            declared_seen.push(candidate.resolve_name.clone());
            if let Some(entry) = lockfile::resolve_component_entry(
                &lock,
                &candidate.path,
                &candidate.resolve_name,
                declared_by_tool,
            ) {
                if !declared_by_tool {
                    weak_classification += 1;
                }
                components.push(entry);
            }
        } else {
            unanchored_lockfiles += 1;
            discovered_seen.push(candidate.resolve_name.clone());
        }
    }
    // Lexically sorted and deduplicated: two scans of one repository must
    // produce a byte-identical value, and discovery order is what varies.
    declared_seen.sort();
    declared_seen.dedup();
    discovered_seen.sort();
    discovered_seen.dedup();

    let components_emitted = components.len();
    if unanchored_lockfiles > 0 {
        tracing::warn!(
            target: "waybill::scan_fs::package_db::pants",
            unanchored_lockfiles,
            "pants-pex reader: {} lockfile(s) are not named by `[python.resolves]`; \
             their packages have no declarable owner and are left unanchored \
             (a filename stem is a convention, not a declaration)",
            unanchored_lockfiles,
        );
    }
    tracing::info!(
        target: "waybill::scan_fs::package_db::pants",
        lockfiles_discovered,
        lockfiles_parsed_ok,
        lockfiles_skipped_corrupt,
        legacy_shape_lockfiles = legacy_counter.as_log_value(),
        components_emitted,
        weak_classification,
        unanchored_lockfiles,
        "pants-pex reader complete"
    );

    // `None` when no Pex lockfile was found at all — that is what keeps a
    // non-Pants scan byte-identical (contract A-7). Once one was found, both
    // counts are reported even at zero (FR-003c).
    let summary = (lockfiles_discovered > 0).then_some(ResolveSummaryPart {
        namespace: waybill_catalog::pants_resolve::LanguageNamespace::Python,
        declared: declared_seen,
        discovered: discovered_seen,
        weak_classification,
        unanchored_lockfiles,
    });

    (components, summary)
}

// -------------------------------------------------------------------
// Milestone 672 T005 (foundational): `LegacyShapeCounter` unit tests.
// See data-model.md §"Struct 3" for the contract.
// -------------------------------------------------------------------

/// Spec 1697: the Pants Pex-lockfile reader as a cataloger. The one way a scan runs it.
pub struct PantsCataloger;

impl waybill_catalog::catalog::Cataloger for PantsCataloger {
    fn tags(&self) -> &'static [waybill_catalog::catalog::Tag] {
        use waybill_catalog::catalog::Tag::{Ecosystem, Evidence, Tier};
        &[Ecosystem("pypi"), Tier("source"), Evidence("lockfile")]
    }

    fn id(&self) -> waybill_catalog::catalog::CatalogerId {
        waybill_catalog::walk_registry::ReaderId::PANTS
    }

    fn covers(&self) -> &'static [&'static str] {
        &["pypi"]
    }

    fn registration(
        &self,
        _ctx: &waybill_catalog::catalog::CatalogContext<'_>,
    ) -> anyhow::Result<waybill_catalog::walk_registry::ReaderRegistration> {
        Ok(waybill_catalog::walk_registry::ReaderRegistration::no_walk(self.id()))
    }

    fn finalize(
        &self,
        ctx: &waybill_catalog::catalog::CatalogContext<'_>,
        _registration: &waybill_catalog::walk_registry::ReaderRegistration,
    ) -> Result<waybill_catalog::catalog::CatalogOutput, waybill_catalog::catalog::CatalogError> {
        // Its part of the resolve summary is a fact, as the other
        // producers' parts are; `read_all` merges them. Listed before
        // them, so its part is first, as it was when `read_all` called
        // this reader itself (the merge does not depend on the order:
        // `specs/1697-last-four-readers/measurements/pants-merge.md`).
        let (entries, part) = read_with_summary(ctx.root);
        let output = waybill_catalog::catalog::CatalogOutput::from_entries(entries);
        Ok(match part {
            Some(part) => output.with_fact(&RESOLVE_PART, part),
            None => output,
        })
    }
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;

    // Milestone 1064 (#924) — the repository-wide statement.
    fn part(
        namespace: waybill_catalog::pants_resolve::LanguageNamespace,
        declared: &[&str],
        discovered: &[&str],
        weak: usize,
    ) -> ResolveSummaryPart {
        ResolveSummaryPart {
            namespace,
            declared: declared.iter().map(|s| s.to_string()).collect(),
            discovered: discovered.iter().map(|s| s.to_string()).collect(),
            weak_classification: weak,
            unanchored_lockfiles: discovered.len(),
        }
    }

    #[test]
    fn merge_of_nothing_is_absent() {
        assert_eq!(PantsResolveSummary::merge(std::iter::empty()), None);
    }

    #[test]
    fn merge_qualifies_sorts_and_sums_across_namespaces() {
        use waybill_catalog::pants_resolve::LanguageNamespace::{Jvm, Python};
        let merged = PantsResolveSummary::merge([
            part(Python, &["lint", "default"], &["mypy"], 2),
            part(Jvm, &["default"], &[], 1),
        ])
        .unwrap();
        assert_eq!(
            merged.as_wire_value(),
            serde_json::json!({
                "declared": ["jvm:default", "python:default", "python:lint"],
                "discovered": ["python:mypy"],
                "weak_classification": 3,
                "unanchored_lockfiles": 1,
            })
        );
    }

    #[test]
    fn merge_is_independent_of_part_order() {
        use waybill_catalog::pants_resolve::LanguageNamespace::{Jvm, Python};
        let a = PantsResolveSummary::merge([part(Python, &["x"], &[], 0), part(Jvm, &["x"], &[], 0)]);
        let b = PantsResolveSummary::merge([part(Jvm, &["x"], &[], 0), part(Python, &["x"], &[], 0)]);
        assert_eq!(a, b);
    }

    #[test]
    fn legacy_shape_counter_starts_at_zero() {
        let counter = LegacyShapeCounter::default();
        assert_eq!(counter.as_log_value(), 0);
    }

    #[test]
    fn legacy_shape_counter_record_zero_stripped_is_noop() {
        // A clean-JSON file (stripper returns the input slice
        // unchanged) contributes zero bytes stripped → counter
        // stays at zero (contract C4 idempotence guarantee at the
        // stripper level; the counter mirrors that).
        let mut counter = LegacyShapeCounter::default();
        counter.record_stripped(0);
        assert_eq!(counter.as_log_value(), 0);
        counter.record_stripped(0);
        counter.record_stripped(0);
        assert_eq!(counter.as_log_value(), 0);
    }

    #[test]
    fn legacy_shape_counter_record_positive_increments_by_one_not_by_bytes() {
        // The counter tracks lockfile COUNT, not stripped-byte
        // count. Any `record_stripped(N > 0)` call increments by
        // exactly 1 regardless of N.
        let mut counter = LegacyShapeCounter::default();
        counter.record_stripped(4096); // large legacy block
        counter.record_stripped(1); // minimum non-zero
        counter.record_stripped(0); // clean file — skip
        counter.record_stripped(500);
        assert_eq!(
            counter.as_log_value(),
            3,
            "counter must count files (3 non-zero calls), not bytes"
        );
    }
}

// -------------------------------------------------------------------
// Milestone 868 T007-T008 (US1): resolve-component emission.
// Contracts A-2 (declared, never guessed), A-6 (invents nothing),
// A-7 (no resolve => unchanged). See contracts/resolve-anchoring.md.
// -------------------------------------------------------------------

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod m868_resolve_component_tests {
    use super::*;

    /// A PEX lockfile body carrying both locked packages and the
    /// top-level `requirements` the resolve was asked to provide.
    fn synth_lockfile(packages: &[(&str, &str)], requirements: &[&str]) -> Vec<u8> {
        let locked: Vec<String> = packages
            .iter()
            .map(|(name, version)| {
                format!(
                    r#"{{"project_name":"{name}","version":"{version}","artifacts":[{{"algorithm":"sha256","hash":"{h}","url":"https://files.pythonhosted.org/packages/xx/{m}-{version}-py3-none-any.whl"}}]}}"#,
                    h = "a".repeat(64),
                    m = name.replace('-', "_"),
                )
            })
            .collect();
        let reqs: Vec<String> = requirements.iter().map(|r| format!("\"{r}\"")).collect();
        format!(
            r#"{{"pex_version":"2.10.0","requirements":[{reqs}],"locked_resolves":[{{"locked_requirements":[{locked}]}}]}}"#,
            reqs = reqs.join(","),
            locked = locked.join(","),
        )
        .into_bytes()
    }

    fn write(root: &Path, rel: &str, bytes: &[u8]) {
        let p = root.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, bytes).unwrap();
    }

    /// Every component the reader marks as owning a resolve, by the
    /// resolve name it carries. Read from the emitted entries, never
    /// from a count the reader reports about itself (contract A-8).
    fn resolve_components(entries: &[PackageDbEntry]) -> Vec<(String, String)> {
        let mut out: Vec<(String, String)> = entries
            .iter()
            .filter(|e| {
                e.extra_annotations
                    .get("waybill:component-kind")
                    .and_then(|v| v.as_str())
                    == Some("lockfile-resolve")
            })
            .map(|e| {
                (
                    e.purl.as_str().to_string(),
                    // #911 — via the accessor; a direct `.as_str()` returns
                    // None once membership is an array and this would
                    // silently become an empty string.
                    waybill_catalog::pants_resolve::read_single(
                        &e.extra_annotations,
                    )
                        .unwrap_or_default(),
                )
            })
            .collect();
        out.sort();
        out
    }

    #[test]
    fn t007_one_resolve_component_per_declared_resolve_named_by_declaration() {
        // FR-002 / contract A-2: two `[python.resolves]` entries yield
        // exactly two resolve components, each identified by the name the
        // configuration declares — NOT by the lockfile's filename stem,
        // which here deliberately differs from both map keys.
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        write(
            root,
            "pants.toml",
            br#"
[python.resolves]
app-runtime = "locks/stem-one.lock"
lint-tools = "locks/stem-two.lock"
"#,
        );
        write(
            root,
            "locks/stem-one.lock",
            &synth_lockfile(
                &[("waybill-fixture-alpha", "1.0.0"), ("waybill-fixture-beta", "2.0.0")],
                &["waybill-fixture-alpha~=1.0"],
            ),
        );
        write(
            root,
            "locks/stem-two.lock",
            &synth_lockfile(&[("waybill-fixture-gamma", "3.0.0")], &["waybill-fixture-gamma"]),
        );

        let entries = read_with_summary(root).0;
        let resolves = resolve_components(&entries);

        assert_eq!(
            resolves,
            vec![
                (
                    "pkg:generic/app-runtime?pants-namespace=python".to_string(),
                    "app-runtime".to_string()
                ),
                (
                    "pkg:generic/lint-tools?pants-namespace=python".to_string(),
                    "lint-tools".to_string()
                ),
            ],
            "expected one resolve component per declared resolve, named by the \
             declaration rather than the file stem; got {resolves:#?}",
        );

        // Contract A-6: anchoring invents no PACKAGE. The three synthetic
        // packages are exactly the three the lockfiles lock.
        let pypi: Vec<String> = entries
            .iter()
            .map(|e| e.purl.as_str().to_string())
            .filter(|p| p.starts_with("pkg:pypi/"))
            .collect();
        assert_eq!(
            pypi.len(),
            3,
            "resolve components must not add package components; got {pypi:#?}",
        );
    }

    #[test]
    fn t007b_resolve_component_depends_on_declared_requirements_only() {
        // FR-001: the resolve owns what the lockfile SAYS it was asked
        // for. `beta` is locked but not requested — it is reachable as a
        // transitive of alpha, not as a direct child of the resolve.
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        write(
            root,
            "pants.toml",
            br#"
[python.resolves]
app-runtime = "locks/app.lock"
"#,
        );
        write(
            root,
            "locks/app.lock",
            &synth_lockfile(
                &[("waybill-fixture-alpha", "1.0.0"), ("waybill-fixture-beta", "2.0.0")],
                &["waybill-fixture-alpha~=1.0"],
            ),
        );

        let entries = read_with_summary(root).0;
        let resolve = entries
            .iter()
            .find(|e| e.purl.as_str() == "pkg:generic/app-runtime?pants-namespace=python")
            .expect("resolve component must be emitted");
        assert_eq!(
            resolve.depends,
            vec!["waybill-fixture-alpha".to_string()],
            "resolve must depend on its DECLARED requirements, not on \
             everything the lockfile locks",
        );
    }

    #[test]
    fn t008_no_resolve_component_without_a_declaration() {
        // FR-007 / contract A-7: the same lockfile, discovered by the
        // default glob with NO `[python.resolves]` naming it, yields the
        // same packages and NO resolve component. A filename stem is a
        // convention, not a declaration of ownership.
        //
        // Not at `3rdparty/python/default.lock`: with a pants.toml and no
        // `[python.resolves]`, Pants itself declares that path as
        // `python-default` (m1064 R2).
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        write(root, "pants.toml", b"[python]\n");
        write(
            root,
            "3rdparty/python/app.lock",
            &synth_lockfile(&[("waybill-fixture-alpha", "1.0.0")], &["waybill-fixture-alpha"]),
        );

        let entries = read_with_summary(root).0;
        assert!(
            !entries.is_empty(),
            "the glob-discovered lockfile must still be read",
        );
        assert_eq!(
            resolve_components(&entries),
            Vec::<(String, String)>::new(),
            "a resolve nobody declares must own nothing",
        );
        assert!(
            entries
                .iter()
                .any(|e| e.purl.as_str().starts_with("pkg:pypi/waybill-fixture-alpha")),
            "the packages themselves are unaffected",
        );
    }

    /// m1064 R2 through a symlinked scan root. Candidate paths are
    /// canonical, so a default path built from the raw root never matched
    /// and the built-in default was silently lost (macOS tempdirs, Windows).
    #[cfg(unix)]
    #[test]
    fn builtin_default_is_named_through_a_symlinked_root() {
        let dir = tempfile::tempdir().unwrap();
        let real = dir.path().join("real");
        write(&real, "pants.toml", b"[python]\n");
        write(
            &real,
            "3rdparty/python/default.lock",
            &synth_lockfile(&[("waybill-fixture-alpha", "1.0.0")], &["waybill-fixture-alpha"]),
        );
        let link = dir.path().join("link");
        std::os::unix::fs::symlink(&real, &link).unwrap();

        let entries = read_with_summary(&link).0;
        assert_eq!(
            resolve_components(&entries),
            vec![(
                "pkg:generic/python-default?pants-namespace=python".to_string(),
                "python-default".to_string()
            )],
        );
    }
}
