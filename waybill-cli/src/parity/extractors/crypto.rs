//! Spec 1961 (research R15): extractors for the crypto rows, keyed by asset
//! id so the three formats are compared asset by asset (analysis U2).
//!
//! - B6: `<provider purl>-><asset id>`.
//! - C329: `<asset id>=<canonical {cryptoProperties, occurrences}>`. The
//!   properties are compared as CycloneDX 1.6 can hold them (no
//!   `algorithmFamily` or `ellipticCurve`; `key-wrap` as `other`), the
//!   field set every format and version writes.
//! - C330: `<asset id>=<level>`.
//!
//! CycloneDX carries assets natively (`cryptographic-asset` components);
//! SPDX 2.3 and SPDX 3 as packages with the C329 and C330 annotations.

use std::collections::{BTreeSet, HashMap};

use serde_json::{json, Value};

use super::common::{canonicalize_for_compare, walk_cdx_components_main_module_and_synth_subject};

const ASSET_KEY: &str = "waybill:crypto-asset";
const EVIDENCE_KEY: &str = "waybill:crypto-evidence";

/// The 1.6 projection of `cryptoProperties`.
fn projected(props: &Value) -> Value {
    let mut p = props.clone();
    if let Some(algo) = p.get_mut("algorithmProperties").and_then(Value::as_object_mut) {
        algo.remove("algorithmFamily");
        algo.remove("ellipticCurve");
        if algo.get("primitive").and_then(Value::as_str) == Some("key-wrap") {
            algo.insert("primitive".into(), "other".into());
        }
    }
    p
}

fn c329_value(id: &str, props: &Value, occurrences: Vec<Value>) -> String {
    let mut occ = occurrences;
    occ.sort_by_key(|o| o.to_string());
    format!("{id}={}", canonicalize_for_compare(&json!({"cryptoProperties": projected(props), "occurrences": occ}), true))
}

fn occurrence(path: &str, symbol: &str, level: &str, test_only: bool) -> Value {
    json!({"path": path, "symbol": symbol, "level": level, "test_only": test_only})
}

// ---------------------------------------------------------------- CycloneDX

fn cdx_assets(doc: &Value) -> Vec<&Value> {
    walk_cdx_components_main_module_and_synth_subject(doc)
        .into_iter()
        .filter(|c| c.get("type").and_then(Value::as_str) == Some("cryptographic-asset"))
        .collect()
}

pub(super) fn b6_cdx(doc: &Value) -> BTreeSet<String> {
    let assets: BTreeSet<&str> = cdx_assets(doc).iter().filter_map(|c| c.get("bom-ref").and_then(Value::as_str)).collect();
    let purl_by_ref: HashMap<&str, &str> = walk_cdx_components_main_module_and_synth_subject(doc)
        .into_iter()
        .filter_map(|c| Some((c.get("bom-ref")?.as_str()?, c.get("purl")?.as_str()?)))
        .collect();
    let mut out = BTreeSet::new();
    for d in doc.get("dependencies").and_then(Value::as_array).into_iter().flatten() {
        let Some(from) = d.get("ref").and_then(Value::as_str).and_then(|r| purl_by_ref.get(r)) else { continue };
        for t in d.get("provides").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str) {
            if assets.contains(t) {
                out.insert(format!("{from}->{t}"));
            }
        }
    }
    out
}

pub(super) fn c329_cdx(doc: &Value) -> BTreeSet<String> {
    cdx_assets(doc)
        .into_iter()
        .filter_map(|c| {
            let id = c.get("bom-ref")?.as_str()?;
            let occurrences = c
                .pointer("/evidence/occurrences")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .map(|o| {
                    let context = o.get("additionalContext").and_then(Value::as_str).unwrap_or_default();
                    let (level, test) = match context.split_once(", ") {
                        Some((l, "test")) => (l, true),
                        _ => (context, false),
                    };
                    occurrence(
                        o.get("location").and_then(Value::as_str).unwrap_or_default(),
                        o.get("symbol").and_then(Value::as_str).unwrap_or_default(),
                        level,
                        test,
                    )
                })
                .collect();
            Some(c329_value(id, c.get("cryptoProperties")?, occurrences))
        })
        .collect()
}

