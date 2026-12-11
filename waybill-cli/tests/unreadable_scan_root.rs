//! Spec 1702 (#1879): a scan root the scanner cannot read is refused,
//! instead of yielding an empty document that says the graph is complete.
//!
//! The baseline under `tests/fixtures/unreadable_scan_root/` (a readable
//! root whose only subdirectory cannot be read: a partial loss, #1864) was
//! written at the base commit (`WAYBILL_UPDATE_UNREADABLE_ROOT_BASELINE=1`)
//! and must not change.
//!
//! Mode tests need a user that permissions bind. Run as root, each prints
//! `S1702-MODE-TESTS-SKIPPED` with the reason and returns, except under CI
//! (`CI` set), where that fails: nextest hides a passing test's output, so a
//! skip there could not be seen.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

#[allow(unused_imports)]

use crate::common;
#[allow(unused_imports)]
use crate::corpus_harness_195;

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use corpus_harness_195::layer2_golden::mask_nondeterministic;
use serde_json::Value;

const SKIPPED: &str = "S1702-MODE-TESTS-SKIPPED";

fn set_mode(p: &Path, mode: u32) {
    std::fs::set_permissions(p, std::fs::Permissions::from_mode(mode)).unwrap();
}

/// Restores a directory's mode when dropped, so the temporary directory
/// holding it can be removed whatever the test did.
struct Restore(PathBuf);

impl Drop for Restore {
    fn drop(&mut self) {
        let _ = std::fs::set_permissions(&self.0, std::fs::Permissions::from_mode(0o755));
    }
}

/// Whether permissions bind this user: root lists a mode-000 directory.
fn permissions_bind() -> bool {
    let d = tempfile::tempdir().unwrap();
    let locked = d.path().join("locked");
    std::fs::create_dir(&locked).unwrap();
    set_mode(&locked, 0o000);
    let listed = std::fs::read_dir(&locked).is_ok();
    set_mode(&locked, 0o755);
    if listed {
        // nextest does not print a passing test's output, so a skip in CI
        // would be invisible and the lane green with the refusal untested.
        // In CI (GitHub Actions sets `CI`), a skip is a failure.
        assert!(
            std::env::var_os("CI").is_none(),
            "the effective user can list a mode-000 directory, so the mode tests cannot run; CI must run them as a non-root user"
        );
        eprintln!("{SKIPPED}: the effective user can list a mode-000 directory (root?); the mode tests prove nothing here");
    }
    !listed
}

/// A tree whose root holds one manifest.
fn tree() -> (tempfile::TempDir, PathBuf) {
    let d = tempfile::tempdir().unwrap();
    let root = d.path().join("waybill-fixture-root");
    std::fs::create_dir(&root).unwrap();
    std::fs::write(root.join("requirements.txt"), "waybill-fixture-pylib==1.2.3\n").unwrap();
    (d, root)
}

struct Out {
    status: i32,
    stderr: String,
    cdx: Option<Value>,
    spdx: Option<Value>,
    spdx3: Option<Value>,
    warnings: Vec<String>,
}

fn scan(path: &Path, extra: &[&str]) -> Out {
    let out = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let files = [
        out.path().join("waybill.cdx.json"),
        out.path().join("waybill.spdx.json"),
        out.path().join("waybill.spdx3.json"),
    ];
    let mut cmd = Command::new(common::bin());
    common::normalize::apply_placeholder_version(&mut cmd);
    let o = cmd
        .env("HOME", home.path())
        .env("WAYBILL_FIXED_TIMESTAMP", "2026-01-01T00:00:00Z")
        .env("NO_COLOR", "1")
        .env("PATH", out.path())
        .env_remove("RUST_BACKTRACE")
        .env_remove("RUST_LIB_BACKTRACE")
        .arg("--offline")
        .args(["sbom", "scan", "--path"])
        .arg(path)
        .args(["--no-deep-hash", "--root-name", "waybill-fixture-root", "--root-version", "1"])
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
    let read = |p: &PathBuf| p.is_file().then(|| serde_json::from_slice(&std::fs::read(p).unwrap()).unwrap());
    let stderr = String::from_utf8_lossy(&o.stderr).to_string();
    let mut warnings: Vec<String> =
        stderr.lines().filter_map(|l| l.split_once(" WARN ").map(|(_, rest)| rest.to_string())).collect();
    warnings.sort();
    Out {
        status: o.status.code().unwrap(),
        stderr,
        cdx: read(&files[0]),
        spdx: read(&files[1]),
        spdx3: read(&files[2]),
        warnings,
    }
}

fn components(doc: &Value) -> usize {
    doc["components"].as_array().map_or(0, Vec::len)
}

