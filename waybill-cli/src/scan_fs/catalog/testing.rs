//! A synthetic cataloger for tests (spec 1689, US2).
//!
//! It matches files named `waybill-fixture.catalog` (or
//! `waybill-fixture-2.catalog` for the second identifier) through the
//! shared walker, and returns one entry per file found.
#![allow(clippy::unwrap_used)]

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use waybill_common::resolution::{
    EnrichmentProvenance, Relationship, RelationshipType, ResolutionEvidence, ResolutionTechnique,
    ResolvedComponent,
};
use waybill_common::types::purl::Purl;

use super::facts::{FactDecl, Rule, DECLARED_FACTS};
use super::inputs::{Input, InputDecl};
use super::{CatalogContext, CatalogError, CatalogOutput, Cataloger, CatalogerId, ClaimKind, PathClaims, Reason};
use crate::scan_fs::package_db::PackageDbEntry;
use crate::scan_fs::walk_registry::{globset_from_patterns, ReaderId, ReaderRegistration, SharedWalkerContext};

pub(crate) const ID_A: ReaderId = ReaderId::new("waybill-fixture-cataloger");
pub(crate) const ID_B: ReaderId = ReaderId::new("waybill-fixture-cataloger-2");
pub(crate) const FILE_A: &str = "waybill-fixture.catalog";
pub(crate) const FILE_B: &str = "waybill-fixture-2.catalog";
pub(crate) const ID_C: ReaderId = ReaderId::new("waybill-fixture-cataloger-3");
pub(crate) const FILE_C: &str = "waybill-fixture-3.catalog";

fn add(a: usize, b: usize) -> usize {
    a + b
}
fn count_json(v: &usize) -> serde_json::Value {
    serde_json::json!({ "count": v })
}
fn text_json(v: &String) -> serde_json::Value {
    serde_json::json!({ "text": v })
}

/// A synthetic fact whose values add.
pub(crate) static COUNT_FACT: FactDecl<usize> =
    FactDecl { id: "waybill-fixture-fact", rule: Rule::Combine(add), to_json: Some(count_json) };
/// A synthetic fact that keeps the first value.
pub(crate) static FIRST_FACT: FactDecl<String> =
    FactDecl { id: "waybill-fixture-first", rule: Rule::KeepFirst, to_json: Some(text_json) };
/// A synthetic fact whose every value is kept.
pub(crate) static ALL_FACT: FactDecl<String> =
    FactDecl { id: "waybill-fixture-all", rule: Rule::KeepAll, to_json: Some(text_json) };
/// A fact that is not in any declared list.
pub(crate) static UNDECLARED_FACT: FactDecl<usize> =
    FactDecl { id: "waybill-fixture-undeclared", rule: Rule::KeepFirst, to_json: Some(count_json) };

/// Spec 1693: an internal fact (no serialised form) one synthetic
/// cataloger produces and another reads.
pub(crate) static INPUT_FACT: FactDecl<String> =
    FactDecl { id: "waybill-fixture-input", rule: Rule::KeepFirst, to_json: None };

/// An input declaration for [`INPUT_FACT`] as `producer` returns it.
pub(crate) fn reads(producer: ReaderId) -> &'static [InputDecl] {
    Box::leak(Box::new([InputDecl { producer, fact: INPUT_FACT.id }]))
}

/// The production declarations plus the synthetic ones (not the
/// undeclared one).
pub(crate) fn test_facts() -> Vec<&'static str> {
    let mut all = DECLARED_FACTS.to_vec();
    all.extend([COUNT_FACT.id, FIRST_FACT.id, ALL_FACT.id, INPUT_FACT.id]);
    all
}

/// What the synthetic cataloger returns from `finalize`.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Behaviour {
    /// One entry per matched file.
    Entries,
    /// Entries, one resolved component with a relationship, and a claim on
    /// each matched file.
    EveryKind,
    /// Entries and the three synthetic facts: the count of matched files,
    /// and this cataloger's identifier twice.
    Facts,
    /// Entries and a fact no list declares.
    UndeclaredFact,
    /// A recoverable error, about the first matched file when there is one.
    Fail,
    /// A fatal error.
    FailFatal,
    /// `registration` returns an error.
    FailRegistration,
    /// Spec 1694: one entry pushed during the walk per matched file
    /// (`waybill-fixture-pushed`), then the entries `Entries` returns.
    PushesDuringWalk,
    /// Pushes during the walk, then fails recoverably.
    PushesThenFails,
    /// Pushes during the walk, then returns a fact no list declares.
    PushesThenUndeclaredFact,
    /// Spec 1696: entries, and an OS claim on each matched file.
    OsClaims,
    /// Spec 1698: entries (and the fact it produces, if any), and each
    /// matched file reported as a known gap.
    KnownGaps,
    /// Spec 1698: an undeclared fact and a known gap on each matched file.
    KnownGapsAndUndeclaredFact,
    /// Spec 1994: entries, and each matched file reported as a partial loss.
    PartialLosses,
    /// Spec 1696: entries, and a claim on each matched file of a kind the
    /// cataloger does not declare.
    UndeclaredClaims,
}

