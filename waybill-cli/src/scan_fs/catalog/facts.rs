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
use std::path::{Path, PathBuf};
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
    "cargo-build-configurations",
    "cargo-divergences",
    "cmake-declared-downloads",
    "cmake-fetch-coverage",
    "file-tier-walker-stats",
    "git-submodule-coverage",
    "git-submodule-dirs",
    "git-submodule-tracked",
    "therock-submodule-paths",
    "go-binary-linked-crypto",
    "go-crypto-coverage",
    "go-binary-main-modules",
    "golang-scan-signals",
    "gradle-scan-summary",
    "haskell-parse-summary",
    "helm-extraction-mode",
    "installed-lib-records",
    "licence-files",
    "licence-files-root",
    "rejected-templates",
    "unnamed-declarations",
    "maven-root-module-dirs",
    "maven-scan-target-coord",
    "nix-closure-read",
    "npm-project-manifests",
    "opkg-scan-ambiguity",
    "pants-go-build-files",
    "pants-resolve-part",
    "passed-over-found",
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
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Row {
    pub(crate) key: &'static str,
    /// SPDX writes it as it is; CycloneDX as [`Row::cdx_value`].
    pub(crate) value: serde_json::Value,
}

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
pub(crate) enum Across<T> {
    /// The member's value is dropped, and counted in `summaries_not_merged`.
    ParentOnly,
    /// Added; `None` keeps the parent's value and counts the member's.
    Sum(fn(&T, &T) -> Option<T>),
    /// Combined; nothing is counted.
    Union(fn(&T, &T) -> T),
    /// The member's value is dropped, and not counted (spec 1723: the
    /// os-release fields, which a scan reads at its root only).
    Drop,
}

/// How a value reaches documents (spec 1722). Declared beside the value's
/// type; where a channel [`FactDecl`] exists, with the same id.
pub(crate) struct DocumentFact<T> {
    pub(crate) id: &'static str,
    /// Every key [`DocumentFact::rows`] can produce (spec 1723), each with
    /// a catalog row of document scope. Empty for a fact with no row.
    pub(crate) keys: &'static [&'static str],
    /// The rows, in the order every format writes them. Empty for a fact
    /// with no row of its own.
    pub(crate) rows: fn(&T) -> Vec<Row>,
    pub(crate) across: Across<T>,
    /// Moves an archive member's paths under the archive's mount before
    /// [`DocumentFact::across`] applies (spec 1723). For a value holding
    /// paths a member could produce.
    pub(crate) rebase: Option<Rebase<T>>,
}

/// Moves a value's paths with the given mapping (an archive's mount).
pub(crate) type Rebase<T> = fn(&mut T, &dyn Fn(&Path) -> PathBuf);

