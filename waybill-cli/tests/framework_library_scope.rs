//! Spec 1716 (#1893, #1896): a test framework's library shipped for the
//! test programs beside it, which nothing runtime uses and nothing owns, is
//! test payload, so the bundled framework nested in it can take test scope.
//!
//! Every expected file under `tests/fixtures/framework_library_scope/` was
//! first written at the branch head before any production change
//! (production equal to `299e6e5b`; `WAYBILL_UPDATE_FRAMEWORK_LIBRARY_SCOPE=1`).
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

use crate::common;
use crate::corpus_harness_195;

use std::path::{Path, PathBuf};
use std::process::Command;

use common::installed_lib::{elf_shared_lib, elf_shared_lib_with_dynsym, elf_with_dynamic};
use corpus_harness_195::layer2_golden::mask_nondeterministic;
use serde_json::Value;

const ET_EXEC: u16 = 2;
const ET_DYN: u16 = 3;
/// googletest's runner symbol, its flag help and its own `main` string, as
/// spec 1706's census measured them (`tests/test_runner_evidence.rs`).
const GTEST_RUNNER: &str = "_ZN7testing8UnitTest3RunEv";
const GTEST_HELP: &[u8] = b"This program contains tests written using Google Test. You can use the";
const GTEST_MAIN: &[u8] = b"Running main() from gtest_main.cc";
/// A compiled-source path under a FetchContent tree, so every binary
/// carrying it nests the bundled tree `waybill-fixture-gtest` (spec 1534).
const BUNDLED: &str = "/b/waybill-fixture-proj/_deps/waybill-fixture-gtest-src/src/gtest-all.cc";

const P: &str = "opt/waybill-fixture";
const D: &str = "share/waybill-fixture-r/fixture_tests";
const GT: &str = "libwaybill-fixture-gt.so.1.0";
const GT_MAIN: &str = "libwaybill-fixture-gt_main.so.1.0";

fn put(root: &Path, rel: &str, bytes: &[u8]) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, bytes).unwrap();
}

fn link(root: &Path, rel: &str, target: &str) {
    std::os::unix::fs::symlink(target, root.join(rel)).unwrap();
}

/// `.rodata`: `key` (so two files differ unless given one key), then each
/// string NUL-terminated.
fn rodata(key: &str, strings: &[&[u8]]) -> Vec<u8> {
    let mut r = format!("\0{key}\0").into_bytes();
    for s in strings {
        r.extend_from_slice(s);
        r.push(0);
    }
    r
}

/// A test program: spec 1706 scopes it by googletest's help string.
fn test_program(root: &Path, rel: &str, strings: &[&str]) {
    let mut all: Vec<&[u8]> = vec![GTEST_HELP];
    all.extend(strings.iter().map(|s| s.as_bytes()));
    put(root, rel, &elf_with_dynamic(ET_EXEC, None, &[], &[], &rodata(rel, &all)));
}

/// A program no rule scopes.
fn program(root: &Path, rel: &str, strings: &[&str]) {
    let all: Vec<&[u8]> = strings.iter().map(|s| s.as_bytes()).collect();
    put(root, rel, &elf_with_dynamic(ET_EXEC, None, &[], &[], &rodata(rel, &all)));
}

/// googletest's runner library: it defines the runner and nests the tree.
fn gt_bytes(key: &str) -> Vec<u8> {
    elf_shared_lib_with_dynsym(&rodata(key, &[BUNDLED.as_bytes()]), &[GTEST_RUNNER], &[])
}

/// `libwaybill-fixture-gt.so.1.0` in `dir`, with its link.
fn gt_lib(root: &Path, dir: &str) {
    let rel = format!("{P}/{dir}/{GT}");
    put(root, &rel, &gt_bytes(&rel));
    link(root, &format!("{P}/{dir}/libwaybill-fixture-gt.so"), GT);
}

/// googletest's main library: its own `main` string, and the nested tree.
fn gt_main_lib(root: &Path, dir: &str) {
    let rel = format!("{P}/{dir}/{GT_MAIN}");
    put(root, &rel, &elf_with_dynamic(ET_DYN, Some(GT_MAIN), &[], &[], &rodata(&rel, &[GTEST_MAIN, BUNDLED.as_bytes()])));
    link(root, &format!("{P}/{dir}/libwaybill-fixture-gt_main.so"), GT_MAIN);
}

