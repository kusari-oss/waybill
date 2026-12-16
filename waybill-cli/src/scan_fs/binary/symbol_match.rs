//! Spec 1965 (#1999, slice 2): one matcher for every library's symbol sets,
//! all of them data in the identity corpus (`identity::symbols`). It
//! replaces the built-in table (milestone 096/099), the bundled table
//! (spec 1685) and the version-2 corpus (milestone 110).
//!
//! A file is a candidate for a library when it defines at least `min_share`
//! of one of the library's sets (research R4). Sets of different libraries
//! share no symbol (the catalog refuses it), so a file reaching two
//! libraries' sets contains both, and each is identified (Decision 7).

use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use waybill_common::types::purl::encode_purl_segment;

use super::identity::IdentityCatalog;

/// Spec 1966 (#1999 slice 3): the internal annotation stating what a file's
/// symbols concluded and on what evidence. No emitter writes it as such; the
/// CycloneDX builder writes it natively, as the `binary-analysis` identity
/// method's value (contract `output.md`).
pub(crate) const SYMBOL_EVIDENCE_KEY: &str = "waybill:symbol-evidence";

/// Spec 1966 (C335): a versionless symbol identification's version range,
/// from the identity corpus's `versions` (`identity::symbols::VersionRange`).
pub(crate) const VERSION_RANGE_KEY: &str = "waybill:version-range";

/// The value of [`SYMBOL_EVIDENCE_KEY`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SymbolEvidence {
    /// The library's slug.
    pub(crate) library: String,
    /// The reached set's library file (`libcrypto`).
    pub(crate) file: String,
    pub(crate) matched: usize,
    pub(crate) total: usize,
}

impl SymbolEvidence {
    /// The identity method's value: `defines M of the T symbols in the
    /// <file> set of pkg:generic/<library>`.
    pub(crate) fn text(&self) -> String {
        format!(
            "defines {} of the {} symbols in the {} set of pkg:generic/{}",
            self.matched,
            self.total,
            self.file,
            encode_purl_segment(&self.library)
        )
    }
}

/// One library a file's symbols identify.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SymbolMatch {
    /// The library's slug.
    pub(crate) library: String,
    /// Of the reached set with the highest share: how many of its symbols
    /// the file defines, and how many it has (C283).
    pub(crate) matched_count: usize,
    pub(crate) total_count: usize,
    /// Spec 1966: that set's library file.
    pub(crate) file: String,
    /// `pkg:generic/<slug>`.
    pub(crate) target_purl: String,
    /// The local source the set came from (C333); `None` for the corpus.
    pub(crate) origin: Option<String>,
    /// Spec 1966: the range the library's series place the file in, when it
    /// has series for a set the file reached.
    pub(crate) version_range: Option<super::identity::symbols::VersionRange>,
    /// The library has series for a reached set, and they placed the file
    /// nowhere a range could state (counted `ranges_declined`).
    pub(crate) range_declined: bool,
}

impl SymbolMatch {
    /// The internal annotation's value (spec 1966).
    pub(crate) fn evidence(&self) -> serde_json::Value {
        serde_json::to_value(SymbolEvidence {
            library: self.library.clone(),
            file: self.file.clone(),
            matched: self.matched_count,
            total: self.total_count,
        })
        .unwrap_or(serde_json::Value::Null)
    }
}

