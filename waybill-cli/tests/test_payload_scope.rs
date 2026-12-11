//! Spec 1715 (#1913, #1896): a file an installed test names in its own
//! read-only data is test payload, and samples and examples in an installed
//! tree are development code.
//!
//! Every expected file under `tests/fixtures/test_payload_scope/` was first
//! written at the base commit `7c14accc`, before any production change
//! (`WAYBILL_UPDATE_TEST_PAYLOAD_SCOPE=1`). Test programs carry googletest's
//! help string, so spec 1706 scopes them wherever they sit; kernels are
//! AMDGPU code objects, so every target is a component the scan emits.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

#[allow(unused_imports)]

use crate::common;
#[allow(unused_imports)]
use crate::corpus_harness_195;

use std::path::{Path, PathBuf};
use std::process::Command;

use common::installed_lib::{elf_shared_lib, elf_with_dynamic, elf_with_sections, BINARY_SIZE_FLOOR};
use corpus_harness_195::layer2_golden::mask_nondeterministic;
use serde_json::Value;

const ET_EXEC: u16 = 2;
const ET_DYN: u16 = 3;
/// googletest's flag help, compiled into every program that links it.
const GTEST_HELP: &[u8] = b"This program contains tests written using Google Test. You can use the";

const P: &str = "opt/waybill-fixture";

fn put(root: &Path, rel: &str, bytes: &[u8]) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, bytes).unwrap();
}

/// `.rodata`: the file's own path (no two files share a hash), then each
/// string NUL-terminated.
fn rodata(rel: &str, strings: &[&[u8]]) -> Vec<u8> {
    let mut r = format!("\0{rel}\0").into_bytes();
    for s in strings {
        r.extend_from_slice(s);
        r.push(0);
    }
    r
}

/// A test program: spec 1706 scopes it by the framework string.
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

/// A program linking `needed` through `runpath`.
fn linking_program(root: &Path, rel: &str, needed: &[&str], runpath: &[&str]) {
    put(root, rel, &elf_with_dynamic(ET_EXEC, None, needed, runpath, &rodata(rel, &[])));
}

/// A shared library whose soname is its file name.
fn library(root: &Path, rel: &str, strings: &[&str]) {
    let soname = rel.rsplit('/').next().unwrap();
    let all: Vec<&[u8]> = strings.iter().map(|s| s.as_bytes()).collect();
    put(root, rel, &elf_with_dynamic(ET_DYN, Some(soname), &[], &[], &rodata(rel, &all)));
}

/// An AMDGPU code object whose bytes are decided by `key` (spec 1682).
fn code_object_keyed(root: &Path, rel: &str, key: &str) {
    let mut text = key.as_bytes().to_vec();
    text.resize(BINARY_SIZE_FLOOR.max(text.len()), 0);
    put(root, rel, &elf_with_sections(ET_DYN, 224, 0x43, 64, 2, &[(".text", &text)]));
}

/// An AMDGPU code object unique to its path.
fn code_object(root: &Path, rel: &str) {
    code_object_keyed(root, rel, rel);
}

/// An executable script: a file-tier component.
fn script(root: &Path, rel: &str) {
    put(root, rel, format!("#!/bin/sh\n# {rel}\n").as_bytes());
}

/// An installed library no OS package owns: the tree is recognised as an
/// installed one (spec 1533 FR-015), so directory rules apply.
fn recognised(root: &Path) {
    put(root, &format!("{P}/lib/pkgconfig/waybill-fixture-p.pc"), b"Version: 1.0\n");
    put(root, &format!("{P}/lib/libwaybill-fixture-p.so.1"), &elf_shared_lib(format!("\0{P}/lib/libwaybill-fixture-p.so.1\0").as_bytes()));
}

// ---------------------------------------------------------------------
// Trees
// ---------------------------------------------------------------------

