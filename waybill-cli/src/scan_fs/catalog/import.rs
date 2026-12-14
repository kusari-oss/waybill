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

use super::document::{CatalogDocument, Entry, Role, Status, COMPONENT_ROLE_KEY, MAIN_MODULE_ROLE, SCHEMA};
use super::{CatalogContext, CatalogError, CatalogOutput, Cataloger, CatalogerId, Tag};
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
    check(&doc).map_err(|problem| anyhow!("{label}: {problem}"))?;
    let id = ReaderId::new(Box::leak(doc.cataloger.into_boxed_str()));
    Ok(ImportedDocument { id, sha256, file: file.to_path_buf(), entries: doc.entries, plugin: None })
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

/// Ids an import may not take, because the id becomes its key prefix:
/// waybill's own namespace, and two that read as the formats' own.
const RESERVED_IDS: [&str; 3] = ["waybill", "cdx", "spdx"];

/// The checks after parsing (research R4). The message names what is
/// wrong and where; the caller adds the file.
fn check(doc: &CatalogDocument) -> Result<(), String> {
    // FR-010: entries only.
    let sections: [(&str, bool); 5] = [
        ("records", doc.records.is_empty()),
        ("components", doc.components.is_empty()),
        ("relationships", doc.relationships.is_empty()),
        ("claims", doc.claims.os.is_empty() && doc.claims.other.is_empty()),
        ("facts", doc.facts.is_empty()),
    ];
    if let Some((name, _)) = sections.iter().find(|(_, empty)| !empty) {
        return Err(format!("an imported document may hold only entries; {name} is not empty"));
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
    Ok(())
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
    if key.contains(':') {
        key.to_string()
    } else {
        format!("{}:{key}", id.as_str())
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
/// walk, no claims, no inputs; its entries reach the dispatcher like a
/// built-in reader's.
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

    fn finalize(&self, ctx: &CatalogContext<'_>, _registration: &ReaderRegistration) -> Result<CatalogOutput, CatalogError> {
        Ok(CatalogOutput::from_entries(self.doc.entries.iter().map(|e| to_entry(e, self.doc, ctx.root)).collect()))
    }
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
        for (section, value) in [
            ("records", json!([{"reason": "deselected"}])),
            ("components", json!([{}])),
            ("relationships", json!([{"from": "a", "to": "b", "relationship_type": "depends_on", "provenance": {"source": "waybill-fixture", "data_type": "x"}}])),
            ("claims", json!({"os": ["a"]})),
            ("facts", json!([{"id": "x", "value": 1}])),
        ] {
            let mut d = doc_json("waybill-fixture-x", vec![entry_json("waybill-fixture-a")]);
            d[section] = value;
            let dir = tempfile::tempdir().unwrap();
            let p = write(dir.path(), "waybill-fixture-doc.json", &d);
            match read_document(&p) {
                Err(e) => {
                    let e = format!("{e:#}");
                    assert!(e.contains(&format!("{section} is not empty")), "{section}: {e}");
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
}
