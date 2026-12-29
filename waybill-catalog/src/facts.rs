//! The facts a cataloger declares and a document records (spec 2025: the
//! types moved from `waybill-cli/src/scan_fs/catalog/facts.rs`; the lists of
//! every declared fact stay there, beside the readers they name).

use std::any::Any;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// The declaration of one fact.
pub struct FactDecl<T> {
    /// Unique among declarations; listed in [`DECLARED_FACTS`].
    pub id: &'static str,
    /// How several values of this fact become one.
    pub rule: Rule<T>,
    /// The value's serialised form, for a per-cataloger document (#1485).
    /// `None` declares an internal fact (spec 1693): working state another
    /// cataloger or a later phase reads. It is never serialised, and one
    /// nobody takes is dropped, so it cannot reach a document.
    pub to_json: Option<fn(&T) -> serde_json::Value>,
}

/// How values of one fact, from several catalogers, become one.
pub enum Rule<T> {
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

/// One fact inside a cataloger's output.
pub struct Fact {
    pub id: &'static str,
    pub value: Box<dyn Any + Send + Sync>,
    /// `None` for an internal fact.
    pub json: Option<serde_json::Value>,
}

impl Fact {
    pub fn new<T: Send + Sync + 'static>(decl: &'static FactDecl<T>, value: T) -> Self {
        let json = decl.to_json.map(|to_json| to_json(&value));
        Self { id: decl.id, value: Box::new(value), json }
    }
}

/// One document-scope row: a property in CycloneDX, an annotation in SPDX
/// 2.3 and 3.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub key: &'static str,
    /// SPDX writes it as it is; CycloneDX as [`Row::cdx_value`].
    pub value: serde_json::Value,
}

impl Row {
    pub fn new(key: &'static str, value: serde_json::Value) -> Self {
        Self { key, value }
    }

    /// CycloneDX's property value: a string as itself, anything else in
    /// compact form (research R2: the Pants row is an object in SPDX and its
    /// compact string in CycloneDX).
    pub fn cdx_value(&self) -> String {
        match &self.value {
            serde_json::Value::String(s) => s.clone(),
            other => other.to_string(),
        }
    }

    /// Appends rows as CycloneDX properties, in order.
    pub fn push_cdx(properties: &mut Vec<serde_json::Value>, rows: Vec<Row>) {
        for row in rows {
            properties.push(serde_json::json!({ "name": row.key, "value": row.cdx_value() }));
        }
    }
}

/// How the parent scan's value and an archive member's combine (spec 1683's
/// merge, declared per fact).
pub enum Across<T> {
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
pub struct DocumentFact<T> {
    pub id: &'static str,
    /// Every key [`DocumentFact::rows`] can produce (spec 1723), each with
    /// a catalog row of document scope. Empty for a fact with no row.
    pub keys: &'static [&'static str],
    /// The rows, in the order every format writes them. Empty for a fact
    /// with no row of its own.
    pub rows: fn(&T) -> Vec<Row>,
    pub across: Across<T>,
    /// Moves an archive member's paths under the archive's mount before
    /// [`DocumentFact::across`] applies (spec 1723). For a value holding
    /// paths a member could produce.
    pub rebase: Option<Rebase<T>>,
}

impl<T: Sync> Declared for DocumentFact<T> {
    fn id(&self) -> &'static str {
        self.id
    }
    fn keys(&self) -> &'static [&'static str] {
        self.keys
    }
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

/// Moves a value's paths with the given mapping (an archive's mount).
pub type Rebase<T> = fn(&mut T, &dyn Fn(&Path) -> PathBuf);

/// A document fact without its type, for the declared list and its audits.
pub trait Declared: Sync {
    fn id(&self) -> &'static str;
    fn keys(&self) -> &'static [&'static str];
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

#[derive(Clone)]
struct Entry {
    value: Value,
    decl: &'static dyn Erased,
}

/// The scan's document facts (spec 1722), carried from `read_all` to the
/// emitters in place of a field per fact. Cloning shares the values.
#[derive(Clone, Default)]
pub struct DocumentFacts {
    entries: BTreeMap<&'static str, Entry>,
}

impl std::fmt::Debug for DocumentFacts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_set().entries(self.entries.keys()).finish()
    }
}

impl DocumentFacts {
    /// Adds the fact, or replaces it.
    pub fn insert<T: Send + Sync + 'static>(&mut self, decl: &'static DocumentFact<T>, value: T) {
        self.entries.insert(decl.id, Entry { value: Arc::new(value), decl });
    }

    pub fn get<T: 'static>(&self, decl: &DocumentFact<T>) -> Option<&T> {
        self.entries.get(decl.id)?.value.downcast_ref::<T>()
    }

    /// `None` when absent, and once the set has been cloned: passes edit
    /// before emission shares it.
    pub fn get_mut<T: 'static>(&mut self, decl: &DocumentFact<T>) -> Option<&mut T> {
        Arc::get_mut(&mut self.entries.get_mut(decl.id)?.value)?.downcast_mut::<T>()
    }

    /// The fact's rows; none when it is absent. Each row's key is one of
    /// the declaration's keys.
    pub fn rows<T: 'static>(&self, decl: &DocumentFact<T>) -> Vec<Row> {
        let rows = self.get(decl).map(decl.rows).unwrap_or_default();
        for row in &rows {
            debug_assert!(decl.keys.contains(&row.key), "{}: row key {} is not one of its declared keys", decl.id, row.key);
        }
        rows
    }

    /// The fact's rows with `key`, for an emitter that writes one fact's
    /// rows at more than one position (spec 1723: cache warming).
    pub fn rows_keyed<T: 'static>(&self, decl: &DocumentFact<T>, key: &str) -> Vec<Row> {
        self.rows(decl).into_iter().filter(|r| r.key == key).collect()
    }

    /// Removes the fact and returns its value. `None` when absent, and once
    /// the set has been cloned, as [`DocumentFacts::get_mut`].
    /// Spec 1977: leaves a fact out of this set, whether or not its value
    /// is shared with a clone (unlike [`DocumentFacts::remove`]).
    pub fn drop_fact<T: Send + Sync + 'static>(&mut self, decl: &DocumentFact<T>) {
        self.entries.remove(decl.id);
    }

    pub fn remove<T: Send + Sync + 'static>(&mut self, decl: &DocumentFact<T>) -> Option<T> {
        Arc::get_mut(&mut self.entries.get_mut(decl.id)?.value)?;
        let entry = self.entries.remove(decl.id)?;
        Arc::try_unwrap(entry.value.downcast::<T>().ok()?).ok()
    }

    /// Combines an archive member's facts into this set: each fact's
    /// `rebase` moves its paths with `rebase` (the archive's mount), then its
    /// [`Across`] rule applies. Returns how many member values were not
    /// merged.
    pub fn merge_member(&mut self, member: DocumentFacts, rebase: &dyn Fn(&Path) -> PathBuf) -> usize {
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

/// An empty set, for a borrower with nothing to carry (`sbom generate`, the
/// emitters' test helpers).
pub static NO_DOCUMENT_FACTS: DocumentFacts = DocumentFacts { entries: BTreeMap::new() };
