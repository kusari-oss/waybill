//! Spec 1965 (#1999, slice 2): each library's own symbol sets, from the
//! identity corpus's `symbols/` directory (contract `corpus-symbols.md`):
//! an `index.json` and one file per library. Decoded here, beside
//! `libraries/`'s decoder, into [`LibrarySymbols`]; the matcher
//! (`binary::symbol_match`) and the catalog see only the model.
//!
//! A file's `builds`, `curated` and `versions` are decoded and checked, and
//! not kept: they are review data, and `versions` is slice 3's (FR-018).

use std::collections::BTreeMap;

use serde::Deserialize;

use super::decode::{decode_index, EntryError};

/// One set of symbols that identifies a library file.
#[derive(Clone, Debug, PartialEq)]
pub struct SymbolSet {
    /// The library file it is for (`libcrypto`); informative.
    pub file: String,
    /// Sorted, unique.
    pub defined: Vec<String>,
    /// `min_share` × 10 000, exact: the corpus states it to four places.
    need: u32,
}

impl SymbolSet {
    /// Whether a file defining `count` of this set's symbols reaches it
    /// (research R4): `count / len ≥ min_share`, compared in integers.
    pub fn reaches(&self, count: usize) -> bool {
        count as u64 * 10_000 >= u64::from(self.need) * self.defined.len() as u64
    }
}