/// US1 scenarios 1, 2 and 5: names in the same directory, a helper's own
/// name, a token and a longer string that name nothing.
fn named_same_dir(root: &Path) {
    recognised(root);
    let d = format!("{P}/share/waybill-fixture-x/fixture_tests");
    test_program(
        root,
        &format!("{d}/waybill-fixture-runner"),
        &["waybill-fixture-helper", "./waybill-fixture-kernel.code", "run waybill-fixture-token now", "waybill-fixture-sub.code.bak"],
    );
    program(root, &format!("{d}/waybill-fixture-helper"), &["waybill-fixture-nested.code"]);
    code_object(root, &format!("{d}/waybill-fixture-kernel.code"));
    code_object(root, &format!("{d}/waybill-fixture-nested.code"));
    program(root, &format!("{d}/waybill-fixture-token"), &[]);
    code_object(root, &format!("{d}/waybill-fixture-sub.code"));
    code_object(root, &format!("{d}/waybill-fixture-kernel.code.bak"));
    program(root, &format!("{d}/waybill-fixture-lonely"), &[]);
}

/// US1 scenario 4 and FR-003: a source segment reaches another directory;
/// install-layout and build-tree names, and the program's own file name, do
/// not.
fn named_by_segment(root: &Path) {
    recognised(root);
    test_program(
        root,
        &format!("{P}/bin/waybill-fixture-kit64"),
        &["/b/waybill-fixture-proj/waybill-fixture-kit/suites/main.cpp", "kern.hsaco", "waybill-fixture-tool", "libwaybill-fixture-x.so"],
    );
    code_object(root, &format!("{P}/share/waybill-fixture-kit/gfxa/kern.hsaco"));
    code_object(root, &format!("{P}/share/waybill-fixture-elsewhere/kern.hsaco"));
    program(root, &format!("{P}/bin/waybill-fixture-tool"), &[]);
    library(root, &format!("{P}/lib/libwaybill-fixture-x.so"), &[]);
    test_program(
        root,
        &format!("{P}/bin/waybill-fixture-suite2"),
        &["/b/lib/waybill-fixture-a.c", "/b/src/waybill-fixture-b.c", "/b/build/waybill-fixture-c.c", "libwaybill-fixture-x.so"],
    );
    test_program(root, &format!("{P}/bin/waybill-fixture-solo"), &["/b/waybill-fixture-proj/other/main.cpp", "solo.hsaco"]);
    code_object(root, &format!("{P}/share/waybill-fixture-solo/solo.hsaco"));
}

/// FR-004: a runtime name and a runtime link hold a file runtime; a runtime
/// library naming its own copy elsewhere does not (research R3).
fn runtime_holds(root: &Path) {
    recognised(root);
    let d = format!("{P}/share/waybill-fixture-r/fixture_tests");
    test_program(root, &format!("{d}/waybill-fixture-rt-test"), &["a.bin", "b.so", "c.bin"]);
    code_object(root, &format!("{d}/a.bin"));
    library(root, &format!("{d}/b.so"), &[]);
    code_object(root, &format!("{d}/c.bin"));
    program(root, &format!("{d}/waybill-fixture-rt-user"), &["a.bin"]);
    linking_program(root, &format!("{P}/bin/waybill-fixture-linker"), &["b.so"], &["$ORIGIN/../share/waybill-fixture-r/fixture_tests"]);
    library(root, &format!("{P}/lib/waybill-fixture-r2/libwaybill-fixture-r2.so"), &["c.bin", "/b/waybill-fixture-r2/src/r2.c"]);
    code_object(root, &format!("{P}/lib/waybill-fixture-r2/hsaco/c.bin"));
}

