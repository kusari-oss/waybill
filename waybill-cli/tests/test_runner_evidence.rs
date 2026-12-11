//! Spec 1706 (#1896): shipped test and benchmark programs recognised by what
//! is inside them: a framework's runner, its framework string or its own
//! `main` string, in a program. Never a file's name, path or vendor.
//!
//! Every expected file under `tests/fixtures/test_runner_evidence/` was first
//! written at the base commit `dee52f9a`, before any production change
//! (`WAYBILL_UPDATE_TEST_RUNNER_EVIDENCE=1`). The evidence in these synthetic
//! ELF files is the evidence the census measured in real trees
//! (`specs/1706-test-runner-evidence/measurements/rule.md`).
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

#[allow(unused_imports)]

use crate::common;
#[allow(unused_imports)]
use crate::corpus_harness_195;

use std::path::{Path, PathBuf};
use std::process::Command;

use common::installed_lib::{dpkg_owning, elf_program_importing, elf_shared_lib_with_dynsym, elf_with_dynamic, elf_with_symtab};
use corpus_harness_195::layer2_golden::mask_nondeterministic;
use serde_json::Value;

const ET_EXEC: u16 = 2;

/// Runner symbols, as the census measured them.
const GTEST_RUNNER: &str = "_ZN7testing8UnitTest3RunEv";
const GTEST_INIT: &str = "_ZN7testing14InitGoogleTestEPiPPc";
const BENCHMARK_RUNNER: &str = "_ZN9benchmark22RunSpecifiedBenchmarksEv";
const CATCH2_RUNNER: &str = "_ZN5Catch7Session3runEv";
/// googletest's flag help, compiled into every program that links it.
const GTEST_HELP: &[u8] = b"This program contains tests written using Google Test. You can use the";
const GTEST_MAIN: &[u8] = b"Running main() from gtest_main.cc";

fn put(root: &Path, rel: &str, bytes: &[u8]) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, bytes).unwrap();
}

/// `.rodata` holding the file's own name (no two files share a hash) and `extra`.
fn rodata(rel: &str, extra: &[u8]) -> Vec<u8> {
    let mut r = format!("\0{rel}\0").into_bytes();
    r.extend_from_slice(extra);
    r.push(0);
    r
}

/// A program with `defined` in `.symtab` and `extra` in `.rodata` (a
/// statically linked, unstripped framework).
fn static_program(root: &Path, rel: &str, defined: &[&str], extra: &[u8]) {
    put(root, rel, &elf_with_symtab(ET_EXEC, &rodata(rel, extra), defined, &[]));
}

/// A stripped program: no symbols, `extra` in `.rodata`.
fn stripped_program(root: &Path, rel: &str, extra: &[u8]) {
    put(root, rel, &elf_with_dynamic(ET_EXEC, None, &[], &[], &rodata(rel, extra)));
}

// ---------------------------------------------------------------------
// Trees
// ---------------------------------------------------------------------

const P: &str = "opt/waybill-fixture";

/// Test and benchmark programs from four framework families, linked each
/// way the census found.
fn frameworks_tree(root: &Path) {
    put(root, &format!("{P}/libexec/waybill-fixture-glib-unit"), &elf_program_importing(&["libglib-2.0.so.0"], &["g_test_init", "g_test_run"]));
    static_program(root, &format!("{P}/bin/waybill-fixture-gtest-static"), &[GTEST_RUNNER, GTEST_INIT, "main"], GTEST_HELP);
    stripped_program(root, &format!("{P}/bin/waybill-fixture-gtest-stripped"), GTEST_HELP);
    stripped_program(root, &format!("{P}/bin/waybill-fixture-gtest-main"), GTEST_MAIN);
    put(root, &format!("{P}/bin/waybill-fixture-gtest-shared"), &elf_program_importing(&["libgtest.so.1.15.2"], &[GTEST_INIT, GTEST_RUNNER]));
    static_program(root, &format!("{P}/bin/waybill-fixture-bench"), &[BENCHMARK_RUNNER, "main"], b"benchmark_list_tests");
    static_program(root, &format!("{P}/bin/waybill-fixture-catch2"), &[CATCH2_RUNNER, "main"], b"Catch2 v3.7.1");
}

/// Products: a tool that imports a framework's init only (as GTK's
/// `gtk4-encode-symbolic-svg` does), a product named like a test, and a
/// framework's own libraries shipped as a product.
fn products_tree(root: &Path) {
    put(root, &format!("{P}/bin/waybill-fixture-encode"), &elf_program_importing(&["libglib-2.0.so.0"], &["g_test_init", "g_free"]));
    stripped_program(root, &format!("{P}/bin/waybill-fixture-x-test"), b"a product");
    put(root, &format!("{P}/lib/libgtest.so.1.15.2"), &elf_shared_lib_with_dynsym(&rodata("libgtest", GTEST_HELP), &[GTEST_RUNNER, GTEST_INIT], &[]));
    put(root, &format!("{P}/lib/libgtest_main.so.1.15.2"), &elf_shared_lib_with_dynsym(&rodata("libgtest_main", GTEST_MAIN), &["main"], &[GTEST_RUNNER]));
}

