//! Spec 1961 (#1810): cryptographic assets in CycloneDX, natively
//! (`contracts/output.md`).
//!
//! Each asset is a `cryptographic-asset` component whose `bom-ref` is its
//! id, with `cryptoProperties`, its occurrences under `evidence`, and its
//! strongest evidence level (C330). Each provider's `dependencies[]` entry
//! lists it under `provides`. The assets form an `incomplete` composition:
//! the inventory covers only what the crypto detectors detect. Key material
//! is never written.

use serde_json::{json, Value};
use waybill_common::crypto::CryptoAsset;

use super::CycloneDxVersion;

/// C330: an asset's strongest evidence level.
pub const EVIDENCE_KEY: &str = "waybill:crypto-evidence";

/// The `cryptoProperties` written for `version`. 1.6 has no
/// `algorithmFamily` or `ellipticCurve`, nor the `key-wrap` primitive. No
/// related material's `value` is ever written.
pub fn properties_for(props: &Value, version: CycloneDxVersion) -> Value {
    let mut p = props.clone();
    if let Some(material) = p.get_mut("relatedCryptoMaterialProperties").and_then(Value::as_object_mut) {
        material.remove("value");
    }
    if version == CycloneDxVersion::V1_6 {
        if let Some(algo) = p.get_mut("algorithmProperties").and_then(Value::as_object_mut) {
            algo.remove("algorithmFamily");
            algo.remove("ellipticCurve");
            if algo.get("primitive").and_then(Value::as_str) == Some("key-wrap") {
                algo.insert("primitive".into(), "other".into());
            }
        }
    }
    p
}

/// The component for `asset`.
pub fn component(asset: &CryptoAsset, version: CycloneDxVersion) -> Value {
    let occurrences: Vec<Value> = asset
        .occurrences
        .iter()
        .map(|o| {
            let context = if o.test_only { format!("{}, test", o.level.as_str()) } else { o.level.as_str().to_string() };
            json!({"location": o.path, "symbol": o.symbol, "additionalContext": context})
        })
        .collect();
    let mut c = json!({
        "type": "cryptographic-asset",
        "bom-ref": asset.id,
        "name": asset.name,
        "cryptoProperties": properties_for(&asset.crypto_properties, version),
    });
    if asset.test_only() {
        c["scope"] = json!("excluded");
    }
    if !occurrences.is_empty() {
        c["evidence"] = json!({"occurrences": occurrences});
    }
    if let Some(level) = asset.strongest() {
        c["properties"] = json!([{"name": EVIDENCE_KEY, "value": level.as_str()}]);
    }
    c
}

/// Every component of `bom` (nested ones too) and `metadata.component`, by
/// package URL → bom-ref.
fn bom_refs_by_purl(bom: &Value) -> std::collections::HashMap<String, String> {
    // walker-audit: false-positive — walks an emitted document's JSON, no filesystem traversal
    fn walk(v: &Value, out: &mut std::collections::HashMap<String, String>) {
        for c in v.get("components").and_then(Value::as_array).into_iter().flatten() {
            if let (Some(p), Some(r)) = (c.get("purl").and_then(Value::as_str), c.get("bom-ref").and_then(Value::as_str)) {
                out.entry(p.to_string()).or_insert_with(|| r.to_string());
            }
            walk(c, out);
        }
    }
    let mut out = std::collections::HashMap::new();
    if let Some(m) = bom.pointer("/metadata/component") {
        if let (Some(p), Some(r)) = (m.get("purl").and_then(Value::as_str), m.get("bom-ref").and_then(Value::as_str)) {
            out.insert(p.to_string(), r.to_string());
        }
    }
    walk(bom, &mut out);
    out
}

