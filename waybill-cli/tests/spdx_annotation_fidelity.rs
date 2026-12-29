//! SPDX annotation fidelity (milestone 010 T029).
//!
//! FR-015 / FR-016 promise: every `waybill:*` property and every
//! `evidence.identity` / `evidence.occurrences` entry present in the
//! CycloneDX output for a scan has a matching
//! `MikebomAnnotationCommentV1`-envelope annotation in the SPDX
//! output for the same scan.
//!
//! This test walks the nine ecosystem fixtures and asserts that for
//! each distinct `waybill:*` property name observed in the CDX
//! output, at least one SPDX `annotations[]` entry decodes to a
//! v1 envelope with a matching `field`. Full value-level parity is
//! out of scope here — the exhaustive map-coverage check in
//! `sbom_format_mapping_coverage.rs` already guards that every
//! property name has a documented target, and the unit tests in
//! `generate/spdx/annotations.rs` guard individual emission shapes.
//! The gap this test closes: "the field list observed in CDX
//! actually shows up as annotations in SPDX for the same scan."

use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command;


use crate::common;
use common::normalize::apply_fake_home_env;
use common::{case_fixture_path, EcosystemCase, CASES};

pub(crate) struct DualScan {
    pub(crate) cdx: serde_json::Value,
    pub(crate) spdx: serde_json::Value,
}

/// One ecosystem's dual-format scan, with the case it scanned.
pub(crate) struct CaseScan {
    pub(crate) case: &'static EcosystemCase,
    pub(crate) s: DualScan,
}

fn run_dual_scan(case: &EcosystemCase) -> DualScan {
    let fx = case_fixture_path(case);
    assert!(
        fx.exists(),
        "fixture missing for {}: {}",
        case.label,
        fx.display()
    );
    let tmp = tempfile::tempdir().expect("tempdir");
    // Isolate HOME + friends so host-cache leak doesn't change
    // what CDX emits — see cdx_regression.rs::run_scan for the
    // full cross-host-byte-identity playbook this mirrors.
    let fake_home = tempfile::tempdir().expect("fake-home tempdir");
    let cdx_path = tmp.path().join("out.cdx.json");
    let spdx_path = tmp.path().join("out.spdx.json");
    let bin = env!("CARGO_BIN_EXE_waybill");
    let mut cmd = Command::new(bin);
    apply_fake_home_env(&mut cmd, fake_home.path());
    cmd
        .arg("--offline")
        .arg("sbom")
        .arg("scan")
        .arg("--path")
        .arg(&fx)
        .arg("--format")
        .arg("cyclonedx-json,spdx-2.3-json")
        .arg("--output")
        .arg(format!(
            "cyclonedx-json={}",
            cdx_path.to_string_lossy()
        ))
        .arg("--output")
        .arg(format!(
            "spdx-2.3-json={}",
            spdx_path.to_string_lossy()
        ))
        .arg("--no-deep-hash");
    if let Some(code) = case.deb_codename {
        cmd.arg("--deb-codename").arg(code);
    }
    let out = cmd.output().expect("waybill runs");
    assert!(
        out.status.success(),
        "scan failed for {}: stderr={}",
        case.label,
        String::from_utf8_lossy(&out.stderr)
    );
    DualScan {
        cdx: serde_json::from_str(&std::fs::read_to_string(&cdx_path).unwrap())
            .expect("cdx valid JSON"),
        spdx: serde_json::from_str(&std::fs::read_to_string(&spdx_path).unwrap())
            .expect("spdx valid JSON"),
    }
}

/// Collect every distinct `waybill:*` property name observed anywhere
/// in the CDX document — on components, on nested components, on
/// metadata. Returns the names as a sorted set for stable error
/// reporting.
fn cdx_mikebom_property_names(cdx: &serde_json::Value) -> BTreeSet<String> {
    let mut out: BTreeSet<String> = BTreeSet::new();
    fn walk_component(c: &serde_json::Value, out: &mut BTreeSet<String>) {
        if let Some(props) = c.get("properties").and_then(|v| v.as_array()) {
            for p in props {
                if let Some(name) = p.get("name").and_then(|v| v.as_str()) {
                    if name.starts_with("waybill:") {
                        out.insert(name.to_string());
                    }
                }
            }
        }
        if let Some(nested) = c.get("components").and_then(|v| v.as_array()) {
            for nc in nested {
                walk_component(nc, out);
            }
        }
    }
    for c in cdx.get("components").and_then(|v| v.as_array()).into_iter().flatten() {
        walk_component(c, &mut out);
    }
    // Metadata-level waybill properties.
    if let Some(props) = cdx
        .get("metadata")
        .and_then(|m| m.get("properties"))
        .and_then(|v| v.as_array())
    {
        for p in props {
            if let Some(name) = p.get("name").and_then(|v| v.as_str()) {
                if name.starts_with("waybill:") {
                    out.insert(name.to_string());
                }
            }
        }
    }
    out
}

