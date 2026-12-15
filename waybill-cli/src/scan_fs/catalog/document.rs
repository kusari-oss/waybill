//! Spec 1957 (#1485): one cataloger's output from one scan, as a versioned
//! document.
//!
//! The document is a wire format of its own, converted from a cataloger's
//! output at the dispatcher, so the internal types (`CatalogOutput`,
//! `PackageDbEntry`) stay free to change. It is captured as the cataloger
//! returned it, before any cross-reader pass (clarification 3), and holds
//! no host path: every path is relative to the scan root (`relative`).
//! Internal facts are left out, and internal annotation keys (spec 1955)
//! are held apart from an entry's annotations, as process state
//! (clarification 1).
//!
//! **Unstable.** The format may change until #453's first external
//! consumer; `SCHEMA` names each version.

use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use waybill_common::resolution::{BinaryRole, BuildInclusion, LifecycleScope, Relationship, RelationshipType};
use waybill_common::types::annotation_keys::{key_kind, KeyKind};
use waybill_common::types::hash::ContentHash;
use waybill_common::types::license::SpdxExpression;
use waybill_common::types::purl::Purl;
use waybill_common::types::vocab::{
    BinaryClass, BinaryPacked, BuildinfoStatus, Confidence, EvidenceKind, LinkageKind, SbomTier,
};

use super::failures::CatalogFailure;
use super::inputs::CatalogerStatus;
use super::CatalogOutput;
use crate::scan_fs::package_db::PackageDbEntry;

/// The format's name and version.
/// v1 (spec 1958): an entry's main-module role is a field, not an
/// annotation.
pub(crate) const SCHEMA: &str = "waybill-cataloger-document/v1";

/// What a path outside the scan root becomes, followed by its file name.
pub(crate) const OUTSIDE_ROOT: &str = "outside-scan-root:";

/// One cataloger's document.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct CatalogDocument {
    pub(crate) schema: String,
    pub(crate) waybill_version: String,
    pub(crate) cataloger: String,
    pub(crate) status: Status,
    /// Its C255 records: why it lost results, what it ran without, and its
    /// known gaps with their files.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) records: Vec<Record>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) entries: Vec<Entry>,
    /// `ResolvedComponent`s in their serde form, internal keys moved to
    /// `process_state`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) components: Vec<Value>,
    /// Spec 1960: relationships between package URLs.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) relationships: Vec<RelationshipDoc>,
    /// Spec 1961: cryptographic assets (contract `document.md`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) crypto_assets: Vec<CryptoAssetDoc>,
    #[serde(default, skip_serializing_if = "Claims::is_empty")]
    pub(crate) claims: Claims,
    /// Document facts, by id. Internal facts are not written.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) facts: Vec<FactRow>,
}

/// What became of the cataloger in this scan.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Status {
    Ran,
    /// Ran without the results of a cataloger that was lost.
    Degraded,
    /// Ran without the results of a cataloger the operator deselected.
    InputDeselected,
    Lost,
    Deselected,
    /// Not run, at an operator flag's request (`--no-package-db`,
    /// `--file-inventory=off`, no `--nix-closure`).
    KeptOut,
}

impl Status {
    /// Every status, for the schema test.
    #[cfg(test)]
    pub(crate) const ALL: [Status; 6] =
        [Status::Ran, Status::Degraded, Status::InputDeselected, Status::Lost, Status::Deselected, Status::KeptOut];

    pub(crate) fn of(status: CatalogerStatus) -> Status {
        match status {
            CatalogerStatus::Ran => Status::Ran,
            CatalogerStatus::Degraded => Status::Degraded,
            CatalogerStatus::DeselectedDegraded => Status::InputDeselected,
            CatalogerStatus::Lost => Status::Lost,
            CatalogerStatus::Deselected => Status::Deselected,
            CatalogerStatus::KeptOut => Status::KeptOut,
        }
    }

    #[cfg(test)]
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Status::Ran => "ran",
            Status::Degraded => "degraded",
            Status::InputDeselected => "input-deselected",
            Status::Lost => "lost",
            Status::Deselected => "deselected",
            Status::KeptOut => "kept-out",
        }
    }
}

/// One C255 record of this cataloger.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Record {
    pub(crate) reason: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) file: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) input: Option<String>,
}

/// Path claims, relative, without inode numbers.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Claims {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) os: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) other: Vec<String>,
}

impl Claims {
    fn is_empty(&self) -> bool {
        self.os.is_empty() && self.other.is_empty()
    }
}

