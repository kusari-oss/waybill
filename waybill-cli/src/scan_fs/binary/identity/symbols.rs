//! Spec 1965 (#1999, slice 2): each library's own symbol sets, from the
//! identity corpus's `symbols/` directory (contract `corpus-symbols.md`):
//! an `index.json` and one file per library. Decoded here, beside
//! `libraries/`'s decoder, into [`LibrarySymbols`]; the matcher
//! (`binary::symbol_match`) and the catalog see only the model.
//!
//! A file's `builds` and `curated` are decoded and checked, and not kept:
//! they are review data. Its `versions` is kept as a [`SeriesTable`] (spec
//! 1966, #1999 slice 3), the release series its symbols place a file in.

use std::collections::{BTreeMap, HashSet};

use serde::{Deserialize, Serialize};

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
    /// Spec 1966: the release series its symbols place a file in, when the
    /// corpus has them (OpenSSL's `libcrypto` at `9aa3669`).
    pub versions: Option<SeriesTable>,
}

/// Spec 1966 (data-model.md): a library's release series, in data order,
/// from the corpus's `versions`. `tag` and `ledger_sha256` are review data,
/// checked and not kept.
#[derive(Clone, Debug, PartialEq)]
pub struct SeriesTable {
    /// The set file the series describe (`libcrypto`).
    pub file: String,
    pub series: Vec<Series>,
    /// Every symbol some series exports.
    pub known: HashSet<String>,
}

/// One release series, `major.minor`.
#[derive(Clone, Debug, PartialEq)]
pub struct Series {
    pub major: u32,
    pub minor: u32,
    /// Exported by this series and not by the one before (the first: all).
    pub added: HashSet<String>,
    /// Exported by this series: the previous series' set, plus `added`,
    /// minus `removed`.
    pub exported: HashSet<String>,
}

impl Series {
    /// `major.minor`.
    pub fn name(&self) -> String {
        format!("{}.{}", self.major, self.minor)
    }

    fn bound(&self) -> String {
        format!("{}.{}.0", self.major, self.minor)
    }
}

/// Spec 1966: a file's version range, the value of `waybill:version-range`
/// (C335). Keys serialize sorted: `evidence`, then `range`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VersionRange {
    pub evidence: String,
    pub range: String,
}

impl VersionRange {
    /// Spec 1966 (data-model.md): the span of two files' ranges, for a
    /// component both files make up. Each bound is the wider of the two, and
    /// open if either is; `None` when the span states nothing. The evidence
    /// is both evidences' parts, sorted, de-duplicated, joined with `; `.
    pub fn span(&self, other: &VersionRange) -> Option<VersionRange> {
        let (a, b) = (bounds_of(&self.range)?, bounds_of(&other.range)?);
        let lower = match (a.0, b.0) {
            (Some(x), Some(y)) => Some(x.min(y)),
            _ => None,
        };
        let upper = match (a.1, b.1) {
            (Some(x), Some(y)) => Some(x.max(y)),
            _ => None,
        };
        let mut parts = Vec::new();
        if let Some((m, n)) = lower {
            parts.push(format!(">={m}.{n}.0"));
        }
        if let Some((m, n)) = upper {
            parts.push(format!("<{m}.{n}.0"));
        }
        if parts.is_empty() {
            return None;
        }
        let mut evidence: Vec<&str> = self.evidence.split("; ").chain(other.evidence.split("; ")).collect();
        evidence.sort_unstable();
        evidence.dedup();
        Some(VersionRange { evidence: evidence.join("; "), range: format!("vers:generic/{}", parts.join("|")) })
    }
}

/// A series as `(major, minor)`.
type SeriesKey = (u32, u32);