/// FR-005: a helper chain, a cycle, a chain cut by runtime evidence, and a
/// cycle with a runtime member.
fn helper_chain(root: &Path) {
    recognised(root);
    let d = format!("{P}/share/waybill-fixture-h/fixture_tests");
    test_program(root, &format!("{d}/waybill-fixture-h-test"), &["waybill-fixture-a", "waybill-fixture-c", "waybill-fixture-e"]);
    program(root, &format!("{d}/waybill-fixture-a"), &["waybill-fixture-b"]);
    program(root, &format!("{d}/waybill-fixture-b"), &["waybill-fixture-a"]);
    program(root, &format!("{d}/waybill-fixture-c"), &["waybill-fixture-d"]);
    program(root, &format!("{d}/waybill-fixture-d"), &[]);
    program(root, &format!("{d}/waybill-fixture-d-user"), &["waybill-fixture-d"]);
    program(root, &format!("{d}/waybill-fixture-e"), &["waybill-fixture-f"]);
    program(root, &format!("{d}/waybill-fixture-f"), &["waybill-fixture-e"]);
    program(root, &format!("{d}/waybill-fixture-f-user"), &["waybill-fixture-f"]);
}

/// FR-008: the same name and bytes in two directories, one named: one
/// component with two paths.
fn copies(root: &Path) {
    recognised(root);
    let d = format!("{P}/share/waybill-fixture-c/fixture_tests");
    test_program(root, &format!("{d}/waybill-fixture-c-test"), &["waybill-fixture-copy.code"]);
    code_object_keyed(root, &format!("{d}/waybill-fixture-copy.code"), "waybill-fixture-copy");
    code_object_keyed(root, &format!("{P}/lib/waybill-fixture-c/waybill-fixture-copy.code"), "waybill-fixture-copy");
}

/// US3: samples and examples, held and test-named ones, and a file an
/// example names through its source segment.
fn examples(root: &Path) {
    recognised(root);
    let s = format!("{P}/libexec/waybill-fixture-samples");
    program(root, &format!("{s}/waybill-fixture-s1"), &[]);
    program(root, &format!("{s}/waybill-fixture-s2"), &[]);
    library(root, &format!("{s}/libwaybill-fixture-s3.so"), &[]);
    linking_program(root, &format!("{P}/bin/waybill-fixture-app"), &["libwaybill-fixture-s3.so"], &["$ORIGIN/../libexec/waybill-fixture-samples"]);
    program(root, &format!("{s}/waybill-fixture-s4"), &[]);
    test_program(root, &format!("{s}/waybill-fixture-s-test"), &["waybill-fixture-s4"]);
    program(root, &format!("{P}/share/waybill-fixture-x/examples/waybill-fixture-e1"), &[]);
    script(root, &format!("{P}/share/waybill-fixture-x/examples/run-e2"));
    put(root, &format!("{P}/share/doc/waybill-fixture-x/README"), b"documentation\n");
    // Its own directory: on a case-insensitive filesystem `Examples/` and
    // `examples/` would be one directory, and the case would not be tested.
    program(
        root,
        &format!("{P}/share/waybill-fixture-y/Examples/waybill-fixture-e3"),
        &["/b/waybill-fixture-e3proj/e3.c", "e3.code"],
    );
    code_object(root, &format!("{P}/share/waybill-fixture-e3proj/e3.code"));
}

/// US3: the same examples in a tree that is not an installed one.
fn examples_unrecognised(root: &Path) {
    program(root, &format!("{P}/share/waybill-fixture-x/examples/waybill-fixture-e1"), &[]);
    script(root, &format!("{P}/share/waybill-fixture-x/examples/run-e2"));
}

/// US2's guard: a library beside a test that neither links nor names it.
fn unlinked_neighbour(root: &Path) {
    recognised(root);
    let d = format!("{P}/share/waybill-fixture-u/u_tests");
    test_program(root, &format!("{d}/waybill-fixture-u-test"), &["waybill-fixture-unrelated"]);
    library(root, &format!("{d}/libwaybill-fixture-gt.so"), &[]);
}

/// FR-010: a test program that names nothing in the tree.
fn no_inputs(root: &Path) {
    recognised(root);
    test_program(root, &format!("{P}/share/waybill-fixture-n/n_tests/waybill-fixture-n-test"), &["nothing here"]);
    program(root, &format!("{P}/bin/waybill-fixture-n-app"), &[]);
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
        .env("RUST_LOG", "waybill::test_scope::naming=debug")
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
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/test_payload_scope")
}

