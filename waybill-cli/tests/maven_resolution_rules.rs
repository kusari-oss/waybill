//! Spec 1985: a Maven dependency graph follows Maven's resolution rules, and a
//! Maven document does not depend on the scanning host (#2099, #2100, #1776,
//! #1235, #2028, #1777).
//!
//! Each tree is under `tests/fixtures/maven_resolution_rules/`, with synthetic
//! `waybill-fixture-*` names. A scan copies the tree to a temporary directory,
//! writes the JARs the tree needs there (no binary is committed), and scans it
//! with an empty `HOME`, offline unless the test says otherwise.
#![allow(clippy::unwrap_used)]

use crate::common;

use std::collections::BTreeSet;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

const X: &str = "org.waybill.fixture.ext";

struct Scan {
    cdx: Value,
    spdx2: Value,
    spdx3: Value,
    stderr: String,
    /// The scanned copy; kept alive for the scan's documents' paths.
    _dir: tempfile::TempDir,
}

/// How a test scans: offline by default, with an empty `HOME`.
#[derive(Default)]
struct Opts<'a> {
    online: bool,
    args: &'a [&'a str],
    env: &'a [(&'a str, &'a str)],
    /// A directory to use as `HOME` instead of an empty one.
    home: Option<&'a Path>,
}

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/maven_resolution_rules").join(name)
}

fn copy_tree(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_tree(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), &target).unwrap();
        }
    }
}

fn write_jar(path: &Path, entries: &[(&str, Vec<u8>)]) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let file = std::fs::File::create(path).unwrap();
    let mut zip = zip::ZipWriter::new(file);
    let opts = zip::write::FileOptions::default().compression_method(zip::CompressionMethod::Stored);
    for (name, body) in entries {
        zip.start_file(*name, opts).unwrap();
        zip.write_all(body).unwrap();
    }
    zip.finish().unwrap();
}

fn manifest() -> (&'static str, Vec<u8>) {
    ("META-INF/MANIFEST.MF", b"Manifest-Version: 1.0\n".to_vec())
}

/// A JAR beside its POM in the tree's repository, `root/.m2/repository`.
fn repository_jar(root: &Path, g: &str, a: &str, v: &str) {
    let dir = root.join("root/.m2/repository").join(g.replace('.', "/")).join(a).join(v);
    write_jar(&dir.join(format!("{a}-{v}.jar")), &[manifest()]);
}

/// The JARs each tree needs, written into its copy.
fn write_jars(name: &str, root: &Path) {
    match name {
        "walk" | "walk-test-dep" => repository_jar(root, X, "waybill-fixture-lib", "1.0.0"),
        "managed-scope" => {
            repository_jar(root, X, "waybill-fixture-lib", "1.0.0");
            repository_jar(root, X, "waybill-fixture-transitive", "1.0.0");
        }
        "managed-version" | "managed-version-none" => {
            repository_jar(root, X, "waybill-fixture-lib", "1.0.0");
            repository_jar(root, X, "waybill-fixture-transitive", "1.0.0");
            repository_jar(root, X, "waybill-fixture-transitive", "2.0.0");
        }
        "junit-shaped" => {
            repository_jar(root, X, "waybill-fixture-unit", "4.13.2");
            repository_jar(root, X, "waybill-fixture-core", "1.3");
            repository_jar(root, X, "waybill-fixture-library", "1.3");
            // A JAR with no POM beside it: nothing identifies it.
            repository_jar(root, X, "waybill-fixture-orphan", "1.0");
        }
        // Spec 1986 (#2117): a JAR in the tree's own repository.
        "tree-hash" => repository_jar(root, X, "waybill-fixture-hashed", "1.0.0"),
        "jar-app" => {
            let props = b"groupId=invalid.example.waybill\nartifactId=waybill-fixture-free\nversion=1.0.0\n".to_vec();
            write_jar(
                &root.join("opt/waybill-fixture-app/waybill-fixture-free.jar"),
                &[manifest(), ("META-INF/maven/invalid.example.waybill/waybill-fixture-free/pom.properties", props)],
            );
        }
        _ => {}
    }
}

fn scan(name: &str) -> Scan {
    scan_with(name, Opts::default())
}

