//! Spec 1987: a JVM project's document depends only on its tree unless the
//! operator opts in to a host repository; what the host contributes is
//! recorded as the host's; and a dependency list the scan read reaches the
//! document as edges (#2120, #2121, #2122).
//!
//! Each tree is under `tests/fixtures/jvm_host_reads/`, with synthetic
//! `waybill-fixture-*` names. A scan copies the tree, and any home directory it
//! uses, to a temporary directory, writes the JARs the tree needs there (no
//! binary is committed), and scans it offline with no host repository
//! variables set.
#![allow(clippy::unwrap_used)]

use crate::common;

use std::collections::BTreeSet;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

const X: &str = "org.waybill.fixture.ext";
const DEP: &str = "pkg:maven/org.waybill.fixture.ext/waybill-fixture-dep@1.0.0";
const LEAF: &str = "pkg:maven/org.waybill.fixture.ext/waybill-fixture-leaf@1.0.0";
const CHILD: &str = "pkg:maven/org.waybill.fixture.ext/waybill-fixture-child@1.0.0";
const APP: &str = "pkg:generic/waybill-fixture-app";
const SOURCE: &str = "waybill:management-source";

struct Scan {
    cdx: Value,
    spdx2: Value,
    spdx3: Value,
    /// The three documents normalized for comparison (run-scoped fields and
    /// the scan root's path masked).
    normalized: [String; 3],
    /// Keeps the scanned copy alive.
    _dir: tempfile::TempDir,
}

/// Which home a scan uses, and how.
#[derive(Clone, Copy)]
enum Home {
    /// An empty `HOME`.
    Empty,
    /// `HOME` is a copy of this fixture directory.
    Copy(&'static str),
    /// An empty `HOME`, with `GRADLE_USER_HOME` at the copy's `.gradle`.
    GradleUserDir(&'static str),
    /// An empty `HOME`, with `WAYBILL_TEST_GRADLE_CACHE` at the copy's
    /// `files-2.1`.
    TestOverride(&'static str),
}

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/jvm_host_reads").join(name)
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

/// A JAR beside its POM in the repository at `repo`.
fn repository_jar(repo: &Path, a: &str) {
    let dir = repo.join(X.replace('.', "/")).join(a).join("1.0.0");
    write_jar(&dir.join(format!("{a}-1.0.0.jar")));
}

/// The JARs each tree (or home) needs, written into its copy.
fn write_jars(name: &str, root: &Path) {
    let tree_repo = root.join("root/.m2/repository");
    match name {
        "maven-tree-with-jar" => {
            repository_jar(&tree_repo, "waybill-fixture-dep");
            repository_jar(&tree_repo, "waybill-fixture-child");
        }
        "maven-tree-pom-no-jar" => repository_jar(&tree_repo, "waybill-fixture-child"),
        "maven-home" => {
            let host_repo = root.join(".m2/repository");
            repository_jar(&host_repo, "waybill-fixture-dep");
            repository_jar(&host_repo, "waybill-fixture-child");
        }
        _ => {}
    }
}

fn scan(tree: &str, home: Home, args: &[&str]) -> Scan {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("t");
    copy_tree(&fixture(tree), &root);
    write_jars(tree, &root);
    let empty = dir.path().join("home");
    std::fs::create_dir_all(&empty).unwrap();
    let copied = |name: &str| {
        let h = dir.path().join("host");
        copy_tree(&fixture(name), &h);
        write_jars(name, &h);
        h
    };
    let out = dir.path().join("out");
    std::fs::create_dir_all(&out).unwrap();
    let paths = ["o.cdx.json", "o.spdx.json", "o.spdx3.json"].map(|f| out.join(f));
    let mut cmd = Command::new(common::bin());
    for var in ["GRADLE_USER_HOME", "M2_REPO", "MAVEN_HOME", "CARGO_HOME", "WAYBILL_TEST_GRADLE_CACHE"] {
        cmd.env_remove(var);
    }
    cmd.env("HOME", &empty)
        .env("WAYBILL_DEPS_DEV_NO_CACHE", "1")
        .env("WAYBILL_FIXED_TIMESTAMP", "2026-01-01T00:00:00Z")
        .env("NO_COLOR", "1");
    match home {
        Home::Empty => {}
        Home::Copy(name) => {
            cmd.env("HOME", copied(name));
        }
        Home::GradleUserDir(name) => {
            cmd.env("GRADLE_USER_HOME", copied(name).join(".gradle"));
        }
        Home::TestOverride(name) => {
            cmd.env("WAYBILL_TEST_GRADLE_CACHE", copied(name).join(".gradle/caches/modules-2/files-2.1"));
        }
    }
    cmd.args(["--offline", "sbom", "scan", "--path"])
        .arg(&root)
        .args(["--no-deep-hash", "--format", "cyclonedx-json,spdx-2.3-json,spdx-3-json"])
        .arg("--output")
        .arg(format!("cyclonedx-json={}", paths[0].display()))
        .arg("--output")
        .arg(format!("spdx-2.3-json={}", paths[1].display()))
        .arg("--output")
        .arg(format!("spdx-3-json={}", paths[2].display()))
        .args(args);
    let o = cmd.output().unwrap();
    let stderr = String::from_utf8_lossy(&o.stderr).into_owned();
    assert!(o.status.success(), "scan of {tree} failed: {stderr}");
    let raw = paths.clone().map(|p| std::fs::read_to_string(p).unwrap());
    let normalized = [
        common::normalize::normalize_cdx_for_golden(&raw[0], &root),
        common::normalize::normalize_spdx23_for_golden(&raw[1], &root),
        common::normalize::normalize_spdx3_for_golden(&raw[2], &root),
    ];
    let parse = |s: &str| -> Value { serde_json::from_str(s).unwrap() };
    let s = Scan { cdx: parse(&raw[0]), spdx2: parse(&raw[1]), spdx3: parse(&raw[2]), normalized, _dir: dir };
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

fn bare(p: &str) -> String {
    p.split('?').next().unwrap().to_string()
}

fn purls(cdx: &Value) -> BTreeSet<String> {
    components(cdx).into_iter().filter_map(|c| c["purl"].as_str().map(bare)).collect()
}

fn find<'a>(cdx: &'a Value, purl: &str) -> Option<&'a Value> {
    components(cdx).into_iter().find(|c| c["purl"].as_str().is_some_and(|p| bare(p) == purl))
}

fn by_purl<'a>(cdx: &'a Value, purl: &str) -> &'a Value {
    find(cdx, purl).unwrap_or_else(|| panic!("{purl}: {:?}", purls(cdx)))
}