/// Spec 1960 (research R7): a relationship. The ends are package URLs and
/// `type` one of [`RelationshipKind`]'s. All three are text here and checked
/// after parsing, so a refusal can name the item (research R10).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RelationshipDoc {
    pub(crate) from: String,
    pub(crate) to: String,
    #[serde(rename = "type")]
    pub(crate) kind: String,
}

/// Spec 1961: one cryptographic asset. Its type and each occurrence's level
/// are text, checked on import, so a refusal names the item.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct CryptoAssetDoc {
    pub(crate) id: String,
    pub(crate) asset_type: String,
    pub(crate) name: String,
    pub(crate) crypto_properties: Value,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) providers: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) occurrences: Vec<OccurrenceDoc>,
}

/// Spec 1961: where an asset was seen, and what that established.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct OccurrenceDoc {
    pub(crate) path: String,
    pub(crate) symbol: String,
    pub(crate) level: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) test_only: bool,
}

impl CryptoAssetDoc {
    pub(crate) fn of(a: &waybill_common::crypto::CryptoAsset) -> CryptoAssetDoc {
        CryptoAssetDoc {
            id: a.id.clone(),
            asset_type: a.asset_type.as_str().to_string(),
            name: a.name.clone(),
            crypto_properties: a.crypto_properties.clone(),
            providers: a.providers.clone(),
            occurrences: a
                .occurrences
                .iter()
                .map(|o| OccurrenceDoc {
                    path: o.path.clone(),
                    symbol: o.symbol.clone(),
                    level: o.level.as_str().to_string(),
                    test_only: o.test_only,
                })
                .collect(),
        }
    }
}

impl RelationshipDoc {
    pub(crate) fn of(r: &Relationship) -> RelationshipDoc {
        RelationshipDoc {
            from: r.from.clone(),
            to: r.to.clone(),
            kind: RelationshipKind::of(&r.relationship_type).as_str().to_string(),
        }
    }
}

/// Spec 1960 (research R7): the relationship types a document may hold.
/// Apart from waybill's `RelationshipType`, so a new internal type joins
/// the format only by a decision here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RelationshipKind {
    DependsOn,
    DevDependsOn,
    BuildDependsOn,
    TestDependsOn,
    OptionalDependsOn,
    Provides,
}

impl RelationshipKind {
    pub(crate) const ALL: [RelationshipKind; 6] = [
        RelationshipKind::DependsOn,
        RelationshipKind::DevDependsOn,
        RelationshipKind::BuildDependsOn,
        RelationshipKind::TestDependsOn,
        RelationshipKind::OptionalDependsOn,
        RelationshipKind::Provides,
    ];

    pub(crate) fn as_str(self) -> &'static str {
        match self {
            RelationshipKind::DependsOn => "depends_on",
            RelationshipKind::DevDependsOn => "dev_depends_on",
            RelationshipKind::BuildDependsOn => "build_depends_on",
            RelationshipKind::TestDependsOn => "test_depends_on",
            RelationshipKind::OptionalDependsOn => "optional_depends_on",
            RelationshipKind::Provides => "provides",
        }
    }

    pub(crate) fn parse(text: &str) -> Option<RelationshipKind> {
        RelationshipKind::ALL.into_iter().find(|k| k.as_str() == text)
    }

    pub(crate) fn of(t: &RelationshipType) -> RelationshipKind {
        match t {
            RelationshipType::DependsOn => RelationshipKind::DependsOn,
            RelationshipType::DevDependsOn => RelationshipKind::DevDependsOn,
            RelationshipType::BuildDependsOn => RelationshipKind::BuildDependsOn,
            RelationshipType::TestDependsOn => RelationshipKind::TestDependsOn,
            RelationshipType::OptionalDependsOn => RelationshipKind::OptionalDependsOn,
            RelationshipType::Provides => RelationshipKind::Provides,
        }
    }

    pub(crate) fn to_type(self) -> RelationshipType {
        match self {
            RelationshipKind::DependsOn => RelationshipType::DependsOn,
            RelationshipKind::DevDependsOn => RelationshipType::DevDependsOn,
            RelationshipKind::BuildDependsOn => RelationshipType::BuildDependsOn,
            RelationshipKind::TestDependsOn => RelationshipType::TestDependsOn,
            RelationshipKind::OptionalDependsOn => RelationshipType::OptionalDependsOn,
            RelationshipKind::Provides => RelationshipType::Provides,
        }
    }
}

/// A document fact (spec 1690), by id.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct FactRow {
    pub(crate) id: String,
    pub(crate) value: Value,
}