/// Collect every distinct annotation-envelope `field` value observed
/// anywhere in the SPDX document — on packages, on the document
/// itself. Values are the `field` strings inside the v1 envelope;
/// raw annotation comments that fail to decode as v1 are dropped
/// silently (a separate test could assert strict v1 coverage if we
/// ever grow other annotation kinds).
fn spdx_annotation_fields(spdx: &serde_json::Value) -> BTreeSet<String> {
    let mut out: BTreeSet<String> = BTreeSet::new();
    fn collect_from_array(
        arr: Option<&serde_json::Value>,
        out: &mut BTreeSet<String>,
    ) {
        let Some(arr) = arr.and_then(|v| v.as_array()) else {
            return;
        };
        for a in arr {
            let Some(comment) = a.get("comment").and_then(|v| v.as_str()) else {
                continue;
            };
            let Ok(env) = serde_json::from_str::<serde_json::Value>(comment) else {
                continue;
            };
            if env.get("schema").and_then(|v| v.as_str())
                != Some("waybill-annotation/v1")
            {
                continue;
            }
            if let Some(field) = env.get("field").and_then(|v| v.as_str()) {
                out.insert(field.to_string());
            }
        }
    }
    collect_from_array(spdx.get("annotations"), &mut out);
    if let Some(pkgs) = spdx.get("packages").and_then(|v| v.as_array()) {
        for p in pkgs {
            collect_from_array(p.get("annotations"), &mut out);
        }
    }
    out
}

/// Milestone 052/part-2 (Constitution Principle V): `waybill:*`
/// properties that have a dedicated NATIVE field on the SPDX side are
/// excluded from the annotation-fidelity check — the CDX property is
/// only a carve-out for CDX (which lacks the native field), and the
/// SPDX side carries the same signal via a native relationship type
/// or scalar (e.g. `waybill:lifecycle-scope` ↔ SPDX 2.3
/// `DEV/BUILD/TEST_DEPENDENCY_OF` relationships + SPDX 3
/// `lifecycleScope` on `dependsOn`). Same pattern as the C42
/// `Directionality::CdxOnly` carve-out in the parity-extractor table.
/// #1248 adds the second entry, for the same documented reason: the
/// source package an OS binary package was built from rides a native
/// second identifier on both SPDX sides — `externalRefs[PACKAGE-MANAGER/
/// purl]` in 2.3 and `externalIdentifier[packageUrl]` in 3 — and the
/// CycloneDX property exists only because CycloneDX has no
/// second-identifier slot at all. Cross-format agreement is still
/// enforced, by catalog row C198, whose three extractors normalise all
/// three wire shapes to the same PURL string; it just cannot be
/// enforced by comparing annotation-key sets, which is all this test
/// does.
const CDX_ONLY_PROPERTIES: &[&str] =
    &["waybill:lifecycle-scope", "waybill:source-package"];

fn check_fidelity(scan: &CaseScan) {
    let (case, s) = (scan.case, &scan.s);
    let cdx_props = cdx_mikebom_property_names(&s.cdx);
    let spdx_fields = spdx_annotation_fields(&s.spdx);
    let missing: Vec<&String> = cdx_props
        .difference(&spdx_fields)
        .filter(|p| !CDX_ONLY_PROPERTIES.contains(&p.as_str()))
        .collect();
    assert!(
        missing.is_empty(),
        "{}: CDX emitted {} waybill:* properties without matching SPDX \
         annotation:\n  {:?}\nSPDX annotation-field set was: {:?}",
        case.label,
        missing.len(),
        missing,
        spdx_fields
    );
}

/// Spec 2023: `fidelity_<ecosystem>` and `spdx_license_ref_extracted`'s
/// `license_ref_<ecosystem>`, each formerly its own test running the same
/// CycloneDX + SPDX 2.3 scan, run against one scan per ecosystem; a failure
/// names every check that failed.
fn the_dual_scan_passes_every_check(case: &'static EcosystemCase, fidelity: &str, license_ref: &str) {
    let scan = CaseScan { case, s: run_dual_scan(case) };
    common::checks::run(
        &scan,
        &[
            (fidelity, check_fidelity),
            (license_ref, crate::spdx_license_ref_extracted::assert_license_ref_shape_correctness),
        ],
    );
}

#[test]
fn the_apk_scan_passes_every_check() {
    the_dual_scan_passes_every_check(&CASES[0], "fidelity_apk", "spdx_license_ref_extracted::license_ref_apk");
}

#[test]
fn the_cargo_scan_passes_every_check() {
    the_dual_scan_passes_every_check(&CASES[1], "fidelity_cargo", "spdx_license_ref_extracted::license_ref_cargo");
}

#[test]
fn the_deb_scan_passes_every_check() {
    the_dual_scan_passes_every_check(&CASES[2], "fidelity_deb", "spdx_license_ref_extracted::license_ref_deb");
}

#[test]
fn the_gem_scan_passes_every_check() {
    the_dual_scan_passes_every_check(&CASES[3], "fidelity_gem", "spdx_license_ref_extracted::license_ref_gem");
}

#[test]
fn the_golang_scan_passes_every_check() {
    the_dual_scan_passes_every_check(&CASES[4], "fidelity_golang", "spdx_license_ref_extracted::license_ref_golang");
}

#[test]
fn the_maven_scan_passes_every_check() {
    the_dual_scan_passes_every_check(&CASES[5], "fidelity_maven", "spdx_license_ref_extracted::license_ref_maven");
}

#[test]
fn the_npm_scan_passes_every_check() {
    the_dual_scan_passes_every_check(&CASES[6], "fidelity_npm", "spdx_license_ref_extracted::license_ref_npm");
}

#[test]
fn the_pip_scan_passes_every_check() {
    the_dual_scan_passes_every_check(&CASES[7], "fidelity_pip", "spdx_license_ref_extracted::license_ref_pip");
}

#[test]
fn the_rpm_scan_passes_every_check() {
    the_dual_scan_passes_every_check(&CASES[8], "fidelity_rpm", "spdx_license_ref_extracted::license_ref_rpm");
}

// Silence dead-code lint when compiled standalone.
#[allow(dead_code)]
fn _noop_touch(_: &Path) {}
