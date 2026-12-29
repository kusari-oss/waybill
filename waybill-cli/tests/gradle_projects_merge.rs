//! Spec 1983: a Gradle declaration is a dependency of the project that
//! declares it, scoped by its configuration and cited by a path inside the
//! tree; and a merged component's annotations agree with what was merged
//! (#2089, #1843, #2092, #2064, #2098).
//!
//! Each tree is under `tests/fixtures/gradle_projects_merge/`, with synthetic
//! `waybill-fixture-*` names. Scans are offline with an empty `HOME`.
#![allow(clippy::unwrap_used)]

use crate::common;

use std::collections::{BTreeSet, HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

struct Scan {
    cdx: Value,
    spdx2: Value,
    spdx3: Value,
    log: String,
}

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/gradle_projects_merge").join(name)
}

fn scan_at(root: &Path, extra: &[&str]) -> Scan {
    scan_with(root, extra, &[])
}

fn scan_with(root: &Path, extra: &[&str], env: &[(&str, &Path)]) -> Scan {
    let out = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let cdx = out.path().join("o.cdx.json");
    let spdx2 = out.path().join("o.spdx.json");
    let spdx3 = out.path().join("o.spdx3.json");
    let o = Command::new(common::bin())
        .env("HOME", home.path())
        .env("WAYBILL_DEPS_DEV_NO_CACHE", "1")
        .env("WAYBILL_FIXED_TIMESTAMP", "2026-01-01T00:00:00Z")
        .env("NO_COLOR", "1")
        .envs(env.iter().map(|(k, v)| (*k, *v)))
        .args(["--offline", "sbom", "scan", "--path"])
        .arg(root)
        .args(["--no-deep-hash", "--format", "cyclonedx-json,spdx-2.3-json,spdx-3-json"])
        .args(extra)
        .arg("--output")
        .arg(format!("cyclonedx-json={}", cdx.display()))
        .arg("--output")
        .arg(format!("spdx-2.3-json={}", spdx2.display()))
        .arg("--output")
        .arg(format!("spdx-3-json={}", spdx3.display()))
        .output()
        .unwrap();
    let log = String::from_utf8_lossy(&o.stderr).into_owned();
    assert!(o.status.success(), "scan of {} failed: {log}", root.display());
    let read = |p: &Path| -> Value { serde_json::from_slice(&std::fs::read(p).unwrap()).unwrap() };
    Scan { cdx: read(&cdx), spdx2: read(&spdx2), spdx3: read(&spdx3), log }
}

fn scan(name: &str) -> Scan {
    scan_at(&fixture(name), &[])
}

/// Every component, nested ones and the document's subject included.
fn components(cdx: &Value) -> Vec<&Value> {
    fn walk<'a>(cs: &'a Value, out: &mut Vec<&'a Value>) {
        for c in cs.as_array().into_iter().flatten() {
            out.push(c);
            walk(&c["components"], out);
        }
    }
    let mut out = vec![&cdx["metadata"]["component"]];
    walk(&cdx["components"], &mut out);
    out
}

fn by_purl<'a>(cdx: &'a Value, purl: &str) -> &'a Value {
    let found: Vec<&Value> = components(cdx).into_iter().filter(|c| c["purl"] == purl).collect();
    assert_eq!(found.len(), 1, "{purl}: {} components", found.len());
    found[0]
}

fn one<'a>(cdx: &'a Value, name: &str) -> &'a Value {
    let found: Vec<&Value> = components(cdx).into_iter().filter(|c| c["name"] == name).collect();
    let purls: Vec<&Value> = found.iter().map(|c| &c["purl"]).collect();
    assert_eq!(found.len(), 1, "{name}: {purls:?}");
    found[0]
}

fn prop<'a>(c: &'a Value, key: &str) -> Option<&'a str> {
    c["properties"].as_array()?.iter().find(|p| p["name"] == key)?["value"].as_str()
}

fn doc_prop<'a>(cdx: &'a Value, key: &str) -> Option<&'a str> {
    prop(&cdx["metadata"], key)
}

