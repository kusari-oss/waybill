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

use std::collections::BTreeMap;

use super::super::{CellOutcome, Violation};

pub const KIND_MISSING: &str = "file-hash-missing";
pub const KIND_REPEATED: &str = "file-hash-repeated";
pub const KINDS: &[&str] = &[KIND_MISSING, KIND_REPEATED];

fn digest(purl: &str) -> Option<&str> {
    let (_, rest) = purl.split_once("?file-sha256=")?;
    Some(rest.split('&').next().unwrap_or(rest))
}

/// (format, purl, SHA-256 values) for every `file-sha256` component.
fn file_components(sboms: &super::EmittedSboms) -> Vec<(&'static str, String, Vec<String>)> {
    fn walk<'a>(v: &'a serde_json::Value, out: &mut Vec<&'a serde_json::Value>) {
        for c in v.get("components").and_then(|c| c.as_array()).into_iter().flatten() {
            out.push(c);
            walk(c, out);
        }
    }
    let values = |list: Option<&Vec<serde_json::Value>>, alg_key: &str, alg: &str, value_key: &str| -> Vec<String> {
        list.into_iter()
            .flatten()
            .filter(|h| h.get(alg_key).and_then(|a| a.as_str()) == Some(alg))
            .filter_map(|h| h.get(value_key).and_then(|v| v.as_str()).map(String::from))
            .collect()
    };
    let mut out = Vec::new();
    let mut cdx = Vec::new();
    walk(&sboms.cdx, &mut cdx);
    if let Some(root) = sboms.cdx.pointer("/metadata/component") {
        cdx.push(root);
    }
    for c in cdx {
        let Some(purl) = c.get("purl").and_then(|p| p.as_str()).filter(|p| digest(p).is_some()) else { continue };
        let h = values(c.get("hashes").and_then(|h| h.as_array()), "alg", "SHA-256", "content");
        out.push(("cdx", purl.to_string(), h));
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
        let h = values(p.get("checksums").and_then(|h| h.as_array()), "algorithm", "SHA256", "checksumValue");
        out.push(("spdx-2.3", purl.to_string(), h));
    }
    for e in sboms.spdx_3.get("@graph").and_then(|g| g.as_array()).into_iter().flatten() {
        if e.get("type").and_then(|t| t.as_str()) != Some("software_Package") {
            continue;
        }
        let Some(purl) = e.get("software_packageUrl").and_then(|p| p.as_str()).filter(|p| digest(p).is_some()) else {
            continue;
        };
        let h = values(e.get("verifiedUsing").and_then(|h| h.as_array()), "algorithm", "sha256", "hashValue");
        out.push(("spdx-3", purl.to_string(), h));
    }
    out
}

pub fn check(sboms: &super::EmittedSboms) -> CellOutcome {
    let found = file_components(sboms);
    if found.is_empty() {
        return CellOutcome::NotApplicable { reason: "no component's package URL carries `file-sha256`".to_string() };
    }
    let mut per_kind: BTreeMap<&'static str, (usize, Option<String>)> = BTreeMap::new();
    for (fmt, purl, hashes) in &found {
        let want = digest(purl).unwrap_or("");
        let kind = match hashes.as_slice() {
            [one] if one == want => continue,
            [] | [_] => KIND_MISSING,
            _ => KIND_REPEATED,
        };
        let e = per_kind.entry(kind).or_insert((0, None));
        e.0 += 1;
        e.1.get_or_insert_with(|| format!("{fmt} {purl} hashes={hashes:?}"));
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
            paths: super::super::super::super::harness::EmittedPaths {
                cdx: Default::default(),
                spdx_2_3: Default::default(),
                spdx_3: Default::default(),
            },
        }
    }

    fn one(fmt: &str) -> serde_json::Value {
        match fmt {
            "cdx" => json!([{"alg": "SHA-256", "content": D}]),
            "spdx" => json!([{"algorithm": "SHA256", "checksumValue": D}]),
            _ => json!([{"type": "Hash", "algorithm": "sha256", "hashValue": D}]),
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
        let s = sboms(json!([{"alg": "SHA-256", "content": D}, {"alg": "SHA-256", "content": D}]), one("spdx"), one("spdx3"));
        let CellOutcome::Fail(v) = check(&s) else { panic!("expected a failure") };
        assert_eq!(v[0].kind, KIND_REPEATED);
    }
}
