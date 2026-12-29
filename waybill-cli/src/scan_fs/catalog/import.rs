//! Spec 1958 (#1836): importing a cataloger document from a file.
//!
//! `sbom scan --import-catalogers <FILE>` reads a document in spec 1957's
//! format (v1) and adds its entries to the scan as a cataloger of its
//! own. waybill executes nothing: whatever wrote the document ran
//! beforehand, with its user's permissions. Plugins are trusted; the checks
//! here catch mistakes and point at them.
//!
//! A document is read and checked in full before the scan starts
//! ([`read_document`]). Its entries keep their relative paths until the
//! scan root is known, and are converted when the scan finalizes them.

use std::path::{Path, PathBuf};

use anyhow::{anyhow, bail, Context};
use serde::Deserialize;
use sha2::{Digest, Sha256};

use super::document::{
    CatalogDocument, Entry, RelationshipKind, Role, Status, COMPONENT_ROLE_KEY, MAIN_MODULE_ROLE, SCHEMA,
};
use super::{CatalogContext, CatalogError, CatalogOutput, Cataloger, CatalogerId, ClaimKind, PathClaims, Tag};
use crate::scan_fs::package_db::PackageDbEntry;
use crate::scan_fs::walk_registry::{ReaderId, ReaderRegistration};

/// The largest document read (research R5): about 270 times the largest
/// one measured on a real tree (243,134 bytes). It catches a wrong file
/// named by mistake, before it is read into memory.
pub(crate) const SIZE_LIMIT: u64 = 64 * 1024 * 1024;

/// C325: on every component an import contributed, the documents it came
/// from (FR-014). Unioned when de-duplication merges components.
pub(crate) const IMPORTED_BY_KEY: &str = "waybill:imported-by";

/// C326: on the document, every imported document (FR-015).
pub(crate) const IMPORTED_DOCUMENTS_KEY: &str = "waybill:imported-documents";

/// A document read and checked, waiting for the scan.
#[derive(Debug, Clone)]
pub(crate) struct ImportedDocument {
    /// The cataloger id the document names, leaked once: `CatalogerId`
    /// holds a `&'static str`, and an imported id is known only at run
    /// time. One small string per imported document per process
    /// (research R1).
    pub(crate) id: CatalogerId,
    /// Lowercase hex SHA-256 of the file's bytes.
    pub(crate) sha256: String,
    /// The path as the operator gave it. For messages only; never in an
    /// SBOM.
    pub(crate) file: PathBuf,
    /// The entries, paths still relative to the scan root.
    pub(crate) entries: Vec<Entry>,
    /// Spec 1959: the SHA-256 of the plugin file whose run wrote this
    /// document (C326's `plugin`). `None` for a document read from a file.
    pub(crate) plugin: Option<String>,
    /// Spec 1960: its relationships, checked, ends as canonical package
    /// URLs.
    pub(crate) relationships: Vec<ImportedRelationship>,
    /// Spec 1960: the paths it claims, still relative to the scan root.
    pub(crate) claims: Vec<String>,
    /// Spec 1960: its document facts, keys as emitted (`<cataloger>:<key>`)
    /// and leaked once, as the id is (one small string per fact).
    pub(crate) facts: Vec<(&'static str, serde_json::Value)>,
    /// Spec 1961: its cryptographic assets, checked, providers canonical.
    pub(crate) crypto_assets: Vec<waybill_common::crypto::CryptoAsset>,
}

/// One relationship of an imported document, checked (spec 1960).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ImportedRelationship {
    pub(crate) from: String,
    pub(crate) to: String,
    pub(crate) kind: RelationshipKind,
}

/// What [`check`] found valid, in the forms the scan uses.
struct Checked {
    relationships: Vec<ImportedRelationship>,
    facts: Vec<(String, serde_json::Value)>,
    crypto_assets: Vec<waybill_common::crypto::CryptoAsset>,
}

/// Only the version, read first, so a document of another version is
/// refused for its version and not for a field this one does not know.
#[derive(Deserialize)]
struct Head {
    schema: Option<String>,
}

/// Read and check one document (FR-002 to FR-010).
pub(crate) fn read_document(path: &Path) -> anyhow::Result<ImportedDocument> {
    let shown = path.display();
    let len = std::fs::metadata(path).with_context(|| format!("--import-catalogers: cannot read {shown}"))?.len();
    if len > SIZE_LIMIT {
        bail!("--import-catalogers: {shown} is {len} bytes, over the {SIZE_LIMIT}-byte limit for a cataloger document");
    }
    let bytes = std::fs::read(path).with_context(|| format!("--import-catalogers: cannot read {shown}"))?;
    parse_document(&bytes, &format!("--import-catalogers: {shown}"), path)
}

/// Check a document's bytes, from a file or a plugin's stdout (spec 1959,
/// research R7). Every message starts with `label`; `file` names the
/// source in later messages. The document's digest is of these bytes.
pub(crate) fn parse_document(bytes: &[u8], label: &str, file: &Path) -> anyhow::Result<ImportedDocument> {
    let sha256 = data_encoding::HEXLOWER.encode(&Sha256::digest(bytes));
    let head: Head = serde_json::from_slice(bytes).map_err(|e| anyhow!("{label}: not a cataloger document: {e}"))?;
    match head.schema.as_deref() {
        Some(SCHEMA) => {}
        Some("waybill-cataloger-document/v0") => {
            bail!("{label}: schema waybill-cataloger-document/v0 is no longer read; the format moved to {SCHEMA}")
        }
        Some(other) => bail!("{label}: unknown schema {other:?}; this waybill reads {SCHEMA}"),
        None => bail!("{label}: no schema field; expected {SCHEMA}"),
    }
    let doc: CatalogDocument = serde_json::from_slice(bytes).map_err(|e| anyhow!("{label}: {e}"))?;
    if doc.status != Status::Ran {
        bail!(
            "{label}: status must be \"ran\" in an imported document, not {}",
            serde_json::to_string(&doc.status).unwrap_or_default()
        );
    }
    let checked = check(&doc).map_err(|problem| anyhow!("{label}: {problem}"))?;
    let id = ReaderId::new(Box::leak(doc.cataloger.into_boxed_str()));
    Ok(ImportedDocument {
        id,
        sha256,
        file: file.to_path_buf(),
        entries: doc.entries,
        plugin: None,
        relationships: checked.relationships,
        claims: doc.claims.other,
        facts: checked.facts.into_iter().map(|(k, v)| (&*Box::leak(k.into_boxed_str()), v)).collect(),
        crypto_assets: checked.crypto_assets,
    })
}

impl ImportedDocument {
    /// How C325 and C326 name it: the cataloger and the document's digest,
    /// never a path, which is the host's.
    fn reference(&self) -> serde_json::Value {
        serde_json::json!({"cataloger": self.id.as_str(), "sha256": self.sha256})
    }

    /// C326's item: the reference, and for a plugin's document the plugin
    /// file's digest (spec 1959, clarification 2). A file's item is the
    /// reference alone, as spec 1958 wrote it.
    fn document_item(&self) -> serde_json::Value {
        let mut item = self.reference();
        if let (Some(plugin), Some(map)) = (&self.plugin, item.as_object_mut()) {
            map.insert("plugin".to_string(), serde_json::json!({"sha256": plugin}));
        }
        item
    }
}

/// C325's value after merging two components' values: every document
/// either names, sorted, once each.
pub(crate) fn union_imported_by(a: &serde_json::Value, b: &serde_json::Value) -> serde_json::Value {
    let mut all: Vec<serde_json::Value> =
        [a, b].iter().filter_map(|v| v.as_array()).flatten().cloned().collect();
    all.sort_by_key(|v| v.to_string());
    all.dedup();
    serde_json::Value::Array(all)
}