pub(crate) struct Synthetic {
    pub(crate) id: ReaderId,
    pub(crate) behaviour: Behaviour,
    /// Appended to on every `finalize`, so a test can read the order.
    pub(crate) order: Arc<Mutex<Vec<&'static str>>>,
    /// What `covers()` returns.
    pub(crate) covers: &'static [&'static str],
    /// Spec 1693: what `inputs()` returns. For each, `finalize` adds an
    /// entry named after the state it found (`saw-present-<value>`,
    /// `saw-not-produced`, `saw-unavailable`).
    pub(crate) inputs: &'static [InputDecl],
    /// Spec 1693: returned as [`INPUT_FACT`].
    pub(crate) produces: Option<&'static str>,
    /// Spec 1696: what `reads_claims()` returns. When set, `finalize`
    /// stores the claims it was handed in `seen_claims`.
    pub(crate) reads_claims: bool,
    /// Spec 1960: what `entries_last()` returns.
    pub(crate) entries_last: bool,
    /// The claims the last `finalize` was handed.
    pub(crate) seen_claims: Arc<Mutex<Option<PathClaims>>>,
    /// Spec 1699: the OS-only claims the last `finalize` was handed.
    pub(crate) seen_os_claims: Arc<Mutex<Option<PathClaims>>>,
    /// Spec 1960: the imported claims it was handed.
    pub(crate) seen_imported_claims: Arc<Mutex<Option<PathClaims>>>,
    /// Spec 1696: what `claims()` returns, when not what the behaviour
    /// implies (a cataloger that declares claims and fails).
    pub(crate) declares: Option<ClaimKind>,
}

/// A path outside any scan root that an [`Behaviour::OsClaims`] cataloger
/// also claims.
pub(crate) const OUTSIDE_CLAIM: &str = "/waybill-fixture-outside/owned";

impl Synthetic {
    pub(crate) fn new(id: ReaderId, behaviour: Behaviour) -> Self {
        Self {
            id,
            behaviour,
            order: Arc::default(),
            covers: &[],
            inputs: &[],
            produces: None,
            reads_claims: false,
            entries_last: false,
            seen_claims: Arc::default(),
            seen_os_claims: Arc::default(),
            seen_imported_claims: Arc::default(),
            declares: None,
        }
    }

    fn pushes(&self) -> bool {
        matches!(
            self.behaviour,
            Behaviour::PushesDuringWalk | Behaviour::PushesThenFails | Behaviour::PushesThenUndeclaredFact
        )
    }

    pub(crate) fn producing(mut self, value: &'static str) -> Self {
        self.produces = Some(value);
        self
    }

    pub(crate) fn reading(mut self, inputs: &'static [InputDecl]) -> Self {
        self.inputs = inputs;
        self
    }

    /// Spec 1696: `claims()` returns `kind` whatever the behaviour.
    pub(crate) fn declaring(mut self, kind: ClaimKind) -> Self {
        self.declares = Some(kind);
        self
    }

    /// Spec 1696: this cataloger reads the claims of those before it.
    pub(crate) fn reading_claims(mut self) -> Self {
        self.reads_claims = true;
        self
    }

    pub(crate) fn entries_last(mut self) -> Self {
        self.entries_last = true;
        self
    }

    pub(crate) fn covering(mut self, covers: &'static [&'static str]) -> Self {
        self.covers = covers;
        self
    }
}

fn record(id: ReaderId, path: &Path, ctx: &SharedWalkerContext<'_>) {
    if let Some(state) = ctx.state::<Mutex<Vec<PathBuf>>>(id) {
        state.lock().unwrap().push(path.to_path_buf());
    }
}

fn on_file_a(path: &Path, ctx: &SharedWalkerContext<'_>) {
    record(ID_A, path, ctx);
}

fn on_file_a_pushing(path: &Path, ctx: &SharedWalkerContext<'_>) {
    record(ID_A, path, ctx);
    ctx.push(ID_A, entry("waybill-fixture-pushed"));
}

fn on_file_b(path: &Path, ctx: &SharedWalkerContext<'_>) {
    record(ID_B, path, ctx);
}

fn on_file_c(path: &Path, ctx: &SharedWalkerContext<'_>) {
    record(ID_C, path, ctx);
    // Spec 1699: a synthetic cataloger standing in for the binary tier
    // matches the same files; only one of the two is ever registered.
    record(ReaderId::BINARY_TIER, path, ctx);
}

