//! Spec 1986: a document claims only the dependency information the scan
//! read, and says where what it holds came from (#2115, #2116, #2117).
//!
//! Each tree is under `tests/fixtures/dependency_claims/`, with synthetic
//! `waybill-fixture-*` names: one dependency per tree, as in the spec's probes
//! (`specs/1986-dependency-claims/measurements/`). A scan copies the tree to a
//! temporary directory, writes any JAR it needs there (no binary is
//! committed), and scans it offline with an empty `HOME`.
#![allow(clippy::unwrap_used)]

use crate::common;

use std::collections::BTreeSet;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

struct Scan {
    cdx: Value,
    spdx2: Value,
    spdx3: Value,
    stderr: String,
    _dir: tempfile::TempDir,
}

/// How a test scans: offline by default, with an empty `HOME`.
#[derive(Default)]
struct Opts<'a> {
    online: bool,
    args: &'a [&'a str],
    env: &'a [(&'a str, &'a str)],
    /// Scan this subdirectory of the tree instead of its top.
    subdir: Option<&'a str>,
}

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/dependency_claims").join(name)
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

fn write_jar(path: &Path) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let file = std::fs::File::create(path).unwrap();
    let mut zip = zip::ZipWriter::new(file);
    let opts = zip::write::FileOptions::default().compression_method(zip::CompressionMethod::Stored);
    zip.start_file("META-INF/MANIFEST.MF", opts).unwrap();
    zip.write_all(b"Manifest-Version: 1.0\n").unwrap();
    zip.finish().unwrap();
}

/// The JARs a tree needs, written into its copy.
fn write_jars(name: &str, root: &Path) {
    if name == "maven-in-tree-repo" {
        write_jar(
            &root.join("root/.m2/repository/org/waybill/fixture/ext/waybill-fixture-dep/1.0.0/waybill-fixture-dep-1.0.0.jar"),
        );
    }
}

fn scan(name: &str) -> Scan {
    scan_with(name, Opts::default())
}

fn scan_with(name: &str, opts: Opts) -> Scan {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("t");
    copy_tree(&fixture(name), &root);
    write_jars(name, &root);
    let target = opts.subdir.map_or(root.clone(), |s| root.join(s));
    let out = dir.path().join("out");
    std::fs::create_dir_all(&out).unwrap();
    let home = dir.path().join("home");
    std::fs::create_dir_all(&home).unwrap();
    let paths = ["o.cdx.json", "o.spdx.json", "o.spdx3.json"].map(|f| out.join(f));
    let mut cmd = Command::new(common::bin());
    cmd.env("HOME", &home)
        .env("GOMODCACHE", home.join("gomod"))
        .env("GOPATH", home.join("gopath"))
        .env_remove("M2_REPO")
        .env_remove("MAVEN_HOME")
        .env_remove("GRADLE_USER_HOME")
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
        .arg(&target)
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
    for p in &paths {
        // Research R1: the mark is internal and never emitted.
        let text = std::fs::read_to_string(p).unwrap();
        assert!(!text.contains("waybill:dependencies-unread"), "{name}: the internal mark in {}", p.display());
    }
    let read = |p: &Path| -> Value { serde_json::from_slice(&std::fs::read(p).unwrap()).unwrap() };
    Scan { cdx: read(&paths[0]), spdx2: read(&paths[1]), spdx3: read(&paths[2]), stderr, _dir: dir }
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

/// The `bom-ref` of the one component whose package URL is `purl`
/// (qualifiers ignored).
fn ref_of(cdx: &Value, purl: &str) -> String {
    let found: BTreeSet<&str> = components(cdx)
        .into_iter()
        .filter(|c| c["purl"].as_str().is_some_and(|p| p.split('?').next() == Some(purl)))
        .filter_map(|c| c["bom-ref"].as_str())
        .collect();
    assert_eq!(found.len(), 1, "{purl}: {:?}", purls(cdx));
    found.into_iter().next().unwrap().to_string()
}

/// The aggregates of the `compositions[]` records whose `dependencies` list
/// `purl`'s component, sorted.
fn deps_claims(cdx: &Value, purl: &str) -> Vec<String> {
    let r = ref_of(cdx, purl);
    let mut out: Vec<String> = cdx["compositions"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|rec| rec["dependencies"].as_array().is_some_and(|d| d.iter().any(|x| x == r.as_str())))
        .filter_map(|rec| rec["aggregate"].as_str().map(str::to_string))
        .collect();
    out.sort();
    out
}

/// The aggregates of the records whose `dependencies` list the document's
/// own target (the root's claim).
fn root_claims(cdx: &Value) -> Vec<String> {
    let target = cdx["metadata"]["component"]["bom-ref"].as_str().unwrap().to_string();
    let mut out: Vec<String> = cdx["compositions"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|rec| rec["dependencies"].as_array().is_some_and(|d| d.iter().any(|x| x == target.as_str())))
        .filter_map(|rec| rec["aggregate"].as_str().map(str::to_string))
        .collect();
    out.sort();
    out
}

/// Whether SPDX 3 gives `purl`'s package a `dependsOn → NoAssertionElement`
/// with `completeness: noAssertion` (the "cannot determine" leaf).
fn spdx3_no_assertion(spdx3: &Value, purl: &str) -> bool {
    let graph = spdx3["@graph"].as_array().unwrap();
    let ids: BTreeSet<&str> = graph
        .iter()
        .filter(|e| e["software_packageUrl"].as_str().is_some_and(|p| p.split('?').next() == Some(purl)))
        .filter_map(|e| e["spdxId"].as_str())
        .collect();
    assert!(!ids.is_empty(), "{purl} is not an SPDX 3 package");
    graph.iter().any(|e| {
        e["type"] == "Relationship"
            && e["relationshipType"] == "dependsOn"
            && e["from"].as_str().is_some_and(|f| ids.contains(f))
            && e["to"] == serde_json::json!(["NoAssertionElement"])
            && e["completeness"] == "noAssertion"
    })
}

fn prop<'a>(c: &'a Value, key: &str) -> Option<&'a str> {
    c["properties"].as_array()?.iter().find(|p| p["name"] == key)?["value"].as_str()
}