fn scan_with(name: &str, opts: Opts) -> Scan {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("t");
    if fixture(name).is_dir() {
        copy_tree(&fixture(name), &root);
    } else {
        std::fs::create_dir_all(&root).unwrap();
    }
    write_jars(name, &root);
    let out = dir.path().join("out");
    std::fs::create_dir_all(&out).unwrap();
    let empty_home = dir.path().join("home");
    std::fs::create_dir_all(&empty_home).unwrap();
    let paths = ["o.cdx.json", "o.spdx.json", "o.spdx3.json"].map(|f| out.join(f));
    let mut cmd = Command::new(common::bin());
    cmd.env("HOME", opts.home.unwrap_or(&empty_home))
        .env_remove("M2_REPO")
        .env_remove("MAVEN_HOME")
        .env("WAYBILL_DEPS_DEV_NO_CACHE", "1")
        .env("WAYBILL_FIXED_TIMESTAMP", "2026-01-01T00:00:00Z")
        .env("NO_COLOR", "1");
    for (k, v) in opts.env {
        cmd.env(k, v);
    }
    if !opts.online {
        cmd.arg("--offline");
    }
    cmd.args(["sbom", "scan", "--path"])
        .arg(&root)
        .args(["--no-deep-hash", "--format", "cyclonedx-json,spdx-2.3-json,spdx-3-json"])
        .arg("--output")
        .arg(format!("cyclonedx-json={}", paths[0].display()))
        .arg("--output")
        .arg(format!("spdx-2.3-json={}", paths[1].display()))
        .arg("--output")
        .arg(format!("spdx-3-json={}", paths[2].display()))
        .args(opts.args);
    let o = cmd.output().unwrap();
    let stderr = String::from_utf8_lossy(&o.stderr).into_owned();
    assert!(o.status.success(), "scan of {name} failed: {stderr}");
    let read = |p: &Path| -> Value { serde_json::from_slice(&std::fs::read(p).unwrap()).unwrap() };
    let s = Scan { cdx: read(&paths[0]), spdx2: read(&paths[1]), spdx3: read(&paths[2]), stderr, _dir: dir };
    same_identities_in_all_formats(&s);
    s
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

fn purls(cdx: &Value) -> BTreeSet<String> {
    components(cdx).into_iter().filter_map(|c| c["purl"].as_str().map(|p| p.split('?').next().unwrap().to_string())).collect()
}

/// The one component whose package URL is `purl` (qualifiers ignored).
fn by_purl<'a>(cdx: &'a Value, purl: &str) -> &'a Value {
    let found: Vec<&Value> =
        components(cdx).into_iter().filter(|c| c["purl"].as_str().is_some_and(|p| p.split('?').next() == Some(purl))).collect();
    assert_eq!(found.len(), 1, "{purl}: {:?}", purls(cdx));
    found[0]
}

/// The package URLs `purl`'s component depends on (qualifiers dropped).
fn edges_from(cdx: &Value, purl: &str) -> BTreeSet<String> {
    let refs: std::collections::HashMap<&str, &str> = components(cdx)
        .into_iter()
        .filter_map(|c| Some((c["bom-ref"].as_str()?, c["purl"].as_str()?.split('?').next()?)))
        .collect();
    let from = by_purl(cdx, purl)["bom-ref"].as_str().unwrap();
    cdx["dependencies"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|d| d["ref"] == from)
        .flat_map(|d| d["dependsOn"].as_array().into_iter().flatten())
        .filter_map(|t| t.as_str().map(|t| refs.get(t).copied().unwrap_or(t).to_string()))
        .collect()
}

/// The package URLs with an edge to `purl`'s component.
fn edges_to(cdx: &Value, purl: &str) -> BTreeSet<String> {
    let all: Vec<String> = purls(cdx).into_iter().collect();
    all.into_iter().filter(|p| p != purl && edges_from(cdx, p).contains(purl)).collect()
}

fn prop<'a>(c: &'a Value, key: &str) -> Option<&'a str> {
    c["properties"].as_array()?.iter().find(|p| p["name"] == key)?["value"].as_str()
}

fn doc_prop<'a>(cdx: &'a Value, key: &str) -> Option<&'a str> {
    prop(&cdx["metadata"], key)
}

/// The same package URLs in CycloneDX, SPDX 2.3 and SPDX 3, for every
/// component but the document's subject.
fn same_identities_in_all_formats(s: &Scan) {
    let subject = s.cdx["metadata"]["component"]["purl"].as_str().map(str::to_string);
    let not_subject = |p: &String| Some(p) != subject.as_ref();
    let cdx: BTreeSet<String> =
        components(&s.cdx).into_iter().filter_map(|c| c["purl"].as_str().map(str::to_string)).filter(not_subject).collect();
    let spdx2: BTreeSet<String> = s.spdx2["packages"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|p| p["externalRefs"].as_array().into_iter().flatten())
        .filter(|r| r["referenceType"] == "purl")
        .filter_map(|r| r["referenceLocator"].as_str().map(str::to_string))
        .filter(not_subject)
        .collect();
    let spdx3: BTreeSet<String> = s.spdx3["@graph"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|e| e["software_packageUrl"].as_str().map(str::to_string))
        .filter(not_subject)
        .collect();
    assert_eq!(cdx, spdx2, "CycloneDX against SPDX 2.3");
    assert_eq!(cdx, spdx3, "CycloneDX against SPDX 3");
}

// ---------------------------------------------------------------------
// US1: a dependency's dependencies follow Maven's scope rules (FR-001–FR-003)
// ---------------------------------------------------------------------

fn ext(a: &str, v: &str) -> String {
    format!("pkg:maven/{X}/{a}@{v}")
}

fn assert_test_scope(c: &Value) {
    assert_eq!(c["scope"], "excluded", "{c}");
    assert_eq!(prop(c, "waybill:lifecycle-scope"), Some("test"), "{c}");
}

/// A dependency's `test`, `provided`, `system` and optional dependencies are
/// not in the consumer's graph; its compile dependency is.
#[test]
fn us1_a_dependencys_non_transitive_scopes_are_not_followed() {
    let s = scan("walk");
    let lib = ext("waybill-fixture-lib", "1.0.0");
    assert_eq!(edges_from(&s.cdx, &lib), BTreeSet::from([ext("waybill-fixture-compiled", "1.0.0")]));
    let all = purls(&s.cdx);
    for a in ["tested", "provided", "optional", "system"] {
        assert!(!all.contains(&ext(&format!("waybill-fixture-{a}"), "1.0.0")), "{a}: {all:?}");
    }
}