pub(crate) fn entry(name: &str) -> PackageDbEntry {
    PackageDbEntry {
        extra_source_paths: Vec::new(),
        depends_ecosystem: None,
        build_inclusion: None,
        purl: Purl::new(&format!("pkg:generic/{name}@1.0.0")).unwrap(),
        name: name.to_string(),
        version: "1.0.0".to_string(),
        arch: None,
        source_path: String::new(),
        depends: Vec::new(),
        maintainer: None,
        licenses: Vec::new(),
        lifecycle_scope: None,
        requirement_ranges: Vec::new(),
        source_type: None,
        buildinfo_status: None,
        evidence_kind: None,
        binary_class: None,
        binary_stripped: None,
        linkage_kind: None,
        detected_go: None,
        confidence: None,
        binary_packed: None,
        raw_version: None,
        parent_purl: None,
        npm_role: None,
        co_owned_by: None,
        hashes: Vec::new(),
        sbom_tier: Some(waybill_common::types::vocab::SbomTier::Source),
        shade_relocation: None,
        extra_annotations: Default::default(),
        binary_role: None,
    }
}

pub(crate) fn component(name: &str) -> ResolvedComponent {
    ResolvedComponent {
        purl: Purl::new(&format!("pkg:generic/{name}@1.0.0")).unwrap(),
        name: name.to_string(),
        version: "1.0.0".to_string(),
        evidence: ResolutionEvidence {
            technique: ResolutionTechnique::PackageDatabase,
            confidence: 0.85,
            source_connection_ids: Vec::new(),
            source_file_paths: Vec::new(),
            deps_dev_match: None,
            also: Vec::new(),
        },
        licenses: Vec::new(),
        concluded_licenses: Vec::new(),
        hashes: Vec::new(),
        supplier: None,
        cpes: Vec::new(),
        advisories: Vec::new(),
        occurrences: Vec::new(),
        lifecycle_scope: None,
        build_inclusion: None,
        artifact_presence: None,
        scope_evidence: None,
        requirement_ranges: Vec::new(),
        source_type: None,
        sbom_tier: None,
        buildinfo_status: None,
        evidence_kind: None,
        binary_class: None,
        binary_stripped: None,
        linkage_kind: None,
        detected_go: None,
        confidence: None,
        binary_packed: None,
        npm_role: None,
        raw_version: None,
        parent_purl: None,
        co_owned_by: None,
        shade_relocation: None,
        external_references: Vec::new(),
        extra_annotations: Default::default(),
        binary_role: None,
    }
}

pub(crate) fn relationship(from: &str, to: &str) -> Relationship {
    Relationship {
        from: from.to_string(),
        to: to.to_string(),
        relationship_type: RelationshipType::DependsOn,
        provenance: EnrichmentProvenance { source: "test".to_string(), data_type: "relationship".to_string() },
    }
}

impl Cataloger for Synthetic {
    fn id(&self) -> CatalogerId {
        self.id
    }