fn doc_prop<'a>(cdx: &'a Value, key: &str) -> Option<&'a str> {
    prop(&cdx["metadata"], key)
}

/// C104 and C105.
fn completeness(cdx: &Value) -> (Option<&str>, Option<&str>) {
    (doc_prop(cdx, "waybill:graph-completeness"), doc_prop(cdx, "waybill:graph-completeness-reason"))
}

/// C341's records as `(file, declaration, reason)`.
fn unnamed(cdx: &Value) -> Vec<(String, String, String)> {
    let Some(raw) = doc_prop(cdx, "waybill:unnamed-declarations") else { return Vec::new() };
    let v: Value = serde_json::from_str(raw).unwrap();
    v.as_array()
        .unwrap()
        .iter()
        .map(|r| {
            let s = |k: &str| r[k].as_str().unwrap().to_string();
            (s("file"), s("declaration"), s("reason"))
        })
        .collect()
}

/// T002's control: every tree scans, in all three formats. Spec 2022 D3:
/// the other tests in this file scan every tree but [`ONLY_HERE`], and each
/// scan asserts success and parses all three documents, so this test scans
/// only those. A tree no test names fails [`every_tree_is_named_by_a_test`].
const ONLY_HERE: &[&str] = &["flat-chart-lock", "flat-go-sum"];

#[test]
fn every_tree_scans() {
    for name in ONLY_HERE {
        let s = scan(name);
        assert!(s.cdx["compositions"].is_array(), "{name}");
        assert!(s.spdx2["packages"].is_array(), "{name}");
        assert!(s.spdx3["@graph"].is_array(), "{name}");
    }
}

/// Every fixture tree is scanned by some test: each directory's name is
/// quoted in this file (a test's literal, a table here, or [`ONLY_HERE`]).
#[test]
fn every_tree_is_named_by_a_test() {
    let source = include_str!("dependency_claims.rs");
    for entry in std::fs::read_dir(fixture("")).unwrap() {
        let name = entry.unwrap().file_name().into_string().unwrap();
        assert!(source.contains(&format!("\"{name}\"")), "the tree {name} is scanned by no test; add it to ONLY_HERE or a test");
    }
}

const DEP_MAVEN: &str = "pkg:maven/org.waybill.fixture.ext/waybill-fixture-dep@1.0.0";
const DEP_PYPI: &str = "pkg:pypi/waybill-fixture-dep@1.0.0";