/// junit 4.13.2's shape: hamcrest-core at compile, hamcrest-library at test.
fn us1_a_junit_shaped_dependency_keeps_its_compile_dependency_only(s: &Scan) {
    let unit = ext("waybill-fixture-unit", "4.13.2");
    assert_eq!(edges_from(&s.cdx, &unit), BTreeSet::from([ext("waybill-fixture-core", "1.3")]));
    assert!(edges_to(&s.cdx, &ext("waybill-fixture-library", "1.3")).is_empty(), "{:?}", purls(&s.cdx));
}

/// A scope the project manages reaches its transitive dependency (#2099).
#[test]
fn us1_a_managed_scope_reaches_a_transitive_dependency() {
    let s = scan("managed-scope");
    assert_test_scope(by_purl(&s.cdx, &ext("waybill-fixture-transitive", "1.0.0")));
}

/// A version the project manages reaches its transitive dependency; without
/// the management the edge names the version the dependency declares, though
/// another version's JAR is in the repository.
#[test]
fn us1_a_managed_version_reaches_a_transitive_dependency() {
    let lib = ext("waybill-fixture-lib", "1.0.0");
    let s = scan("managed-version");
    assert_eq!(edges_from(&s.cdx, &lib), BTreeSet::from([ext("waybill-fixture-transitive", "2.0.0")]));
    let s = scan("managed-version-none");
    assert_eq!(edges_from(&s.cdx, &lib), BTreeSet::from([ext("waybill-fixture-transitive", "1.0.0")]));
}

/// Unchanged: a test dependency's compile dependency is test scope.
#[test]
fn us1_a_test_dependencys_compile_dependency_is_test_scope() {
    let s = scan("walk-test-dep");
    assert_test_scope(by_purl(&s.cdx, &ext("waybill-fixture-compiled", "1.0.0")));
}

// ---------------------------------------------------------------------
// US2: an edge goes to the version that was declared (FR-004, FR-005)
// ---------------------------------------------------------------------

fn fix(a: &str, v: &str) -> String {
    format!("pkg:maven/org.waybill.fixture/{a}@{v}")
}

/// #1235: a project outside the reactor declares another version of a
/// module; a module declaring it at `${project.version}` reaches the module;
/// a module whose own version differs from the reactor's (guice's `struts2`)
/// reaches its declared version.
#[test]
fn us2_an_edge_reaches_a_reactor_module_only_at_its_version() {
    let s = scan("demo-outside-reactor");
    let core = |v| fix("waybill-fixture-core", v);
    assert!(edges_from(&s.cdx, &fix("waybill-fixture-demo", "1.0.0")).contains(&core("5.1.0")));
    assert!(edges_from(&s.cdx, &fix("waybill-fixture-api", "7.0.0")).contains(&core("7.0.0")));
    assert!(edges_from(&s.cdx, &fix("waybill-fixture-extra", "7.0.1-SNAPSHOT")).contains(&core("7.0.1-SNAPSHOT")));
    for v in ["5.1.0", "7.0.1-SNAPSHOT"] {
        assert!(!edges_to(&s.cdx, &core(v)).is_empty(), "core@{v} reached by nothing");
    }
    assert!(!edges_from(&s.cdx, &fix("waybill-fixture-demo", "1.0.0")).contains(&core("7.0.0")));
}

/// #2028: a Gradle and a Maven project with one coordinate keep both their
/// `junit` edges after they merge.
#[test]
fn us2_a_merged_project_keeps_every_declarations_edge() {
    let s = scan("two-templates");
    let edges = edges_from(&s.cdx, "pkg:maven/helloworld/HelloWorld@1.0");
    for v in ["4.12", "4.13.1"] {
        assert!(edges.contains(&format!("pkg:maven/junit/junit@{v}")), "junit@{v}: {edges:?}");
    }
}

/// Two Maven projects with one coordinate merge in the Maven reader itself,
/// and the merged component keeps both declarations' edges (mutation E02).
#[test]
fn us2_two_poms_with_one_coordinate_keep_both_their_edges() {
    let s = scan("two-poms");
    let edges = edges_from(&s.cdx, &fix("waybill-fixture-tmpl", "1.0.0"));
    for dep in ["waybill-fixture-dep-a", "waybill-fixture-dep-b"] {
        assert!(edges.contains(&format!("pkg:maven/org.waybill.fixture.ext/{dep}@1.0.0")), "{dep}: {edges:?}");
    }
}

/// Unchanged: one artifactId in two groups keeps both edges.
#[test]
fn us2_one_artifactid_in_two_groups_keeps_both_edges() {
    let s = scan("collide");
    let edges = edges_from(&s.cdx, &fix("waybill-fixture-app", "1.0.0"));
    assert!(edges.contains("pkg:maven/org.waybill.fixture.a/util@1.0.0"), "{edges:?}");
    assert!(edges.contains("pkg:maven/org.waybill.fixture.b/util@2.0.0"), "{edges:?}");
}