/// One library's sets, from `symbols/<slug>.json`.
#[derive(Clone, Debug, PartialEq)]
pub struct LibrarySymbols {
    pub slug: String,
    /// The names installed-library records give it (spec 1685), joined
    /// with its `libraries/` entry's names by the catalog.
    pub names: Vec<String>,
    pub sets: Vec<SymbolSet>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FileDoc {
    slug: String,
    #[serde(default)]
    names: Option<Vec<String>>,
    symbols: Vec<SetDoc>,
    #[serde(default)]
    versions: Option<VersionsDoc>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SetDoc {
    file: String,
    defined: Vec<String>,
    min_share: f64,
    builds: Vec<BuildDoc>,
    #[serde(default)]
    curated: Option<CuratedDoc>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BuildDoc {
    #[allow(dead_code)]
    version: String,
    #[allow(dead_code)]
    package: String,
    sha256: String,
    format: String,
    identity: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CuratedDoc {
    #[allow(dead_code)]
    record: String,
    #[allow(dead_code)]
    waybill_file: String,
    waybill_file_sha256: String,
    required: u32,
    #[serde(default)]
    upstream: Option<UpstreamDoc>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct UpstreamDoc {
    #[allow(dead_code)]
    project: String,
    #[allow(dead_code)]
    tag: String,
    #[allow(dead_code)]
    file: String,
    sha256: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VersionsDoc {
    file: String,
    series: Vec<SeriesDoc>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SeriesDoc {
    series: String,
    #[allow(dead_code)]
    tag: String,
    ledger_sha256: String,
    added: Vec<String>,
    removed: Vec<String>,
}

fn err(file: &str, problem: impl Into<String>) -> EntryError {
    EntryError { file: file.to_string(), problem: problem.into() }
}

fn is_hex64(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn is_library_file(s: &str) -> bool {
    s.strip_prefix("lib").is_some_and(|rest| {
        !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'+' | b'-'))
    })
}

fn is_word(s: &str) -> bool {
    !s.is_empty() && !s.chars().any(char::is_whitespace)
}

/// `min_share` × 10 000, when it lies in (0, 1] and has at most four places.
fn need(min_share: f64) -> Option<u32> {
    if !(min_share > 0.0 && min_share <= 1.0) {
        return None;
    }
    let scaled = min_share * 10_000.0;
    let rounded = scaled.round();
    ((scaled - rounded).abs() < 1e-6).then_some(rounded as u32)
}

fn decode_file(bytes: &[u8], file: &str, slug: &str) -> Result<LibrarySymbols, EntryError> {
    let doc: FileDoc = serde_json::from_slice(bytes).map_err(|e| err(file, e.to_string()))?;
    if doc.slug != slug {
        return Err(err(file, format!("holds {:?}, but index.json lists it as {slug:?}", doc.slug)));
    }
    let names = doc.names.unwrap_or_default();
    if names.iter().any(|n| !is_word(n)) || names.iter().collect::<std::collections::BTreeSet<_>>().len() != names.len() {
        return Err(err(file, "names must be unique and hold no whitespace"));
    }
    if doc.symbols.is_empty() {
        return Err(err(file, "has no symbol set"));
    }
    let mut sets = Vec::with_capacity(doc.symbols.len());
    for s in doc.symbols {
        let at = format!("set {:?}", s.file);
        if !is_library_file(&s.file) {
            return Err(err(file, format!("{at}: file must be lib followed by [a-z0-9_+-]")));
        }
        if s.defined.is_empty() || s.defined.iter().any(|d| !is_word(d)) || s.defined.windows(2).any(|w| w[0] >= w[1]) {
            return Err(err(file, format!("{at}: defined must be non-empty, sorted, unique and hold no whitespace")));
        }
        let Some(need) = need(s.min_share) else {
            return Err(err(file, format!("{at}: min_share {} must be in (0, 1] with at most four places", s.min_share)));
        };
        if s.curated.is_none() && s.builds.is_empty() {
            return Err(err(file, format!("{at}: a derived set needs at least one build")));
        }
        for b in &s.builds {
            if !is_hex64(&b.sha256) || !matches!(b.format.as_str(), "elf" | "macho" | "pe")
                || !matches!(b.identity.as_str(), "package" | "keg" | "banner" | "tag")
            {
                return Err(err(file, format!("{at}: build {}: sha256, format or identity is not one waybill reads", b.sha256)));
            }
        }
        if let Some(c) = &s.curated {
            if c.required == 0 || !is_hex64(&c.waybill_file_sha256) || c.upstream.as_ref().is_some_and(|u| !is_hex64(&u.sha256)) {
                return Err(err(file, format!("{at}: curated block is not one waybill reads")));
            }
        }
        sets.push(SymbolSet { file: s.file, defined: s.defined, need });
    }
    if let Some(v) = doc.versions {
        let series_ok = |x: &SeriesDoc| {
            x.series.split_once('.').is_some_and(|(a, b)| {
                !a.is_empty() && !b.is_empty() && a.bytes().all(|c| c.is_ascii_digit()) && b.bytes().all(|c| c.is_ascii_digit())
            }) && is_hex64(&x.ledger_sha256)
                && x.added.iter().chain(&x.removed).all(|n| is_word(n))
        };
        if !is_library_file(&v.file) || v.series.len() < 2 || !v.series.iter().all(series_ok) {
            return Err(err(file, "versions is not one waybill reads"));
        }
    }
    Ok(LibrarySymbols { slug: doc.slug, names, sets })
}

/// `symbols/`'s files, by file name: `index.json` and the files it lists,
/// in its order. Every listed file must be present.
pub fn decode_symbols(files: &BTreeMap<String, Vec<u8>>) -> Result<Vec<LibrarySymbols>, EntryError> {
    let index = files.get("index.json").ok_or_else(|| err("symbols/index.json", "missing"))?;
    let listed = decode_index(index, "symbols/index.json")?;
    let mut out = Vec::with_capacity(listed.len());
    for (slug, path) in listed {
        let shown = format!("symbols/{path}");
        let bytes = files.get(&path).ok_or_else(|| err(&shown, format!("listed for {slug:?} but missing")))?;
        out.push(decode_file(bytes, &shown, &slug)?);
    }
    Ok(out)
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;
    use serde_json::json;

    const SHA: &str = "0000000000000000000000000000000000000000000000000000000000000001";

    fn set(defined: &[&str], min_share: f64) -> serde_json::Value {
        json!({"file": "libwaybill-fixture", "defined": defined, "min_share": min_share,
               "builds": [{"version": "1.0", "package": "waybill-fixture 1.0", "sha256": SHA, "format": "elf", "identity": "tag"}]})
    }

    fn files(doc: serde_json::Value) -> BTreeMap<String, Vec<u8>> {
        let mut m = BTreeMap::new();
        m.insert("index.json".into(), br#"{"version": 1, "entries": [{"slug": "waybill-fixture", "path": "waybill-fixture.json"}]}"#.to_vec());
        m.insert("waybill-fixture.json".into(), serde_json::to_vec(&doc).unwrap());
        m
    }

    fn decode(doc: serde_json::Value) -> Result<Vec<LibrarySymbols>, EntryError> {
        decode_symbols(&files(doc))
    }

    #[test]
    fn a_file_decodes() {
        let got = decode(json!({"slug": "waybill-fixture", "names": ["wf"], "symbols": [set(&["a", "b", "c", "d"], 0.75)]})).unwrap();
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].names, vec!["wf".to_string()]);
        assert_eq!(got[0].sets[0].defined, vec!["a", "b", "c", "d"]);
    }

    #[test]
    fn the_reach_rule_is_exact_at_four_places() {
        let s = |n: usize, m: f64| SymbolSet { file: "libx".into(), defined: (0..n).map(|i| format!("s{i:02}")).collect(), need: need(m).unwrap() };
        // 8 of 10 at 0.8: exactly at the threshold, and one below.
        assert!(s(10, 0.8).reaches(8));
        assert!(!s(10, 0.8).reaches(7));
        // libva: 6 of 11 at 0.5454 (6/11 = 0.54545…), 5 of 11 not.
        assert!(s(11, 0.5454).reaches(6));
        assert!(!s(11, 0.5454).reaches(5));
        // 1.0 needs every symbol.
        assert!(s(4, 1.0).reaches(4));
        assert!(!s(4, 1.0).reaches(3));
    }

    #[test]
    fn versions_are_decoded_and_checked() {
        let series = |s: &str| json!({"series": s, "tag": "t", "ledger_sha256": SHA, "added": ["a"], "removed": []});
        let ok = json!({"slug": "waybill-fixture", "symbols": [set(&["a"], 1.0)],
                        "versions": {"file": "libwaybill-fixture", "series": [series("1.1"), series("3.0")]}});
        assert!(decode(ok).is_ok());
        let bad = json!({"slug": "waybill-fixture", "symbols": [set(&["a"], 1.0)],
                         "versions": {"file": "libwaybill-fixture", "series": [series("1.1"), series("three")]}});
        assert!(decode(bad).unwrap_err().problem.contains("versions"));
    }

    #[test]
    fn refusals() {
        let base = || json!({"slug": "waybill-fixture", "symbols": [set(&["a", "b"], 0.5)]});
        let mut unknown = base();
        unknown["extra"] = json!(1);
        assert!(decode(unknown).is_err(), "an unknown field");
        let mut set_unknown = base();
        set_unknown["symbols"][0]["extra"] = json!(1);
        assert!(decode(set_unknown).is_err(), "an unknown field in a set");
        assert!(decode(json!({"slug": "other", "symbols": [set(&["a"], 0.5)]})).unwrap_err().problem.contains("index.json lists"));
        assert!(decode(json!({"slug": "waybill-fixture", "symbols": []})).is_err(), "no set");
        assert!(decode(json!({"slug": "waybill-fixture", "symbols": [set(&["b", "a"], 0.5)]})).is_err(), "unsorted");
        assert!(decode(json!({"slug": "waybill-fixture", "symbols": [set(&["a", "a"], 0.5)]})).is_err(), "duplicate");
        assert!(decode(json!({"slug": "waybill-fixture", "symbols": [set(&["a b"], 0.5)]})).is_err(), "whitespace");
        assert!(decode(json!({"slug": "waybill-fixture", "symbols": [set(&["a"], 0.0)]})).is_err(), "min_share 0");
        assert!(decode(json!({"slug": "waybill-fixture", "symbols": [set(&["a"], 1.5)]})).is_err(), "min_share above 1");
        assert!(decode(json!({"slug": "waybill-fixture", "symbols": [set(&["a"], 0.12345)]})).is_err(), "five places");
        let mut no_builds = base();
        no_builds["symbols"][0]["builds"] = json!([]);
        assert!(decode(no_builds).unwrap_err().problem.contains("needs at least one build"));
        let mut curated = base();
        curated["symbols"][0]["builds"] = json!([]);
        curated["symbols"][0]["curated"] = json!({"record": "r", "waybill_file": "f.rs", "waybill_file_sha256": SHA, "required": 1});
        assert!(decode(curated).is_ok(), "a curated set may have no build");
        let mut m = files(base());
        m.insert("index.json".into(), br#"{"version": 2, "entries": []}"#.to_vec());
        assert!(decode_symbols(&m).unwrap_err().problem.contains("format version 2"));
        let mut missing = files(base());
        missing.remove("waybill-fixture.json");
        assert!(decode_symbols(&missing).unwrap_err().problem.contains("missing"));
    }
}
