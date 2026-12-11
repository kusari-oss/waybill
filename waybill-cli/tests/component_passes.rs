//! Spec 1717 (#1483 item 5 part 2a, #1889): the scan's outer function runs
//! its components stage as declared passes, and a pass never re-creates a
//! deselected or lost cataloger's output.
//!
//! The baselines were saved at the base commit `e361764e` before any
//! production code changed. Every tree's documents must stay byte-identical
//! except `pants_go` with `pants_go` deselected, whose change is predicted in
//! `specs/1717-outer-pass-hooks/measurements/predictions.md`.
//!
//! Regenerate with `WAYBILL_UPDATE_COMPONENT_PASSES=1`.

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

// ---------------------------------------------------------------------
// Trees
// ---------------------------------------------------------------------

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

fn fixture(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(rel)
}

fn put(root: &Path, rel: &str, text: &str) {
    let path = root.join(rel);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

/// `tests/fixtures/pants_go` as a whole: 9 BUILD files, 13
/// `waybill:pants-target` annotations at the base commit.
fn pants_go(root: &Path) {
    copy_tree(&fixture("pants_go"), root);
}

/// No file named `BUILD` anywhere: the base commit's enrichment walks this
/// tree itself and finds nothing.
fn no_build_files(root: &Path) {
    put(
        root,
        "package.json",
        r#"{"name":"waybill-fixture-app","version":"1.0.0","dependencies":{"waybill-fixture-left":"1.0.0"}}"#,
    );
    put(
        root,
        "package-lock.json",
        r#"{"name":"waybill-fixture-app","version":"1.0.0","lockfileVersion":3,"requires":true,"packages":{"":{"name":"waybill-fixture-app","version":"1.0.0","dependencies":{"waybill-fixture-left":"1.0.0"}},"node_modules/waybill-fixture-left":{"version":"1.0.0","resolved":"https://registry.npmjs.org/waybill-fixture-left/-/waybill-fixture-left-1.0.0.tgz"}}}"#,
    );
    put(
        root,
        "svc/go.mod",
        "module example.invalid/waybill-fixture/svc\n\ngo 1.21\n\nrequire example.invalid/waybill-fixture/dep v1.0.0\n",
    );
    put(
        root,
        "svc/go.sum",
        "example.invalid/waybill-fixture/dep v1.0.0 h1:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=\nexample.invalid/waybill-fixture/dep v1.0.0/go.mod h1:BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB=\n",
    );
}

/// CMake package searches and a FetchContent declaration: the CMake
/// search pairing and the owner-edge block.
fn cmake(root: &Path) {
    copy_tree(&fixture("cmake_tree_finds/ctl"), root);
}

/// A pnpm workspace with dev scopes: scope edges, de-duplication and the
/// design-tier reconciliation.
fn npm_workspace(root: &Path) {
    copy_tree(&fixture("pnpm_v9_scope_workspace"), root);
}

/// A cargo workspace: workspace-root tagging of main modules.
fn cargo_workspace(root: &Path) {
    copy_tree(&fixture("optional_dep/cargo_workspace"), root);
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
        .env("RUST_LOG", "warn")
        .env_remove("WAYBILL_INCLUDE_TEST_BINARIES")
        .env_remove("WAYBILL_NO_BINARY_SCAN")
        .env_remove("WAYBILL_FINGERPRINTS_CORPUS")
        .env_remove("WAYBILL_FAIL_ON_LOST_READER")
        .env_remove("WAYBILL_CATALOGERS")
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

fn baselines() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/component_passes")
}

fn updating() -> bool {
    std::env::var_os("WAYBILL_UPDATE_COMPONENT_PASSES").is_some()
}

fn check(name: &str, actual: &str) {
    let path = baselines().join(name);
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

const DESELECT_PANTS_GO: &[&str] = &["--catalogers=-pants_go"];
const NO_PACKAGE_DB: &[&str] = &["--no-package-db"];
const NO_BINARY_SCAN_ALL: &[&str] = &["--no-binary-scan", "all"];

// ---------------------------------------------------------------------
// Baselines
// ---------------------------------------------------------------------

fn docs(run: &Run) -> common::installed_lib::Docs {
    common::installed_lib::Docs { cdx: run.cdx.clone(), spdx23: run.spdx.clone(), spdx3: run.spdx3.clone(), stderr: run.stderr.clone() }
}

/// `waybill:pants-target` annotations in the CycloneDX document.
fn pants_targets(cdx: &Value) -> usize {
    fn walk(v: &Value, n: &mut usize) {
        match v {
            Value::Object(m) => {
                if m.get("name").and_then(Value::as_str) == Some("waybill:pants-target") {
                    *n += 1;
                }
                m.values().for_each(|x| walk(x, n));
            }
            Value::Array(a) => a.iter().for_each(|x| walk(x, n)),
            _ => {}
        }
    }
    let mut n = 0;
    walk(cdx, &mut n);
    n
}

const C255: &str = "waybill:cataloger-failures";

#[test]
fn s1717_pants_go_default() {
    let run = compare("pants_go.default", pants_go, &[]);
    assert_eq!(pants_targets(&run.cdx), 13, "positive control: the default scan annotates");
    let d = docs(&run);
    assert!(!common::installed_lib::row_all_formats(&d, "C145").is_empty());
    assert!(common::installed_lib::doc_field_all_formats(&d, C255).is_none());
}

/// US2 (#1889): a deselected `pants_go`'s output is not re-created, and
/// the pass that read it is recorded; the completeness reason is unchanged
/// (`input-deselected` adds no reason code, research R5).
#[test]
fn s1717_pants_go_deselected() {
    let run = compare("pants_go.deselected", pants_go, DESELECT_PANTS_GO);
    assert_eq!(pants_targets(&run.cdx), 0);
    let d = docs(&run);
    assert!(common::installed_lib::row_all_formats(&d, "C145").is_empty());
    assert_eq!(
        common::installed_lib::doc_field_all_formats(&d, C255).unwrap(),
        serde_json::json!([
            {"cataloger": "pants_go", "reason": "deselected"},
            {"cataloger": "pass:pants-go-enrich", "input": "pants_go", "reason": "input-deselected"},
        ])
    );
    let reason = common::installed_lib::row_all_formats(&d, "C105").into_iter().collect::<Vec<_>>().join("\n");
    assert!(reason.contains("cataloger-deselected: pants_go"), "{reason}");
    assert!(!reason.contains("pass:"), "an input-deselected pass adds no reason code: {reason}");
}

/// No cataloger ran, so no pass reads one: nothing is annotated, nothing
/// recorded, and no BUILD file is parsed (the base commit's walk warned
/// about a malformed one).
#[test]
fn s1717_pants_go_no_package_db() {
    let run = compare("pants_go.no-package-db", pants_go, NO_PACKAGE_DB);
    assert_eq!(pants_targets(&run.cdx), 0);
    assert!(common::installed_lib::doc_field_all_formats(&docs(&run), C255).is_none());
    assert!(!run.stderr.contains("pants-go reader"), "a BUILD file was parsed:\n{}", run.stderr);
}

#[test]
fn s1717_pants_go_no_binary_scan_all() {
    compare("pants_go.no-binary-scan-all", pants_go, NO_BINARY_SCAN_ALL);
}

#[test]
fn s1717_no_build_files() {
    compare("no_build_files.default", no_build_files, &[]);
}

#[test]
fn s1717_cmake() {
    compare("cmake.default", cmake, &[]);
    compare("cmake.no-package-db", cmake, NO_PACKAGE_DB);
    compare("cmake.no-binary-scan-all", cmake, NO_BINARY_SCAN_ALL);
}

#[test]
fn s1717_npm_workspace() {
    compare("npm_workspace.default", npm_workspace, &[]);
    compare("npm_workspace.no-package-db", npm_workspace, NO_PACKAGE_DB);
    compare("npm_workspace.no-binary-scan-all", npm_workspace, NO_BINARY_SCAN_ALL);
}

#[test]
fn s1717_cargo_workspace() {
    compare("cargo_workspace.default", cargo_workspace, &[]);
    compare("cargo_workspace.no-package-db", cargo_workspace, NO_PACKAGE_DB);
    compare("cargo_workspace.no-binary-scan-all", cargo_workspace, NO_BINARY_SCAN_ALL);
}