// ---------------------------------------------------------------------
// US3: a path scan's document does not depend on the host (FR-006, FR-007)
// ---------------------------------------------------------------------

const MANAGED: &str = "pkg:maven/org.waybill.fixture.ext/waybill-fixture-managed";
const HOST_POM: &str = "org/waybill/fixture/waybill-fixture-corp-parent/3.0.0/waybill-fixture-corp-parent-3.0.0.pom";

/// A `HOME` whose `.m2/repository` holds `host-repo/`.
fn host_home() -> tempfile::TempDir {
    let home = tempfile::tempdir().unwrap();
    copy_tree(&fixture("host-repo"), &home.path().join(".m2/repository"));
    home
}

fn management_source(c: &Value) -> Option<Value> {
    prop(c, "waybill:management-source").map(|v| serde_json::from_str(v).unwrap())
}

/// Without the flag, a parent only in the host's repository decides nothing:
/// the document equals a scan with an empty `HOME`, and C151 says so.
#[test]
fn us3_without_the_flag_the_hosts_repository_is_not_read() {
    let empty = scan("parent-in-host");
    let home = host_home();
    let with_home = scan_with("parent-in-host", Opts { home: Some(home.path()), ..Opts::default() });
    let m2 = fixture("host-repo");
    let with_m2 = scan_with("parent-in-host", Opts { env: &[("M2_REPO", m2.to_str().unwrap())], ..Opts::default() });
    // The serial number is a fresh UUID per run; everything else is equal.
    let unserialed = |s: &Scan| {
        let mut d = s.cdx.clone();
        d.as_object_mut().unwrap().remove("serialNumber");
        d
    };
    assert_eq!(unserialed(&with_home), unserialed(&empty), "HOME/.m2 changed the document");
    assert_eq!(unserialed(&with_m2), unserialed(&empty), "M2_REPO changed the document");
    let c = by_purl(&empty.cdx, MANAGED);
    assert_eq!(
        prop(c, "waybill:unresolved-reason"),
        Some(
            "no <version> in pom.xml; managed versions beyond org.waybill.fixture:waybill-fixture-corp-parent:3.0.0 \
             are unknown (the parent POM is not in the scan root; deps.dev was not asked)"
        )
    );
    assert_eq!(management_source(c), None);
}

/// With the flag, the host's parent decides the version and scope, and the
/// component names the POM by its repository-relative path, never the host's.
#[test]
fn us3_with_the_flag_a_host_parent_decides_and_is_recorded() {
    let home = host_home();
    let m2 = fixture("host-repo");
    for (label, s) in [
        ("HOME", scan_with("parent-in-host", Opts { args: &["--maven-host-repository"], home: Some(home.path()), ..Opts::default() })),
        (
            "M2_REPO",
            scan_with(
                "parent-in-host",
                Opts { args: &["--maven-host-repository"], env: &[("M2_REPO", m2.to_str().unwrap())], ..Opts::default() },
            ),
        ),
    ] {
        let c = by_purl(&s.cdx, &format!("{MANAGED}@5.5.5"));
        assert_test_scope(c);
        assert_eq!(
            management_source(c),
            Some(serde_json::json!([{"source": "host-repository", "from": HOST_POM, "decided": ["version", "scope"]}])),
            "{label}"
        );
        let identity = c["evidence"]["identity"].as_array().cloned().unwrap_or_default();
        assert!(
            identity.iter().any(|i| i["field"] == "version"
                && i["methods"].as_array().into_iter().flatten().any(|m| m["value"].as_str().is_some_and(|v| v.contains("host-repository")))),
            "{label}: {identity:?}"
        );
        let canonical = home.path().canonicalize().unwrap();
        for (format, doc) in [("CycloneDX", &s.cdx), ("SPDX 2.3", &s.spdx2), ("SPDX 3", &s.spdx3)] {
            let text = doc.to_string();
            assert!(text.contains("waybill:management-source"), "{label} {format}: no C345");
            for p in [home.path(), canonical.as_path(), m2.as_path()] {
                assert!(!text.contains(p.to_str().unwrap()), "{label} {format} holds a host path");
            }
        }
    }
}

/// With the flag, a parent in neither the tree nor the host's repository:
/// C151 says both were looked in (FR-013; mutation H04).
#[test]
fn us3_with_the_flag_c151_names_the_hosts_repository_too() {
    let s = scan_with("parent-in-host", Opts { args: &["--maven-host-repository"], ..Opts::default() });
    assert_eq!(
        prop(by_purl(&s.cdx, MANAGED), "waybill:unresolved-reason"),
        Some(
            "no <version> in pom.xml; managed versions beyond org.waybill.fixture:waybill-fixture-corp-parent:3.0.0 \
             are unknown (the parent POM is not in the scan root, nor in the host's local repository; \
             deps.dev was not asked)"
        )
    );
}

/// The tree's own copy of a parent decides, with or without the flag, and
/// nothing is recorded.
#[test]
fn us3_the_trees_parent_decides_with_or_without_the_flag() {
    let home = host_home();
    for args in [&[][..], &["--maven-host-repository"][..]] {
        let s = scan_with("parent-both", Opts { args, home: Some(home.path()), ..Opts::default() });
        let c = by_purl(&s.cdx, &format!("{MANAGED}@1.1.1"));
        assert_eq!(management_source(c), None, "{args:?}");
    }
}