fn files(c: &Value) -> Vec<String> {
    prop(c, "waybill:source-files").map(|v| serde_json::from_str(v).unwrap()).unwrap_or_default()
}

/// bom-ref → purl, for every component.
fn purl_of(cdx: &Value) -> HashMap<String, String> {
    components(cdx)
        .into_iter()
        .filter_map(|c| Some((c["bom-ref"].as_str()?.to_string(), c["purl"].as_str()?.to_string())))
        .collect()
}

/// The purls `from` has an edge to.
fn edges_from(cdx: &Value, from: &str) -> BTreeSet<String> {
    let purls = purl_of(cdx);
    let from_ref = by_purl(cdx, from)["bom-ref"].clone();
    cdx["dependencies"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|d| d["ref"] == from_ref)
        .flat_map(|d| d["dependsOn"].as_array().into_iter().flatten())
        .filter_map(|r| r.as_str().map(|r| purls.get(r).cloned().unwrap_or_else(|| r.to_string())))
        .collect()
}

/// Purls with at least one incoming edge.
fn with_incoming(cdx: &Value) -> BTreeSet<String> {
    let purls = purl_of(cdx);
    cdx["dependencies"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|d| d["dependsOn"].as_array().into_iter().flatten())
        .filter_map(|r| r.as_str().and_then(|r| purls.get(r).cloned()))
        .collect()
}

/// Purls reachable from the document's subject.
fn reachable(cdx: &Value) -> BTreeSet<String> {
    let purls = purl_of(cdx);
    let mut out_edges: HashMap<String, Vec<String>> = HashMap::new();
    for d in cdx["dependencies"].as_array().into_iter().flatten() {
        let deps = d["dependsOn"].as_array().into_iter().flatten().filter_map(|r| r.as_str().map(str::to_string));
        out_edges.entry(d["ref"].as_str().unwrap().to_string()).or_default().extend(deps);
    }
    let mut seen = BTreeSet::new();
    let mut queue: VecDeque<String> = cdx["metadata"]["component"]["bom-ref"].as_str().map(str::to_string).into_iter().collect();
    while let Some(r) = queue.pop_front() {
        if let Some(p) = purls.get(&r) {
            if !seen.insert(p.clone()) {
                continue;
            }
        }
        queue.extend(out_edges.get(&r).cloned().unwrap_or_default());
    }
    seen
}

fn maven_purls(cdx: &Value) -> Vec<String> {
    components(cdx).into_iter().filter_map(|c| c["purl"].as_str()).filter(|p| p.starts_with("pkg:maven/")).map(str::to_string).collect()
}

fn unnamed(cdx: &Value) -> Vec<Value> {
    doc_prop(cdx, "waybill:unnamed-declarations").map(|v| serde_json::from_str(v).unwrap()).unwrap_or_default()
}

/// `(relationshipType, the other side's SPDXID)` for every SPDX 2.3
/// relationship naming the package called `name`.
fn spdx2_relationships(spdx2: &Value, name: &str) -> Vec<String> {
    let ids: BTreeSet<&str> = spdx2["packages"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|p| p["name"] == name)
        .filter_map(|p| p["SPDXID"].as_str())
        .collect();
    spdx2["relationships"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|r| r["spdxElementId"].as_str().is_some_and(|s| ids.contains(s)) || r["relatedSpdxElement"].as_str().is_some_and(|s| ids.contains(s)))
        .filter_map(|r| r["relationshipType"].as_str().map(str::to_string))
        .collect()
}

/// The scopes of the SPDX 3 `LifecycleScopedRelationship`s whose targets
/// include the package called `name`.
fn spdx3_scopes_into(spdx3: &Value, name: &str) -> Vec<String> {
    let graph: Vec<&Value> = spdx3["@graph"].as_array().into_iter().flatten().collect();
    let ids: BTreeSet<&str> = graph.iter().filter(|e| e["name"] == name).filter_map(|e| e["spdxId"].as_str()).collect();
    graph
        .iter()
        .filter(|e| e["type"] == "LifecycleScopedRelationship")
        .filter(|e| e["to"].as_array().into_iter().flatten().any(|t| t.as_str().is_some_and(|t| ids.contains(t))))
        .filter_map(|e| e["scope"].as_str().map(str::to_string))
        .collect()
}