/// C326, a document fact (spec 1722): the imported documents of the scan,
/// sorted by cataloger. Not merged out of an archive member, whose scan
/// imports nothing (FR-013).
pub(crate) static IMPORTED_DOCUMENTS_DOC: super::facts::DocumentFact<Vec<ImportedDocument>> =
    super::facts::DocumentFact {
        id: "imported-documents",
        keys: &[IMPORTED_DOCUMENTS_KEY],
        rows: |docs| {
            let mut refs: Vec<serde_json::Value> = docs.iter().map(ImportedDocument::document_item).collect();
            refs.sort_by_key(|v| v.to_string());
            vec![super::facts::Row::new(IMPORTED_DOCUMENTS_KEY, serde_json::Value::Array(refs))]
        },
        across: super::facts::Across::ParentOnly,
        rebase: None,
    };

/// C327 (spec 1960, research R8): the edges imports supplied that the scan
/// kept.
pub(crate) const IMPORTED_RELATIONSHIPS_KEY: &str = "waybill:imported-relationships";

/// C328 (spec 1960, clarification 1): the edges imports supplied that the
/// scan left out, because an end is not in it.
pub(crate) const IMPORTED_RELATIONSHIPS_DROPPED_KEY: &str = "waybill:imported-relationships-dropped";

/// One imported edge as C327 and C328 record it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, serde::Serialize)]
pub(crate) struct EdgeRecord {
    pub(crate) cataloger: String,
    pub(crate) from: String,
    pub(crate) to: String,
    #[serde(rename = "type")]
    pub(crate) kind: &'static str,
}

/// What became of the imported edges: kept, and dropped.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct ImportedEdges {
    pub(crate) kept: Vec<EdgeRecord>,
    pub(crate) dropped: Vec<EdgeRecord>,
}

/// C327 and C328, a document fact (spec 1722). Each key is absent when its
/// list is empty. Not merged out of an archive member, whose scan imports
/// nothing.
pub(crate) static IMPORTED_RELATIONSHIPS_DOC: super::facts::DocumentFact<ImportedEdges> =
    super::facts::DocumentFact {
        id: "imported-relationships",
        keys: &[IMPORTED_RELATIONSHIPS_KEY, IMPORTED_RELATIONSHIPS_DROPPED_KEY],
        rows: |edges| {
            let mut rows = Vec::new();
            for (key, list) in [(IMPORTED_RELATIONSHIPS_KEY, &edges.kept), (IMPORTED_RELATIONSHIPS_DROPPED_KEY, &edges.dropped)] {
                if !list.is_empty() {
                    rows.push(super::facts::Row::new(key, serde_json::to_value(list).unwrap_or_default()));
                }
            }
            rows
        },
        across: super::facts::Across::ParentOnly,
        rebase: None,
    };

/// Joins the relationships catalogers returned to the scan's graph (spec
/// 1960, research R1). An edge whose end is not a component's package URL
/// is left out, with a WARN; one already present is not added twice. The
/// edges of `imported` catalogers are recorded, kept or dropped, under
/// each cataloger that supplied them (research R8).
pub(crate) fn join_relationships(
    returned: Vec<(&'static str, waybill_common::resolution::Relationship)>,
    components: &[waybill_common::resolution::ResolvedComponent],
    relationships: &mut Vec<waybill_common::resolution::Relationship>,
    imported: &[ImportedDocument],
) -> ImportedEdges {
    let present: std::collections::HashSet<&str> = components.iter().map(|c| c.purl.as_str()).collect();
    let mut seen: std::collections::HashSet<(String, String, waybill_common::resolution::RelationshipType)> =
        relationships.iter().map(|r| (r.from.clone(), r.to.clone(), r.relationship_type.clone())).collect();
    let mut edges = ImportedEdges::default();
    for (cataloger, r) in returned {
        let record = EdgeRecord {
            cataloger: cataloger.to_string(),
            from: r.from.clone(),
            to: r.to.clone(),
            kind: RelationshipKind::of(&r.relationship_type).as_str(),
        };
        let recorded = imported.iter().any(|d| d.id.as_str() == cataloger);
        let missing: Vec<&str> = [r.from.as_str(), r.to.as_str()].into_iter().filter(|end| !present.contains(end)).collect();
        if !missing.is_empty() {
            tracing::warn!(
                cataloger,
                from = r.from.as_str(),
                to = r.to.as_str(),
                r#type = record.kind,
                missing = ?missing,
                "a relationship names a package URL that is not in the scan; it is left out",
            );
            if recorded {
                edges.dropped.push(record);
            }
            continue;
        }
        if seen.insert((r.from.clone(), r.to.clone(), r.relationship_type.clone())) {
            relationships.push(r);
        }
        if recorded {
            edges.kept.push(record);
        }
    }
    for list in [&mut edges.kept, &mut edges.dropped] {
        list.sort();
        list.dedup();
    }
    edges
}

/// Spec 1960 (clarification 4): every import's own document facts as rows,
/// keyed as emitted and sorted by key, for the emitters to write beside
/// C326. None when the scan imported nothing.
pub(crate) fn plugin_fact_rows(facts: &super::facts::DocumentFacts) -> Vec<super::facts::Row> {
    let mut rows: Vec<super::facts::Row> = facts
        .get(&IMPORTED_DOCUMENTS_DOC)
        .into_iter()
        .flatten()
        .flat_map(|doc| doc.facts.iter().map(|(key, value)| super::facts::Row::new(key, value.clone())))
        .collect();
    rows.sort_by(|a, b| a.key.cmp(b.key));
    rows
}

/// Ids an import may not take, because the id becomes its key prefix:
/// waybill's own namespace, and two that read as the formats' own.
const RESERVED_IDS: [&str; 3] = ["waybill", "cdx", "spdx"];

/// The checks after parsing (research R4; spec 1960 research R10). The
/// message names what is wrong and where; the caller adds the file.
fn check(doc: &CatalogDocument) -> Result<Checked, String> {
    // FR-010 (spec 1958); spec 1960 accepts relationships, ordinary claims
    // and facts.
    let sections: [(&str, bool); 2] = [("records", doc.records.is_empty()), ("components", doc.components.is_empty())];
    if let Some((name, _)) = sections.iter().find(|(_, empty)| !empty) {
        return Err(format!("an imported document may not hold {name}; {name} is not empty"));
    }
    // FR-006.
    let id = doc.cataloger.as_str();
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-') {
        return Err(format!("cataloger id {id:?} must match ^[a-z0-9_-]+$"));
    }
    if RESERVED_IDS.contains(&id) {
        return Err(format!("cataloger id {id:?} is reserved: the id becomes the prefix of the document's keys"));
    }
    if super::builtin::ALL_CATALOGERS.iter().any(|c| c.id().as_str() == id) {
        return Err(format!("cataloger id {id:?} is a built-in cataloger's; an imported document needs its own"));
    }
    for (i, e) in doc.entries.iter().enumerate() {
        let at = |problem: String| format!("entries[{i}] ({}): {problem}", e.purl.as_str());
        if !e.process_state.is_empty() {
            return Err(at("process_state is not empty; an imported document may not hold it".to_string()));
        }
        // FR-007, decisions A–C.
        for key in e.annotations.keys() {
            if let Some((prefix, _)) = key.split_once(':') {
                if prefix == "waybill" {
                    return Err(at(format!("key {key:?}: waybill: keys are waybill's own")));
                }
                if prefix != id {
                    return Err(at(format!("key {key:?}: a key's prefix must be the cataloger id {id:?}, or none")));
                }
            }
        }
        // FR-008.
        for path in std::iter::once(&e.source_path).chain(&e.extra_source_paths) {
            if let Some(problem) = path_problem(path) {
                return Err(at(format!("path {path:?}: {problem}")));
            }
        }
        if let Some(parent) = &e.parent_purl {
            if let Err(err) = waybill_common::types::purl::Purl::new(parent) {
                return Err(at(format!("parent_purl {parent:?}: {err}")));
            }
        }
    }
    // Spec 1960 FR-002, research R10: ends and type checked here, so the
    // message names the item.
    let mut relationships = Vec::with_capacity(doc.relationships.len());
    for (i, r) in doc.relationships.iter().enumerate() {
        let end = |which: &str, text: &str| {
            waybill_common::types::purl::Purl::new(text)
                .map(|p| p.as_str().to_string())
                .map_err(|err| format!("relationships[{i}]: {which} {text:?}: {err}"))
        };
        let from = end("from", &r.from)?;
        let to = end("to", &r.to)?;
        let kind = RelationshipKind::parse(&r.kind).ok_or_else(|| {
            let known: Vec<&str> = RelationshipKind::ALL.iter().map(|k| k.as_str()).collect();
            format!("relationships[{i}]: type {:?} is not one of {}", r.kind, known.join(", "))
        })?;
        relationships.push(ImportedRelationship { from, to, kind });
    }
    // FR-008: ordinary claims only.
    if !doc.claims.os.is_empty() {
        return Err("claims.os is not empty; an imported document may not make OS-package-database claims".to_string());
    }
    for (i, path) in doc.claims.other.iter().enumerate() {
        if let Some(problem) = path_problem(path) {
            return Err(format!("claims.other[{i}] ({path:?}): {problem}"));
        }
    }
    // FR-010, FR-011: keys as for annotations, each once.
    let mut facts: Vec<(String, serde_json::Value)> = Vec::with_capacity(doc.facts.len());
    for (i, f) in doc.facts.iter().enumerate() {
        let at = |problem: String| format!("facts[{i}] ({:?}): {problem}", f.id);
        let name = match f.id.split_once(':') {
            Some(("waybill", _)) => return Err(at("waybill: keys are waybill's own".to_string())),
            Some((prefix, name)) if prefix == id => name,
            Some(_) => return Err(at(format!("a key's prefix must be the cataloger id {id:?}, or none"))),
            None => f.id.as_str(),
        };
        if name.is_empty() {
            return Err(at("the key is empty".to_string()));
        }
        let key = prefixed(&f.id, id);
        if let Some(j) = facts.iter().position(|(k, _)| *k == key) {
            return Err(at(format!("{key:?} is also facts[{j}]; each key may appear once")));
        }
        facts.push((key, f.value.clone()));
    }
    let crypto_assets = doc
        .crypto_assets
        .iter()
        .enumerate()
        .map(|(i, a)| check_crypto_asset(a).map_err(|problem| format!("crypto_assets[{i}] ({:?}): {problem}", a.id)))
        .collect::<Result<Vec<_>, String>>()?;
    Ok(Checked { relationships, facts, crypto_assets })
}

