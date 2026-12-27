//! Spec 2020 (#2212): a scan never reads outside its root. An unpacked image
//! keeps absolute symlinks (`var/run -> /run`); followed on the scanning host
//! they would report the host's files as components. The shared walker
//! refuses a directory or file whose canonical path leaves the root, as
//! `walk::safe_walk` does (#396). Synthetic names only.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

use crate::common;

use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;

use serde_json::Value;

fn executable(root: &Path, rel: &str, bytes: &[u8]) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(&p, bytes).unwrap();
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
}

fn scan(root: &Path) -> Value {
    let d = tempfile::tempdir().unwrap();
    let out = d.path().join("o.cdx.json");
    let o = Command::new(common::bin())
        .env("HOME", d.path())
        .env_remove("XDG_CACHE_HOME")
        .args(["--offline", "sbom", "scan", "--path"])
        .arg(root)
        .args(["--no-deep-hash", "--format", "cyclonedx-json", "--output"])
        .arg(&out)
        .output()
        .unwrap();
    assert!(o.status.success(), "scan failed: {}", String::from_utf8_lossy(&o.stderr));
    serde_json::from_slice(&std::fs::read(&out).unwrap()).unwrap()
}

fn names(cdx: &Value) -> Vec<String> {
    fn walk(v: &Value, out: &mut Vec<String>) {
        for c in v["components"].as_array().into_iter().flatten() {
            out.push(c["name"].as_str().unwrap_or_default().to_string());
            walk(c, out);
        }
    }
    let mut out = Vec::new();
    walk(cdx, &mut out);
    out
}

/// FR-001: neither a directory symlink nor a file symlink that leaves the
/// root is followed; a relative symlink inside it still is (usrmerge's
/// `bin -> usr/bin`).
#[test]
fn symlinks_out_of_the_root_are_not_followed() {
    let host = tempfile::tempdir().unwrap();
    executable(host.path(), "bin/waybill-fixture-host-tool", &common::archives::elf());
    executable(host.path(), "waybill-fixture-host-file", &common::archives::elf());
    let t = tempfile::tempdir().unwrap();
    let root = t.path();
    executable(root, "usr/bin/waybill-fixture-image-tool", &common::archives::elf());
    std::os::unix::fs::symlink("usr/bin", root.join("bin")).unwrap();
    std::fs::create_dir_all(root.join("var")).unwrap();
    std::os::unix::fs::symlink(host.path(), root.join("var/run")).unwrap();
    std::fs::create_dir_all(root.join("opt")).unwrap();
    std::os::unix::fs::symlink(host.path().join("waybill-fixture-host-file"), root.join("opt/waybill-fixture-link")).unwrap();
    let got = names(&scan(root));
    // CONTROL: the image's own binary is reported, so a binary the walk
    // dispatched would be.
    assert!(got.iter().any(|n| n == "waybill-fixture-image-tool"), "{got:?}");
    assert!(!got.iter().any(|n| n.contains("waybill-fixture-host")), "a host file was read: {got:?}");
    assert!(!got.iter().any(|n| n == "waybill-fixture-link"), "{got:?}");
}

/// CONTROL for the test above: the same host file, placed inside the root,
/// is reported.
#[test]
fn the_same_file_inside_the_root_is_reported() {
    let t = tempfile::tempdir().unwrap();
    executable(t.path(), "var/run/bin/waybill-fixture-host-tool", &common::archives::elf());
    let got = names(&scan(t.path()));
    assert!(got.iter().any(|n| n == "waybill-fixture-host-tool"), "{got:?}");
}