/// The same package URLs in CycloneDX, SPDX 2.3 and SPDX 3.
fn same_identities_in_all_formats(s: &Scan) {
    let cdx: BTreeSet<String> = components(&s.cdx).into_iter().filter_map(|c| c["purl"].as_str().map(str::to_string)).collect();
    let spdx2: BTreeSet<String> = s.spdx2["packages"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|p| p["externalRefs"].as_array().into_iter().flatten())
        .filter(|r| r["referenceType"] == "purl")
        .filter_map(|r| r["referenceLocator"].as_str().map(str::to_string))
        .collect();
    let spdx3: BTreeSet<String> = s.spdx3["@graph"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|e| e["software_packageUrl"].as_str().map(str::to_string))
        .collect();
    assert_eq!(cdx, spdx2, "CycloneDX against SPDX 2.3");
    assert_eq!(cdx, spdx3, "CycloneDX against SPDX 3");
}

const G: &str = "pkg:maven/org.waybill.fixture";

fn m(artifact: &str, version: &str) -> String {
    format!("{G}/{artifact}@{version}")
}

// ---------------------------------------------------------------------
// Foundational (#1843): a declaration cites its build file.
// ---------------------------------------------------------------------

fn foundation_a_declaration_cites_its_build_file(s: &Scan) {
    assert_eq!(files(one(&s.cdx, "waybill-fixture-rootdep")), ["build.gradle"]);
    for name in ["waybill-fixture-impl", "waybill-fixture-testdep", "waybill-fixture-compileonly"] {
        assert_eq!(files(one(&s.cdx, name)), ["svc/build.gradle"], "{name}");
    }
    let root = fixture("edges").canonicalize().unwrap();
    let root = root.to_string_lossy();
    let root_bare = root.trim_start_matches('/');
    for c in components(&s.cdx) {
        for f in files(c) {
            assert!(!f.starts_with('/') && !f.contains(root_bare), "{}: source file {f}", c["purl"]);
        }
        for o in c["evidence"]["occurrences"].as_array().into_iter().flatten() {
            let loc = o["location"].as_str().unwrap_or_default();
            assert!(!loc.starts_with('/') && !loc.contains(root_bare), "{}: occurrence {loc}", c["purl"]);
            if let Some(ctx) = o["additionalContext"].as_str() {
                let v: Value = serde_json::from_str(ctx).unwrap();
                assert_ne!(v["sha256"], "", "{}: an occurrence at {loc} with an empty hash", c["purl"]);
            }
        }
    }
}

// ---------------------------------------------------------------------
// US1 (#2089): a Gradle declaration hangs off the project that declares it.
// ---------------------------------------------------------------------

const ROOT: &str = "pkg:generic/waybill-fixture-root";
const SVC: &str = "pkg:generic/svc";

fn us1_projects_are_components_and_declarations_hang_off_them(s: &Scan) {
    for (purl, dir, build) in [(ROOT, ".", "build.gradle"), (SVC, "svc", "svc/build.gradle")] {
        let p = by_purl(&s.cdx, purl);
        // No role: a project is no candidate for the subject (subject.md).
        assert_eq!(prop(p, "waybill:component-role"), None, "{purl}");
        let f = files(p);
        for want in [dir, build] {
            assert!(f.iter().any(|x| x == want), "{purl} cites {f:?}, not {want}");
        }
    }
    assert_eq!(edges_from(&s.cdx, ROOT), BTreeSet::from([m("waybill-fixture-rootdep", "1.0.0"), SVC.to_string()]));
    assert_eq!(
        edges_from(&s.cdx, SVC),
        BTreeSet::from([
            m("waybill-fixture-impl", "1.0.0"),
            m("waybill-fixture-testdep", "2.0.0"),
            m("waybill-fixture-compileonly", "3.0.0"),
        ])
    );
    let incoming = with_incoming(&s.cdx);
    for p in maven_purls(&s.cdx) {
        assert!(incoming.contains(&p), "{p} has no incoming edge");
    }
    // FR-002: each edge carries its declaration's scope.
    assert!(spdx2_relationships(&s.spdx2, "waybill-fixture-testdep").iter().any(|r| r == "TEST_DEPENDENCY_OF"));
    assert!(spdx3_scopes_into(&s.spdx3, "waybill-fixture-testdep").iter().any(|r| r == "test"));
    // The subject is unchanged, the directory's placeholder, and the root
    // project hangs off it.
    assert_eq!(s.cdx["metadata"]["component"]["purl"], "pkg:generic/edges@0.0.0");
    let subject = s.cdx["metadata"]["component"]["purl"].as_str().unwrap().to_string();
    assert_eq!(edges_from(&s.cdx, &subject), BTreeSet::from([ROOT.to_string()]));
    same_identities_in_all_formats(s);
}