/// An installed library no OS package owns: the tree is recognised.
fn recognised(root: &Path) {
    put(root, &format!("{P}/lib/pkgconfig/waybill-fixture-p.pc"), b"Version: 1.0\n");
    put(root, &format!("{P}/lib/libwaybill-fixture-p.so.1"), &elf_shared_lib(format!("\0{P}/lib/libwaybill-fixture-p.so.1\0").as_bytes()));
}

// ---------------------------------------------------------------------
// Trees
// ---------------------------------------------------------------------

/// The ROCm shape: googletest's two libraries beside the test program they
/// were built for, used and owned by nothing, and another test program
/// nesting the same bundled tree.
fn rdctst_shape(root: &Path) {
    recognised(root);
    test_program(root, &format!("{P}/{D}/waybill-fixture-rt"), &[]);
    gt_lib(root, D);
    gt_main_lib(root, D);
    test_program(root, &format!("{P}/bin/waybill-fixture-x-test"), &[BUNDLED]);
}

/// FR-002: a runtime program links the runner library.
fn runtime_link(root: &Path) {
    rdctst_shape(root);
    put(
        root,
        &format!("{P}/bin/waybill-fixture-app"),
        &elf_with_dynamic(ET_EXEC, None, &[GT], &[&format!("$ORIGIN/../{D}")], &rodata("waybill-fixture-app", &[])),
    );
}

/// FR-002: a runtime program beside the libraries names the runner library.
fn runtime_name(root: &Path) {
    rdctst_shape(root);
    program(root, &format!("{P}/{D}/waybill-fixture-user"), &[GT]);
}

/// FR-006: each library is listed by its own pkg-config record (one file
/// each: one `Libs:` line naming two in-tree libraries attributes neither).
fn owned(root: &Path) {
    rdctst_shape(root);
    for (pc, l) in [("waybill-fixture-gt", "waybill-fixture-gt"), ("waybill-fixture-gt_main", "waybill-fixture-gt_main")] {
        put(
            root,
            &format!("{P}/lib/pkgconfig/{pc}.pc"),
            format!("prefix=${{pcfiledir}}/../..\nlibdir=${{prefix}}/{D}\nName: {pc}\nVersion: 1.0\nLibs: -L${{libdir}} -l{l}\n").as_bytes(),
        );
    }
}

/// FR-006: spec 1706's products shape, the libraries with no test beside them.
fn not_beside(root: &Path) {
    recognised(root);
    gt_lib(root, "lib");
    gt_main_lib(root, "lib");
    test_program(root, &format!("{P}/bin/waybill-fixture-x-test"), &[BUNDLED]);
}

/// Copies: the runner library's bytes beside the test and in `lib/`, one
/// component with two paths, one of them with no test beside it.
fn copies(root: &Path) {
    recognised(root);
    test_program(root, &format!("{P}/{D}/waybill-fixture-rt"), &[]);
    let bytes = gt_bytes("waybill-fixture-gt-copy");
    put(root, &format!("{P}/{D}/{GT}"), &bytes);
    put(root, &format!("{P}/lib/waybill-fixture-c/{GT}"), &bytes);
}

/// FR-007: a test program and a plain library beside it, with no runner
/// evidence anywhere but the program.
fn no_inputs(root: &Path) {
    recognised(root);
    test_program(root, &format!("{P}/{D}/waybill-fixture-rt"), &[]);
    put(root, &format!("{P}/{D}/libwaybill-fixture-plain.so.1"), &elf_with_dynamic(ET_DYN, Some("libwaybill-fixture-plain.so.1"), &[], &[], &rodata("plain", &[])));
}

fn tree(build: impl Fn(&Path)) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("waybill-fixture-root");
    std::fs::create_dir_all(&root).unwrap();
    build(&root);
    (dir, root)
}

// ---------------------------------------------------------------------
// Scans
// ---------------------------------------------------------------------

struct Run {
    cdx: Value,
    spdx: Value,
    spdx3: Value,
    warnings: Vec<String>,
    masks: Vec<String>,
    status: i32,
    written: bool,
    stderr: String,
}

