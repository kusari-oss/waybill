//! Spec 1716 (#1893, #1896): a test framework's library shipped for the
//! test programs beside it, which nothing runtime uses and nothing owns, is
//! test payload, so the bundled framework nested in it can take test scope.
//!
//! Every expected file under `tests/fixtures/framework_library_scope/` was
//! first written at the branch head before any production change
//! (production equal to `299e6e5b`; `WAYBILL_UPDATE_FRAMEWORK_LIBRARY_SCOPE=1`).
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

mod common;
#[path = "corpus_harness_195/mod.rs"]
mod corpus_harness_195;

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
fn s1716_rdctst_shape() {
    compare("rdctst_shape", rdctst_shape, &[]);
}

#[test]
fn s1716_runtime_link() {
    compare("runtime_link", runtime_link, &[]);
}

#[test]
fn s1716_runtime_name() {
    compare("runtime_name", runtime_name, &[]);
}

#[test]
fn s1716_owned() {
    compare("owned", owned, &[]);
}

#[test]
fn s1716_not_beside() {
    compare("not_beside", not_beside, &[]);
}

#[test]
fn s1716_copies() {
    compare("copies", copies, &[]);
}

#[test]
fn s1716_no_inputs() {
    compare("no_inputs", no_inputs, &[]);
}