#[test]
fn us1_under_an_npm_subject_no_gradle_component_is_an_unexplained_orphan() {
    let s = scan("edges-npm");
    assert_eq!(s.cdx["metadata"]["component"]["purl"], "pkg:npm/waybill-fixture-web@1.0.0");
    assert_eq!(edges_from(&s.cdx, ROOT), BTreeSet::from([m("waybill-fixture-rootdep", "1.0.0"), SVC.to_string()]));
    // A3: the projects carry `foreign-build-system`. A declaration below them
    // is explained as the classifier defines it (`already_explained`,
    // `generate/orphan_reason.rs`): an orphan reason, or C151 on a design-tier
    // component, as on main.
    let reached = reachable(&s.cdx);
    for p in [ROOT, SVC] {
        assert!(!reached.contains(p), "precondition: {p} is reachable");
        assert_eq!(prop(by_purl(&s.cdx, p), "waybill:orphan-reason"), Some("foreign-build-system"), "{p}");
    }
    for p in maven_purls(&s.cdx) {
        let c = by_purl(&s.cdx, &p);
        let explained = prop(c, "waybill:orphan-reason").is_some()
            || (prop(c, "waybill:unresolved-reason").is_some() && prop(c, "waybill:sbom-tier") == Some("design"));
        assert!(reached.contains(&p) || explained, "{p} is an unexplained orphan");
    }
}

#[test]
fn us1_a_project_with_coordinates_is_a_maven_component() {
    let s = scan("coords");
    let root = m("waybill-fixture-root", "1.0.0");
    let svc = m("svc", "2.0.0");
    by_purl(&s.cdx, &root);
    by_purl(&s.cdx, &svc);
    assert!(edges_from(&s.cdx, &root).contains(&svc));
}

#[test]
fn us1_a_nested_subproject_hangs_off_its_parent() {
    let s = scan("nested");
    assert_eq!(edges_from(&s.cdx, ROOT), BTreeSet::from(["pkg:generic/a".to_string()]));
    assert_eq!(edges_from(&s.cdx, "pkg:generic/a"), BTreeSet::from(["pkg:generic/b".to_string()]));
    assert_eq!(edges_from(&s.cdx, "pkg:generic/b"), BTreeSet::from([m("waybill-fixture-deep", "1.0.0")]));
}

/// `include 'a:b', 'm:c'`: Gradle includes `a` and `m` implicitly, so the root
/// depends on `a`, and `a` on `a:b` (solr names only `solr:api` and the
/// like, never `solr`). An npm project is the subject, so no subject rule
/// links the Gradle projects: only their own edges do.
#[test]
fn us1_an_implicitly_included_parent_hangs_off_the_root() {
    let s = scan("implicit-parent");
    assert_eq!(s.cdx["metadata"]["component"]["purl"], "pkg:npm/waybill-fixture-web@1.0.0", "precondition");
    // `m` has no build file and no component, so `m:c` hangs off the root.
    assert_eq!(edges_from(&s.cdx, ROOT), BTreeSet::from(["pkg:generic/a".to_string(), "pkg:generic/c".to_string()]));
    assert_eq!(edges_from(&s.cdx, "pkg:generic/a"), BTreeSet::from(["pkg:generic/b".to_string()]));
}