/// Every edge, as `(from purl, to purl)`.
fn all_edges(cdx: &Value) -> BTreeSet<(String, String)> {
    let refs: std::collections::HashMap<&str, String> = components(cdx)
        .into_iter()
        .filter_map(|c| Some((c["bom-ref"].as_str()?, bare(c["purl"].as_str()?))))
        .collect();
    let name = |r: &str| refs.get(r).cloned().unwrap_or_else(|| r.to_string());
    cdx["dependencies"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|d| {
            let from = name(d["ref"].as_str().unwrap_or_default());
            d["dependsOn"].as_array().into_iter().flatten().filter_map(move |t| Some((from.clone(), t.as_str()?.to_string())))
        })
        .map(|(f, t)| (f, name(&t)))
        .collect()
}

fn edges_from(cdx: &Value, purl: &str) -> BTreeSet<String> {
    all_edges(cdx).into_iter().filter(|(f, _)| f == purl).map(|(_, t)| t).collect()
}

fn prop<'a>(c: &'a Value, key: &str) -> Option<&'a str> {
    c["properties"].as_array()?.iter().find(|p| p["name"] == key)?["value"].as_str()
}

fn doc_prop<'a>(cdx: &'a Value, key: &str) -> Option<&'a str> {
    prop(&cdx["metadata"], key)
}

fn record(cdx: &Value, purl: &str) -> Value {
    prop(by_purl(cdx, purl), SOURCE).map(|v| serde_json::from_str(v).unwrap()).unwrap_or(Value::Null)
}

/// The aggregate of the dependencies record that lists `purl`.
fn deps_claim<'a>(cdx: &'a Value, purl: &str) -> Option<&'a str> {
    let r = by_purl(cdx, purl)["bom-ref"].as_str()?;
    cdx["compositions"]
        .as_array()?
        .iter()
        .find(|c| c["dependencies"].as_array().is_some_and(|d| d.iter().any(|x| x == r)))?["aggregate"]
        .as_str()
}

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

fn assert_same_documents(a: &Scan, b: &Scan, what: &str) {
    for (i, format) in ["CycloneDX", "SPDX 2.3", "SPDX 3"].iter().enumerate() {
        assert_eq!(a.normalized[i], b.normalized[i], "{what}: the {format} documents differ");
    }
}

