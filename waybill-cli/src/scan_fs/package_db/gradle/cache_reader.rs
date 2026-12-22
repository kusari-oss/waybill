//! Milestone 235 US2 — Gradle cache reader.
//!
//! When the operator has NOT enabled the US1 subprocess resolver
//! (or when it declined / failed), this reader walks
//! `${GRADLE_USER_HOME:-~/.gradle}/caches/modules-2/files-2.1/` for
//! cached POM files and reconstructs the resolved transitive graph
//! by BFS'ing from the project's directly-declared coordinates.
//!
//! Runs entirely offline; no JDK needed. Requires only that Gradle
//! has resolved the project at least once locally (so the artifact
//! bytes + POMs are cached).
//!
//! Spec: `specs/235-gradle-transitive-ladder/spec.md` FR-004.
//! Contract: `specs/235-gradle-transitive-ladder/contracts/gradle-cache-reader.md`.
//! Research: R4 cache layout + POM parsing.
//!
//! ## Cache layout
//!
//! Gradle 6.x-9.x stores resolved artifact files at
//! `<gradle_user_home>/caches/modules-2/files-2.1/<group>/<artifact>/<version>/<sha>/<artifact>-<version>.pom`.
//! The `metadata-2.<N>/` sibling dir holds Gradle's internal binary
//! descriptors; MVP intentionally reads only the POM files (which
//! Gradle downloads verbatim from the source repository — same
//! bytes as the Maven Central copy).
//!
//! ## Deferred (Phase 4b follow-on)
//!
//! - `.module` Gradle Module Metadata parsing (JSON; carries
//!   variant-aware info the POM lacks for KMP / Android AAR variants).
//! - Strict miss threshold (currently we walk best-effort; a large
//!   fraction of missing seeds should degrade to the next tier).
//!
//! ## Landed follow-on
//!
//! - C149 `waybill:cache-freshness = fresh|stale` per-component
//!   annotation on cache-tier components (see `cache_freshness` below).

#![allow(dead_code)]

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use super::ladder::GradleResolvedGraph;
use super::tier::GradleResolutionTier;
use crate::scan_fs::package_db::PackageDbEntry;
use waybill_common::types::purl::{encode_purl_segment, Purl};

/// Resolved Maven coordinate `<group>:<artifact>:<version>`.
///
/// Simpler cousin of `DirectCoord` from `static_parser.rs`; both types
/// exist for MVP simplicity — future refactor may unify. Since spec 1987 a
/// seed comes from a static-tier component's package URL (`seed_of`).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(super) struct MavenCoord {
    pub group: String,
    pub artifact: String,
    pub version: String,
}

/// Cache-reader failure modes.
#[derive(Debug)]
pub enum GradleCacheError {
    /// Spec 1987 (#2120): the operator did not pass `--gradle-host-cache`.
    NotRequested,
    /// Neither `$GRADLE_USER_HOME/caches/modules-2/files-2.1` nor
    /// `~/.gradle/caches/modules-2/files-2.1` exists.
    CacheAbsent,
}

/// Discover the Gradle files cache root.
///
/// Spec 1987 (FR-001): nothing is read unless `requested`
/// (`--gradle-host-cache`, through the catalog context as spec 1690 has
/// every gradle option); otherwise `Err(NotRequested)`, whatever the
/// locations below hold. A default scan reads nothing outside its tree, so
/// one commit gives one document on every host.
///
/// Preference order:
/// 1. `WAYBILL_TEST_GRADLE_CACHE` env var (test-only override of the
///    location, not of the gate; the
///    value points at a directory that mirrors the `files-2.1/`
///    layout — no `<gradle_user_home>/caches/modules-2/` prefix
///    required). Simplifies fixture setup.
/// 2. `$GRADLE_USER_HOME/caches/modules-2/files-2.1/`
/// 3. `~/.gradle/caches/modules-2/files-2.1/`
///
/// Returns the first existing directory, or `Err(CacheAbsent)`.
pub(super) fn discover_cache(requested: bool) -> Result<PathBuf, GradleCacheError> {
    if !requested {
        return Err(GradleCacheError::NotRequested);
    }
    if let Ok(test_override) = std::env::var("WAYBILL_TEST_GRADLE_CACHE") {
        let p = PathBuf::from(test_override);
        if p.is_dir() {
            return Ok(p);
        }
        return Err(GradleCacheError::CacheAbsent);
    }
    let candidates: Vec<PathBuf> = std::env::var_os("GRADLE_USER_HOME")
        .map(|home| PathBuf::from(home).join("caches").join("modules-2").join("files-2.1"))
        .into_iter()
        .chain(std::env::var_os("HOME").map(|home| {
            PathBuf::from(home)
                .join(".gradle")
                .join("caches")
                .join("modules-2")
                .join("files-2.1")
        }))
        .collect();
    for cand in candidates {
        if cand.is_dir() {
            return Ok(cand);
        }
    }
    Err(GradleCacheError::CacheAbsent)
}

