//! Gradle source-tree reader (milestone 106 US3, closes #277).
//!
//! Gradle projects on disk emit dependency lockfiles in one of two shapes:
//!
//! - `gradle.lockfile` — application/library runtime classpath
//! - `buildscript-gradle.lockfile` — build-script (plugin) classpath
//!
//! Both files share a single line-oriented format. The filename alone
//! determines the lifecycle scope of the entries — runtime (no scope) vs
//! build — which the existing milestone-052 emission path then translates
//! into native CDX / SPDX 2.3 / SPDX 3 fields.
//!
//! Per spec FR-005 + FR-006 + Contract `gradle-lockfile.md`. PURLs are
//! emitted as `pkg:maven/<group>/<name>@<version>` so existing deps.dev
//! and Maven-side enrichment downstream applies without changes.
//!
//! Cross-platform (no `#[cfg(unix)]`); zero new Cargo deps. Parse failures
//! emit `tracing::warn!` and yield zero components for that file (FR-015).

pub(super) mod cache_reader;
// `ladder` + `tier` are `pub` (not `pub(super)`) because the scan's
// document facts (spec 1722, [`SCAN_SUMMARY_DOC`]) carry
// `GradleScanSummary` outside the module tree to the format emitters,
// which write `waybill:gradle-resolution-tier`.
pub mod ladder;
pub(super) mod lockfile;
pub(super) mod static_parser;
pub(super) mod subprocess;
pub mod tier;
pub(super) mod version_catalog;
pub(crate) mod variables;

use std::path::{Path, PathBuf};

/// Spec 1983 (#1843): the path a declaration of the project in `dir` cites:
/// its `build.gradle`, else its `build.gradle.kts`, else the directory. A
/// declaration cites the build file that declares it, as a Maven one cites
/// its pom; a directory equal to the scan root stayed an absolute host path
/// in documents, and a directory has no hash for its occurrence.
pub(crate) fn declaring_build_file(dir: &Path) -> PathBuf {
    ["build.gradle", "build.gradle.kts"]
        .iter()
        .map(|f| dir.join(f))
        .find(|p| p.is_file())
        .unwrap_or_else(|| dir.to_path_buf())
}

use super::PackageDbEntry;

// Milestone 664 US2 T041: shared-walker migration types.
use crate::scan_fs::walk_registry::{
    ReaderId, ReaderRegistration, SharedWalkerContext,
};
use std::ffi::OsStr;
use std::sync::{Arc, Mutex};

/// Per-scan state — accumulates Gradle project directories discovered
/// via `on_dir` callback + sibling-lookup. This is the first reader to
/// use the sibling-lookup pattern from FR-003 + quickstart.md's
/// "two-phase reader" recipe.
#[derive(Default, Debug)]
pub(crate) struct GradleDiscoveredPaths {
    pub(crate) project_dirs: Vec<PathBuf>,
}

/// Per-directory callback. Fires once per dir descended into. Consults
/// `ctx.dir_index()` (populated by the shared walker before dispatch)
/// to check for Gradle-marker files — no fresh `read_dir()` syscalls.
/// This is the FR-003 sibling-lookup pattern.
fn on_gradle_dir(dir: &Path, ctx: &SharedWalkerContext<'_>) {
    let Some(state) = ctx.state::<Mutex<GradleDiscoveredPaths>>(ReaderId::GRADLE) else {
        return;
    };
    // Sibling lookup — zero extra syscalls per FR-003 / contract C2.
    let is_gradle_project = [
        OsStr::new("build.gradle"),
        OsStr::new("build.gradle.kts"),
        OsStr::new("settings.gradle"),
        OsStr::new("settings.gradle.kts"),
        // m106 lockfile presence also qualifies — some projects have
        // lockfiles without build.gradle (Gradle 7+ supports
        // settings-only projects with per-subproject build files).
        OsStr::new("gradle.lockfile"),
        OsStr::new("buildscript-gradle.lockfile"),
    ]
    .iter()
    .any(|marker| ctx.dir_index().contains(dir, marker));
    if !is_gradle_project {
        return;
    }
    let mut guard = match state.lock() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    };
    guard.project_dirs.push(dir.to_path_buf());
}