/// Two projects declare one artifact, one at a version and one without:
/// each depends on the component its own declaration gives (opfab's
/// `spring-boot-starter-test`, where every edge went to the versionless one).
#[test]
fn us1_each_project_depends_on_its_own_declaration() {
    let s = scan("same-artifact");
    let versionless = format!("{G}/waybill-fixture-two");
    assert_eq!(edges_from(&s.cdx, "pkg:generic/a"), BTreeSet::from([m("waybill-fixture-two", "1.0.0")]));
    assert_eq!(edges_from(&s.cdx, "pkg:generic/b"), BTreeSet::from([versionless]));
}

#[test]
fn us1_a_project_dependency_is_an_edge_between_projects() {
    let s = scan("project-dep");
    assert!(edges_from(&s.cdx, SVC).contains("pkg:generic/core"), "{:?}", edges_from(&s.cdx, SVC));
}

/// A Kotlin DSL subproject has no Gradle project component, so the root
/// names no edge to it (none would resolve). Its declaration, `applib`, is
/// reached from the subject, as on main (T006 (g), subject.md).
#[test]
fn us1_no_edge_to_a_subproject_without_a_component() {
    let s = scan("mixed-dsl");
    let to = edges_from(&s.cdx, ROOT);
    assert!(!to.iter().any(|p| p.contains("/app")), "{to:?}");
    assert!(to.contains(&m("waybill-fixture-rootdep", "1.0.0")));
    let reached = reachable(&s.cdx);
    for p in maven_purls(&s.cdx) {
        assert!(reached.contains(&p), "{p} is unreachable");
    }
}

/// A `gradle.lockfile` pin the build file does not declare (a transitive
/// one) is reached from the subject, as on main: no project edge reaches it.
#[test]
fn us1_an_undeclared_lock_pin_stays_reachable() {
    let s = scan("lock-transitive");
    assert!(edges_from(&s.cdx, "pkg:generic/jvmapp").contains(&m("waybill-fixture-lib", "1.2.3")));
    let reached = reachable(&s.cdx);
    for p in maven_purls(&s.cdx) {
        assert!(reached.contains(&p), "{p} is unreachable");
    }
}

// ---------------------------------------------------------------------
// US2 (#2064, #2098): a merged component's annotations say what the merge says.
// ---------------------------------------------------------------------

#[test]
fn us2_a_lock_pinned_declaration_has_no_unresolved_reason() {
    let s = scan("lock");
    let lib = one(&s.cdx, "waybill-fixture-lib");
    assert_eq!(prop(lib, "waybill:sbom-tier"), Some("source"));
    assert_eq!(prop(lib, "waybill:unresolved-reason"), None, "{lib}");
}

#[test]
fn us2_a_runtime_merge_has_no_optional_derivation() {
    let s = scan("dedup");
    let shared = one(&s.cdx, "waybill-fixture-shared");
    assert!(shared["scope"].is_null(), "{shared}");
    assert_eq!(prop(shared, "waybill:lifecycle-scope"), None);
    assert_eq!(prop(shared, "waybill:optional-derivation"), None, "{shared}");
    assert_eq!(prop(shared, "waybill:unresolved-reason"), None, "{shared}");
}

#[test]
fn us2_maven_optional_outranks_gradle_test() {
    let s = scan("maven-optional-gradle-test");
    let shared = one(&s.cdx, "waybill-fixture-shared");
    assert_eq!(prop(shared, "waybill:lifecycle-scope"), Some("optional"), "{shared}");
    assert_eq!(prop(shared, "waybill:optional-derivation"), Some("maven-optional-element"));
}

// ---------------------------------------------------------------------
// US3 (#1843): a Gradle document holds no host path.
// ---------------------------------------------------------------------

fn copy_tree(from: &Path, to: &Path) {
    for entry in walkdir_files(from) {
        let rel = entry.strip_prefix(from).unwrap();
        let dest = to.join(rel);
        std::fs::create_dir_all(dest.parent().unwrap()).unwrap();
        std::fs::copy(&entry, dest).unwrap();
    }
}