/// Find a POM file for a specific coord in the cache.
///
/// Layout: `<cache_root>/<group>/<artifact>/<version>/<sha>/<artifact>-<version>.pom`.
/// The `<sha>` layer is Gradle's per-file hash — we walk whatever
/// subdirs exist under the version dir and pick the first `.pom` file
/// matching `<artifact>-<version>.pom` (or any `.pom` if no exact
/// match, defensive against filename variations).
pub(super) fn resolve_pom_path(
    cache_root: &Path,
    coord: &MavenCoord,
) -> Option<PathBuf> {
    let version_dir = cache_root
        .join(&coord.group)
        .join(&coord.artifact)
        .join(&coord.version);
    if !version_dir.is_dir() {
        return None;
    }
    let expected = format!("{}-{}.pom", coord.artifact, coord.version);
    // Walk one directory level (the <sha> layer) looking for the POM.
    let entries = std::fs::read_dir(&version_dir).ok()?;
    let mut fallback: Option<PathBuf> = None;
    for entry in entries.flatten() {
        let sha_dir = entry.path();
        if !sha_dir.is_dir() {
            continue;
        }
        let inner = std::fs::read_dir(&sha_dir).ok()?;
        for file_entry in inner.flatten() {
            let path = file_entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("pom") {
                continue;
            }
            let file_name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("");
            if file_name == expected {
                return Some(path);
            }
            if fallback.is_none() {
                fallback = Some(path);
            }
        }
    }
    fallback
}

/// Parse a POM file's `<dependencies>/<dependency>` blocks into
/// resolved `MavenCoord` list.
///
/// Skips test / provided / system scopes (runtime + compile deps
/// only). Skips deps with unresolved `${…}` version placeholders
/// (they'd need parent-POM traversal which is out of scope for
/// MVP — those coords silently drop, and the walker records a
/// warn).
pub(super) fn parse_pom_deps(pom_path: &Path) -> Vec<MavenCoord> {
    use quick_xml::events::Event;
    let Ok(bytes) = std::fs::read(pom_path) else {
        return Vec::new();
    };
    let mut reader = quick_xml::Reader::from_reader(bytes.as_slice());
    reader.trim_text(true);

    let mut out: Vec<MavenCoord> = Vec::new();
    let mut stack: Vec<String> = Vec::new();
    let mut current_text = String::new();

    // In-progress dependency fields.
    let mut dep_g: Option<String> = None;
    let mut dep_a: Option<String> = None;
    let mut dep_v: Option<String> = None;
    let mut dep_scope: Option<String> = None;

    let mut buf = Vec::new();
    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => {
                let name = String::from_utf8_lossy(e.name().as_ref()).to_string();
                stack.push(name);
                current_text.clear();
            }
            Ok(Event::End(_)) => {
                let popped = stack.pop().unwrap_or_default();
                let parent = stack.last().cloned().unwrap_or_default();
                let grand = stack.iter().rev().nth(1).cloned().unwrap_or_default();

                // project/dependencies/dependency/{groupId,artifactId,version,scope}
                if parent == "dependency" {
                    match popped.as_str() {
                        "groupId" => dep_g = Some(current_text.clone()),
                        "artifactId" => dep_a = Some(current_text.clone()),
                        "version" => dep_v = Some(current_text.clone()),
                        "scope" => dep_scope = Some(current_text.clone()),
                        _ => {}
                    }
                }

                // End of <dependency> — commit the accumulated fields
                // if they represent an includable dep.
                if popped == "dependency" && parent == "dependencies" && grand == "project" {
                    let g = dep_g.take().unwrap_or_default();
                    let a = dep_a.take().unwrap_or_default();
                    let v = dep_v.take().unwrap_or_default();
                    let scope = dep_scope.take().unwrap_or_else(|| "compile".to_string());
                    if !g.is_empty()
                        && !a.is_empty()
                        && !v.is_empty()
                        && !v.contains("${")
                        && matches!(scope.as_str(), "compile" | "runtime" | "")
                    {
                        out.push(MavenCoord { group: g, artifact: a, version: v });
                    }
                }
            }
            Ok(Event::Text(t)) => {
                let text = String::from_utf8_lossy(t.as_ref()).to_string();
                current_text.push_str(&text);
            }
            Ok(Event::Eof) => break,
            Err(_) => break,
            _ => {}
        }
        buf.clear();
    }
    out
}