fn updating() -> bool {
    std::env::var_os("WAYBILL_UPDATE_TEST_PAYLOAD_SCOPE").is_some()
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
    assert!(run.written, "{name}: no document was written: {}", run.stderr);
    let docs = documents(&run);
    assert_eq!(docs, documents(&scan(&root, extra)), "{name}: two scans of one tree differ");
    for (s, d) in ["cdx.json", "spdx.json", "spdx3.json", "warnings.txt", "status.txt"].iter().zip(&docs) {
        check(&format!("{name}.{s}"), d);
    }
    run
}

// ---------------------------------------------------------------------
// Baselines
// ---------------------------------------------------------------------

#[test]
fn s1715_named_same_dir() {
    compare("named_same_dir", named_same_dir, &[]);
}

#[test]
fn s1715_named_by_segment() {
    compare("named_by_segment", named_by_segment, &[]);
}

#[test]
fn s1715_runtime_holds() {
    compare("runtime_holds", runtime_holds, &[]);
}

#[test]
fn s1715_helper_chain() {
    compare("helper_chain", helper_chain, &[]);
}

#[test]
fn s1715_copies() {
    compare("copies", copies, &[]);
}

#[test]
fn s1715_examples() {
    compare("examples", examples, &[]);
}

#[test]
fn s1715_examples_unrecognised() {
    compare("examples_unrecognised", examples_unrecognised, &[]);
}

#[test]
fn s1715_unlinked_neighbour() {
    compare("unlinked_neighbour", unlinked_neighbour, &[]);
}

#[test]
fn s1715_no_inputs() {
    compare("no_inputs", no_inputs, &[]);
}

// ---------------------------------------------------------------------
// Assertions (T015, T019, T021)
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
    found[0]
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

/// No internal key reaches any document.
fn no_internal_keys(run: &Run) {
    for doc in [&run.cdx, &run.spdx, &run.spdx3] {
        let text = doc.to_string();
        assert!(!text.contains("waybill:names-files") && !text.contains("waybill:compiled-source-dirs"), "an internal key leaked");
    }
}

#[test]
fn s1715_us1_named_files_are_test_payload() {
    let run = compare("named_same_dir", named_same_dir, &[]);
    let d = "share/waybill-fixture-x/fixture_tests";
    // Scenarios 1 and 2: a whole string, a path, and a helper's own name.
    for name in ["waybill-fixture-helper", "waybill-fixture-kernel.code", "waybill-fixture-nested.code"] {
        assert_eq!(scope_at(&run.cdx, &format!("{d}/{name}")), Some(("test".into(), "named-by-test".into())), "{name}");
        assert_eq!(spdx23_to_root(&run.spdx, name).as_deref(), Some("TEST_DEPENDENCY_OF"), "{name}");
        assert_eq!(spdx3_scope(&run.spdx3, name).0.as_deref(), Some("test"), "{name}");
    }
    // The SPDX 3 purpose (wire.md): `test` first, the role kept.
    assert_eq!(spdx3_scope(&run.spdx3, "waybill-fixture-helper").1.as_deref(), Some("test"));
    // Scenario 5 and the token: named by nothing, so runtime and listed.
    for name in ["waybill-fixture-token", "waybill-fixture-sub.code", "waybill-fixture-kernel.code.bak", "waybill-fixture-lonely"] {
        assert_eq!(scope_at(&run.cdx, &format!("{d}/{name}")), None, "{name}");
    }
    let d2 = docs(&run);
    assert!(common::installed_lib::row_all_formats(&d2, "C62").iter().any(|v| v.contains("named-by-test")));
    let cov = common::installed_lib::doc_field_all_formats(&d2, C226).expect("C226");
    assert_eq!(cov["scoped"]["named-by-test"], 3);
    assert_eq!(
        cov["not-named"],
        serde_json::json!([
            full(&format!("{d}/waybill-fixture-kernel.code.bak")),
            full(&format!("{d}/waybill-fixture-lonely")),
            full(&format!("{d}/waybill-fixture-sub.code")),
            full(&format!("{d}/waybill-fixture-token")),
        ])
    );
    assert!(cov.get("kept-runtime").is_none());
    no_internal_keys(&run);
}