// ---------------------------------------------------------------------
// US4: an absent parent is resolved online (FR-008, FR-009, FR-013)
// ---------------------------------------------------------------------

const STARTER_A: &str = "pkg:maven/org.waybill.fixture.ext/waybill-fixture-starter-a";
const STARTER_B: &str = "pkg:maven/org.waybill.fixture.ext/waybill-fixture-starter-b";
const BOOT_PARENT: &str = "org.waybill.fixture:waybill-fixture-boot-parent:4.0.0";
/// Every proxy points at a closed port, so a request to anything but the stub
/// (exempt through `NO_PROXY`) fails at once instead of reaching the network.
const DEAD_PROXY: &str = "http://127.0.0.1:1";

/// A `:requirements` answer managing starter-a at 4.0.0 and starter-b at
/// 4.0.0 with test scope.
fn requirements_answer() -> Value {
    let entry = |a: &str, scope: &str| {
        serde_json::json!({"name": "", "version": "", "resolvedName": format!("{X}:{a}"), "resolvedVersion": "4.0.0",
                           "resolvedScope": scope, "origin": "management"})
    };
    serde_json::json!({"maven": {"parent": null, "dependencies": [], "properties": [],
        "dependencyManagement": [entry("waybill-fixture-starter-a", ""), entry("waybill-fixture-starter-b", "test")]}})
}

/// A deps.dev stub: each `(artifact, status)` answers its `:requirements`
/// (200 with `requirements_answer`), everything else 404.
async fn deps_dev(routes: &[(&str, u16)]) -> wiremock::MockServer {
    use wiremock::matchers::{method, path_regex};
    use wiremock::{Mock, MockServer, ResponseTemplate};
    let server = MockServer::start().await;
    for (artifact, status) in routes {
        let mut response = ResponseTemplate::new(*status);
        if *status == 200 {
            response = response.set_body_json(requirements_answer());
        }
        Mock::given(method("GET"))
            .and(path_regex(format!("/v3/systems/maven/packages/.*{artifact}/versions/.*:requirements$")))
            .respond_with(response)
            .mount(&server)
            .await;
    }
    Mock::given(method("GET")).respond_with(ResponseTemplate::new(404)).mount(&server).await;
    server
}

async fn requirements_requests(server: &wiremock::MockServer) -> Vec<String> {
    server
        .received_requests()
        .await
        .unwrap()
        .iter()
        .map(|r| r.url.path().to_string())
        .filter(|p| p.ends_with(":requirements"))
        .collect()
}

/// An online scan against the stub, with deps.dev's licence and graph
/// enrichment and ClearlyDefined off (they do not affect the lookup).
fn scan_online(name: &str, server: &wiremock::MockServer, extra: &[&str], home: Option<&Path>) -> Scan {
    let base = format!("{}/v3", server.uri());
    let env = [
        ("WAYBILL_DEPS_DEV_URL", base.as_str()),
        ("HTTPS_PROXY", DEAD_PROXY),
        ("HTTP_PROXY", DEAD_PROXY),
        ("ALL_PROXY", DEAD_PROXY),
        ("NO_PROXY", "127.0.0.1,localhost"),
    ];
    let mut args = vec!["--no-deps-dev-graph", "--no-deps-dev-license", "--no-clearly-defined"];
    args.extend_from_slice(extra);
    scan_with(name, Opts { online: true, args: &args, env: &env, home })
}

fn reason(s: &Scan, purl: &str) -> String {
    prop(by_purl(&s.cdx, purl), "waybill:unresolved-reason").unwrap_or_default().to_string()
}

/// Online, the absent parent's managed versions and scope apply, recorded
/// as from deps.dev; one request for the parent two projects share. The
/// graph and licence switches (on in `scan_online`) do not stop it.
#[tokio::test]
async fn us4_online_an_absent_parent_gives_its_managed_versions() {
    let server = deps_dev(&[("waybill-fixture-boot-parent", 200)]).await;
    let s = scan_online("online-parent", &server, &[], None);
    let a = by_purl(&s.cdx, &format!("{STARTER_A}@4.0.0"));
    assert_eq!(
        management_source(a),
        Some(serde_json::json!([{"source": "deps.dev", "from": BOOT_PARENT, "decided": ["version"]}]))
    );
    let identity = a["evidence"]["identity"].as_array().cloned().unwrap_or_default();
    assert!(identity.iter().any(|i| i["field"] == "version" && i["concludedValue"] == "4.0.0"), "{identity:?}");
    let b = by_purl(&s.cdx, &format!("{STARTER_B}@4.0.0"));
    assert_test_scope(b);
    assert_eq!(
        management_source(b),
        Some(serde_json::json!([{"source": "deps.dev", "from": BOOT_PARENT, "decided": ["version", "scope"]}]))
    );
    assert_eq!(requirements_requests(&server).await.len(), 1, "one request per distinct parent");
}