/// Walk transitives BFS-style from the seed coord set.
///
/// For each coord popped from the frontier, resolve its POM in the
/// cache, parse its dependencies, and enqueue newly-seen coords.
/// Cycle detection via `HashSet<MavenCoord>`.
pub(super) fn walk_transitives(
    cache_root: &Path,
    seeds: &[MavenCoord],
) -> (Vec<MavenCoord>, Vec<(MavenCoord, MavenCoord)>) {
    let mut resolved: Vec<MavenCoord> = Vec::new();
    let mut edges: Vec<(MavenCoord, MavenCoord)> = Vec::new();
    let mut seen: HashSet<MavenCoord> = HashSet::new();
    let mut frontier: Vec<MavenCoord> = seeds.to_vec();

    while let Some(coord) = frontier.pop() {
        if !seen.insert(coord.clone()) {
            continue;
        }
        resolved.push(coord.clone());
        let Some(pom_path) = resolve_pom_path(cache_root, &coord) else {
            // Missing from cache — record the coord but no edges.
            continue;
        };
        let deps = parse_pom_deps(&pom_path);
        for dep in deps {
            edges.push((coord.clone(), dep.clone()));
            if !seen.contains(&dep) {
                frontier.push(dep);
            }
        }
    }
    (resolved, edges)
}

/// Build a `PackageDbEntry` from a resolved Maven coord.
///
/// Field set matches the m106 lockfile reader + m235 US1 subprocess
/// entry construction. `depends` is populated by the caller with the
/// child coordinates' `group:artifact` names so the scan_fs pipeline
/// at `mod.rs:868` synthesizes the SBOM Relationship edges.
/// C149 wire enum. Per-component cache freshness signal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum CacheFreshness {
    /// Newest resolved cache entry is newer than the project's
    /// build.gradle(.kts) — cache reflects the currently-declared deps.
    Fresh,
    /// build.gradle(.kts) is newer than the newest resolved cache
    /// entry (or the mtimes couldn't be read). The cache MAY have
    /// missed newer deps the operator added; downstream tools should
    /// treat cache-tier components as potentially incomplete.
    Stale,
}

impl CacheFreshness {
    pub(super) fn as_annotation_str(&self) -> &'static str {
        match self {
            Self::Fresh => "fresh",
            Self::Stale => "stale",
        }
    }
}

/// Compare the newest resolved cache-entry mtime vs the project's
/// build.gradle(.kts) mtime. Returns `Fresh` iff at least one cache
/// entry is strictly newer than the newest build script. Missing
/// mtimes on either side → `Stale` (conservative default: prefer
/// false-flagging over silently claiming cache freshness).
pub(super) fn cache_freshness(
    cache_root: &Path,
    project_dir: &Path,
    coords: &[MavenCoord],
) -> CacheFreshness {
    use std::time::SystemTime;

    let build_script_mtime = {
        let mut newest: Option<SystemTime> = None;
        for name in ["build.gradle", "build.gradle.kts"] {
            let path = project_dir.join(name);
            if let Ok(meta) = std::fs::metadata(&path) {
                if let Ok(mtime) = meta.modified() {
                    newest = Some(newest.map_or(mtime, |cur| cur.max(mtime)));
                }
            }
        }
        newest
    };
    let Some(build_mtime) = build_script_mtime else {
        return CacheFreshness::Stale;
    };

    // For each coord, look up its .pom in the cache and take that
    // file's mtime; track the newest across all resolved coords.
    let newest_cache_mtime: Option<SystemTime> = coords
        .iter()
        .filter_map(|c| resolve_pom_path(cache_root, c))
        .filter_map(|p| std::fs::metadata(&p).ok())
        .filter_map(|m| m.modified().ok())
        .max();
    let Some(cache_mtime) = newest_cache_mtime else {
        return CacheFreshness::Stale;
    };

    if cache_mtime > build_mtime {
        CacheFreshness::Fresh
    } else {
        CacheFreshness::Stale
    }
}