// ---------------------------------------------------------------------------
// User Story 1: a default Gradle scan gives one document per commit (FR-001,
// FR-002).
// ---------------------------------------------------------------------------

/// T007: without `--gradle-host-cache`, no location of the host's Gradle cache
/// changes the document, in any format.
fn us1_default_gradle_scan_reads_no_host_cache(d: &DefaultScans) {
    let empty = &d.empty;
    assert_same_documents(&d.copy, empty, "HOME with a Gradle cache");
    for (home, what) in [
        (Home::GradleUserDir("gradle-home"), "GRADLE_USER_HOME"),
        (Home::TestOverride("gradle-home"), "WAYBILL_TEST_GRADLE_CACHE alone"),
    ] {
        assert_same_documents(&scan("gradle-tree", home, &[]), empty, what);
    }
    let c = &empty.cdx;
    assert!(find(c, LEAF).is_none(), "{:?}", purls(c));
    assert_eq!(edges_from(c, APP), BTreeSet::from([DEP.to_string()]));
    assert_eq!(prop(by_purl(c, DEP), "waybill:sbom-tier"), Some("design"));
    assert_eq!(doc_prop(c, "waybill:graph-completeness"), Some("partial"));
    assert!(prop(by_purl(c, DEP), "waybill:cache-freshness").is_none());
}

// ---------------------------------------------------------------------------
// User Story 2: with `--gradle-host-cache`, the cache only adds, and what it
// adds is recorded (FR-003, FR-005).
// ---------------------------------------------------------------------------

const DEP_POM: &str = "org.waybill.fixture.ext/waybill-fixture-dep/1.0.0/0000000000000000000000000000000000000000/waybill-fixture-dep-1.0.0.pom";
const LEAF_POM: &str = "org.waybill.fixture.ext/waybill-fixture-leaf/1.0.0/1111111111111111111111111111111111111111/waybill-fixture-leaf-1.0.0.pom";

/// The C345 element a cached POM gives.
fn cache_record(from: &str) -> Value {
    serde_json::json!([{"source": "gradle-cache", "from": from, "decided": ["dependencies"]}])
}

/// T011: the opt-in's document is the static tier's, plus the cache's edges and
/// components, each recorded with a path relative to the cache.
fn us2_the_opt_in_adds_and_records(d: &DefaultScans) {
    let plain = &d.copy;
    let s = scan("gradle-tree", Home::Copy("gradle-home"), &["--gradle-host-cache"]);
    let c = &s.cdx;
    assert_eq!(edges_from(c, APP), BTreeSet::from([DEP.to_string()]), "the project component keeps its edge");
    assert_eq!(edges_from(c, DEP), BTreeSet::from([LEAF.to_string()]));
    let dep = by_purl(c, DEP);
    assert_eq!(prop(dep, "waybill:sbom-tier"), Some("design"), "a declaration keeps its tier");
    assert_eq!(prop(dep, "waybill:gradle-subproject-tier"), Some("static"));
    assert!(prop(dep, "waybill:cache-freshness").is_some());
    assert_eq!(record(c, DEP), cache_record(DEP_POM));
    let leaf = by_purl(c, LEAF);
    assert_eq!(prop(leaf, "waybill:source-type"), Some("transitive"));
    assert_eq!(prop(leaf, "waybill:gradle-subproject-tier"), Some("cache"));
    assert_eq!(record(c, LEAF), cache_record(LEAF_POM));
    assert_eq!(doc_prop(c, "waybill:graph-completeness"), Some("partial"), "the declarations stay design tier");
    // Only adds: every component and edge of the document without the flag.
    assert!(purls(&plain.cdx).is_subset(&purls(c)), "{:?} not within {:?}", purls(&plain.cdx), purls(c));
    assert!(all_edges(&plain.cdx).is_subset(&all_edges(c)));
    // No absolute host path, in any format.
    for (i, raw) in [&s.cdx, &s.spdx2, &s.spdx3].iter().enumerate() {
        let text = raw.to_string();
        assert!(!text.contains(".gradle/caches"), "format {i} names the host's cache directory");
    }
}

/// Default scans of `gradle-tree`: with an empty `HOME`, and with `HOME` a
/// copy of `gradle-home`.
struct DefaultScans {
    empty: Scan,
    copy: Scan,
}