/// The `(lower, upper)` bounds of a range this module wrote; `None` for
/// anything else.
fn bounds_of(range: &str) -> Option<(Option<SeriesKey>, Option<SeriesKey>)> {
    let mut lower = None;
    let mut upper = None;
    for c in range.strip_prefix("vers:generic/")?.split('|') {
        let (slot, v) = match (c.strip_prefix(">="), c.strip_prefix('<')) {
            (Some(v), _) => (&mut lower, v),
            (None, Some(v)) => (&mut upper, v),
            _ => return None,
        };
        *slot = Some(series_name(v.strip_suffix(".0")?)?);
    }
    Some((lower, upper))
}

impl SeriesTable {
    /// The series consistent with a file's definitions, as indexes in data
    /// order (the corpus's rule): the file defines no symbol of `known` the
    /// series lacks, and at least one symbol the series added.
    pub fn consistent(&self, defined: &HashSet<&str>) -> Vec<usize> {
        let in_known: Vec<&str> = defined.iter().copied().filter(|d| self.known.contains(*d)).collect();
        self.series
            .iter()
            .enumerate()
            .filter(|(_, s)| in_known.iter().all(|d| s.exported.contains(*d)))
            .filter(|(_, s)| defined.iter().any(|d| s.added.contains(*d)))
            .map(|(i, _)| i)
            .collect()
    }

    /// The range covering the consistent series (research R4): from the
    /// lowest's `X.Y.0` to the next series in the data after the highest. The
    /// first series is open below and the last open above, so the range
    /// holds for every build the data cannot tell apart. `None` when no
    /// series is consistent, or when the range would state nothing.
    pub fn range(&self, defined: &HashSet<&str>) -> Option<VersionRange> {
        let consistent = self.consistent(defined);
        let range = self.bounds(*consistent.first()?, *consistent.last()?)?;
        let evidence = consistent
            .iter()
            .map(|&i| {
                let s = &self.series[i];
                let added = defined.iter().filter(|d| s.added.contains(**d)).count();
                let lacks = self.known.len() - s.exported.len();
                format!(
                    "series {}: defines {} of the {} symbols it added, and none of the {} known symbols it lacks",
                    s.name(),
                    added,
                    s.added.len(),
                    lacks
                )
            })
            .collect::<Vec<_>>()
            .join("; ");
        Some(VersionRange { evidence, range })
    }

    /// The `vers` range from series `lo` to series `hi` (indexes): `>=` the
    /// lowest's `X.Y.0` unless it is the first, `<` the next series' unless
    /// `hi` is the last. `None` when both are open: it would state nothing.
    pub fn bounds(&self, lo: usize, hi: usize) -> Option<String> {
        let mut bounds = Vec::new();
        if lo > 0 {
            bounds.push(format!(">={}", self.series.get(lo)?.bound()));
        }
        if let Some(next) = self.series.get(hi + 1) {
            bounds.push(format!("<{}", next.bound()));
        }
        (!bounds.is_empty()).then(|| format!("vers:generic/{}", bounds.join("|")))
    }
}