fn scan(root: &Path, extra: &[&str]) -> Run {
    let out = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let files = [
        out.path().join("waybill.cdx.json"),
        out.path().join("waybill.spdx.json"),
        out.path().join("waybill.spdx3.json"),
    ];
    let mut masks = Vec::new();
    for path in [std::fs::canonicalize(root).unwrap(), root.to_path_buf()] {
        let text = path.to_str().unwrap().to_string();
        masks.push(text.clone());
        masks.push(text.trim_start_matches('/').to_string());
    }
    let mut cmd = Command::new(common::bin());
    common::normalize::apply_placeholder_version(&mut cmd);
    let o = cmd
        .env("HOME", home.path())
        .env("WAYBILL_FIXED_TIMESTAMP", "2026-01-01T00:00:00Z")
        .env("NO_COLOR", "1")
        .env("RUST_LOG", "waybill::test_scope::framework_library=debug")
        .env_remove("WAYBILL_INCLUDE_TEST_BINARIES")
        .env_remove("WAYBILL_NO_BINARY_SCAN")
        .env_remove("WAYBILL_FINGERPRINTS_CORPUS")
        .env_remove("WAYBILL_FAIL_ON_LOST_READER")
        .env_remove("RUST_BACKTRACE")
        .env_remove("RUST_LIB_BACKTRACE")
        .env("PATH", out.path())
        .arg("--offline")
        .args(["sbom", "scan", "--path"])
        .arg(root)
        .arg("--no-deep-hash")
        .args(["--format", "cyclonedx-json,spdx-2.3-json,spdx-3-json"])
        .arg("--output")
        .arg(format!("cyclonedx-json={}", files[0].display()))
        .arg("--output")
        .arg(format!("spdx-2.3-json={}", files[1].display()))
        .arg("--output")
        .arg(format!("spdx-3-json={}", files[2].display()))
        .args(extra)
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&o.stderr).to_string();
    let written = files.iter().all(|f| f.is_file());
    // T015: every tree's three documents agree (`sbom parity-check`).
    if written {
        common::parity::assert_parity(out.path());
    }
    let read = |p: &PathBuf| -> Value {
        if p.is_file() { serde_json::from_slice(&std::fs::read(p).unwrap()).unwrap() } else { Value::Null }
    };
    let mut warnings: Vec<String> =
        stderr.lines().filter_map(|l| l.split_once(" WARN ").map(|(_, rest)| masked(&masks, rest))).collect();
    warnings.sort();
    Run {
        cdx: read(&files[0]),
        spdx: read(&files[1]),
        spdx3: read(&files[2]),
        warnings,
        masks,
        status: o.status.code().expect("the scan was killed by a signal"),
        written,
        stderr,
    }
}

fn masked(masks: &[String], line: &str) -> String {
    let mut line = line.to_string();
    for m in masks {
        line = line.replace(m.as_str(), "<root>");
    }
    line
}

fn stable(run: &Run, doc: &Value) -> String {
    let mut v = mask_nondeterministic(doc);
    if let Some(meta) = v.get_mut("metadata").and_then(Value::as_object_mut) {
        meta.remove("tools");
    }
    let text = serde_json::to_string_pretty(&v).unwrap() + "\n";
    text.lines().map(|l| masked(&run.masks, l)).collect::<Vec<_>>().join("\n") + "\n"
}

fn documents(run: &Run) -> [String; 5] {
    [
        stable(run, &run.cdx),
        stable(run, &run.spdx),
        stable(run, &run.spdx3),
        run.warnings.join("\n") + "\n",
        format!("{}\n", run.status),
    ]
}

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/framework_library_scope")
}

fn updating() -> bool {
    std::env::var_os("WAYBILL_UPDATE_FRAMEWORK_LIBRARY_SCOPE").is_some()
}

fn check(name: &str, actual: &str) {
    let path = fixtures().join(name);
    if updating() {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, actual).unwrap();
        return;
    }
    let want = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    assert_eq!(want, actual, "{name} differs from the saved baseline");
}

/// Scans `build`'s tree twice, requires the results identical, and compares
/// documents, warnings and exit status with `name`'s files.
fn compare(name: &str, build: impl Fn(&Path), extra: &[&str]) -> Run {
    let (_dir, root) = tree(build);
    let run = scan(&root, extra);
    compare_run(name, &run);
    run
}