/// Each tree whose one dependency's own list the scan cannot read, that
/// dependency's package URL, and the ecosystem C105 must name.
const UNREAD: &[(&str, &str, &str)] = &[
    ("maven-declared", DEP_MAVEN, "maven"),
    ("pip-requirements", DEP_PYPI, "pypi"),
    ("pip-pyproject", DEP_PYPI, "pypi"),
    ("nuget-reference", "pkg:nuget/WaybillFixture.Dep@1.0.0", "nuget"),
    ("bazel-dep", "pkg:bazel/waybill_fixture_dep@1.0.0", "bazel"),
    ("flat-pipfile-lock", DEP_PYPI, "pypi"),
    ("flat-pubspec-lock", "pkg:pub/waybill_fixture_dep@1.0.0", "pub"),
    ("flat-gradle-lockfile", DEP_MAVEN, "maven"),
    ("flat-conan-lock", "pkg:conan/waybill-fixture-dep@1.0.0", "conan"),
    ("flat-cabal-freeze", "pkg:hackage/waybill-fixture-dep@1.0.0", "hackage"),
    ("flat-stack-lock", "pkg:hackage/waybill-fixture-dep@1.0.0", "hackage"),
    ("flat-package-resolved", "pkg:swift/github.com/waybill-fixture/waybill-fixture-dep@1.0.0", "swift"),
];

/// Each tree whose dependency's own list was read (a lockfile that records
/// it, a compiled requirements file, installed metadata, a POM in the tree).
const READ: &[(&str, &str)] = &[
    ("pip-requirements-compiled", DEP_PYPI),
    ("pip-requirements-compiled", "pkg:pypi/waybill-fixture-leaf@2.0.0"),
    ("pip-pyproject-uv", DEP_PYPI),
    ("pip-dist-info", DEP_PYPI),
    ("nuget-lock", "pkg:nuget/WaybillFixture.Dep@1.0.0"),
    ("graph-nuget-lock", "pkg:nuget/WaybillFixture.Dep@1.0.0"),
    ("maven-in-tree-repo", DEP_MAVEN),
    ("graph-poetry-lock", DEP_PYPI),
    ("graph-uv-lock", DEP_PYPI),
    ("graph-yarn-lock", "pkg:npm/waybill-fixture-dep@1.0.0"),
    ("graph-composer-lock", "pkg:composer/waybill-fixture/dep@1.0.0"),
    ("graph-podfile-lock", "pkg:cocoapods/WaybillFixtureDep@1.0.0"),
    ("graph-mix-lock", "pkg:hex/waybill_fixture_dep@1.0.0"),
    ("ctl-npm-lock", "pkg:npm/waybill-fixture-dep@1.0.0"),
    ("cargo-locked", "pkg:cargo/waybill-fixture-dep@1.0.0"),
    ("gem-locked", "pkg:gem/waybill-fixture-dep@1.0.0"),
];

