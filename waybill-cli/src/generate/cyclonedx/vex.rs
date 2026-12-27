//! Spec 2018 (#1921) — how a CycloneDX document names its VEX.
//!
//! The VEX statements waybill makes about a scan go to the OpenVEX sidecar
//! (`openvex::serialize_openvex`), never into the SBOM: BSI TR-03183-2
//! §8.1.14 requires an SBOM not to carry vulnerability information. Milestone
//! 1068 put them in CycloneDX `vulnerabilities[]`; that key is no longer
//! written. The document references the sidecar instead, with CycloneDX's own
//! external-reference type for a VEX document, as the SPDX documents reference
//! it (`DocumentRef-OpenVEX`, `vulnerabilityExploitabilityAssessment`).
//! waybill does not match components against advisory databases, so a
//! document without the reference is not a claim that nothing is vulnerable
//! (`docs/architecture/enrichment.md`).

use serde_json::{json, Value};

/// CycloneDX 1.6 and 1.7's `externalReferences[].type` for a VEX document.
pub(crate) const EXPLOITABILITY_STATEMENT: &str = "exploitability-statement";

/// The comment the reference carries, as SPDX 3's does.
const COMMENT: &str = "OpenVEX 0.2.0 sidecar produced by waybill";

/// The document-level `externalReferences[]` entry naming the sidecar at
/// `url` (relative to the document, `openvex::sidecar_reference`), with the
/// SHA-256 of its bytes. The hash identifies the file the document names, as
/// SPDX 2.3's checksum does, so it is kept under `--no-hashes`.
pub(crate) fn sidecar_reference(url: &str, sidecar: &[u8]) -> Value {
    use sha2::{Digest, Sha256};
    let hex: String = Sha256::digest(sidecar).iter().map(|b| format!("{b:02x}")).collect();
    json!({
        "type": EXPLOITABILITY_STATEMENT,
        "url": url,
        "comment": COMMENT,
        "hashes": [{ "alg": "SHA-256", "content": hex }],
    })
}

// The shared CycloneDX 1.6 validator the integration tests use, so the schema
// check here runs against the same schema and resolver (m1068 T008).
#[cfg(test)]
#[path = "../../../tests/common/cdx_schema.rs"]
#[allow(dead_code)]
mod cdx_schema;

