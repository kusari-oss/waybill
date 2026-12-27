//! I17 — every component whose package URL carries `file-sha256` has
//! exactly one SHA-256 hash, equal to it, in every format.
//!
//! A file-level component's identity is its digest. Before spec 1711
//! (#1904) 1,868 of 2,692 such components on the ROCm SDK carried it only
//! inside the package URL, where no consumer of a hash field looks, and the
//! CISA coverage check passed because one other component had a hash.
//!
//! **Identified** from each document alone: the package URL is CycloneDX
//! `purl`, SPDX 2.3's `purl` external reference, or SPDX 3's
//! `software_packageUrl`; the hash is CycloneDX `hashes[]` (`SHA-256`),
//! SPDX 2.3 `checksums[]` (`SHA256`) or SPDX 3 `verifiedUsing[]`
//! (`sha256`). CycloneDX components are walked recursively, since owned
//! binaries nest under their package (spec 1536).

use std::collections::{BTreeMap, BTreeSet};

use super::super::{CellOutcome, Violation};

pub const KIND_MISSING: &str = "file-hash-missing";
pub const KIND_REPEATED: &str = "file-hash-repeated";
/// Spec 1712 (#1905): not exactly one SHA-512, or SHA-512s that differ
/// between formats.
pub const KIND_SHA512_MISSING: &str = "file-sha512-missing";
/// Spec 1712 (#1906): a BSI `distribution` reference or SPDX 3
/// `hasDistributionArtifact` file whose SHA-512 is not the component's.
pub const KIND_PLACEMENT_DISAGREES: &str = "file-placement-disagrees";
pub const KINDS: &[&str] = &[KIND_MISSING, KIND_REPEATED, KIND_SHA512_MISSING, KIND_PLACEMENT_DISAGREES];

fn digest(purl: &str) -> Option<&str> {
    let (_, rest) = purl.split_once("?file-sha256=")?;
    Some(rest.split('&').next().unwrap_or(rest))
}

/// One `file-sha256` component in one format.
struct Found {
    fmt: &'static str,
    purl: String,
    sha256: Vec<String>,
    sha512: Vec<String>,
    /// SHA-512s its BSI placement carries (spec 1712), if any.
    placed: Vec<String>,
}

fn values(list: Option<&Vec<serde_json::Value>>, alg_key: &str, alg: &str, value_key: &str) -> Vec<String> {
    list.into_iter()
        .flatten()
        .filter(|h| h.get(alg_key).and_then(|a| a.as_str()) == Some(alg))
        .filter_map(|h| h.get(value_key).and_then(|v| v.as_str()).map(String::from))
        .collect()
}

fn file_components(sboms: &super::EmittedSboms) -> Vec<Found> {
    fn walk<'a>(v: &'a serde_json::Value, out: &mut Vec<&'a serde_json::Value>) {
        for c in v.get("components").and_then(|c| c.as_array()).into_iter().flatten() {
            out.push(c);
            walk(c, out);
        }
    }
    let mut out = Vec::new();
    let mut cdx = Vec::new();
    walk(&sboms.cdx, &mut cdx);
    if let Some(root) = sboms.cdx.pointer("/metadata/component") {
        cdx.push(root);
    }
    for c in cdx {
        let Some(purl) = c.get("purl").and_then(|p| p.as_str()).filter(|p| digest(p).is_some()) else { continue };
        let hashes = c.get("hashes").and_then(|h| h.as_array());
        let placed = c
            .get("externalReferences")
            .and_then(|r| r.as_array())
            .into_iter()
            .flatten()
            .filter(|r| r.get("type").and_then(|t| t.as_str()) == Some("distribution"))
            .flat_map(|r| values(r.get("hashes").and_then(|h| h.as_array()), "alg", "SHA-512", "content"))
            .collect();
        out.push(Found {
            fmt: "cdx",
            purl: purl.to_string(),
            sha256: values(hashes, "alg", "SHA-256", "content"),
            sha512: values(hashes, "alg", "SHA-512", "content"),
            placed,
        });
    }
    for p in super::spdx_packages(&sboms.spdx_2_3) {
        let purl = p
            .get("externalRefs")
            .and_then(|r| r.as_array())
            .into_iter()
            .flatten()
            .find(|r| r.get("referenceType").and_then(|t| t.as_str()) == Some("purl"))
            .and_then(|r| r.get("referenceLocator").and_then(|l| l.as_str()));
        let Some(purl) = purl.filter(|p| digest(p).is_some()) else { continue };
        let sums = p.get("checksums").and_then(|h| h.as_array());
        out.push(Found {
            fmt: "spdx-2.3",
            purl: purl.to_string(),
            sha256: values(sums, "algorithm", "SHA256", "checksumValue"),
            sha512: values(sums, "algorithm", "SHA512", "checksumValue"),
            placed: Vec::new(),
        });
    }
    let graph: &[serde_json::Value] =
        sboms.spdx_3.get("@graph").and_then(|g| g.as_array()).map(|v| v.as_slice()).unwrap_or(&[]);
    let by_id: BTreeMap<&str, &serde_json::Value> =
        graph.iter().filter_map(|e| Some((e.get("spdxId")?.as_str()?, e))).collect();
    for e in graph {
        if e.get("type").and_then(|t| t.as_str()) != Some("software_Package") {
            continue;
        }
        let Some(purl) = e.get("software_packageUrl").and_then(|p| p.as_str()).filter(|p| digest(p).is_some()) else {
            continue;
        };
        let id = e.get("spdxId").and_then(|i| i.as_str()).unwrap_or("");
        let placed = graph
            .iter()
            .filter(|r| {
                r.get("relationshipType").and_then(|t| t.as_str()) == Some("hasDistributionArtifact")
                    && r.get("from").and_then(|f| f.as_str()) == Some(id)
            })
            .flat_map(|r| r.get("to").and_then(|t| t.as_array()).into_iter().flatten())
            .filter_map(|t| by_id.get(t.as_str()?))
            .flat_map(|f| values(f.get("verifiedUsing").and_then(|h| h.as_array()), "algorithm", "sha512", "hashValue"))
            .collect();
        let vu = e.get("verifiedUsing").and_then(|h| h.as_array());
        out.push(Found {
            fmt: "spdx-3",
            purl: purl.to_string(),
            sha256: values(vu, "algorithm", "sha256", "hashValue"),
            sha512: values(vu, "algorithm", "sha512", "hashValue"),
            placed,
        });
    }
    out
}

