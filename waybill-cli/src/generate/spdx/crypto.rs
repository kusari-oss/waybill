//! Spec 1961 (#1810, clarification 4): cryptographic assets in SPDX 2.3.
//!
//! SPDX 2.3 has no cryptography model, so each asset is a package with
//! `primaryPackagePurpose: OTHER`, no package URL and `downloadLocation:
//! NOASSERTION`, carrying C329 (`{id, cryptoProperties, occurrences}`) and
//! C330 (its strongest level) as annotations. Each provider's package
//! points at it with `OTHER` and comment `provides` (B6). The SPDX 3 form
//! is in `v3_document.rs`. #1993 tracks native SPDX crypto fields.

use std::collections::HashMap;

use serde_json::{json, Value};
use waybill_common::crypto::CryptoAsset;

use super::annotations::build_annotation;
use super::ids::SpdxId;
use super::packages::{SpdxLicenseField, SpdxPackage, SpdxPrimaryPackagePurpose};
use super::relationships::{SpdxRelationship, SpdxRelationshipType, PROVIDES_COMMENT};

/// C329's key.
pub(crate) const ASSET_KEY: &str = "waybill:crypto-asset";

/// C329's value: the asset's id, its properties (every field, CycloneDX
/// 1.7's included; never related material's `value`) and its occurrences.
pub(crate) fn asset_value(asset: &CryptoAsset) -> Value {
    let occurrences: Vec<Value> = asset
        .occurrences
        .iter()
        .map(|o| json!({"path": o.path, "symbol": o.symbol, "level": o.level.as_str(), "test_only": o.test_only}))
        .collect();
    json!({
        "id": asset.id,
        "cryptoProperties": crate::generate::cyclonedx::crypto::properties_for(
            &asset.crypto_properties,
            crate::generate::cyclonedx::CycloneDxVersion::V1_7,
        ),
        "occurrences": occurrences,
    })
}

/// Adds a package per asset and the providers' `provides` edges.
pub(crate) fn extend(
    packages: &mut Vec<SpdxPackage>,
    relationships: &mut Vec<SpdxRelationship>,
    assets: &[CryptoAsset],
    annotator: &str,
    date: &str,
) {
    if assets.is_empty() {
        return;
    }
    // A provider's package, by its package URL.
    let by_purl: HashMap<String, SpdxId> = packages
        .iter()
        .flat_map(|p| {
            p.external_refs
                .iter()
                .filter(|r| r.ref_type == "purl")
                .map(move |r| (r.locator.clone(), p.spdx_id.clone()))
        })
        .collect();
    for asset in assets {
        let id = SpdxId::for_crypto_asset(&asset.id);
        let mut annotations = vec![build_annotation(annotator, date, ASSET_KEY, asset_value(asset))];
        if let Some(level) = asset.strongest() {
            annotations.push(build_annotation(
                annotator,
                date,
                crate::generate::cyclonedx::crypto::EVIDENCE_KEY,
                json!(level.as_str()),
            ));
        }
        packages.push(SpdxPackage {
            spdx_id: id.clone(),
            name: asset.name.clone(),
            version_info: String::new(),
            download_location: "NOASSERTION".to_string(),
            supplier: None,
            originator: None,
            files_analyzed: false,
            checksums: Vec::new(),
            license_declared: SpdxLicenseField::NoAssertion,
            license_concluded: SpdxLicenseField::NoAssertion,
            copyright_text: None,
            external_refs: Vec::new(),
            annotations,
            primary_package_purpose: Some(SpdxPrimaryPackagePurpose::Other),
        });
        for provider in &asset.providers {
            if let Some(source) = by_purl.get(provider) {
                relationships.push(SpdxRelationship {
                    source: source.clone(),
                    target: id.clone(),
                    kind: SpdxRelationshipType::Other,
                    comment: Some(PROVIDES_COMMENT.to_string()),
                });
            }
        }
    }
}

