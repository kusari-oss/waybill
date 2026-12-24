//! Spec 2001: one subject across formats (#1634, #1507, #2059, #2060).
//! Trees built in code, as the spec's probe builds them. Synthetic names.
#![allow(clippy::unwrap_used)]

use std::path::Path;
use std::process::Command;

use serde_json::Value;

use crate::common;

struct Scan {
    cdx: Value,
    spdx2: Value,
    spdx3: Value,
    stderr: String,
}

fn put(root: &Path, rel: &str, text: &str) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

fn scan(root: &Path) -> Scan {
    let out = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let f = |n: &str| out.path().join(n);
    let o = Command::new(common::bin())
        .env("HOME", home.path())
        .env("WAYBILL_FIXED_TIMESTAMP", "2026-01-01T00:00:00Z")
        .env("NO_COLOR", "1")
        .args(["--offline", "sbom", "scan", "--path"])
        .arg(root)
        .args(["--no-deep-hash", "--format", "cyclonedx-json,spdx-2.3-json,spdx-3-json"])
        .arg("--output").arg(format!("cyclonedx-json={}", f("o.cdx.json").display()))
        .arg("--output").arg(format!("spdx-2.3-json={}", f("o.spdx.json").display()))
        .arg("--output").arg(format!("spdx-3-json={}", f("o.spdx3.json").display()))
        .output()
        .unwrap();
    assert!(o.status.success(), "scan failed: {}", String::from_utf8_lossy(&o.stderr));
    let read = |n: &str| -> Value { serde_json::from_slice(&std::fs::read(f(n)).unwrap()).unwrap() };
    Scan { cdx: read("o.cdx.json"), spdx2: read("o.spdx.json"), spdx3: read("o.spdx3.json"), stderr: String::from_utf8_lossy(&o.stderr).into_owned() }
}

/// The subject's package URL in each format.
fn subjects(s: &Scan) -> [String; 3] {
    let cdx = s.cdx["metadata"]["component"]["purl"].as_str().unwrap_or_default().to_string();
    let described = s.spdx2["documentDescribes"][0].as_str().unwrap_or_default();
    let spdx2 = s.spdx2["packages"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["SPDXID"] == described)
        .and_then(|p| p["externalRefs"].as_array()?.iter().find(|r| r["referenceType"] == "purl")?["referenceLocator"].as_str().map(str::to_string))
        .unwrap_or_default();
    let graph = s.spdx3["@graph"].as_array().unwrap();
    let doc = graph.iter().find(|e| e["type"] == "SpdxDocument").unwrap();
    let mut id = doc["rootElement"][0].as_str().unwrap_or_default().to_string();
    let by_id = |id: &str| graph.iter().find(|e| e["spdxId"] == id).cloned().unwrap_or(Value::Null);
    let mut e = by_id(&id);
    if e["type"] == "software_Sbom" {
        id = e["rootElement"][0].as_str().unwrap_or_default().to_string();
        e = by_id(&id);
    }
    let spdx3 = e["software_packageUrl"].as_str().unwrap_or_default().to_string();
    [cdx, spdx2, spdx3]
}

fn spdx_names(s: &Scan) -> [String; 2] {
    let doc = s.spdx3["@graph"].as_array().unwrap().iter().find(|e| e["type"] == "SpdxDocument").unwrap().clone();
    [s.spdx2["name"].as_str().unwrap_or_default().to_string(), doc["name"].as_str().unwrap_or_default().to_string()]
}

/// US1 (#1634, #1507): a component that shares the target's name is not the
/// subject. All three formats describe the placeholder.
#[test]
fn a_component_named_after_the_target_is_not_the_subject() {
    let dir = tempfile::tempdir().unwrap();
    let t = dir.path().join("zlib");
    put(&t, "CMakeLists.txt", "cmake_minimum_required(VERSION 3.20)\nfind_package(ZLIB REQUIRED)\n");
    let s = scan(&t);
    let want = "pkg:generic/zlib@0.0.0".to_string();
    assert_eq!(subjects(&s), [want.clone(), want.clone(), want]);
}

fn git(dir: &Path, args: &[&str]) {
    let o = Command::new("git").current_dir(dir).args(args).output().unwrap();
    assert!(o.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&o.stderr));
}

fn two_modules(t: &Path) {
    put(t, "a/go.mod", "module example.com/waybill-fixture-a\n\ngo 1.22\n");
    put(t, "b/go.mod", "module example.com/waybill-fixture-b\n\ngo 1.22\n");
}

const HEURISTIC_WARNING: &str = "root-component selected via heuristic";
const NAME_WARNING: &str = "SPDX document name uses repository identity without a revision";

/// US2 (#2059, #2060): a clean checkout is the subject at its commit. The
/// SPDX names carry the commit, and neither the heuristic warning nor the
/// missing-revision warning is logged.
#[test]
fn a_clean_checkout_is_named_at_its_commit_without_warnings() {
    let dir = tempfile::tempdir().unwrap();
    let t = dir.path();
    two_modules(t);
    git(t, &["init", "-q"]);
    git(t, &["remote", "add", "origin", "https://github.com/example/waybill-fixture-repo.git"]);
    git(t, &["add", "-A"]);
    git(t, &["-c", "user.name=waybill", "-c", "user.email=waybill@example.invalid", "commit", "-qm", "init"]);
    let head = String::from_utf8(Command::new("git").current_dir(t).args(["rev-parse", "HEAD"]).output().unwrap().stdout).unwrap().trim().to_string();
    let s = scan(t);
    let want = format!("pkg:github/example/waybill-fixture-repo@{head}");
    assert_eq!(subjects(&s), [want.clone(), want.clone(), want]);
    let name = format!("example/waybill-fixture-repo {head}");
    assert_eq!(spdx_names(&s), [name.clone(), name]);
    assert!(!s.stderr.contains(HEURISTIC_WARNING), "{}", s.stderr);
    assert!(!s.stderr.contains(NAME_WARNING), "{}", s.stderr);
}

/// Control: the same projects outside a checkout keep the placeholder and
/// the heuristic warning.
#[test]
fn a_placeholder_outside_a_checkout_still_warns() {
    let dir = tempfile::tempdir().unwrap();
    two_modules(dir.path());
    let s = scan(dir.path());
    assert!(s.stderr.contains(HEURISTIC_WARNING), "{}", s.stderr);
}