#[test]
fn s1715_us1_a_source_segment_reaches_and_layout_names_do_not() {
    let run = compare("named_by_segment", named_by_segment, &[]);
    assert_eq!(scope_at(&run.cdx, "share/waybill-fixture-kit/gfxa/kern.hsaco"), Some(("test".into(), "named-by-test".into())));
    for rel in [
        "share/waybill-fixture-elsewhere/kern.hsaco",
        "bin/waybill-fixture-tool",
        "lib/libwaybill-fixture-x.so",
        "share/waybill-fixture-solo/solo.hsaco",
    ] {
        assert_eq!(scope_at(&run.cdx, rel), None, "{rel}");
    }
    let cov = common::installed_lib::doc_field_all_formats(&docs(&run), C226).expect("C226");
    assert_eq!(cov["scoped"]["named-by-test"], 1);
    assert!(cov.get("not-named").is_none() && cov.get("kept-runtime").is_none());
    no_internal_keys(&run);
}

#[test]
fn s1715_us1_runtime_evidence_holds_a_file() {
    let run = compare("runtime_holds", runtime_holds, &[]);
    let d = "share/waybill-fixture-r/fixture_tests";
    assert_eq!(scope_at(&run.cdx, &format!("{d}/c.bin")), Some(("test".into(), "named-by-test".into())));
    for rel in [format!("{d}/a.bin"), format!("{d}/b.so"), "lib/waybill-fixture-r2/hsaco/c.bin".to_string()] {
        assert_eq!(scope_at(&run.cdx, &rel), None, "{rel}");
    }
    let cov = common::installed_lib::doc_field_all_formats(&docs(&run), C226).expect("C226");
    assert_eq!(
        cov["kept-runtime"],
        serde_json::json!([
            {"by": full(&format!("{d}/waybill-fixture-rt-user")), "path": full(&format!("{d}/a.bin"))},
            {"by": full("bin/waybill-fixture-linker"), "path": full(&format!("{d}/b.so"))},
        ])
    );
    assert_eq!(cov["not-named"], serde_json::json!([full(&format!("{d}/waybill-fixture-rt-user"))]));
}

#[test]
fn s1715_us1_helpers_pass_the_scope_on_and_runtime_cycles_stay() {
    let run = compare("helper_chain", helper_chain, &[]);
    let d = "share/waybill-fixture-h/fixture_tests";
    for n in ["a", "b", "c"] {
        assert_eq!(scope_at(&run.cdx, &format!("{d}/waybill-fixture-{n}")), Some(("test".into(), "named-by-test".into())), "{n}");
    }
    for n in ["d", "e", "f", "d-user", "f-user"] {
        assert_eq!(scope_at(&run.cdx, &format!("{d}/waybill-fixture-{n}")), None, "{n}");
    }
    let cov = common::installed_lib::doc_field_all_formats(&docs(&run), C226).expect("C226");
    let f = |n: &str| full(&format!("{d}/waybill-fixture-{n}"));
    assert_eq!(
        cov["kept-runtime"],
        serde_json::json!([{"by": f("d-user"), "path": f("d")}, {"by": f("f"), "path": f("e")}, {"by": f("f-user"), "path": f("f")}])
    );
    assert_eq!(cov["not-named"], serde_json::json!([f("d-user"), f("f-user")]));
}