/// Every document fact the code declares (spec 1723), for the audits: each
/// key has a catalog row of document scope, and a declaration missing from
/// this list fails a test.
#[cfg(test)]
pub(crate) static DECLARED_DOCUMENT_FACTS: &[&dyn Declared] = &[
    &crate::scan_fs::catalog::import::IMPORTED_DOCUMENTS_DOC,
    &crate::scan_fs::catalog::import::IMPORTED_RELATIONSHIPS_DOC,
    &crate::scan_fs::root_writes::SCAN_ROOT_WRITES_DOC,
    &crate::scan_fs::package_db::cargo::configured::CONFIGURATIONS_DOC,
    &crate::scan_fs::repository::REPOSITORY_SUBJECT_DOC,
    &crate::scan_fs::package_db::licence_files::ROOT_LICENCES_DOC,
    &crate::scan_fs::package_db::git_submodule::TRACKED_DOC,
    &crate::supplement::READER_ROOT_ANCHORS_DOC,
    &crate::scan_fs::package_db::cargo::DIVERGENCES_DOC,
    &crate::scan_fs::package_db::cmake_download::DECLARED_DOWNLOADS_DOC,
    &crate::scan_fs::package_db::git_submodule::COVERAGE_DOC,
    &crate::scan_fs::package_db::gradle::SCAN_SUMMARY_DOC,
    &crate::scan_fs::package_db::haskell::PARSE_SUMMARY_DOC,
    &crate::scan_fs::package_db::pants::RESOLVE_SUMMARY_DOC,
    &crate::scan_fs::os_release::MISSING_FIELDS_DOC,
    &crate::scan_fs::package_db::helm::EXTRACTION_MODE_DOC,
    &crate::scan_fs::package_db::opkg::SCAN_AMBIGUITY_DOC,
    &crate::scan_fs::package_db::golang::graph_resolver::TRANSITIVE_COVERAGE_DOC,
    &crate::scan_fs::package_db::golang::legacy::FALLBACK_COUNT_DOC,
    &crate::scan_fs::package_db::golang::warm_cache::CACHE_WARMING_DOC,
    &crate::scan_fs::package_db::golang::gowork::WORKSPACE_MODE_DOC,
    &crate::scan_fs::package_db::golang::legacy::TOOLCHAINS_DOC,
    &crate::scan_fs::package_db::GO_MOD_WHY_DOC,
    &crate::scan_fs::package_db::cmake::fetches::FETCH_COVERAGE_DOC,
    &crate::scan_fs::package_db::cmake::build_tree::BUILD_TREE_COVERAGE_DOC,
    &crate::scan_fs::package_db::cmake::searches::FIND_COVERAGE_DOC,
    &crate::scan_fs::package_db::maven::SCAN_TARGET_COORD_DOC,
    &crate::scan_fs::package_db::maven::ROOT_MODULE_DIRS_DOC,
    &crate::scan_fs::package_db::go_crypto::COVERAGE_DOC,
    &crate::scan_fs::binary::identity::record::CORPUS_DOC,
    &crate::scan_fs::package_db::identity_records::UNNAMED_DECLARATIONS_DOC,
    &crate::scan_fs::package_db::identity_records::TEMPLATE_MANIFESTS_DOC,
    &crate::scan_fs::passed_over::INPUTS_WITHOUT_READER_DOC,
    &crate::scan_fs::passed_over::FOUND_DOC,
];

/// A document fact without its type, for the declared list and its audits.
#[cfg(test)]
pub(crate) trait Declared: Sync {
    fn id(&self) -> &'static str;
    fn keys(&self) -> &'static [&'static str];
}

#[cfg(test)]
impl<T: Sync> Declared for DocumentFact<T> {
    fn id(&self) -> &'static str {
        self.id
    }
    fn keys(&self) -> &'static [&'static str] {
        self.keys
    }
}

type Value = Arc<dyn Any + Send + Sync>;

/// A declaration with its type erased, so the set can combine values it
/// holds as `Any`.
trait Erased: Send + Sync {
    /// The parent's new value, if it changes, and how many member values
    /// were not merged.
    fn combine(&self, parent: Option<&Value>, member: &Value) -> (Option<Value>, usize);
    /// Applies the declaration's `rebase`, if any, to a member's value.
    fn rebase(&self, member: &mut Value, map: &dyn Fn(&Path) -> PathBuf);
}

impl<T: Send + Sync + 'static> Erased for DocumentFact<T> {
    fn combine(&self, parent: Option<&Value>, member: &Value) -> (Option<Value>, usize) {
        fn typed<T: 'static>(v: &Value) -> Option<&T> {
            v.downcast_ref::<T>()
        }
        match (&self.across, parent) {
            (Across::Drop, _) => (None, 0),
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

    fn rebase(&self, member: &mut Value, map: &dyn Fn(&Path) -> PathBuf) {
        let Some(rebase) = self.rebase else { return };
        // A member's set comes straight from its scan, so its values are
        // not shared.
        match Arc::get_mut(member).and_then(|v| v.downcast_mut::<T>()) {
            Some(v) => rebase(v, map),
            None => debug_assert!(false, "{}: a member's value is shared or of another type", self.id),
        }
    }
}

#[derive(Clone)]
struct Entry {
    value: Value,
    decl: &'static dyn Erased,
}

/// The scan's document facts (spec 1722), carried from `read_all` to the
/// emitters in place of a field per fact. Cloning shares the values.
#[derive(Clone, Default)]
pub(crate) struct DocumentFacts {
    entries: BTreeMap<&'static str, Entry>,
}