/// `compare`'s comparisons, of a scan already run.
fn compare_run(name: &str, run: &Run) {
    assert!(run.written, "{name}: no document was written: {}", run.stderr);
    let docs = documents(run);
    // Spec 2022 D2: one scan; the saved baseline is the repeat check.
    for (s, d) in ["cdx.json", "spdx.json", "spdx3.json", "warnings.txt", "status.txt"].iter().zip(&docs) {
        check(&format!("{name}.{s}"), d);
    }
}

// ---------------------------------------------------------------------
// Baselines
// ---------------------------------------------------------------------

/// The `runtime_link` and `runtime_name` trees, each scanned once: their
/// baselines and `s1716_us1_runtime_evidence_holds_the_runner_library` read
/// them (spec 2022).
struct Runtime {
    link: Run,
    name: Run,
}

impl Runtime {
    fn of(&self, name: &str) -> &Run {
        match name {
            "runtime_link" => &self.link,
            "runtime_name" => &self.name,
            _ => panic!("no shared scan of {name}"),
        }
    }
}

fn s1716_runtime_link(r: &Runtime) {
    compare_run("runtime_link", r.of("runtime_link"));
}

fn s1716_runtime_name(r: &Runtime) {
    compare_run("runtime_name", r.of("runtime_name"));
}

// ---------------------------------------------------------------------
// Assertions (T009, T012)
// ---------------------------------------------------------------------

const C226: &str = "waybill:test-scope-coverage";

fn docs(run: &Run) -> common::installed_lib::Docs {
    common::installed_lib::Docs { cdx: run.cdx.clone(), spdx23: run.spdx.clone(), spdx3: run.spdx3.clone(), stderr: run.stderr.clone() }
}

fn props(c: &Value) -> std::collections::BTreeMap<String, String> {
    c["properties"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|p| Some((p["name"].as_str()?.to_string(), p["value"].as_str()?.to_string())))
        .collect()
}

fn walk<'a>(cs: &'a Value, out: &mut Vec<&'a Value>) {
    for c in cs.as_array().into_iter().flatten() {
        out.push(c);
        walk(&c["components"], out);
    }
}

/// The CycloneDX component whose source files include `P/rel`.
fn at<'a>(cdx: &'a Value, rel: &str) -> &'a Value {
    let want = format!("{P}/{rel}");
    let mut all = Vec::new();
    walk(&cdx["components"], &mut all);
    let found: Vec<&Value> = all
        .into_iter()
        .filter(|c| {
            props(c).get("waybill:source-files").is_some_and(|v| serde_json::from_str::<Vec<String>>(v).unwrap_or_default().contains(&want))
        })
        .collect();
    assert!(!found.is_empty(), "positive control: no component at {rel}");
    // A nested bundled tree lists every container's path among its own; the
    // file's own component carries the file's name.
    let base = rel.rsplit('/').next().unwrap();
    found.iter().find(|c| c["name"] == base).copied().unwrap_or(found[0])
}

/// CycloneDX: (lifecycle scope, C62) of the component at `rel`, or `None`
/// when it is runtime.
fn scope_at(cdx: &Value, rel: &str) -> Option<(String, String)> {
    let c = at(cdx, rel);
    let p = props(c);
    if c["scope"] != "excluded" {
        assert!(!p.contains_key("waybill:lifecycle-scope"), "{rel}: C42 without scope");
        return None;
    }
    Some((p["waybill:lifecycle-scope"].clone(), p.get("waybill:lifecycle-scope-derivation").cloned().unwrap_or_default()))
}

/// SPDX 2.3: the relationship type from the package named `name` to the
/// document root, if any.
fn spdx23_to_root(spdx: &Value, name: &str) -> Option<String> {
    let id = spdx["packages"].as_array()?.iter().find(|p| p["name"] == name)?["SPDXID"].as_str()?.to_string();
    spdx["relationships"]
        .as_array()?
        .iter()
        .find(|r| r["spdxElementId"] == id.as_str() && r["relatedSpdxElement"].as_str().is_some_and(|t| t.starts_with("SPDXRef-DocumentRoot")))
        .and_then(|r| r["relationshipType"].as_str().map(str::to_string))
}