/// The refusal: status 1, the message naming the path, no document.
fn assert_refused(out: &Out, path: &Path) {
    assert_eq!(out.status, 1, "{}", out.stderr);
    assert!(out.stderr.contains("--path must be a readable directory:"), "{}", out.stderr);
    assert!(out.stderr.contains(&path.display().to_string()), "the path is not named: {}", out.stderr);
    assert!(out.cdx.is_none() && out.spdx.is_none() && out.spdx3.is_none(), "a document was written");
}

// ---------------------------------------------------------------------
// User Story 1: `sbom scan --path`
// ---------------------------------------------------------------------

#[test]
fn a_root_that_cannot_be_listed_is_refused() {
    if !permissions_bind() {
        return;
    }
    for mode in [0o000, 0o111] {
        let (_d, root) = tree();
        let _restore = Restore(root.clone());
        set_mode(&root, mode);
        assert_refused(&scan(&root, &[]), &root);
    }
}

/// Mode 444: the root lists, but its entries cannot be examined, so the
/// scan would see nothing.
#[test]
fn a_root_whose_entries_cannot_be_examined_is_refused() {
    if !permissions_bind() {
        return;
    }
    let (_d, root) = tree();
    let _restore = Restore(root.clone());
    set_mode(&root, 0o444);
    assert_refused(&scan(&root, &[]), &root);
}

#[test]
fn a_link_to_an_unreadable_directory_is_refused() {
    if !permissions_bind() {
        return;
    }
    let (d, root) = tree();
    let _restore = Restore(root.clone());
    set_mode(&root, 0o000);
    let link = d.path().join("waybill-fixture-link");
    std::os::unix::fs::symlink(&root, &link).unwrap();
    assert_refused(&scan(&link, &[]), &link);
}

/// Controls: a readable root (mode 555 and the default) and an empty one
/// are scanned as before.
#[test]
fn readable_roots_are_scanned() {
    let (_d, root) = tree();
    let out = scan(&root, &[]);
    assert_eq!(out.status, 0, "{}", out.stderr);
    assert_eq!(components(out.cdx.as_ref().unwrap()), 1);
    let _restore = Restore(root.clone());
    set_mode(&root, 0o555);
    let out = scan(&root, &[]);
    assert_eq!(out.status, 0, "{}", out.stderr);
    assert_eq!(components(out.cdx.as_ref().unwrap()), 1);
    let empty = tempfile::tempdir().unwrap();
    let out = scan(empty.path(), &[]);
    assert_eq!(out.status, 0, "an empty directory is not refused: {}", out.stderr);
    assert!(out.cdx.is_some());
}

// ---------------------------------------------------------------------
// The partial loss (#1864): unchanged
// ---------------------------------------------------------------------

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/unreadable_scan_root")
}

fn check(name: &str, actual: &str) {
    let path = fixtures().join(name);
    if std::env::var_os("WAYBILL_UPDATE_UNREADABLE_ROOT_BASELINE").is_some() {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, actual).unwrap();
        return;
    }
    let want = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    assert_eq!(want, actual, "{name} differs from the saved baseline");
}

fn stable(doc: &Value, root: &Path) -> String {
    let mut v = mask_nondeterministic(doc);
    if let Some(meta) = v.get_mut("metadata").and_then(Value::as_object_mut) {
        meta.remove("tools");
    }
    let mut text = serde_json::to_string_pretty(&v).unwrap() + "\n";
    let real = std::fs::canonicalize(root).unwrap();
    for p in [real.to_str().unwrap(), root.to_str().unwrap()] {
        text = text.replace(p, "<root>").replace(p.trim_start_matches('/'), "<root>");
    }
    text
}

/// A readable root whose only subdirectory cannot be read: its first entry
/// may be that subdirectory, and it is still scanned exactly as before. This
/// is the guard that the root check never refuses a partly unreadable tree.
#[test]
fn a_partly_unreadable_tree_is_unchanged() {
    if !permissions_bind() {
        return;
    }
    let (_d, root) = tree();
    let locked = root.join("a-locked");
    std::fs::create_dir(&locked).unwrap();
    std::fs::write(locked.join("requirements.txt"), "waybill-fixture-other==2.0\n").unwrap();
    let _restore = Restore(locked.clone());
    set_mode(&locked, 0o000);
    let out = scan(&root, &[]);
    assert_eq!(out.status, 0, "{}", out.stderr);
    for (name, doc) in [("cdx.json", &out.cdx), ("spdx.json", &out.spdx), ("spdx3.json", &out.spdx3)] {
        check(&format!("partly-unreadable.{name}"), &stable(doc.as_ref().unwrap(), &root));
    }
    check("partly-unreadable.warnings.txt", &(out.warnings.join("\n") + "\n"));
    check("partly-unreadable.status.txt", &format!("{}\n", out.status));
}

