//! Spec 1981: a component's identity is what its input resolves, and a
//! declaration waybill could not read is recorded, not dropped (#2070,
//! #2079, #2047, #2072, #2069).
//!
//! Each tree is under `tests/fixtures/truthful_identities_2/`, in the issues'
//! shapes with synthetic `waybill-fixture-*` names. Scans are offline with an
//! empty `HOME` and the deps.dev cache disabled.
#![allow(clippy::unwrap_used)]

use crate::common;

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

struct Scan {
    cdx: Value,
    spdx2: Value,
    spdx3: Value,
    log: String,
}

fn fixture(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/truthful_identities_2").join(rel)
}

/// Scan `root` into CycloneDX written outside it, offline, with an empty `HOME`.
fn scan(root: &Path) -> Scan {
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
        .args(["--offline", "sbom", "scan", "--path"])
        .arg(root)
        .args(["--no-deep-hash", "--format", "cyclonedx-json,spdx-2.3-json,spdx-3-json"])
        .arg("--output")
        .arg(format!("cyclonedx-json={}", cdx.display()))
        .arg("--output")
        .arg(format!("spdx-2.3-json={}", spdx2.display()))
        .arg("--output")
        .arg(format!("spdx-3-json={}", spdx3.display()))
        .output()
        .unwrap();
    let log = String::from_utf8_lossy(&o.stderr).into_owned();
    assert!(o.status.success(), "scan of {} failed ({:?}): {log}", root.display(), o.status.code());
    let read = |p: &Path| -> Value { serde_json::from_slice(&std::fs::read(p).unwrap()).unwrap() };
    Scan { cdx: read(&cdx), spdx2: read(&spdx2), spdx3: read(&spdx3), log }
}

/// Each named fixture, scanned once.
struct Fixtures(Vec<(&'static str, Scan)>);

impl Fixtures {
    fn of(&self, name: &str) -> &Scan {
        &self.0.iter().find(|(n, _)| *n == name).unwrap_or_else(|| panic!("no shared scan of {name}")).1
    }
}

/// Every component, nested ones included.
fn components(cdx: &Value) -> Vec<&Value> {
    fn walk<'a>(cs: &'a Value, out: &mut Vec<&'a Value>) {
        for c in cs.as_array().into_iter().flatten() {
            out.push(c);
            walk(&c["components"], out);
        }
    }
    let mut out = Vec::new();
    walk(&cdx["components"], &mut out);
    out
}

fn purls(cdx: &Value) -> Vec<String> {
    components(cdx).iter().filter_map(|c| c["purl"].as_str().map(str::to_string)).collect()
}

fn component<'a>(cdx: &'a Value, purl: &str) -> &'a Value {
    components(cdx)
        .into_iter()
        .find(|c| c["purl"] == purl)
        .unwrap_or_else(|| panic!("no component {purl}; have {:?}", purls(cdx)))
}

fn prop<'a>(c: &'a Value, key: &str) -> Option<&'a str> {
    c["properties"].as_array()?.iter().find(|p| p["name"] == key)?["value"].as_str()
}

fn doc_prop<'a>(cdx: &'a Value, key: &str) -> Option<&'a str> {
    prop(&cdx["metadata"], key)
}

/// C341 `waybill:unnamed-declarations` records.
fn unnamed(cdx: &Value) -> Vec<Value> {
    doc_prop(cdx, "waybill:unnamed-declarations")
        .map(|v| serde_json::from_str::<Vec<Value>>(v).unwrap())
        .unwrap_or_default()
}

// ---------------------------------------------------------------------
// User story 1 (#2070): a Maven coordinate is never a placeholder.
// ---------------------------------------------------------------------

fn us1_an_inherited_project_group_expands_in_a_dependency(scans: &Fixtures) {
    let s = scans.of("maven");
    let all = purls(&s.cdx);
    assert!(all.iter().all(|p| !p.contains("${")), "a placeholder purl: {all:?}");
    let core = component(&s.cdx, "pkg:maven/org.waybill.fixture/waybill-fixture-core@1.4.0-SNAPSHOT");
    assert_eq!(prop(core, "waybill:component-role"), Some("main-module"), "the module and the dependency are one");
    let copies = all.iter().filter(|p| p.contains("/waybill-fixture-core@")).count();
    assert_eq!(copies, 1, "{all:?}");
}