/// SPDX 3: a `software_Package` per asset (`software_primaryPurpose:
/// other`), its `other` + `provides` relationships, and its C329/C330
/// annotations, pushed onto the document's lists.
pub(crate) fn extend_v3(
    assets: &[CryptoAsset],
    package_iri_by_purl: &std::collections::BTreeMap<String, String>,
    doc_iri: &str,
    creation_info_id: &str,
    packages: &mut Vec<Value>,
    relationships: &mut Vec<Value>,
    annotations: &mut Vec<Value>,
) {
    for asset in assets {
        let iri = format!("{doc_iri}/crypto-{}", super::ids::hash_prefix(asset.id.as_bytes(), 16));
        packages.push(json!({
            "type": "software_Package",
            "spdxId": iri,
            "creationInfo": creation_info_id,
            "name": asset.name,
            "software_primaryPurpose": "other",
        }));
        for provider in &asset.providers {
            if let Some(from) = package_iri_by_purl.get(provider) {
                let mut rel = super::v3_relationships::build_relationship(from, "other", &iri, doc_iri, creation_info_id);
                rel["comment"] = json!(PROVIDES_COMMENT);
                relationships.push(rel);
            }
        }
        annotations.push(super::v3_annotations::build_annotation(&iri, doc_iri, creation_info_id, ASSET_KEY, asset_value(asset)));
        if let Some(level) = asset.strongest() {
            annotations.push(super::v3_annotations::build_annotation(
                &iri,
                doc_iri,
                creation_info_id,
                crate::generate::cyclonedx::crypto::EVIDENCE_KEY,
                json!(level.as_str()),
            ));
        }
    }
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;
    use waybill_common::crypto::{AssetType, EvidenceLevel, Occurrence};

    fn asset() -> CryptoAsset {
        CryptoAsset {
            id: "crypto/algorithm/sha-256@2.16.840.1.101.3.4.2.1".into(),
            asset_type: AssetType::Algorithm,
            name: "SHA-256".into(),
            crypto_properties: json!({"assetType": "algorithm", "algorithmProperties": {"algorithmFamily": "SHA-2"},
                "relatedCryptoMaterialProperties": {"type": "secret-key", "value": "SECRET"}}),
            occurrences: vec![Occurrence { path: "main.go".into(), symbol: "crypto/sha256".into(), level: EvidenceLevel::Linked, test_only: true }],
            providers: vec!["pkg:golang/stdlib@v1.27.3".into(), "pkg:missing@1".into()],
        }
    }

    #[test]
    fn s1961_the_spdx_forms() {
        let a = asset();
        let v = asset_value(&a);
        assert_eq!(v["id"], a.id.as_str());
        assert_eq!(v["cryptoProperties"]["algorithmProperties"]["algorithmFamily"], "SHA-2", "SPDX keeps every field");
        assert_eq!(v["occurrences"][0], json!({"path": "main.go", "symbol": "crypto/sha256", "level": "linked", "test_only": true}));

        let iris: std::collections::BTreeMap<String, String> =
            [("pkg:golang/stdlib@v1.27.3".to_string(), "https://doc.invalid/pkg-x".to_string())].into();
        let (mut p, mut r, mut n) = (Vec::new(), Vec::new(), Vec::new());
        extend_v3(std::slice::from_ref(&a), &iris, "https://doc.invalid", "_:ci", &mut p, &mut r, &mut n);
        assert_eq!(p.len(), 1);
        assert_eq!(p[0]["software_primaryPurpose"], "other");
        assert_eq!(r.len(), 1, "an unknown provider gets no edge");
        assert_eq!((r[0]["relationshipType"].as_str(), r[0]["comment"].as_str()), (Some("other"), Some("provides")));
        assert_eq!(r[0]["to"], json!([p[0]["spdxId"]]));
        assert_eq!(n.len(), 2);
        for text in [json!(p).to_string(), json!(n).to_string(), v.to_string()] {
            assert!(!text.contains("SECRET"), "never the material: {text}");
        }
    }
}