#[test]
fn s1715_us1_a_merged_copy_with_an_unnamed_path_stays_runtime() {
    let run = compare("copies", copies, &[]);
    let c = at(&run.cdx, "share/waybill-fixture-c/fixture_tests/waybill-fixture-copy.code");
    let paths: Vec<String> = serde_json::from_str(&props(c)["waybill:source-files"]).unwrap();
    assert_eq!(paths.len(), 2, "one component with both paths");
    assert_eq!(scope_at(&run.cdx, "share/waybill-fixture-c/fixture_tests/waybill-fixture-copy.code"), None);
}

#[test]
fn s1715_us2_an_unlinked_unnamed_neighbour_stays_runtime() {
    let run = compare("unlinked_neighbour", unlinked_neighbour, &[]);
    assert_eq!(scope_at(&run.cdx, "share/waybill-fixture-u/u_tests/libwaybill-fixture-gt.so"), None);
    assert_eq!(spdx23_to_root(&run.spdx, "libwaybill-fixture-gt.so"), None);
}

#[test]
fn s1715_us3_samples_and_examples_are_development() {
    let run = compare("examples", examples, &[]);
    let dev = |rel: &str| scope_at(&run.cdx, rel);
    for rel in [
        "libexec/waybill-fixture-samples/waybill-fixture-s1",
        "libexec/waybill-fixture-samples/waybill-fixture-s2",
        "share/waybill-fixture-x/examples/waybill-fixture-e1",
        "share/waybill-fixture-x/examples/run-e2",
        "share/waybill-fixture-y/Examples/waybill-fixture-e3",
    ] {
        assert_eq!(dev(rel), Some(("development".into(), "installed-example-directory".into())), "{rel}");
    }
    // A test's name wins over the directory; what an example names is
    // Development too; runtime evidence holds a sample.
    assert_eq!(dev("libexec/waybill-fixture-samples/waybill-fixture-s4"), Some(("test".into(), "named-by-test".into())));
    assert_eq!(dev("share/waybill-fixture-e3proj/e3.code"), Some(("development".into(), "named-by-example".into())));
    assert_eq!(dev("libexec/waybill-fixture-samples/libwaybill-fixture-s3.so"), None);
    for name in ["waybill-fixture-s1", "waybill-fixture-e3", "e3.code"] {
        assert_eq!(spdx23_to_root(&run.spdx, name).as_deref(), Some("DEV_DEPENDENCY_OF"), "{name}");
        let (scope, purpose) = spdx3_scope(&run.spdx3, name);
        assert_eq!(scope.as_deref(), Some("development"), "{name}");
        assert_ne!(purpose.as_deref(), Some("test"), "{name}: Development is not test purpose");
    }
    let cov = common::installed_lib::doc_field_all_formats(&docs(&run), C226).expect("C226");
    assert_eq!(cov["scoped"]["installed-example-directory"], 5);
    assert_eq!(cov["scoped"]["named-by-example"], 1);
    assert_eq!(cov["scoped"]["named-by-test"], 1);
    assert_eq!(
        cov["kept-runtime"],
        serde_json::json!([{"by": full("bin/waybill-fixture-app"), "path": full("libexec/waybill-fixture-samples/libwaybill-fixture-s3.so")}])
    );
    assert!(cov.get("not-named").is_none());
    no_internal_keys(&run);
}

#[test]
fn s1715_us3_examples_outside_an_installed_tree_are_unchanged() {
    let run = compare("examples_unrecognised", examples_unrecognised, &[]);
    assert_eq!(scope_at(&run.cdx, "share/waybill-fixture-x/examples/waybill-fixture-e1"), None);
    assert_eq!(scope_at(&run.cdx, "share/waybill-fixture-x/examples/run-e2"), None);
}

#[test]
fn s1715_no_input_keeps_its_c226() {
    let run = compare("no_inputs", no_inputs, &[]);
    let cov = common::installed_lib::doc_field_all_formats(&docs(&run), C226).expect("C226");
    for k in ["not-named", "kept-runtime"] {
        assert!(cov.get(k).is_none(), "{k}");
    }
    for r in ["named-by-test", "installed-example-directory", "named-by-example"] {
        assert!(cov["scoped"].get(r).is_none(), "{r}");
    }
}