/// Offline, and with `--no-deps-dev`, nothing is asked, and C151 says so.
#[tokio::test]
async fn us4_offline_and_no_deps_dev_ask_nothing() {
    let server = deps_dev(&[("waybill-fixture-boot-parent", 200)]).await;
    let not_asked = format!(
        "no <version> in pom.xml; managed versions beyond {BOOT_PARENT} are unknown \
         (the parent POM is not in the scan root; deps.dev was not asked)"
    );
    let offline = scan("online-parent");
    assert_eq!(reason(&offline, STARTER_A), not_asked);
    let no_deps_dev = scan_online("online-parent", &server, &["--no-deps-dev"], None);
    assert_eq!(reason(&no_deps_dev, STARTER_A), not_asked);
    assert!(requirements_requests(&server).await.is_empty());
}

/// A 404 and a failure each leave the dependencies versionless, and C151
/// says which; the scan succeeds, and a failure is warned about once.
#[tokio::test]
async fn us4_an_unknown_or_failed_parent_says_which() {
    for (status, says) in [(404, "deps.dev does not know it"), (500, "the deps.dev lookup failed")] {
        let server = deps_dev(&[("waybill-fixture-boot-parent", status)]).await;
        let s = scan_online("online-parent", &server, &[], None);
        assert_eq!(
            reason(&s, STARTER_A),
            format!(
                "no <version> in pom.xml; managed versions beyond {BOOT_PARENT} are unknown \
                 (the parent POM is not in the scan root; {says})"
            )
        );
        assert_eq!(s.stderr.contains("deps.dev lookup failed"), status == 500, "{status}: {}", s.stderr);
    }
}

/// After the first failure nothing more is asked; the second parent's
/// dependencies say the lookup failed.
#[tokio::test]
async fn us4_the_first_failure_stops_further_lookups() {
    let server = deps_dev(&[("waybill-fixture-parent-one", 500), ("waybill-fixture-parent-two", 200)]).await;
    let s = scan_online("online-two-parents", &server, &[], None);
    assert_eq!(requirements_requests(&server).await.len(), 1);
    for starter in [STARTER_A, STARTER_B] {
        assert!(reason(&s, starter).ends_with("; the deps.dev lookup failed)"), "{starter}: {}", reason(&s, starter));
    }
}

/// A parent in the tree, or in the opted-in host repository, is not asked.
#[tokio::test]
async fn us4_a_parent_the_scan_has_is_not_asked() {
    let server = deps_dev(&[("waybill-fixture-corp-parent", 200)]).await;
    let _ = scan_online("parent-both", &server, &[], None);
    let home = host_home();
    let s = scan_online("parent-in-host", &server, &["--maven-host-repository"], Some(home.path()));
    assert!(requirements_requests(&server).await.is_empty());
    let c = by_purl(&s.cdx, &format!("{MANAGED}@5.5.5"));
    assert_eq!(management_source(c).unwrap()[0]["source"], "host-repository");
}

/// An imported BOM absent from the tree is resolved as a parent is.
#[tokio::test]
async fn us4_an_absent_imported_bom_is_resolved() {
    let server = deps_dev(&[("waybill-fixture-bom", 200)]).await;
    let s = scan_online("online-bom", &server, &[], None);
    let a = by_purl(&s.cdx, &format!("{STARTER_A}@4.0.0"));
    assert_eq!(management_source(a).unwrap()[0]["from"], "org.waybill.fixture:waybill-fixture-bom:2.0.0");
}

/// Spec 1986 (#2116, FR-005): offline, an absent imported BOM's C151 names
/// the BOM and why it stayed unresolved, as an absent parent's does.
#[test]
fn spec1986_offline_an_absent_bom_is_named() {
    let s = scan("online-bom");
    assert_eq!(
        reason(&s, STARTER_A),
        "no <version> in pom.xml; managed versions from the imported BOM org.waybill.fixture:waybill-fixture-bom:2.0.0 \
         are unknown (the BOM is not in the scan root; deps.dev was not asked)"
    );
}

/// Spec 1986 (#2116): online, a BOM deps.dev does not know, or whose lookup
/// fails, is named with that outcome.
#[tokio::test]
async fn spec1986_online_a_bom_deps_dev_cannot_supply_is_named() {
    for (status, why) in [(404u16, "deps.dev does not know it"), (500, "the deps.dev lookup failed")] {
        let server = deps_dev(&[("waybill-fixture-bom", status)]).await;
        let s = scan_online("online-bom", &server, &[], None);
        let r = reason(&s, STARTER_A);
        assert!(r.contains("the imported BOM org.waybill.fixture:waybill-fixture-bom:2.0.0"), "{status}: {r}");
        assert!(r.ends_with(&format!("(the BOM is not in the scan root; {why})")), "{status}: {r}");
    }
}

/// Spec 1986 (#2116): an absent parent decides first, so its text stays.
#[test]
fn spec1986_an_absent_parent_keeps_its_text_beside_an_absent_bom() {
    let s = scan("bom-and-parent");
    let r = reason(&s, STARTER_A);
    assert!(r.contains("managed versions beyond org.waybill.fixture:waybill-fixture-corp-parent:3.0.0"), "{r}");
    assert!(!r.contains("imported BOM"), "{r}");
}

const HASHED: &str = "pkg:maven/org.waybill.fixture.ext/waybill-fixture-hashed@1.0.0";
const HASHED_JAR: &str = "org/waybill/fixture/ext/waybill-fixture-hashed/1.0.0/waybill-fixture-hashed-1.0.0.jar";