/// One thing a cataloger found, before resolution.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Entry {
    pub(crate) purl: Purl,
    pub(crate) name: String,
    pub(crate) version: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) arch: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) raw_version: Option<String>,
    pub(crate) source_path: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) extra_source_paths: Vec<String>,
    /// The dependency names it declared, unresolved; sorted, once each.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) depends: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) depends_ecosystem: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) requirement_ranges: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) lifecycle_scope: Option<LifecycleScope>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) build_inclusion: Option<BuildInclusion>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) maintainer: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) source_type: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) licenses: Vec<SpdxExpression>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) hashes: Vec<ContentHash>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) parent_purl: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) binary_role: Option<BinaryRole>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) sbom_tier: Option<SbomTier>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) evidence_kind: Option<EvidenceKind>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) confidence: Option<Confidence>,
    /// Spec 1958: `main-module` for a project's main module. waybill
    /// writes its own `waybill:component-role` from it; the dump writes it
    /// in place of that annotation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) role: Option<Role>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) binary: Option<BinaryFields>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) ecosystem: Option<EcosystemFields>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) annotations: BTreeMap<String, Value>,
    /// Spec 1955's internal keys: markers waybill's own passes read.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) process_state: BTreeMap<String, Value>,
}

/// An entry's role in its project (spec 1958). One value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Role {
    MainModule,
}

/// The annotation the role stands for, and its one value.
pub(crate) const COMPONENT_ROLE_KEY: &str = "waybill:component-role";
pub(crate) const MAIN_MODULE_ROLE: &str = "main-module";

/// Fields only a binary has.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct BinaryFields {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) binary_class: Option<BinaryClass>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) binary_stripped: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) linkage_kind: Option<LinkageKind>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) binary_packed: Option<BinaryPacked>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) buildinfo_status: Option<BuildinfoStatus>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) detected_go: Option<bool>,
}

/// Fields one ecosystem uses.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct EcosystemFields {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) npm_role: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) co_owned_by: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) shade_relocation: Option<bool>,
}

/// The spellings of the scan root a reader may have recorded: as given and
/// canonical.
pub(crate) struct Roots(Vec<PathBuf>);

impl Roots {
    pub(crate) fn of(root: &Path) -> Roots {
        let mut all = vec![root.to_path_buf()];
        if let Ok(real) = std::fs::canonicalize(root) {
            if real != root {
                all.push(real);
            }
        }
        // The longer first, so a root that is a prefix of another spelling
        // (macOS `/var` under `/private/var`) is not stripped half way.
        all.sort_by_key(|p| std::cmp::Reverse(p.as_os_str().len()));
        Roots(all)
    }
}