fn scan_summary_json(s: &ladder::GradleScanSummary) -> serde_json::Value {
    serde_json::json!({
        "aggregate_tier": s.aggregate_tier.as_annotation_str(),
        "aggregate_mixed": s.aggregate_mixed,
        "fallback_summary": s.fallback_summary,
    })
}

/// Spec 1690: which resolution tier this scan's Gradle projects used, as a
/// document fact. One per scan (the archive merge keeps the parent's).
pub(crate) static SCAN_SUMMARY: crate::scan_fs::catalog::facts::FactDecl<ladder::GradleScanSummary> =
    crate::scan_fs::catalog::facts::FactDecl {
        id: "gradle-scan-summary",
        rule: crate::scan_fs::catalog::facts::Rule::KeepFirst,
        to_json: Some(scan_summary_json),
    };

/// Spec 1722: the Gradle summary as a document fact. Its rows: the tier
/// (`mixed` when subprojects differ), then the fallback reason when one was
/// recorded. An archive member's is dropped and counted (spec 1683's rule).
pub(crate) static SCAN_SUMMARY_DOC: crate::scan_fs::catalog::facts::DocumentFact<ladder::GradleScanSummary> =
    crate::scan_fs::catalog::facts::DocumentFact {
        id: "gradle-scan-summary",
        keys: &["waybill:gradle-resolution-tier", "waybill:gradle-fallback-reason"],
        rows: scan_summary_rows,
        across: crate::scan_fs::catalog::facts::Across::ParentOnly,
        rebase: None,
    };

fn scan_summary_rows(summary: &ladder::GradleScanSummary) -> Vec<crate::scan_fs::catalog::facts::Row> {
    use crate::scan_fs::catalog::facts::Row;
    let tier = if summary.aggregate_mixed { "mixed" } else { summary.aggregate_tier.as_annotation_str() };
    let mut rows = vec![Row::new("waybill:gradle-resolution-tier", serde_json::json!(tier))];
    if let Some(reason) = &summary.fallback_summary {
        rows.push(Row::new("waybill:gradle-fallback-reason", serde_json::json!(reason)));
    }
    rows
}

/// Spec 1689: this reader as a cataloger. The one way it is run.
pub(crate) struct GradleCataloger;

impl crate::scan_fs::catalog::Cataloger for GradleCataloger {
    fn tags(&self) -> &'static [crate::scan_fs::catalog::Tag] {
        use crate::scan_fs::catalog::Tag::{Ecosystem, Evidence, Tier};
        &[Ecosystem("maven"), Tier("design"), Tier("source"), Evidence("lockfile"), Evidence("manifest")]
    }

    fn id(&self) -> crate::scan_fs::catalog::CatalogerId {
        crate::scan_fs::walk_registry::ReaderId::GRADLE
    }

    fn covers(&self) -> &'static [&'static str] {
        &["maven"]
    }

    fn registration(
        &self,
        _ctx: &crate::scan_fs::catalog::CatalogContext<'_>,
    ) -> anyhow::Result<crate::scan_fs::walk_registry::ReaderRegistration> {
        registration()
    }

    fn finalize(
        &self,
        ctx: &crate::scan_fs::catalog::CatalogContext<'_>,
        registration: &crate::scan_fs::walk_registry::ReaderRegistration,
    ) -> Result<crate::scan_fs::catalog::CatalogOutput, crate::scan_fs::catalog::CatalogError> {
        let (entries, summary, unnamed) =
            finalize(extract_paths(registration), ctx.root, ctx.exclude_set, ctx.gradle, ctx.offline);
        // Spec 1978: coordinates whose group or artifact is an unresolved
        // variable, for C341. Spec 1981: and declarations not read at all.
        let unread = unnamed
            .iter()
            .filter(|d| d.reason == super::identity_records::UnnamedReason::GradleNotationUnread)
            .count();
        if unread > 0 {
            tracing::info!(
                target: "waybill::gradle",
                "gradle: {unread} dependency declaration(s) not read statically; --gradle-resolve runs Gradle to resolve them"
            );
        }
        let output = crate::scan_fs::catalog::CatalogOutput::from_entries(entries)
            .with_fact(&super::identity_records::UNNAMED_DECLARATIONS, unnamed);
        Ok(match summary {
            Some(summary) => output.with_fact(&SCAN_SUMMARY, summary),
            None => output,
        })
    }
}

