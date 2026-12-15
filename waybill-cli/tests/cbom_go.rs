//! Spec 1961 (#1810): a cryptographic inventory for Go, with
//! `sbom scan --cbom`.
//!
//! Fixtures use `waybill-fixture-*` names. Scans run offline; test roots
//! are canonicalized (#1977). Tests that build Go binaries need `go` on
//! `PATH`; without it they print `S1961-GO-TOOLCHAIN-ABSENT` and return.
#![allow(clippy::unwrap_used)]

mod common;

use std::path::{Path, PathBuf};

use common::cdx_schema::{cdx17_validation_errors, cdx_validation_errors};
use common::installed_lib::{scan_with, Docs};
use serde_json::Value;

const STDLIB: &str = "pkg:golang/stdlib@v1.27";
const X_CRYPTO: &str = "pkg:golang/golang.org/x/crypto@v0.31.0";

fn fixture(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/cbom_go").join(rel)
}

/// A canonicalized copy of a fixture directory.
fn copy_of(rel: &str) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let root = std::fs::canonicalize(dir.path()).unwrap().join("waybill-fixture-root");
    copy_dir(&fixture(rel), &root);
    (dir, root)
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap() {
        let e = e.unwrap();
        let target = to.join(e.file_name());
        if e.file_type().unwrap().is_dir() {
            copy_dir(&e.path(), &target);
        } else {
            std::fs::copy(e.path(), &target).unwrap();
        }
    }
}

/// The cryptographic-asset components of a CycloneDX document, by name.
fn assets(cdx: &Value) -> Vec<&Value> {
    let mut v: Vec<&Value> = cdx["components"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|c| c["type"] == "cryptographic-asset")
        .collect();
    v.sort_by_key(|c| c["name"].as_str().unwrap_or_default().to_string());
    v
}

fn names(cdx: &Value) -> Vec<String> {
    assets(cdx).iter().map(|c| c["name"].as_str().unwrap().to_string()).collect()
}

fn asset<'a>(cdx: &'a Value, name: &str) -> &'a Value {
    assets(cdx).into_iter().find(|c| c["name"] == name).unwrap_or_else(|| panic!("no asset {name}"))
}

fn occurrences(a: &Value) -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = a["evidence"]["occurrences"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|o| (o["location"].as_str().unwrap().to_string(), o["additionalContext"].as_str().unwrap().to_string()))
        .collect();
    v.sort();
    v
}

fn evidence(a: &Value) -> Option<&str> {
    a["properties"].as_array()?.iter().find(|p| p["name"] == "waybill:crypto-evidence")?["value"].as_str()
}

/// What `provider`'s dependency entry provides, as asset names.
fn provided_by(cdx: &Value, provider: &str) -> Vec<String> {
    let by_ref: std::collections::HashMap<&str, &str> = assets(cdx)
        .iter()
        .filter_map(|c| Some((c["bom-ref"].as_str()?, c["name"].as_str()?)))
        .collect();
    let mut v: Vec<String> = cdx["dependencies"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|d| d["ref"] == provider)
        .flat_map(|d| d["provides"].as_array().into_iter().flatten().filter_map(|r| by_ref.get(r.as_str()?).map(|n| n.to_string())))
        .collect();
    v.sort();
    v
}

fn cbom(root: &Path, extra: &[&str]) -> Docs {
    let mut args = vec!["--cbom"];
    args.extend_from_slice(extra);
    scan_with("--path", root, &args)
}

// ---------------------------------------------------------------------
// US1: the cryptography a Go project's source uses
// ---------------------------------------------------------------------