pub(super) fn c330_cdx(doc: &Value) -> BTreeSet<String> {
    cdx_assets(doc)
        .into_iter()
        .filter_map(|c| {
            let id = c.get("bom-ref")?.as_str()?;
            let level = c
                .get("properties")?
                .as_array()?
                .iter()
                .find(|p| p.get("name").and_then(Value::as_str) == Some(EVIDENCE_KEY))?
                .get("value")?
                .as_str()?;
            Some(format!("{id}={level}"))
        })
        .collect()
}

// --------------------------------------------------------------------- SPDX

/// A `waybill-annotation/v1` envelope's value, when its field is `field`.
fn envelope(text: &str, field: &str) -> Option<Value> {
    let v: Value = serde_json::from_str(text).ok()?;
    (v.get("schema")?.as_str()? == "waybill-annotation/v1" && v.get("field")?.as_str()? == field).then(|| v.get("value").cloned())?
}

/// Per crypto package (its SPDX id or IRI): its C329 object and C330 level.
#[derive(Default)]
struct SpdxAsset {
    asset: Option<Value>,
    level: Option<String>,
}

fn spdx_value_string(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.clone()),
        other => Some(other.to_string()),
    }
}

/// Annotations by subject, for both SPDX versions: (subject, envelope text).
fn spdx_annotations(doc: &Value) -> Vec<(String, String)> {
    let mut out = Vec::new();
    if let Some(graph) = doc.get("@graph").and_then(Value::as_array) {
        for el in graph.iter().filter(|e| e.get("type").and_then(Value::as_str) == Some("Annotation")) {
            if let (Some(s), Some(t)) = (el.get("subject").and_then(Value::as_str), el.get("statement").and_then(Value::as_str)) {
                out.push((s.to_string(), t.to_string()));
            }
        }
    } else {
        for p in doc.get("packages").and_then(Value::as_array).into_iter().flatten() {
            let Some(id) = p.get("SPDXID").and_then(Value::as_str) else { continue };
            for a in p.get("annotations").and_then(Value::as_array).into_iter().flatten() {
                if let Some(t) = a.get("comment").and_then(Value::as_str) {
                    out.push((id.to_string(), t.to_string()));
                }
            }
        }
    }
    out
}

fn spdx_assets(doc: &Value) -> HashMap<String, SpdxAsset> {
    let mut by: HashMap<String, SpdxAsset> = HashMap::new();
    for (subject, text) in spdx_annotations(doc) {
        if let Some(v) = envelope(&text, ASSET_KEY) {
            by.entry(subject.clone()).or_default().asset = Some(v);
        }
        if let Some(v) = envelope(&text, EVIDENCE_KEY) {
            by.entry(subject).or_default().level = spdx_value_string(&v);
        }
    }
    by.retain(|_, a| a.asset.is_some());
    by
}

fn asset_id(a: &SpdxAsset) -> Option<&str> {
    a.asset.as_ref()?.get("id")?.as_str()
}

pub(super) fn c329_spdx(doc: &Value) -> BTreeSet<String> {
    spdx_assets(doc)
        .values()
        .filter_map(|a| {
            let v = a.asset.as_ref()?;
            let occurrences = v
                .get("occurrences")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .map(|o| {
                    occurrence(
                        o.get("path").and_then(Value::as_str).unwrap_or_default(),
                        o.get("symbol").and_then(Value::as_str).unwrap_or_default(),
                        o.get("level").and_then(Value::as_str).unwrap_or_default(),
                        o.get("test_only").and_then(Value::as_bool).unwrap_or(false),
                    )
                })
                .collect();
            Some(c329_value(asset_id(a)?, v.get("cryptoProperties")?, occurrences))
        })
        .collect()
}

pub(super) fn c330_spdx(doc: &Value) -> BTreeSet<String> {
    spdx_assets(doc).values().filter_map(|a| Some(format!("{}={}", asset_id(a)?, a.level.as_ref()?))).collect()
}