fn us1_two_groups_with_one_artifact_are_two_components(scans: &Fixtures) {
    let s = scans.of("maven-dedup");
    component(&s.cdx, "pkg:maven/org.waybill.fixture.alpha/waybill-fixture-common@2.0.0");
    component(&s.cdx, "pkg:maven/org.waybill.fixture.beta/waybill-fixture-common@2.0.0");
}

#[test]
fn us1_an_unresolvable_group_is_recorded_not_emitted() {
    let s = scan(&fixture("maven-unresolvable"));
    let all = purls(&s.cdx);
    assert!(
        all.iter().all(|p| !p.contains("${") && !p.contains("%24%7B") && !p.contains("waybill-fixture-x") && !p.contains("waybill-fixture-y")),
        "{all:?}"
    );
    // The same file's resolvable placeholders expand: a property group and
    // `${project.artifactId}`.
    component(&s.cdx, "pkg:maven/org.waybill.fixture.props/waybill-fixture-app-api@2.0.0");
    let records = unnamed(&s.cdx);
    assert!(
        records.iter().any(|r| r["reason"] == "maven-placeholder-unresolved"
            && r["declaration"].as_str().is_some_and(|d| d.contains("waybill-fixture-x"))),
        "C341: {records:?}"
    );
    // An unclosed `${` is left as written by expansion, and is no name either.
    assert!(
        records.iter().any(|r| r["reason"] == "maven-placeholder-unresolved"
            && r["declaration"].as_str().is_some_and(|d| d.contains("waybill-fixture-y-${unclosed"))),
        "C341: {records:?}"
    );
    assert_eq!(doc_prop(&s.cdx, "waybill:graph-completeness"), Some("partial"));
    let reason = doc_prop(&s.cdx, "waybill:graph-completeness-reason").unwrap_or_default();
    assert!(reason.contains("declarations-unread: 2 maven"), "C105: {reason}");
    assert!(s.log.contains("waybill-fixture-x"), "the log names the unread declaration");
}

/// A module that inherits its group takes a managed version written with
/// `${project.groupId}` and `${project.version}`: the effective self
/// coordinate (the parent's group and version) resolves both. Main gave
/// `pkg:maven/${project.groupId}/waybill-fixture-managed@unknown`.
fn us1_an_inherited_group_resolves_a_managed_version(scans: &Fixtures) {
    let s = scans.of("maven-managed");
    component(&s.cdx, "pkg:maven/org.waybill.fixture/waybill-fixture-managed@3.1.0");
    assert!(unnamed(&s.cdx).is_empty(), "{:?}", unnamed(&s.cdx));
}

// ---------------------------------------------------------------------
// User story 2 (#2047): a conan lock gives the versions it pins.
// ---------------------------------------------------------------------

/// The purl of the one component named `name`, by its name segment.
fn conan(cdx: &Value, name: &str) -> String {
    let found: Vec<String> = purls(cdx)
        .into_iter()
        .filter(|p| p.starts_with(&format!("pkg:conan/{name}@")) || *p == format!("pkg:conan/{name}") || p.starts_with(&format!("pkg:conan/{name}?")))
        .collect();
    assert_eq!(found.len(), 1, "{name}: {found:?}; all {:?}", purls(cdx));
    found[0].clone()
}

fn qualifier(purl: &str, key: &str) -> Option<String> {
    let q = purl.split_once('?')?.1;
    q.split('&').find_map(|kv| kv.split_once('=').filter(|(k, _)| *k == key).map(|(_, v)| v.to_string()))
}