fn walkdir_files(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for e in std::fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        if p.is_dir() {
            out.extend(walkdir_files(&p));
        } else {
            out.push(p);
        }
    }
    out
}

/// What differs between two scans of one tree by design: the serial number,
/// and the document's name and namespace (they carry the directory's name,
/// the same here). Timestamps are fixed by `WAYBILL_FIXED_TIMESTAMP`.
fn masked(mut v: Value) -> Value {
    v["serialNumber"] = Value::Null;
    v["documentNamespace"] = Value::Null;
    v["name"] = Value::Null;
    v
}

#[test]
fn us3_two_scans_from_different_directories_are_identical() {
    let a = tempfile::tempdir().unwrap();
    let b = tempfile::tempdir().unwrap();
    let (ra, rb) = (a.path().join("edges"), b.path().join("edges"));
    copy_tree(&fixture("edges"), &ra);
    copy_tree(&fixture("edges"), &rb);
    let (sa, sb) = (scan_at(&ra, &[]), scan_at(&rb, &[]));
    for (doc, dir) in [(&sa, &ra), (&sb, &rb)] {
        let bare = dir.canonicalize().unwrap().to_string_lossy().trim_start_matches('/').to_string();
        for (format, text) in [("CycloneDX", doc.cdx.to_string()), ("SPDX 2.3", doc.spdx2.to_string()), ("SPDX 3", doc.spdx3.to_string())] {
            assert!(!text.contains(&bare), "{format} holds the scan root's path");
        }
    }
    // The workspace rows name directories inside the tree.
    assert_eq!(doc_prop(&sa.cdx, "waybill:workspaces-detected"), Some(r#"[".","svc"]"#));
    assert_eq!(prop(one(&sa.cdx, "waybill-fixture-impl"), "waybill:workspace-member"), Some(r#"["svc"]"#));
    assert_eq!(masked(sa.cdx), masked(sb.cdx), "CycloneDX differs between two directories");
    assert_eq!(masked(sa.spdx2), masked(sb.spdx2), "SPDX 2.3 differs between two directories");
    assert_eq!(masked(sa.spdx3), masked(sb.spdx3), "SPDX 3 differs between two directories");
}

/// #1843 in the cache tier (m235 US2), which read the project directory
/// too: its components cite the build file, inside the tree.
#[test]
fn us3_the_cache_tier_cites_the_build_file() {
    let warm = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/golden_inputs/gradle/no_wrapper_warm_cache");
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("warm");
    std::fs::create_dir_all(&root).unwrap();
    std::fs::copy(warm.join("build.gradle"), root.join("build.gradle")).unwrap();
    // Spec 1987 (#2120): the override names the cache; the flag opens it.
    let s = scan_with(&root, &["--gradle-host-cache"], &[("WAYBILL_TEST_GRADLE_CACHE", &warm.join("gradle-cache"))]);
    let cached: Vec<&Value> = components(&s.cdx)
        .into_iter()
        .filter(|c| prop(c, "waybill:gradle-subproject-tier") == Some("cache"))
        .collect();
    assert!(!cached.is_empty(), "precondition: the cache tier ran");
    let bare = root.canonicalize().unwrap().to_string_lossy().trim_start_matches('/').to_string();
    for c in cached {
        assert_eq!(files(c), ["build.gradle"], "{}", c["purl"]);
    }
    for (format, text) in [("CycloneDX", s.cdx.to_string()), ("SPDX 2.3", s.spdx2.to_string()), ("SPDX 3", s.spdx3.to_string())] {
        assert!(!text.contains(&bare), "{format} holds the scan root's path");
    }
}

// ---------------------------------------------------------------------
// US4: a configuration's scope is what Gradle gives it.
// ---------------------------------------------------------------------

fn us4_compile_only_is_optional(s: &Scan) {
    let c = one(&s.cdx, "waybill-fixture-compileonly");
    assert_eq!(c["scope"], "excluded");
    assert_eq!(prop(c, "waybill:lifecycle-scope"), Some("optional"));
    assert_eq!(prop(c, "waybill:optional-derivation"), Some("gradle-compile-only"));
    assert_eq!(prop(one(&s.cdx, "waybill-fixture-testdep"), "waybill:lifecycle-scope"), Some("test"));
}

#[test]
fn the_kts_shapes_scan_passes_every_check() {
    let s = scan_at(&fixture("kts-shapes"), &["--include-declared-deps"]);
    crate::common::checks::run(
        &s,
        &[
            ("us4_kotlin_compile_only_is_optional", us4_kotlin_compile_only_is_optional),
            ("us5_kotlin_shapes_read_ignored_and_recorded", us5_kotlin_shapes_read_ignored_and_recorded),
        ],
    );
}

/// FR-005 holds for the Kotlin DSL reader too.
fn us4_kotlin_compile_only_is_optional(s: &Scan) {
    let c = one(&s.cdx, "waybill-fixture-co");
    assert_eq!(c["scope"], "excluded", "{c}");
    assert_eq!(prop(c, "waybill:lifecycle-scope"), Some("optional"));
    assert_eq!(prop(c, "waybill:optional-derivation"), Some("gradle-compile-only"));
}

#[test]
fn us4_compile_only_and_implementation_is_runtime() {
    let s = scan("compile-and-impl");
    let c = one(&s.cdx, "waybill-fixture-both");
    assert!(c["scope"].is_null(), "{c}");
    assert_eq!(prop(c, "waybill:optional-derivation"), None);
}

// ---------------------------------------------------------------------
// US5 (#2092): a Kotlin DSL declaration the reader cannot read is recorded.
// ---------------------------------------------------------------------

#[test]
fn us5_an_unreadable_kotlin_declaration_is_recorded_and_counted() {
    let s = scan_at(&fixture("kts"), &["--include-declared-deps"]);
    let u = unnamed(&s.cdx);
    assert_eq!(u.len(), 1, "{u:?}");
    assert_eq!(u[0]["reason"], "gradle-notation-unread");
    assert!(doc_prop(&s.cdx, "waybill:graph-completeness-reason").is_some_and(|r| r.contains("declarations-unread: 1 gradle")));
    assert!(s.log.contains("--gradle-resolve"), "the log does not name --gradle-resolve");
}

fn us5_kotlin_shapes_read_ignored_and_recorded(s: &Scan) {
    one(&s.cdx, "waybill-fixture-literal");
    one(&s.cdx, "waybill-fixture-alias");
    let u = unnamed(&s.cdx);
    let declarations: BTreeSet<String> = u.iter().filter_map(|r| r["declaration"].as_str().map(str::to_string)).collect();
    assert_eq!(u.len(), 2, "{u:?}");
    assert!(declarations.iter().any(|d| d.contains("kotlin(\"stdlib\")")), "{declarations:?}");
    assert!(declarations.iter().any(|d| d.contains("+ v")), "{declarations:?}");
    assert!(!declarations.iter().any(|d| d.contains("project(") || d.contains("platform(")), "{declarations:?}");
}

#[test]
fn us5_the_groovy_control_is_unchanged() {
    let s = scan_at(&fixture("groovy-control"), &["--include-declared-deps"]);
    let u = unnamed(&s.cdx);
    assert_eq!(u.len(), 1, "{u:?}");
    assert_eq!(u[0]["reason"], "gradle-notation-unread");
}

/// Spec 2022: the checks above, each formerly its own test running `scan("edges")`,
/// run against one scan; a failure names every check that failed.
#[test]
fn the_shared_scan_passes_every_check() {
    let scan = scan("edges");
    crate::common::checks::run(
        &scan,
        &[
            ("foundation_a_declaration_cites_its_build_file", foundation_a_declaration_cites_its_build_file),
            ("us1_projects_are_components_and_declarations_hang_off_them", us1_projects_are_components_and_declarations_hang_off_them),
            ("us4_compile_only_is_optional", us4_compile_only_is_optional),
        ],
    );
}
