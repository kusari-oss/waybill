//! Spec 1704 (#1483 item 5): the central reader function's cross-reader
//! passes run through the `Pass` interface, and no document changes.
//!
//! Every expected file under `tests/fixtures/cataloger_pass_hooks/` was
//! written by this test at the base commit `4223f04e`, before any production
//! change (`WAYBILL_UPDATE_CATALOGER_PASS_HOOKS=1`). Each tree exercises
//! passes, checked at the base (`specs/1704-cataloger-pass-hooks/measurements/passes.md`):
//!
//! - **go**: a module, its go.sum, a test-only import and a Go binary whose
//!   BuildInfo omits two go.sum modules: G3 (`not-linked`), G4 (test
//!   scope), G5 (the module is the root), Part B (`unknown` inclusion). Part C
//!   needs `go` on `PATH`; the scans run with an empty `PATH`, so it is
//!   skipped, deterministically.
//! - **dedup**: an opkg status database and an `.ipk` of the same package:
//!   the installed-database entry wins.
//! - **cmake**: a guarded fetch of a repository an enclosing fetch supplies
//!   (merged), and a `find_package` naming another fetch (search evidence).
//!
//! Each is also scanned with its passes' input catalogers deselected (spec
//! 1703), which must give the same documents after the move (SC-004).
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

#[allow(unused_imports)]

use crate::common;
#[allow(unused_imports)]
use crate::corpus_harness_195;

use std::path::{Path, PathBuf};
use std::process::Command;

use corpus_harness_195::layer2_golden::mask_nondeterministic;
use serde_json::Value;

fn put(root: &Path, rel: &str, bytes: &[u8]) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, bytes).unwrap();
}

fn copy(root: &Path, rel: &str, from: &Path) {
    put(root, rel, &std::fs::read(from).unwrap());
}

// ---------------------------------------------------------------------
// Trees
// ---------------------------------------------------------------------

const MAIN_GO: &str =
    "package main\n\nimport (\n\t\"github.com/sirupsen/logrus\"\n\t\"github.com/spf13/cobra\"\n)\n\nfunc main() { logrus.Info(cobra.Command{}) }\n";
const MAIN_TEST_GO: &str = "package main\n\nimport (\n\t\"testing\"\n\n\t\"github.com/stretchr/testify/assert\"\n)\n\nfunc TestX(t *testing.T) { assert.True(t, true) }\n";

fn go_tree(root: &Path) {
    let go = common::fixture_path("go");
    copy(root, "go.mod", &go.join("simple-module/go.mod"));
    copy(root, "go.sum", &go.join("simple-module/go.sum"));
    copy(root, "bin/hello", &go.join("binaries/hello-linux-amd64"));
    put(root, "main.go", MAIN_GO.as_bytes());
    put(root, "main_test.go", MAIN_TEST_GO.as_bytes());
}

fn dedup_tree(root: &Path) {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    copy(root, "etc/os-release", &fixtures.join("opkg-installed-db/etc/os-release"));
    put(root, "var/lib/opkg/status", b"Package: agetty\nVersion: 2.39-2\nArchitecture: x86_64\nStatus: install ok installed\n\n");
    copy(root, "pkgs/agetty_2.39-2_x86_64.ipk", &fixtures.join("ipk-files/agetty_2.39-2_x86_64.ipk"));
}

const CMAKE_ROOT: &str = "cmake_minimum_required(VERSION 3.25)\nproject(waybill_fixture_superbuild)\ninclude(FetchContent)\n\
FetchContent_Declare(waybill-fixture-rr-a GIT_REPOSITORY /waybill-fixture/rr.git GIT_TAG v1)\nadd_subdirectory(mid)\n";
const CMAKE_MID: &str = "FetchContent_Declare(waybill-fixture-rr-b GIT_REPOSITORY /waybill-fixture/rr.git GIT_TAG v2)\nadd_subdirectory(leaf)\n";
const CMAKE_LEAF: &str = "if(NOT TARGET rr)\nFetchContent_Declare(waybill-fixture-rr-c GIT_REPOSITORY /waybill-fixture/rr.git GIT_TAG v3)\nendif()\n\
find_package(waybill-fixture-rr-a CONFIG)\n";

fn cmake_tree(root: &Path) {
    put(root, "CMakeLists.txt", CMAKE_ROOT.as_bytes());
    put(root, "mid/CMakeLists.txt", CMAKE_MID.as_bytes());
    put(root, "mid/leaf/CMakeLists.txt", CMAKE_LEAF.as_bytes());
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
        .env_remove("WAYBILL_NO_GO_MOD_WHY")
        .env_remove("RUST_BACKTRACE")
        .env_remove("RUST_LIB_BACKTRACE")
        // No `go` and no `git`: Part C and the submodule reader are skipped
        // the same way on every host.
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
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/cataloger_pass_hooks")
}

fn updating() -> bool {
    std::env::var_os("WAYBILL_UPDATE_CATALOGER_PASS_HOOKS").is_some()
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

/// Scans `build`'s tree three times, requires the three results identical,
/// and compares documents, warnings and exit status with `name`'s files.
fn compare(name: &str, build: impl Fn(&Path), extra: &[&str]) -> Run {
    let (_dir, root) = tree(build);
    let run = scan(&root, extra);
    assert!(run.written, "{name}: no document was written: {}", run.stderr);
    let docs = documents(&run);
    for _ in 0..2 {
        assert_eq!(docs, documents(&scan(&root, extra)), "{name}: two scans of one tree differ");
    }
    for (s, d) in ["cdx.json", "spdx.json", "spdx3.json", "warnings.txt", "status.txt"].iter().zip(&docs) {
        check(&format!("{name}.{s}"), d);
    }
    run
}

// ---------------------------------------------------------------------
// FR-010, SC-003, SC-004: the passes' documents, saved at the base
// ---------------------------------------------------------------------

#[test]
fn s1704_go_passes() {
    compare("go", go_tree, &[]);
}

#[test]
fn s1704_go_passes_without_the_go_reader() {
    compare("go-deselect-golang", go_tree, &["--catalogers=-golang"]);
}

#[test]
fn s1704_go_passes_without_the_go_binary_reader() {
    compare("go-deselect-go_binary", go_tree, &["--catalogers=-go_binary"]);
}

#[test]
fn s1704_installed_database_wins_over_the_archive() {
    compare("dedup", dedup_tree, &[]);
}

#[test]
fn s1704_dedup_without_the_opkg_reader() {
    compare("dedup-deselect-opkg", dedup_tree, &["--catalogers=-opkg"]);
}

#[test]
fn s1704_dedup_without_the_ipk_reader() {
    compare("dedup-deselect-ipk_file", dedup_tree, &["--catalogers=-ipk_file"]);
}

#[test]
fn s1704_cmake_merge_and_search_evidence() {
    compare("cmake", cmake_tree, &[]);
}

#[test]
fn s1704_cmake_without_the_cmake_reader() {
    compare("cmake-deselect-cmake", cmake_tree, &["--catalogers=-cmake"]);
}