/// Adds the assets to an assembled BOM. Nothing changes without assets.
pub fn extend(bom: &mut Value, assets: &[CryptoAsset], version: CycloneDxVersion) {
    if assets.is_empty() {
        return;
    }
    let refs = bom_refs_by_purl(bom);
    if let Some(components) = bom.get_mut("components").and_then(Value::as_array_mut) {
        components.extend(assets.iter().map(|a| component(a, version)));
    }
    // provides: provider bom-ref → asset ids.
    let mut provides: std::collections::BTreeMap<String, std::collections::BTreeSet<String>> = Default::default();
    for a in assets {
        for p in &a.providers {
            if let Some(r) = refs.get(p) {
                provides.entry(r.clone()).or_default().insert(a.id.clone());
            }
        }
    }
    if let Some(deps) = bom.get_mut("dependencies").and_then(Value::as_array_mut) {
        for d in deps.iter_mut() {
            let Some(r) = d.get("ref").and_then(Value::as_str).map(str::to_string) else { continue };
            if let Some(ids) = provides.remove(&r) {
                let mut all: std::collections::BTreeSet<String> = d
                    .get("provides")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(|v| v.as_str().map(str::to_string))
                    .collect();
                all.extend(ids);
                d["provides"] = json!(all);
            }
        }
        for (r, ids) in provides {
            deps.push(json!({"ref": r, "dependsOn": [], "provides": ids}));
        }
        deps.extend(assets.iter().map(|a| json!({"ref": a.id, "dependsOn": []})));
        deps.sort_by(|a, b| a["ref"].as_str().unwrap_or_default().cmp(b["ref"].as_str().unwrap_or_default()));
    }
    if let Some(compositions) = bom.get_mut("compositions").and_then(Value::as_array_mut) {
        let ids: Vec<&str> = assets.iter().map(|a| a.id.as_str()).collect();
        compositions.push(json!({"aggregate": "incomplete", "assemblies": ids}));
    }
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;
    use waybill_common::crypto::{AssetType, EvidenceLevel, Occurrence};

    fn asset(id: &str, test_only: bool, providers: &[&str]) -> CryptoAsset {
        CryptoAsset {
            id: id.into(),
            asset_type: AssetType::Algorithm,
            name: "SHA-256".into(),
            crypto_properties: json!({"assetType": "algorithm", "algorithmProperties": {"primitive": "key-wrap", "algorithmFamily": "SHA-2", "ellipticCurve": "x"},
                "relatedCryptoMaterialProperties": {"type": "private-key", "value": "SECRET"}}),
            occurrences: vec![Occurrence { path: "main.go".into(), symbol: "crypto/sha256".into(), level: EvidenceLevel::Imported, test_only }],
            providers: providers.iter().map(|p| p.to_string()).collect(),
        }
    }

    #[test]
    fn s1961_the_component() {
        let a = asset("crypto/algorithm/sha-256", false, &[]);
        let c17 = component(&a, CycloneDxVersion::V1_7);
        assert_eq!(c17["type"], "cryptographic-asset");
        assert_eq!(c17["bom-ref"], "crypto/algorithm/sha-256");
        assert_eq!(c17["cryptoProperties"]["algorithmProperties"]["algorithmFamily"], "SHA-2");
        assert_eq!(c17["cryptoProperties"]["algorithmProperties"]["primitive"], "key-wrap");
        assert_eq!(c17["evidence"]["occurrences"][0], json!({"location": "main.go", "symbol": "crypto/sha256", "additionalContext": "imported"}));
        assert_eq!(c17["properties"], json!([{"name": EVIDENCE_KEY, "value": "imported"}]));
        assert!(c17.get("scope").is_none());
        let c16 = component(&a, CycloneDxVersion::V1_6);
        let algo = &c16["cryptoProperties"]["algorithmProperties"];
        assert!(algo.get("algorithmFamily").is_none() && algo.get("ellipticCurve").is_none());
        assert_eq!(algo["primitive"], "other");
        for c in [&c16, &c17] {
            assert!(!c.to_string().contains("SECRET"), "never the material: {c}");
        }
        let t = component(&asset("crypto/algorithm/md5", true, &[]), CycloneDxVersion::V1_6);
        assert_eq!(t["scope"], "excluded");
        assert_eq!(t["evidence"]["occurrences"][0]["additionalContext"], "imported, test");
    }

    #[test]
    fn s1961_extend() {
        let mut bom = json!({
            "metadata": {"component": {"bom-ref": "root", "purl": "pkg:golang/example.invalid/app@v1"}},
            "components": [{"bom-ref": "pkg:golang/stdlib@v1.27.3", "purl": "pkg:golang/stdlib@v1.27.3"}],
            "dependencies": [{"ref": "pkg:golang/stdlib@v1.27.3", "dependsOn": []}, {"ref": "root", "dependsOn": ["pkg:golang/stdlib@v1.27.3"]}],
            "compositions": [],
        });
        let untouched = bom.clone();
        extend(&mut bom, &[], CycloneDxVersion::V1_6);
        assert_eq!(bom, untouched, "nothing without assets");
        let assets = [
            asset("crypto/algorithm/sha-256", false, &["pkg:golang/stdlib@v1.27.3"]),
            asset("crypto/algorithm/aes", false, &["pkg:golang/stdlib@v1.27.3", "pkg:golang/example.invalid/app@v1", "pkg:missing@1"]),
        ];
        extend(&mut bom, &assets, CycloneDxVersion::V1_6);
        let deps = bom["dependencies"].as_array().unwrap();
        let refs: Vec<&str> = deps.iter().map(|d| d["ref"].as_str().unwrap()).collect();
        assert_eq!(refs, ["crypto/algorithm/aes", "crypto/algorithm/sha-256", "pkg:golang/stdlib@v1.27.3", "root"]);
        assert_eq!(deps[2]["provides"], json!(["crypto/algorithm/aes", "crypto/algorithm/sha-256"]));
        assert_eq!(deps[3]["provides"], json!(["crypto/algorithm/aes"]), "metadata.component by its bom-ref");
        assert_eq!(bom["components"].as_array().unwrap().len(), 3);
        assert_eq!(bom["compositions"][0], json!({"aggregate": "incomplete", "assemblies": ["crypto/algorithm/sha-256", "crypto/algorithm/aes"]}));
    }
}
