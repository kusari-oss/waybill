//! Spec 1982: a Maven dependency's version and scope are what the effective
//! POM gives it, and only the project's own `<dependencies>` are its
//! dependencies (#2087, #2095, #2088).
//!
//! Each tree is under `tests/fixtures/maven_effective_pom/`, in the issues'
//! shapes with synthetic `waybill-fixture-*` names. Scans are offline with an
//! empty `HOME`, so no local repository is read.
#![allow(clippy::unwrap_used)]

use crate::common;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

struct Scan {
    cdx: Value,
    spdx2: Value,
    spdx3: Value,
}

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/maven_effective_pom").join(name)
}

fn scan(name: &str) -> Scan {
    let root = fixture(name);
    let out = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let cdx = out.path().join("o.cdx.json");
    let spdx2 = out.path().join("o.spdx.json");
    let spdx3 = out.path().join("o.spdx3.json");
    let o = Command::new(common::bin())
        .env("HOME", home.path())
        .env("WAYBILL_DEPS_DEV_NO_CACHE", "1")
        .env("NO_COLOR", "1")
        .args(["--offline", "sbom", "scan", "--path"])
        .arg(&root)
        .args(["--no-deep-hash", "--format", "cyclonedx-json,spdx-2.3-json,spdx-3-json"])
        .arg("--output")
        .arg(format!("cyclonedx-json={}", cdx.display()))
        .arg("--output")
        .arg(format!("spdx-2.3-json={}", spdx2.display()))
        .arg("--output")
        .arg(format!("spdx-3-json={}", spdx3.display()))
        .output()
        .unwrap();
    assert!(o.status.success(), "scan of {name} failed: {}", String::from_utf8_lossy(&o.stderr));
    let read = |p: &Path| -> Value { serde_json::from_slice(&std::fs::read(p).unwrap()).unwrap() };
    Scan { cdx: read(&cdx), spdx2: read(&spdx2), spdx3: read(&spdx3) }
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

fn named<'a>(cdx: &'a Value, name: &str) -> Vec<&'a Value> {
    components(cdx).into_iter().filter(|c| c["name"] == name).collect()
}

/// The one component called `name`.
fn one<'a>(cdx: &'a Value, name: &str) -> &'a Value {
    let found = named(cdx, name);
    let purls: Vec<&Value> = found.iter().map(|c| &c["purl"]).collect();
    assert_eq!(found.len(), 1, "{name}: {purls:?}");
    found[0]
}

fn prop<'a>(c: &'a Value, key: &str) -> Option<&'a str> {
    c["properties"].as_array()?.iter().find(|p| p["name"] == key)?["value"].as_str()
}

fn files(c: &Value) -> Vec<String> {
    prop(c, "waybill:source-files").map(|v| serde_json::from_str(v).unwrap()).unwrap_or_default()
}

/// The purls `from` has an edge to.
fn edges_from(cdx: &Value, from: &str) -> Vec<String> {
    let purl_of = |r: &str| {
        components(cdx)
            .into_iter()
            .find(|c| c["bom-ref"] == r)
            .and_then(|c| c["purl"].as_str())
            .unwrap_or(r)
            .to_string()
    };
    let from_ref = components(cdx).into_iter().find(|c| c["purl"] == from).unwrap()["bom-ref"].clone();
    cdx["dependencies"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|d| d["ref"] == from_ref)
        .flat_map(|d| d["dependsOn"].as_array().into_iter().flatten())
        .filter_map(|r| r.as_str().map(purl_of))
        .collect()
}

fn no_unknown(cdx: &Value) {
    let unknown: Vec<&Value> =
        components(cdx).into_iter().filter(|c| c["purl"].as_str().is_some_and(|p| p.ends_with("@unknown"))).collect();
    assert!(unknown.is_empty(), "@unknown components: {unknown:?}");
}

/// Maven purls in each format; CycloneDX's include the document's subject.
fn maven_purls(s: &Scan) -> [BTreeSet<String>; 3] {
    let maven = |p: &String| p.starts_with("pkg:maven/");
    let cdx = components(&s.cdx).into_iter().filter_map(|c| c["purl"].as_str().map(str::to_string)).filter(maven).collect();
    let spdx2 = s.spdx2["packages"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|p| p["externalRefs"].as_array().into_iter().flatten())
        .filter(|r| r["referenceType"] == "purl")
        .filter_map(|r| r["referenceLocator"].as_str().map(str::to_string))
        .filter(maven)
        .collect();
    let spdx3 = s.spdx3["@graph"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|e| e["software_packageUrl"].as_str().map(str::to_string))
        .filter(maven)
        .collect();
    [cdx, spdx2, spdx3]
}