fn us2_the_lock_gives_versions_revisions_and_transitive_packages(scans: &Fixtures) {
    let s = scans.of("conan");
    let all = purls(&s.cdx);
    assert!(all.iter().all(|p| !p.contains('[') && !p.contains("%5B")), "a range in a purl: {all:?}");
    let ranged = conan(&s.cdx, "waybill-fixture-ranged");
    assert!(ranged.starts_with("pkg:conan/waybill-fixture-ranged@1.3.1"), "{ranged}");
    assert_eq!(qualifier(&ranged, "rrev").as_deref(), Some("1111111111111111111111111111111111111111"));
    let transitive = conan(&s.cdx, "waybill-fixture-transitive");
    assert!(transitive.starts_with("pkg:conan/waybill-fixture-transitive@0.2.0"), "{transitive}");
    let direct = component(&s.cdx, &conan(&s.cdx, "waybill-fixture-direct"));
    let files = prop(direct, "waybill:source-files").unwrap_or_default();
    assert!(files.contains("conan.lock") && files.contains("conanfile.txt"), "both files cited: {files}");
    let tool = component(&s.cdx, &conan(&s.cdx, "waybill-fixture-tool"));
    assert_eq!(tool["scope"], "excluded", "build requirements keep build scope");
    for c in components(&s.cdx).into_iter().filter(|c| c["purl"].as_str().is_some_and(|p| p.starts_with("pkg:conan/"))) {
        assert_eq!(prop(c, "waybill:sbom-tier"), Some("source"), "{}", c["purl"]);
    }
    // Every requirement is pinned, so no declaration went unread. Spec 1986
    // (#2115): Conan 2's `conan.lock` lists references, not what each depends
    // on, so the locked packages' own lists are unread and C105 says so.
    let reason = doc_prop(&s.cdx, "waybill:graph-completeness-reason").unwrap_or_default();
    assert!(!reason.contains("declarations-unread"), "C105: {reason}");
    assert!(reason.contains("transitive-edges-unresolvable: conan"), "C105: {reason}");
}

fn us2_a_recipe_alone_is_design_tier_and_a_range_is_a_range(scans: &Fixtures) {
    let s = scans.of("conan-nolock");
    let ranged = conan(&s.cdx, "waybill-fixture-ranged");
    assert_eq!(ranged, "pkg:conan/waybill-fixture-ranged", "versionless");
    let c = component(&s.cdx, &ranged);
    assert_eq!(c["version"].as_str().unwrap_or(""), "");
    assert!(prop(c, "waybill:requirement-ranges").unwrap_or_default().contains("[>=1.2 <2]"));
    assert!(prop(c, "waybill:unresolved-reason").is_some(), "a versionless component is explained");
    for c in components(&s.cdx).into_iter().filter(|c| c["purl"].as_str().is_some_and(|p| p.starts_with("pkg:conan/"))) {
        assert_eq!(prop(c, "waybill:sbom-tier"), Some("design"), "{}", c["purl"]);
    }
    let reason = doc_prop(&s.cdx, "waybill:graph-completeness-reason").unwrap_or_default();
    assert!(reason.contains("transitive-edges-unresolvable") && reason.contains("conan"), "C105: {reason}");
}

#[test]
fn us2_a_lock_in_another_format_is_counted_and_the_recipe_read_alone() {
    let s = scan(&fixture("conan-v04"));
    assert_eq!(conan(&s.cdx, "waybill-fixture-ranged"), "pkg:conan/waybill-fixture-ranged");
    let records = unnamed(&s.cdx);
    assert!(records.iter().any(|r| r["reason"] == "conan-lock-unsupported" && r["file"] == "conan.lock"), "C341: {records:?}");
    let reason = doc_prop(&s.cdx, "waybill:graph-completeness-reason").unwrap_or_default();
    assert!(reason.contains("declarations-unread: 1 conan"), "C105: {reason}");
}

#[test]
fn us2_a_lock_alone_is_read() {
    let s = scan(&fixture("conan-lockonly"));
    for name in ["waybill-fixture-direct", "waybill-fixture-ranged", "waybill-fixture-transitive", "waybill-fixture-tool"] {
        let c = component(&s.cdx, &conan(&s.cdx, name));
        assert_eq!(prop(c, "waybill:sbom-tier"), Some("source"), "{name}");
        assert!(prop(c, "waybill:source-files").unwrap_or_default().contains("conan.lock"), "{name}");
    }
}