/// Build the `ReaderRegistration`. Uses `on_dir` (not `on_file`) since
/// the sibling-lookup pattern needs one dispatch per directory, not per
/// file. Empty pattern set is fine — on_dir fires unconditionally on
/// every descent per the m664 dispatch design.
fn registration() -> anyhow::Result<ReaderRegistration> {
    // Empty GlobSet: on_dir fires unconditionally; on_file is None so
    // no file dispatches occur.
    let patterns = crate::scan_fs::walk_registry::globset_from_patterns(&[])?;
    Ok(ReaderRegistration {
        reader_id: ReaderId::GRADLE,
        state: Some(Arc::new(Mutex::new(GradleDiscoveredPaths::default()))),
        patterns,
        on_file: None,
        on_dir: Some(on_gradle_dir),
        descend_into: None,
    })
}

fn extract_paths(registration: &ReaderRegistration) -> GradleDiscoveredPaths {
    let Some(state_arc) = registration.state.as_ref() else {
        return GradleDiscoveredPaths::default();
    };
    let Some(mutex) = state_arc.downcast_ref::<Mutex<GradleDiscoveredPaths>>() else {
        return GradleDiscoveredPaths::default();
    };
    let mut guard = match mutex.lock() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    };
    std::mem::take(&mut *guard)
}


/// The reader's options (spec 1690). Filled where the `CatalogContext` is
/// built; this module names none of the variables they travel in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GradleOptions {
    /// `--gradle-resolve`: run the wrapper for transitive dependencies.
    pub resolve: bool,
    /// `--gradle-resolve-buildscript`.
    pub resolve_buildscript: bool,
    /// `--gradle-daemon`: do not pass `--no-daemon`.
    pub daemon: bool,
    /// `--gradle-timeout-secs`.
    pub timeout_secs: u64,
    /// `--gradle-extra-configurations`.
    pub extra_configurations: Vec<String>,
    /// `--gradle-host-cache` (spec 1987, #2120): read the host's Gradle cache.
    pub host_cache: bool,
}

impl GradleOptions {
    /// Everything off, the default timeout.
    pub const OFF: GradleOptions = GradleOptions {
        resolve: false,
        resolve_buildscript: false,
        daemon: false,
        timeout_secs: 300,
        extra_configurations: Vec::new(),
        host_cache: false,
    };
}

/// [`GradleOptions::OFF`] with a `'static` address, for a context that
/// borrows its options: a test's, and the resolved phase's (spec 1700).
pub static OPTIONS_OFF: GradleOptions = GradleOptions::OFF;

impl Default for GradleOptions {
    fn default() -> Self {
        Self::OFF
    }
}