// ---------------------------------------------------------------------
// User Story 2: the other commands that take a directory
// ---------------------------------------------------------------------

/// Runs waybill with `args` and returns (status, stderr, stdout).
fn run(args: &[&std::ffi::OsStr]) -> (i32, String, String) {
    let home = tempfile::tempdir().unwrap();
    let o = Command::new(common::bin())
        .env("HOME", home.path())
        .env("NO_COLOR", "1")
        .env("PATH", home.path())
        .env_remove("RUST_BACKTRACE")
        .env_remove("RUST_LIB_BACKTRACE")
        .args(args)
        .output()
        .unwrap();
    (
        o.status.code().unwrap(),
        String::from_utf8_lossy(&o.stderr).to_string(),
        String::from_utf8_lossy(&o.stdout).to_string(),
    )
}

fn os(s: &str) -> &std::ffi::OsStr {
    std::ffi::OsStr::new(s)
}

#[test]
fn repo_report_refuses_an_unreadable_root() {
    if !permissions_bind() {
        return;
    }
    let (_d, root) = tree();
    let (status, stderr, stdout) = run(&[os("repo"), os("report"), os("--path"), root.as_os_str()]);
    assert_eq!(status, 0, "control: {stderr}");
    assert!(stdout.contains("\"totals\""), "control: a report was written");
    let _restore = Restore(root.clone());
    set_mode(&root, 0o000);
    let (status, stderr, stdout) = run(&[os("repo"), os("report"), os("--path"), root.as_os_str()]);
    assert_eq!(status, 1, "{stderr}");
    assert!(stderr.contains("cannot read --path") && stderr.contains("cannot list it"), "{stderr}");
    assert!(stdout.trim().is_empty(), "a report was written: {stdout}");
}

#[test]
fn an_unreadable_helm_chart_directory_is_refused() {
    if !permissions_bind() {
        return;
    }
    let d = tempfile::tempdir().unwrap();
    let chart = d.path().join("waybill-fixture-chart");
    std::fs::create_dir(&chart).unwrap();
    std::fs::write(chart.join("Chart.yaml"), "apiVersion: v2\nname: waybill-fixture-chart\nversion: 1.0.0\n").unwrap();
    let out = d.path().join("o.json");
    let target = format!("cyclonedx-json={}", out.display());
    let args = |c: &Path| -> Vec<std::ffi::OsString> {
        ["--offline", "sbom", "scan", "--helm-chart"]
            .iter()
            .map(|s| s.into())
            .chain([c.as_os_str().to_owned(), "--output".into(), target.clone().into()])
            .collect()
    };
    let call = |c: &Path| {
        let a = args(c);
        run(&a.iter().map(|s| s.as_os_str()).collect::<Vec<_>>())
    };
    let (status, stderr, _) = call(&chart);
    assert_eq!(status, 0, "control: {stderr}");
    assert!(out.is_file(), "control: the document was written");
    std::fs::remove_file(&out).unwrap();
    let _restore = Restore(chart.clone());
    set_mode(&chart, 0o000);
    let (status, stderr, _) = call(&chart);
    assert_eq!(status, 1, "{stderr}");
    assert!(stderr.contains("--helm-chart path") && stderr.contains("is not readable"), "{stderr}");
    assert!(!out.exists(), "a document was written");
}

/// `--cmake-build-tree`'s errors are clap's (spec 1653), so it exits 2.
#[test]
fn an_unreadable_cmake_build_tree_is_refused() {
    if !permissions_bind() {
        return;
    }
    let (d, root) = tree();
    let bt = d.path().join("waybill-fixture-build");
    std::fs::create_dir(&bt).unwrap();
    let out = d.path().join("o.json");
    let target = format!("cyclonedx-json={}", out.display());
    let call = || {
        run(&[
            os("--offline"),
            os("sbom"),
            os("scan"),
            os("--path"),
            root.as_os_str(),
            os("--cmake-build-tree"),
            bt.as_os_str(),
            os("--output"),
            os(&target),
        ])
    };
    let (status, stderr, _) = call();
    assert_eq!(status, 0, "control: {stderr}");
    std::fs::remove_file(&out).unwrap();
    let _restore = Restore(bt.clone());
    set_mode(&bt, 0o000);
    let (status, stderr, _) = call();
    assert_eq!(status, 2, "{stderr}");
    assert!(stderr.contains("is not readable"), "{stderr}");
    assert!(!out.exists(), "a document was written");
}