// ---------------------------------------------------------------------
// User story 3 (#2079): a vcpkg floor is a requirement, not a version.
// ---------------------------------------------------------------------

fn us3_a_floor_is_a_range_and_an_override_still_pins(scans: &Fixtures) {
    let s = scans.of("vcpkg");
    let zlib = component(&s.cdx, "pkg:vcpkg/waybill-fixture-zlib");
    assert_eq!(zlib["version"].as_str().unwrap_or(""), "");
    assert_eq!(prop(zlib, "waybill:sbom-tier"), Some("design"));
    assert!(prop(zlib, "waybill:requirement-ranges").unwrap_or_default().contains(">=1.3"));
    component(&s.cdx, "pkg:vcpkg/waybill-fixture-png@1.6.43");
}

// ---------------------------------------------------------------------
// User story 4 (#2069): a requirement and its lock entry are one component.
// ---------------------------------------------------------------------

fn pypi(cdx: &Value, name: &str) -> Vec<String> {
    purls(cdx)
        .into_iter()
        .filter(|p| *p == format!("pkg:pypi/{name}") || p.starts_with(&format!("pkg:pypi/{name}@")) || p.starts_with(&format!("pkg:pypi/{name}?")))
        .collect()
}

fn us4_a_pants_requirement_and_its_lock_entry_are_one_component(scans: &Fixtures) {
    let s = scans.of("pants");
    assert_eq!(pypi(&s.cdx, "waybill-fixture-ranged"), vec!["pkg:pypi/waybill-fixture-ranged@1.2.0".to_string()]);
    let git = pypi(&s.cdx, "waybill-fixture-gitpkg");
    assert_eq!(git.len(), 1, "{git:?}");
    assert!(git[0].starts_with("pkg:pypi/waybill-fixture-gitpkg@0.4.0?"), "{git:?}");
    assert!(qualifier(&git[0], "vcs_url").is_some_and(|v| v.contains("waybill-fixture-gitpkg.git")), "{git:?}");
    assert!(purls(&s.cdx).iter().all(|p| !p.starts_with("pkg:generic/waybill-fixture-gitpkg")), "{:?}", purls(&s.cdx));
    for p in ["pkg:pypi/waybill-fixture-ranged@1.2.0", git[0].as_str()] {
        let c = component(&s.cdx, p);
        let files = prop(c, "waybill:source-files").unwrap_or_default();
        assert!(files.contains("requirements.txt") && files.contains("python-default.lock"), "{p}: {files}");
        let types = c["properties"].as_array().unwrap().iter().filter(|x| x["name"] == "waybill:source-type").count();
        assert!(types <= 1, "{p}: waybill:source-type emitted {types} times");
    }
}

/// A lock edge between two of a file's requirements (gitpkg depends on
/// ranged) is the packages' dependency, not the file's `# via`: the subject
/// still depends on both directly. Counting the lock's edges took django,
/// pytest and requests off example-django's root.
#[test]
fn us4_a_lock_edge_between_requirements_keeps_both_direct() {
    let s = scan(&fixture("pants-lock-edges"));
    let root = s.cdx["metadata"]["component"]["bom-ref"].as_str().unwrap_or_default().to_string();
    let direct: Vec<String> = s.cdx["dependencies"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|d| d["ref"] == root.as_str())
        .flat_map(|d| d["dependsOn"].as_array().into_iter().flatten())
        .filter_map(|r| r.as_str().map(str::to_string))
        .collect();
    for name in ["waybill-fixture-gitpkg", "waybill-fixture-ranged"] {
        let one = pypi(&s.cdx, name);
        assert_eq!(one.len(), 1, "{name}: {one:?}");
        assert!(direct.contains(&one[0]), "{name}: the root depends on {direct:?}");
    }
}

fn us4_a_uv_git_package_is_one_pypi_component(scans: &Fixtures) {
    let s = scans.of("uvgit");
    let git = pypi(&s.cdx, "waybill-fixture-gitpkg");
    assert_eq!(git.len(), 1, "{git:?}");
    assert!(git[0].starts_with("pkg:pypi/waybill-fixture-gitpkg@0.4.0?"), "{git:?}");
    assert!(purls(&s.cdx).iter().all(|p| !p.starts_with("pkg:generic/waybill-fixture-gitpkg")));
}