pub fn check(sboms: &super::EmittedSboms) -> CellOutcome {
    let found = file_components(sboms);
    if found.is_empty() {
        return CellOutcome::NotApplicable { reason: "no component's package URL carries `file-sha256`".to_string() };
    }
    let mut per_kind: BTreeMap<&'static str, (usize, Option<String>)> = BTreeMap::new();
    let mut note = |kind: &'static str, example: String| {
        let e = per_kind.entry(kind).or_insert((0, None));
        e.0 += 1;
        e.1.get_or_insert(example);
    };
    // One SHA-512 per PURL across formats.
    let mut sha512_by_purl: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for f in &found {
        let want = digest(&f.purl).unwrap_or("");
        match f.sha256.as_slice() {
            [one] if one == want => {}
            [] | [_] => note(KIND_MISSING, format!("{} {} hashes={:?}", f.fmt, f.purl, f.sha256)),
            _ => note(KIND_REPEATED, format!("{} {} hashes={:?}", f.fmt, f.purl, f.sha256)),
        }
        match f.sha512.as_slice() {
            [one] => {
                sha512_by_purl.entry(f.purl.as_str()).or_default().insert(one.as_str());
                if f.placed.iter().any(|p| p != one) {
                    note(KIND_PLACEMENT_DISAGREES, format!("{} {} sha512={one} placed={:?}", f.fmt, f.purl, f.placed));
                }
            }
            _ => note(KIND_SHA512_MISSING, format!("{} {} sha512={:?}", f.fmt, f.purl, f.sha512)),
        }
    }
    for (purl, values) in &sha512_by_purl {
        if values.len() > 1 {
            note(KIND_SHA512_MISSING, format!("{purl}: formats disagree {values:?}"));
        }
    }
    if per_kind.is_empty() {
        return CellOutcome::Pass;
    }
    CellOutcome::Fail(per_kind.into_iter().map(|(kind, (count, example))| Violation { kind, count, example }).collect())
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;
    use serde_json::json;

    const D: &str = "aaaa";

    fn sboms(cdx_hashes: serde_json::Value, spdx_sums: serde_json::Value, spdx3_hashes: serde_json::Value) -> super::super::EmittedSboms {
        let purl = format!("pkg:generic/libwaybill-fixture.so?file-sha256={D}");
        super::super::EmittedSboms {
            cdx: json!({"components": [{"purl": purl, "hashes": cdx_hashes}]}),
            spdx_2_3: json!({"packages": [{"externalRefs": [{"referenceType": "purl", "referenceLocator": purl}], "checksums": spdx_sums}]}),
            spdx_3: json!({"@graph": [{"type": "software_Package", "software_packageUrl": purl, "verifiedUsing": spdx3_hashes}]}),
            openvex: None,
            paths: super::super::super::super::harness::EmittedPaths {
                cdx: Default::default(),
                spdx_2_3: Default::default(),
                spdx_3: Default::default(),
                openvex: None,
            },
        }
    }

    const E: &str = "eeee";

    /// One SHA-256 (`D`) and one SHA-512 (`E`), in the format's shape.
    fn one(fmt: &str) -> serde_json::Value {
        match fmt {
            "cdx" => json!([{"alg": "SHA-256", "content": D}, {"alg": "SHA-512", "content": E}]),
            "spdx" => json!([{"algorithm": "SHA256", "checksumValue": D}, {"algorithm": "SHA512", "checksumValue": E}]),
            _ => json!([{"type": "Hash", "algorithm": "sha256", "hashValue": D}, {"type": "Hash", "algorithm": "sha512", "hashValue": E}]),
        }
    }

    #[test]
    fn passes_with_one_matching_hash_in_every_format() {
        assert!(matches!(check(&sboms(one("cdx"), one("spdx"), one("spdx3"))), CellOutcome::Pass));
    }

    #[test]
    fn not_applicable_without_a_file_component() {
        let mut s = sboms(one("cdx"), one("spdx"), one("spdx3"));
        s.cdx = json!({"components": [{"purl": "pkg:npm/x@1"}]});
        s.spdx_2_3 = json!({"packages": []});
        s.spdx_3 = json!({"@graph": []});
        assert!(matches!(check(&s), CellOutcome::NotApplicable { .. }));
    }

    #[test]
    fn a_missing_hash_in_any_format_fails() {
        for s in [
            sboms(json!([]), one("spdx"), one("spdx3")),
            sboms(one("cdx"), json!([]), one("spdx3")),
            sboms(one("cdx"), one("spdx"), json!([])),
        ] {
            let CellOutcome::Fail(v) = check(&s) else { panic!("expected a failure") };
            assert_eq!(v[0].kind, KIND_MISSING);
        }
    }

    #[test]
    fn a_different_hash_fails() {
        let s = sboms(json!([{"alg": "SHA-256", "content": "bbbb"}]), one("spdx"), one("spdx3"));
        let CellOutcome::Fail(v) = check(&s) else { panic!("expected a failure") };
        assert_eq!(v[0].kind, KIND_MISSING);
    }

    #[test]
    fn a_repeated_hash_fails() {
        let s = sboms(
            json!([{"alg": "SHA-256", "content": D}, {"alg": "SHA-256", "content": D}, {"alg": "SHA-512", "content": E}]),
            one("spdx"),
            one("spdx3"),
        );
        let CellOutcome::Fail(v) = check(&s) else { panic!("expected a failure") };
        assert_eq!(v[0].kind, KIND_REPEATED);
    }

    fn kinds(s: &super::super::EmittedSboms) -> Vec<&'static str> {
        match check(s) {
            CellOutcome::Fail(v) => v.iter().map(|x| x.kind).collect(),
            _ => Vec::new(),
        }
    }

    /// Spec 1712: a missing or repeated SHA-512 in any format, and
    /// SHA-512s that differ between formats.
    #[test]
    fn a_missing_repeated_or_differing_sha512_fails() {
        let no512 = json!([{"alg": "SHA-256", "content": D}]);
        assert_eq!(kinds(&sboms(no512, one("spdx"), one("spdx3"))), [KIND_SHA512_MISSING]);
        let two512 = json!([{"alg": "SHA-256", "content": D}, {"alg": "SHA-512", "content": E}, {"alg": "SHA-512", "content": E}]);
        assert_eq!(kinds(&sboms(two512, one("spdx"), one("spdx3"))), [KIND_SHA512_MISSING]);
        let other = json!([{"alg": "SHA-256", "content": D}, {"alg": "SHA-512", "content": "ffff"}]);
        assert_eq!(kinds(&sboms(other, one("spdx"), one("spdx3"))), [KIND_SHA512_MISSING]);
    }

    /// Spec 1712: a placement whose SHA-512 is not the component's.
    #[test]
    fn a_disagreeing_placement_fails() {
        let mut s = sboms(one("cdx"), one("spdx"), one("spdx3"));
        s.cdx["components"][0]["externalReferences"] =
            json!([{"type": "distribution", "url": "lib/x", "hashes": [{"alg": "SHA-512", "content": "ffff"}]}]);
        assert_eq!(kinds(&s), [KIND_PLACEMENT_DISAGREES]);
        let mut s = sboms(one("cdx"), one("spdx"), one("spdx3"));
        s.spdx_3["@graph"][0]["spdxId"] = json!("p");
        s.spdx_3["@graph"].as_array_mut().unwrap().push(json!({"type": "software_File", "spdxId": "f", "verifiedUsing": [{"type": "Hash", "algorithm": "sha512", "hashValue": "ffff"}]}));
        s.spdx_3["@graph"].as_array_mut().unwrap().push(json!({"type": "Relationship", "spdxId": "r", "from": "p", "to": ["f"], "relationshipType": "hasDistributionArtifact"}));
        assert_eq!(kinds(&s), [KIND_PLACEMENT_DISAGREES]);
        // An agreeing placement passes.
        let mut s = sboms(one("cdx"), one("spdx"), one("spdx3"));
        s.cdx["components"][0]["externalReferences"] =
            json!([{"type": "distribution", "url": "lib/x", "hashes": [{"alg": "SHA-512", "content": E}]}]);
        assert!(matches!(check(&s), CellOutcome::Pass));
    }
}