/// Spec 1961 (contract `document.md`): one imported asset, checked and
/// converted. Key material is refused wherever it appears.
fn check_crypto_asset(a: &super::document::CryptoAssetDoc) -> Result<waybill_common::crypto::CryptoAsset, String> {
    use waybill_common::crypto::{AssetType, CryptoAsset, EvidenceLevel, Occurrence};
    let asset_type = AssetType::parse(&a.asset_type).ok_or_else(|| {
        format!(
            "asset_type {:?} is not algorithm or protocol; certificates and related material are not read yet",
            a.asset_type
        )
    })?;
    if a.name.trim().is_empty() {
        return Err("name is empty".to_string());
    }
    let Some(props) = a.crypto_properties.as_object() else {
        return Err("crypto_properties is not an object".to_string());
    };
    if props.get("assetType").and_then(serde_json::Value::as_str) != Some(asset_type.as_str()) {
        return Err(format!("crypto_properties.assetType must be {:?}", asset_type.as_str()));
    }
    if props.contains_key("relatedCryptoMaterialProperties") {
        return Err("crypto_properties.relatedCryptoMaterialProperties is refused: no key material in a document".to_string());
    }
    fn holds_value(v: &serde_json::Value) -> bool {
        match v {
            serde_json::Value::Object(m) => m.contains_key("value") || m.values().any(holds_value),
            serde_json::Value::Array(items) => items.iter().any(holds_value),
            _ => false,
        }
    }
    if holds_value(&a.crypto_properties) {
        return Err("crypto_properties holds a \"value\" field, refused: no key material in a document".to_string());
    }
    let oid = props.get("oid").and_then(serde_json::Value::as_str);
    let expected = CryptoAsset::identity(asset_type, &a.name, oid);
    if a.id != expected {
        return Err(format!("id must be {expected:?}, from its type, name and oid"));
    }
    let providers = a
        .providers
        .iter()
        .map(|p| {
            waybill_common::types::purl::Purl::new(p).map(|p| p.as_str().to_string()).map_err(|err| format!("provider {p:?}: {err}"))
        })
        .collect::<Result<Vec<_>, String>>()?;
    let mut occurrences = Vec::with_capacity(a.occurrences.len());
    for (j, o) in a.occurrences.iter().enumerate() {
        if let Some(problem) = path_problem(&o.path) {
            return Err(format!("occurrences[{j}] path {:?}: {problem}", o.path));
        }
        let level = EvidenceLevel::parse(&o.level).ok_or_else(|| {
            let known: Vec<&str> = EvidenceLevel::ALL.iter().map(|l| l.as_str()).collect();
            format!("occurrences[{j}] level {:?} is not one of {}", o.level, known.join(", "))
        })?;
        occurrences.push(Occurrence { path: o.path.clone(), symbol: o.symbol.clone(), level, test_only: o.test_only });
    }
    Ok(CryptoAsset {
        id: a.id.clone(),
        asset_type,
        name: a.name.clone(),
        crypto_properties: a.crypto_properties.clone(),
        occurrences,
        providers,
    })
}

/// Why a document path cannot be used, if it cannot (FR-008). A path is
/// relative to the scan root, with `/` separators; `.` is the root.
fn path_problem(path: &str) -> Option<&'static str> {
    let inner = path.strip_prefix("path+file://").unwrap_or(path);
    if inner.is_empty() {
        return Some("empty");
    }
    if inner.starts_with(super::document::OUTSIDE_ROOT) {
        return Some("outside the scan root; an imported path must name a file under it");
    }
    let bytes = inner.as_bytes();
    let drive = bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':';
    if inner.starts_with('/') || inner.starts_with('\\') || drive {
        return Some("absolute; paths are relative to the scan root");
    }
    if inner.split(['/', '\\']).any(|segment| segment == "..") {
        return Some("contains ..; paths may not leave the scan root");
    }
    None
}

/// Every document `--import-catalogers` names, read and checked, in the
/// order given. Two documents may not name the same cataloger (FR-006).
pub(crate) fn read_documents(paths: &[PathBuf]) -> anyhow::Result<Vec<ImportedDocument>> {
    let docs = paths.iter().map(|p| read_document(p)).collect::<anyhow::Result<Vec<_>>>()?;
    check_unique(&docs)?;
    Ok(docs)
}

/// No two documents, read from files or written by plugins, may name the
/// same cataloger (FR-006; spec 1959 checks both together).
pub(crate) fn check_unique(docs: &[ImportedDocument]) -> anyhow::Result<()> {
    for (i, doc) in docs.iter().enumerate() {
        if let Some(first) = docs[..i].iter().find(|d| d.id == doc.id) {
            bail!(
                "{} and {} both name cataloger {:?}; each imported document or plugin needs its own id",
                first.file.display(),
                doc.file.display(),
                doc.id.as_str()
            );
        }
    }
    Ok(())
}