/// Spec 1986 (#2117): a `HOME` whose repository holds the hashed
/// dependency's POM, sidecar (`2222…`) and JAR.
fn hash_home() -> tempfile::TempDir {
    let home = tempfile::tempdir().unwrap();
    let repo = home.path().join(".m2/repository");
    copy_tree(&fixture("host-hash-repo"), &repo);
    write_jar(&repo.join(HASHED_JAR), &[manifest()]);
    home
}

fn hash_algs(c: &Value) -> BTreeSet<String> {
    c["hashes"].as_array().into_iter().flatten().filter_map(|h| h["alg"].as_str().map(str::to_string)).collect()
}

fn sha1_of(c: &Value) -> Option<String> {
    c["hashes"].as_array()?.iter().find(|h| h["alg"] == "SHA-1")?["content"].as_str().map(str::to_string)
}

/// Spec 1986 (#2117, FR-006): with the flag, hashes from the host's
/// repository are kept and recorded as the host's, by the JAR's
/// repository-relative path, in all three formats; without it, none.
#[test]
fn spec1986_hashes_from_the_hosts_repository_are_recorded() {
    let home = hash_home();
    let on = scan_with("host-hash", Opts { args: &["--maven-host-repository"], home: Some(home.path()), ..Opts::default() });
    let c = by_purl(&on.cdx, HASHED);
    assert_eq!(hash_algs(c), BTreeSet::from(["SHA-1".to_string(), "SHA-256".to_string()]));
    // Spec 1987 (#2121): the walk read the host's POM, and under the flag its
    // dependency list (empty) is the component's, recorded as the host's; so
    // its list is read. (Spec 1986 had it `unknown`: no edge reached the
    // document from a host POM.)
    let r = c["bom-ref"].as_str().unwrap();
    let claims: Vec<&str> = on.cdx["compositions"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|rec| rec["dependencies"].as_array().is_some_and(|d| d.iter().any(|x| x == r)))
        .filter_map(|rec| rec["aggregate"].as_str())
        .collect();
    assert_eq!(claims, ["complete"]);
    assert_eq!(
        management_source(c),
        Some(serde_json::json!([
            {"source": "host-repository", "from": HASHED_JAR, "decided": ["hashes"]},
            {"source": "host-repository", "from": HASHED_JAR.replace(".jar", ".pom"), "decided": ["dependencies"]}
        ]))
    );
    let canonical = home.path().canonicalize().unwrap();
    for (format, doc) in [("CycloneDX", &on.cdx), ("SPDX 2.3", &on.spdx2), ("SPDX 3", &on.spdx3)] {
        let text = doc.to_string();
        assert!(text.contains("waybill:management-source") && text.contains(HASHED_JAR), "{format}: no C345");
        for p in [home.path(), canonical.as_path()] {
            assert!(!text.contains(p.to_str().unwrap()), "{format} holds a host path");
        }
    }
    let off = scan_with("host-hash", Opts { home: Some(home.path()), ..Opts::default() });
    let c = by_purl(&off.cdx, HASHED);
    assert!(hash_algs(c).is_empty(), "without the flag: {:?}", hash_algs(c));
    assert_eq!(management_source(c), None);
}

/// Spec 1986 (#2117): a JAR in the tree's own repository carries no host
/// record, with or without the flag.
#[test]
fn spec1986_hashes_from_the_trees_repository_are_not_the_hosts() {
    let home = hash_home();
    let s = scan_with("tree-hash", Opts { args: &["--maven-host-repository"], home: Some(home.path()), ..Opts::default() });
    let c = by_purl(&s.cdx, HASHED);
    assert_eq!(sha1_of(c).as_deref(), Some("3333333333333333333333333333333333333333"));
    assert_eq!(management_source(c), None);
}

/// Spec 1986 (#2117, research R7): a sidecar in the tree is not paired with
/// the host's JAR; the sidecar and the JAR come from one repository.
#[test]
fn spec1986_a_sidecar_and_its_jar_come_from_one_repository() {
    let home = hash_home();
    let s = scan_with("mixed-hash", Opts { args: &["--maven-host-repository"], home: Some(home.path()), ..Opts::default() });
    let c = by_purl(&s.cdx, HASHED);
    assert_eq!(sha1_of(c).as_deref(), Some("2222222222222222222222222222222222222222"), "{:?}", c["hashes"]);
    assert_eq!(management_source(c).unwrap()[0]["decided"], serde_json::json!(["hashes"]));
}

// ---------------------------------------------------------------------
// US5: root-only keeps a reactor's modules (FR-010)
// ---------------------------------------------------------------------

fn completeness_reason(s: &Scan) -> String {
    doc_prop(&s.cdx, "waybill:graph-completeness-reason").unwrap_or_default().to_string()
}

/// The module the root `pom.xml` lists, and its dependency, are kept.
#[test]
fn us5_root_only_keeps_a_reactors_module() {
    let s = scan_with("reactor", Opts { args: &["--project-discovery=root-only"], ..Opts::default() });
    let all = purls(&s.cdx);
    assert!(all.contains(&fix("waybill-fixture-app", "1.0.0")), "{all:?}");
    assert!(all.contains(&ext("waybill-fixture-x", "1.4.19")), "{all:?}");
    assert!(!completeness_reason(&s).contains("project-discovery-scope"), "{}", completeness_reason(&s));
}

