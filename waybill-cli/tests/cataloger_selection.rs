//! Spec 1703 (#1484): operators select which catalogers run.
//!
//! Every expected file under `tests/fixtures/cataloger_selection/` named
//! `baseline-*` was written by this test at the base commit `8c850bf8`,
//! before any production change (`WAYBILL_UPDATE_CATALOGER_SELECTION=1`).
//! A scan with no selection, and under each `--no-binary-scan` mode, must
//! still give them byte for byte (FR-012, SC-005, SC-006).
//!
//! The tree is written here with `waybill-fixture-*` names: an npm project
//! with a v3 lockfile, a `requirements.txt`, a cargo crate with its lockfile,
//! a dpkg database with `os-release`, an unclaimed script (the file tier)
//! and an ELF library (the binary tier). Scans run offline with an empty
//! `PATH` and a temporary `HOME`, and pass no `--root-name`: which component
//! is the root is part of what a selection changes.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

mod common;
#[path = "corpus_harness_195/mod.rs"]
mod corpus_harness_195;

use std::path::{Path, PathBuf};
use std::process::Command;

use common::installed_lib::elf_shared_lib;
use corpus_harness_195::layer2_golden::mask_nondeterministic;
use serde_json::Value;

// ---------------------------------------------------------------------
// The tree
// ---------------------------------------------------------------------

fn put(root: &Path, rel: &str, bytes: &[u8]) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, bytes).unwrap();
}

fn executable(root: &Path, rel: &str, bytes: &[u8]) {
    use std::os::unix::fs::PermissionsExt;
    put(root, rel, bytes);
    let p = root.join(rel);
    let mut perms = std::fs::metadata(&p).unwrap().permissions();
    perms.set_mode(0o755);
    std::fs::set_permissions(&p, perms).unwrap();
}

const DPKG_STATUS: &str = "Package: waybill-fixture-libalpha\nStatus: install ok installed\nPriority: optional\n\
Section: libs\nInstalled-Size: 10\nMaintainer: Fixture <fixture@example.invalid>\nArchitecture: amd64\n\
Version: 1.2.3-1\nDescription: fixture package\n\n";

const PACKAGE_JSON: &str =
    r#"{"name":"waybill-fixture-web","version":"1.0.0","dependencies":{"waybill-fixture-left":"^1.0.0"}}"#;

const PACKAGE_LOCK: &str = r#"{"name":"waybill-fixture-web","version":"1.0.0","lockfileVersion":3,"requires":true,"packages":{"":{"name":"waybill-fixture-web","version":"1.0.0","dependencies":{"waybill-fixture-left":"^1.0.0"}},"node_modules/waybill-fixture-left":{"version":"1.0.1","resolved":"https://registry.npmjs.org/waybill-fixture-left/-/waybill-fixture-left-1.0.1.tgz","integrity":"sha512-AAAA"}}}"#;

const CARGO_TOML: &str = "[package]\nname = \"waybill-fixture-rs\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n\
[dependencies]\nwaybill-fixture-crate = \"0.3\"\n";

const CARGO_LOCK: &str = "version = 3\n\n[[package]]\nname = \"waybill-fixture-crate\"\nversion = \"0.3.1\"\n\
source = \"registry+https://github.com/rust-lang/crates.io-index\"\n\
checksum = \"0000000000000000000000000000000000000000000000000000000000000000\"\n\n\
[[package]]\nname = \"waybill-fixture-rs\"\nversion = \"0.1.0\"\ndependencies = [\n \"waybill-fixture-crate\",\n]\n";

fn multi_tree(root: &Path) {
    put(root, "var/lib/dpkg/status", DPKG_STATUS.as_bytes());
    put(root, "etc/os-release", b"ID=debian\nVERSION_ID=12\n");
    put(root, "web/package.json", PACKAGE_JSON.as_bytes());
    put(root, "web/package-lock.json", PACKAGE_LOCK.as_bytes());
    put(root, "py/requirements.txt", b"waybill-fixture-py==2.0.0\n");
    put(root, "rs/Cargo.toml", CARGO_TOML.as_bytes());
    put(root, "rs/Cargo.lock", CARGO_LOCK.as_bytes());
    put(root, "rs/src/main.rs", b"fn main() {}\n");
    executable(root, "bin/waybill-fixture-run", b"#!/bin/sh\necho waybill-fixture-run\n");
    executable(root, "lib/libwaybill-fixture-free.so.1", &elf_shared_lib(b"libwaybill-fixture-free.so.1"));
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
    let mut cmd = Command::new(common::bin());
    common::normalize::apply_placeholder_version(&mut cmd);
    let mut masks = Vec::new();
    // The real path first, so a given path that is a suffix of it (macOS:
    // `/var` under `/private/var`) does not mask half of it; each with and
    // without its leading `/`.
    for path in [std::fs::canonicalize(root).unwrap(), root.to_path_buf()] {
        let text = path.to_str().unwrap().to_string();
        masks.push(text.clone());
        masks.push(text.trim_start_matches('/').to_string());
    }
    let o = cmd
        .env("HOME", home.path())
        .env("WAYBILL_FIXED_TIMESTAMP", "2026-01-01T00:00:00Z")
        .env("NO_COLOR", "1")
        .env_remove("WAYBILL_INCLUDE_TEST_BINARIES")
        .env_remove("WAYBILL_NO_BINARY_SCAN")
        .env_remove("WAYBILL_FINGERPRINTS_CORPUS")
        .env_remove("WAYBILL_FAIL_ON_LOST_READER")
        // CI sets these; an error would then carry a stack backtrace.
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
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/cataloger_selection")
}

