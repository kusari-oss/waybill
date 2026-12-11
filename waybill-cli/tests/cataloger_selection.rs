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

#[allow(unused_imports)]

use crate::common;
#[allow(unused_imports)]
use crate::corpus_harness_195;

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
    assert_eq!(rows.len(), 45);
}

#[test]
fn s1703_the_listing_says_what_runs_by_default_and_what_each_reads() {
    let rows = listing();
    let row = |id: &str| rows.iter().find(|r| r["id"] == id).unwrap().clone();
    let not_default: Vec<&str> =
        rows.iter().filter(|r| r["default"] == false).map(|r| r["id"].as_str().unwrap()).collect();
    assert_eq!(not_default, ["nix_closure"], "only the closure read needs a flag to run");
    assert_eq!(row("binary")["inputs"], serde_json::json!(["pip", "installed-lib", "therock", "claims"]));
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

// ---------------------------------------------------------------------
// Reading a scan
// ---------------------------------------------------------------------

/// Every component's PURL, nested ones and the root included, without the
/// synthetic placeholder root.
fn purls(run: &Run) -> std::collections::BTreeSet<String> {
    let mut out = std::collections::BTreeSet::new();
    let mut stack: Vec<&Value> = run.cdx["components"].as_array().into_iter().flatten().collect();
    stack.push(&run.cdx["metadata"]["component"]);
    while let Some(c) = stack.pop() {
        if let Some(p) = c["purl"].as_str() {
            if !p.starts_with("pkg:generic/waybill-fixture-root@") {
                out.insert(p.to_string());
            }
        }
        stack.extend(c["components"].as_array().into_iter().flatten());
    }
    out
}

/// A document-scope string, the same in all three formats.
fn doc_string(run: &Run, field: &str) -> Option<String> {
    let cdx = run.cdx["metadata"]["properties"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|p| p["name"] == field)
        .and_then(|p| p["value"].as_str())
        .map(str::to_string);
    for doc in [&run.spdx, &run.spdx3] {
        assert_eq!(spdx_envelope(doc, field).map(|v| v.as_str().map(str::to_string).unwrap_or_else(|| v.to_string())), cdx, "{field}");
    }
    cdx
}

fn spdx_envelope(doc: &Value, field: &str) -> Option<Value> {
    doc["annotations"]
        .as_array()
        .into_iter()
        .flatten()
        .chain(doc["@graph"].as_array().into_iter().flatten().filter(|e| e["type"] == "Annotation"))
        .find_map(|a| {
            let env: Value = serde_json::from_str(a["comment"].as_str().or_else(|| a["statement"].as_str())?).ok()?;
            (env["field"] == field).then(|| env["value"].clone())
        })
}

fn completeness(run: &Run) -> String {
    doc_string(run, "waybill:graph-completeness").unwrap()
}

fn reasons(run: &Run) -> String {
    doc_string(run, "waybill:graph-completeness-reason").unwrap_or_default()
}

/// C255 as `(cataloger, reason, input)`, sorted.
fn failures(run: &Run) -> Vec<(String, String, String)> {
    let Some(text) = doc_string(run, "waybill:cataloger-failures") else { return Vec::new() };
    let mut v: Vec<(String, String, String)> = serde_json::from_str::<Vec<Value>>(&text)
        .unwrap()
        .iter()
        .map(|f| {
            let s = |k: &str| f[k].as_str().unwrap_or_default().to_string();
            (s("cataloger"), s("reason"), s("input"))
        })
        .collect();
    v.sort();
    v
}

/// The CycloneDX aggregate of the composition holding `ecosystem`'s
/// components, and whether both SPDX formats list it as complete.
fn ecosystem_claim(run: &Run, ecosystem: &str) -> (Option<String>, bool) {
    let prefix = format!("pkg:{ecosystem}/");
    let cdx = run.cdx["compositions"].as_array().into_iter().flatten().find_map(|c| {
        let holds = c["assemblies"].as_array().into_iter().flatten().any(|a| a.as_str().is_some_and(|s| s.starts_with(&prefix)));
        holds.then(|| c["aggregate"].as_str().unwrap().to_string())
    });
    let complete: Vec<bool> = [&run.spdx, &run.spdx3]
        .iter()
        .map(|d| {
            spdx_envelope(d, "compositions").is_some_and(|v| {
                v["complete_ecosystems"].as_array().into_iter().flatten().any(|e| e == ecosystem)
            })
        })
        .collect();
    assert_eq!(complete[0], complete[1], "the SPDX formats disagree about {ecosystem}");
    (cdx, complete[0])
}

/// A selected scan of the multi-ecosystem tree.
fn selected(terms: &str, extra: &[&str]) -> Run {
    let (_dir, root) = tree(multi_tree);
    let arg = format!("--catalogers={terms}");
    let mut args = vec![arg.as_str()];
    args.extend_from_slice(extra);
    let run = scan(&root, &args);
    assert!(run.written, "{terms}: {}", run.stderr);
    run
}

fn baseline_run() -> Run {
    let (_dir, root) = tree(multi_tree);
    scan(&root, &[])
}

// ---------------------------------------------------------------------
// US2: choosing which catalogers run
// ---------------------------------------------------------------------

/// FR-012, SC-005: a selection equal to the default set is no selection.
#[test]
fn s1703_a_selection_equal_to_the_default_set_changes_nothing() {
    for terms in ["+npm", "-nix_closure", "-npm,+npm"] {
        let (_dir, root) = tree(multi_tree);
        let arg = format!("--catalogers={terms}");
        let run = scan(&root, &[&arg]);
        for (s, d) in ["cdx.json", "spdx.json", "spdx3.json", "warnings.txt", "status.txt"].iter().zip(documents(&run)) {
            check(&format!("baseline-default.{s}"), &d);
        }
    }
}

/// SC-002: removing a cataloger removes exactly its components.
#[test]
fn s1703_removing_a_cataloger_removes_exactly_its_components() {
    let all = purls(&baseline_run());
    let run = selected("-npm", &[]);
    let want: std::collections::BTreeSet<String> = all.iter().filter(|p| !p.starts_with("pkg:npm/")).cloned().collect();
    assert_eq!(purls(&run), want);
    assert_eq!(run.status, 0);
}

/// SC-002: replacing the default set with a tag keeps exactly its
/// components.
#[test]
fn s1703_a_tag_keeps_exactly_its_ecosystem() {
    let run = selected("ecosystem:pypi", &[]);
    assert_eq!(purls(&run).into_iter().collect::<Vec<_>>(), ["pkg:pypi/waybill-fixture-py@2.0.0"]);
    // The file tier did not run either: no `file` component.
    assert!(run.cdx["components"].as_array().unwrap().iter().all(|c| c["type"] != "file"));
}

/// Research R3, T006: a pinned cataloger leaves everyone else's output
/// where it was.
#[test]
fn s1703_deselecting_a_pinned_cataloger_leaves_the_others_unchanged() {
    let all = purls(&baseline_run());
    let run = selected("-cargo", &[]);
    let want: std::collections::BTreeSet<String> = all.iter().filter(|p| !p.starts_with("pkg:cargo/")).cloned().collect();
    assert_eq!(purls(&run), want);
}

/// Removing every cataloger runs, finds nothing, and exits 0.
#[test]
fn s1703_removing_every_cataloger_finds_nothing() {
    let ids: Vec<String> = listing().iter().map(|r| format!("-{}", r["id"].as_str().unwrap())).collect();
    let run = selected(&ids.join(","), &[]);
    assert_eq!(run.status, 0);
    assert!(purls(&run).is_empty(), "{:?}", purls(&run));
}

/// FR-007, SC-003: a refused selection stops the scan before anything
/// runs: exit 1, the error, no document, no cataloger's log line.
#[test]
fn s1703_a_refused_selection_runs_nothing() {
    for (terms, extra, message) in [
        ("nope", &[][..], "--catalogers: unknown cataloger or tag: nope"),
        ("-npm,-ecosystem:nope,-colour:red", &[][..], "--catalogers: unknown cataloger or tag: -ecosystem:nope, -colour:red"),
        ("npm,-pip", &[][..], "--catalogers: mix bare terms (replace) or +/- terms (adjust), not both"),
        ("npm,,pip", &[][..], "--catalogers: empty term"),
        ("", &[][..], "--catalogers: empty term"),
        ("+binary", &["--no-binary-scan=all"][..], "--catalogers: +binary contradicts --no-binary-scan=all"),
        ("go_binary", &["--no-binary-scan=go"][..], "--catalogers: go_binary contradicts --no-binary-scan=go"),
        ("+npm", &["--no-package-db"][..], "--catalogers: +npm contradicts --no-package-db"),
        ("+file", &["--file-inventory=off"][..], "--catalogers: +file contradicts --file-inventory=off"),
        ("+nix_closure", &[][..], "--catalogers: +nix_closure contradicts the absence of --nix-closure"),
    ] {
        let (_dir, root) = tree(multi_tree);
        let arg = format!("--catalogers={terms}");
        let mut args = vec![arg.as_str()];
        args.extend_from_slice(extra);
        let run = scan(&root, &args);
        assert_eq!(run.status, 1, "{terms}: {}", run.stderr);
        assert!(!run.written && run.cdx.is_null(), "{terms}: a document was written");
        assert!(run.stderr.contains(message), "{terms}: {}", run.stderr);
        assert!(!run.stderr.contains(" INFO "), "{terms}: something ran: {}", run.stderr);
    }
}

/// A removal names a cataloger a flag turned on: it is a deselection, not
/// a contradiction. The closure read is the one a flag turns on; with no
/// `flake.nix` its admission refuses it before running `nix` (none is on
/// the scan's `PATH`).
#[test]
fn s1703_removing_a_flag_enabled_cataloger_is_a_deselection() {
    let run = selected("-nix_closure", &["--nix-closure"]);
    assert_eq!(run.status, 0, "{}", run.stderr);
    assert!(failures(&run).contains(&("nix_closure".into(), "deselected".into(), String::new())), "{:?}", failures(&run));
}

/// An opened archive's scan uses the selection.
#[test]
fn s1703_an_archive_members_scan_uses_the_selection() {
    use common::archives::{file, gzip, tar};
    let build = |root: &Path| {
        put(root, "dist/waybill-fixture-bundle.tar.gz", &gzip(&tar(&[file("requirements.txt", b"waybill-fixture-inner==1.0.0\n")])));
        put(root, "requirements.txt", b"waybill-fixture-outer==1.0.0\n");
    };
    let (_dir, root) = tree(build);
    let all = scan(&root, &[]);
    assert!(purls(&all).contains("pkg:pypi/waybill-fixture-inner@1.0.0"), "{:?}", purls(&all));
    let run = scan(&root, &["--catalogers=-pip"]);
    assert!(purls(&run).iter().all(|p| !p.starts_with("pkg:pypi/")), "{:?}", purls(&run));
}

// ---------------------------------------------------------------------
// US3: a deselection is the operator's choice, not a failure
// ---------------------------------------------------------------------

/// SC-004, from measurements/dependencies.md: each producer's consumers.
#[test]
fn s1703_deselecting_a_producer_records_its_consumers_without_alarm() {
    for (producer, consumers) in [
        ("pip", &["binary", "go_binary"][..]),
        ("installed-lib", &["binary"][..]),
        ("git-submodule", &["cmake"][..]),
        ("dpkg", &["binary", "go_binary", "licence_files", "maven"][..]),
        ("apk", &["binary", "go_binary", "licence_files", "maven"][..]),
        ("alpm", &["binary", "go_binary", "licence_files", "maven"][..]),
        ("opkg", &["binary", "go_binary", "licence_files", "maven"][..]),
        ("rpm", &["binary", "go_binary", "licence_files", "maven"][..]),
        ("ipk_file", &["binary", "go_binary", "licence_files", "maven"][..]),
    ] {
        let run = selected(&format!("-{producer}"), &[]);
        let mut want: Vec<(String, String, String)> = consumers
            .iter()
            .map(|c| ((*c).to_string(), "input-deselected".to_string(), producer.to_string()))
            .collect();
        want.push((producer.to_string(), "deselected".to_string(), String::new()));
        // Spec 1718: the entries-stage pass where each affected cataloger's
        // output joins records it once (`binary`, `licence_files`), as does
        // the one reading a deselected `installed-lib` itself.
        for (cataloger, pass) in [("binary", "pass:binary-join"), ("licence_files", "pass:licence-attach")] {
            if consumers.contains(&cataloger) {
                want.push((pass.to_string(), "input-deselected".to_string(), cataloger.to_string()));
            }
        }
        if producer == "installed-lib" {
            want.push(("pass:installed-lib-resolve".to_string(), "input-deselected".to_string(), producer.to_string()));
        }
        want.sort();
        assert_eq!(failures(&run), want, "{producer}");
        assert_eq!(completeness(&run), "partial", "{producer}: {}", reasons(&run));
        assert!(reasons(&run).contains(&format!("cataloger-deselected: {producer}")), "{producer}: {}", reasons(&run));
        assert!(!reasons(&run).contains("input-unavailable"), "{producer}: {}", reasons(&run));
        // An assembly claim (not the shared dependencies-only record).
        let unknown = run.cdx["compositions"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|c| c["aggregate"] == "unknown" && c["assemblies"].is_array());
        for c in unknown {
            // The file tier's own group is `unknown` in every scan (spec 1677).
            assert!(
                c["assemblies"].as_array().unwrap().iter().all(|a| a.as_str().unwrap().starts_with("pkg:generic/file-tier")),
                "{producer}: {c}"
            );
        }
    }
}

/// SC-004: the same producer lost by failure is still a failure.
#[test]
fn s1703_a_failed_producer_still_makes_the_scan_unknown() {
    let build = |root: &Path| {
        multi_tree(root);
        // Spec 1696: a dpkg database that is not UTF-8 text is unreadable.
        put(root, "var/lib/dpkg/status", b"Package: waybill-fixture-libalpha\n\xff\xfe\n");
    };
    let (_dir, root) = tree(build);
    let run = scan(&root, &[]);
    assert_eq!(completeness(&run), "unknown", "{}", reasons(&run));
    assert!(failures(&run).contains(&("maven".into(), "input-unavailable".into(), "dpkg".into())), "{:?}", failures(&run));
}

/// SC-004a: a deselected cataloger's ecosystem, still present through
/// another cataloger, is `incomplete` in all three formats; an absent one
/// gets no composition.
#[test]
fn s1703_a_deselected_ecosystem_is_incomplete_never_unknown() {
    let base = baseline_run();
    assert_eq!(ecosystem_claim(&base, "pypi"), (Some("complete".to_string()), true));
    // `pants` covers pypi; pip still finds this tree's pypi package.
    let run = selected("-pants", &[]);
    assert_eq!(ecosystem_claim(&run, "pypi"), (Some("incomplete".to_string()), false));
    // `npm` alone covers npm; its components are gone, and so is the group.
    let run = selected("-npm", &[]);
    assert_eq!(ecosystem_claim(&run, "npm"), (None, false));
}

/// FR-009a: the reason names only catalogers of the default set.
#[test]
fn s1703_the_reason_names_only_what_would_have_run() {
    let run = selected("ecosystem:pypi", &[]);
    let r = reasons(&run);
    let named: Vec<&str> = r
        .split("; ")
        .find_map(|code| code.strip_prefix("cataloger-deselected: "))
        .unwrap_or_else(|| panic!("{r}"))
        .split(", ")
        .collect();
    assert!(named.contains(&"npm") && named.contains(&"file"), "{r}");
    for kept_or_never_default in ["pip", "pants", "nix_closure"] {
        assert!(!named.contains(&kept_or_never_default), "{kept_or_never_default}: {r}");
    }
}

/// Research R2: the root is inferred from what ran, as for a tree without
/// the deselected projects.
#[test]
fn s1703_the_root_is_the_one_a_tree_without_the_deselected_projects_gives() {
    let run = selected("-npm", &[]);
    let without = |root: &Path| {
        multi_tree(root);
        std::fs::remove_dir_all(root.join("web")).unwrap();
    };
    let (_dir, root) = tree(without);
    let other = scan(&root, &[]);
    assert_eq!(run.cdx["metadata"]["component"]["purl"], other.cdx["metadata"]["component"]["purl"]);
    assert_eq!(run.cdx["metadata"]["component"]["purl"], "pkg:cargo/waybill-fixture-rs@0.1.0");
}

/// `--fail-on-lost-reader` is not set off by a choice.
#[test]
fn s1703_a_deselection_is_not_a_lost_reader() {
    let run = selected("-pip,-dpkg", &["--fail-on-lost-reader"]);
    assert_eq!(run.status, 0, "{}", run.stderr);
}

// ---------------------------------------------------------------------
// FR-010: the record of which catalogers ran (C256)
// ---------------------------------------------------------------------

fn record(run: &Run) -> Option<Value> {
    doc_string(run, "waybill:catalogers-selected").map(|s| serde_json::from_str(&s).unwrap())
}

#[test]
fn s1703_a_selected_scan_records_what_ran_in_all_three_formats() {
    let run = selected("-npm", &[]);
    let r = record(&run).expect("no C256 after -npm");
    assert_eq!(r["deselected"], serde_json::json!(["npm"]));
    assert!(r.get("added").is_none(), "added is empty in this part: {r}");
    let ran: Vec<&str> = r["ran"].as_array().unwrap().iter().map(|v| v.as_str().unwrap()).collect();
    let mut sorted = ran.clone();
    sorted.sort_unstable();
    assert_eq!(ran, sorted);
    assert_eq!(ran.len(), 43, "45 catalogers, less npm and the closure read: {ran:?}");
    assert!(!ran.contains(&"npm") && !ran.contains(&"nix_closure"));

    let r = record(&selected("ecosystem:pypi", &[])).unwrap();
    assert_eq!(r["ran"], serde_json::json!(["pants", "pip"]));
    assert_eq!(r["deselected"].as_array().unwrap().len(), 42);

    // The record's keys are sorted, as every JSON row's are.
    let text = doc_string(&run, "waybill:catalogers-selected").unwrap();
    assert!(text.starts_with(r#"{"deselected":["npm"],"ran":["#), "{text}");
}

#[test]
fn s1703_no_record_without_a_different_set() {
    assert!(record(&baseline_run()).is_none());
    assert!(record(&selected("+npm", &[])).is_none());
    assert!(record(&selected("-nix_closure", &[])).is_none());
}

/// Equivalent expressions give the same record.
#[test]
fn s1703_equivalent_selections_give_the_same_record() {
    let removal = doc_string(&selected("-npm", &[]), "waybill:catalogers-selected").unwrap();
    let rest: Vec<String> = listing()
        .iter()
        .filter(|r| r["default"] == true && r["id"] != "npm")
        .map(|r| r["id"].as_str().unwrap().to_string())
        .collect();
    let replacement = doc_string(&selected(&rest.join(","), &[]), "waybill:catalogers-selected").unwrap();
    assert_eq!(removal, replacement);
    let by_tag = doc_string(&selected("-ecosystem:npm", &[]), "waybill:catalogers-selected").unwrap();
    assert_eq!(removal, by_tag);
}

/// The multi-ecosystem tree without the ELF library and the script: a tree
/// whose default scan is `complete`, so a deselection's own effect on the
/// verdict and on the root's claim can be seen (mutations M9, M13).
fn complete_tree(root: &Path) {
    multi_tree(root);
    std::fs::remove_dir_all(root.join("lib")).unwrap();
    std::fs::remove_dir_all(root.join("bin")).unwrap();
}

/// The aggregate of the composition listing the root's dependencies.
fn root_dependencies_claim(run: &Run) -> String {
    let root = run.cdx["metadata"]["component"]["bom-ref"].as_str().unwrap();
    run.cdx["compositions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["dependencies"].as_array().is_some_and(|d| d.iter().any(|r| r == root)))
        .and_then(|c| c["aggregate"].as_str())
        .unwrap_or_else(|| panic!("no composition lists the root's dependencies"))
        .to_string()
}

/// FR-009a: a deselection lowers `complete` to `partial`, and the root's
/// own claim to `incomplete`, never to `unknown`.
#[test]
fn s1703_a_deselection_lowers_complete_to_partial_and_the_root_to_incomplete() {
    let (_dir, root) = tree(complete_tree);
    let base = scan(&root, &[]);
    assert_eq!(completeness(&base), "complete", "{}", reasons(&base));
    assert_eq!(root_dependencies_claim(&base), "complete");
    let run = scan(&root, &["--catalogers=-pants"]);
    assert_eq!(completeness(&run), "partial", "{}", reasons(&run));
    assert_eq!(reasons(&run), "cataloger-deselected: pants");
    assert_eq!(root_dependencies_claim(&run), "incomplete");
}

/// `--catalogers -npm`, with a space, is a removal, not the option `-n`.
#[test]
fn s1703_a_removal_can_follow_the_option_after_a_space() {
    let (_dir, root) = tree(multi_tree);
    let spaced = scan(&root, &["--catalogers", "-npm"]);
    assert_eq!(spaced.status, 0, "{}", spaced.stderr);
    let joined = scan(&root, &["--catalogers=-npm"]);
    assert_eq!(documents(&spaced), documents(&joined));
    // A flag given where the terms belong is an unknown term, and is named.
    let swallowed = scan(&root, &["--catalogers", "--no-hashes"]);
    assert_eq!(swallowed.status, 1);
    assert!(swallowed.stderr.contains("unknown cataloger or tag: --no-hashes"), "{}", swallowed.stderr);
}