/// US1 scenarios 1–3 (FR-001, FR-002): the dependency's claim is `unknown`
/// in CycloneDX, SPDX 3 cannot determine it, and C105 names its ecosystem
/// under `transitive-edges-unresolvable`.
#[test]
fn us1_a_dependency_whose_list_was_not_read_is_unknown() {
    let mut problems = Vec::new();
    for (name, purl, eco) in UNREAD {
        let s = scan(name);
        let claims = deps_claims(&s.cdx, purl);
        if claims != ["unknown"] {
            problems.push(format!("{name}: {purl} claims {claims:?}"));
        }
        if !spdx3_no_assertion(&s.spdx3, purl) {
            problems.push(format!("{name}: SPDX 3 has no NoAssertionElement for {purl}"));
        }
        let (value, reason) = completeness(&s.cdx);
        let named = reason
            .and_then(|r| r.split("; ").find_map(|p| p.strip_prefix("transitive-edges-unresolvable: ")))
            .is_some_and(|list| list.split(", ").any(|e| e == *eco));
        if value != Some("partial") || !named {
            problems.push(format!("{name}: C104 {value:?}, C105 {reason:?}; want partial naming {eco}"));
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

/// US1 scenario 1: the project whose `pom.xml` was read keeps `complete`;
/// only the dependency changes (A1).
#[test]
fn us1_the_declaring_project_keeps_its_claim() {
    let s = scan("maven-declared");
    // The project is also the document's subject, so the root's record
    // lists it too.
    let claims = deps_claims(&s.cdx, "pkg:maven/org.waybill.fixture/waybill-fixture-app@1.0.0");
    assert!(!claims.is_empty() && claims.iter().all(|c| c == "complete"), "{claims:?}");
}

/// US1 scenario 4 (FR-003): every control keeps `complete`, with no
/// "cannot determine" leaf.
#[test]
fn us1_a_dependency_whose_list_was_read_stays_complete() {
    let mut problems = Vec::new();
    for (name, purl) in READ {
        let s = scan(name);
        let claims = deps_claims(&s.cdx, purl);
        if claims != ["complete"] {
            problems.push(format!("{name}: {purl} claims {claims:?}"));
        }
        if spdx3_no_assertion(&s.spdx3, purl) {
            problems.push(format!("{name}: SPDX 3 NoAssertionElement for {purl}"));
        }
        let (_, reason) = completeness(&s.cdx);
        if reason.is_some_and(|r| r.contains("transitive-edges-unresolvable")) {
            problems.push(format!("{name}: C105 {reason:?}"));
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

/// US2 scenarios 1–2 (FR-004): a lockless manifest's declaration is one C341
/// record with its reason, counted by `declarations-unread`; the document is
/// `partial`, and a project the scan emitted, the root, claims nothing
/// `complete`.
#[test]
fn us2_a_lockless_manifest_records_its_declarations() {
    /// (tree, subdirectory scanned, reader, file, declaration, reason)
    type Case<'a> = (&'a str, Option<&'a str>, &'a str, &'a str, &'a str, &'a str);
    let cases: &[Case] = &[
        ("cargo-lockless", None, "cargo", "Cargo.toml", "waybill-fixture-dep = \"=1.0.0\"", "cargo-lock-absent"),
        ("cargo-lock-outside", Some("member"), "cargo", "Cargo.toml", "waybill-fixture-dep = \"=1.0.0\"", "cargo-lock-absent"),
        ("gem-lockless", None, "gem", "Gemfile", "gem 'waybill-fixture-dep', '1.0.0'", "gem-lock-absent"),
        (
            "gemspec-lockless",
            None,
            "gem",
            "waybill-fixture-app.gemspec",
            "spec.add_dependency \"waybill-fixture-dep\", \"~> 1.0\"",
            "gem-lock-absent",
        ),
        (
            "swift-manifest",
            None,
            "swift",
            "Package.swift",
            "https://github.com/waybill-fixture/waybill-fixture-dep.git",
            "swift-resolved-absent",
        ),
    ];
    let mut problems = Vec::new();
    for (name, subdir, reader, file, declaration, reason) in cases {
        let s = scan_with(name, Opts { subdir: *subdir, ..Opts::default() });
        let want = vec![(file.to_string(), declaration.to_string(), reason.to_string())];
        if unnamed(&s.cdx) != want {
            problems.push(format!("{name}: C341 {:?}, want {want:?}", unnamed(&s.cdx)));
        }
        let (value, why) = completeness(&s.cdx);
        let counted = why.is_some_and(|r| r.contains(&format!("declarations-unread: 1 {reader}")));
        // Spec 1981's rule: `partial`, or `unknown` when the document has no
        // components (swift emits none without `Package.resolved`).
        let want = if *reader == "swift" { "unknown" } else { "partial" };
        if value != Some(want) || !counted {
            problems.push(format!("{name}: C104 {value:?}, C105 {why:?}"));
        }
        if *reader != "swift" && root_claims(&s.cdx).iter().any(|c| c == "complete") {
            problems.push(format!("{name}: the root still claims {:?}", root_claims(&s.cdx)));
        }
        if *reader == "swift" && !s.stderr.contains("Package.swift found without sibling Package.resolved") {
            problems.push(format!("{name}: the swift WARN is gone"));
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

/// US2 scenario 3: with a lockfile, nothing is recorded; a workspace member
/// the root's `Cargo.lock` governs records nothing either.
#[test]
fn us2_a_locked_manifest_records_nothing() {
    // `gemspec-in-bundle`: a gem a root `Gemfile.lock` lists under `PATH`,
    // as Rails' framework gems are (found on the quality corpus's
    // ruby-rails); the lock recorded its dependencies.
    // `cargo-lock-stale`: a sibling `Cargo.lock` governs the manifest though
    // it lists only the dependency, not the crate (mutation D02).
    for name in ["cargo-locked", "gem-locked", "cargo-workspace", "flat-package-resolved", "gemspec-in-bundle", "cargo-lock-stale"] {
        let s = scan(name);
        assert!(unnamed(&s.cdx).is_empty(), "{name}: {:?}", unnamed(&s.cdx));
        let (_, why) = completeness(&s.cdx);
        assert!(!why.is_some_and(|r| r.contains("declarations-unread")), "{name}: {why:?}");
    }
}

/// A JAR of `waybill-fixture-dep` 2.0.0 whose embedded POM declares `deps`
/// (artifactIds, version 1.0.0), beside a `gradle.lockfile` entry for 1.0.0:
/// the same package at another version, a source-tier twin that keeps the
/// older analyzed-tier rule from degrading the whole ecosystem.
fn gradle_lock_with_jar(deps: &[&str]) -> Scan {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("t");
    copy_tree(&fixture("gradle-lock-jar"), &root);
    let g = "org.waybill.fixture.ext";
    let pom = format!(
        "<project><modelVersion>4.0.0</modelVersion><groupId>{g}</groupId><artifactId>waybill-fixture-dep</artifactId>\
         <version>2.0.0</version><dependencies>{}</dependencies></project>",
        deps.iter()
            .map(|a| format!("<dependency><groupId>{g}</groupId><artifactId>{a}</artifactId><version>1.0.0</version></dependency>"))
            .collect::<String>()
    );
    let props = format!("groupId={g}\nartifactId=waybill-fixture-dep\nversion=2.0.0\n");
    let jar = root.join("libs/waybill-fixture-dep-2.0.0.jar");
    std::fs::create_dir_all(jar.parent().unwrap()).unwrap();
    let mut zip = zip::ZipWriter::new(std::fs::File::create(&jar).unwrap());
    let opts = zip::write::FileOptions::default().compression_method(zip::CompressionMethod::Stored);
    for (name, body) in [
        ("META-INF/MANIFEST.MF".to_string(), "Manifest-Version: 1.0\n".to_string()),
        (format!("META-INF/maven/{g}/waybill-fixture-dep/pom.xml"), pom),
        (format!("META-INF/maven/{g}/waybill-fixture-dep/pom.properties"), props),
    ] {
        zip.start_file(name, opts).unwrap();
        zip.write_all(body.as_bytes()).unwrap();
    }
    zip.finish().unwrap();
    let path = root.to_str().unwrap().to_string();
    let out = dir.path().join("o.cdx.json");
    let home = dir.path().join("home");
    std::fs::create_dir_all(&home).unwrap();
    let o = Command::new(common::bin())
        .env("HOME", &home)
        .env_remove("GRADLE_USER_HOME")
        .args(["--offline", "sbom", "scan", "--path", &path, "--no-deep-hash", "--format", "cyclonedx-json", "--output"])
        .arg(&out)
        .output()
        .unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let cdx: Value = serde_json::from_slice(&std::fs::read(&out).unwrap()).unwrap();
    Scan { cdx: cdx.clone(), spdx2: Value::Null, spdx3: Value::Null, stderr: String::new(), _dir: dir }
}

/// Research R2 (mutation R04): a JAR's embedded POM is a read list only when
/// every dependency it follows has an edge. A JAR whose POM names a
/// dependency with no JAR claims `unknown`; one whose POM names none claims
/// `complete`.
#[test]
fn a_jars_embedded_pom_is_read_only_when_every_dependency_has_an_edge() {
    let dropped = gradle_lock_with_jar(&["waybill-fixture-missing"]);
    let jar = "pkg:maven/org.waybill.fixture.ext/waybill-fixture-dep@2.0.0";
    assert_eq!(deps_claims(&dropped.cdx, jar), ["unknown"]);
    let whole = gradle_lock_with_jar(&[]);
    assert_eq!(deps_claims(&whole.cdx, jar), ["complete"]);
}