fn build_entry(
    coord: &MavenCoord,
    source_path: &str,
    depends: Vec<String>,
) -> Option<PackageDbEntry> {
    let purl = Purl::new(&format!(
        "pkg:maven/{}/{}@{}",
        encode_purl_segment(&coord.group),
        encode_purl_segment(&coord.artifact),
        encode_purl_segment(&coord.version),
    ))
    .ok()?;
    Some(PackageDbEntry {
        extra_source_paths: Vec::new(),
        depends_ecosystem: None,
        build_inclusion: None,
        purl,
        // Spec 1968 (#2007): the artifact, as the pom and `gradle.lockfile`
        // readers and the package URL name it. `group:artifact` kept a
        // package found by Gradle and a pom from ever merging. Dependency
        // names stay `group:artifact`; they resolve through the edge
        // index's `<namespace>:<name>` key.
        name: coord.artifact.clone(),
        version: coord.version.clone(),
        arch: None,
        source_path: source_path.to_string(),
        depends,
        maintainer: None,
        licenses: Vec::new(),
        // Runtime scope by default — POM parser only extracts
        // compile/runtime deps for MVP.
        lifecycle_scope: Some(waybill_common::resolution::LifecycleScope::Runtime),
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
        // "source" tier — same as m106 lockfile + m235 subprocess.
        sbom_tier: Some(waybill_common::types::vocab::SbomTier::Source),
        shade_relocation: None,
        extra_annotations: std::collections::BTreeMap::new(),
        binary_role: None,
    })
}

/// The package URL of a coordinate, as the cache tier names it.
fn coord_purl(coord: &MavenCoord) -> Option<Purl> {
    Purl::new(&format!(
        "pkg:maven/{}/{}@{}",
        encode_purl_segment(&coord.group),
        encode_purl_segment(&coord.artifact),
        encode_purl_segment(&coord.version),
    ))
    .ok()
}

/// The coordinate of a component the static tier emitted, when its version is
/// exact (spec 1984: a range or a placeholder names no cached POM).
fn seed_of(entry: &PackageDbEntry) -> Option<MavenCoord> {
    if entry.purl.ecosystem() != "maven" {
        return None;
    }
    let version = entry.purl.version()?;
    let exact = crate::scan_fs::package_db::version_requirement::exact(
        crate::scan_fs::package_db::version_requirement::Grammar::Maven,
        version,
    )?;
    let group = entry.purl.namespace()?.to_string();
    (exact == version).then(|| MavenCoord { group, artifact: entry.purl.name().to_string(), version: exact })
}

/// Spec 1987 (research R3): the C345 element of a cached POM, its path
/// relative to the cache root, joined with `/` on every platform.
fn cache_record(cache_root: &Path, pom: &Path) -> Option<crate::scan_fs::package_db::ManagementRecord> {
    let rel = pom.strip_prefix(cache_root).ok()?;
    let from: Vec<String> = rel.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
    Some(("gradle-cache".to_string(), from.join("/"), "dependencies"))
}