#[test]
fn us4_a_name_direct_in_two_resolves_is_not_reconciled() {
    let s = scan(&fixture("pants-two-resolves"));
    let all = pypi(&s.cdx, "waybill-fixture-ranged");
    assert!(all.contains(&"pkg:pypi/waybill-fixture-ranged@1.2.0".to_string()), "{all:?}");
    assert!(all.contains(&"pkg:pypi/waybill-fixture-ranged@1.3.0".to_string()), "{all:?}");
    for v in ["1.2.0", "1.3.0"] {
        let c = component(&s.cdx, &format!("pkg:pypi/waybill-fixture-ranged@{v}"));
        assert!(!prop(c, "waybill:source-files").unwrap_or_default().contains("requirements.txt"), "merged into {v}");
    }
}

#[test]
fn us4_an_unpinned_requirement_no_lock_pins_says_so() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("requirements.txt"), "waybill-fixture-loose>=1.0\n").unwrap();
    let s = scan(dir.path());
    let c = component(&s.cdx, "pkg:pypi/waybill-fixture-loose");
    assert_eq!(
        prop(c, "waybill:unresolved-reason"),
        Some("no version specifier in requirements.txt, and no lockfile in the scan pins it")
    );
}

// ---------------------------------------------------------------------
// User story 5 (#2072): a Gradle declaration is read, or recorded.
// ---------------------------------------------------------------------

fn us5_ext_map_entries_are_read(scans: &Fixtures) {
    let s = scans.of("gradle");
    let maven: Vec<String> = purls(&s.cdx).into_iter().filter(|p| p.starts_with("pkg:maven/")).collect();
    assert_eq!(maven.len(), 4, "{maven:?}");
    component(&s.cdx, "pkg:maven/org.waybill.fixture/waybill-fixture-web@3.2.1");
    for p in ["pkg:maven/org.waybill.fixture/waybill-fixture-test@3.2.1", "pkg:maven/org.waybill.fixture/waybill-fixture-assert@3.24.2"] {
        assert_eq!(component(&s.cdx, p)["scope"], "excluded", "{p}: test scope");
    }
    assert!(unnamed(&s.cdx).is_empty(), "nothing unread: {:?}", unnamed(&s.cdx));
}

#[test]
fn us5_an_unreadable_notation_is_recorded_and_counted() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::write(root.join("settings.gradle"), "rootProject.name = 'waybill-fixture-root'\ninclude 'svc'\n").unwrap();
    std::fs::create_dir_all(root.join("svc")).unwrap();
    std::fs::write(
        root.join("svc/build.gradle"),
        "plugins { id 'java' }\n\
         dependencies {\n\
         \x20   implementation 'org.waybill.fixture:waybill-fixture-x:' + rootProject.v\n\
         \x20   implementation project(':other')\n\
         \x20   implementation files('a.jar')\n\
         \x20   implementation(\"org.waybill.fixture:waybill-fixture-paren:1.0\")\n\
         \x20   implementation group: 'org.waybill.fixture', name: 'waybill-fixture-map', version: '2.0' // map notation\n\
         \x20   implementation 'org.waybill.fixture:waybill-fixture-managed'\n\
         }\n",
    )
    .unwrap();
    let s = scan(root);
    component(&s.cdx, "pkg:maven/org.waybill.fixture/waybill-fixture-paren@1.0");
    component(&s.cdx, "pkg:maven/org.waybill.fixture/waybill-fixture-map@2.0");
    // A version a platform or plugin manages: the package, versionless.
    let managed = component(&s.cdx, "pkg:maven/org.waybill.fixture/waybill-fixture-managed");
    assert!(prop(managed, "waybill:unresolved-reason").is_some(), "a versionless component says why");
    let records: Vec<Value> = unnamed(&s.cdx).into_iter().filter(|r| r["reason"] == "gradle-notation-unread").collect();
    assert_eq!(records.len(), 1, "{records:?}");
    assert_eq!(records[0]["declaration"], "'org.waybill.fixture:waybill-fixture-x:' + rootProject.v");
    assert_eq!(records[0]["file"], "svc/build.gradle");
    let reason = doc_prop(&s.cdx, "waybill:graph-completeness-reason").unwrap_or_default();
    assert!(reason.contains("declarations-unread: 1 gradle"), "C105: {reason}");
    assert!(s.log.contains("--gradle-resolve"), "the log names --gradle-resolve");
}