/// An empty set, for a borrower with nothing to carry (`sbom generate`, the
/// emitters' test helpers).
pub(crate) static NO_DOCUMENT_FACTS: DocumentFacts = DocumentFacts { entries: BTreeMap::new() };

impl std::fmt::Debug for DocumentFacts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_set().entries(self.entries.keys()).finish()
    }
}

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

    /// The fact's rows; none when it is absent. Each row's key is one of
    /// the declaration's keys.
    pub(crate) fn rows<T: 'static>(&self, decl: &DocumentFact<T>) -> Vec<Row> {
        let rows = self.get(decl).map(decl.rows).unwrap_or_default();
        for row in &rows {
            debug_assert!(decl.keys.contains(&row.key), "{}: row key {} is not one of its declared keys", decl.id, row.key);
        }
        rows
    }

    /// The fact's rows with `key`, for an emitter that writes one fact's
    /// rows at more than one position (spec 1723: cache warming).
    pub(crate) fn rows_keyed<T: 'static>(&self, decl: &DocumentFact<T>, key: &str) -> Vec<Row> {
        self.rows(decl).into_iter().filter(|r| r.key == key).collect()
    }

    /// Removes the fact and returns its value. `None` when absent, and once
    /// the set has been cloned, as [`DocumentFacts::get_mut`].
    /// Spec 1977: leaves a fact out of this set, whether or not its value
    /// is shared with a clone (unlike [`DocumentFacts::remove`]).
    pub(crate) fn drop_fact<T: Send + Sync + 'static>(&mut self, decl: &DocumentFact<T>) {
        self.entries.remove(decl.id);
    }

    pub(crate) fn remove<T: Send + Sync + 'static>(&mut self, decl: &DocumentFact<T>) -> Option<T> {
        Arc::get_mut(&mut self.entries.get_mut(decl.id)?.value)?;
        let entry = self.entries.remove(decl.id)?;
        Arc::try_unwrap(entry.value.downcast::<T>().ok()?).ok()
    }

    /// Combines an archive member's facts into this set: each fact's
    /// `rebase` moves its paths with `rebase` (the archive's mount), then its
    /// [`Across`] rule applies. Returns how many member values were not
    /// merged.
    pub(crate) fn merge_member(&mut self, member: DocumentFacts, rebase: &dyn Fn(&Path) -> PathBuf) -> usize {
        let mut not_merged = 0;
        for (id, mut entry) in member.entries {
            entry.decl.rebase(&mut entry.value, rebase);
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
    static PARENT_ONLY: DocumentFact<u64> = DocumentFact {
        id: "waybill-fixture-parent-only",
        keys: &["waybill-fixture:count"],
        rows: count_rows,
        across: Across::ParentOnly,
        rebase: None,
    };
    static SUMMED: DocumentFact<u64> = DocumentFact {
        id: "waybill-fixture-summed",
        keys: &["waybill-fixture:count"],
        rows: count_rows,
        across: Across::Sum(sum_below_ten),
        rebase: None,
    };
    static UNIONED: DocumentFact<u64> = DocumentFact {
        id: "waybill-fixture-unioned",
        keys: &["waybill-fixture:object"],
        rows: object_rows,
        across: Across::Union(larger),
        rebase: None,
    };
    /// No path moves, for facts that hold none.
    fn unmoved(p: &Path) -> PathBuf {
        p.to_path_buf()
    }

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
        assert_eq!(parent.merge_member(member(), &unmoved), 1);
        assert_eq!((parent.get(&PARENT_ONLY), parent.get(&SUMMED), parent.get(&UNIONED)), (None, Some(&2), Some(&5)));
        // The parent has all three: kept, summed, unioned; one count.
        let mut parent = DocumentFacts::default();
        parent.insert(&PARENT_ONLY, 1);
        parent.insert(&SUMMED, 3);
        parent.insert(&UNIONED, 9);
        assert_eq!(parent.merge_member(member(), &unmoved), 1);
        assert_eq!((parent.get(&PARENT_ONLY), parent.get(&SUMMED), parent.get(&UNIONED)), (Some(&1), Some(&5), Some(&9)));
        // A sum that cannot combine keeps the parent's value and counts it.
        let mut parent = DocumentFacts::default();
        parent.insert(&SUMMED, 9);
        let mut m = DocumentFacts::default();
        m.insert(&SUMMED, 2);
        assert_eq!(parent.merge_member(m, &unmoved), 1);
        assert_eq!(parent.get(&SUMMED), Some(&9));
        // A member with nothing counts nothing.
        assert_eq!(parent.merge_member(DocumentFacts::default(), &unmoved), 0);
    }

    // ---- Spec 1723 (T004): Drop, rebase, rows_keyed, remove, keys ----

    fn two_rows(v: &u64) -> Vec<Row> {
        vec![
            Row::new("waybill-fixture:first", serde_json::json!(v.to_string())),
            Row::new("waybill-fixture:second", serde_json::json!((v + 1).to_string())),
        ]
    }
    fn undeclared_row(_: &u64) -> Vec<Row> {
        vec![Row::new("waybill-fixture:undeclared", serde_json::json!("x"))]
    }
    #[allow(clippy::ptr_arg, reason = "Across::Union's signature is fn(&T, &T) -> T")]
    fn union_paths(a: &Vec<PathBuf>, b: &Vec<PathBuf>) -> Vec<PathBuf> {
        let mut all: Vec<PathBuf> = a.iter().chain(b).cloned().collect();
        all.sort();
        all.dedup();
        all
    }
    #[allow(clippy::ptr_arg, reason = "Rebase's signature is fn(&mut T, ..)")]
    fn rebase_paths(v: &mut Vec<PathBuf>, map: &dyn Fn(&Path) -> PathBuf) {
        for p in v.iter_mut() {
            *p = map(p);
        }
    }
    static DROPPED: DocumentFact<u64> = DocumentFact {
        id: "waybill-fixture-dropped",
        keys: &["waybill-fixture:count"],
        rows: count_rows,
        across: Across::Drop,
        rebase: None,
    };
    static TWO_ROWS: DocumentFact<u64> = DocumentFact {
        id: "waybill-fixture-two-rows",
        keys: &["waybill-fixture:first", "waybill-fixture:second"],
        rows: two_rows,
        across: Across::ParentOnly,
        rebase: None,
    };
    static UNDECLARED: DocumentFact<u64> = DocumentFact {
        id: "waybill-fixture-undeclared",
        keys: &["waybill-fixture:declared"],
        rows: undeclared_row,
        across: Across::ParentOnly,
        rebase: None,
    };
    static PATHS: DocumentFact<Vec<PathBuf>> = DocumentFact {
        id: "waybill-fixture-paths",
        keys: &[],
        rows: |_| Vec::new(),
        across: Across::Union(union_paths),
        rebase: Some(rebase_paths),
    };

    fn under_mount(p: &Path) -> PathBuf {
        Path::new("/parent/member.tar!").join(p.strip_prefix("/scratch").unwrap_or(p))
    }

    #[test]
    fn s1723_drop_keeps_the_parent_and_counts_nothing() {
        let member = || {
            let mut m = DocumentFacts::default();
            m.insert(&DROPPED, 7);
            m
        };
        let mut parent = DocumentFacts::default();
        assert_eq!(parent.merge_member(member(), &under_mount), 0);
        assert_eq!(parent.get(&DROPPED), None, "the member's value is not taken");
        parent.insert(&DROPPED, 1);
        assert_eq!(parent.merge_member(member(), &under_mount), 0);
        assert_eq!(parent.get(&DROPPED), Some(&1));
    }

    #[test]
    fn s1723_rebase_moves_a_members_paths_before_its_rule() {
        let member = |paths: &[&str]| {
            let mut m = DocumentFacts::default();
            m.insert(&PATHS, paths.iter().map(PathBuf::from).collect());
            m
        };
        // The parent has none: the member's value is taken, moved.
        let mut parent = DocumentFacts::default();
        assert_eq!(parent.merge_member(member(&["/scratch/goroot"]), &under_mount), 0);
        assert_eq!(parent.get(&PATHS), Some(&vec![PathBuf::from("/parent/member.tar!/goroot")]));
        // The parent has one: the union holds both, the member's moved.
        assert_eq!(parent.merge_member(member(&["/scratch/other"]), &under_mount), 0);
        assert_eq!(
            parent.get(&PATHS),
            Some(&vec![PathBuf::from("/parent/member.tar!/goroot"), PathBuf::from("/parent/member.tar!/other")])
        );
    }

    #[test]
    fn s1723_rows_keyed_selects_one_key() {
        let mut facts = DocumentFacts::default();
        assert!(facts.rows_keyed(&TWO_ROWS, "waybill-fixture:second").is_empty(), "absent: no rows");
        facts.insert(&TWO_ROWS, 3);
        assert_eq!(facts.rows_keyed(&TWO_ROWS, "waybill-fixture:second"), [Row::new("waybill-fixture:second", serde_json::json!("4"))]);
        assert_eq!(facts.rows_keyed(&TWO_ROWS, "waybill-fixture:first"), [Row::new("waybill-fixture:first", serde_json::json!("3"))]);
        assert_eq!(facts.rows(&TWO_ROWS).len(), 2);
    }

    #[test]
    fn s1723_remove_takes_the_value_unless_shared() {
        let mut facts = DocumentFacts::default();
        assert_eq!(facts.remove(&TWO_ROWS), None);
        facts.insert(&TWO_ROWS, 3);
        assert_eq!(facts.remove(&TWO_ROWS), Some(3));
        assert_eq!(facts.get(&TWO_ROWS), None, "removed");
        facts.insert(&TWO_ROWS, 5);
        let shared = facts.clone();
        assert_eq!(facts.remove(&TWO_ROWS), None, "shared: not removed");
        assert_eq!(facts.get(&TWO_ROWS), Some(&5));
        assert_eq!(shared.get(&TWO_ROWS), Some(&5));
    }

    #[test]
    #[should_panic(expected = "not one of its declared keys")]
    fn s1723_a_row_with_an_undeclared_key_is_refused() {
        let mut facts = DocumentFacts::default();
        facts.insert(&UNDECLARED, 1);
        let _ = facts.rows(&UNDECLARED);
    }

    /// The ids of the `DocumentFact` statics in a source file, outside its
    /// test module: the first `#[cfg(test)]` that opens a `mod`.
    fn declared_ids_in(source: &str) -> Vec<String> {
        let lines: Vec<&str> = source.lines().collect();
        let end = (0..lines.len())
            .find(|&i| {
                lines[i].trim() == "#[cfg(test)]"
                    && lines[i + 1..].iter().take(3).any(|l| l.trim_start().starts_with("mod ") || l.contains(" mod "))
            })
            .unwrap_or(lines.len());
        let mut ids = Vec::new();
        let mut in_decl = false;
        for line in &lines[..end] {
            if line.contains("static ") && line.contains("DocumentFact<") {
                in_decl = true;
            }
            if in_decl {
                if let Some(rest) = line.trim().strip_prefix("id: \"") {
                    ids.push(rest.trim_end_matches("\",").to_string());
                    in_decl = false;
                }
            }
        }
        ids
    }

    fn source_files(dir: &Path, out: &mut Vec<PathBuf>) {
        for e in std::fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                source_files(&p, out);
            } else if p.extension().is_some_and(|x| x == "rs") {
                out.push(p);
            }
        }
    }

    /// FR-006: every `DocumentFact` declared outside a test module is in
    /// [`DECLARED_DOCUMENT_FACTS`], so the key audit sees it.
    #[test]
    fn s1723_every_document_fact_is_listed() {
        let mut files = Vec::new();
        source_files(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut files);
        let mut declared: Vec<String> =
            files.iter().flat_map(|f| declared_ids_in(&std::fs::read_to_string(f).unwrap())).collect();
        declared.sort();
        let mut listed: Vec<String> = DECLARED_DOCUMENT_FACTS.iter().map(|d| d.id().to_string()).collect();
        listed.sort();
        assert_eq!(declared, listed, "left: declared in the source, right: listed");
        assert!(declared.len() >= 7, "the search found {} declarations", declared.len());
    }

    /// FR-006 (spec 1723 US4): every key a declared document fact can
    /// write has a catalog row of document scope, whatever tree would emit
    /// it.
    #[test]
    fn s1723_every_declared_document_key_has_a_document_catalog_row() {
        use waybill::parity::catalog::{parse_mapping_doc, Scope};
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().join("docs/reference/sbom-format-mapping.md");
        let rows = parse_mapping_doc(&path);
        let mut audited = 0;
        let mut missing = Vec::new();
        for fact in DECLARED_DOCUMENT_FACTS {
            for key in fact.keys() {
                audited += 1;
                let catalogued = rows.iter().any(|r| r.label.contains(&format!("`{key}`")) && r.scope == Some(Scope::Document));
                if !catalogued {
                    missing.push(format!("{}: {key}", fact.id()));
                }
            }
        }
        assert!(missing.is_empty(), "declared document keys with no catalog row of document scope: {missing:?}");
        assert!(audited >= 20, "the audit saw {audited} keys");
    }

    /// The search's control: a declaration outside a test module is found,
    /// and one inside is not.
    #[test]
    fn s1723_the_declaration_search_finds_an_unlisted_one() {
        let source = "pub(crate) static X_DOC: crate::scan_fs::catalog::facts::DocumentFact<u64> =\n    DocumentFact {\n        id: \"waybill-fixture-x\",\n        keys: &[],\n    };\n\n#[cfg(test)]\nmod tests {\n    static Y: DocumentFact<u64> = DocumentFact {\n        id: \"waybill-fixture-y\",\n    };\n}\n";
        assert_eq!(declared_ids_in(source), ["waybill-fixture-x"]);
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
        assert!(maven::ROOT_MODULE_DIRS.to_json.is_none());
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
        // Spec 1961: the Go binaries' linked crypto, for the crypto cataloger,
        // and the crypto coverage, which reaches documents as C331.
        assert!(go_binary::LINKED_CRYPTO.to_json.is_none());
        assert!(crate::scan_fs::package_db::go_crypto::COVERAGE.to_json.is_none());
        // Spec 2004: what the walk passed over, for the pass that filters it.
        assert!(crate::scan_fs::passed_over::FOUND.to_json.is_none());
        let downloads_json = (cmake_download::DECLARED_DOWNLOADS.to_json.unwrap())(&r#"{"read":1}"#.to_string());
        assert_eq!(downloads_json["read"], 1);

        let ids = [
            haskell::PARSE_SUMMARY.id,
            pants::RESOLVE_PART.id,
            gradle::SCAN_SUMMARY.id,
            cargo::DIVERGENCES.id,
            cargo::configured::CONFIGURATIONS.id,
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
            go_binary::LINKED_CRYPTO.id,
            crate::scan_fs::package_db::go_crypto::COVERAGE.id,
            maven::SCAN_TARGET_COORD.id,
            maven::ROOT_MODULE_DIRS.id,
            helm::EXTRACTION_MODE.id,
            binary::OWNED.id,
            binary::ARCHIVES.id,
            binary::EMBEDDED_FINDINGS.id,
            binary::TEST_INPUTS.id,
            crate::scan_fs::file_tier::WALKER_STATS.id,
            crate::scan_fs::package_db::nix::closure::READ.id,
            crate::scan_fs::package_db::therock::SUBMODULE_PATHS.id,
            crate::scan_fs::package_db::licence_files::FILES.id,
            crate::scan_fs::package_db::licence_files::ROOT_FILES.id,
            crate::scan_fs::package_db::git_submodule::TRACKED.id,
            crate::scan_fs::package_db::brew::LICENCE_COUNTS.id,
            crate::scan_fs::package_db::identity_records::UNNAMED_DECLARATIONS.id,
            crate::scan_fs::package_db::name_validation::REJECTED_TEMPLATES.id,
            crate::scan_fs::package_db::npm::PROJECT_MANIFESTS.id,
            crate::scan_fs::passed_over::FOUND.id,
        ];
        for id in ids {
            assert!(DECLARED_FACTS.contains(&id), "{id} is not in DECLARED_FACTS");
        }
        assert_eq!(DECLARED_FACTS.len(), ids.len(), "a declared fact has no declaration checked here");
    }
}