fn same_identities_in_all_formats(s: &Scan) {
    let [cdx, spdx2, spdx3] = maven_purls(s);
    assert_eq!(spdx2, cdx, "SPDX 2.3 against CycloneDX");
    assert_eq!(spdx3, cdx, "SPDX 3 against CycloneDX");
}

/// A waybill annotation's values on the SPDX 2.3 package called `name`.
fn spdx2_annotation(spdx2: &Value, name: &str, field: &str) -> Vec<String> {
    spdx2["packages"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|p| p["name"] == name)
        .flat_map(|p| p["annotations"].as_array().into_iter().flatten())
        .filter_map(|a| serde_json::from_str::<Value>(a["comment"].as_str()?).ok())
        .filter(|v| v["field"] == field)
        .filter_map(|v| v["value"].as_str().map(str::to_string))
        .collect()
}

/// A waybill annotation's values on the SPDX 3 package called `name`.
fn spdx3_annotation(spdx3: &Value, name: &str, field: &str) -> Vec<String> {
    let graph: Vec<&Value> = spdx3["@graph"].as_array().into_iter().flatten().collect();
    let ids: BTreeSet<&str> = graph.iter().filter(|e| e["name"] == name).filter_map(|e| e["spdxId"].as_str()).collect();
    graph
        .iter()
        .filter(|e| e["type"] == "Annotation" && e["subject"].as_str().is_some_and(|s| ids.contains(s)))
        .filter_map(|e| serde_json::from_str::<Value>(e["statement"].as_str()?).ok())
        .filter(|v| v["field"] == field)
        .filter_map(|v| v["value"].as_str().map(str::to_string))
        .collect()
}

const CORE: &str = "pkg:maven/org.waybill.fixture/waybill-fixture-core@7.6.0-SNAPSHOT";

// ---------------------------------------------------------------------
// US1 (#2087): a managed version is found through every in-tree parent.
// ---------------------------------------------------------------------

/// `mid` omits its `<groupId>`, so before spec 1982 it could not be found as
/// the leaf's parent, and the root's managed version never reached the leaf.
#[test]
fn us1_a_version_managed_two_parents_up_resolves() {
    let s = scan("chain");
    let core = one(&s.cdx, "waybill-fixture-core");
    assert_eq!(core["purl"], CORE);
    let f = files(core);
    for want in ["waybill-fixture-core", "waybill-fixture-mid/waybill-fixture-leaf/pom.xml"] {
        assert!(f.iter().any(|x| x == want), "core cites {f:?}, not {want}");
    }
    no_unknown(&s.cdx);
    same_identities_in_all_formats(&s);
}

#[test]
fn us1_four_levels_resolve() {
    let s = scan("chain4");
    assert_eq!(one(&s.cdx, "waybill-fixture-core")["purl"], CORE);
    no_unknown(&s.cdx);
}

#[test]
fn us1_a_chain_that_leaves_the_tree_names_the_missing_parent() {
    let s = scan("chain-external");
    assert_eq!(one(&s.cdx, "waybill-fixture-core")["purl"], CORE, "the in-tree part of the chain still resolves");
    let unmanaged = one(&s.cdx, "waybill-fixture-unmanaged");
    // Spec 1984 (FR-012): no version is no version (it was `@unknown`).
    assert_eq!(unmanaged["purl"], "pkg:maven/org.waybill.fixture.ext/waybill-fixture-unmanaged");
    assert_eq!(prop(unmanaged, "waybill:sbom-tier"), Some("design"));
    // Spec 1985 (FR-013): the host's repository is not read by default, and
    // an offline scan does not ask deps.dev.
    assert_eq!(
        prop(unmanaged, "waybill:unresolved-reason"),
        Some(
            "no <version> in pom.xml; managed versions beyond org.waybill.fixture:waybill-fixture-external-parent:1.0 \
             are unknown (the parent POM is not in the scan root; deps.dev was not asked)"
        )
    );
}

