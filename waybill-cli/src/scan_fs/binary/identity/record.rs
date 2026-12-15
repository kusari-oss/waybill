//! Spec 1962 (FR-012, FR-017): what a document records about the identity
//! data it used.
//!
//! - **C332** `waybill:identity-corpus` (document): the corpus commit, its
//!   date and where it came from, the local sources layered over it, and
//!   any entry skipped. CycloneDX also names the corpus natively, as a
//!   `data` component in `metadata.tools`.
//! - **C333** `waybill:identity-source` (component): `local:<12-hex>` on a
//!   component a local source's entry identified. CycloneDX carries it
//!   natively, as that source's `data` tool component in the component's
//!   `evidence.identity[].tools`; the SPDX formats carry the annotation.
//!
//! None of it is written in a debug build run with the placeholder switch
//! (spec 1691), so a refreshed snapshot changes no committed baseline
//! (clarify, research R11).

use serde_json::{json, Value};

use super::{IdentityCatalog, Skipped, SourceReport};
use crate::scan_fs::catalog::facts::{Across, DocumentFact, Row};

/// C332's key.
pub const CORPUS_KEY: &str = "waybill:identity-corpus";

/// C333's key.
pub const SOURCE_KEY: &str = "waybill:identity-source";

/// The corpus repository, as CycloneDX's `data` component names it.
pub const CORPUS_REPOSITORY: &str = "https://github.com/kusari-sandbox/waybill-fingerprints";

/// Where the corpus in use came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    /// The snapshot this release embeds.
    Embedded,
    /// What `waybill corpus update` fetched.
    Cache,
    /// The commit `--corpus-rev` named.
    Rev,
}

impl Origin {
    pub fn as_str(self) -> &'static str {
        match self {
            Origin::Embedded => "embedded",
            Origin::Cache => "cache",
            Origin::Rev => "rev",
        }
    }
}

/// The corpus in use: its commit, the commit's date, and its origin.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CorpusInfo {
    pub commit: String,
    pub date: Option<String>,
    pub origin: Origin,
}

impl Default for CorpusInfo {
    fn default() -> Self {
        CorpusInfo { commit: "unpinned".into(), date: None, origin: Origin::Embedded }
    }
}

/// C332's value (data-model "CorpusRecord").
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CorpusRecord {
    pub info: CorpusInfo,
    pub sources: Vec<SourceReport>,
    pub skipped: Vec<Skipped>,
}

/// A local source's 12-hex digest, without its `local:` prefix.
fn digest(source: &str) -> &str {
    source.strip_prefix("local:").unwrap_or(source)
}

impl CorpusRecord {
    pub fn of(catalog: &IdentityCatalog) -> CorpusRecord {
        CorpusRecord {
            info: catalog.corpus().clone(),
            sources: catalog.sources().to_vec(),
            skipped: catalog.skipped().to_vec(),
        }
    }

    /// `{commit, date?, origin, sources?, skipped?}`; the empty lists and
    /// an unknown date are left out.
    pub fn to_json(&self) -> Value {
        let mut j = json!({"commit": self.info.commit, "origin": self.info.origin.as_str()});
        if let Some(d) = &self.info.date {
            j["date"] = json!(d);
        }
        if !self.sources.is_empty() {
            j["sources"] = Value::Array(
                self.sources
                    .iter()
                    .map(|s| json!({"digest": digest(&s.source), "added": s.added, "overrides": s.overrides}))
                    .collect(),
            );
        }
        if !self.skipped.is_empty() {
            j["skipped"] = Value::Array(
                self.skipped
                    .iter()
                    .map(|s| json!({"slug": s.slug, "source": digest(&s.source), "reason": s.reason}))
                    .collect(),
            );
        }
        j
    }

    /// CycloneDX's `data` tool components (contract `output.md`): the
    /// corpus, then one per local source, in layering order.
    pub fn tool_components(&self) -> Vec<Value> {
        let mut out = vec![json!({
            "type": "data",
            "name": "waybill-fingerprints",
            "version": self.info.commit,
            "data": [{"type": "dataset", "name": "waybill identity corpus"}],
            "externalReferences": [{"type": "vcs", "url": CORPUS_REPOSITORY}],
        })];
        for s in &self.sources {
            out.push(json!({
                "type": "data",
                "bom-ref": source_bom_ref(&s.source),
                "name": "waybill identity source",
                "version": s.source,
                "data": [{"type": "dataset", "name": "local identity entries"}],
            }));
        }
        out
    }
}

/// The bom-ref of a local source's `data` tool component.
pub fn source_bom_ref(source: &str) -> String {
    format!("identity-source-{}", digest(source))
}

/// Whether this run writes the records: every build, except a debug build
/// run with the placeholder switch (spec 1691's gate).
pub fn recording() -> bool {
    crate::version::stated() != crate::version::PLACEHOLDER
}

/// C332, a document fact. Not merged out of an archive member: the scan
/// command inserts it once, for the scan.
pub(crate) static CORPUS_DOC: DocumentFact<CorpusRecord> = DocumentFact {
    id: "identity-corpus",
    keys: &[CORPUS_KEY],
    rows: |r| vec![Row::new(CORPUS_KEY, r.to_json())],
    across: Across::ParentOnly,
    rebase: None,
};

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;

    fn record() -> CorpusRecord {
        CorpusRecord {
            info: CorpusInfo { commit: "a".repeat(40), date: Some("2026-12-15T00:00:00Z".into()), origin: Origin::Cache },
            sources: vec![SourceReport {
                source: "local:0123456789ab".into(),
                added: vec!["waybill-fixture-lib".into()],
                overrides: vec!["zlib".into()],
            }],
            skipped: vec![Skipped { slug: "waybill-fixture-next".into(), source: "corpus".into(), reason: "unknown-grammar" }],
        }
    }

    #[test]
    fn s1962_the_record_has_the_data_model_shape() {
        assert_eq!(
            record().to_json(),
            json!({
                "commit": "a".repeat(40),
                "date": "2026-12-15T00:00:00Z",
                "origin": "cache",
                "sources": [{"digest": "0123456789ab", "added": ["waybill-fixture-lib"], "overrides": ["zlib"]}],
                "skipped": [{"slug": "waybill-fixture-next", "source": "corpus", "reason": "unknown-grammar"}],
            })
        );
        let bare = CorpusRecord { info: CorpusInfo::default(), sources: Vec::new(), skipped: Vec::new() };
        assert_eq!(bare.to_json(), json!({"commit": "unpinned", "origin": "embedded"}));
    }

    #[test]
    fn s1962_tool_components_name_the_corpus_and_each_source() {
        let t = record().tool_components();
        assert_eq!(t.len(), 2);
        assert_eq!((t[0]["type"].as_str(), t[0]["version"].as_str()), (Some("data"), Some("a".repeat(40).as_str())));
        assert_eq!(t[0]["externalReferences"][0]["url"], CORPUS_REPOSITORY);
        assert_eq!(t[1]["bom-ref"], "identity-source-0123456789ab");
        assert_eq!(t[1]["version"], "local:0123456789ab");
    }
}