    fn tags(&self) -> &'static [crate::scan_fs::catalog::Tag] {
        &[]
    }

    fn covers(&self) -> &'static [&'static str] {
        self.covers
    }

    fn inputs(&self) -> &'static [InputDecl] {
        self.inputs
    }

    fn claims(&self) -> ClaimKind {
        if let Some(kind) = self.declares {
            return kind;
        }
        match self.behaviour {
            Behaviour::EveryKind => ClaimKind::Other,
            Behaviour::OsClaims => ClaimKind::Os,
            _ => ClaimKind::None,
        }
    }

    fn reads_claims(&self) -> bool {
        self.reads_claims
    }

    fn entries_last(&self) -> bool {
        self.entries_last
    }

    fn registration(&self, _ctx: &CatalogContext<'_>) -> anyhow::Result<ReaderRegistration> {
        if self.behaviour == Behaviour::FailRegistration {
            anyhow::bail!("waybill-fixture registration failure");
        }
        let (file, on_file): (&str, crate::scan_fs::walk_registry::FileCallback) =
            if self.id == ID_A && self.pushes() {
                (FILE_A, on_file_a_pushing)
            } else if self.id == ID_A {
                (FILE_A, on_file_a)
            } else if self.id == ID_B {
                (FILE_B, on_file_b)
            } else {
                (FILE_C, on_file_c)
            };
        Ok(ReaderRegistration {
            reader_id: self.id,
            patterns: globset_from_patterns(&[&format!("**/{file}")])?,
            state: Some(Arc::new(Mutex::new(Vec::<PathBuf>::new()))),
            on_file: Some(on_file),
            on_dir: None,
            descend_into: None,
        })
    }

    fn finalize(
        &self,
        ctx: &CatalogContext<'_>,
        registration: &ReaderRegistration,
    ) -> Result<CatalogOutput, CatalogError> {
        self.order.lock().unwrap().push(self.id.as_str());
        let mut found: Vec<PathBuf> = registration
            .state
            .as_ref()
            .and_then(|s| s.downcast_ref::<Mutex<Vec<PathBuf>>>())
            .map(|m| std::mem::take(&mut *m.lock().unwrap()))
            .unwrap_or_default();
        found.sort();
        *self.seen_claims.lock().unwrap() = Some(ctx.claims.clone());
        *self.seen_os_claims.lock().unwrap() = Some(ctx.os_claims.clone());
        *self.seen_imported_claims.lock().unwrap() = Some(ctx.imported_claims.clone());
        if matches!(self.behaviour, Behaviour::Fail | Behaviour::PushesThenFails) {
            let error = CatalogError::recoverable(Reason::UnsupportedLockfileVersion, "waybill-fixture failure");
            return Err(match found.first() {
                Some(path) => error.at(path),
                None => error,
            });
        }
        if self.behaviour == Behaviour::FailFatal {
            let source = std::io::Error::other("waybill-fixture fatal failure");
            return Err(CatalogError::fatal(Reason::UnsupportedLockfileVersion, &source));
        }
        let prefix = if self.id == ID_A {
            "waybill-fixture-a"
        } else if self.id == ID_B {
            "waybill-fixture-b"
        } else {
            "waybill-fixture-c"
        };
        // Returned in reverse name order, so a test can tell "the order
        // the cataloger returned" from a sort.
        let mut entries: Vec<PackageDbEntry> =
            (0..found.len()).rev().map(|i| entry(&format!("{prefix}-{i}"))).collect();
        for _ in self.inputs {
            entries.push(entry(&match ctx.inputs.get(&INPUT_FACT) {
                Input::Present(value) => format!("saw-present-{value}"),
                Input::NotProduced => "saw-not-produced".to_string(),
                Input::Unavailable => "saw-unavailable".to_string(),
            }));
        }
        let mut output = CatalogOutput::from_entries(entries);
        if let Some(value) = self.produces {
            output = output.with_fact(&INPUT_FACT, value.to_string());
        }
        if matches!(self.behaviour, Behaviour::KnownGaps | Behaviour::KnownGapsAndUndeclaredFact) {
            for path in &found {
                output = output.with_known_gap(super::KnownGap::UNSUPPORTED_LOCKFILE_VERSION, path);
            }
            if self.behaviour == Behaviour::KnownGaps {
                return Ok(output);
            }
        }
        if self.behaviour == Behaviour::PartialLosses {
            for path in &found {
                output = output.with_partial_loss(super::PartialLoss::UNREADABLE_ENTRY, path);
            }
            return Ok(output);
        }
        if self.behaviour == Behaviour::Facts {
            return Ok(output
                .with_fact(&COUNT_FACT, found.len())
                .with_fact(&FIRST_FACT, self.id.as_str().to_string())
                .with_fact(&ALL_FACT, self.id.as_str().to_string()));
        }
        if matches!(
            self.behaviour,
            Behaviour::UndeclaredFact | Behaviour::PushesThenUndeclaredFact | Behaviour::KnownGapsAndUndeclaredFact
        ) {
            return Ok(output.with_fact(&UNDECLARED_FACT, found.len()));
        }
        if matches!(self.behaviour, Behaviour::Entries | Behaviour::PushesDuringWalk) || found.is_empty() {
            return Ok(output);
        }
        if matches!(self.behaviour, Behaviour::OsClaims | Behaviour::UndeclaredClaims) {
            let mut claims = PathClaims::default();
            // By file identity too, as the OS-package readers claim: a
            // hard link to a matched file is then claimed with it.
            #[cfg(unix)]
            for path in &found {
                use std::os::unix::fs::MetadataExt;
                if let Ok(meta) = std::fs::metadata(path) {
                    claims.inodes.insert((meta.dev(), meta.ino()));
                }
            }
            claims.paths.extend(found);
            return Ok(match self.behaviour {
                Behaviour::OsClaims => {
                    claims.paths.insert(PathBuf::from(OUTSIDE_CLAIM));
                    output.with_os_claims(claims)
                }
                _ => output.with_claims(claims),
            });
        }
        let c = component("waybill-fixture-resolved");
        let r = relationship(c.purl.as_str(), "pkg:generic/waybill-fixture-a-0@1.0.0");
        let mut claims = PathClaims::default();
        claims.paths.extend(found);
        Ok(output.with_components(vec![c], vec![r]).with_claims(claims))
    }
}