/// SPDX 3: the scope of a `LifecycleScopedRelationship` to the element
/// named `name`, and its primary purpose.
fn spdx3_scope(spdx3: &Value, name: &str) -> (Option<String>, Option<String>) {
    let graph = spdx3["@graph"].as_array().unwrap();
    let el = graph.iter().find(|e| e["name"] == name).unwrap_or_else(|| panic!("positive control: no SPDX 3 element {name}"));
    let id = el["spdxId"].as_str().unwrap();
    let scope = graph
        .iter()
        .filter(|e| e["type"] == "LifecycleScopedRelationship")
        .find(|e| e["to"].as_array().is_some_and(|t| t.iter().any(|x| x == id)))
        .and_then(|e| e["scope"].as_str().map(str::to_string));
    (scope, el["software_primaryPurpose"].as_str().map(str::to_string))
}

fn full(rel: &str) -> String {
    format!("{P}/{rel}")
}


/// SPDX 2.3 holds same-PURL copies as one package: the relationship type
/// from the package with `purl` (any copy) to the document root.
fn spdx23_purl_to_root(spdx: &Value, prefix: &str) -> Vec<String> {
    let ids: Vec<&str> = spdx["packages"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|p| p["externalRefs"].as_array().is_some_and(|r| r.iter().any(|x| x["referenceLocator"].as_str().is_some_and(|l| l.starts_with(prefix)))))
        .filter_map(|p| p["SPDXID"].as_str())
        .collect();
    spdx["relationships"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| ids.iter().any(|i| r["spdxElementId"] == *i) && r["relatedSpdxElement"].as_str().is_some_and(|t| t.starts_with("SPDXRef-DocumentRoot")))
        .filter_map(|r| r["relationshipType"].as_str().map(str::to_string))
        .collect()
}

/// The waybill annotation fields on the SPDX 2.3 package or SPDX 3 element
/// named `name` (the one package SPDX keeps per PURL).
fn spdx_fields(doc: &Value, name: &str) -> std::collections::BTreeMap<String, String> {
    let env = |text: &str| -> Option<(String, String)> {
        let v: Value = serde_json::from_str(text).ok()?;
        Some((v["field"].as_str()?.to_string(), v["value"].as_str()?.to_string()))
    };
    if let Some(pkgs) = doc["packages"].as_array() {
        let pkg = pkgs.iter().find(|p| p["name"] == name).unwrap_or_else(|| panic!("positive control: no package {name}"));
        return pkg["annotations"].as_array().into_iter().flatten().filter_map(|a| env(a["comment"].as_str()?)).collect();
    }
    let graph = doc["@graph"].as_array().unwrap();
    let id = graph.iter().find(|e| e["name"] == name).and_then(|e| e["spdxId"].as_str()).unwrap_or_else(|| panic!("positive control: no element {name}"));
    graph
        .iter()
        .filter(|e| e["type"] == "Annotation" && e["subject"] == id)
        .filter_map(|e| env(e["statement"].as_str()?))
        .collect()
}

/// Every CycloneDX copy of the bundled tree: (scope, C62).
fn bundled_copies(cdx: &Value) -> Vec<(String, String)> {
    let mut all = Vec::new();
    walk(&cdx["components"], &mut all);
    let copies: Vec<(String, String)> = all
        .into_iter()
        .filter(|c| c["name"] == "waybill-fixture-gtest")
        .map(|c| (c["scope"].as_str().unwrap_or("required").to_string(), props(c).get("waybill:lifecycle-scope-derivation").cloned().unwrap_or_default()))
        .collect();
    assert_eq!(copies.len(), 3, "positive control: three copies of the bundled tree");
    copies
}

