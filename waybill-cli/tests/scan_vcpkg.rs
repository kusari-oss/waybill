//! End-to-end integration test for the vcpkg manifest-mode reader
//! (milestone 102 US3 / spec FR-007 / Contract 7). Scans the in-repo
//! `tests/fixtures/vcpkg/` directory and asserts the emitted CDX SBOM
//! contains the expected `pkg:vcpkg/...` components.

use std::path::PathBuf;
use std::process::Command;

use crate::common;
use common::fixture_path;

fn fixture() -> PathBuf {
    fixture_path("vcpkg")
}

fn scan_fixture() -> serde_json::Value {
    let bin = env!("CARGO_BIN_EXE_waybill");
    // Held until the output is read: a dropped temp file frees its name (#1727).
    let out_path_dir = tempfile::tempdir().expect("tempdir");
    let out_path = out_path_dir.path().join("out");
    let output = Command::new(bin)
        .arg("--offline")
        .arg("sbom")
        .arg("scan")
        .arg("--path")
        .arg(fixture())
        .arg("--output")
        .arg(&out_path)
        .arg("--no-deep-hash")
        .output()
        .expect("waybill should run");
    assert!(
        output.status.success(),
        "scan failed: stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
    let raw = std::fs::read_to_string(&out_path).expect("read sbom");
    serde_json::from_str(&raw).expect("valid JSON")
}

fn components_by_prefix<'a>(
    sbom: &'a serde_json::Value,
    prefix: &str,
) -> Vec<&'a serde_json::Value> {
    sbom["components"]
        .as_array()
        .expect("components array")
        .iter()
        .filter(|c| {
            c["purl"]
                .as_str()
                .is_some_and(|p| p.starts_with(prefix))
        })
        .collect()
}

/// Contract 7 (FR-007, SC-003): vcpkg.json `dependencies[]` produces
/// `pkg:vcpkg/<name>[@<version>]` components.
fn vcpkg_simple_dependency_emits_no_version(sbom: &serde_json::Value) {
    let zlibs = components_by_prefix(sbom, "pkg:vcpkg/zlib");
    assert_eq!(
        zlibs.len(),
        1,
        "expected exactly one pkg:vcpkg/zlib component; got {zlibs:?}"
    );
    let purl = zlibs[0]["purl"].as_str().unwrap_or("");
    assert_eq!(
        purl, "pkg:vcpkg/zlib",
        "simple string dependency should emit no version segment"
    );
}

fn vcpkg_detailed_dependency_with_version_ge_is_versionless(sbom: &serde_json::Value) {
    // Spec 1981 (#2079): `version>=` is a floor, not the version built; it
    // is the component's requirement range, and the component is versionless.
    let openssl = components_by_prefix(sbom, "pkg:vcpkg/openssl");
    assert_eq!(openssl.len(), 1, "expected one pkg:vcpkg/openssl");
    let purl = openssl[0]["purl"].as_str().unwrap_or("");
    assert_eq!(purl, "pkg:vcpkg/openssl", "a floor is not the version");
    let ranges = openssl[0]["properties"]
        .as_array()
        .and_then(|ps| ps.iter().find(|p| p["name"] == "waybill:requirement-ranges"))
        .and_then(|p| p["value"].as_str())
        .unwrap_or("");
    assert!(ranges.contains(">=3.0.0"), "the floor is the requirement range: {ranges}");
}

fn vcpkg_components_carry_source_files_annotation(sbom: &serde_json::Value) {
    let openssl = components_by_prefix(sbom, "pkg:vcpkg/openssl");
    let props = openssl[0]["properties"]
        .as_array()
        .expect("properties array");
    let source_files = props.iter().find(|p| {
        p["name"].as_str() == Some("waybill:source-files")
    });
    assert!(
        source_files.is_some(),
        "vcpkg components MUST carry waybill:source-files (FR-012); got props={props:?}"
    );
    let val = source_files.unwrap()["value"].as_str().unwrap_or("");
    assert!(
        val.contains("vcpkg.json"),
        "source-files MUST point at vcpkg.json; got {val}"
    );
}

/// Spec 2022: the checks above, each formerly its own test running `scan_fixture()`,
/// run against one scan; a failure names every check that failed.
#[test]
fn the_shared_scan_passes_every_check() {
    let scan = scan_fixture();
    crate::common::checks::run(
        &scan,
        &[
            ("vcpkg_simple_dependency_emits_no_version", vcpkg_simple_dependency_emits_no_version),
            ("vcpkg_detailed_dependency_with_version_ge_is_versionless", vcpkg_detailed_dependency_with_version_ge_is_versionless),
            ("vcpkg_components_carry_source_files_annotation", vcpkg_components_carry_source_files_annotation),
        ],
    );
}
