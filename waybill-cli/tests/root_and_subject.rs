//! Spec 2000: root and subject (#2149, #1867, #1585). Trees built in code,
//! as the spec's probe builds them. Synthetic names only.
#![allow(clippy::unwrap_used)]

use std::path::Path;
use std::process::Command;

use serde_json::Value;

use crate::common;

fn put(root: &Path, rel: &str, text: &str) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

fn scan(root: &Path) -> Value {
    let out_dir = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let out = out_dir.path().join("o.cdx.json");
    let o = Command::new(common::bin())
        .env("HOME", home.path())
        .env("WAYBILL_FIXED_TIMESTAMP", "2026-01-01T00:00:00Z")
        .args(["--offline", "sbom", "scan", "--path"])
        .arg(root)
        .args(["--no-deep-hash", "--format", "cyclonedx-json", "--output"])
        .arg(format!("cyclonedx-json={}", out.display()))
        .output()
        .unwrap();
    assert!(o.status.success(), "scan failed: {}", String::from_utf8_lossy(&o.stderr));
    serde_json::from_slice(&std::fs::read(out).unwrap()).unwrap()
}

fn root(d: &Value) -> String {
    d["metadata"]["component"]["bom-ref"].as_str().unwrap_or_default().to_string()
}

fn heuristic(d: &Value) -> Option<String> {
    let v = d["metadata"]["properties"]
        .as_array()?
        .iter()
        .find(|p| p["name"] == "waybill:root-selection-heuristic")?["value"]
        .as_str()?
        .to_string();
    let parsed: Value = serde_json::from_str(&v).ok()?;
    parsed["heuristic"].as_str().map(str::to_string)
}

const PY: &str = "[project]\nname = \"waybill-fixture-py\"\nversion = \"1.0.0\"\ndependencies = []\n";

/// US2 (#1867): a pip project's directory is its own, not its parent. With
/// a Go module in `x/` and a pip project in `x/py/`, the longest-common-prefix
/// rule picks the Go module; it used to see both at `x/` and pick neither.
#[test]
fn the_prefix_rule_reads_a_pip_projects_own_directory() {
    let dir = tempfile::tempdir().unwrap();
    put(dir.path(), "x/go.mod", "module example.com/waybill-fixture-x\n\ngo 1.22\n");
    put(dir.path(), "x/py/pyproject.toml", PY);
    let d = scan(dir.path());
    assert_eq!(root(&d), "pkg:golang/example.com/waybill-fixture-x@v0.0.0-unknown");
    assert_eq!(heuristic(&d).as_deref(), Some("longest-common-prefix"));
}

/// Control: two sibling projects, no prefix project, keep the placeholder.
#[test]
fn siblings_keep_the_placeholder() {
    let dir = tempfile::tempdir().unwrap();
    put(dir.path(), "a/go.mod", "module example.com/waybill-fixture-a\n\ngo 1.22\n");
    put(dir.path(), "b/pyproject.toml", PY);
    let d = scan(dir.path());
    assert_eq!(heuristic(&d).as_deref(), Some("synthetic-placeholder"), "{}", root(&d));
}

fn git(dir: &Path, args: &[&str]) {
    let o = Command::new("git").current_dir(dir).args(args).output().unwrap();
    assert!(o.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&o.stderr));
}

/// US3 (#1585): a project inside a declared git submodule is vendored code,
/// never the subject. The control is the same project outside one.
#[test]
fn a_submodules_project_is_never_the_subject() {
    let dir = tempfile::tempdir().unwrap();
    let t = dir.path();
    put(t, ".gitmodules", "[submodule \"x\"]\n\tpath = third_party/x\n\turl = https://github.com/example/waybill-fixture-x.git\n");
    put(t, "third_party/x/pyproject.toml", PY);
    put(t, "README.md", "repo\n");
    git(t, &["init", "-q"]);
    git(t, &["add", ".gitmodules", "README.md"]);
    git(t, &["update-index", "--add", "--cacheinfo", "160000,0123456789abcdef0123456789abcdef01234567,third_party/x"]);
    git(t, &["-c", "user.name=waybill", "-c", "user.email=waybill@example.invalid", "commit", "-qm", "init"]);
    let d = scan(t);
    assert_ne!(root(&d), "pkg:pypi/waybill-fixture-py@1.0.0", "the submodule's project became the subject");
    assert!(!serde_json::to_string(&d).unwrap().contains("waybill:root-in-submodule"), "an internal key was emitted");

    let control = tempfile::tempdir().unwrap();
    put(control.path(), "third_party/x/pyproject.toml", PY);
    assert_eq!(root(&scan(control.path())), "pkg:pypi/waybill-fixture-py@1.0.0");
}
