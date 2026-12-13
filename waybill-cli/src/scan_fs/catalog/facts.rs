//! Document-scope facts: what a cataloger states about the whole scan
//! (spec 1690, #1834).
//!
//! Contract: `specs/1690-catalog-document-facts/contracts/facts.md`.
//!
//! A fact is declared once, as a `static` [`FactDecl`] in the module that
//! owns its value's type, and listed in [`DECLARED_FACTS`]. The
//! declaration's type parameter ties the identifier to the value type, so
//! a consumer reads a fact as the type it was written with.
//!
//! A fact travels from its cataloger to `read_all`'s result. Spec 1722
//! (#1834): a fact that reaches a document is also declared as a
//! [`DocumentFact`], with its rows and its rule for archive members, and
//! travels from `read_all` to the emitters in one [`DocumentFacts`] set.
//! Contract: `specs/1722-document-facts-to-emitters/contracts/document-facts.md`.

use std::any::Any;
use std::collections::BTreeMap;
use std::sync::Arc;

/// The declaration of one fact.
pub(crate) struct FactDecl<T> {
    /// Unique among declarations; listed in [`DECLARED_FACTS`].
    pub(crate) id: &'static str,
    /// How several values of this fact become one.
    pub(crate) rule: Rule<T>,
    /// The value's serialised form, for a per-cataloger document (#1485).
    /// `None` declares an internal fact (spec 1693): working state another
    /// cataloger or a later phase reads. It is never serialised, and one
    /// nobody takes is dropped, so it cannot reach a document.
    pub(crate) to_json: Option<fn(&T) -> serde_json::Value>,
}

/// How values of one fact, from several catalogers, become one.
pub(crate) enum Rule<T> {
    /// The first in dispatch order. What the archive merge calls
    /// "parent only".
    KeepFirst,
    /// Fold in dispatch order (for example, add counts).
    #[allow(dead_code)] // no built-in fact combines yet; tests do
    Combine(fn(T, T) -> T),
    /// No single value: the consumer takes every one
    /// ([`super::dispatch::CatalogOutputs::take_fact`]).
    KeepAll,
}

/// Every declared fact's identifier. An output carrying any other is
/// discarded whole, as a failed cataloger's is.
pub(crate) const DECLARED_FACTS: &[&str] =
    &[
    "binary-archives",
    "binary-embedded-findings",
    "binary-owned",
    "binary-test-inputs",
    "brew-licence-counts",
    "cargo-divergences",
    "cmake-declared-downloads",
    "cmake-fetch-coverage",
    "file-tier-walker-stats",
    "git-submodule-coverage",
    "git-submodule-dirs",
    "therock-submodule-paths",
    "go-binary-main-modules",
    "golang-scan-signals",
    "gradle-scan-summary",
    "haskell-parse-summary",
    "helm-extraction-mode",
    "installed-lib-records",
    "licence-files",
    "maven-scan-target-coord",
    "nix-closure-read",
    "opkg-scan-ambiguity",
    "pants-go-build-files",
    "pants-resolve-part",
    "pip-record-owners",
];

/// One fact inside a cataloger's output.
pub(crate) struct Fact {
    pub(crate) id: &'static str,
    pub(crate) value: Box<dyn Any + Send + Sync>,
    /// `None` for an internal fact.
    pub(crate) json: Option<serde_json::Value>,
}

impl Fact {
    pub(crate) fn new<T: Send + Sync + 'static>(decl: &'static FactDecl<T>, value: T) -> Self {
        let json = decl.to_json.map(|to_json| to_json(&value));
        Self { id: decl.id, value: Box::new(value), json }
    }
}

// ---------------------------------------------------------------------
// Spec 1722: document facts, carried from `read_all` to the emitters
// ---------------------------------------------------------------------

/// One document-scope row: a property in CycloneDX, an annotation in SPDX
/// 2.3 and 3.
#[cfg_attr(not(test), allow(dead_code))] // used from spec 1722's T006 on
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Row {
    pub(crate) key: &'static str,
    /// SPDX writes it as it is; CycloneDX as [`Row::cdx_value`].
    pub(crate) value: serde_json::Value,
}