/// The controls: `mid` declares its coordinates, or only its group.
#[test]
fn us1_controls_are_unchanged() {
    for name in ["chain-explicit", "chain-group-only"] {
        let s = scan(name);
        assert_eq!(one(&s.cdx, "waybill-fixture-core")["purl"], CORE, "{name}");
        no_unknown(&s.cdx);
    }
}

// ---------------------------------------------------------------------
// US2 (#2095): a dependency's scope is the effective POM's, whatever order
// the files are read in.
// ---------------------------------------------------------------------

fn is_test(c: &Value) -> bool {
    c["scope"] == "excluded" && prop(c, "waybill:lifecycle-scope") == Some("test")
}

fn is_runtime(c: &Value) -> bool {
    c["scope"].is_null() && prop(c, "waybill:lifecycle-scope").is_none() && prop(c, "waybill:optional-derivation").is_none()
}

#[test]
fn us2_a_managed_scope_applies_and_declarations_merge() {
    let s = scan("scope");
    let testlib = one(&s.cdx, "waybill-fixture-testlib");
    assert!(is_test(testlib), "testlib: {testlib}");
    assert_eq!(spdx2_annotation(&s.spdx2, "waybill-fixture-testlib", "waybill:lifecycle-scope"), ["test"]);
    assert_eq!(spdx3_annotation(&s.spdx3, "waybill-fixture-testlib", "waybill:lifecycle-scope"), ["test"]);

    let shared = one(&s.cdx, "waybill-fixture-shared");
    assert!(is_runtime(shared), "shared: {shared}");
    let f = files(shared);
    for want in ["waybill-fixture-a/pom.xml", "waybill-fixture-b/pom.xml"] {
        assert!(f.iter().any(|x| x == want), "shared cites {f:?}, not {want}");
    }
    assert!(spdx2_annotation(&s.spdx2, "waybill-fixture-shared", "waybill:lifecycle-scope").is_empty());
    assert!(spdx3_annotation(&s.spdx3, "waybill-fixture-shared", "waybill:lifecycle-scope").is_empty());
}

#[test]
fn us2_read_order_does_not_decide() {
    let s = scan("scope-swapped");
    let shared = one(&s.cdx, "waybill-fixture-shared");
    assert!(is_runtime(shared), "shared: {shared}");
}

#[test]
fn us2_a_managed_scope_from_two_parents_up_or_a_bom_applies() {
    for name in ["scope-chain", "scope-bom"] {
        let s = scan(name);
        let testlib = one(&s.cdx, "waybill-fixture-testlib");
        assert_eq!(testlib["purl"], "pkg:maven/org.waybill.fixture.ext/waybill-fixture-testlib@4.13.2", "{name}");
        assert!(is_test(testlib), "{name}: {testlib}");
    }
}

#[test]
fn us2_a_declared_scope_beats_a_managed_one() {
    let s = scan("scope-own");
    let testlib = one(&s.cdx, "waybill-fixture-testlib");
    assert!(is_runtime(testlib), "testlib: {testlib}");
}

#[test]
fn us2_an_optional_declaration_merged_with_a_plain_one_is_runtime() {
    let s = scan("optional-merge");
    let shared = one(&s.cdx, "waybill-fixture-shared");
    assert!(is_runtime(shared), "shared: {shared}");
    assert!(spdx2_annotation(&s.spdx2, "waybill-fixture-shared", "waybill:optional-derivation").is_empty());
}

/// A lone `<optional>true</optional>` is unchanged.
#[test]
fn us2_a_lone_optional_declaration_is_unchanged() {
    let s = scan("optional");
    let opt = one(&s.cdx, "waybill-fixture-opt");
    assert_eq!(opt["scope"], "excluded");
    assert_eq!(prop(opt, "waybill:lifecycle-scope"), Some("optional"));
    assert_eq!(prop(opt, "waybill:optional-derivation"), Some("maven-optional-element"));
}

// ---------------------------------------------------------------------
// US3 (#2088): only the project's own dependencies are its dependencies.
// ---------------------------------------------------------------------

const APP: &str = "pkg:maven/org.waybill.fixture/waybill-fixture-app@1.0.0";