#[test]
fn s1716_us1_and_us2_the_rdctst_shape() {
    let run = compare("rdctst_shape", rdctst_shape, &[]);
    for lib in [GT, GT_MAIN] {
        assert_eq!(scope_at(&run.cdx, &format!("{D}/{lib}")), Some(("test".into(), "test-framework-library".into())), "{lib}");
        assert_eq!(spdx23_to_root(&run.spdx, lib).as_deref(), Some("TEST_DEPENDENCY_OF"), "{lib}");
        assert_eq!(spdx3_scope(&run.spdx3, lib), (Some("test".into()), Some("test".into())), "{lib}");
    }
    // US2: every copy of the bundled tree inherits Test, in every format.
    assert!(bundled_copies(&run.cdx).iter().all(|(s, d)| s == "excluded" && d == "inherited"));
    // A nested package is contained by its containers, not related to the
    // root: SPDX carries its scope as C42 and C62 annotations (spec 1705).
    assert!(spdx23_purl_to_root(&run.spdx, "pkg:generic/waybill-fixture-gtest").is_empty());
    for doc in [&run.spdx, &run.spdx3] {
        let ann = spdx_fields(doc, "waybill-fixture-gtest");
        assert_eq!(ann.get("waybill:lifecycle-scope").map(String::as_str), Some("test"));
        assert_eq!(ann.get("waybill:lifecycle-scope-derivation").map(String::as_str), Some("inherited"));
    }
    let d2 = docs(&run);
    assert!(common::installed_lib::row_all_formats(&d2, "C62").iter().any(|v| v.contains("test-framework-library")));
    let cov = common::installed_lib::doc_field_all_formats(&d2, C226).expect("C226");
    assert_eq!(cov["scoped"]["test-framework-library"], 2);
    assert_eq!(cov["runner-evidence"]["googletest"], serde_json::json!({"already-scoped": 0, "library": 2, "scoped": 2}));
    assert!(cov.get("kept-runtime").is_none());
}

fn s1716_us1_runtime_evidence_holds_the_runner_library(r: &Runtime) {
    for (name, by) in [
        ("runtime_link", "bin/waybill-fixture-app".to_string()),
        ("runtime_name", format!("{D}/waybill-fixture-user")),
    ] {
        let run = r.of(name);
        compare_run(name, run);
        assert_eq!(scope_at(&run.cdx, &format!("{D}/{GT}")), None, "{name}");
        assert_eq!(scope_at(&run.cdx, &format!("{D}/{GT_MAIN}")), Some(("test".into(), "test-framework-library".into())), "{name}");
        // US2 scenario 2: one container stays runtime, so no copy changes.
        assert!(bundled_copies(&run.cdx).iter().all(|(s, d)| s == "required" && d.is_empty()), "{name}");
        let cov = common::installed_lib::doc_field_all_formats(&docs(run), C226).expect("C226");
        assert_eq!(cov["scoped"]["test-framework-library"], 1, "{name}");
        assert_eq!(cov["kept-runtime"], serde_json::json!([{"by": full(&by), "path": full(&format!("{D}/libwaybill-fixture-gt.so"))}]), "{name}");
    }
}

/// Spec 2022: the two baselines and the runtime-evidence check, each formerly
/// its own test scanning `runtime_link` and `runtime_name`, run against one
/// scan of each; a failure names every check that failed.
#[test]
fn the_runtime_trees_pass_every_check() {
    let scan_of = |build: fn(&Path)| {
        let (_dir, root) = tree(build);
        scan(&root, &[])
    };
    let r = Runtime { link: scan_of(runtime_link), name: scan_of(runtime_name) };
    crate::common::checks::run(
        &r,
        &[
            ("s1716_runtime_link", s1716_runtime_link),
            ("s1716_runtime_name", s1716_runtime_name),
            ("s1716_us1_runtime_evidence_holds_the_runner_library", s1716_us1_runtime_evidence_holds_the_runner_library),
        ],
    );
}

#[test]
fn s1716_us1_owned_not_beside_copies_and_plain_libraries_are_unchanged() {
    // Each tree is byte-identical to its base baseline (`compare`); the
    // libraries are components there (positive control) and keep runtime.
    for (name, build, rel) in [
        ("owned", owned as fn(&Path), format!("{D}/{GT}")),
        ("not_beside", not_beside as fn(&Path), format!("lib/{GT}")),
        ("copies", copies as fn(&Path), format!("{D}/{GT}")),
        ("no_inputs", no_inputs as fn(&Path), format!("{D}/libwaybill-fixture-plain.so.1")),
    ] {
        let run = compare(name, build, &[]);
        assert_eq!(scope_at(&run.cdx, &rel), None, "{name}");
        let cov = common::installed_lib::doc_field_all_formats(&docs(&run), C226).expect("C226");
        assert!(cov["scoped"].get("test-framework-library").is_none(), "{name}");
    }
}