fn joined(path: &Path) -> String {
    path.components()
        .filter_map(|c| match c {
            Component::Normal(s) => Some(s.to_string_lossy().into_owned()),
            Component::ParentDir => Some("..".to_string()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("/")
}

/// `path` as the document writes it (research R4): relative to the scan
/// root with `/` separators (the root itself is `.`), inside a
/// `path+file://` marker too; an absolute path outside the root is
/// `outside-scan-root:<file name>`.
pub(crate) fn relative(path: &str, roots: &Roots) -> String {
    if let Some(inner) = path.strip_prefix("path+file://") {
        return format!("path+file://{}", relative(inner, roots));
    }
    if path.is_empty() {
        return String::new();
    }
    let p = Path::new(path);
    if !p.is_absolute() {
        return joined(p);
    }
    for root in &roots.0 {
        if let Ok(rest) = p.strip_prefix(root) {
            let rel = joined(rest);
            return if rel.is_empty() { ".".to_string() } else { rel };
        }
    }
    let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    format!("{OUTSIDE_ROOT}{name}")
}

/// A string inside an annotation value: a path rewritten by `relative`,
/// and the root removed from any other text that mentions it.
fn text(s: &str, roots: &Roots) -> String {
    if s.starts_with("path+file://") || Path::new(s).is_absolute() {
        return relative(s, roots);
    }
    let mut out = s.to_string();
    for root in &roots.0 {
        let prefix = format!("{}/", root.to_string_lossy());
        out = out.replace(&prefix, "");
    }
    out
}

fn rewrite(value: &Value, roots: &Roots) -> Value {
    match value {
        Value::String(s) => Value::String(text(s, roots)),
        Value::Array(a) => Value::Array(a.iter().map(|v| rewrite(v, roots)).collect()),
        Value::Object(o) => Value::Object(o.iter().map(|(k, v)| (k.clone(), rewrite(v, roots))).collect()),
        other => other.clone(),
    }
}

/// An annotation map split into catalogued and outside keys, and spec
/// 1955's internal keys.
fn split(map: &BTreeMap<String, Value>, roots: &Roots) -> (BTreeMap<String, Value>, BTreeMap<String, Value>) {
    let mut annotations = BTreeMap::new();
    let mut process_state = BTreeMap::new();
    for (key, value) in map {
        let target = if key_kind(key) == Some(KeyKind::Internal) { &mut process_state } else { &mut annotations };
        target.insert(key.clone(), rewrite(value, roots));
    }
    (annotations, process_state)
}

impl Entry {
    pub(crate) fn of(e: &PackageDbEntry, roots: &Roots) -> Entry {
        let (mut annotations, process_state) = split(&e.extra_annotations, roots);
        let role = match annotations.get(COMPONENT_ROLE_KEY) {
            Some(Value::String(v)) if v == MAIN_MODULE_ROLE => {
                annotations.remove(COMPONENT_ROLE_KEY);
                Some(Role::MainModule)
            }
            _ => None,
        };
        let mut depends = e.depends.clone();
        depends.sort();
        depends.dedup();
        let binary = BinaryFields {
            binary_class: e.binary_class,
            binary_stripped: e.binary_stripped,
            linkage_kind: e.linkage_kind,
            binary_packed: e.binary_packed,
            buildinfo_status: e.buildinfo_status,
            detected_go: e.detected_go,
        };
        let ecosystem = EcosystemFields {
            npm_role: e.npm_role.clone(),
            co_owned_by: e.co_owned_by.clone(),
            shade_relocation: e.shade_relocation,
        };
        Entry {
            purl: e.purl.clone(),
            name: e.name.clone(),
            version: e.version.clone(),
            arch: e.arch.clone(),
            raw_version: e.raw_version.clone(),
            source_path: relative(&e.source_path, roots),
            extra_source_paths: e.extra_source_paths.iter().map(|p| relative(p, roots)).collect(),
            depends,
            depends_ecosystem: e.depends_ecosystem.clone(),
            requirement_ranges: e.requirement_ranges.clone(),
            lifecycle_scope: e.lifecycle_scope,
            build_inclusion: e.build_inclusion,
            maintainer: e.maintainer.clone(),
            source_type: e.source_type.clone(),
            licenses: e.licenses.clone(),
            hashes: e.hashes.clone(),
            parent_purl: e.parent_purl.clone(),
            binary_role: e.binary_role,
            sbom_tier: e.sbom_tier,
            evidence_kind: e.evidence_kind,
            confidence: e.confidence,
            role,
            binary: (binary != BinaryFields::default()).then_some(binary),
            ecosystem: (ecosystem != EcosystemFields::default()).then_some(ecosystem),
            annotations,
            process_state,
        }
    }

    fn sort_key(&self) -> (String, String, String, String) {
        (self.purl.as_str().to_string(), self.source_path.clone(), self.name.clone(), self.version.clone())
    }
}

/// What a cataloger returned, captured before its claims and gaps are
/// folded into the scan (research R1).
pub(crate) struct Captured {
    entries: Vec<Entry>,
    components: Vec<Value>,
    relationships: Vec<RelationshipDoc>,
    crypto_assets: Vec<CryptoAssetDoc>,
    claims: Claims,
    facts: Vec<FactRow>,
}

fn sorted_paths(paths: impl Iterator<Item = PathBuf>, roots: &Roots) -> Vec<String> {
    let mut out: Vec<String> = paths.map(|p| relative(&p.to_string_lossy(), roots)).collect();
    out.sort();
    out.dedup();
    out
}

impl Captured {
    pub(crate) fn of(output: &CatalogOutput, roots: &Roots) -> Captured {
        let mut entries: Vec<Entry> = output.entries.iter().map(|e| Entry::of(e, roots)).collect();
        entries.sort_by_key(Entry::sort_key);
        let mut components: Vec<Value> = output
            .components
            .iter()
            .filter_map(|c| serde_json::to_value(c).ok())
            .map(|mut v| {
                if let Some(map) = v.get_mut("extra_annotations").and_then(Value::as_object_mut) {
                    let internal: Vec<String> =
                        map.keys().filter(|k| key_kind(k) == Some(KeyKind::Internal)).cloned().collect();
                    let moved: serde_json::Map<String, Value> =
                        internal.into_iter().filter_map(|k| map.remove(&k).map(|val| (k, val))).collect();
                    if !moved.is_empty() {
                        v["process_state"] = Value::Object(moved);
                    }
                }
                v
            })
            .collect();
        components.sort_by_key(|c| c["purl"].as_str().unwrap_or_default().to_string());
        let mut relationships: Vec<RelationshipDoc> = output.relationships.iter().map(RelationshipDoc::of).collect();
        relationships.sort_by(|a, b| (&a.from, &a.to, &a.kind).cmp(&(&b.from, &b.to, &b.kind)));
        let mut crypto_assets: Vec<CryptoAssetDoc> = output.crypto_assets.iter().map(CryptoAssetDoc::of).collect();
        crypto_assets.sort_by(|a, b| a.id.cmp(&b.id));
        let mut facts: Vec<FactRow> = output
            .facts
            .iter()
            .filter_map(|f| f.json.clone().map(|value| FactRow { id: f.id.to_string(), value }))
            // Spec 1960 (research R9): an import's own facts, by their keys.
            .chain(output.plugin_facts.iter().map(|(key, value)| FactRow { id: key.to_string(), value: value.clone() }))
            .collect();
        facts.sort_by(|a, b| a.id.cmp(&b.id));
        Captured {
            entries,
            components,
            relationships,
            crypto_assets,
            claims: Claims {
                os: sorted_paths(output.os_claims.paths.iter().cloned(), roots),
                other: sorted_paths(output.claims.paths.iter().cloned(), roots),
            },
            facts,
        }
    }
}

/// The document of cataloger `id`, from its final status, its C255
/// records, and what it returned if it ran.
pub(crate) fn document(
    id: &str,
    status: CatalogerStatus,
    failures: &[CatalogFailure],
    captured: Option<Captured>,
) -> CatalogDocument {
    let mut mine: Vec<&CatalogFailure> = failures.iter().filter(|f| f.cataloger == id).collect();
    mine.sort_by(|a, b| (a.reason.wire(), &a.file, a.input).cmp(&(b.reason.wire(), &b.file, b.input)));
    mine.dedup_by(|a, b| (a.reason, &a.file, a.input) == (b.reason, &b.file, b.input));
    let records = mine
        .into_iter()
        .map(|f| Record { reason: f.reason.wire().to_string(), file: f.file.clone(), input: f.input.map(str::to_string) })
        .collect();
    let c = captured.unwrap_or(Captured {
        entries: Vec::new(),
        components: Vec::new(),
        relationships: Vec::new(),
        crypto_assets: Vec::new(),
        claims: Claims::default(),
        facts: Vec::new(),
    });
    CatalogDocument {
        schema: SCHEMA.to_string(),
        waybill_version: crate::version::stated().to_string(),
        cataloger: id.to_string(),
        status: Status::of(status),
        records,
        entries: c.entries,
        components: c.components,
        relationships: c.relationships,
        crypto_assets: c.crypto_assets,
        claims: c.claims,
        facts: c.facts,
    }
}

/// Where a scan asked to dump collects its documents.
#[derive(Default)]
pub(crate) struct DumpSink(Mutex<Vec<CatalogDocument>>);

impl DumpSink {
    pub(crate) fn push(&self, document: CatalogDocument) {
        if let Ok(mut all) = self.0.lock() {
            all.push(document);
        }
    }

    /// Whether `id` has a document yet.
    pub(crate) fn has(&self, id: &str) -> bool {
        self.0.lock().map(|all| all.iter().any(|d| d.cataloger == id)).unwrap_or(false)
    }

    /// Every document so far, by cataloger, leaving none behind.
    pub(crate) fn take(&self) -> Vec<CatalogDocument> {
        let mut all = self.0.lock().map(|mut all| std::mem::take(&mut *all)).unwrap_or_default();
        all.sort_by(|a, b| a.cataloger.cmp(&b.cataloger));
        all
    }
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;
    use crate::scan_fs::catalog::testing::entry;
    use serde_json::json;

    fn roots(dir: &Path) -> Roots {
        Roots::of(dir)
    }

    /// Spec 1958 (FR-023): v1. The dump writes a main module's role as a
    /// field, and only that role.
    #[test]
    fn s1958_the_dump_writes_the_main_module_role_as_a_field() {
        let dir = tempfile::tempdir().unwrap();
        let r = roots(dir.path());
        let mut e = entry("waybill-fixture-a");
        e.extra_annotations.insert("waybill:component-role".into(), json!("main-module"));
        let main = Entry::of(&e, &r);
        assert_eq!(main.role, Some(Role::MainModule));
        assert!(!main.annotations.contains_key("waybill:component-role"));
        let text = serde_json::to_value(&main).unwrap();
        assert_eq!(text["role"], json!("main-module"));

        for other in ["workspace-root", "build-tool"] {
            e.extra_annotations.insert("waybill:component-role".into(), json!(other));
            let kept = Entry::of(&e, &r);
            assert_eq!(kept.role, None, "{other}");
            assert_eq!(kept.annotations.get("waybill:component-role"), Some(&json!(other)));
        }
        e.extra_annotations.remove("waybill:component-role");
        let none = serde_json::to_value(Entry::of(&e, &r)).unwrap();
        assert!(none.get("role").is_none());
        assert_eq!(SCHEMA, "waybill-cataloger-document/v1");
    }

    #[test]
    fn s1958_a_role_is_main_module_or_nothing() {
        assert_eq!(serde_json::from_value::<Role>(json!("main-module")).unwrap(), Role::MainModule);
        assert!(serde_json::from_value::<Role>(json!("workspace-root")).is_err());
    }

    /// FR-004: a field the format does not define is refused at every level.
    #[test]
    fn s1958_an_unknown_field_is_refused_at_every_level() {
        let entry = json!({"purl": "pkg:generic/waybill-fixture-a@1", "name": "waybill-fixture-a", "version": "1", "source_path": "a"});
        let doc = |entry: Value| {
            json!({"schema": SCHEMA, "waybill_version": "0", "cataloger": "waybill-fixture-x", "status": "ran", "entries": [entry]})
        };
        assert!(serde_json::from_value::<CatalogDocument>(doc(entry.clone())).is_ok(), "control");
        let mut cases: Vec<(&str, Value)> = Vec::new();
        let mut top = doc(entry.clone());
        top["waybill-fixture-extra"] = json!(1);
        cases.push(("document", top));
        let mut e = entry.clone();
        e["waybill-fixture-extra"] = json!(1);
        cases.push(("entry", doc(e)));
        let mut e = entry.clone();
        e["binary"] = json!({"binary_class": "elf", "waybill-fixture-extra": 1});
        cases.push(("binary", doc(e)));
        let mut e = entry.clone();
        e["ecosystem"] = json!({"npm_role": "dev", "waybill-fixture-extra": 1});
        cases.push(("ecosystem", doc(e)));
        let mut d = doc(entry.clone());
        d["records"] = json!([{"reason": "deselected", "waybill-fixture-extra": 1}]);
        cases.push(("record", d));
        let mut d = doc(entry.clone());
        d["claims"] = json!({"os": ["a"], "waybill-fixture-extra": []});
        cases.push(("claims", d));
        let mut d = doc(entry);
        d["facts"] = json!([{"id": "x", "value": 1, "waybill-fixture-extra": 1}]);
        cases.push(("fact", d));
        for (level, value) in cases {
            let err = serde_json::from_value::<CatalogDocument>(value).unwrap_err().to_string();
            assert!(err.contains("unknown field"), "{level}: {err}");
        }
    }

    #[test]
    fn s1957_relative_paths() {
        let dir = tempfile::tempdir().unwrap();
        let real = std::fs::canonicalize(dir.path()).unwrap();
        let r = roots(dir.path());
        let under = real.join("var/lib/dpkg/status");
        assert_eq!(relative(&under.to_string_lossy(), &r), "var/lib/dpkg/status");
        let given = dir.path().join("Cargo.lock");
        assert_eq!(relative(&given.to_string_lossy(), &r), "Cargo.lock");
        assert_eq!(relative(&real.to_string_lossy(), &r), ".");
        assert_eq!(relative(&format!("path+file://{}", real.join("crates/a").display()), &r), "path+file://crates/a");
        assert_eq!(relative(&format!("path+file://{}", real.display()), &r), "path+file://.");
        assert_eq!(relative("/opt/elsewhere/cache/mod.go", &r), "outside-scan-root:mod.go");
        assert_eq!(relative("already/relative.txt", &r), "already/relative.txt");
        assert_eq!(relative("", &r), "");
    }

    #[cfg(windows)]
    #[test]
    fn s1957_relative_paths_use_forward_slashes() {
        let r = Roots(vec![PathBuf::from(r"C:\scan")]);
        assert_eq!(relative(r"C:\scan\a\b.txt", &r), "a/b.txt");
    }

    #[test]
    fn s1957_an_entry_groups_its_fields() {
        let dir = tempfile::tempdir().unwrap();
        let r = roots(dir.path());
        let real = std::fs::canonicalize(dir.path()).unwrap();
        let mut e = entry("waybill-fixture-a");
        e.source_path = real.join("Cargo.lock").to_string_lossy().into_owned();
        e.depends = vec!["b".into(), "a".into(), "b".into()];
        e.extra_annotations.insert("waybill:manifest-dir".into(), json!(format!("path+file://{}", real.display())));
        e.extra_annotations.insert("waybill:source-files".into(), json!([real.join("Cargo.lock").to_string_lossy()]));
        e.extra_annotations.insert("acme_corp_owner".into(), json!("Bill"));
        let plain = Entry::of(&e, &r);
        assert_eq!(plain.source_path, "Cargo.lock");
        assert_eq!(plain.depends, ["a", "b"]);
        assert!(plain.binary.is_none() && plain.ecosystem.is_none());
        assert_eq!(plain.process_state.get("waybill:manifest-dir"), Some(&json!("path+file://.")));
        assert!(!plain.annotations.contains_key("waybill:manifest-dir"));
        assert_eq!(plain.annotations.get("waybill:source-files"), Some(&json!(["Cargo.lock"])));
        assert_eq!(plain.annotations.get("acme_corp_owner"), Some(&json!("Bill")));
        let text = serde_json::to_string(&plain).unwrap();
        assert!(!text.contains("\"binary\"") && !text.contains("\"ecosystem\""), "{text}");

        e.binary_class = Some(BinaryClass::Elf);
        e.npm_role = Some("dev".into());
        let grouped = Entry::of(&e, &r);
        assert_eq!(grouped.binary.as_ref().and_then(|b| b.binary_class), Some(BinaryClass::Elf));
        assert_eq!(grouped.ecosystem.as_ref().and_then(|x| x.npm_role.as_deref()), Some("dev"));
    }

    #[test]
    fn s1957_a_document_is_ordered_and_holds_no_host_path() {
        let dir = tempfile::tempdir().unwrap();
        let r = roots(dir.path());
        let real = std::fs::canonicalize(dir.path()).unwrap();
        let mut b = entry("waybill-fixture-b");
        b.source_path = real.join("b").to_string_lossy().into_owned();
        let mut a = entry("waybill-fixture-a");
        a.source_path = real.join("a").to_string_lossy().into_owned();
        let mut output = CatalogOutput::from_entries(vec![b, a]);
        output.claims.paths.insert(real.join("z/claimed"));
        output.claims.paths.insert(real.join("a/claimed"));
        output.os_claims.paths.insert(real.join("var/lib/dpkg/status"));
        #[cfg(unix)]
        output.claims.inodes.insert((1, 2));
        output.facts.push(crate::scan_fs::catalog::facts::Fact {
            id: "waybill-fixture:internal",
            value: Box::new(()),
            json: None,
        });
        output.facts.push(crate::scan_fs::catalog::facts::Fact {
            id: "waybill-fixture:document",
            value: Box::new(()),
            json: Some(json!({"n": 1})),
        });
        let doc = document("cargo", CatalogerStatus::Ran, &[], Some(Captured::of(&output, &r)));
        let names: Vec<&str> = doc.entries.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, ["waybill-fixture-a", "waybill-fixture-b"]);
        assert_eq!(doc.claims.other, ["a/claimed", "z/claimed"]);
        assert_eq!(doc.claims.os, ["var/lib/dpkg/status"]);
        assert_eq!(doc.facts, [FactRow { id: "waybill-fixture:document".into(), value: json!({"n": 1}) }]);
        let text = serde_json::to_string(&doc).unwrap();
        assert!(!text.contains(&real.to_string_lossy().to_string()), "{text}");
        assert!(!text.contains(&dir.path().to_string_lossy().to_string()), "{text}");
        assert!(!text.contains("inode"), "{text}");
        assert_eq!(doc.status, Status::Ran);
        assert_eq!(doc.schema, SCHEMA);
    }

    #[test]
    fn s1957_a_cataloger_that_did_not_run_has_its_status_and_records_only() {
        use crate::scan_fs::catalog::Reason;
        let failures = [
            CatalogFailure { cataloger: "npm", reason: Reason::Deselected, file: None, input: None, ecosystems: vec![] },
            // Another cataloger's record, distinct from npm's so the
            // de-duplication cannot fold it into npm's own.
            CatalogFailure {
                cataloger: "cargo",
                reason: Reason::Deselected,
                file: Some("rs/Cargo.lock".into()),
                input: None,
                ecosystems: vec![],
            },
        ];
        let doc = document("npm", CatalogerStatus::Deselected, &failures, None);
        assert_eq!(doc.records, [Record { reason: "deselected".into(), file: None, input: None }]);
        let v = serde_json::to_value(&doc).unwrap();
        let keys: Vec<&str> = v.as_object().unwrap().keys().map(String::as_str).collect();
        assert_eq!(keys, ["cataloger", "records", "schema", "status", "waybill_version"]);
        assert_eq!(v["status"], "deselected");
    }

    #[test]
    fn s1957_each_status_has_its_text() {
        for (status, text) in [
            (CatalogerStatus::Ran, "ran"),
            (CatalogerStatus::Degraded, "degraded"),
            (CatalogerStatus::DeselectedDegraded, "input-deselected"),
            (CatalogerStatus::Lost, "lost"),
            (CatalogerStatus::Deselected, "deselected"),
            (CatalogerStatus::KeptOut, "kept-out"),
        ] {
            let s = Status::of(status);
            assert_eq!(s.as_str(), text);
            assert_eq!(serde_json::to_value(s).unwrap(), json!(text));
        }
    }

    /// T012: the schema's closed lists are the types' values, in both
    /// directions.
    #[test]
    fn s1957_the_schema_enumerations_equal_the_types() {
        use std::collections::BTreeSet;
        use waybill_common::types::vocab::*;
        let raw = std::fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../docs/reference/cataloger-document.schema.json"),
        )
        .unwrap();
        let schema: Value = serde_json::from_str(&raw).unwrap();
        let listed = |pointer: &str| -> BTreeSet<String> {
            schema
                .pointer(pointer)
                .and_then(Value::as_array)
                .unwrap_or_else(|| panic!("no enumeration at {pointer}"))
                .iter()
                .map(|v| v.as_str().unwrap().to_string())
                .collect()
        };
        let texts = |t: &[&str]| -> BTreeSet<String> { t.iter().map(|s| s.to_string()).collect() };
        let cases: [(&str, BTreeSet<String>); 11] = [
            ("/$defs/entry/properties/role/enum", texts(&["main-module"])),
            (
                "/$defs/crypto_asset/properties/asset_type/enum",
                waybill_common::crypto::AssetType::ALL.iter().map(|t| t.as_str().to_string()).collect(),
            ),
            (
                "/$defs/crypto_occurrence/properties/level/enum",
                waybill_common::crypto::EvidenceLevel::ALL.iter().map(|l| l.as_str().to_string()).collect(),
            ),
            ("/properties/status/enum", Status::ALL.iter().map(|s| s.as_str().to_string()).collect()),
            ("/$defs/entry/properties/sbom_tier/enum", texts(SbomTier::TEXTS)),
            ("/$defs/entry/properties/evidence_kind/enum", texts(EvidenceKind::TEXTS)),
            ("/$defs/entry/properties/confidence/enum", texts(Confidence::TEXTS)),
            ("/$defs/binary/properties/binary_class/enum", texts(BinaryClass::TEXTS)),
            ("/$defs/binary/properties/linkage_kind/enum", texts(LinkageKind::TEXTS)),
            ("/$defs/binary/properties/binary_packed/enum", texts(BinaryPacked::TEXTS)),
            ("/$defs/binary/properties/buildinfo_status/enum", texts(BuildinfoStatus::TEXTS)),
        ];
        for (pointer, values) in cases {
            assert_eq!(listed(pointer), values, "{pointer}");
        }
    }

    #[test]
    fn s1957_a_components_internal_keys_are_process_state() {
        let dir = tempfile::tempdir().unwrap();
        let r = roots(dir.path());
        let mut c = crate::scan_fs::catalog::testing::component("waybill-fixture-c");
        c.extra_annotations.insert("waybill:is-workspace-root".into(), json!(true));
        c.extra_annotations.insert("waybill:source-files".into(), json!(["x"]));
        let output = CatalogOutput::default().with_components(vec![c], vec![]);
        let doc = document("cargo", CatalogerStatus::Ran, &[], Some(Captured::of(&output, &r)));
        let comp = &doc.components[0];
        assert_eq!(comp["process_state"]["waybill:is-workspace-root"], json!(true));
        assert!(comp["extra_annotations"].get("waybill:is-workspace-root").is_none());
        assert_eq!(comp["extra_annotations"]["waybill:source-files"], json!(["x"]));
    }
}