#[cfg_attr(not(test), allow(dead_code))] // used from spec 1722's T006 on
impl Row {
    pub(crate) fn new(key: &'static str, value: serde_json::Value) -> Self {
        Self { key, value }
    }

    /// CycloneDX's property value: a string as itself, anything else in
    /// compact form (research R2: the Pants row is an object in SPDX and its
    /// compact string in CycloneDX).
    pub(crate) fn cdx_value(&self) -> String {
        match &self.value {
            serde_json::Value::String(s) => s.clone(),
            other => other.to_string(),
        }
    }

    /// Appends rows as CycloneDX properties, in order.
    pub(crate) fn push_cdx(properties: &mut Vec<serde_json::Value>, rows: Vec<Row>) {
        for row in rows {
            properties.push(serde_json::json!({ "name": row.key, "value": row.cdx_value() }));
        }
    }
}

/// How the parent scan's value and an archive member's combine (spec 1683's
/// merge, declared per fact).
#[cfg_attr(not(test), allow(dead_code))] // used from spec 1722's T006 on
pub(crate) enum Across<T> {
    /// The member's value is dropped, and counted in `summaries_not_merged`.
    ParentOnly,
    /// Added; `None` keeps the parent's value and counts the member's.
    Sum(fn(&T, &T) -> Option<T>),
    /// Combined; nothing is counted.
    Union(fn(&T, &T) -> T),
}

/// How a value reaches documents (spec 1722). Declared beside the value's
/// type; where a channel [`FactDecl`] exists, with the same id.
#[cfg_attr(not(test), allow(dead_code))] // used from spec 1722's T006 on
pub(crate) struct DocumentFact<T> {
    pub(crate) id: &'static str,
    /// The rows, in the order every format writes them. Empty for a fact
    /// with no row of its own.
    pub(crate) rows: fn(&T) -> Vec<Row>,
    pub(crate) across: Across<T>,
}

#[cfg_attr(not(test), allow(dead_code))] // used from spec 1722's T006 on
type Value = Arc<dyn Any + Send + Sync>;

/// A declaration with its type erased, so the set can combine values it
/// holds as `Any`.
#[cfg_attr(not(test), allow(dead_code))] // used from spec 1722's T006 on
trait Erased: Send + Sync {
    /// The parent's new value, if it changes, and how many member values
    /// were not merged.
    fn combine(&self, parent: Option<&Value>, member: &Value) -> (Option<Value>, usize);
}

impl<T: Send + Sync + 'static> Erased for DocumentFact<T> {
    fn combine(&self, parent: Option<&Value>, member: &Value) -> (Option<Value>, usize) {
        fn typed<T: 'static>(v: &Value) -> Option<&T> {
            v.downcast_ref::<T>()
        }
        match (&self.across, parent) {
            (Across::ParentOnly, _) => (None, 1),
            (_, None) => (Some(Arc::clone(member)), 0),
            (Across::Sum(sum), Some(p)) => match (typed::<T>(p), typed::<T>(member)) {
                (Some(a), Some(b)) => match sum(a, b) {
                    Some(v) => (Some(Arc::new(v)), 0),
                    None => (None, 1),
                },
                _ => (None, 1),
            },
            (Across::Union(union), Some(p)) => match (typed::<T>(p), typed::<T>(member)) {
                (Some(a), Some(b)) => (Some(Arc::new(union(a, b))), 0),
                _ => (None, 1),
            },
        }
    }
}

#[cfg_attr(not(test), allow(dead_code))] // used from spec 1722's T006 on
#[derive(Clone)]
struct Entry {
    value: Value,
    decl: &'static dyn Erased,
}