/// A product that statically links a test framework (a self-test mode). It
/// carries what a test program carries; no real one was found
/// (`rule.md` gap 4), and the rule scopes it.
fn selftest_tree(root: &Path) {
    static_program(root, &format!("{P}/bin/waybill-fixture-tool"), &[GTEST_RUNNER, "main"], GTEST_HELP);
}

/// A test program an OS package owns (FR-014).
fn os_owned_tree(root: &Path) {
    let rel = "usr/libexec/installed-tests/waybill-fixture/unit";
    put(root, rel, &elf_program_importing(&["libglib-2.0.so.0"], &["g_test_init", "g_test_run"]));
    put(root, "etc/os-release", b"ID=debian\nVERSION_ID=\"12\"\n");
    dpkg_owning(root, "waybill-fixture-tests", &[rel]);
}

/// SC-005: no evidence anywhere.
fn control_tree(root: &Path) {
    stripped_program(root, &format!("{P}/bin/waybill-fixture-app"), b"an app");
    put(root, &format!("{P}/lib/libwaybill-fixture.so.1"), &elf_shared_lib_with_dynsym(&rodata("lib", b"x"), &["waybill_fixture_init"], &[]));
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
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/test_runner_evidence")
}

fn updating() -> bool {
    std::env::var_os("WAYBILL_UPDATE_TEST_RUNNER_EVIDENCE").is_some()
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
fn s1706_frameworks_tree() {
    compare("frameworks", frameworks_tree, &[]);
}

#[test]
fn s1706_products_tree() {
    compare("products", products_tree, &[]);
}

#[test]
fn s1706_selftest_tree() {
    compare("selftest", selftest_tree, &[]);
}

#[test]
fn s1706_os_owned_tree() {
    compare("os-owned", os_owned_tree, &[]);
}

/// SC-005: unchanged by this spec, byte for byte.
#[test]
fn s1706_control_tree_is_unchanged() {
    compare("control", control_tree, &[]);
}

// ---------------------------------------------------------------------
// Assertions
// ---------------------------------------------------------------------

fn components(cdx: &Value) -> Vec<&Value> {
    cdx["components"].as_array().unwrap().iter().collect()
}

fn prop<'a>(c: &'a Value, name: &str) -> Option<&'a str> {
    c["properties"].as_array()?.iter().find(|p| p["name"] == name)?["value"].as_str()
}

/// (scope, C62) of the component named `name`, in CycloneDX.
fn cdx_scope(run: &Run, name: &str) -> (Option<String>, Option<String>) {
    let c = components(&run.cdx).into_iter().find(|c| c["name"] == name).unwrap_or_else(|| panic!("{name}"));
    (c["scope"].as_str().map(str::to_string), prop(c, "waybill:lifecycle-scope-derivation").map(str::to_string))
}

/// The C62 values each SPDX document records for `name`'s package.
fn spdx_c62(doc: &Value, name: &str) -> Vec<String> {
    let id_key = if doc.get("packages").is_some() { "SPDXID" } else { "spdxId" };
    let id = if let Some(pkgs) = doc["packages"].as_array() {
        pkgs.iter().find(|p| p["name"] == name).map(|p| p[id_key].as_str().unwrap().to_string())
    } else {
        doc["@graph"].as_array().unwrap().iter().find(|e| e["name"] == name && e["type"] == "software_Package").map(|e| e[id_key].as_str().unwrap().to_string())
    };
    let Some(id) = id else { return Vec::new() };
    let annos: Vec<&Value> = if let Some(pkgs) = doc["packages"].as_array() {
        pkgs.iter().filter(|p| p[id_key] == id.as_str()).flat_map(|p| p["annotations"].as_array().into_iter().flatten()).collect()
    } else {
        doc["@graph"].as_array().unwrap().iter().filter(|e| e["type"] == "Annotation" && e["subject"] == id.as_str()).collect()
    };
    annos
        .iter()
        .filter_map(|a| a.get("comment").or_else(|| a.get("statement")).and_then(|v| v.as_str()))
        .filter_map(|s| serde_json::from_str::<Value>(s).ok())
        .filter(|v| v["field"] == "waybill:lifecycle-scope-derivation")
        .filter_map(|v| v["value"].as_str().map(str::to_string))
        .collect()
}

fn c226(run: &Run) -> Value {
    let v = run.cdx["metadata"]["properties"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["name"] == "waybill:test-scope-coverage")
        .map(|p| p["value"].as_str().unwrap().to_string())
        .expect("C226");
    serde_json::from_str(&v).unwrap()
}

