//! Spec 2003: archives and paths (#1977, #1880, #1856). Trees built in
//! code, as the spec's probe builds them. Synthetic names. #1881 and #1979
//! are tested beside the behaviour they change
//! (`file_tier_archive_catalogers`, `declared_document_rows`).
#![allow(clippy::unwrap_used)]

use std::path::Path;
use std::process::Command;

use serde_json::Value;

use crate::common;
use common::archives::{file, tar};

fn put(root: &Path, rel: &str, bytes: &[u8]) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, bytes).unwrap();
}

fn scan(root: &Path, extra: &[&str]) -> Value {
    let out = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let doc = out.path().join("o.cdx.json");
    let o = Command::new(common::bin())
        .env("HOME", home.path())
        .env("NO_COLOR", "1")
        .args(["--offline", "sbom", "scan", "--path"])
        .arg(root)
        .args(["--root-name", "waybill-fixture-root", "--no-deep-hash", "--format", "cyclonedx-json"])
        .args(extra)
        .arg("--output")
        .arg(format!("cyclonedx-json={}", doc.display()))
        .output()
        .unwrap();
    assert!(o.status.success(), "scan failed: {}", String::from_utf8_lossy(&o.stderr));
    serde_json::from_slice(&std::fs::read(doc).unwrap()).unwrap()
}

fn property(doc: &Value, key: &str) -> Option<String> {
    doc["metadata"]["properties"].as_array()?.iter().find(|p| p["name"] == key)?["value"].as_str().map(str::to_string)
}

/// Every component's `waybill:workspace-member`, by package URL.
#[cfg(unix)]
fn members(doc: &Value, purl_part: &str) -> Vec<(String, Option<String>)> {
    let mut out = Vec::new();
    let mut stack = vec![doc.clone()];
    while let Some(v) = stack.pop() {
        if let Some(cs) = v["components"].as_array() {
            for c in cs {
                if let Some(purl) = c["purl"].as_str().filter(|p| p.contains(purl_part)) {
                    let m = c["properties"].as_array().and_then(|ps| {
                        ps.iter().find(|p| p["name"] == "waybill:workspace-member")?["value"].as_str().map(str::to_string)
                    });
                    out.push((purl.to_string(), m));
                }
                stack.push(c.clone());
            }
        }
    }
    out.sort();
    out
}

#[cfg(unix)]
const CRATE_A: &[u8] = b"[package]\nname = \"waybill-fixture-twin\"\nversion = \"0.1.0\"\nedition = \"2021\"\n";
#[cfg(unix)]
const CRATE_B: &[u8] = b"[package]\nname = \"waybill-fixture-twin\"\nversion = \"0.2.0\"\nedition = \"2021\"\n";

/// #1977: an archive member's crates are workspace members whether the
/// scan root is given through a link or canonical. On macOS a temporary
/// directory is under a link, so the canonical scan is the control.
#[cfg(unix)]
#[test]
fn s2003_a_linked_root_keeps_workspace_members() {
    let dir = tempfile::tempdir().unwrap();
    let real = dir.path().join("waybill-fixture-real");
    std::fs::create_dir_all(&real).unwrap();
    let members_tar = [
        file("crates/waybill-fixture-twin/Cargo.toml", CRATE_A),
        file("crates/waybill-fixture-twin/src/lib.rs", b"\n"),
        file("mirrors/waybill-fixture-twin/Cargo.toml", CRATE_B),
    ];
    put(&real, "waybill-fixture-member.tar", &tar(&members_tar));
    let link = dir.path().join("waybill-fixture-link");
    std::os::unix::fs::symlink(&real, &link).unwrap();
    let canonical = members(&scan(&std::fs::canonicalize(&real).unwrap(), &[]), "waybill-fixture-twin");
    let linked = members(&scan(&link, &[]), "waybill-fixture-twin");
    assert_eq!(canonical.len(), 2, "{canonical:?}");
    assert!(canonical.iter().all(|(_, m)| m.is_some()), "control: {canonical:?}");
    assert_eq!(linked, canonical, "the linked root lost workspace members");
}

/// #1880: the file tier's skipped build directories (C168) count those
/// inside an opened archive, beside the scan's own.
#[test]
fn s2003_skipped_build_dirs_count_archive_members() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("waybill-fixture-root");
    put(&root, "build/waybill-fixture-top-built", b"#!/bin/sh\necho waybill-fixture\n");
    let inner = [
        file("build/waybill-fixture-member-built", b"#!/bin/sh\necho waybill-fixture\n"),
        file("waybill-fixture-member-run", b"#!/bin/sh\necho waybill-fixture\n"),
    ];
    put(&root, "waybill-fixture-bundle.tar", &tar(&inner));
    let doc = scan(&root, &[]);
    assert_eq!(property(&doc, "waybill:file-inventory-skipped-build-dirs").as_deref(), Some("2"));
}

/// #1856: an applied `.bbappend` is named relative to the scan root, as
/// every other path in the document is.
#[test]
fn s2003_bbappend_paths_are_scan_root_relative() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("waybill-fixture-root");
    let layer = "meta-waybill-fixture";
    put(
        &root,
        &format!("{layer}/conf/layer.conf"),
        b"BBPATH .= \":${LAYERDIR}\"\nBBFILES += \"${LAYERDIR}/recipes-*/*/*.bb ${LAYERDIR}/recipes-*/*/*.bbappend\"\nBBFILE_COLLECTIONS += \"waybill-fixture\"\n",
    );
    let recipe = format!("{layer}/recipes-x/waybill-fixture-recipe");
    put(&root, &format!("{recipe}/waybill-fixture-recipe_1.2.3.bb"), b"SUMMARY = \"fixture\"\nLICENSE = \"MIT\"\n");
    put(&root, &format!("{recipe}/waybill-fixture-recipe_%.bbappend"), b"FILESEXTRAPATHS:prepend := \"${THISDIR}/files:\"\n");
    let doc = scan(&root, &[]);
    let text = doc.to_string();
    let key = "waybill:bbappend-applied";
    let applied: Vec<String> = doc["components"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|c| c["properties"].as_array()?.iter().find(|p| p["name"] == key)?["value"].as_str().map(str::to_string))
        .collect();
    assert_eq!(applied, [format!("[\"{recipe}/waybill-fixture-recipe_%.bbappend\"]")], "{text}");
}