fn updating() -> bool {
    std::env::var_os("WAYBILL_UPDATE_CATALOGER_SELECTION").is_some()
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

/// Scans the multi-ecosystem tree three times, requires the three results
/// identical, and compares documents, warnings and exit status with the
/// files saved under `name`.
fn compare(name: &str, extra: &[&str]) -> Run {
    let (_dir, root) = tree(multi_tree);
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
// FR-012, SC-005, SC-006: what no selection gives, saved at the base
// ---------------------------------------------------------------------

#[test]
fn s1703_baseline_no_selection() {
    compare("baseline-default", &[]);
}

#[test]
fn s1703_baseline_no_binary_scan_go() {
    compare("baseline-no-binary-scan-go", &["--no-binary-scan=go"]);
}

#[test]
fn s1703_baseline_no_binary_scan_all() {
    compare("baseline-no-binary-scan-all", &["--no-binary-scan=all"]);
}

// ---------------------------------------------------------------------
// US1, SC-001: the listing
// ---------------------------------------------------------------------

fn waybill(args: &[&str]) -> std::process::Output {
    let home = tempfile::tempdir().unwrap();
    Command::new(common::bin()).env("HOME", home.path()).env("NO_COLOR", "1").args(args).output().unwrap()
}

fn listing() -> Vec<Value> {
    let o = waybill(&["catalogers", "list", "--json"]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    serde_json::from_slice::<Value>(&o.stdout).unwrap().as_array().unwrap().clone()
}

/// The measured table the tags were written from (`emissions.md`).
fn measured_tags() -> Vec<(String, Vec<String>)> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../specs/1703-cataloger-selection/measurements/tags.tsv");
    let mut rows: Vec<(String, Vec<String>)> = std::fs::read_to_string(path)
        .unwrap()
        .lines()
        .filter(|l| !l.starts_with('#'))
        .map(|l| {
            let f: Vec<&str> = l.split('\t').collect();
            let mut tags = Vec::new();
            for (key, values) in [("ecosystem", f[1]), ("tier", f[2]), ("evidence", f[3])] {
                tags.extend(values.split(',').map(|v| format!("{key}:{v}")));
            }
            tags.sort();
            (f[0].to_string(), tags)
        })
        .collect();
    rows.sort();
    rows
}

#[test]
fn s1703_the_listing_names_every_cataloger_once_with_its_measured_tags() {
    let rows = listing();
    let ids: Vec<&str> = rows.iter().map(|r| r["id"].as_str().unwrap()).collect();
    let mut sorted = ids.clone();
    sorted.sort_unstable();
    sorted.dedup();
    assert_eq!(ids, sorted, "the listing is sorted by identifier, with no repeat");
    let listed: Vec<(String, Vec<String>)> = rows
        .iter()
        .map(|r| {
            let tags = r["tags"].as_array().unwrap().iter().map(|t| t.as_str().unwrap().to_string()).collect();
            (r["id"].as_str().unwrap().to_string(), tags)
        })
        .collect();
    assert_eq!(listed, measured_tags(), "the listing's tags are not the measured table");
    assert_eq!(rows.len(), 43);
}

#[test]
fn s1703_the_listing_says_what_runs_by_default_and_what_each_reads() {
    let rows = listing();
    let row = |id: &str| rows.iter().find(|r| r["id"] == id).unwrap().clone();
    let not_default: Vec<&str> =
        rows.iter().filter(|r| r["default"] == false).map(|r| r["id"].as_str().unwrap()).collect();
    assert_eq!(not_default, ["nix_closure"], "only the closure read needs a flag to run");
    assert_eq!(row("binary")["inputs"], serde_json::json!(["pip", "installed-lib", "claims"]));
    assert_eq!(row("go_binary")["inputs"], serde_json::json!(["pip", "claims"]));
    assert_eq!(row("maven")["inputs"], serde_json::json!(["claims"]));
    assert_eq!(row("cmake")["inputs"], serde_json::json!(["git-submodule"]));
    assert_eq!(row("npm")["inputs"], serde_json::json!([]));
    assert_eq!(row("file")["phase"], "resolved");
    assert_eq!(row("npm")["phase"], "tree");
}

#[test]
fn s1703_the_human_listing_holds_the_same_catalogers() {
    let o = waybill(&["catalogers", "list"]);
    assert!(o.status.success());
    let text = String::from_utf8(o.stdout).unwrap();
    let mut lines = text.lines();
    assert_eq!(lines.next().unwrap().split_whitespace().collect::<Vec<_>>(), ["ID", "PHASE", "DEFAULT", "TAGS", "INPUTS"]);
    let ids: Vec<&str> = lines.map(|l| l.split_whitespace().next().unwrap()).collect();
    let json: Vec<String> = listing().iter().map(|r| r["id"].as_str().unwrap().to_string()).collect();
    assert_eq!(ids, json);
}