/// Modules of modules are kept; a pom.xml no `<modules>` reaches is
/// dropped and recorded, as before.
#[test]
fn us5_root_only_keeps_modules_of_modules_and_drops_the_unlisted() {
    let s = scan_with("reactor-nested", Opts { args: &["--project-discovery=root-only"], ..Opts::default() });
    let all = purls(&s.cdx);
    for kept in [fix("waybill-fixture-app", "1.0.0"), fix("waybill-fixture-core", "1.0.0")] {
        assert!(all.contains(&kept), "{kept}: {all:?}");
    }
    for dep in ["rootdep", "appdep", "coredep"] {
        assert!(all.contains(&ext(&format!("waybill-fixture-{dep}"), "1.0.0")), "{dep}: {all:?}");
    }
    assert!(!all.contains(&fix("waybill-fixture-tools", "1.0.0")), "{all:?}");
    assert!(!all.contains(&ext("waybill-fixture-toolsdep", "1.0.0")), "{all:?}");
    assert!(
        completeness_reason(&s).contains("project-discovery-scope: 1 project(s) dropped from maven"),
        "{}",
        completeness_reason(&s)
    );

    // Control, the flag removed: default discovery keeps the unlisted
    // project and records no drop. (Spec 2022: `every_tree_scans` was the
    // only default scan of this tree; the control asserts what it implied.)
    let d = scan("reactor-nested");
    let all = purls(&d.cdx);
    assert!(all.contains(&fix("waybill-fixture-tools", "1.0.0")), "{all:?}");
    assert!(all.contains(&fix("waybill-fixture-app", "1.0.0")), "{all:?}");
    assert!(!completeness_reason(&d).contains("project-discovery-scope"), "{}", completeness_reason(&d));
}

/// Unchanged: `strict` ignores `<modules>`.
#[test]
fn us5_strict_drops_a_reactors_module() {
    let s = scan_with("reactor", Opts { args: &["--project-discovery=strict"], ..Opts::default() });
    assert!(!purls(&s.cdx).contains(&fix("waybill-fixture-app", "1.0.0")), "{:?}", purls(&s.cdx));
}

// ---------------------------------------------------------------------
// US6: a JAR the Maven reader identifies is one component (FR-011)
// ---------------------------------------------------------------------

fn source_files(c: &Value) -> Vec<String> {
    prop(c, "waybill:source-files").map(|v| serde_json::from_str(v).unwrap()).unwrap_or_default()
}

fn generic_jars(cdx: &Value) -> BTreeSet<String> {
    purls(cdx).into_iter().filter(|p| p.starts_with("pkg:generic/") && p.ends_with(".jar")).collect()
}

/// A repository JAR is cited by its component and is not also a file; one
/// no POM identifies is still a file. `library` (test scope, no longer
/// walked) is still identified by the walk over the repository itself, which
/// cites its JAR rather than the scan root's absolute path.
fn us6_a_repository_jar_is_its_components(s: &Scan) {
    let repo = format!("root/.m2/repository/{}", X.replace('.', "/"));
    for (a, v) in [("waybill-fixture-unit", "4.13.2"), ("waybill-fixture-core", "1.3"), ("waybill-fixture-library", "1.3")] {
        let c = by_purl(&s.cdx, &ext(a, v));
        let jar = format!("{repo}/{a}/{v}/{a}-{v}.jar");
        assert!(source_files(c).contains(&jar), "{a}: {:?}", source_files(c));
    }
    assert_eq!(generic_jars(&s.cdx), BTreeSet::from(["pkg:generic/waybill-fixture-orphan-1.0.jar".to_string()]));
    let root = s._dir.path().canonicalize().unwrap();
    for doc in [&s.cdx, &s.spdx2, &s.spdx3] {
        let text = doc.to_string();
        for p in [s._dir.path(), root.as_path()] {
            let p = p.to_str().unwrap().trim_start_matches('/');
            assert!(!text.contains(p), "a document holds the scan root's path");
        }
    }
}

/// Spec 2022: the checks above, each formerly its own test scanning `junit-shaped`,
/// run against one scan; a failure names every check that failed.
#[test]
fn the_junit_shaped_scan_passes_every_check() {
    let s = scan("junit-shaped");
    crate::common::checks::run(
        &s,
        &[
            ("us1_a_junit_shaped_dependency_keeps_its_compile_dependency_only", us1_a_junit_shaped_dependency_keeps_its_compile_dependency_only),
            ("us6_a_repository_jar_is_its_components", us6_a_repository_jar_is_its_components),
        ],
    );
}

/// A JAR identified by its `pom.properties` is one component.
#[test]
fn us6_a_jar_identified_by_its_pom_properties_is_one_component() {
    let s = scan("jar-app");
    assert!(purls(&s.cdx).contains("pkg:maven/invalid.example.waybill/waybill-fixture-free@1.0.0"), "{:?}", purls(&s.cdx));
    assert!(generic_jars(&s.cdx).is_empty(), "{:?}", generic_jars(&s.cdx));
}