/// `major.minor`, both decimal.
fn series_name(s: &str) -> Option<(u32, u32)> {
    let (a, b) = s.split_once('.')?;
    let digits = |x: &str| !x.is_empty() && x.bytes().all(|c| c.is_ascii_digit());
    if !(digits(a) && digits(b)) {
        return None;
    }
    Some((a.parse().ok()?, b.parse().ok()?))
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
    let versions = match doc.versions {
        None => None,
        Some(v) => {
            let series_ok = |x: &SeriesDoc| {
                series_name(&x.series).is_some()
                    && is_hex64(&x.ledger_sha256)
                    && x.added.iter().chain(&x.removed).all(|n| is_word(n))
            };
            if !is_library_file(&v.file) || v.series.len() < 2 || !v.series.iter().all(series_ok) {
                return Err(err(file, "versions is not one waybill reads"));
            }
            let mut exported: HashSet<String> = HashSet::new();
            let mut series = Vec::with_capacity(v.series.len());
            for x in v.series {
                let (major, minor) = series_name(&x.series).unwrap_or_default();
                let added: HashSet<String> = x.added.into_iter().collect();
                exported.extend(added.iter().cloned());
                for r in &x.removed {
                    exported.remove(r);
                }
                series.push(Series { major, minor, added, exported: exported.clone() });
            }
            let known = series.iter().flat_map(|x| x.exported.iter().cloned()).collect();
            Some(SeriesTable { file: v.file, series, known })
        }
    };
    Ok(LibrarySymbols { slug: doc.slug, names, sets, versions })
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

    // Spec 1966 T004: `versions` kept as a SeriesTable.

    fn series(name: &str, added: &[&str], removed: &[&str]) -> serde_json::Value {
        json!({"series": name, "tag": format!("waybill-fixture-{name}"), "ledger_sha256": SHA, "added": added, "removed": removed})
    }

    fn with_versions(series: Vec<serde_json::Value>) -> serde_json::Value {
        json!({"slug": "waybill-fixture", "symbols": [set(&["a", "b", "c", "d"], 0.5)],
               "versions": {"file": "libwaybill-fixture", "series": series}})
    }

    #[test]
    fn s1966_versions_are_kept_with_cumulative_exports() {
        let got = decode(with_versions(vec![
            series("1.1", &["a", "b", "old"], &[]),
            series("3.0", &["c"], &["old"]),
            series("3.1", &["d"], &[]),
        ]))
        .unwrap();
        let t = got[0].versions.as_ref().unwrap();
        assert_eq!(t.file, "libwaybill-fixture");
        let names: Vec<String> = t.series.iter().map(Series::name).collect();
        assert_eq!(names, ["1.1", "3.0", "3.1"]);
        fn sorted(h: &HashSet<String>) -> Vec<&str> {
            let mut v: Vec<&str> = h.iter().map(String::as_str).collect();
            v.sort_unstable();
            v
        }
        assert_eq!(sorted(&t.series[0].exported), ["a", "b", "old"]);
        assert_eq!(sorted(&t.series[1].exported), ["a", "b", "c"], "3.0 removed `old`");
        assert_eq!(sorted(&t.series[2].exported), ["a", "b", "c", "d"]);
        assert_eq!(sorted(&t.series[1].added), ["c"]);
        assert_eq!(sorted(&t.known), ["a", "b", "c", "d", "old"]);
        assert_eq!((t.series[2].major, t.series[2].minor), (3, 1));
    }

    #[test]
    fn s1966_versions_with_one_series_or_a_bad_name_are_refused() {
        let e = decode(with_versions(vec![series("1.1", &["a"], &[])])).unwrap_err();
        assert!(e.problem.contains("versions"), "{}", e.problem);
        assert!(e.file.contains("waybill-fixture"), "the refusal names the library's file: {}", e.file);
        assert!(decode(with_versions(vec![series("1.1", &["a"], &[]), series("3", &["b"], &[])])).is_err());
        assert!(decode(with_versions(vec![series("1.1", &["a"], &[]), series("3.x", &["b"], &[])])).is_err());
    }

    /// Spec 1966 T014: the rule, both halves, and the bounds.
    fn table() -> SeriesTable {
        decode(with_versions(vec![
            series("1.1", &["a", "b", "old"], &[]),
            series("3.0", &["c"], &["old"]),
            series("3.1", &["d"], &[]),
        ]))
        .unwrap()
        .remove(0)
        .versions
        .unwrap()
    }

    fn set_of<'a>(xs: &[&'a str]) -> HashSet<&'a str> {
        xs.iter().copied().collect()
    }

    #[test]
    fn s1966_each_series_is_placed_alone() {
        let t = table();
        assert_eq!(t.consistent(&set_of(&["a", "b", "old"])), [0]);
        assert_eq!(t.consistent(&set_of(&["a", "b", "c"])), [1]);
        assert_eq!(t.consistent(&set_of(&["a", "b", "c", "d"])), [2]);
    }

    #[test]
    fn s1966_the_lacks_half_excludes_a_series() {
        // `old` is known and 3.0 lacks it, so 3.0 and 3.1 are excluded.
        assert_eq!(table().consistent(&set_of(&["a", "c", "old"])), Vec::<usize>::new());
        // A symbol no series knows does not exclude anything.
        assert_eq!(table().consistent(&set_of(&["a", "b", "c", "unknown"])), [1]);
    }

    #[test]
    fn s1966_the_added_half_excludes_a_series() {
        // Only 1.1's symbols, minus `old`: consistent with 1.1 alone (3.0 and
        // 3.1 added nothing it defines).
        assert_eq!(table().consistent(&set_of(&["a"])), [0]);
    }

    #[test]
    fn s1966_bounds_first_open_below_last_open_above() {
        let t = table();
        assert_eq!(t.range(&set_of(&["a", "b", "old"])).unwrap().range, "vers:generic/<3.0.0");
        assert_eq!(t.range(&set_of(&["a", "b", "c"])).unwrap().range, "vers:generic/>=3.0.0|<3.1.0");
        assert_eq!(t.range(&set_of(&["a", "b", "c", "d"])).unwrap().range, "vers:generic/>=3.1.0");
    }

    #[test]
    fn s1966_no_range_when_none_consistent_or_unbounded() {
        let t = table();
        assert_eq!(t.range(&set_of(&["old", "c"])), None, "none consistent");
        // A span from the first series to the last states nothing. One file
        // cannot reach it (a later series' added symbol is one an earlier
        // series lacks); a merge of two files' ranges can.
        assert_eq!(t.bounds(0, 2), None);
        assert_eq!(t.bounds(0, 1).as_deref(), Some("vers:generic/<3.1.0"));
        assert_eq!(t.bounds(1, 2).as_deref(), Some("vers:generic/>=3.0.0"));
        assert_eq!(t.bounds(1, 1).as_deref(), Some("vers:generic/>=3.0.0|<3.1.0"));
    }

    #[test]
    fn s1966_the_span_of_two_ranges() {
        let r = |range: &str, ev: &str| VersionRange { range: range.into(), evidence: ev.into() };
        let a = r("vers:generic/>=3.5.0|<3.6.0", "series 3.5: x");
        let b = r("vers:generic/>=3.6.0|<4.0.0", "series 3.6: y");
        let s = a.span(&b).unwrap();
        assert_eq!(s.range, "vers:generic/>=3.5.0|<4.0.0");
        assert_eq!(s.evidence, "series 3.5: x; series 3.6: y");
        assert_eq!(a.span(&a).unwrap(), a, "a range spans itself, evidence de-duplicated");
        assert_eq!(a.span(&r("vers:generic/<3.0.0", "series 1.1: z")).unwrap().range, "vers:generic/<3.6.0", "open below if either is");
        assert_eq!(r("vers:generic/<3.0.0", "p").span(&r("vers:generic/>=4.1.0", "q")), None, "both open: states nothing");
        assert_eq!(a.span(&r("not a range", "q")), None);
    }

    #[test]
    fn s1966_the_evidence_states_what_placed_the_file() {
        let r = table().range(&set_of(&["a", "b", "c"])).unwrap();
        assert_eq!(r.evidence, "series 3.0: defines 1 of the 1 symbols it added, and none of the 2 known symbols it lacks");
        assert_eq!(serde_json::to_string(&r).unwrap(), format!(r#"{{"evidence":"{}","range":"vers:generic/>=3.0.0|<3.1.0"}}"#, r.evidence));
    }

    #[test]
    fn s1966_a_file_without_versions_has_none() {
        let got = decode(json!({"slug": "waybill-fixture", "symbols": [set(&["a", "b"], 0.5)]})).unwrap();
        assert!(got[0].versions.is_none());
    }
}