/// The libraries `defined` (the file's own definitions: `symbol_names`
/// together with `symtab_defined`) identifies, in slug order.
pub(crate) fn match_symbols(names: &[String], symtab: &[String], catalog: &IdentityCatalog) -> Vec<SymbolMatch> {
    if names.is_empty() && symtab.is_empty() {
        return Vec::new();
    }
    let defined: HashSet<&str> = names.iter().chain(symtab).map(String::as_str).collect();
    let mut out = Vec::new();
    for lib in catalog.symbol_libraries() {
        // The reached set with the highest share; a tie keeps the first.
        let mut best: Option<(usize, usize, &str)> = None;
        let mut reached: Vec<&str> = Vec::new();
        for set in &lib.sets {
            let count = set.defined.iter().filter(|s| defined.contains(s.as_str())).count();
            if !set.reaches(count) {
                continue;
            }
            reached.push(set.file.as_str());
            let total = set.defined.len();
            let better = best.is_none_or(|(m, t, _)| count * t > m * total);
            if better {
                best = Some((count, total, set.file.as_str()));
            }
        }
        if let Some((matched_count, total_count, file)) = best {
            // Spec 1966: series for a set the file reached place it.
            let (version_range, range_declined) =
                match lib.versions.as_ref().filter(|v| reached.contains(&v.file.as_str())) {
                    Some(t) => {
                        let r = t.range(&defined);
                        let declined = r.is_none();
                        (r, declined)
                    }
                    None => (None, false),
                };
            out.push(SymbolMatch {
                library: lib.slug.clone(),
                matched_count,
                total_count,
                file: file.to_string(),
                target_purl: format!("pkg:generic/{}", encode_purl_segment(&lib.slug)),
                origin: lib.origin.clone(),
                version_range,
                range_declined,
            });
        }
    }
    out
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;
    use crate::scan_fs::binary::identity::{symbols, IdentityCatalog, Layer};
    use std::collections::BTreeMap;

    /// A library's sets: `(defined, min_share)` each.
    type Sets<'a> = &'a [(&'a [&'a str], f64)];

    /// A catalog from `(slug, sets)`.
    fn catalog(libs: &[(&str, Sets<'_>)]) -> IdentityCatalog {
        let mut files = BTreeMap::new();
        let entries: Vec<serde_json::Value> =
            libs.iter().map(|(slug, _)| serde_json::json!({"slug": slug, "path": format!("{slug}.json")})).collect();
        files.insert("index.json".to_string(), serde_json::to_vec(&serde_json::json!({"version": 1, "entries": entries})).unwrap());
        for (slug, sets) in libs {
            let sets: Vec<serde_json::Value> = sets
                .iter()
                .enumerate()
                .map(|(i, (defined, min_share))| {
                    serde_json::json!({"file": format!("libset{i}"), "defined": defined, "min_share": min_share, "builds": [],
                        "curated": {"record": "r", "waybill_file": "f.rs", "waybill_file_sha256": "0".repeat(64), "required": 1}})
                })
                .collect();
            files.insert(format!("{slug}.json"), serde_json::to_vec(&serde_json::json!({"slug": slug, "symbols": sets})).unwrap());
        }
        let layer = Layer {
            source: "corpus".into(),
            shown: "corpus".into(),
            entries: Vec::new(),
            skipped: Vec::new(),
            symbols: symbols::decode_symbols(&files).unwrap(),
            cpes: Vec::new(),
        };
        IdentityCatalog::build(vec![layer]).unwrap()
    }

    fn v(xs: &[&str]) -> Vec<String> {
        xs.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn two_libraries_on_one_file_are_both_identified() {
        let c = catalog(&[("waybill-fixture-a", &[(&["a1", "a2"], 1.0)]), ("waybill-fixture-b", &[(&["b1", "b2"], 0.5)])]);
        let got = match_symbols(&v(&["a1", "a2", "b2", "other"]), &[], &c);
        assert_eq!(got.iter().map(|m| m.library.as_str()).collect::<Vec<_>>(), ["waybill-fixture-a", "waybill-fixture-b"]);
        assert_eq!((got[1].matched_count, got[1].total_count), (1, 2));
        assert_eq!(got[0].target_purl, "pkg:generic/waybill-fixture-a");
    }

    #[test]
    fn the_threshold_is_exact() {
        let c = catalog(&[("waybill-fixture-a", &[(&["a0", "a1", "a2", "a3", "a4", "a5", "a6", "a7", "a8", "a9"], 0.8)])]);
        let ten: Vec<String> = (0..10).map(|i| format!("a{i}")).collect();
        assert_eq!(match_symbols(&ten[..8], &[], &c).len(), 1, "8 of 10 at 0.8");
        assert!(match_symbols(&ten[..7], &[], &c).is_empty(), "7 of 10 at 0.8");
    }

    #[test]
    fn symtab_definitions_count() {
        let c = catalog(&[("waybill-fixture-a", &[(&["a1", "a2"], 1.0)])]);
        assert!(match_symbols(&v(&["a1"]), &[], &c).is_empty());
        assert_eq!(match_symbols(&v(&["a1"]), &v(&["a2"]), &c).len(), 1);
    }

    #[test]
    fn the_best_set_is_reported_and_a_tie_keeps_the_first() {
        let c = catalog(&[("waybill-fixture-a", &[(&["a1", "a2", "a3", "a4"], 0.5), (&["a5", "a6"], 0.5)])]);
        let got = match_symbols(&v(&["a1", "a2", "a5", "a6"]), &[], &c);
        assert_eq!((got[0].matched_count, got[0].total_count), (2, 2), "2 of 2 beats 2 of 4");
        let tie = match_symbols(&v(&["a1", "a2", "a5"]), &[], &c);
        assert_eq!((tie[0].matched_count, tie[0].total_count), (2, 4), "2 of 4 and 1 of 2 tie; the first set is kept");
    }

    /// Spec 1966: the match names its set's file, and the evidence text has
    /// the contract's form.
    #[test]
    fn s1966_the_match_names_its_set_and_states_the_evidence() {
        let c = catalog(&[("waybill-fixture-a", &[(&["a1", "a2"], 1.0)])]);
        let m = &match_symbols(&v(&["a1", "a2"]), &[], &c)[0];
        assert_eq!(m.file, "libset0");
        let e: SymbolEvidence = serde_json::from_value(m.evidence()).unwrap();
        assert_eq!(e.text(), "defines 2 of the 2 symbols in the libset0 set of pkg:generic/waybill-fixture-a");
    }

    #[test]
    fn nothing_defined_matches_nothing() {
        let c = catalog(&[("waybill-fixture-a", &[(&["a1"], 1.0)])]);
        assert!(match_symbols(&[], &[], &c).is_empty());
    }
}