/// B6 in SPDX 2.3 or SPDX 3: `OTHER` / `other` with comment `provides`
/// from a package with a package URL to a crypto package.
pub(super) fn b6_spdx(doc: &Value) -> BTreeSet<String> {
    let assets = spdx_assets(doc);
    let id_of = |el: &str| assets.get(el).and_then(asset_id).map(str::to_string);
    let mut out = BTreeSet::new();
    if let Some(graph) = doc.get("@graph").and_then(Value::as_array) {
        let purl_by_iri: HashMap<&str, &str> = graph
            .iter()
            .filter_map(|e| Some((e.get("spdxId")?.as_str()?, e.get("software_packageUrl")?.as_str()?)))
            .collect();
        for r in graph.iter().filter(|e| e.get("type").and_then(Value::as_str) == Some("Relationship")) {
            if r.get("relationshipType").and_then(Value::as_str) != Some("other") || r.get("comment").and_then(Value::as_str) != Some("provides") {
                continue;
            }
            let Some(from) = r.get("from").and_then(Value::as_str).and_then(|f| purl_by_iri.get(f)) else { continue };
            for t in r.get("to").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str) {
                if let Some(id) = id_of(t) {
                    out.insert(format!("{from}->{id}"));
                }
            }
        }
    } else {
        let purl_by_id: HashMap<&str, &str> = doc
            .get("packages")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|p| {
                let id = p.get("SPDXID")?.as_str()?;
                let purl = p.get("externalRefs")?.as_array()?.iter().find_map(|r| {
                    (r.get("referenceType")?.as_str()? == "purl").then(|| r.get("referenceLocator")?.as_str())?
                })?;
                Some((id, purl))
            })
            .collect();
        for r in doc.get("relationships").and_then(Value::as_array).into_iter().flatten() {
            if r.get("relationshipType").and_then(Value::as_str) != Some("OTHER") || r.get("comment").and_then(Value::as_str) != Some("provides") {
                continue;
            }
            let (Some(from), Some(to)) = (
                r.get("spdxElementId").and_then(Value::as_str).and_then(|f| purl_by_id.get(f)),
                r.get("relatedSpdxElement").and_then(Value::as_str).and_then(id_of),
            ) else {
                continue;
            };
            out.insert(format!("{from}->{to}"));
        }
    }
    out
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;

    #[test]
    fn s1961_the_projection_drops_what_1_6_cannot_hold() {
        let p = json!({"algorithmProperties": {"algorithmFamily": "SHA-2", "ellipticCurve": "x", "primitive": "key-wrap"}});
        assert_eq!(projected(&p), json!({"algorithmProperties": {"primitive": "other"}}));
    }

    #[test]
    fn s1961_cdx_and_spdx23_agree_per_asset() {
        let cdx = json!({
            "components": [
                {"type": "library", "bom-ref": "lib", "purl": "pkg:golang/stdlib@v1"},
                {"type": "cryptographic-asset", "bom-ref": "crypto/algorithm/a", "cryptoProperties": {"assetType": "algorithm"},
                 "evidence": {"occurrences": [{"location": "m.go", "symbol": "crypto/a", "additionalContext": "imported, test"}]},
                 "properties": [{"name": EVIDENCE_KEY, "value": "imported"}]},
            ],
            "dependencies": [{"ref": "lib", "provides": ["crypto/algorithm/a"]}],
        });
        let env = |field: &str, value: Value| json!({"comment": json!({"schema": "waybill-annotation/v1", "field": field, "value": value}).to_string()});
        let spdx = json!({
            "packages": [
                {"SPDXID": "SPDXRef-lib", "externalRefs": [{"referenceType": "purl", "referenceLocator": "pkg:golang/stdlib@v1"}]},
                {"SPDXID": "SPDXRef-a", "annotations": [
                    env(ASSET_KEY, json!({"id": "crypto/algorithm/a", "cryptoProperties": {"assetType": "algorithm"},
                        "occurrences": [{"path": "m.go", "symbol": "crypto/a", "level": "imported", "test_only": true}]})),
                    env(EVIDENCE_KEY, json!("imported")),
                ]},
            ],
            "relationships": [{"spdxElementId": "SPDXRef-lib", "relatedSpdxElement": "SPDXRef-a", "relationshipType": "OTHER", "comment": "provides"}],
        });
        assert_eq!(b6_cdx(&cdx), b6_spdx(&spdx));
        assert_eq!(b6_cdx(&cdx), ["pkg:golang/stdlib@v1->crypto/algorithm/a".to_string()].into());
        assert_eq!(c329_cdx(&cdx), c329_spdx(&spdx));
        assert_eq!(c330_cdx(&cdx), c330_spdx(&spdx));
        assert_eq!(c330_cdx(&cdx), ["crypto/algorithm/a=imported".to_string()].into());
    }
}