/// SC-001: every crypto import is an asset and nothing else is: no DES from
/// a comment or a string, nothing from `crypto/rand` or internals.
#[test]
fn s1961_us1_source_imports_become_assets() {
    let (_d, root) = copy_of("source");
    let docs = cbom(&root, &[]);
    assert_eq!(names(&docs.cdx), ["AES", "Argon2", "MD5", "SHA-224", "SHA-256", "TLS"]);

    let sha = asset(&docs.cdx, "SHA-256");
    assert_eq!(
        occurrences(sha),
        [
            ("main.go".to_string(), "imported".to_string()),
            ("util/hash.go".to_string(), "imported".to_string()),
            ("util/hash_test.go".to_string(), "imported, test".to_string()),
        ],
        "one asset, one occurrence per file"
    );
    assert!(sha.get("scope").is_none(), "imported from production code too, so not test-only");
    let md5 = asset(&docs.cdx, "MD5");
    assert_eq!(md5["scope"], "excluded", "test-only (analysis U1)");
    assert_eq!(occurrences(md5), [("util/hash_test.go".to_string(), "imported, test".to_string())]);
    for a in assets(&docs.cdx) {
        assert_eq!(evidence(a), Some("imported"), "{}", a["name"]);
        assert!(a["bom-ref"].as_str().unwrap().starts_with("crypto/"), "{}", a["bom-ref"]);
    }
    assert_eq!(asset(&docs.cdx, "TLS")["cryptoProperties"], serde_json::json!({"assetType": "protocol", "protocolProperties": {"type": "tls"}}));

    assert_eq!(provided_by(&docs.cdx, STDLIB), ["AES", "MD5", "SHA-224", "SHA-256", "TLS"]);
    assert_eq!(provided_by(&docs.cdx, X_CRYPTO), ["Argon2"]);
    let composition = docs.cdx["compositions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["assemblies"].as_array().is_some_and(|a| a.iter().any(|r| r.as_str().is_some_and(|r| r.starts_with("crypto/")))))
        .expect("the crypto composition");
    assert_eq!(composition["aggregate"], "incomplete");
    assert_eq!(composition["assemblies"].as_array().unwrap().len(), 6);
}

/// SC-005: the documents validate against CycloneDX 1.6 and 1.7; 1.7's
/// `algorithmFamily` appears only in 1.7.
#[test]
fn s1961_us1_valid_cyclonedx_1_6_and_1_7() {
    let (_d, root) = copy_of("source");
    let v16 = cbom(&root, &[]);
    assert_eq!(cdx_validation_errors(&v16.cdx), Vec::<String>::new());
    assert!(asset(&v16.cdx, "SHA-256")["cryptoProperties"]["algorithmProperties"].get("algorithmFamily").is_none());
    let v17 = cbom(&root, &["--cyclonedx-version", "1.7"]);
    assert_eq!(cdx17_validation_errors(&v17.cdx), Vec::<String>::new());
    assert_eq!(asset(&v17.cdx, "SHA-256")["cryptoProperties"]["algorithmProperties"]["algorithmFamily"], "SHA-2");
}

/// FR-014, FR-016: without `--cbom` nothing crypto appears.
#[test]
fn s1961_us1_without_cbom_nothing_changes() {
    let (_d, root) = copy_of("source");
    let docs = scan_with("--path", &root, &[]);
    assert!(assets(&docs.cdx).is_empty());
    for (format, text) in [("CycloneDX", docs.cdx.to_string()), ("SPDX 2.3", docs.spdx23.to_string()), ("SPDX 3", docs.spdx3.to_string())] {
        assert!(!text.contains("waybill:crypto") && !text.contains("crypto/algorithm/") && !text.contains("cryptographic-asset"), "{format}");
    }
}

/// Contract `cli.md`: `--cbom` is refused with `--no-package-db`, before a
/// document is written.
#[test]
fn s1961_us1_cbom_is_refused_without_the_package_readers() {
    let (dir, root) = copy_of("source");
    let out = dir.path().join("out.cdx.json");
    let o = std::process::Command::new(env!("CARGO_BIN_EXE_waybill"))
        .args(["--offline", "sbom", "scan", "--cbom", "--no-package-db", "--path"])
        .arg(&root)
        .arg("--output")
        .arg(&out)
        .output()
        .unwrap();
    assert_eq!(o.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&o.stderr).contains("--cbom cannot be used with --no-package-db"));
    assert!(!out.exists());
}