// Spec 2018: the claims rules milestone 1068 stated on `vulnerabilities[]`,
// restated on the sidecar and C193, and the reference.
#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;
    use crate::generate::openvex::tests::{
        backport_scan, declared_summary, empty_integrity, mk_artifacts, mk_cfg, mk_component,
        UNZIP_Q,
    };
    use crate::generate::{EmittedArtifact, ScanArtifacts, SbomSerializer};
    use waybill_common::resolution::ResolvedComponent;

    fn emit(arts: &ScanArtifacts<'_>) -> Vec<EmittedArtifact> {
        crate::generate::cyclonedx::CycloneDxJsonSerializer.serialize(arts, &mk_cfg()).unwrap()
    }
    fn cdx(arts: &ScanArtifacts<'_>) -> Value {
        serde_json::from_slice(&emit(arts)[0].bytes).unwrap()
    }
    fn serialize(s: &dyn SbomSerializer, arts: &ScanArtifacts<'_>) -> Value {
        serde_json::from_slice(&s.serialize(arts, &mk_cfg()).unwrap()[0].bytes).unwrap()
    }
    /// (product `@id`, CVE) for every sidecar statement.
    fn sidecar_claims(arts: &ScanArtifacts<'_>) -> Vec<(String, String)> {
        let Some(a) = crate::generate::openvex::serialize_openvex(arts, &mk_cfg()).unwrap() else {
            return Vec::new();
        };
        let doc: Value = serde_json::from_slice(&a.bytes).unwrap();
        doc["statements"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|s| {
                s["products"].as_array().unwrap().iter().map(move |p| {
                    (p["@id"].as_str().unwrap().to_string(), s["vulnerability"]["name"].as_str().unwrap().to_string())
                })
            })
            .collect()
    }
    fn references(doc: &Value) -> Vec<Value> {
        doc["externalReferences"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|r| r["type"] == EXPLOITABILITY_STATEMENT)
            .cloned()
            .collect()
    }
    fn property(doc: &Value, name: &str) -> Option<String> {
        doc["metadata"]["properties"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|p| p["name"] == name)
            .map(|p| p["value"].as_str().unwrap().to_string())
    }
    fn with_root(mut comps: Vec<ResolvedComponent>) -> Vec<ResolvedComponent> {
        let mut root = mk_component("pkg:generic/the-build@1.0");
        root.extra_annotations.insert(
            "waybill:component-role".to_string(),
            Value::String("main-module".to_string()),
        );
        comps.push(root);
        comps
    }

    /// FR-001, FR-002, FR-003 — a statement-bearing scan: no `vulnerabilities`
    /// key, the sidecar returned beside the document, and one reference to it
    /// carrying its bytes' SHA-256.
    #[test]
    fn statements_go_to_the_sidecar_and_the_document_references_it() {
        let comps = backport_scan();
        let integ = empty_integrity();
        let arts = mk_artifacts(&comps, &integ);
        let out = emit(&arts);
        assert_eq!(out.len(), 2, "the document and the sidecar");
        assert_eq!(out[1].relative_path, std::path::PathBuf::from(crate::generate::openvex::OPENVEX_DEFAULT_FILENAME));
        let doc: Value = serde_json::from_slice(&out[0].bytes).unwrap();
        assert!(doc.get("vulnerabilities").is_none(), "{}", doc["vulnerabilities"]);
        let refs = references(&doc);
        assert_eq!(refs.len(), 1, "{refs:#?}");
        assert_eq!(refs[0]["url"], crate::generate::openvex::OPENVEX_DEFAULT_FILENAME);
        let expected = super::sidecar_reference("x", &out[1].bytes)["hashes"].clone();
        assert_eq!(refs[0]["hashes"], expected);
        assert_eq!(refs[0]["hashes"][0]["content"].as_str().unwrap().len(), 64);
        assert_eq!(sidecar_claims(&arts), vec![(UNZIP_Q.to_string(), "CVE-2019-13232".to_string())]);
    }

    /// The reference names where `--output openvex=` puts the sidecar,
    /// relative to the document.
    #[test]
    fn the_reference_follows_the_openvex_override() {
        let comps = backport_scan();
        let integ = empty_integrity();
        let arts = mk_artifacts(&comps, &integ);
        let mut cfg = mk_cfg();
        cfg.overrides.insert("cyclonedx-json".into(), "out/sbom.cdx.json".into());
        cfg.overrides.insert("openvex".into(), "vex/sbom.openvex.json".into());
        let out = crate::generate::cyclonedx::CycloneDxJsonSerializer.serialize(&arts, &cfg).unwrap();
        let doc: Value = serde_json::from_slice(&out[0].bytes).unwrap();
        assert_eq!(references(&doc)[0]["url"], "../vex/sbom.openvex.json");
    }

    /// FR-003, edge case — `--no-hashes` keeps the reference's hash.
    #[test]
    fn the_reference_keeps_its_hash_without_component_hashes() {
        let comps = backport_scan();
        let integ = empty_integrity();
        let mut arts = mk_artifacts(&comps, &integ);
        arts.include_hashes = false;
        let refs = references(&cdx(&arts));
        assert_eq!(refs.len(), 1);
        assert!(refs[0]["hashes"][0]["content"].is_string(), "{refs:#?}");
    }

    /// T007.1 (m1068) — under a root override the claim still names its
    /// component, and nothing is counted as omitted.
    #[test]
    fn a_root_override_keeps_the_backport_claim_on_its_component() {
        let comps = backport_scan();
        let integ = empty_integrity();
        let mut arts = mk_artifacts(&comps, &integ);
        arts.root_override = crate::generate::RootComponentOverride {
            name: Some("renamed".to_string()),
            version: Some("2.0".to_string()),
            ..Default::default()
        };
        assert_eq!(sidecar_claims(&arts), vec![(UNZIP_Q.to_string(), "CVE-2019-13232".to_string())]);
        let doc = cdx(&arts);
        assert_eq!(references(&doc).len(), 1);
        assert_eq!(property(&doc, "waybill:vex-claims-omitted"), None);
    }

    /// T007.2 (m1068) — a claim whose component is absent is counted in every
    /// format, and the sidecar still makes it.
    #[test]
    fn an_absent_subject_is_counted_in_every_format() {
        let comps = backport_scan();
        let s = declared_summary(&[("pkg:generic/absent@1.0", "CVE-2024-0002", "insecure")]);
        let integ = empty_integrity();
        let mut arts = mk_artifacts(&comps, &integ);
        arts.nixpkgs_security_summary = Some(&s);
        assert_eq!(property(&cdx(&arts), "waybill:vex-claims-omitted").as_deref(), Some("1"));
        for spdx in [
            serialize(&crate::generate::spdx::Spdx2_3JsonSerializer, &arts),
            serialize(&crate::generate::spdx::Spdx3JsonSerializer, &arts),
        ] {
            let text = spdx.to_string();
            assert!(
                text.contains(r#"\"field\":\"waybill:vex-claims-omitted\""#)
                    && text.contains(r#"\"value\":\"1\""#),
                "C193 missing from SPDX",
            );
        }
        assert!(sidecar_claims(&arts).iter().any(|(_, cve)| cve == "CVE-2024-0002"));
    }

    /// T012 (m1068), FR-006 — F1 and C193 agree across the three formats,
    /// including on a document that had to count a claim as omitted.
    #[test]
    fn f1_and_c193_agree_across_formats() {
        let comps = backport_scan();
        let s = declared_summary(&[("pkg:generic/absent@1.0", "CVE-2024-0002", "insecure")]);
        let integ = empty_integrity();
        let mut arts = mk_artifacts(&comps, &integ);
        arts.nixpkgs_security_summary = Some(&s);
        let (c, s23, s3) = (
            cdx(&arts),
            serialize(&crate::generate::spdx::Spdx2_3JsonSerializer, &arts),
            serialize(&crate::generate::spdx::Spdx3JsonSerializer, &arts),
        );
        for row in ["F1", "C193"] {
            let e = waybill::parity::extractors::EXTRACTORS
                .iter()
                .find(|e| e.row_id == row)
                .unwrap();
            let (a, b, d) = ((e.cdx)(&c), (e.spdx23)(&s23), (e.spdx3)(&s3));
            assert!(!a.is_empty(), "{row}: CDX extractor found nothing");
            assert_eq!(a, b, "{row}: CDX vs SPDX 2.3");
            assert_eq!(a, d, "{row}: CDX vs SPDX 3");
        }
    }

    /// T007.4 (m1068) — a split document counts a declaration about a
    /// component another split holds.
    #[test]
    fn a_split_document_counts_what_another_split_holds() {
        let comps = with_root(vec![mk_component("pkg:generic/unzip@6.0")]);
        let s = declared_summary(&[("pkg:generic/unzip@6.0", "CVE-2024-0001", "insecure")]);
        let integ = empty_integrity();
        let mut arts = mk_artifacts(&comps, &integ);
        arts.nixpkgs_security_summary = Some(&s);
        let only_root = [comps[1].clone()];
        let narrowed = arts.narrow(&only_root, &[]);
        assert_eq!(property(&cdx(&narrowed), "waybill:vex-claims-omitted").as_deref(), Some("1"));
    }

    /// #1436 — a split's sidecar carries the backport claims of the
    /// components it holds, and only those; neither split counts one as
    /// omitted (a backport claim moves with its component).
    #[test]
    fn a_split_carries_the_backport_claims_of_what_it_holds() {
        let comps = backport_scan();
        let integ = empty_integrity();
        let arts = mk_artifacts(&comps, &integ);

        let only_root = [comps[1].clone()];
        let without = arts.narrow(&only_root, &[]);
        assert!(sidecar_claims(&without).is_empty());
        let doc = cdx(&without);
        assert!(references(&doc).is_empty(), "no sidecar, no reference");
        assert_eq!(property(&doc, "waybill:vex-claims-omitted"), None);

        let only_unzip = [comps[0].clone()];
        let with = arts.narrow(&only_unzip, &[]);
        assert_eq!(sidecar_claims(&with), vec![(UNZIP_Q.to_string(), "CVE-2019-13232".to_string())]);
        let doc = cdx(&with);
        assert_eq!(references(&doc).len(), 1);
        assert_eq!(property(&doc, "waybill:vex-claims-omitted"), None);
    }

    /// FR-001 — a scan with no statements: no `vulnerabilities` key, no
    /// reference, no sidecar, no C193.
    #[test]
    fn a_scan_without_statements_has_no_key_no_reference_and_no_sidecar() {
        let comps = with_root(vec![mk_component("pkg:cargo/serde@1.0.0")]);
        let integ = empty_integrity();
        let arts = mk_artifacts(&comps, &integ);
        let out = emit(&arts);
        assert_eq!(out.len(), 1, "no sidecar");
        let doc: Value = serde_json::from_slice(&out[0].bytes).unwrap();
        assert!(doc.get("vulnerabilities").is_none());
        assert!(references(&doc).is_empty());
        assert_eq!(property(&doc, "waybill:vex-claims-omitted"), None);
    }

    /// SC-004 — a statement-bearing scan's document is valid CycloneDX 1.6.
    #[test]
    fn a_statement_bearing_document_is_valid_cyclonedx() {
        let comps = backport_scan();
        let integ = empty_integrity();
        let doc = cdx(&mk_artifacts(&comps, &integ));
        assert_eq!(references(&doc).len(), 1);
        let errors = super::cdx_schema::cdx_validation_errors(&doc);
        assert!(errors.is_empty(), "{errors:#?}");
    }
}