/// Spec 2022: US1 and US2's T011, each formerly its own test running the
/// default scan of `gradle-tree` with `HOME` a copy of `gradle-home`, share
/// one; a failure names every check that failed.
#[test]
fn the_default_gradle_scans_pass_every_check() {
    let d = DefaultScans {
        empty: scan("gradle-tree", Home::Empty, &[]),
        copy: scan("gradle-tree", Home::Copy("gradle-home"), &[]),
    };
    crate::common::checks::run(
        &d,
        &[
            ("us1_default_gradle_scan_reads_no_host_cache", us1_default_gradle_scan_reads_no_host_cache),
            ("us2_the_opt_in_adds_and_records", us2_the_opt_in_adds_and_records),
        ],
    );
}

/// T011: the static tier's C341 records survive the opt-in.
#[test]
fn us2_the_opt_in_keeps_unread_declarations() {
    let plain = scan("gradle-tree-unnamed", Home::Copy("gradle-home"), &[]);
    let s = scan("gradle-tree-unnamed", Home::Copy("gradle-home"), &["--gradle-host-cache"]);
    let unnamed = doc_prop(&plain.cdx, "waybill:unnamed-declarations");
    assert!(unnamed.is_some_and(|u| u.contains("libs.waybill.fixture.missing")), "precondition: {unnamed:?}");
    assert_eq!(doc_prop(&s.cdx, "waybill:unnamed-declarations"), unnamed);
    assert!(find(&s.cdx, LEAF).is_some(), "precondition: the cache was read");
}

// ---------------------------------------------------------------------------
// User Story 3: a dependency list the scan read reaches the document as edges
// (FR-004, FR-006–FR-008).
// ---------------------------------------------------------------------------

const DEP_REPO_POM: &str = "org/waybill/fixture/ext/waybill-fixture-dep/1.0.0/waybill-fixture-dep-1.0.0.pom";
const CHILD_REPO_POM: &str = "org/waybill/fixture/ext/waybill-fixture-child/1.0.0/waybill-fixture-child-1.0.0.pom";

fn host_record(from: &str) -> Value {
    serde_json::json!([{"source": "host-repository", "from": from, "decided": ["dependencies"]}])
}

/// T016 (#2122): a POM read in the tree gives its declarer edges without its
/// JAR, and the claim is `complete`; the JAR-present control is unchanged.
#[test]
fn us3_a_pom_in_the_tree_gives_edges_without_its_jar() {
    for tree in ["maven-tree-pom-no-jar", "maven-tree-with-jar"] {
        let s = scan(tree, Home::Empty, &[]);
        assert_eq!(edges_from(&s.cdx, DEP), BTreeSet::from([CHILD.to_string()]), "{tree}");
        assert_eq!(deps_claim(&s.cdx, DEP), Some("complete"), "{tree}");
        assert_eq!(record(&s.cdx, DEP), Value::Null, "{tree}: a tree POM is not the host's");
    }
}

/// T016 (#2121): with `--maven-host-repository`, a host POM gives its declarer
/// edges; the coordinate it names is emitted (a directory scan is manifest
/// scope); both carry a record naming their POM.
#[test]
fn us3_a_host_pom_gives_edges_under_the_flag() {
    let s = scan("maven-host", Home::Copy("maven-home"), &["--maven-host-repository"]);
    assert_eq!(edges_from(&s.cdx, DEP), BTreeSet::from([CHILD.to_string()]));
    // Each also has spec 1986's `hashes` element, for its JAR on the host.
    for (purl, pom) in [(DEP, DEP_REPO_POM), (CHILD, CHILD_REPO_POM)] {
        let r = record(&s.cdx, purl);
        assert!(r.as_array().is_some_and(|a| a.iter().any(|e| e == &host_record(pom)[0])), "{purl}: {r}");
    }
    assert_eq!(deps_claim(&s.cdx, DEP), Some("complete"));
}

/// T016: without the flag, the host's repository is not read (spec 1985).
#[test]
fn us3_without_the_flag_a_host_pom_gives_nothing() {
    let s = scan("maven-host", Home::Copy("maven-home"), &[]);
    assert_same_documents(&s, &scan("maven-host", Home::Empty, &[]), "HOME with a Maven repository");
    assert!(find(&s.cdx, CHILD).is_none());
    assert!(edges_from(&s.cdx, DEP).is_empty());
    assert_eq!(deps_claim(&s.cdx, DEP), Some("unknown"));
}