// ---------------------------------------------------------------------
// contracts/identities.md: each identity is the same in all three formats.
// ---------------------------------------------------------------------

fn every_identity_is_the_same_in_all_three_formats(scans: &Fixtures) {
    let ecosystems = ["pkg:maven/", "pkg:conan/", "pkg:vcpkg/", "pkg:pypi/"];
    let ours = |p: &str| ecosystems.iter().any(|e| p.starts_with(e));
    for name in ["maven", "maven-dedup", "maven-managed", "vcpkg", "conan", "conan-nolock", "gradle", "pants", "uvgit"] {
        let s = scans.of(name);
        // CycloneDX keeps the document's subject in `metadata.component`.
        let subject = s.cdx["metadata"]["component"]["purl"].as_str().map(str::to_string);
        let cdx: std::collections::BTreeSet<String> =
            purls(&s.cdx).into_iter().chain(subject).filter(|p| ours(p)).collect();
        let spdx2: std::collections::BTreeSet<String> = s.spdx2["packages"]
            .as_array()
            .into_iter()
            .flatten()
            .flat_map(|p| p["externalRefs"].as_array().into_iter().flatten())
            .filter(|r| r["referenceType"] == "purl")
            .filter_map(|r| r["referenceLocator"].as_str().map(str::to_string))
            .filter(|p| ours(p))
            .collect();
        let spdx3: std::collections::BTreeSet<String> = s.spdx3["@graph"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|e| e["software_packageUrl"].as_str().map(str::to_string))
            .filter(|p| ours(p))
            .collect();
        assert!(!cdx.is_empty(), "{name}: no component");
        assert_eq!(spdx2, cdx, "{name}: SPDX 2.3 against CycloneDX");
        assert_eq!(spdx3, cdx, "{name}: SPDX 3 against CycloneDX");
    }
}

/// Spec 2022: the checks above, each formerly its own test scanning its
/// fixture (and `every_identity_is_the_same_in_all_three_formats` all nine),
/// run against one scan of each fixture; a failure names every check that
/// failed.
#[test]
fn the_shared_scans_pass_every_check() {
    let names = ["maven", "maven-dedup", "maven-managed", "vcpkg", "conan", "conan-nolock", "gradle", "pants", "uvgit"];
    let scans = Fixtures(names.into_iter().map(|name| (name, scan(&fixture(name)))).collect());
    crate::common::checks::run(
        &scans,
        &[
            ("us1_an_inherited_project_group_expands_in_a_dependency", us1_an_inherited_project_group_expands_in_a_dependency),
            ("us1_two_groups_with_one_artifact_are_two_components", us1_two_groups_with_one_artifact_are_two_components),
            ("us1_an_inherited_group_resolves_a_managed_version", us1_an_inherited_group_resolves_a_managed_version),
            ("us2_the_lock_gives_versions_revisions_and_transitive_packages", us2_the_lock_gives_versions_revisions_and_transitive_packages),
            ("us2_a_recipe_alone_is_design_tier_and_a_range_is_a_range", us2_a_recipe_alone_is_design_tier_and_a_range_is_a_range),
            ("us3_a_floor_is_a_range_and_an_override_still_pins", us3_a_floor_is_a_range_and_an_override_still_pins),
            ("us4_a_pants_requirement_and_its_lock_entry_are_one_component", us4_a_pants_requirement_and_its_lock_entry_are_one_component),
            ("us4_a_uv_git_package_is_one_pypi_component", us4_a_uv_git_package_is_one_pypi_component),
            ("us5_ext_map_entries_are_read", us5_ext_map_entries_are_read),
            ("every_identity_is_the_same_in_all_three_formats", every_identity_is_the_same_in_all_three_formats),
        ],
    );
}
