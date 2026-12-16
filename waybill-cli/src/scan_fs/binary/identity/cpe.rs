//! Spec 1967: the identity corpus's `cpe/` directory, the curated CPE
//! pairs a vulnerability matcher keys on, read behind the corpus's one
//! decode boundary (spec 1962 FR-023).
//!
//! One file per slug, `{"slug", "pairs": [...]}`, the primary pair first,
//! listed by `cpe/index.json` (`contracts/cpe-data.md`). Every pair carries
//! the evidence the corpus's own checks verify; this reader checks its
//! shape and the pair rules `--cpe-map` shares (`cpe_table::check_pair`).

use std::collections::{BTreeMap, BTreeSet};

use serde::Deserialize;

use super::decode::{decode_index, EntryError};

/// One slug's CPE pairs, primary first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CpeEntry {
    pub slug: String,
    pub pairs: Vec<CpePair>,
}

/// A vendor and product, with the observation behind them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CpePair {
    pub vendor: String,
    pub product: String,
    pub evidence: PairEvidence,
}

/// What the corpus records about a pair: NVD's dictionary count, the date it
/// was observed, and the files recording the count and the title query.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PairEvidence {
    pub dictionary_entries: u32,
    pub observed: String,
    pub dictionary_evidence: String,
    pub title_evidence: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EntryDoc {
    slug: String,
    pairs: Vec<PairDoc>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PairDoc {
    vendor: String,
    product: String,
    dictionary_entries: u32,
    observed: String,
    dictionary_evidence: String,
    title_evidence: String,
}

fn err(file: &str, problem: impl Into<String>) -> EntryError {
    EntryError { file: file.to_string(), problem: problem.into() }
}

/// Reads `cpe/`: `index.json` and each file it lists, in its order.
pub fn decode_cpe(files: &BTreeMap<String, Vec<u8>>) -> Result<Vec<CpeEntry>, EntryError> {
    let index = files.get("index.json").ok_or_else(|| err("cpe/index.json", "missing"))?;
    let listed = decode_index(index, "cpe/index.json")?;
    let mut seen = BTreeSet::new();
    let mut out = Vec::with_capacity(listed.len());
    for (slug, path) in listed {
        let shown = format!("cpe/{path}");
        if !seen.insert(slug.clone()) {
            return Err(err("cpe/index.json", format!("slug {slug:?} is listed twice")));
        }
        let bytes = files.get(&path).ok_or_else(|| err(&shown, format!("listed for {slug:?} but missing")))?;
        out.push(decode_file(bytes, &shown, &slug)?);
    }
    Ok(out)
}

fn decode_file(bytes: &[u8], file: &str, slug: &str) -> Result<CpeEntry, EntryError> {
    let doc: EntryDoc = serde_json::from_slice(bytes).map_err(|e| err(file, e.to_string()))?;
    if doc.slug != slug {
        return Err(err(file, format!("holds {:?}, but index.json lists it as {slug:?}", doc.slug)));
    }
    if doc.pairs.is_empty() {
        return Err(err(file, "has no vendor/product pair"));
    }
    let mut seen = BTreeSet::new();
    let mut pairs = Vec::with_capacity(doc.pairs.len());
    for p in doc.pairs {
        if !seen.insert((p.vendor.clone(), p.product.clone())) {
            return Err(err(file, format!("{}:{} appears twice", p.vendor, p.product)));
        }
        crate::generate::cpe_table::check_pair(&p.vendor, &p.product, Some(p.dictionary_entries), Some(&p.observed))
            .map_err(|reason| err(file, reason))?;
        for (field, value) in [("dictionary_evidence", &p.dictionary_evidence), ("title_evidence", &p.title_evidence)] {
            if value.trim().is_empty() {
                return Err(err(file, format!("{}:{}: {field} is empty", p.vendor, p.product)));
            }
        }
        pairs.push(CpePair {
            vendor: p.vendor,
            product: p.product,
            evidence: PairEvidence {
                dictionary_entries: p.dictionary_entries,
                observed: p.observed,
                dictionary_evidence: p.dictionary_evidence,
                title_evidence: p.title_evidence,
            },
        });
    }
    Ok(CpeEntry { slug: doc.slug, pairs })
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;
    use serde_json::{json, Value};

    fn pair(vendor: &str) -> Value {
        json!({"vendor": vendor, "product": "waybill-fixture", "dictionary_entries": 3, "observed": "2026-12-16",
               "dictionary_evidence": "measurements/cpe/x/counts.tsv", "title_evidence": "measurements/cpe/x/titles.txt"})
    }

    fn files(index: Value, entries: &[(&str, Value)]) -> BTreeMap<String, Vec<u8>> {
        let mut m = BTreeMap::new();
        m.insert("index.json".into(), serde_json::to_vec(&index).unwrap());
        for (name, doc) in entries {
            m.insert((*name).into(), serde_json::to_vec(doc).unwrap());
        }
        m
    }

    fn two() -> BTreeMap<String, Vec<u8>> {
        files(
            json!({"version": 1, "entries": [{"slug": "a", "path": "a.json"}, {"slug": "b", "path": "b.json"}]}),
            &[("a.json", json!({"slug": "a", "pairs": [pair("v1"), pair("v2")]})), ("b.json", json!({"slug": "b", "pairs": [pair("v3")]}))],
        )
    }

    fn refused(f: BTreeMap<String, Vec<u8>>) -> String {
        decode_cpe(&f).unwrap_err().to_string()
    }

    fn one(doc: Value) -> BTreeMap<String, Vec<u8>> {
        files(json!({"version": 1, "entries": [{"slug": "a", "path": "a.json"}]}), &[("a.json", doc)])
    }

    #[test]
    fn s1967_a_directory_decodes_in_order() {
        let got = decode_cpe(&two()).unwrap();
        assert_eq!(got.iter().map(|e| e.slug.as_str()).collect::<Vec<_>>(), ["a", "b"]);
        assert_eq!(got[0].pairs.iter().map(|p| p.vendor.as_str()).collect::<Vec<_>>(), ["v1", "v2"], "primary first");
        assert_eq!(got[0].pairs[0].evidence.dictionary_entries, 3);
    }

    #[test]
    fn s1967_each_rule_is_refused_naming_the_file() {
        let mut p = pair("v");
        p["extra"] = json!(1);
        // (what is wrong, the directory, the file the refusal names)
        type Case = (&'static str, BTreeMap<String, Vec<u8>>, &'static str);
        let cases: Vec<Case> = vec![
            ("an unknown field", one(json!({"slug": "a", "pairs": [p]})), "cpe/a.json"),
            ("index version 2", files(json!({"version": 2, "entries": []}), &[]), "cpe/index.json"),
            ("a listed file missing", files(json!({"version": 1, "entries": [{"slug": "a", "path": "a.json"}]}), &[]), "cpe/a.json"),
            ("a slug mismatch", one(json!({"slug": "b", "pairs": [pair("v")]})), "cpe/a.json"),
            ("a repeated slug", files(json!({"version": 1, "entries": [{"slug": "a", "path": "a.json"}, {"slug": "a", "path": "a.json"}]}),
                &[("a.json", json!({"slug": "a", "pairs": [pair("v")]}))]), "cpe/index.json"),
            ("no pairs", one(json!({"slug": "a", "pairs": []})), "cpe/a.json"),
            ("a repeated pair", one(json!({"slug": "a", "pairs": [pair("v"), pair("v")]})), "cpe/a.json"),
            ("an invalid vendor", one(json!({"slug": "a", "pairs": [pair("*")]})), "cpe/a.json"),
            ("dictionary_entries 0", one(json!({"slug": "a", "pairs": [{"vendor": "v", "product": "p", "dictionary_entries": 0,
                "observed": "2026-12-16", "dictionary_evidence": "e", "title_evidence": "t"}]})), "cpe/a.json"),
            ("a bad date", one(json!({"slug": "a", "pairs": [{"vendor": "v", "product": "p", "dictionary_entries": 1,
                "observed": "16/12/2026", "dictionary_evidence": "e", "title_evidence": "t"}]})), "cpe/a.json"),
            ("an empty evidence path", one(json!({"slug": "a", "pairs": [{"vendor": "v", "product": "p", "dictionary_entries": 1,
                "observed": "2026-12-16", "dictionary_evidence": " ", "title_evidence": "t"}]})), "cpe/a.json"),
            ("a missing evidence field", one(json!({"slug": "a", "pairs": [{"vendor": "v", "product": "p", "dictionary_entries": 1,
                "observed": "2026-12-16", "dictionary_evidence": "e"}]})), "cpe/a.json"),
        ];
        for (what, f, file) in cases {
            let e = refused(f);
            assert!(e.starts_with(file), "{what}: {e}");
        }
        // CONTROL: the valid directory those cases vary is accepted.
        assert!(decode_cpe(&two()).is_ok());
    }
}
