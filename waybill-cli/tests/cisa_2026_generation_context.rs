//! Feature 221 US3 — document-scope SBOM Generation Context in
//! SPDX 2.3 + SPDX 3 (FR-010, FR-011) + CISA-vocabulary alias in all
//! three formats (FR-012).
//!
//! Every scan gets a doc-scope `waybill:generation-context` (C21,
//! pre-existing) PLUS a `waybill:cisa-2026-lifecycle` alias (C141,
//! new in US3). The alias maps waybill's variant to CISA's
//! `before-build` / `build` / `after-build` vocabulary.
//!
//! Scope of US3 assertion: for a filesystem scan (the common case),
//! `waybill:cisa-2026-lifecycle` MUST equal `"after-build"` in every
//! emitted format.

#![cfg_attr(test, allow(clippy::unwrap_used))]

use crate::cisa_2026_coverage_matrix::ScanOutputs;

fn parse_json(path: &std::path::Path) -> serde_json::Value {
    let bytes = std::fs::read(path).expect("read");
    serde_json::from_slice(&bytes).expect("parse json")
}

// ---------------------------------------------------------------------------
// FR-010 — SPDX 2.3 doc-scope Annotation on SPDXRef-DOCUMENT
// ---------------------------------------------------------------------------

fn us3_spdx23_carries_doc_scope_generation_context_annotation(scan: &ScanOutputs) {
    let doc = parse_json(&scan.spdx23);

    // The waybill:generation-context annotation is emitted at
    // document scope. Find the annotation whose MikebomAnnotationCommentV1
    // envelope's `field` matches.
    let annos = doc["annotations"].as_array().expect("annotations array on SPDX 2.3 doc");
    let found = annos.iter().any(|a| {
        a["comment"]
            .as_str()
            .and_then(|c| serde_json::from_str::<serde_json::Value>(c).ok())
            .map(|env| env["field"] == "waybill:generation-context")
            .unwrap_or(false)
    });
    assert!(
        found,
        "SPDX 2.3 doc-scope annotations MUST include waybill:generation-context; got: {annos:?}"
    );
}

fn us3_spdx23_carries_cisa_2026_lifecycle_alias(scan: &ScanOutputs) {
    let doc = parse_json(&scan.spdx23);

    let annos = doc["annotations"].as_array().expect("annotations");
    let alias = annos.iter().find_map(|a| {
        let env: serde_json::Value =
            serde_json::from_str(a["comment"].as_str().unwrap_or("")).ok()?;
        if env["field"] == "waybill:cisa-2026-lifecycle" {
            Some(env["value"].clone())
        } else {
            None
        }
    });
    assert_eq!(
        alias,
        Some(serde_json::json!("after-build")),
        "SPDX 2.3 waybill:cisa-2026-lifecycle MUST be 'after-build' for a filesystem scan; got: {alias:?}"
    );
}

// ---------------------------------------------------------------------------
// FR-011 — SPDX 3 doc-scope Annotation on SpdxDocument
// ---------------------------------------------------------------------------

fn us3_spdx3_carries_doc_scope_generation_context_annotation(scan: &ScanOutputs) {
    let doc = parse_json(&scan.spdx3);

    let graph = doc["@graph"].as_array().expect("@graph array");
    let found = graph.iter().any(|el| {
        if el["type"] != "Annotation" {
            return false;
        }
        el["statement"]
            .as_str()
            .and_then(|s| serde_json::from_str::<serde_json::Value>(s).ok())
            .map(|env| env["field"] == "waybill:generation-context")
            .unwrap_or(false)
    });
    assert!(
        found,
        "SPDX 3 @graph MUST include an Annotation element carrying waybill:generation-context"
    );
}

fn us3_spdx3_carries_cisa_2026_lifecycle_alias(scan: &ScanOutputs) {
    let doc = parse_json(&scan.spdx3);

    let graph = doc["@graph"].as_array().expect("@graph");
    let alias = graph.iter().find_map(|el| {
        if el["type"] != "Annotation" {
            return None;
        }
        let env: serde_json::Value =
            serde_json::from_str(el["statement"].as_str().unwrap_or("")).ok()?;
        if env["field"] == "waybill:cisa-2026-lifecycle" {
            Some(env["value"].clone())
        } else {
            None
        }
    });
    assert_eq!(
        alias,
        Some(serde_json::json!("after-build")),
        "SPDX 3 waybill:cisa-2026-lifecycle MUST be 'after-build' for filesystem scan; got: {alias:?}"
    );
}

// ---------------------------------------------------------------------------
// FR-012 courtesy — CDX also emits the alias as a metadata property
// ---------------------------------------------------------------------------

fn us3_cdx_carries_cisa_2026_lifecycle_property(scan: &ScanOutputs) {
    let doc = parse_json(&scan.cdx);
    let props = doc["metadata"]["properties"]
        .as_array()
        .expect("metadata.properties[]");
    let value = props.iter().find_map(|p| {
        if p["name"] == "waybill:cisa-2026-lifecycle" {
            Some(p["value"].clone())
        } else {
            None
        }
    });
    assert_eq!(
        value,
        Some(serde_json::json!("after-build")),
        "CDX metadata.properties[] MUST include waybill:cisa-2026-lifecycle for FR-012 vocab parity"
    );
}

/// Spec 2023: the checks above and the CISA 2026 checks in
/// `cisa_2026_coverage_matrix` and `cisa_2026_sbom_version`, each formerly its
/// own test running the same three-format scan, run against one scan; a
/// failure names every check that failed.
#[test]
fn the_shared_scan_passes_every_check() {
    let scan = ScanOutputs::produce();
    crate::common::checks::run(
        &scan,
        &[
            ("us3_spdx23_carries_doc_scope_generation_context_annotation", us3_spdx23_carries_doc_scope_generation_context_annotation),
            ("us3_spdx23_carries_cisa_2026_lifecycle_alias", us3_spdx23_carries_cisa_2026_lifecycle_alias),
            ("us3_spdx3_carries_doc_scope_generation_context_annotation", us3_spdx3_carries_doc_scope_generation_context_annotation),
            ("us3_spdx3_carries_cisa_2026_lifecycle_alias", us3_spdx3_carries_cisa_2026_lifecycle_alias),
            ("us3_cdx_carries_cisa_2026_lifecycle_property", us3_cdx_carries_cisa_2026_lifecycle_property),
            ("cisa_2026_coverage_matrix::test_native_verdicts_have_non_empty_values", crate::cisa_2026_coverage_matrix::test_native_verdicts_have_non_empty_values),
            ("cisa_2026_sbom_version::us4_cdx_metadata_version_defaults_to_1_when_unset", crate::cisa_2026_sbom_version::us4_cdx_metadata_version_defaults_to_1_when_unset),
            ("cisa_2026_sbom_version::us4_spdx23_omits_annotation_when_flag_unset", crate::cisa_2026_sbom_version::us4_spdx23_omits_annotation_when_flag_unset),
        ],
    );
}