/// US2: each framework family's program is test (or benchmark) payload, with
/// its derivation, in all three formats, however it was linked.
#[test]
fn s1706_us2_every_framework_programs_are_scoped() {
    let (_dir, root) = tree(frameworks_tree);
    let run = scan(&root, &[]);
    let expect = [
        ("waybill-fixture-glib-unit", "test-runner"),
        ("waybill-fixture-gtest-static", "test-runner"),
        ("waybill-fixture-gtest-stripped", "test-runner"),
        ("waybill-fixture-gtest-main", "test-runner"),
        ("waybill-fixture-gtest-shared", "test-runner"),
        ("waybill-fixture-catch2", "test-runner"),
        ("waybill-fixture-bench", "benchmark-runner"),
    ];
    for (name, derivation) in expect {
        assert_eq!(cdx_scope(&run, name), (Some("excluded".to_string()), Some(derivation.to_string())), "{name}");
        assert_eq!(spdx_c62(&run.spdx, name), [derivation], "SPDX 2.3: {name}");
        assert_eq!(spdx_c62(&run.spdx3, name), [derivation], "SPDX 3: {name}");
    }
    let cov = c226(&run);
    assert_eq!(cov["scoped"]["test-runner"], 6);
    assert_eq!(cov["scoped"]["benchmark-runner"], 1);
    assert_eq!(cov["runner-evidence"]["googletest"]["scoped"], 4);
    assert!(!run.cdx.to_string().contains("waybill:test-runner-evidence"), "the evidence key is internal");
}

/// US2 scenarios 2-3, US3: products are not scoped. An init function alone
/// is not evidence, a name is not evidence, and a framework's libraries are
/// libraries (counted, never scoped).
#[test]
fn s1706_us2_products_are_not_scoped() {
    let (_dir, root) = tree(products_tree);
    let run = scan(&root, &[]);
    for name in ["waybill-fixture-encode", "waybill-fixture-x-test", "libgtest.so.1.15.2", "libgtest_main.so.1.15.2"] {
        assert_eq!(cdx_scope(&run, name), (None, None), "{name}");
    }
    assert_eq!(c226(&run)["runner-evidence"]["googletest"]["library"], 2);
}

/// The recorded gap (`rule.md` gap 4): a product that statically links a
/// test framework carries what a test program carries, and is scoped.
#[test]
fn s1706_known_gap_a_statically_linked_self_test_product_is_scoped() {
    let (_dir, root) = tree(selftest_tree);
    let run = scan(&root, &[]);
    assert_eq!(cdx_scope(&run, "waybill-fixture-tool").1.as_deref(), Some("test-runner"));
}

/// FR-014: a test program an OS package owns is never read by the binary
/// tier, so it carries no evidence and is not scoped by this rule.
#[test]
fn s1706_an_os_owned_test_program_is_not_scoped() {
    let (_dir, root) = tree(os_owned_tree);
    let run = scan(&root, &[]);
    assert!(!run.cdx.to_string().contains("test-runner"));
}

/// FR-005, research R6: the evidence never comes from a file's name, path,
/// directory, project or vendor. The module that finds it reads no path.
#[test]
fn s1706_the_evidence_reads_no_path_or_name() {
    let src = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("src/scan_fs/binary/test_runner.rs")).unwrap();
    let code: String = src.lines().filter(|l| !l.trim_start().starts_with("//")).collect::<Vec<_>>().join("\n");
    for banned in ["Path", "file_name", "extension(", "parent(", "\"/", "source_path", "rocm", "therock", "/bin", "/lib"] {
        assert!(!code.contains(banned), "test_runner.rs uses {banned:?}");
    }
}

/// FR-007: a program a declaration already scopes keeps that derivation,
/// even when it also carries runner evidence; C226 counts it as
/// `already-scoped`.
#[test]
fn s1706_a_declared_program_keeps_its_derivation() {
    let (_dir, root) = tree(|r: &Path| {
        put(r, &format!("{P}/lib/pkgconfig/waybill-fixture-p.pc"), b"Version: 1.0\n");
        static_program(r, &format!("{P}/bin/waybill-fixture-p-test"), &[GTEST_RUNNER, "main"], GTEST_HELP);
        put(r, &format!("{P}/bin/waybill-fixture-p/CTestTestfile.cmake"), b"add_test(unit \"../waybill-fixture-p-test\")\n");
    });
    let run = scan(&root, &[]);
    assert_eq!(cdx_scope(&run, "waybill-fixture-p-test").1.as_deref(), Some("ctest-declaration"));
    assert_eq!(c226(&run)["runner-evidence"]["googletest"]["already-scoped"], 1);
}

/// A runner found only in `.symtab` (a statically linked, unstripped program
/// whose framework compiles in no string we know, as doctest's does).
#[test]
fn s1706_a_runner_only_in_the_symbol_table_is_evidence() {
    let (_dir, root) = tree(|r: &Path| {
        static_program(r, &format!("{P}/bin/waybill-fixture-doctest"), &["_ZN7doctest7Context3runEv", "main"], b"");
    });
    let run = scan(&root, &[]);
    assert_eq!(cdx_scope(&run, "waybill-fixture-doctest").1.as_deref(), Some("test-runner"));
}