/// The scan's document facts (spec 1722), carried from `read_all` to the
/// emitters in place of a field per fact. Cloning shares the values.
#[cfg_attr(not(test), allow(dead_code))] // used from spec 1722's T006 on
#[derive(Clone, Default)]
pub(crate) struct DocumentFacts {
    entries: BTreeMap<&'static str, Entry>,
}

/// An empty set, for a borrower with nothing to carry (`sbom generate`, the
/// emitters' test helpers).
#[cfg_attr(not(test), allow(dead_code))] // used from spec 1722's T006 on
pub(crate) static NO_DOCUMENT_FACTS: DocumentFacts = DocumentFacts { entries: BTreeMap::new() };

impl std::fmt::Debug for DocumentFacts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_set().entries(self.entries.keys()).finish()
    }
}

#[cfg_attr(not(test), allow(dead_code))] // used from spec 1722's T006 on
impl DocumentFacts {
    /// Adds the fact, or replaces it.
    pub(crate) fn insert<T: Send + Sync + 'static>(&mut self, decl: &'static DocumentFact<T>, value: T) {
        self.entries.insert(decl.id, Entry { value: Arc::new(value), decl });
    }

    pub(crate) fn get<T: 'static>(&self, decl: &DocumentFact<T>) -> Option<&T> {
        self.entries.get(decl.id)?.value.downcast_ref::<T>()
    }

    /// `None` when absent, and once the set has been cloned: passes edit
    /// before emission shares it.
    pub(crate) fn get_mut<T: 'static>(&mut self, decl: &DocumentFact<T>) -> Option<&mut T> {
        Arc::get_mut(&mut self.entries.get_mut(decl.id)?.value)?.downcast_mut::<T>()
    }

    /// The fact's rows; none when it is absent.
    pub(crate) fn rows<T: 'static>(&self, decl: &DocumentFact<T>) -> Vec<Row> {
        self.get(decl).map(decl.rows).unwrap_or_default()
    }

    /// Combines an archive member's facts into this set by each fact's
    /// [`Across`] rule. Returns how many member values were not merged.
    pub(crate) fn merge_member(&mut self, member: DocumentFacts) -> usize {
        let mut not_merged = 0;
        for (id, entry) in member.entries {
            let (value, counted) = entry.decl.combine(self.entries.get(id).map(|e| &e.value), &entry.value);
            not_merged += counted;
            if let Some(value) = value {
                self.entries.insert(id, Entry { value, decl: entry.decl });
            }
        }
        not_merged
    }
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;

    // ---- Spec 1722 (T004): the document fact set ----

    fn count_rows(v: &u64) -> Vec<Row> {
        vec![Row::new("waybill-fixture:count", serde_json::json!(v.to_string()))]
    }
    fn object_rows(v: &u64) -> Vec<Row> {
        vec![Row::new("waybill-fixture:object", serde_json::json!({ "n": v }))]
    }
    fn sum_below_ten(a: &u64, b: &u64) -> Option<u64> {
        (a + b < 10).then_some(a + b)
    }
    fn larger(a: &u64, b: &u64) -> u64 {
        *a.max(b)
    }
    static PARENT_ONLY: DocumentFact<u64> =
        DocumentFact { id: "waybill-fixture-parent-only", rows: count_rows, across: Across::ParentOnly };
    static SUMMED: DocumentFact<u64> =
        DocumentFact { id: "waybill-fixture-summed", rows: count_rows, across: Across::Sum(sum_below_ten) };
    static UNIONED: DocumentFact<u64> =
        DocumentFact { id: "waybill-fixture-unioned", rows: object_rows, across: Across::Union(larger) };

    #[test]
    fn s1722_a_fact_is_read_and_edited_by_its_declaration() {
        let mut facts = DocumentFacts::default();
        assert_eq!(facts.get(&SUMMED), None);
        assert!(facts.rows(&SUMMED).is_empty(), "an absent fact has no rows");
        facts.insert(&SUMMED, 3);
        assert_eq!(facts.get(&SUMMED), Some(&3));
        *facts.get_mut(&SUMMED).unwrap() += 1;
        assert_eq!(facts.rows(&SUMMED), [Row::new("waybill-fixture:count", serde_json::json!("4"))]);
        // Once the set is shared (cloned for emission), no edit.
        let shared = facts.clone();
        assert_eq!(facts.get_mut(&SUMMED), None);
        assert_eq!(shared.get(&SUMMED), Some(&4));
    }

    #[test]
    fn s1722_an_archive_member_combines_by_each_facts_rule() {
        let member = || {
            let mut m = DocumentFacts::default();
            m.insert(&PARENT_ONLY, 7);
            m.insert(&SUMMED, 2);
            m.insert(&UNIONED, 5);
            m
        };
        // The parent lacks all three: Sum and Union take the member's;
        // ParentOnly drops it and counts it.
        let mut parent = DocumentFacts::default();
        assert_eq!(parent.merge_member(member()), 1);
        assert_eq!((parent.get(&PARENT_ONLY), parent.get(&SUMMED), parent.get(&UNIONED)), (None, Some(&2), Some(&5)));
        // The parent has all three: kept, summed, unioned; one count.
        let mut parent = DocumentFacts::default();
        parent.insert(&PARENT_ONLY, 1);
        parent.insert(&SUMMED, 3);
        parent.insert(&UNIONED, 9);
        assert_eq!(parent.merge_member(member()), 1);
        assert_eq!((parent.get(&PARENT_ONLY), parent.get(&SUMMED), parent.get(&UNIONED)), (Some(&1), Some(&5), Some(&9)));
        // A sum that cannot combine keeps the parent's value and counts it.
        let mut parent = DocumentFacts::default();
        parent.insert(&SUMMED, 9);
        let mut m = DocumentFacts::default();
        m.insert(&SUMMED, 2);
        assert_eq!(parent.merge_member(m), 1);
        assert_eq!(parent.get(&SUMMED), Some(&9));
        // A member with nothing counts nothing.
        assert_eq!(parent.merge_member(DocumentFacts::default()), 0);
    }

    /// Research R2: SPDX writes a row's value as it is; CycloneDX writes a
    /// string as itself and anything else compactly.
    #[test]
    fn s1722_cyclonedx_writes_a_string_as_itself_and_an_object_compactly() {
        assert_eq!(Row::new("k", serde_json::json!("a b")).cdx_value(), "a b");
        assert_eq!(Row::new("k", serde_json::json!({ "n": 1, "m": [2] })).cdx_value(), r#"{"m":[2],"n":1}"#);
    }

    #[test]
    fn declared_facts_are_unique() {
        let mut ids = DECLARED_FACTS.to_vec();
        ids.sort_unstable();
        let before = ids.len();
        ids.dedup();
        assert_eq!(before, ids.len(), "a fact identifier is declared twice");
    }

    /// FR-006: every built-in declaration is listed, so an output carrying
    /// one is never discarded as undeclared. FR-008: each serialises.
    #[test]
    fn every_builtin_declaration_is_listed_and_serialises() {
        use crate::scan_fs::package_db::{
            cargo, cmake, cmake_download, git_submodule, go_binary, golang, gradle, haskell, helm, installed_lib, maven,
            opkg,
            pants, pants_go, pip,
        };
        let haskell_json = (haskell::PARSE_SUMMARY.to_json.unwrap())(&haskell::HaskellParseSummary {
            skipped_entries: 2,
            ..Default::default()
        });
        assert_eq!(haskell_json["skipped_entries"], 2);
        let part_json = (pants::RESOLVE_PART.to_json.unwrap())(&pants::ResolveSummaryPart {
            namespace: crate::scan_fs::package_db::pants_resolve::LanguageNamespace::Jvm,
            declared: vec!["waybill-fixture".to_string()],
            discovered: Vec::new(),
            weak_classification: 0,
            unanchored_lockfiles: 0,
        });
        assert_eq!(part_json["namespace"], "jvm");
        let gradle_json = (gradle::SCAN_SUMMARY.to_json.unwrap())(&gradle::ladder::GradleScanSummary::empty());
        assert!(gradle_json.is_object() && gradle_json.get("aggregate_tier").is_some());

        let divergences_json = (cargo::DIVERGENCES.to_json.unwrap())(&Vec::new());
        assert!(divergences_json.is_array());

        // Spec 1693: the coverage counts serialise as row C222 does.
        let coverage_json = (git_submodule::COVERAGE.to_json.unwrap())(&git_submodule::SubmoduleCoverage::default());
        assert_eq!(coverage_json["pinned"], 0);
        // Internal facts have no serialised form: absolute paths and
        // working state must not be one missed `take` from a document.
        assert!(git_submodule::DIRS.to_json.is_none());
        assert!(installed_lib::RECORDS.to_json.is_none());
        assert!(cmake::FETCHES.to_json.is_none());
        assert!(pants_go::BUILD_FILES.to_json.is_none());
        assert!(golang::SIGNALS.to_json.is_none());
        assert!(opkg::SCAN_AMBIGUITY.to_json.is_none());
        assert!(pip::RECORD_OWNERS.to_json.is_none());
        assert!(go_binary::MAIN_MODULES.to_json.is_none());
        assert!(maven::SCAN_TARGET_COORD.to_json.is_none());
        assert!(helm::EXTRACTION_MODE.to_json.is_none());
        // Spec 1699: the binary tier's four facts are working state for
        // the steps after it.
        use crate::scan_fs::binary;
        assert!(binary::OWNED.to_json.is_none());
        assert!(binary::ARCHIVES.to_json.is_none());
        assert!(binary::EMBEDDED_FINDINGS.to_json.is_none());
        assert!(binary::TEST_INPUTS.to_json.is_none());
        // Spec 1700: the file tier's counters reach the document through
        // their own field, never this channel.
        assert!(crate::scan_fs::file_tier::WALKER_STATS.to_json.is_none());
        // Spec 1701: the closure read is working state for the scan command.
        assert!(crate::scan_fs::package_db::nix::closure::READ.to_json.is_none());
        // Spec 1705: the submodule paths the binary scan matches.
        assert!(crate::scan_fs::package_db::therock::SUBMODULE_PATHS.to_json.is_none());
        let downloads_json = (cmake_download::DECLARED_DOWNLOADS.to_json.unwrap())(&r#"{"read":1}"#.to_string());
        assert_eq!(downloads_json["read"], 1);

        let ids = [
            haskell::PARSE_SUMMARY.id,
            pants::RESOLVE_PART.id,
            gradle::SCAN_SUMMARY.id,
            cargo::DIVERGENCES.id,
            git_submodule::COVERAGE.id,
            git_submodule::DIRS.id,
            installed_lib::RECORDS.id,
            cmake::FETCHES.id,
            cmake_download::DECLARED_DOWNLOADS.id,
            pants_go::BUILD_FILES.id,
            golang::SIGNALS.id,
            opkg::SCAN_AMBIGUITY.id,
            pip::RECORD_OWNERS.id,
            go_binary::MAIN_MODULES.id,
            maven::SCAN_TARGET_COORD.id,
            helm::EXTRACTION_MODE.id,
            binary::OWNED.id,
            binary::ARCHIVES.id,
            binary::EMBEDDED_FINDINGS.id,
            binary::TEST_INPUTS.id,
            crate::scan_fs::file_tier::WALKER_STATS.id,
            crate::scan_fs::package_db::nix::closure::READ.id,
            crate::scan_fs::package_db::therock::SUBMODULE_PATHS.id,
            crate::scan_fs::package_db::licence_files::FILES.id,
            crate::scan_fs::package_db::brew::LICENCE_COUNTS.id,
        ];
        for id in ids {
            assert!(DECLARED_FACTS.contains(&id), "{id} is not in DECLARED_FACTS");
        }
        assert_eq!(DECLARED_FACTS.len(), ids.len(), "a declared fact has no declaration checked here");
    }
}