/// Post-walker entry — takes discovered project dirs and runs the
/// m235 ladder + m106 lockfile pass per dir. Mutates `diagnostics`
/// with the aggregated summary.
fn finalize(
    paths: GradleDiscoveredPaths,
    rootfs: &Path,
    _exclude_set: &super::exclude_path::ExclusionSet,
    options: &GradleOptions,
    offline: bool,
) -> (
    Vec<PackageDbEntry>,
    Option<ladder::GradleScanSummary>,
    Vec<super::identity_records::UnnamedDeclaration>,
) {
    let mut unnamed: Vec<super::identity_records::UnnamedDeclaration> = Vec::new();
    // Spec 1690: the summary is returned (and becomes a document fact),
    // not written into shared diagnostics.
    let mut scan_summary: Option<ladder::GradleScanSummary> = None;
    // Milestone 235: read the ladder config from env vars set by
    // `GradleCliFlags::export_env`. Absent/zero means opt-out and the
    // ladder returns an empty `LockfileOnly` graph, preserving the
    // pre-m235 behavior when the operator didn't pass `--gradle-resolve`.
    let ladder_config = ladder::GradleLadderConfig {
        gradle_resolve: options.resolve,
        gradle_resolve_buildscript: options.resolve_buildscript,
        gradle_daemon: options.daemon,
        gradle_timeout_secs: options.timeout_secs,
        gradle_extra_configurations: options.extra_configurations.clone(),
        gradle_host_cache: options.host_cache,
        offline,
        scan_root: rootfs.to_path_buf(),
    };

    // Defensive sort — the shared walker's on_dir dispatch fires in
    // descent order which is already lex-sorted per contract, but the
    // legacy read()'s safe_walk output would also be sorted. Ensure
    // matching output between the two entry points.
    let mut project_dirs = paths.project_dirs;
    project_dirs.sort();
    let mut out = Vec::new();
    // Milestone 235 US4: per-scan record of every Gradle project touched
    // and which ladder tier won for it. Aggregated at the end into a
    // `GradleScanSummary` on `ScanDiagnostics` — the m235 US4 emitters
    // read the aggregate and emit `waybill:gradle-resolution-tier` at
    // document scope.
    //
    // Also drives the FR-014 per-scan INFO log summary — the pairs
    // below (project-dir → tier) are formatted into the one-line
    // summary at the end of the walker.
    let mut per_project_pairs: Vec<(std::path::PathBuf, tier::GradleResolutionTier)> = Vec::new();
    // m235 US4 (C147): accumulate every tier-attempt failure across all
    // Gradle projects encountered. Pure `OperatorOptOut` is filtered out
    // — that's the default no-flag path, not something to surface. The
    // set is deduplicated + sorted (BTreeSet gives free ordering via the
    // `Ord` derive on both enums) and joined at the end.
    let mut all_fallbacks: std::collections::BTreeSet<(
        tier::GradleResolutionTier,
        tier::GradleFallbackReason,
    )> = std::collections::BTreeSet::new();

    // Spec 1983 (#2089): one component per project the static tier reads,
    // with its directory, and its declarations by package URL.
    let mut projects: Vec<(std::path::PathBuf, crate::scan_fs::package_db::PackageDbEntry)> = Vec::new();
    // Spec 1987 (#2120): C146 is emitted whenever a Gradle project was found.
    // Before, every such project recorded a cache fallback on a host with no
    // cache (`cache:missing-tool`), and that is what fired the summary.
    let mut saw_gradle_project = false;
    for project_dir in &project_dirs {
        // m235 ladder pass — runs for every project directory that
        // looks like a Gradle project. Also detects whether m106 later
        // matches a lockfile in this project so we know whether to
        // report the tier as `LockfileOnly` vs no-tier.
        let is_gradle_project = ["build.gradle", "build.gradle.kts",
                                  "settings.gradle", "settings.gradle.kts"]
            .iter()
            .any(|name| project_dir.join(name).is_file());

        // Track the tier that ACTUALLY contributed components for this
        // project (the "effective tier"). If the ladder produced
        // output, its tier wins. Otherwise m106 lockfile output (if
        // any) is what shows up in the SBOM, so the tier is
        // `LockfileOnly`. If neither contributed, we don't record a
        // tier for this project at all — no annotation drift toward
        // `mixed` from settings-only roots or empty build.gradle
        // stubs.
        let mut effective_tier: Option<tier::GradleResolutionTier> = None;
        saw_gradle_project |= is_gradle_project;
        if is_gradle_project {
            let mut graph = ladder::resolve(project_dir, &ladder_config);
            unnamed.append(&mut graph.unnamed);
            if !graph.components.is_empty() {
                effective_tier = Some(graph.tier);
            }
            for (t, r) in &graph.fallback_history {
                if !matches!(r, tier::GradleFallbackReason::OperatorOptOut) {
                    all_fallbacks.insert((*t, *r));
                }
            }
            // C148 per-component tier annotation: tag every ladder
            // component with the tier that produced it. Complementary
            // to C146 doc-scope (the aggregate) — this gives per-
            // component audit trail in both homogeneous and mixed
            // scans without any emit-time conditional.
            // Spec 1987 (research R2): the cache augments the static tier's
            // graph, so a `Cache` graph's declarations are still static.
            // Components the cache added carry their own tier.
            let static_ran = matches!(graph.tier, tier::GradleResolutionTier::Static | tier::GradleResolutionTier::Cache);
            let base_tier = if static_ran { tier::GradleResolutionTier::Static } else { graph.tier };
            let tier_str = base_tier.as_annotation_str();
            let declared = |e: &crate::scan_fs::package_db::PackageDbEntry| !e.extra_annotations.contains_key("waybill:gradle-subproject-tier");
            if static_ran && project_dir.join("build.gradle").is_file() {
                // By package URL, which resolves exactly (spec 1530): two
                // projects can declare one artifact at different versions
                // (opfab's `spring-boot-starter-test`, `@4.2.0` and
                // versionless), and `group:artifact` named only one of them.
                // Spec 1987: its declarations only, not what the cache added.
                let depends: Vec<String> = graph.components.iter().filter(|e| declared(e)).map(|e| e.purl.as_str().to_string()).collect();
                let coords = static_parser::project_coords(project_dir, rootfs);
                if let Some(component) = static_parser::project_component(project_dir, &coords, depends) {
                    projects.push((project_dir.clone(), component));
                }
            }
            for mut entry in graph.components {
                entry
                    .extra_annotations
                    .entry("waybill:gradle-subproject-tier".to_string())
                    .or_insert_with(|| serde_json::Value::String(tier_str.to_string()));
                out.push(entry);
            }
        }

        // m106 lockfile pass — unchanged behaviorally, plus the same
        // C148 per-component tag using the `LockfileOnly` tier so
        // lockfile-only components carry the same audit trail.
        let mut saw_lockfile = false;
        for filename in ["gradle.lockfile", "buildscript-gradle.lockfile"] {
            let path = project_dir.join(filename);
            if !path.is_file() {
                continue;
            }
            for mut entry in lockfile::read_gradle_lockfile(&path) {
                entry.extra_annotations.insert(
                    "waybill:gradle-subproject-tier".to_string(),
                    serde_json::Value::String(
                        tier::GradleResolutionTier::LockfileOnly
                            .as_annotation_str()
                            .to_string(),
                    ),
                );
                out.push(entry);
            }
            saw_lockfile = true;
        }

        // Fold lockfile contribution into the tier record if the
        // ladder didn't contribute.
        if effective_tier.is_none() && saw_lockfile {
            effective_tier = Some(tier::GradleResolutionTier::LockfileOnly);
        }

        if let Some(t) = effective_tier {
            per_project_pairs.push((project_dir.to_path_buf(), t));
        }
    }

    // Spec 1983 (#2089, FR-002, FR-003): a project depends on each subproject
    // it includes (`a:b` hangs off `a`) and on each `project(':x')` it
    // declares, by package URL, which resolves exactly whatever the two
    // components' types (spec 1530). Only where both have a component.
    let key = |d: &std::path::Path| d.canonicalize().unwrap_or_else(|_| d.to_path_buf());
    let purl_by_dir: std::collections::HashMap<std::path::PathBuf, String> =
        projects.iter().map(|(d, c)| (key(d), c.purl.as_str().to_string())).collect();
    let mut extra: Vec<(std::path::PathBuf, String)> = Vec::new();
    for (dir, _) in &projects {
        // `include 'a:b'` also includes `a`, implicitly: each prefix of the
        // path hangs off the nearest one before it that has a component (a
        // project with no `build.gradle`, solr's `solr:modules`, has none),
        // the first off this project.
        for path in static_parser::included_project_paths(dir) {
            let mut at = dir.clone();
            let mut owner = key(dir);
            for segment in path.split(':').filter(|s| !s.is_empty()) {
                at = at.join(segment);
                if let Some(child_purl) = purl_by_dir.get(&key(&at)) {
                    extra.push((owner.clone(), child_purl.clone()));
                    owner = key(&at);
                }
            }
        }
        let root = variables::root_project(dir, rootfs).unwrap_or_else(|| dir.clone());
        for path in static_parser::project_references(dir) {
            if let Some(target) = purl_by_dir.get(&key(&root.join(path.replace(':', "/")))) {
                extra.push((key(dir), target.clone()));
            }
        }
    }
    for (dir, mut component) in projects {
        let k = key(&dir);
        for (from, to) in &extra {
            if *from == k && !component.depends.contains(to) {
                component.depends.push(to.clone());
            }
        }
        out.push(component);
    }

    // Compute the aggregate summary for the doc-scope annotation.
    // Fire the summary whenever we either produced components OR
    // recorded a real fallback attempt — the fallback set alone is
    // enough to warrant emission so the operator can see the failed
    // attempt even when nothing landed downstream.
    if !per_project_pairs.is_empty() || !all_fallbacks.is_empty() || saw_gradle_project {
        let (first_tier, all_same) = if per_project_pairs.is_empty() {
            // No tier contributed components; the honest default is
            // `lockfile-only` (the pre-ladder baseline). C147 will
            // still carry the diagnostic explaining why the ladder
            // itself didn't land.
            (tier::GradleResolutionTier::LockfileOnly, true)
        } else {
            let ft = per_project_pairs[0].1;
            let same = per_project_pairs.iter().all(|(_, t)| *t == ft);
            (ft, same)
        };
        let fallback_summary = if all_fallbacks.is_empty() {
            None
        } else {
            Some(
                all_fallbacks
                    .iter()
                    .map(|(t, r)| {
                        format!("{}:{}", t.as_annotation_str(), r.as_annotation_str())
                    })
                    .collect::<Vec<_>>()
                    .join(","),
            )
        };
        scan_summary = Some(ladder::GradleScanSummary {
            subprojects: Vec::new(), // per-subproject detail is a follow-on
            aggregate_tier: first_tier,
            aggregate_mixed: !all_same,
            fallback_summary,
        });

        // FR-014: emit a single INFO-level summary line naming which
        // tier fired for each project this scan touched. Format is
        // designed to be greppable (`gradle-resolver:` prefix + a
        // simple `,`-separated list of `<project-dir>=<tier>` pairs).
        // Project dirs are made scan-root-relative for readability
        // when possible; absolute paths otherwise.
        let items: Vec<String> = per_project_pairs
            .iter()
            .map(|(dir, tier_val)| {
                let display = dir
                    .strip_prefix(rootfs)
                    .map(|p| {
                        if p.as_os_str().is_empty() {
                            std::path::PathBuf::from(".")
                        } else {
                            p.to_path_buf()
                        }
                    })
                    .unwrap_or_else(|_| dir.clone());
                format!("{}={}", display.display(), tier_val.as_annotation_str())
            })
            .collect();
        if !items.is_empty() {
            tracing::info!(
                target: "waybill::gradle",
                "gradle-resolver: {}",
                items.join(", "),
            );
        }
    }

    (out, scan_summary, unnamed)
}