/// Spec 1987 (#2120, research R2): with `--gradle-host-cache`, the cache adds
/// to the static tier's graph and removes nothing from it.
///
/// Seeds are the static components with an exact version. A seed whose POM is
/// cached takes that POM's dependencies as edges, by package URL; it keeps its
/// tier, scope and version. Each coordinate the walk reaches that no static
/// component is becomes a component, `source_type` `transitive`, tagged with
/// the cache tier. Every component whose dependency list came from a cached POM
/// carries a C345 `gradle-cache` element naming it.
///
/// Returns whether any seed's POM was cached; `false` leaves the graph as it
/// was.
pub(super) fn augment(graph: &mut GradleResolvedGraph, cache_root: &Path, project_dir: &Path) -> bool {
    use std::collections::HashMap;

    let seeds: Vec<MavenCoord> = graph.components.iter().filter_map(seed_of).collect();
    if !seeds.iter().any(|s| resolve_pom_path(cache_root, s).is_some()) {
        return false;
    }
    let (resolved, edge_pairs) = walk_transitives(cache_root, &seeds);
    let freshness = cache_freshness(cache_root, project_dir, &resolved);
    // Spec 1983 (#1843): the build file, inside the tree.
    let source_path = super::declaring_build_file(project_dir).to_string_lossy().to_string();

    let mut depends_of: HashMap<MavenCoord, Vec<String>> = HashMap::new();
    for (src, dst) in &edge_pairs {
        if let Some(p) = coord_purl(dst) {
            let list = depends_of.entry(src.clone()).or_default();
            if !list.contains(&p.as_str().to_string()) {
                list.push(p.as_str().to_string());
            }
        }
    }
    let annotate = |entry: &mut PackageDbEntry, coord: &MavenCoord| {
        entry.extra_annotations.insert(
            "waybill:cache-freshness".to_string(),
            serde_json::Value::String(freshness.as_annotation_str().to_string()),
        );
        match resolve_pom_path(cache_root, coord) {
            Some(pom) => crate::scan_fs::package_db::add_management_records(
                &mut entry.extra_annotations,
                cache_record(cache_root, &pom),
            ),
            // Spec 1986 (research R2): no cached POM, no dependency list.
            None => crate::scan_fs::package_db::DependenciesUnread::List.mark(&mut entry.extra_annotations),
        }
    };

    let index: HashMap<MavenCoord, usize> =
        graph.components.iter().enumerate().filter_map(|(i, e)| seed_of(e).map(|c| (c, i))).collect();
    for coord in &resolved {
        let depends = depends_of.remove(coord).unwrap_or_default();
        if let Some(&i) = index.get(coord) {
            // A declaration: the cache adds edges only when it holds the POM.
            if resolve_pom_path(cache_root, coord).is_none() {
                continue;
            }
            let entry = &mut graph.components[i];
            for d in depends {
                if !entry.depends.contains(&d) {
                    entry.depends.push(d);
                }
            }
            annotate(entry, coord);
            continue;
        }
        if let Some(mut entry) = build_entry(coord, &source_path, depends) {
            entry.source_type = Some("transitive".to_string());
            entry.extra_annotations.insert(
                "waybill:gradle-subproject-tier".to_string(),
                serde_json::Value::String(GradleResolutionTier::Cache.as_annotation_str().to_string()),
            );
            annotate(&mut entry, coord);
            graph.components.push(entry);
        }
    }
    graph.tier = GradleResolutionTier::Cache;
    true
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::TempDir;

    fn static_graph(coords: &[(&str, &str, &str)]) -> GradleResolvedGraph {
        let components = coords
            .iter()
            .map(|(g, a, v)| {
                let purl = if v.is_empty() { format!("pkg:maven/{g}/{a}") } else { format!("pkg:maven/{g}/{a}@{v}") };
                let mut e = build_entry(&MavenCoord { group: g.to_string(), artifact: a.to_string(), version: v.to_string() }, "build.gradle", Vec::new()).unwrap();
                e.purl = Purl::new(&purl).unwrap();
                e.sbom_tier = Some(waybill_common::types::vocab::SbomTier::Design);
                e
            })
            .collect();
        GradleResolvedGraph { components, edges: Vec::new(), tier: GradleResolutionTier::Static, fallback_history: Vec::new(), unnamed: Vec::new() }
    }

    fn purl_list(g: &GradleResolvedGraph) -> Vec<String> {
        g.components.iter().map(|e| e.purl.as_str().to_string()).collect()
    }

    /// Spec 1987 (research R2): a cached seed keeps its tier and gains edges
    /// and a record; the walk's new coordinate is added, transitive, with its
    /// own record; nothing is duplicated or removed.
    #[test]
    fn s1987_augment_adds_to_the_static_graph() {
        let td = TempDir::new().unwrap();
        write_pom(td.path(), "g.x", "seed", "1.0", &[("g.x", "leaf", "2.0"), ("g.x", "other", "1.0")]);
        write_pom(td.path(), "g.x", "leaf", "2.0", &[]);
        let project = TempDir::new().unwrap();
        let mut g = static_graph(&[("g.x", "seed", "1.0"), ("g.x", "other", "1.0"), ("g.x", "nover", "")]);
        assert!(augment(&mut g, td.path(), project.path()));
        assert_eq!(g.tier, GradleResolutionTier::Cache);
        assert_eq!(
            purl_list(&g),
            ["pkg:maven/g.x/seed@1.0", "pkg:maven/g.x/other@1.0", "pkg:maven/g.x/nover", "pkg:maven/g.x/leaf@2.0"],
            "`other` is not duplicated, and the versionless declaration stays"
        );
        let seed = &g.components[0];
        assert_eq!(seed.sbom_tier, Some(waybill_common::types::vocab::SbomTier::Design));
        assert_eq!(seed.depends, ["pkg:maven/g.x/leaf@2.0", "pkg:maven/g.x/other@1.0"]);
        assert!(!seed.extra_annotations.contains_key("waybill:gradle-subproject-tier"));
        assert_eq!(
            seed.extra_annotations["waybill:management-source"],
            serde_json::json!([{"source": "gradle-cache", "from": "g.x/seed/1.0/dummysha/seed-1.0.pom", "decided": ["dependencies"]}])
        );
        // `other` is declared and not cached: unchanged.
        assert!(g.components[1].extra_annotations.is_empty());
        assert!(g.components[1].depends.is_empty());
        let leaf = &g.components[3];
        assert_eq!(leaf.source_type.as_deref(), Some("transitive"));
        assert_eq!(leaf.extra_annotations["waybill:gradle-subproject-tier"], "cache");
        assert_eq!(leaf.extra_annotations["waybill:management-source"][0]["from"], "g.x/leaf/2.0/dummysha/leaf-2.0.pom");
    }

    /// Spec 1987: no cached seed leaves the static graph untouched.
    #[test]
    fn s1987_augment_with_no_cached_seed_changes_nothing() {
        let td = TempDir::new().unwrap();
        write_pom(td.path(), "g.x", "unrelated", "1.0", &[]);
        let project = TempDir::new().unwrap();
        let mut g = static_graph(&[("g.x", "seed", "1.0"), ("g.x", "nover", "")]);
        let before = purl_list(&g);
        assert!(!augment(&mut g, td.path(), project.path()));
        assert_eq!(g.tier, GradleResolutionTier::Static);
        assert_eq!(purl_list(&g), before);
        assert!(g.components.iter().all(|e| e.extra_annotations.is_empty() && e.depends.is_empty()));
    }

    /// Spec 1987 (FR-001, research R1): without the gate, no location is read,
    /// the test override included; with it, the override names the cache.
    /// `discover_cache` does not see the scan mode, so this holds for every
    /// mode.
    #[test]
    fn s1987_cache_is_read_only_through_the_gate() {
        let mut env = crate::testing::EnvGuard::acquire();
        let td = TempDir::new().unwrap();
        let files = td.path().join(".gradle/caches/modules-2/files-2.1");
        std::fs::create_dir_all(&files).unwrap();
        env.set("WAYBILL_TEST_GRADLE_CACHE", files.to_str().unwrap());
        assert!(matches!(discover_cache(false), Err(GradleCacheError::NotRequested)));
        env.remove("WAYBILL_TEST_GRADLE_CACHE");
        env.set("GRADLE_USER_HOME", td.path().join(".gradle").to_str().unwrap());
        assert!(matches!(discover_cache(false), Err(GradleCacheError::NotRequested)));
        assert_eq!(discover_cache(true).unwrap(), files);
        env.remove("GRADLE_USER_HOME");
        env.set("HOME", td.path().to_str().unwrap());
        assert!(matches!(discover_cache(false), Err(GradleCacheError::NotRequested)));
        assert_eq!(discover_cache(true).unwrap(), files);
        env.set("WAYBILL_TEST_GRADLE_CACHE", files.to_str().unwrap());
        assert_eq!(discover_cache(true).unwrap(), files);
    }

    /// Spec 1968 (#2007): a Maven component is named by its artifact; its
    /// dependency names keep `group:artifact`, which the edge index resolves.
    #[test]
    fn s1968_component_named_by_artifact() {
        let coord = MavenCoord {
            group: "waybill-fixture.group".into(),
            artifact: "waybill-fixture-lib".into(),
            version: "1.0".into(),
        };
        let entry = build_entry(&coord, "build.gradle", vec!["waybill-fixture.group:waybill-fixture-dep".into()]).unwrap();
        assert_eq!(entry.name, "waybill-fixture-lib");
        assert_eq!(entry.name, entry.purl.name());
        assert_eq!(entry.depends, ["waybill-fixture.group:waybill-fixture-dep"]);
    }

    fn write_pom(cache_root: &Path, g: &str, a: &str, v: &str, deps: &[(&str, &str, &str)]) {
        let sha_dir = cache_root.join(g).join(a).join(v).join("dummysha");
        std::fs::create_dir_all(&sha_dir).unwrap();
        let mut xml = String::new();
        xml.push_str("<?xml version=\"1.0\"?>\n<project>\n<dependencies>\n");
        for (dg, da, dv) in deps {
            xml.push_str(&format!(
                "<dependency><groupId>{dg}</groupId><artifactId>{da}</artifactId><version>{dv}</version></dependency>\n"
            ));
        }
        xml.push_str("</dependencies>\n</project>\n");
        let pom_path = sha_dir.join(format!("{a}-{v}.pom"));
        let mut f = std::fs::File::create(&pom_path).unwrap();
        f.write_all(xml.as_bytes()).unwrap();
    }

    #[test]
    fn resolve_pom_path_finds_pom() {
        let td = TempDir::new().unwrap();
        write_pom(td.path(), "com.example", "root", "1.0.0", &[]);
        let coord = MavenCoord {
            group: "com.example".to_string(),
            artifact: "root".to_string(),
            version: "1.0.0".to_string(),
        };
        let path = resolve_pom_path(td.path(), &coord);
        assert!(path.is_some());
        assert!(path.unwrap().to_string_lossy().ends_with("root-1.0.0.pom"));
    }

    #[test]
    fn parse_pom_deps_extracts_dependencies() {
        let td = TempDir::new().unwrap();
        write_pom(
            td.path(),
            "com.example",
            "root",
            "1.0.0",
            &[("com.example", "leaf", "2.0.0")],
        );
        let coord = MavenCoord {
            group: "com.example".to_string(),
            artifact: "root".to_string(),
            version: "1.0.0".to_string(),
        };
        let path = resolve_pom_path(td.path(), &coord).unwrap();
        let deps = parse_pom_deps(&path);
        assert_eq!(deps.len(), 1);
        assert_eq!(deps[0].artifact, "leaf");
        assert_eq!(deps[0].version, "2.0.0");
    }

    #[test]
    // walker-audit: false-positive — #[test] function name shares the walk_ prefix of the unit under test
    fn walk_transitives_bfs_two_levels() {
        let td = TempDir::new().unwrap();
        write_pom(
            td.path(),
            "com.example",
            "root",
            "1.0.0",
            &[("com.example", "leaf", "2.0.0")],
        );
        write_pom(td.path(), "com.example", "leaf", "2.0.0", &[]);
        let seeds = vec![MavenCoord {
            group: "com.example".to_string(),
            artifact: "root".to_string(),
            version: "1.0.0".to_string(),
        }];
        let (coords, edges) = walk_transitives(td.path(), &seeds);
        assert_eq!(coords.len(), 2);
        assert_eq!(edges.len(), 1);
        assert_eq!(edges[0].0.artifact, "root");
        assert_eq!(edges[0].1.artifact, "leaf");
    }

    #[test]
    // walker-audit: false-positive — #[test] function name shares the walk_ prefix of the unit under test
    fn walk_transitives_cycle_detection() {
        // A → B → A cycle — walker must terminate.
        let td = TempDir::new().unwrap();
        write_pom(
            td.path(),
            "com.example",
            "a",
            "1.0.0",
            &[("com.example", "b", "1.0.0")],
        );
        write_pom(
            td.path(),
            "com.example",
            "b",
            "1.0.0",
            &[("com.example", "a", "1.0.0")],
        );
        let seeds = vec![MavenCoord {
            group: "com.example".to_string(),
            artifact: "a".to_string(),
            version: "1.0.0".to_string(),
        }];
        let (coords, _edges) = walk_transitives(td.path(), &seeds);
        assert_eq!(coords.len(), 2);
    }
}