#[test]
fn us3_plugin_dependencies_are_not_the_projects() {
    let s = scan("plugin");
    for gone in ["waybill-fixture-plugin-dep", "waybill-fixture-managed-plugin-dep"] {
        assert!(named(&s.cdx, gone).is_empty(), "{gone} is a component");
    }
    let [cdx, spdx2, spdx3] = maven_purls(&s);
    for set in [&cdx, &spdx2, &spdx3] {
        assert!(!set.iter().any(|p| p.contains("plugin-dep")), "{set:?}");
    }
    same_identities_in_all_formats(&s);

    let runtime = one(&s.cdx, "waybill-fixture-runtime");
    assert!(is_runtime(runtime), "runtime: {runtime}");

    let profile = one(&s.cdx, "waybill-fixture-profile-dep");
    assert_eq!(profile["scope"], "excluded");
    assert_eq!(prop(profile, "waybill:lifecycle-scope"), Some("optional"));
    assert_eq!(prop(profile, "waybill:optional-derivation"), Some("maven-profile"));
    assert_eq!(files(profile), ["pom.xml"]);
    assert_eq!(spdx2_annotation(&s.spdx2, "waybill-fixture-profile-dep", "waybill:optional-derivation"), ["maven-profile"]);
    assert_eq!(spdx3_annotation(&s.spdx3, "waybill-fixture-profile-dep", "waybill:optional-derivation"), ["maven-profile"]);

    let mut edges = edges_from(&s.cdx, APP);
    edges.sort();
    assert_eq!(
        edges,
        [
            "pkg:maven/org.waybill.fixture.ext/waybill-fixture-profile-dep@4.0.0",
            "pkg:maven/org.waybill.fixture.ext/waybill-fixture-runtime@1.0.0",
        ]
    );
}

#[test]
fn us3_a_version_managed_only_by_an_inactive_profile_is_not_applied() {
    let s = scan("profile-mgmt");
    let managed = one(&s.cdx, "waybill-fixture-managed");
    // Spec 1984 (FR-012): no version is no version (it was `@unknown`).
    assert_eq!(managed["purl"], "pkg:maven/org.waybill.fixture.ext/waybill-fixture-managed");
    assert_eq!(prop(managed, "waybill:sbom-tier"), Some("design"));
}

#[test]
fn us3_an_active_by_default_profile_is_the_projects_own() {
    let s = scan("profile-default");
    let ext = "pkg:maven/org.waybill.fixture.ext";
    assert_eq!(one(&s.cdx, "waybill-fixture-managed")["purl"], format!("{ext}/waybill-fixture-managed@3.0.0"));
    assert_eq!(
        one(&s.cdx, "waybill-fixture-propdep")["purl"],
        format!("{ext}/waybill-fixture-propdep@2.0.0"),
        "the profile's property overrides the project's"
    );
    let dep = one(&s.cdx, "waybill-fixture-profile-default-dep");
    assert_eq!(dep["purl"], format!("{ext}/waybill-fixture-profile-default-dep@4.0.0"));
    assert!(is_runtime(dep), "profile-default-dep: {dep}");
}

#[test]
fn us3_a_profile_dependency_keeps_its_own_scope_and_merges() {
    let s = scan("profile-mixed");
    let test = one(&s.cdx, "waybill-fixture-profile-test");
    assert!(is_test(test), "profile-test: {test}");
    assert_eq!(prop(test, "waybill:optional-derivation"), None);
    let also = one(&s.cdx, "waybill-fixture-also");
    assert!(is_runtime(also), "also: {also}");
}

#[test]
fn us3_a_parents_active_by_default_profile_reaches_a_child() {
    let s = scan("profile-parent");
    assert_eq!(one(&s.cdx, "waybill-fixture-ext")["purl"], "pkg:maven/org.waybill.fixture.ext/waybill-fixture-ext@5.0.0");
}

/// `<optional>` restricts transitivity, not scope: module `a` needs `shared`
/// at run time even though `b` declares it at test. The Maven merge ranks
/// optional just below runtime (decided in implementation, research R3).
/// In both read orders: `-swapped` puts the test declaration in module `a`,
/// read first, so the optional one's C122 must come with the merge.
#[test]
fn us2_an_optional_declaration_outranks_a_test_one() {
    for name in ["optional-test-merge", "optional-test-merge-swapped"] {
        let s = scan(name);
        let shared = one(&s.cdx, "waybill-fixture-shared");
        assert_eq!(shared["scope"], "excluded", "{name}");
        assert_eq!(prop(shared, "waybill:lifecycle-scope"), Some("optional"), "{name}: {shared}");
        assert_eq!(prop(shared, "waybill:optional-derivation"), Some("maven-optional-element"), "{name}");
    }
}