/// A document's path, made absolute under the scan root: `.` is the root,
/// and a `path+file://` marker keeps its form.
fn absolute(path: &str, root: &Path) -> String {
    let join = |rel: &str| if rel == "." { root.to_path_buf() } else { root.join(rel) };
    match path.strip_prefix("path+file://") {
        Some(inner) => format!("path+file://{}", join(inner).display()),
        None => join(path).to_string_lossy().into_owned(),
    }
}

/// An annotation key as emitted (decision B): a bare key goes under the
/// cataloger id. Any key with a prefix has been checked to carry the id's.
fn emitted_key(key: &str, id: CatalogerId) -> String {
    prefixed(key, id.as_str())
}

/// `key` under the cataloger id `id`, unless it already has a prefix.
fn prefixed(key: &str, id: &str) -> String {
    if key.contains(':') {
        key.to_string()
    } else {
        format!("{id}:{key}")
    }
}

/// One document entry as a reader entry, under the scan root.
pub(crate) fn to_entry(e: &Entry, doc: &ImportedDocument, root: &Path) -> PackageDbEntry {
    let binary = e.binary.clone().unwrap_or_default();
    let ecosystem = e.ecosystem.clone().unwrap_or_default();
    let mut extra_annotations: std::collections::BTreeMap<String, serde_json::Value> =
        e.annotations.iter().map(|(k, v)| (emitted_key(k, doc.id), v.clone())).collect();
    if e.role == Some(Role::MainModule) {
        extra_annotations.insert(COMPONENT_ROLE_KEY.to_string(), serde_json::Value::from(MAIN_MODULE_ROLE));
    }
    extra_annotations.insert(IMPORTED_BY_KEY.to_string(), serde_json::Value::Array(vec![doc.reference()]));
    PackageDbEntry {
        purl: e.purl.clone(),
        name: e.name.clone(),
        version: e.version.clone(),
        arch: e.arch.clone(),
        source_path: absolute(&e.source_path, root),
        extra_source_paths: e.extra_source_paths.iter().map(|p| absolute(p, root)).collect(),
        depends: e.depends.clone(),
        depends_ecosystem: e.depends_ecosystem.clone(),
        maintainer: e.maintainer.clone(),
        lifecycle_scope: e.lifecycle_scope,
        requirement_ranges: e.requirement_ranges.clone(),
        source_type: e.source_type.clone(),
        licenses: e.licenses.clone(),
        buildinfo_status: binary.buildinfo_status,
        sbom_tier: e.sbom_tier,
        evidence_kind: e.evidence_kind,
        binary_class: binary.binary_class,
        binary_stripped: binary.binary_stripped,
        linkage_kind: binary.linkage_kind,
        detected_go: binary.detected_go,
        confidence: e.confidence,
        binary_packed: binary.binary_packed,
        raw_version: e.raw_version.clone(),
        parent_purl: e.parent_purl.clone(),
        npm_role: ecosystem.npm_role,
        co_owned_by: ecosystem.co_owned_by,
        hashes: e.hashes.clone(),
        shade_relocation: ecosystem.shade_relocation,
        extra_annotations,
        binary_role: e.binary_role,
        build_inclusion: e.build_inclusion,
    }
}

/// An imported document as a cataloger of the scan (research R1): no
/// walk and no inputs; its entries reach the dispatcher like a built-in
/// reader's. Spec 1960: so do its relationships and claims, and its facts
/// for the dump.
pub(crate) struct ImportedCataloger<'a> {
    pub(crate) doc: &'a ImportedDocument,
}

impl Cataloger for ImportedCataloger<'_> {
    fn id(&self) -> CatalogerId {
        self.doc.id
    }

    /// Imports are not selectable by `--catalogers`.
    fn tags(&self) -> &'static [Tag] {
        &[]
    }

    fn registration(&self, _ctx: &CatalogContext<'_>) -> anyhow::Result<ReaderRegistration> {
        Ok(ReaderRegistration::no_walk(self.id()))
    }

    /// Spec 1960 (clarification 3): imports run first, entries last.
    fn entries_last(&self) -> bool {
        true
    }

    /// Spec 1960 (research R5): `Imported` when the document claims
    /// anything.
    fn claims(&self) -> ClaimKind {
        if self.doc.claims.is_empty() {
            ClaimKind::None
        } else {
            ClaimKind::Imported
        }
    }

    fn finalize(&self, ctx: &CatalogContext<'_>, _registration: &ReaderRegistration) -> Result<CatalogOutput, CatalogError> {
        let entries = self.doc.entries.iter().map(|e| to_entry(e, self.doc, ctx.root)).collect();
        let relationships = self.doc.relationships.iter().map(|r| to_relationship(r, self.doc.id)).collect();
        Ok(CatalogOutput::from_entries(entries)
            .with_relationships(relationships)
            .with_claims(claims_under(&self.doc.claims, ctx.root, self.doc.id))
            .with_plugin_facts(self.doc.facts.clone())
            .with_crypto_assets(self.doc.crypto_assets.clone()))
    }
}

/// The `provenance.source` of an edge an import supplied.
pub(crate) fn edge_source(id: CatalogerId) -> String {
    format!("cataloger:{}", id.as_str())
}

/// One checked relationship as the scan's (spec 1960, research R1).
fn to_relationship(r: &ImportedRelationship, id: CatalogerId) -> waybill_common::resolution::Relationship {
    waybill_common::resolution::Relationship {
        from: r.from.clone(),
        to: r.to.clone(),
        relationship_type: r.kind.to_type(),
        provenance: waybill_common::resolution::EnrichmentProvenance {
            source: edge_source(id),
            data_type: "imported-relationship".to_string(),
        },
    }
}

/// The claimed paths under the scan root, each as given and resolved, and
/// on Unix by inode when the file exists (research R5). A path that does
/// not exist matches nothing; it is kept, with a WARN.
fn claims_under(paths: &[String], root: &Path, id: CatalogerId) -> PathClaims {
    let mut claims = PathClaims::default();
    for path in paths {
        let joined = PathBuf::from(absolute(path, root));
        match std::fs::canonicalize(&joined) {
            Ok(canonical) => {
                #[cfg(unix)]
                if let Ok(meta) = std::fs::metadata(&canonical) {
                    use std::os::unix::fs::MetadataExt;
                    claims.inodes.insert((meta.dev(), meta.ino()));
                }
                claims.paths.insert(canonical);
            }
            Err(_) => tracing::warn!(
                cataloger = id.as_str(),
                path = path.as_str(),
                "imported claim names a path that does not exist under the scan root; it matches nothing",
            ),
        }
        claims.paths.insert(joined);
    }
    claims
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;
    use serde_json::{json, Value};

    pub(super) fn entry_json(name: &str) -> Value {
        json!({"purl": format!("pkg:generic/{name}@1.0.0"), "name": name, "version": "1.0.0", "source_path": "waybill-fixture.deps"})
    }

    pub(super) fn doc_json(id: &str, entries: Vec<Value>) -> Value {
        json!({"schema": SCHEMA, "waybill_version": "0.0.0", "cataloger": id, "status": "ran", "entries": entries})
    }

    fn write(dir: &Path, name: &str, value: &Value) -> PathBuf {
        let p = dir.join(name);
        std::fs::write(&p, serde_json::to_vec_pretty(value).unwrap()).unwrap();
        p
    }

    fn err(path: &Path) -> String {
        format!("{:#}", read_document(path).unwrap_err())
    }

    #[test]
    fn s1958_a_valid_document_is_read_with_its_digest() {
        let dir = tempfile::tempdir().unwrap();
        let p = write(dir.path(), "d.json", &doc_json("waybill-fixture-x", vec![entry_json("waybill-fixture-a")]));
        let bytes = std::fs::read(&p).unwrap();
        let d = read_document(&p).unwrap();
        assert_eq!(d.id.as_str(), "waybill-fixture-x");
        assert_eq!(d.entries.len(), 1);
        assert_eq!(d.sha256, data_encoding::HEXLOWER.encode(&Sha256::digest(&bytes)));
        assert_eq!(d.sha256.len(), 64);
    }

    #[test]
    fn s1958_a_document_over_the_limit_is_refused_unread() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("huge.json");
        let f = std::fs::File::create(&p).unwrap();
        f.set_len(SIZE_LIMIT + 1).unwrap();
        let e = err(&p);
        assert!(e.contains("huge.json") && e.contains("limit") && e.contains(&SIZE_LIMIT.to_string()), "{e}");
    }

    #[test]
    fn s1958_parse_errors_name_the_file_and_the_line() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("bad.json");
        std::fs::write(&p, b"{\n  \"schema\": \n").unwrap();
        let e = err(&p);
        assert!(e.contains("bad.json") && e.contains("line"), "{e}");

        let mut extra = doc_json("waybill-fixture-x", vec![entry_json("waybill-fixture-a")]);
        extra["entries"][0]["waybill-fixture-extra"] = json!(1);
        let p = write(dir.path(), "extra.json", &extra);
        let e = err(&p);
        assert!(e.contains("extra.json") && e.contains("unknown field") && e.contains("line"), "{e}");
    }

    #[test]
    fn s1958_only_v1_is_read() {
        let dir = tempfile::tempdir().unwrap();
        let mut v0 = doc_json("waybill-fixture-x", vec![]);
        v0["schema"] = json!("waybill-cataloger-document/v0");
        let e = err(&write(dir.path(), "v0.json", &v0));
        assert!(e.contains("v0.json") && e.contains("moved to waybill-cataloger-document/v1"), "{e}");
        let mut v9 = doc_json("waybill-fixture-x", vec![]);
        v9["schema"] = json!("waybill-cataloger-document/v9");
        let e = err(&write(dir.path(), "v9.json", &v9));
        assert!(e.contains("v9.json") && e.contains("waybill-cataloger-document/v9"), "{e}");
    }

    #[test]
    fn s1958_status_must_be_ran() {
        let dir = tempfile::tempdir().unwrap();
        let mut d = doc_json("waybill-fixture-x", vec![]);
        d["status"] = json!("lost");
        let e = err(&write(dir.path(), "lost.json", &d));
        assert!(e.contains("lost.json") && e.contains("status must be \"ran\"") && e.contains("\"lost\""), "{e}");
    }

    #[test]
    fn s1958_a_missing_file_is_named() {
        let dir = tempfile::tempdir().unwrap();
        let e = err(&dir.path().join("waybill-fixture-absent.json"));
        assert!(e.contains("waybill-fixture-absent.json") && e.contains("cannot read"), "{e}");
    }

    fn imported(id: &str, entries: Vec<Value>) -> ImportedDocument {
        let doc: CatalogDocument = serde_json::from_value(doc_json(id, entries)).unwrap();
        ImportedDocument {
            id: ReaderId::new(Box::leak(doc.cataloger.into_boxed_str())),
            sha256: "0".repeat(64),
            file: PathBuf::from("waybill-fixture.json"),
            entries: doc.entries,
            plugin: None,
            relationships: Vec::new(),
            claims: Vec::new(),
            facts: Vec::new(),
            crypto_assets: Vec::new(),
        }
    }

    #[test]
    fn s1958_paths_are_joined_onto_the_root() {
        let root = Path::new("/waybill-fixture-root");
        assert_eq!(absolute(".", root), "/waybill-fixture-root");
        assert_eq!(absolute("a/b", root), Path::new("/waybill-fixture-root").join("a/b").to_string_lossy());
        assert_eq!(absolute("path+file://.", root), "path+file:///waybill-fixture-root");
        assert_eq!(
            absolute("path+file://a", root),
            format!("path+file://{}", Path::new("/waybill-fixture-root").join("a").display())
        );
    }

    #[test]
    fn s1958_an_entry_converts_and_back() {
        let dir = tempfile::tempdir().unwrap();
        let root = std::fs::canonicalize(dir.path()).unwrap();
        let mut full = entry_json("waybill-fixture-a");
        let extra = json!({
            "arch": "amd64", "raw_version": "1.0.0-r1", "extra_source_paths": ["sub/x.deps"],
            "depends": ["waybill-fixture-b"], "depends_ecosystem": "generic",
            "requirement_ranges": [">=1"], "lifecycle_scope": "development", "build_inclusion": "not-needed",
            "maintainer": "Fixture <fixture@example.invalid>", "source_type": "registry",
            "licenses": ["MIT"], "hashes": [{"algorithm": "sha256", "value": "0".repeat(64)}],
            "parent_purl": "pkg:generic/waybill-fixture-p@1", "binary_role": "shared_library",
            "sbom_tier": "source", "evidence_kind": "embedded-version-string", "confidence": "heuristic",
            "role": "main-module",
            "binary": {"binary_class": "elf", "binary_stripped": true, "linkage_kind": "dynamic",
                       "binary_packed": "none", "buildinfo_status": "missing", "detected_go": false},
            "ecosystem": {"npm_role": "dev", "co_owned_by": "rpm", "shade_relocation": true},
            "annotations": {"owner": "Bill", "waybill-fixture-x:team": "core"}
        });
        for (k, v) in extra.as_object().unwrap() {
            full[k] = v.clone();
        }
        let doc = imported("waybill-fixture-x", vec![full]);
        let e = to_entry(&doc.entries[0], &doc, &root);
        assert_eq!(e.source_path, root.join("waybill-fixture.deps").to_string_lossy());
        assert_eq!(e.extra_annotations.get("waybill:component-role"), Some(&json!("main-module")));
        assert_eq!(e.extra_annotations.get("waybill-fixture-x:owner"), Some(&json!("Bill")));
        assert_eq!(e.extra_annotations.get("waybill-fixture-x:team"), Some(&json!("core")));
        assert!(!e.extra_annotations.contains_key("owner"));

        // Back through the dump's conversion: every field survives, the
        // bare key now under the id.
        let mut e = e;
        e.extra_annotations.remove(IMPORTED_BY_KEY);
        let back = Entry::of(&e, &super::super::document::Roots::of(&root));
        let mut expected = doc.entries[0].clone();
        expected.annotations.remove("owner");
        expected.annotations.insert("waybill-fixture-x:owner".into(), json!("Bill"));
        assert_eq!(back, expected);
    }

    #[test]
    fn s1958_the_imported_cataloger_returns_its_entries() {
        let doc = imported("waybill-fixture-x", vec![entry_json("waybill-fixture-a"), entry_json("waybill-fixture-b")]);
        let c = ImportedCataloger { doc: &doc };
        assert_eq!(c.id().as_str(), "waybill-fixture-x");
        assert!(c.tags().is_empty() && c.covers().is_empty() && c.inputs().is_empty());
    }

    /// T012: every check names what is wrong and where.
    fn refused(doc: Value) -> String {
        let dir = tempfile::tempdir().unwrap();
        let p = write(dir.path(), "waybill-fixture-doc.json", &doc);
        let e = err(&p);
        assert!(e.contains("waybill-fixture-doc.json"), "{e}");
        e
    }

    fn with(field: &str, value: Value) -> Value {
        let mut e = entry_json("waybill-fixture-a");
        e[field] = value;
        doc_json("waybill-fixture-x", vec![e])
    }

    #[test]
    fn s1958_sections_other_than_entries_are_refused() {
        // Spec 1960: relationships, claims and facts are accepted now (their
        // own tests below); records and components are still refused.
        for (section, value) in [("records", json!([{"reason": "deselected"}])), ("components", json!([{}]))] {
            let mut d = doc_json("waybill-fixture-x", vec![entry_json("waybill-fixture-a")]);
            d[section] = value;
            let dir = tempfile::tempdir().unwrap();
            let p = write(dir.path(), "waybill-fixture-doc.json", &d);
            match read_document(&p) {
                Err(e) => {
                    let e = format!("{e:#}");
                    assert!(e.contains(&format!("may not hold {section}; {section} is not empty")), "{section}: {e}");
                }
                Ok(_) => panic!("{section} was accepted"),
            }
        }
        // Empty sections hold nothing, and pass.
        let mut d = doc_json("waybill-fixture-x", vec![entry_json("waybill-fixture-a")]);
        d["records"] = json!([]);
        d["claims"] = json!({});
        let dir = tempfile::tempdir().unwrap();
        assert!(read_document(&write(dir.path(), "d.json", &d)).is_ok());

        let e = refused(with("process_state", json!({"waybill:manifest-dir": "path+file://."})));
        assert!(e.contains("entries[0] (pkg:generic/waybill-fixture-a@1.0.0)") && e.contains("process_state"), "{e}");
    }

    #[test]
    fn s1958_cataloger_ids() {
        for (id, says) in [
            ("Waybill-Fixture", "must match"),
            ("waybill-fixture x", "must match"),
            ("", "must match"),
            ("cargo", "built-in"),
            ("waybill", "reserved"),
            ("cdx", "reserved"),
            ("spdx", "reserved"),
        ] {
            let e = refused(doc_json(id, vec![entry_json("waybill-fixture-a")]));
            assert!(e.contains(says) && e.contains(&format!("{id:?}")), "{id}: {e}");
        }
        let dir = tempfile::tempdir().unwrap();
        let a = write(dir.path(), "a.json", &doc_json("waybill-fixture-x", vec![]));
        let b = write(dir.path(), "b.json", &doc_json("waybill-fixture-x", vec![]));
        let e = format!("{:#}", read_documents(&[a, b]).unwrap_err());
        assert!(e.contains("a.json") && e.contains("b.json") && e.contains("\"waybill-fixture-x\""), "{e}");
    }

    #[test]
    fn s1958_annotation_keys() {
        for (key, why) in [
            ("waybill:source-mechanism", "waybill's own"),
            ("waybill:manifest-dir", "waybill's own"),
            ("other:team", "must be the cataloger id"),
        ] {
            let e = refused(with("annotations", json!({key: "v"})));
            assert!(e.contains("entries[0]") && e.contains(&format!("{key:?}")) && e.contains(why), "{key}: {e}");
        }
        let dir = tempfile::tempdir().unwrap();
        let ok = with("annotations", json!({"owner": "Ann", "waybill-fixture-x:team": "core"}));
        assert!(read_document(&write(dir.path(), "d.json", &ok)).is_ok());
    }

    #[test]
    fn s1958_paths() {
        for path in ["", "/abs", "C:\\x", "c:/x", "\\\\server\\x", "../x", "a/../b", "a\\..\\b", "outside-scan-root:x", "path+file:///abs", "path+file://../x", "path+file://"] {
            let e = refused(with("source_path", json!(path)));
            assert!(e.contains("entries[0]") && e.contains("path"), "{path:?}: {e}");
            let e = refused(with("extra_source_paths", json!(["ok", path])));
            assert!(e.contains("entries[0]"), "extra {path:?}: {e}");
        }
        let dir = tempfile::tempdir().unwrap();
        for path in [".", "a/b", "path+file://a", "path+file://.", "a..b/c"] {
            assert!(read_document(&write(dir.path(), "d.json", &with("source_path", json!(path)))).is_ok(), "{path}");
        }
    }

    #[test]
    fn s1958_parent_purl() {
        let e = refused(with("parent_purl", json!("not a purl")));
        assert!(e.contains("parent_purl") && e.contains("\"not a purl\""), "{e}");
        let dir = tempfile::tempdir().unwrap();
        assert!(read_document(&write(dir.path(), "d.json", &with("parent_purl", json!("pkg:generic/waybill-fixture-p@1")))).is_ok());
    }

    #[test]
    fn s1958_imported_by_names_the_document_and_unions() {
        let dir = tempfile::tempdir().unwrap();
        let doc = imported("waybill-fixture-x", vec![entry_json("waybill-fixture-a")]);
        let e = to_entry(&doc.entries[0], &doc, dir.path());
        let mine = json!([{"cataloger": "waybill-fixture-x", "sha256": "0".repeat(64)}]);
        assert_eq!(e.extra_annotations.get(IMPORTED_BY_KEY), Some(&mine));
        let other = json!([{"cataloger": "waybill-fixture-y", "sha256": "1".repeat(64)}]);
        let both = union_imported_by(&other, &mine);
        assert_eq!(both, json!([mine[0].clone(), other[0].clone()]));
        assert_eq!(union_imported_by(&both, &mine), both, "once each");
    }

    /// Spec 1959 T002: the reader split.
    #[test]
    fn s1959_parse_document_labels_its_messages() {
        let ok = serde_json::to_vec(&doc_json("waybill-fixture-x", vec![entry_json("waybill-fixture-a")])).unwrap();
        let d = parse_document(&ok, "--plugin: waybill-fixture.sh", Path::new("waybill-fixture.sh")).unwrap();
        assert_eq!(d.id.as_str(), "waybill-fixture-x");
        assert_eq!(d.sha256, data_encoding::HEXLOWER.encode(&Sha256::digest(&ok)));
        assert_eq!(d.plugin, None);
        for bad in [b"not json".to_vec(), serde_json::to_vec(&json!({"schema": "waybill-cataloger-document/v0"})).unwrap()] {
            let e = format!("{:#}", parse_document(&bad, "--plugin: waybill-fixture.sh", Path::new("x")).unwrap_err());
            assert!(e.starts_with("--plugin: waybill-fixture.sh: "), "{e}");
        }
    }

    #[test]
    fn s1959_a_plugin_document_names_its_plugin_in_c326() {
        let mut doc = imported("waybill-fixture-x", vec![]);
        let file_item = doc.document_item();
        assert_eq!(file_item, json!({"cataloger": "waybill-fixture-x", "sha256": "0".repeat(64)}), "a file's item is unchanged");
        doc.plugin = Some("a".repeat(64));
        assert_eq!(
            doc.document_item(),
            json!({"cataloger": "waybill-fixture-x", "plugin": {"sha256": "a".repeat(64)}, "sha256": "0".repeat(64)})
        );
        assert_eq!(doc.reference(), file_item, "C325 is unchanged");
        let rows = (IMPORTED_DOCUMENTS_DOC.rows)(&vec![doc]);
        assert_eq!(rows[0].value[0]["plugin"]["sha256"], json!("a".repeat(64)));
    }

    #[test]
    fn s1959_check_unique_names_both() {
        let mut a = imported("waybill-fixture-x", vec![]);
        a.file = PathBuf::from("waybill-fixture-a.json");
        let mut b = imported("waybill-fixture-x", vec![]);
        b.file = PathBuf::from("waybill-fixture-plugin.sh");
        let e = format!("{:#}", check_unique(&[a.clone(), b]).unwrap_err());
        assert!(e.contains("waybill-fixture-a.json") && e.contains("waybill-fixture-plugin.sh") && e.contains("\"waybill-fixture-x\""), "{e}");
        assert!(check_unique(&[a]).is_ok());
    }

    // ----- Spec 1960 -----

    fn rel(from: &str, to: &str, kind: &str) -> Value {
        json!({"from": from, "to": to, "type": kind})
    }

    fn doc_with(section: &str, value: Value) -> Value {
        let mut d = doc_json("waybill-fixture-x", vec![entry_json("waybill-fixture-a")]);
        d[section] = value;
        d
    }

    fn read_ok(doc: &Value) -> ImportedDocument {
        let dir = tempfile::tempdir().unwrap();
        read_document(&write(dir.path(), "d.json", doc)).unwrap()
    }

    /// Spec 1961: a valid imported asset (contract `document.md`).
    fn crypto_asset() -> Value {
        json!({
            "id": "crypto/algorithm/sha-256@2.16.840.1.101.3.4.2.1",
            "asset_type": "algorithm",
            "name": "SHA-256",
            "crypto_properties": {"assetType": "algorithm", "algorithmProperties": {"primitive": "hash"}, "oid": "2.16.840.1.101.3.4.2.1"},
            "providers": ["pkg:generic/waybill-fixture-a@1.0.0"],
            "occurrences": [{"path": "src/main.go", "symbol": "crypto/sha256", "level": "used"}],
        })
    }

    #[test]
    fn s1961_a_crypto_asset_is_read() {
        let d = read_ok(&doc_with("crypto_assets", json!([crypto_asset()])));
        assert_eq!(d.crypto_assets.len(), 1);
        let a = &d.crypto_assets[0];
        assert_eq!(a.id, "crypto/algorithm/sha-256@2.16.840.1.101.3.4.2.1");
        assert_eq!(a.strongest(), Some(waybill_common::crypto::EvidenceLevel::Used));
        assert_eq!(a.providers, ["pkg:generic/waybill-fixture-a@1.0.0"]);
    }

    #[test]
    fn s1961_each_crypto_check_refuses_naming_the_item() {
        let with = |path: &str, value: Value| {
            let mut a = crypto_asset();
            let mut at = &mut a;
            let parts: Vec<&str> = path.split('.').collect();
            for part in &parts[..parts.len() - 1] {
                at = &mut at[*part];
            }
            at[parts[parts.len() - 1]] = value;
            a
        };
        let cases: Vec<(Value, &str)> = vec![
            (with("asset_type", json!("certificate")), "asset_type \"certificate\" is not algorithm or protocol"),
            (with("name", json!(" ")), "name is empty"),
            (with("crypto_properties", json!([])), "crypto_properties is not an object"),
            (with("crypto_properties.assetType", json!("protocol")), "crypto_properties.assetType must be \"algorithm\""),
            (with("crypto_properties.relatedCryptoMaterialProperties", json!({"type": "secret-key"})), "relatedCryptoMaterialProperties is refused"),
            (with("crypto_properties.algorithmProperties.value", json!("AAAA")), "holds a \"value\" field"),
            (with("id", json!("crypto/algorithm/sha256")), "id must be \"crypto/algorithm/sha-256@2.16.840.1.101.3.4.2.1\""),
            (with("providers", json!(["not a purl"])), "provider \"not a purl\""),
            (with("occurrences", json!([{"path": "/etc/x", "symbol": "s", "level": "used"}])), "occurrences[0] path \"/etc/x\": absolute"),
            (with("occurrences", json!([{"path": "../x", "symbol": "s", "level": "used"}])), "contains .."),
            (with("occurrences", json!([{"path": "x", "symbol": "s", "level": "called"}])), "level \"called\" is not one of imported, linked, used"),
        ];
        for (asset, reason) in cases {
            let e = refused(doc_with("crypto_assets", json!([crypto_asset(), asset])));
            assert!(e.contains("crypto_assets[1]") && e.contains(reason), "{reason}: {e}");
        }
        // An unknown field in an asset or an occurrence.
        let e = refused(doc_with("crypto_assets", json!([with("extra", json!(1))])));
        assert!(e.contains("extra"), "{e}");
        let e = refused(doc_with("crypto_assets", json!([with("occurrences", json!([{"path": "x", "symbol": "s", "level": "used", "value": "k"}]))])));
        assert!(e.contains("value"), "{e}");
    }

    #[test]
    fn s1960_relationships_are_read_for_every_kind() {
        let a = "pkg:generic/waybill-fixture-a@1.0.0";
        let b = "pkg:generic/waybill-fixture-b@1.0.0";
        for kind in RelationshipKind::ALL {
            let d = read_ok(&doc_with("relationships", json!([rel(a, b, kind.as_str())])));
            assert_eq!(d.relationships, [ImportedRelationship { from: a.into(), to: b.into(), kind }]);
            assert_eq!(RelationshipKind::of(&kind.to_type()), kind, "{kind:?} maps both ways");
        }
    }

    #[test]
    fn s1960_relationship_refusals_name_the_item() {
        let a = "pkg:generic/waybill-fixture-a@1.0.0";
        for (r, says) in [
            (rel("not a purl", a, "depends_on"), "relationships[1]: from \"not a purl\""),
            (rel(a, "also not", "depends_on"), "relationships[1]: to \"also not\""),
            (rel(a, a, "uses"), "relationships[1]: type \"uses\" is not one of depends_on, dev_depends_on"),
        ] {
            let e = refused(doc_with("relationships", json!([rel(a, a, "provides"), r])));
            assert!(e.contains(says), "{says}: {e}");
        }
        let e = refused(doc_with("relationships", json!([{"from": a, "to": a}])));
        assert!(e.contains("missing field") && e.contains("type"), "{e}");
    }

    #[test]
    fn s1960_claims() {
        let d = read_ok(&doc_with("claims", json!({"other": ["lib/x.so", "certs/y.crt"]})));
        assert_eq!(d.claims, ["lib/x.so", "certs/y.crt"]);
        let e = refused(doc_with("claims", json!({"os": ["var/lib/dpkg/status"]})));
        assert!(e.contains("claims.os is not empty") && e.contains("OS-package-database"), "{e}");
        for path in ["", "/abs", "../x", "a/../b", "outside-scan-root:x"] {
            let e = refused(doc_with("claims", json!({"other": ["ok", path]})));
            assert!(e.contains(&format!("claims.other[1] ({path:?})")), "{path:?}: {e}");
        }
    }

    #[test]
    fn s1960_fact_keys() {
        let d = read_ok(&doc_with(
            "facts",
            json!([{"id": "coverage", "value": {"n": 1}}, {"id": "waybill-fixture-x:note", "value": "v"}]),
        ));
        assert_eq!(
            d.facts,
            [("waybill-fixture-x:coverage", json!({"n": 1})), ("waybill-fixture-x:note", json!("v"))]
        );
        for (facts, says) in [
            (json!([{"id": "waybill:x", "value": 1}]), "facts[0] (\"waybill:x\"): waybill: keys are waybill's own"),
            (json!([{"id": "other:x", "value": 1}]), "facts[0] (\"other:x\"): a key's prefix must be the cataloger id"),
            (json!([{"id": "", "value": 1}]), "facts[0] (\"\"): the key is empty"),
            (json!([{"id": "waybill-fixture-x:", "value": 1}]), "the key is empty"),
            (
                json!([{"id": "x", "value": 1}, {"id": "waybill-fixture-x:x", "value": 2}]),
                "facts[1] (\"waybill-fixture-x:x\"): \"waybill-fixture-x:x\" is also facts[0]",
            ),
        ] {
            let e = refused(doc_with("facts", facts));
            assert!(e.contains(says), "{says}: {e}");
        }
    }

    #[test]
    fn s1960_the_schema_relationship_types_equal_the_kinds() {
        let schema: Value =
            serde_json::from_str(include_str!("../../../../docs/reference/cataloger-document.schema.json")).unwrap();
        let mut in_schema: Vec<&str> = schema["$defs"]["relationship"]["properties"]["type"]["enum"]
            .as_array()
            .expect("the schema's relationship type enum")
            .iter()
            .filter_map(Value::as_str)
            .collect();
        let mut kinds: Vec<&str> = RelationshipKind::ALL.iter().map(|k| k.as_str()).collect();
        in_schema.sort_unstable();
        kinds.sort_unstable();
        assert_eq!(in_schema, kinds);
    }

    fn with_parts(rels: Vec<ImportedRelationship>, claims: Vec<&str>, facts: Vec<(&'static str, Value)>) -> ImportedDocument {
        let mut d = imported("waybill-fixture-x", vec![entry_json("waybill-fixture-a")]);
        d.relationships = rels;
        d.claims = claims.into_iter().map(str::to_string).collect();
        d.facts = facts;
        d
    }

    #[test]
    fn s1960_the_cataloger_returns_relationships_claims_and_facts() {
        let dir = tempfile::tempdir().unwrap();
        let root = std::fs::canonicalize(dir.path()).unwrap();
        std::fs::create_dir_all(root.join("lib")).unwrap();
        std::fs::write(root.join("lib/x.so"), b"x").unwrap();
        let a = "pkg:generic/waybill-fixture-a@1.0.0".to_string();
        let doc = with_parts(
            vec![ImportedRelationship { from: a.clone(), to: a.clone(), kind: RelationshipKind::Provides }],
            vec!["lib/x.so", "lib/absent.so"],
            vec![("waybill-fixture-x:coverage", json!(1))],
        );
        let c = ImportedCataloger { doc: &doc };
        assert_eq!(c.claims(), ClaimKind::Imported);
        assert!(c.entries_last());
        let exclude = crate::scan_fs::package_db::exclude_path::ExclusionSet::default();
        let ctx = crate::scan_fs::catalog::for_resolved_phase(
            &root,
            &exclude,
            &crate::scan_fs::file_tier::FileTierOptions::OFF,
            &super::super::ResolvedSet::EMPTY,
        );
        let out = c.finalize(&ctx, &ReaderRegistration::no_walk(c.id())).unwrap();
        assert_eq!(out.relationships.len(), 1);
        let r = &out.relationships[0];
        assert_eq!(r.relationship_type, waybill_common::resolution::RelationshipType::Provides);
        assert_eq!(r.provenance.source, "cataloger:waybill-fixture-x");
        assert!(out.claims.holds(&root.join("lib/x.so")), "an existing claimed file is held");
        assert!(out.claims.paths.contains(&root.join("lib/absent.so")), "a missing path is kept");
        #[cfg(unix)]
        assert_eq!(out.claims.inodes.len(), 1, "the existing file's inode, only");
        assert_eq!(out.plugin_facts, [("waybill-fixture-x:coverage", json!(1))]);
        // Research R5: a path through a symlink is claimed in its resolved
        // form too.
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(root.join("lib"), root.join("link")).unwrap();
            let doc = with_parts(vec![], vec!["link/x.so"], vec![]);
            let c = ImportedCataloger { doc: &doc };
            let out = c.finalize(&ctx, &ReaderRegistration::no_walk(c.id())).unwrap();
            assert!(out.claims.paths.contains(&root.join("lib/x.so")), "{:?}", out.claims.paths);
            assert!(out.claims.paths.contains(&root.join("link/x.so")));
        }
        let none = imported("waybill-fixture-y", vec![]);
        assert_eq!(ImportedCataloger { doc: &none }.claims(), ClaimKind::None);
    }

    #[test]
    fn s1960_joining_keeps_drops_and_records() {
        use waybill_common::resolution::RelationshipType;
        let a = "pkg:generic/waybill-fixture-a@1.0.0";
        let b = "pkg:generic/waybill-fixture-b@1.0.0";
        let gone = "pkg:generic/waybill-fixture-gone@1.0.0";
        let docs = vec![with_parts(vec![], vec![], vec![]), imported("waybill-fixture-y", vec![])];
        let edge = |from: &str, to: &str, t: RelationshipType| waybill_common::resolution::Relationship {
            from: from.into(),
            to: to.into(),
            relationship_type: t,
            provenance: waybill_common::resolution::EnrichmentProvenance { source: "s".into(), data_type: "d".into() },
        };
        let components = [
            crate::scan_fs::catalog::testing::component("waybill-fixture-a"),
            crate::scan_fs::catalog::testing::component("waybill-fixture-b"),
        ];
        let mut relationships = vec![edge(a, b, RelationshipType::DependsOn)];
        let returned = vec![
            ("waybill-fixture-x", edge(a, b, RelationshipType::DependsOn)),
            ("waybill-fixture-y", edge(a, b, RelationshipType::DependsOn)),
            ("waybill-fixture-x", edge(a, b, RelationshipType::Provides)),
            ("waybill-fixture-x", edge(a, gone, RelationshipType::DependsOn)),
            ("waybill-fixture-x", edge(gone, b, RelationshipType::Provides)),
            ("built-in", edge(b, gone, RelationshipType::DependsOn)),
        ];
        let edges = join_relationships(returned, &components, &mut relationships, &docs);
        let pairs: Vec<(&str, &str, &RelationshipType)> =
            relationships.iter().map(|r| (r.from.as_str(), r.to.as_str(), &r.relationship_type)).collect();
        assert_eq!(pairs, [(a, b, &RelationshipType::DependsOn), (a, b, &RelationshipType::Provides)], "kept once each");
        let rec = |c: &str, f: &str, t: &str, k: &'static str| EdgeRecord { cataloger: c.into(), from: f.into(), to: t.into(), kind: k };
        assert_eq!(
            edges.kept,
            [
                rec("waybill-fixture-x", a, b, "depends_on"),
                rec("waybill-fixture-x", a, b, "provides"),
                rec("waybill-fixture-y", a, b, "depends_on"),
            ],
            "a duplicate is listed under each cataloger that supplied it"
        );
        assert_eq!(
            edges.dropped,
            [rec("waybill-fixture-x", a, gone, "depends_on"), rec("waybill-fixture-x", gone, b, "provides")],
            "a built-in cataloger's dropped edge is not recorded as imported"
        );
        let mut facts = super::super::facts::DocumentFacts::default();
        facts.insert(&IMPORTED_RELATIONSHIPS_DOC, edges);
        let keys: Vec<&str> = facts.rows(&IMPORTED_RELATIONSHIPS_DOC).iter().map(|r| r.key).collect();
        assert_eq!(keys, [IMPORTED_RELATIONSHIPS_KEY, IMPORTED_RELATIONSHIPS_DROPPED_KEY]);
        let mut only_kept = super::super::facts::DocumentFacts::default();
        only_kept.insert(&IMPORTED_RELATIONSHIPS_DOC, ImportedEdges { kept: vec![rec("x", a, b, "provides")], dropped: vec![] });
        let keys: Vec<&str> = only_kept.rows(&IMPORTED_RELATIONSHIPS_DOC).iter().map(|r| r.key).collect();
        assert_eq!(keys, [IMPORTED_RELATIONSHIPS_KEY], "an empty list writes no row");
    }

    #[test]
    fn s1960_plugin_fact_rows_are_sorted_across_documents() {
        let x = with_parts(vec![], vec![], vec![("waybill-fixture-x:z", json!(1)), ("waybill-fixture-x:a", json!("s"))]);
        let mut y = imported("waybill-fixture-y", vec![]);
        y.facts = vec![("waybill-fixture-y:m", json!({"k": true}))];
        let mut facts = super::super::facts::DocumentFacts::default();
        assert!(plugin_fact_rows(&facts).is_empty());
        facts.insert(&IMPORTED_DOCUMENTS_DOC, vec![y, x]);
        let rows: Vec<(&str, Value)> = plugin_fact_rows(&facts).into_iter().map(|r| (r.key, r.value)).collect();
        assert_eq!(
            rows,
            [("waybill-fixture-x:a", json!("s")), ("waybill-fixture-x:z", json!(1)), ("waybill-fixture-y:m", json!({"k": true}))]
        );
    }
}
