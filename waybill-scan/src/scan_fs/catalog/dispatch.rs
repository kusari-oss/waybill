//! Running catalogers: registration, finalize, stamping, the error policy.

use std::collections::{BTreeMap, HashMap, HashSet};

use waybill_common::resolution::{Relationship, ResolvedComponent};

use super::facts::{FactDecl, Rule};
use super::failures::{relative_file, CatalogFailure};
use super::inputs::{input_state, Availability, CatalogerStatus, InputRecord, Inputs, State};
use super::{
    CatalogContext, CatalogError, CatalogOutput, Cataloger, CatalogerId, ClaimKind, ClaimUnions, ErrorKind, PathClaims,
    Reason,
};
use crate::scan_fs::package_db::PackageDbEntry;
use crate::scan_fs::walk_registry::{ReaderRegistration, ReaderRegistry};

/// Spec 2005 (#2156), spec 2008: a sink's records as C255 entries and C341
/// items, each for its reader. A record of a cataloger whose whole output was
/// lost is dropped, and a file is named once per (reader, reason). Used by
/// [`CatalogOutputs::attach`] and, for installed-lib's post-pass, by
/// `scan_path`.
pub fn sink_records(
    sink: super::losses::Sink,
    root: &std::path::Path,
    statuses: &BTreeMap<CatalogerId, CatalogerStatus>,
) -> (Vec<CatalogFailure>, Vec<(CatalogerId, crate::scan_fs::package_db::identity_records::UnnamedDeclaration)>) {
    use super::losses::{Lost, Unnamed};
    use crate::scan_fs::package_db::identity_records::{UnnamedDeclaration, UnnamedReason};
    let kept = |id: &CatalogerId| statuses.get(id).is_none_or(|s| *s != CatalogerStatus::Lost);
    let covers = |id: CatalogerId| -> Vec<&'static str> {
        super::builtin::ALL_CATALOGERS.iter().find(|c| c.id() == id).map(|c| c.covers().to_vec()).unwrap_or_default()
    };
    let rel = |file: &std::path::Path| relative_file(root, file).unwrap_or_else(|| file.to_string_lossy().into_owned());
    let mut seen = std::collections::BTreeSet::new();
    let mut failures = Vec::new();
    for (id, file, why) in sink.unreadable {
        let rel = rel(&file);
        if !kept(&id) || !seen.insert((id, rel.clone(), why)) {
            continue;
        }
        failures.push(CatalogFailure {
            cataloger: id.as_str(),
            reason: match why {
                Lost::Unreadable => Reason::UnreadableEntry,
                Lost::Limit => Reason::LimitReached,
                Lost::NotRead => Reason::LockfileNotRead,
                Lost::UnsupportedVersion => Reason::UnsupportedLockfileVersion,
            },
            file: Some(rel),
            input: None,
            ecosystems: covers(id),
        });
    }
    let unnamed = sink
        .unnamed
        .into_iter()
        .filter(|(id, ..)| kept(id))
        .map(|(id, declaration, file, why)| {
            let item = UnnamedDeclaration {
                file: rel(&file),
                declaration,
                reason: match why {
                    Unnamed::NotAPurl => UnnamedReason::NameNotAPurl { reader: id.as_str() },
                    Unnamed::FormNotRead => UnnamedReason::FormNotRead { reader: id.as_str() },
                },
            };
            (id, item)
        })
        .collect();
    (failures, unnamed)
}

/// The registration of the cataloger `id`, for a caller that registers it
/// at a pinned position. `None` when `id` is not in `catalogers`.
pub fn registration_of(
    catalogers: &[&dyn Cataloger],
    id: CatalogerId,
    ctx: &CatalogContext<'_>,
) -> Option<anyhow::Result<ReaderRegistration>> {
    catalogers.iter().find(|c| c.id() == id).map(|c| c.registration(ctx))
}

/// Every cataloger's output, stamped with the cataloger that produced it
/// (FR-012a), in dispatch order.
#[derive(Default)]
pub struct CatalogOutputs {
    outputs: Vec<(CatalogerId, CatalogOutput)>,
    pinned: HashSet<CatalogerId>,
    /// Spec 1960: catalogers whose entries join after everyone else's.
    last: HashSet<CatalogerId>,
    /// Spec 1692: catalogers whose whole output was discarded.
    failures: Vec<CatalogFailure>,
    /// Spec 1696: the claims of every cataloger whose output was kept.
    claims: ClaimUnions,
    /// Spec 1717: what became of each cataloger given to `finalize_all`.
    statuses: BTreeMap<CatalogerId, CatalogerStatus>,
    /// Spec 1957: what each cataloger returned, captured before its claims
    /// and gaps were folded into the scan; only when the scan dumps.
    captured: HashMap<CatalogerId, super::document::Captured>,
}

/// What is left once the pinned entries have been taken.
pub struct Remainder {
    /// Entries of catalogers with no pinned position, in dispatch order.
    pub entries: Vec<PackageDbEntry>,
    pub components: Vec<ResolvedComponent>,
    /// Spec 1960: each with the cataloger that returned it.
    pub relationships: Vec<(CatalogerId, Relationship)>,
    /// Spec 1961: every cataloger's cryptographic assets, in dispatch order
    /// (entries-last catalogers after the others, as their entries are).
    pub crypto_assets: Vec<waybill_common::crypto::CryptoAsset>,
    /// Spec 1961: the catalogers that returned any, in dispatch order (C331's
    /// detectors).
    pub crypto_detectors: Vec<CatalogerId>,
    /// Facts nobody took: the producing cataloger, the fact's identifier
    /// and its serialised value (spec 1690).
    pub facts: Vec<(CatalogerId, &'static str, serde_json::Value)>,
}

impl CatalogOutputs {
    /// The entries of one cataloger, for the place they have always been
    /// appended. Empty when the cataloger failed, was not registered, or
    /// was already taken.
    pub fn take_entries(&mut self, id: CatalogerId) -> Vec<PackageDbEntry> {
        self.pinned.insert(id);
        self.outputs
            .iter_mut()
            .find(|(i, _)| *i == id)
            .map(|(_, o)| std::mem::take(&mut o.entries))
            .unwrap_or_default()
    }

    /// Every value of one fact, with the cataloger that produced it, in
    /// dispatch order (spec 1690). Removes them.
    pub fn take_fact<T: 'static>(&mut self, decl: &FactDecl<T>) -> Vec<(CatalogerId, T)> {
        let mut found = Vec::new();
        for (id, output) in &mut self.outputs {
            let mut kept = Vec::with_capacity(output.facts.len());
            for fact in std::mem::take(&mut output.facts) {
                if fact.id != decl.id {
                    kept.push(fact);
                    continue;
                }
                match fact.value.downcast::<T>() {
                    Ok(value) => found.push((*id, *value)),
                    // Two declarations share an identifier with different
                    // types. `DECLARED_FACTS` uniqueness is tested, so
                    // this is unreachable for built-in facts.
                    Err(_) => debug_assert!(false, "fact {} read as the wrong type", decl.id),
                }
            }
            output.facts = kept;
        }
        found
    }

    /// The one value of a fact, by its declared rule. `None` when no
    /// cataloger produced it.
    pub fn resolve<T: 'static>(&mut self, decl: &FactDecl<T>) -> Option<T> {
        let mut values = self.take_fact(decl).into_iter().map(|(_, v)| v);
        let first = values.next()?;
        match decl.rule {
            Rule::KeepFirst => Some(first),
            Rule::Combine(combine) => Some(values.fold(first, combine)),
            Rule::KeepAll => {
                debug_assert!(false, "fact {} keeps every value; use take_fact", decl.id);
                Some(first)
            }
        }
    }

    /// Spec 1693: one cataloger's value of a fact, left in place.
    #[cfg(test)]
    pub fn peek_fact<T: 'static>(&self, producer: CatalogerId, decl: &FactDecl<T>) -> Option<&T> {
        peek(&self.outputs, producer, decl.id)?.downcast_ref::<T>()
    }

    /// Spec 1692: the catalogers whose results are not in the document.
    /// Removes them.
    /// Spec 1717: each cataloger's status, for the passes that read their
    /// output after the dispatch.
    pub fn take_statuses(&mut self) -> BTreeMap<CatalogerId, CatalogerStatus> {
        std::mem::take(&mut self.statuses)
    }

    pub fn take_failures(&mut self) -> Vec<CatalogFailure> {
        std::mem::take(&mut self.failures)
    }

    /// Spec 1721: a status decided outside `finalize_all`.
    pub(super) fn set_status(&mut self, id: CatalogerId, status: CatalogerStatus) {
        self.statuses.insert(id, status);
    }

    /// Spec 1692: failures found outside `finalize_all` (a registration
    /// that could not be built).
    /// Spec 1957: one document per cataloger with a status, from its status,
    /// its C255 records and what it returned. Called once its list's
    /// records and statuses are final.
    pub fn dump(&mut self, sink: &super::document::DumpSink) {
        for (id, status) in &self.statuses {
            let captured = self.captured.remove(id);
            sink.push(super::document::document(id.as_str(), *status, &self.failures, captured, waybill_version::stated()));
        }
    }

    /// Spec 2005 (#2156): what the readers recorded while the pilot ran
    /// (`losses`). A file or entry not read is a C255 entry for its reader; a
    /// declaration it could not name joins its C341 fact. Nothing is attached
    /// to a cataloger whose whole output was lost: its own record already
    /// says so.
    pub fn attach(&mut self, sink: super::losses::Sink, root: &std::path::Path) {
        use crate::scan_fs::package_db::identity_records::UNNAMED_DECLARATIONS;
        let (failures, unnamed) = sink_records(sink, root, &self.statuses);
        self.failures.extend(failures);
        for (id, item) in unnamed {
            match self.outputs.iter_mut().find(|(i, _)| *i == id) {
                Some((_, output)) => output.append_unnamed(&UNNAMED_DECLARATIONS, item),
                None => self.outputs.push((id, CatalogOutput::from_entries(Vec::new()).with_fact(&UNNAMED_DECLARATIONS, vec![item]))),
            }
        }
    }

    /// Spec 2004: the output of a shared-walk registration that is not a
    /// cataloger (`passed-over`). It has no status, so no document (spec
    /// 1957), C255 record or selection names it; its facts are read with
    /// [`Self::resolve`], as a cataloger's are.
    pub fn add_walk_output(&mut self, id: CatalogerId, output: CatalogOutput) {
        debug_assert!(self.outputs.iter().all(|(i, _)| *i != id), "{} has an output already", id.as_str());
        self.outputs.push((id, output));
    }

    pub fn add_failures(&mut self, more: Vec<CatalogFailure>) {
        self.failures.extend(more);
    }

    /// Every cataloger's path claims: what OS packages own, and all of
    /// them (spec 1696). Removes them.
    pub fn take_claims(&mut self) -> ClaimUnions {
        std::mem::take(&mut self.claims)
    }

    /// Everything not yet taken: the entries of catalogers no caller
    /// pinned, and every cataloger's components and relationships.
    pub fn finish(&mut self) -> Remainder {
        let mut rest = Remainder {
            entries: Vec::new(),
            components: Vec::new(),
            relationships: Vec::new(),
            crypto_assets: Vec::new(),
            crypto_detectors: Vec::new(),
            facts: Vec::new(),
        };
        let mut last_entries = Vec::new();
        let mut last_crypto = Vec::new();
        for (id, o) in std::mem::take(&mut self.outputs) {
            debug_assert!(
                !self.pinned.contains(&id) || o.entries.is_empty(),
                "pinned cataloger {} still holds entries",
                id.as_str()
            );
            if !o.crypto_assets.is_empty() {
                rest.crypto_detectors.push(id);
            }
            if self.last.contains(&id) {
                last_entries.extend(o.entries);
                last_crypto.extend(o.crypto_assets);
            } else {
                rest.entries.extend(o.entries);
                rest.crypto_assets.extend(o.crypto_assets);
            }
            rest.components.extend(o.components);
            rest.relationships.extend(o.relationships.into_iter().map(|r| (id, r)));
            // Spec 1693: an internal fact has no serialised form and is
            // dropped here if nobody took it.
            rest.facts.extend(o.facts.into_iter().filter_map(|f| f.json.map(|json| (id, f.id, json))));
        }
        rest.entries.extend(last_entries);
        rest.crypto_assets.extend(last_crypto);
        rest
    }

    /// The identifiers that produced an output, in dispatch order.
    #[cfg(test)]
    pub fn ids(&self) -> Vec<CatalogerId> {
        self.outputs.iter().map(|(id, _)| *id).collect()
    }
}

/// One cataloger's value of the fact `fact`, untyped.
fn peek<'o>(
    outputs: &'o [(CatalogerId, CatalogOutput)],
    producer: CatalogerId,
    fact: &str,
) -> Option<&'o (dyn std::any::Any + Send + Sync)> {
    let (_, output) = outputs.iter().find(|(id, _)| *id == producer)?;
    output.facts.iter().find(|f| f.id == fact).map(|f| &*f.value)
}

/// Calls `finalize` for every cataloger the registry holds, in list order.
///
/// Entries produced during the walk (spec 1694, `contracts/walk-entries.md`):
/// `walked` is the walk's per-reader output. A cataloger's vector is
/// removed from it and placed in front of the entries its `finalize`
/// returns, so those entries are stamped, pinned and discarded with the
/// rest of its output. What belongs to no cataloger stays in the map.
///
/// Inputs (spec 1693, `contracts/inputs.md`): each cataloger gets a context
/// holding the inputs it declared, borrowed from the outputs collected so
/// far. When a producer's results are not in the document (it failed, has
/// no registration, or is in `rejected`), the input is unavailable; the
/// consumer still runs and keeps its output, and an `input-unavailable`
/// failure names the producer. A consumer of a cataloger that itself ran
/// that way gets the value and the same record.
///
/// The error policy (spec 1692, `contracts/errors.md`):
///
/// - a recoverable error, or an output with an undeclared fact: one
///   warning naming the cataloger, nothing kept from it, a failure
///   recorded, and the scan continues;
/// - a fatal error: returned at once. Catalogers after it are not
///   finalized, and the caller ends the scan.
pub fn finalize_all(
    catalogers: &[&dyn Cataloger],
    registry: &ReaderRegistry,
    ctx: &CatalogContext<'_>,
    declared_facts: &[&str],
    rejected: &[CatalogerId],
    walked: &mut HashMap<CatalogerId, Vec<PackageDbEntry>>,
) -> Result<CatalogOutputs, CatalogError> {
    let mut outputs: Vec<(CatalogerId, CatalogOutput)> = Vec::new();
    let mut failures = Vec::new();
    // Spec 1717: what became of each cataloger so far. A consumer's input
    // is decided from its producer's status by the one rule
    // (`inputs::input_state`); a loss outranks the operator's choice.
    let mut statuses: BTreeMap<CatalogerId, CatalogerStatus> =
        rejected.iter().map(|id| (*id, CatalogerStatus::Lost)).collect();
    // Spec 1696: the claims of every cataloger kept so far.
    let mut claims = ClaimUnions::default();
    // Spec 1957: what each returned, when the scan dumps.
    let roots = ctx.dump.map(|_| super::document::Roots::of(ctx.root));
    let mut captured = HashMap::new();
    for (position, cataloger) in catalogers.iter().enumerate() {
        let id = cataloger.id();
        let Some(registration) = registry.registrations().iter().find(|r| r.reader_id == id) else {
            if ctx.deselected.contains(&id) {
                failures.push(CatalogFailure {
                    cataloger: id.as_str(),
                    reason: Reason::Deselected,
                    file: None,
                    input: None,
                    ecosystems: super::ecosystem_tags(*cataloger),
                });
                statuses.insert(id, CatalogerStatus::Deselected);
            } else if ctx.flags.kept_out_by(*cataloger).is_some() {
                // Spec 1718 (FR-001): not run at the operator's request.
                statuses.insert(id, CatalogerStatus::KeptOut);
            } else {
                statuses.insert(id, CatalogerStatus::Lost);
            }
            continue;
        };
        let failure = |reason, file, input| CatalogFailure {
            cataloger: id.as_str(),
            reason,
            file,
            input,
            ecosystems: cataloger.covers().to_vec(),
        };
        let mut without: Vec<CatalogerId> = Vec::new();
        let mut without_chosen: Vec<CatalogerId> = Vec::new();
        let result = {
            let mut items = Vec::with_capacity(cataloger.inputs().len());
            for input in cataloger.inputs() {
                let (availability, record) = input_state(statuses.get(&input.producer).copied());
                note(record, input.producer, &mut without, &mut without_chosen);
                let state = match availability {
                    Availability::Unavailable => State::Unavailable,
                    Availability::Readable => {
                        peek(&outputs, input.producer, input.fact).map_or(State::NotProduced, State::Present)
                    }
                };
                items.push((input.fact, state));
            }
            // Spec 1696: a claims reader ran without the claims of every
            // claiming cataloger before it whose results are missing.
            if cataloger.reads_claims() {
                for producer in catalogers[..position].iter().filter(|p| p.claims() != ClaimKind::None) {
                    let (_, record) = input_state(statuses.get(&producer.id()).copied());
                    note(record, producer.id(), &mut without, &mut without_chosen);
                }
            }
            let inputs = Inputs { items: &items };
            let (seen, seen_os, seen_imported): (&PathClaims, &PathClaims, &PathClaims) = if cataloger.reads_claims() {
                (&claims.all, &claims.os, &claims.imported)
            } else {
                (PathClaims::none(), PathClaims::none(), PathClaims::none())
            };
            cataloger.finalize(
                &CatalogContext { inputs: &inputs, claims: seen, os_claims: seen_os, imported_claims: seen_imported, ..*ctx },
                registration,
            )
        };
        for producer in &without {
            failures.push(failure(Reason::InputUnavailable, None, Some(producer.as_str())));
        }
        for producer in &without_chosen {
            failures.push(failure(Reason::InputDeselected, None, Some(producer.as_str())));
        }
        // Entries this cataloger pushed during the walk. Taken whatever
        // happens next: a cataloger that fails keeps none of its output.
        let pushed = walked.remove(&id).unwrap_or_default();
        match result {
            Ok(mut output) => {
                // Spec 1690 (FR-006): an undeclared fact costs the
                // cataloger its whole output, as an error does.
                if let Some(fact) = output.facts.iter().find(|f| !declared_facts.contains(&f.id)) {
                    tracing::warn!(
                        target: "waybill::scan_fs::catalog::dispatch",
                        cataloger = id.as_str(),
                        fact = fact.id,
                        "cataloger returned an undeclared fact; its results are not in the document",
                    );
                    failures.push(failure(Reason::UndeclaredFact, None, None));
                    statuses.insert(id, CatalogerStatus::Lost);
                    continue;
                }
                // Spec 1696: so do claims of a kind it did not declare. A
                // lost producer is recorded against its readers only if it
                // declared that it claims.
                if output.undeclared_claims(cataloger.claims()) {
                    tracing::warn!(
                        target: "waybill::scan_fs::catalog::dispatch",
                        cataloger = id.as_str(),
                        "cataloger returned path claims it did not declare; its results are not in the document",
                    );
                    failures.push(failure(Reason::UndeclaredFact, None, None));
                    statuses.insert(id, CatalogerStatus::Lost);
                    continue;
                }
                // Spec 1957: the entries it pushed during the walk join its
                // output first, then it is captured as it returned it,
                // before its claims and gaps are folded into the scan.
                if !pushed.is_empty() {
                    let returned = std::mem::replace(&mut output.entries, pushed);
                    output.entries.extend(returned);
                }
                if let Some(roots) = &roots {
                    captured.insert(id, super::document::Captured::of(&output, roots));
                }
                claims.all.extend_from(&output.os_claims);
                claims.os.extend(std::mem::take(&mut output.os_claims));
                // Spec 1960: an import's claims also form their own set.
                if cataloger.claims() == ClaimKind::Imported {
                    claims.imported.extend_from(&output.claims);
                }
                claims.all.extend(std::mem::take(&mut output.claims));
                claims.ownership.0.append(&mut output.ownership.0);
                let status = if !without.is_empty() {
                    CatalogerStatus::Degraded
                } else if !without_chosen.is_empty() {
                    CatalogerStatus::DeselectedDegraded
                } else {
                    CatalogerStatus::Ran
                };
                statuses.insert(id, status);
                // Spec 1698: files the cataloger could not read while
                // returning the rest. Its output is kept and it is not
                // lost: what it produced is there for its consumers.
                for (gap, file) in std::mem::take(&mut output.known_gaps) {
                    failures.push(failure(gap.reason(), relative_file(ctx.root, &file), None));
                }
                // Spec 1994 (#1864): parts of an input it read the rest of.
                for (loss, file) in std::mem::take(&mut output.partial_losses) {
                    failures.push(failure(loss.reason(), relative_file(ctx.root, &file), None));
                }
                #[cfg(test)]
                emitted::record(id, &output);
                outputs.push((id, output));
            }
            Err(error) if error.kind() == ErrorKind::Fatal => return Err(error),
            Err(error) => {
                tracing::warn!(
                    target: "waybill::scan_fs::catalog::dispatch",
                    cataloger = id.as_str(),
                    error = %error,
                    "cataloger failed; its results are not in the document",
                );
                let file = error.file().and_then(|path| relative_file(ctx.root, path));
                failures.push(failure(error.reason(), file, None));
                statuses.insert(id, CatalogerStatus::Lost);
            }
        }
    }
    let last = catalogers.iter().filter(|c| c.entries_last()).map(|c| c.id()).collect();
    Ok(CatalogOutputs { outputs, pinned: HashSet::new(), last, failures, claims, statuses, captured })
}

/// Spec 1717: adds `producer` to the list its record calls for, once.
fn note(
    record: InputRecord,
    producer: CatalogerId,
    without: &mut Vec<CatalogerId>,
    without_chosen: &mut Vec<CatalogerId>,
) {
    let list = match record {
        InputRecord::Nothing => return,
        InputRecord::Unavailable => without,
        InputRecord::Deselected => without_chosen,
    };
    if !list.contains(&producer) {
        list.push(producer);
    }
}

/// Spec 1703 (T014): what each kept output held, recorded on the calling
/// thread while a test asks for it, so a test can check every emission
/// against its cataloger's tags.
#[cfg(test)]
pub mod emitted {
    use super::{CatalogOutput, CatalogerId};
    use std::cell::RefCell;

    /// Cataloger, PURL type, tier, and whether it is a main module.
    pub type Emission = (CatalogerId, String, Option<String>, bool);

    thread_local! {
        static LOG: RefCell<Option<Vec<Emission>>> = const { RefCell::new(None) };
    }

    pub(super) fn record(id: CatalogerId, output: &CatalogOutput) {
        LOG.with(|log| {
            if let Some(log) = log.borrow_mut().as_mut() {
                for e in &output.entries {
                    let main = e.extra_annotations.get("waybill:component-role").and_then(|v| v.as_str())
                        == Some("main-module");
                    log.push((id, e.purl.ecosystem().to_string(), e.sbom_tier.map(|t| t.as_str().to_string()), main));
                }
                for c in &output.components {
                    let main = crate::root_selector::is_main_module(c);
                    log.push((id, c.purl.ecosystem().to_string(), c.sbom_tier.map(|t| t.as_str().to_string()), main));
                }
            }
        });
    }

    /// Runs `f`, returning what every output kept during it held.
    pub fn during(f: impl FnOnce()) -> Vec<Emission> {
        LOG.with(|log| *log.borrow_mut() = Some(Vec::new()));
        f();
        LOG.with(|log| log.borrow_mut().take().unwrap_or_default())
    }
}

/// Spec 1700: runs resolved-phase catalogers, in list order, with
/// `ctx.resolved` holding what the scan has at this point.
///
/// The phase's catalogers do not walk (each registers `no_walk`), so no
/// walk is run. The rules are the tree phase's (`finalize_all`), plus the
/// phase's contract: an output with package entries (whose passes have
/// already run) or a main module (whose projects have already been found,
/// and whose loss could not change which component is the root) is
/// discarded whole and recorded as `undeclared-fact`, as an undeclared
/// fact or claim is.
pub fn run_resolved(
    catalogers: &[&dyn Cataloger],
    ctx: &CatalogContext<'_>,
) -> Result<CatalogOutputs, CatalogError> {
    let (mut outputs, mut failures) = finalize_unwalked(super::Phase::Resolved, catalogers, ctx)?;
    let mut broken = Vec::new();
    outputs.outputs.retain(|(id, output)| {
        let entries = !output.entries.is_empty();
        let main_module = output.components.iter().any(crate::root_selector::is_main_module);
        if !(entries || main_module) {
            return true;
        }
        tracing::warn!(
            target: "waybill::scan_fs::catalog::dispatch",
            cataloger = id.as_str(),
            package_entries = entries,
            main_module,
            "resolved-phase cataloger returned package entries or a main module; its results are not in the document",
        );
        broken.push(*id);
        false
    });
    for id in broken {
        let covers = catalogers.iter().find(|c| c.id() == id).map(|c| c.covers().to_vec()).unwrap_or_default();
        failures.push(CatalogFailure {
            cataloger: id.as_str(),
            reason: Reason::UndeclaredFact,
            file: None,
            input: None,
            ecosystems: covers,
        });
    }
    outputs.add_failures(failures);
    if let Some(sink) = ctx.dump {
        outputs.dump(sink);
    }
    Ok(outputs)
}

/// Spec 1701: runs tree-phase catalogers that do not walk and that run on
/// every scan, whether or not the package readers do (`--no-package-db`):
/// `builtin::SCAN_WIDE_CATALOGERS`. The rules are `finalize_all`'s.
pub fn run_unwalked(
    catalogers: &[&dyn Cataloger],
    ctx: &CatalogContext<'_>,
) -> Result<CatalogOutputs, CatalogError> {
    let (mut outputs, failures) = finalize_unwalked(super::Phase::Tree, catalogers, ctx)?;
    outputs.add_failures(failures);
    if let Some(sink) = ctx.dump {
        outputs.dump(sink);
    }
    Ok(outputs)
}

/// Admits `catalogers` for `phase`, registers them without a walk, and
/// finalizes them. Returns the outputs and the admission and registration
/// failures, which the caller adds.
fn finalize_unwalked(
    phase: super::Phase,
    catalogers: &[&dyn Cataloger],
    ctx: &CatalogContext<'_>,
) -> Result<(CatalogOutputs, Vec<CatalogFailure>), CatalogError> {
    use crate::scan_fs::walk_registry::ReaderRegistryBuilder;
    let (admitted, mut failures) = super::inputs::admit_in(phase, catalogers);
    let mut builder = ReaderRegistryBuilder::new();
    let mut registered: Vec<&dyn Cataloger> = Vec::with_capacity(admitted.len());
    let mut deselected: Vec<CatalogerId> = Vec::new();
    for cataloger in &admitted {
        // Spec 1703: not registered and not lost, recorded here once.
        // Spec 1721: and given the status `Deselected` below, which a pass
        // that reads the cataloger's output (the closure read's, at
        // `pass:closure-compilers`) records as `input-deselected`.
        if ctx.deselected.contains(&cataloger.id()) {
            deselected.push(cataloger.id());
            failures.push(CatalogFailure {
                cataloger: cataloger.id().as_str(),
                reason: Reason::Deselected,
                file: None,
                input: None,
                ecosystems: super::ecosystem_tags(*cataloger),
            });
            continue;
        }
        match cataloger.registration(ctx) {
            Ok(registration) => {
                builder = builder.register(registration);
                registered.push(*cataloger);
            }
            Err(error) => {
                tracing::warn!(
                    target: "waybill::scan_fs::catalog::dispatch",
                    cataloger = cataloger.id().as_str(),
                    error = %error,
                    "cataloger registration failed; its results are not in the document",
                );
                failures.push(CatalogFailure {
                    cataloger: cataloger.id().as_str(),
                    reason: Reason::RegistrationFailed,
                    file: None,
                    input: None,
                    ecosystems: cataloger.covers().to_vec(),
                });
            }
        }
    }
    let registry = match builder.build() {
        Ok(registry) => registry,
        Err(error) => {
            tracing::warn!(target: "waybill::scan_fs::catalog::dispatch", error = %error, "unwalked catalogers' registry could not be built; none of them ran");
            failures.extend(registered.iter().map(|c| CatalogFailure {
                cataloger: c.id().as_str(),
                reason: Reason::RegistrationFailed,
                file: None,
                input: None,
                ecosystems: c.covers().to_vec(),
            }));
            return Ok((CatalogOutputs::default(), failures));
        }
    };
    let rejected: Vec<CatalogerId> = catalogers
        .iter()
        .map(|c| c.id())
        .filter(|id| registered.iter().all(|r| r.id() != *id) && !ctx.deselected.contains(id))
        .collect();
    let mut outputs = finalize_all(
        &registered,
        &registry,
        ctx,
        super::facts::DECLARED_FACTS,
        &rejected,
        &mut HashMap::new(),
    )?;
    for id in deselected {
        outputs.set_status(id, CatalogerStatus::Deselected);
    }
    Ok((outputs, failures))
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;
    use crate::scan_fs::catalog::testing::{Behaviour, Synthetic, FILE_A, FILE_B, ID_A, ID_B};
    use crate::scan_fs::package_db::exclude_path::ExclusionSet;
    use crate::scan_fs::walk_registry::{ReaderRegistryBuilder, ReaderRegistryError, SharedWalker};
    use std::path::Path;

    fn ctx<'a>(root: &'a Path, exclude_set: &'a ExclusionSet) -> CatalogContext<'a> {
        CatalogContext {
            root,
            include_dev: false,
            scan_mode: crate::scan_fs::ScanMode::Path,
            include_declared_deps: false,
            scan_target_name: None,
            exclude_set,
            flags: crate::scan_fs::catalog::selection::FlagState::DEFAULT,
            gradle: &crate::scan_fs::package_db::gradle::OPTIONS_OFF,
            offline: false,
            include_vendored: false,
            inputs: &Inputs::NONE,
            rpm: &crate::scan_fs::package_db::rpm_file::CONFIG_DEFAULT,
            go: &crate::scan_fs::package_db::golang::GO_OPTIONS_OFF,
            helm: &crate::scan_fs::package_db::helm::HELM_OPTIONS_OFF,
            cargo: &crate::scan_fs::package_db::cargo::configured::CARGO_OPTIONS_OFF,
            distro_version: None,
            os_id: None,
            claims: PathClaims::none(),
            os_claims: PathClaims::none(),
            imported_claims: PathClaims::none(),
            include_test_binaries: false,
            file_tier: &crate::scan_fs::file_tier::FileTierOptions::OFF,
            resolved: &crate::scan_fs::catalog::ResolvedSet::EMPTY,
            nix_closure: crate::scan_fs::package_db::nix::closure::closure_options_off(),
            deselected: &crate::scan_fs::catalog::NONE_DESELECTED,
            dump: None,
            identity: crate::scan_fs::binary::identity::embedded(),
        }
    }

    /// Registers, walks `root`, finalizes: what `run_shared_walker_pilot`
    /// does for catalogers.
    fn try_run(root: &Path, catalogers: &[&dyn Cataloger]) -> Result<CatalogOutputs, CatalogError> {
        let exclude = ExclusionSet::default();
        let ctx = ctx(root, &exclude);
        let mut builder = ReaderRegistryBuilder::new();
        for c in catalogers {
            builder = builder.register(c.registration(&ctx).unwrap());
        }
        let registry = builder.build().unwrap();
        let mut walker = SharedWalker::new(root, &registry, &exclude);
        walker.run();
        let mut walked = walker.finish();
        finalize_all(catalogers, &registry, &ctx, &crate::scan_fs::catalog::testing::test_facts(), &[], &mut walked)
    }

    fn run(root: &Path, catalogers: &[&dyn Cataloger]) -> CatalogOutputs {
        try_run(root, catalogers).unwrap()
    }

    fn tree(files: &[&str]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        for f in files {
            let p = dir.path().join(f);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, "waybill-fixture").unwrap();
        }
        dir
    }

    fn names(entries: &[PackageDbEntry]) -> Vec<&str> {
        entries.iter().map(|e| e.name.as_str()).collect()
    }

    #[test]
    fn output_is_stamped_and_entries_keep_the_returned_order() {
        let dir = tree(&[&format!("x/{FILE_A}"), &format!("y/{FILE_A}")]);
        let a = Synthetic::new(ID_A, Behaviour::Entries);
        let mut out = run(dir.path(), &[&a]);
        assert_eq!(out.ids(), vec![ID_A]);
        // The cataloger returns index 1 before index 0; nothing re-sorts.
        assert_eq!(names(&out.take_entries(ID_A)), ["waybill-fixture-a-1", "waybill-fixture-a-0"]);
    }

    #[test]
    fn a_failed_cataloger_has_no_output_and_the_next_one_is_intact() {
        let dir = tree(&[FILE_A, FILE_B]);
        let a = Synthetic::new(ID_A, Behaviour::Fail);
        let b = Synthetic::new(ID_B, Behaviour::Entries);
        let mut out = run(dir.path(), &[&a, &b]);
        assert_eq!(out.ids(), vec![ID_B], "the failed cataloger is not stamped into the outputs");
        assert!(out.take_entries(ID_A).is_empty());
        assert_eq!(names(&out.take_entries(ID_B)), ["waybill-fixture-b-0"]);
    }

    #[test]
    fn nothing_of_a_failed_cataloger_is_kept() {
        let dir = tree(&[FILE_A]);
        let a = Synthetic::new(ID_A, Behaviour::Fail);
        let mut out = run(dir.path(), &[&a]);
        assert!(out.take_claims().all.paths.is_empty());
        let rest = out.finish();
        assert!(rest.entries.is_empty() && rest.components.is_empty() && rest.relationships.is_empty());
    }

    #[test]
    fn catalogers_finalize_in_list_order() {
        let dir = tree(&[FILE_A, FILE_B]);
        let order = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let mut a = Synthetic::new(ID_A, Behaviour::Entries);
        let mut b = Synthetic::new(ID_B, Behaviour::Entries);
        a.order = order.clone();
        b.order = order.clone();
        let out = run(dir.path(), &[&b, &a]);
        assert_eq!(*order.lock().unwrap(), [ID_B.as_str(), ID_A.as_str()]);
        assert_eq!(out.ids(), vec![ID_B, ID_A]);
    }

    #[test]
    fn two_catalogers_with_one_identifier_do_not_build() {
        let exclude = ExclusionSet::default();
        let dir = tree(&[]);
        let ctx = ctx(dir.path(), &exclude);
        let a = Synthetic::new(ID_A, Behaviour::Entries);
        let twin = Synthetic::new(ID_A, Behaviour::Entries);
        let err = ReaderRegistryBuilder::new()
            .register(a.registration(&ctx).unwrap())
            .register(twin.registration(&ctx).unwrap())
            .build()
            .err()
            .unwrap();
        assert!(matches!(err, ReaderRegistryError::DuplicateReaderId(id) if id == ID_A.as_str()));
    }

    #[test]
    fn entries_are_taken_once() {
        let dir = tree(&[FILE_A]);
        let a = Synthetic::new(ID_A, Behaviour::Entries);
        let mut out = run(dir.path(), &[&a]);
        assert_eq!(out.take_entries(ID_A).len(), 1);
        assert!(out.take_entries(ID_A).is_empty());
        assert!(out.finish().entries.is_empty(), "a taken cataloger leaves nothing for the remainder");
    }

    #[test]
    fn an_untaken_cataloger_lands_in_the_remainder_with_every_kind() {
        let dir = tree(&[FILE_A]);
        let a = Synthetic::new(ID_A, Behaviour::EveryKind);
        let mut out = run(dir.path(), &[&a]);
        let claims = out.take_claims();
        assert!(claims.os.is_empty());
        assert_eq!(claims.all.paths.len(), 1);
        assert!(claims.all.paths.iter().all(|p| p.ends_with(FILE_A)));
        let rest = out.finish();
        assert_eq!(names(&rest.entries), ["waybill-fixture-a-0"]);
        assert_eq!(rest.components.len(), 1);
        assert_eq!(rest.relationships.len(), 1);
    }

    /// FR-008a: a cataloger names only the kinds it produces. Test builds
    /// carry one more kind than release builds (`test_only_kind`), and
    /// every cataloger in the crate compiles against both.
    #[test]
    fn a_cataloger_that_names_only_entries_leaves_every_other_kind_empty() {
        let o = CatalogOutput::from_entries(vec![crate::scan_fs::catalog::testing::entry("waybill-fixture-x")]);
        assert_eq!(o.entries.len(), 1);
        assert!(o.components.is_empty() && o.relationships.is_empty());
        assert_eq!(o.claims, PathClaims::default());
        assert!(o.test_only_kind.is_empty());
    }

    // ---- Spec 1690: facts ----

    use crate::scan_fs::catalog::testing::{ALL_FACT, COUNT_FACT, FIRST_FACT, UNDECLARED_FACT};

    #[test]
    fn a_fact_comes_back_with_its_producer_and_value() {
        let dir = tree(&[&format!("x/{FILE_A}"), &format!("y/{FILE_A}")]);
        let a = Synthetic::new(ID_A, Behaviour::Facts);
        let mut out = run(dir.path(), &[&a]);
        assert_eq!(out.take_fact(&COUNT_FACT), vec![(ID_A, 2)]);
        assert_eq!(out.take_fact(&FIRST_FACT), vec![(ID_A, ID_A.as_str().to_string())]);
        assert!(out.take_fact(&COUNT_FACT).is_empty(), "a fact is taken once");
    }

    #[test]
    fn two_producers_combine_by_the_declared_rule_in_dispatch_order() {
        let dir = tree(&[&format!("x/{FILE_A}"), &format!("y/{FILE_A}"), FILE_B]);
        let a = Synthetic::new(ID_A, Behaviour::Facts);
        let b = Synthetic::new(ID_B, Behaviour::Facts);
        let mut out = run(dir.path(), &[&b, &a]);
        // Combine: 1 (b) + 2 (a).
        assert_eq!(out.resolve(&COUNT_FACT), Some(3));
        // KeepFirst: the first in dispatch order, which is b.
        assert_eq!(out.resolve(&FIRST_FACT), Some(ID_B.as_str().to_string()));
        // KeepAll: every value, in dispatch order.
        assert_eq!(
            out.take_fact(&ALL_FACT),
            vec![(ID_B, ID_B.as_str().to_string()), (ID_A, ID_A.as_str().to_string())]
        );
    }

    #[test]
    fn a_fact_nobody_produced_resolves_to_none() {
        let dir = tree(&[FILE_A]);
        let a = Synthetic::new(ID_A, Behaviour::Entries);
        let mut out = run(dir.path(), &[&a]);
        assert_eq!(out.resolve(&COUNT_FACT), None);
        assert!(out.finish().facts.is_empty(), "an entries-only cataloger has no facts");
    }

    #[test]
    fn an_output_with_an_undeclared_fact_is_discarded_whole() {
        let dir = tree(&[FILE_A, FILE_B]);
        let a = Synthetic::new(ID_A, Behaviour::UndeclaredFact);
        let b = Synthetic::new(ID_B, Behaviour::Facts);
        let mut out = run(dir.path(), &[&a, &b]);
        assert_eq!(out.ids(), vec![ID_B], "the cataloger with the undeclared fact has no output");
        assert!(out.take_fact(&UNDECLARED_FACT).is_empty());
        assert!(out.take_entries(ID_A).is_empty());
        assert_eq!(out.resolve(&COUNT_FACT), Some(1), "the next cataloger is intact");
    }

    #[test]
    fn a_failed_cataloger_contributes_no_fact() {
        let dir = tree(&[FILE_A]);
        let a = Synthetic::new(ID_A, Behaviour::Fail);
        let mut out = run(dir.path(), &[&a]);
        assert_eq!(out.resolve(&COUNT_FACT), None);
    }

    #[test]
    fn a_fact_nobody_takes_is_in_the_remainder_serialised() {
        let dir = tree(&[FILE_A]);
        let a = Synthetic::new(ID_A, Behaviour::Facts);
        let mut out = run(dir.path(), &[&a]);
        let _ = out.take_fact(&FIRST_FACT);
        let facts = out.finish().facts;
        assert_eq!(
            facts,
            vec![
                (ID_A, COUNT_FACT.id, serde_json::json!({ "count": 1 })),
                (ID_A, ALL_FACT.id, serde_json::json!({ "text": ID_A.as_str() })),
            ]
        );
    }

    #[test]
    fn a_cataloger_whose_file_is_absent_contributes_nothing() {
        let dir = tree(&["unrelated.txt"]);
        let a = Synthetic::new(ID_A, Behaviour::EveryKind);
        let mut out = run(dir.path(), &[&a]);
        assert!(out.take_claims().all.paths.is_empty());
        let rest = out.finish();
        assert!(rest.entries.is_empty() && rest.components.is_empty());
    }

    // ---- Spec 1692: the error policy ----

    fn rooted_tree() -> (tempfile::TempDir, std::path::PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("waybill-fixture-root");
        std::fs::create_dir_all(root.join("sub")).unwrap();
        std::fs::write(root.join("sub").join(FILE_A), "").unwrap();
        std::fs::write(root.join(FILE_B), "").unwrap();
        (dir, root)
    }

    /// FR-003, FR-006, FR-007: a recoverable error keeps the others'
    /// output and records one failure with a root-relative file.
    #[test]
    fn a_recoverable_error_is_recorded_and_the_scan_continues() {
        let (_dir, root) = rooted_tree();
        let a = Synthetic::new(ID_A, Behaviour::Fail).covering(&["npm"]);
        let b = Synthetic::new(ID_B, Behaviour::Entries);
        let mut out = run(&root, &[&a, &b]);
        assert_eq!(out.ids(), [ID_B]);
        let failures = out.take_failures();
        assert_eq!(
            failures,
            [CatalogFailure {
                cataloger: ID_A.as_str(),
                reason: Reason::UnsupportedLockfileVersion,
                file: Some(format!("sub/{FILE_A}")),
                input: None,
                ecosystems: vec!["npm"],
            }]
        );
        assert_eq!(out.take_entries(ID_B).len(), 1);
        // Control: with no failing cataloger there is no failure.
        let ok = Synthetic::new(ID_A, Behaviour::Entries);
        assert!(run(&root, &[&ok, &b]).take_failures().is_empty());
    }

    /// Spec 1698: a cataloger that returns its output and names a file it
    /// could not read keeps the output, and the file is recorded.
    #[test]
    fn s1698_a_known_gap_keeps_the_output_and_records_the_file() {
        let (_dir, root) = rooted_tree();
        std::fs::write(root.join(FILE_A), "").unwrap();
        let a = Synthetic::new(ID_A, Behaviour::KnownGaps).covering(&["npm"]);
        let b = Synthetic::new(ID_B, Behaviour::Entries);
        let mut out = run(&root, &[&a, &b]);
        assert_eq!(out.ids(), [ID_A, ID_B], "the cataloger's output was not kept");
        let record = |file: String| CatalogFailure {
            cataloger: ID_A.as_str(),
            reason: Reason::UnsupportedLockfileVersion,
            file: Some(file),
            input: None,
            ecosystems: vec!["npm"],
        };
        // One record per file, in the order the cataloger gave them.
        assert_eq!(out.take_failures(), [record(format!("sub/{FILE_A}")), record(FILE_A.to_string())]);
        assert_eq!(out.take_entries(ID_A).len(), 2);
        assert_eq!(out.take_entries(ID_B).len(), 1);
        // Control: the same cataloger without the gaps leaves no record.
        let plain = Synthetic::new(ID_A, Behaviour::Entries);
        assert!(run(&root, &[&plain, &b]).take_failures().is_empty());
    }

    /// Spec 1994 (#1864): a partial loss keeps the output and records the
    /// file under its own reason.
    #[test]
    fn s1994_a_partial_loss_keeps_the_output_and_records_the_file() {
        let (_dir, root) = rooted_tree();
        std::fs::write(root.join(FILE_A), "").unwrap();
        let a = Synthetic::new(ID_A, Behaviour::PartialLosses).covering(&["npm"]);
        let mut out = run(&root, &[&a]);
        assert_eq!(out.ids(), [ID_A], "the cataloger's output was not kept");
        let failures = out.take_failures();
        assert_eq!(failures.len(), 2, "{failures:?}");
        assert!(failures.iter().all(|f| f.cataloger == ID_A.as_str() && f.reason == Reason::UnreadableEntry), "{failures:?}");
        assert_eq!(failures[1].file.as_deref(), Some(FILE_A));
        assert_eq!(out.take_entries(ID_A).len(), 2);
    }

    /// Spec 1698: an output discarded for another reason records only
    /// that reason.
    #[test]
    fn s1698_a_discarded_output_records_only_why_it_was_discarded() {
        let (_dir, root) = rooted_tree();
        let a = Synthetic::new(ID_A, Behaviour::KnownGapsAndUndeclaredFact);
        let mut out = run(&root, &[&a]);
        assert!(out.ids().is_empty());
        let reasons: Vec<Reason> = out.take_failures().into_iter().map(|f| f.reason).collect();
        assert_eq!(reasons, [Reason::UndeclaredFact]);
    }

    /// Spec 1698: the only values of `KnownGap` are known gaps.
    #[test]
    fn s1698_every_known_gap_constant_is_a_known_gap() {
        let reason = crate::scan_fs::catalog::KnownGap::UNSUPPORTED_LOCKFILE_VERSION.reason();
        assert_eq!(super::super::failures::Loss::of(reason), super::super::failures::Loss::KnownGap);
    }

    /// FR-004: a fatal error is returned, and the cataloger after it is
    /// not finalized.
    #[test]
    fn a_fatal_error_stops_the_dispatch() {
        let (_dir, root) = rooted_tree();
        let a = Synthetic::new(ID_A, Behaviour::FailFatal);
        let b = Synthetic::new(ID_B, Behaviour::Entries);
        let error = try_run(&root, &[&a, &b]).err().unwrap();
        assert_eq!(error.kind(), ErrorKind::Fatal);
        assert_eq!(error.to_string(), "waybill-fixture fatal failure");
        assert!(std::error::Error::source(&error).is_none());
        assert_eq!(*a.order.lock().unwrap(), [ID_A.as_str()]);
        assert!(b.order.lock().unwrap().is_empty(), "a cataloger ran after a fatal error");
    }

    /// FR-004: with both kinds in one scan, the fatal one decides.
    #[test]
    fn a_fatal_error_decides_over_a_recoverable_one() {
        let (_dir, root) = rooted_tree();
        let a = Synthetic::new(ID_A, Behaviour::Fail);
        let b = Synthetic::new(ID_B, Behaviour::FailFatal);
        assert_eq!(try_run(&root, &[&a, &b]).err().unwrap().kind(), ErrorKind::Fatal);
    }

    /// FR-010: an undeclared fact is a recorded failure.
    #[test]
    fn an_undeclared_fact_is_recorded() {
        let (_dir, root) = rooted_tree();
        let a = Synthetic::new(ID_A, Behaviour::UndeclaredFact).covering(&["cargo"]);
        let mut out = run(&root, &[&a]);
        assert!(out.ids().is_empty());
        let failures = out.take_failures();
        assert_eq!(failures.len(), 1);
        assert_eq!((failures[0].reason, failures[0].file.as_deref(), failures[0].ecosystems.as_slice()), (Reason::UndeclaredFact, None, &["cargo"][..]));
    }

    /// Two failing catalogers give two records.
    #[test]
    fn two_failures_are_both_recorded() {
        let (_dir, root) = rooted_tree();
        let a = Synthetic::new(ID_A, Behaviour::Fail);
        let b = Synthetic::new(ID_B, Behaviour::Fail);
        let failures = run(&root, &[&b, &a]).take_failures();
        assert_eq!(failures.len(), 2);
        let row = crate::scan_fs::catalog::failures::wire(&failures).unwrap();
        let first = row.find(ID_A.as_str()).unwrap();
        let second = row.find(ID_B.as_str()).unwrap();
        // ID_B's name extends ID_A's, so search for the longer one's suffix.
        assert!(first < second && row.matches("unsupported-lockfile-version").count() == 2, "{row}");
    }

    /// Spec 1694: entries a cataloger pushes during the walk.
    mod walk_entries {
        use super::*;

        fn run_keeping_walk(
            root: &Path,
            catalogers: &[&dyn Cataloger],
            registered_only: &[&dyn Cataloger],
        ) -> (CatalogOutputs, HashMap<CatalogerId, Vec<PackageDbEntry>>) {
            let exclude = ExclusionSet::default();
            let ctx = ctx(root, &exclude);
            let mut builder = ReaderRegistryBuilder::new();
            for c in catalogers.iter().chain(registered_only) {
                builder = builder.register(c.registration(&ctx).unwrap());
            }
            let registry = builder.build().unwrap();
            let mut walker = SharedWalker::new(root, &registry, &exclude);
            walker.run();
            let mut walked = walker.finish();
            let facts = crate::scan_fs::catalog::testing::test_facts();
            let out = finalize_all(catalogers, &registry, &ctx, &facts, &[], &mut walked).unwrap();
            (out, walked)
        }

        /// Pushed entries come first, then what `finalize` returned, and
        /// both are the cataloger's own output.
        #[test]
        fn pushed_entries_lead_the_catalogers_output() {
            let dir = tree(&[&format!("x/{FILE_A}"), &format!("y/{FILE_A}"), FILE_B]);
            let a = Synthetic::new(ID_A, Behaviour::PushesDuringWalk);
            let b = Synthetic::new(ID_B, Behaviour::Entries);
            let (mut out, walked) = run_keeping_walk(dir.path(), &[&a, &b], &[]);
            assert_eq!(
                names(&out.take_entries(ID_A)),
                ["waybill-fixture-pushed", "waybill-fixture-pushed", "waybill-fixture-a-1", "waybill-fixture-a-0"]
            );
            // A cataloger that pushes nothing is as before.
            assert_eq!(names(&out.take_entries(ID_B)), ["waybill-fixture-b-0"]);
            assert!(walked.values().all(Vec::is_empty), "the dispatcher left a cataloger's entries behind");
        }

        #[test]
        fn a_failed_cataloger_keeps_no_pushed_entry() {
            let dir = tree(&[FILE_A]);
            let a = Synthetic::new(ID_A, Behaviour::PushesThenFails);
            let (mut out, walked) = run_keeping_walk(dir.path(), &[&a], &[]);
            assert!(out.take_entries(ID_A).is_empty());
            assert_eq!(out.take_failures().len(), 1);
            assert!(!walked.contains_key(&ID_A), "the entries of a failed cataloger are discarded, not left");
        }

        #[test]
        fn an_undeclared_fact_discards_pushed_entries_too() {
            let dir = tree(&[FILE_A]);
            let a = Synthetic::new(ID_A, Behaviour::PushesThenUndeclaredFact);
            let (mut out, _) = run_keeping_walk(dir.path(), &[&a], &[]);
            assert!(out.take_entries(ID_A).is_empty());
            assert_eq!(out.take_failures()[0].reason, Reason::UndeclaredFact);
        }

        /// A reader that is registered with the walk but is not a cataloger
        /// keeps what it pushed, for its caller.
        #[test]
        fn entries_of_a_reader_that_is_not_a_cataloger_stay_in_the_map() {
            let dir = tree(&[FILE_A, FILE_B]);
            let by_hand = Synthetic::new(ID_A, Behaviour::PushesDuringWalk);
            let b = Synthetic::new(ID_B, Behaviour::Entries);
            let (mut out, walked) = run_keeping_walk(dir.path(), &[&b], &[&by_hand]);
            assert_eq!(names(&walked[&ID_A]), ["waybill-fixture-pushed"]);
            assert_eq!(out.ids(), [ID_B]);
            assert_eq!(names(&out.take_entries(ID_B)), ["waybill-fixture-b-0"]);
        }
    }

    /// Spec 1693: inputs between catalogers.
    mod inputs {
        use crate::scan_fs::catalog::inputs::CatalogerStatus;
        use crate::scan_fs::catalog::selection::FlagState;
        use super::*;
        use crate::scan_fs::catalog::inputs::admit;
        use crate::scan_fs::catalog::testing::{reads, FIRST_FACT, ID_C, INPUT_FACT};

        /// What `run_shared_walker_pilot` does: admit, register, walk,
        /// finalize, and add the rejections.
        fn try_run_admitted(root: &Path, list: &[&dyn Cataloger]) -> Result<CatalogOutputs, CatalogError> {
            let (admitted, rejections) = admit(list);
            let rejected: Vec<CatalogerId> =
                list.iter().map(|c| c.id()).filter(|id| admitted.iter().all(|a| a.id() != *id)).collect();
            let exclude = ExclusionSet::default();
            let ctx = ctx(root, &exclude);
            let mut builder = ReaderRegistryBuilder::new();
            for c in &admitted {
                builder = builder.register(c.registration(&ctx).unwrap());
            }
            let registry = builder.build().unwrap();
            let mut walker = SharedWalker::new(root, &registry, &exclude);
            walker.run();
            let mut walked = walker.finish();
            let facts = crate::scan_fs::catalog::testing::test_facts();
            let mut out = finalize_all(&admitted, &registry, &ctx, &facts, &rejected, &mut walked)?;
            out.add_failures(rejections);
            Ok(out)
        }

        fn run_admitted(root: &Path, list: &[&dyn Cataloger]) -> CatalogOutputs {
            try_run_admitted(root, list).unwrap()
        }

        /// `(cataloger, reason, input)` of every record, in the order found.
        fn records(out: &mut CatalogOutputs) -> Vec<(&'static str, Reason, Option<&'static str>)> {
            out.take_failures().into_iter().map(|f| (f.cataloger, f.reason, f.input)).collect()
        }

        fn producer(id: CatalogerId, value: &'static str) -> Synthetic {
            Synthetic::new(id, Behaviour::Entries).producing(value)
        }

        fn consumer(id: CatalogerId, of: CatalogerId) -> Synthetic {
            Synthetic::new(id, Behaviour::Entries).reading(reads(of)).covering(&["npm"])
        }

        #[test]
        fn a_consumer_receives_its_producers_value() {
            let dir = tree(&[]);
            let (a, b) = (producer(ID_A, "v"), consumer(ID_B, ID_A));
            let mut out = run_admitted(dir.path(), &[&a, &b]);
            assert_eq!(names(&out.take_entries(ID_B)), ["saw-present-v"]);
            assert!(records(&mut out).is_empty(), "a healthy producer leaves no record");
            // The value is still there for `read_all`, and for a later phase.
            assert_eq!(out.peek_fact(ID_A, &INPUT_FACT).map(String::as_str), Some("v"));
            assert_eq!(out.resolve(&INPUT_FACT).as_deref(), Some("v"));
        }

        /// Spec 1698: a producer that reports a known gap is not lost: its
        /// value is present for its consumer, and the consumer is not
        /// recorded as having run without it.
        #[test]
        fn s1698_a_producer_with_a_known_gap_still_feeds_its_consumer() {
            let dir = tree(&[FILE_A]);
            let a = Synthetic::new(ID_A, Behaviour::KnownGaps).producing("v");
            let b = consumer(ID_B, ID_A);
            let mut out = run_admitted(dir.path(), &[&a, &b]);
            assert!(names(&out.take_entries(ID_B)).contains(&"saw-present-v"));
            assert_eq!(records(&mut out), [(ID_A.as_str(), Reason::UnsupportedLockfileVersion, None)]);
        }

        /// Present and empty is not "not produced" and not "unavailable".
        #[test]
        fn an_empty_value_is_present() {
            let dir = tree(&[]);
            let (a, b) = (producer(ID_A, ""), consumer(ID_B, ID_A));
            let mut out = run_admitted(dir.path(), &[&a, &b]);
            assert_eq!(names(&out.take_entries(ID_B)), ["saw-present-"]);
            assert!(records(&mut out).is_empty());
        }

        #[test]
        fn a_producer_that_returns_no_such_fact_is_not_produced() {
            let dir = tree(&[]);
            let a = Synthetic::new(ID_A, Behaviour::Entries);
            let b = consumer(ID_B, ID_A);
            let mut out = run_admitted(dir.path(), &[&a, &b]);
            assert_eq!(names(&out.take_entries(ID_B)), ["saw-not-produced"]);
            assert!(records(&mut out).is_empty());
        }

        /// FR-007: a cataloger reads only what it declared.
        #[test]
        fn an_undeclared_input_reads_as_not_produced() {
            use crate::scan_fs::catalog::inputs::{Input, Inputs, State};
            assert!(matches!(Inputs::NONE.get(&INPUT_FACT), Input::NotProduced));
            let value = String::from("v");
            let items = [(FIRST_FACT.id, State::Present(&value))];
            let declared_another = Inputs { items: &items };
            assert!(matches!(declared_another.get(&INPUT_FACT), Input::NotProduced));
            assert!(matches!(declared_another.get(&FIRST_FACT), Input::Present(v) if v == "v"));
        }

        /// An internal fact nobody takes is dropped; a serialised one is kept.
        #[test]
        fn an_untaken_internal_fact_is_not_in_the_remainder() {
            let dir = tree(&[FILE_A]);
            let a = Synthetic::new(ID_A, Behaviour::Facts).producing("v");
            let mut out = run(dir.path(), &[&a]);
            let facts: Vec<&str> = out.finish().facts.iter().map(|(_, id, _)| *id).collect();
            assert!(!facts.contains(&INPUT_FACT.id), "{facts:?}");
            assert!(facts.contains(&FIRST_FACT.id), "control: a serialised fact is listed: {facts:?}");
        }

        /// Clarification 1: the consumer runs, keeps its output, and is
        /// recorded with the producer's name.
        #[test]
        fn a_lost_producer_leaves_its_consumer_running_and_recorded() {
            let dir = tree(&[FILE_B]);
            let a = Synthetic::new(ID_A, Behaviour::Fail).producing("v");
            let b = consumer(ID_B, ID_A);
            let mut out = run_admitted(dir.path(), &[&a, &b]);
            assert_eq!(names(&out.take_entries(ID_B)), ["waybill-fixture-b-0", "saw-unavailable"]);
            let failures = out.take_failures();
            let got: Vec<_> = failures.iter().map(|f| (f.cataloger, f.reason, f.input)).collect();
            assert_eq!(
                got,
                [
                    (ID_A.as_str(), Reason::UnsupportedLockfileVersion, None),
                    (ID_B.as_str(), Reason::InputUnavailable, Some(ID_A.as_str())),
                ]
            );
            assert_eq!(failures[1].ecosystems, ["npm"]);
        }

        /// A producer `admit` rejected is lost too; and a mutual pair needs
        /// no cycle check.
        #[test]
        fn a_rejected_producer_is_unavailable_to_its_consumer() {
            let dir = tree(&[]);
            let a = producer(ID_A, "a").reading(reads(ID_B));
            let b = producer(ID_B, "b").reading(reads(ID_A));
            let mut out = run_admitted(dir.path(), &[&a, &b]);
            assert_eq!(out.ids(), [ID_B]);
            assert_eq!(names(&out.take_entries(ID_B)), ["saw-unavailable"]);
            assert_eq!(
                records(&mut out),
                [
                    (ID_B.as_str(), Reason::InputUnavailable, Some(ID_A.as_str())),
                    (ID_A.as_str(), Reason::RegistrationFailed, None),
                ]
            );
        }

        /// A value produced without an input reaches its consumer, and the
        /// consumer is recorded too.
        #[test]
        fn a_value_produced_without_an_input_marks_its_consumer() {
            let dir = tree(&[]);
            let a = Synthetic::new(ID_A, Behaviour::Fail);
            let b = producer(ID_B, "b").reading(reads(ID_A));
            let c = consumer(ID_C, ID_B);
            let mut out = run_admitted(dir.path(), &[&a, &b, &c]);
            assert_eq!(names(&out.take_entries(ID_B)), ["saw-unavailable"]);
            assert_eq!(names(&out.take_entries(ID_C)), ["saw-present-b"]);
            assert_eq!(
                records(&mut out),
                [
                    (ID_A.as_str(), Reason::UnsupportedLockfileVersion, None),
                    (ID_B.as_str(), Reason::InputUnavailable, Some(ID_A.as_str())),
                    (ID_C.as_str(), Reason::InputUnavailable, Some(ID_B.as_str())),
                ]
            );
        }

        /// A consumer may fail when told the input is unavailable: both of
        /// its records are kept, and it is lost to its own consumers.
        #[test]
        fn a_consumer_that_also_fails_has_both_records() {
            let dir = tree(&[]);
            let a = Synthetic::new(ID_A, Behaviour::Fail);
            let b = Synthetic::new(ID_B, Behaviour::Fail).reading(reads(ID_A));
            let c = consumer(ID_C, ID_B);
            let mut out = run_admitted(dir.path(), &[&a, &b, &c]);
            assert_eq!(out.ids(), [ID_C]);
            assert_eq!(names(&out.take_entries(ID_C)), ["saw-unavailable"]);
            assert_eq!(
                records(&mut out),
                [
                    (ID_A.as_str(), Reason::UnsupportedLockfileVersion, None),
                    (ID_B.as_str(), Reason::InputUnavailable, Some(ID_A.as_str())),
                    (ID_B.as_str(), Reason::UnsupportedLockfileVersion, None),
                    (ID_C.as_str(), Reason::InputUnavailable, Some(ID_B.as_str())),
                ]
            );
        }

        #[test]
        fn a_fatal_producer_ends_the_scan_before_its_consumer() {
            let dir = tree(&[]);
            let a = Synthetic::new(ID_A, Behaviour::FailFatal);
            let b = consumer(ID_B, ID_A);
            assert_eq!(try_run_admitted(dir.path(), &[&a, &b]).err().unwrap().kind(), ErrorKind::Fatal);
            assert!(b.order.lock().unwrap().is_empty(), "the consumer was not run");
        }

        /// Spec 1717 T003: as `try_run_admitted`, but the catalogers in
        /// `unregistered` are left out of the registry, as the pilot leaves
        /// out what a flag keeps out, and those in `deselected` are the
        /// operator's choice (spec 1703).
        fn run_unregistered(
            root: &Path,
            list: &[&dyn Cataloger],
            unregistered: &[CatalogerId],
            deselected: &[CatalogerId],
        ) -> CatalogOutputs {
            run_unregistered_with(root, list, unregistered, deselected, FlagState::DEFAULT)
        }

        /// Spec 1718: as `run_unregistered`, with the scan's flags.
        fn run_unregistered_with(
            root: &Path,
            list: &[&dyn Cataloger],
            unregistered: &[CatalogerId],
            deselected: &[CatalogerId],
            flags: FlagState,
        ) -> CatalogOutputs {
            let (admitted, rejections) = admit(list);
            let rejected: Vec<CatalogerId> =
                list.iter().map(|c| c.id()).filter(|id| admitted.iter().all(|a| a.id() != *id)).collect();
            let exclude = ExclusionSet::default();
            let chosen: std::collections::BTreeSet<CatalogerId> = deselected.iter().copied().collect();
            let ctx = CatalogContext { deselected: &chosen, flags, ..ctx(root, &exclude) };
            let mut builder = ReaderRegistryBuilder::new();
            for c in admitted.iter().filter(|c| !unregistered.contains(&c.id()) && !chosen.contains(&c.id())) {
                builder = builder.register(c.registration(&ctx).unwrap());
            }
            let registry = builder.build().unwrap();
            let mut walker = SharedWalker::new(root, &registry, &exclude);
            walker.run();
            let mut walked = walker.finish();
            let facts = crate::scan_fs::catalog::testing::test_facts();
            let mut out = finalize_all(&admitted, &registry, &ctx, &facts, &rejected, &mut walked).unwrap();
            out.add_failures(rejections);
            out
        }

        /// Spec 1717 T003 (data-model `Deselected`): unavailable, and the
        /// consumer recorded `input-deselected`.
        #[test]
        fn s1717_a_deselected_producer_is_unavailable_to_its_consumer() {
            let dir = tree(&[]);
            let (a, b) = (producer(ID_A, "v"), consumer(ID_B, ID_A));
            let mut out = run_unregistered(dir.path(), &[&a, &b], &[], &[ID_A]);
            assert_eq!(names(&out.take_entries(ID_B)), ["saw-unavailable"]);
            assert_eq!(
                records(&mut out),
                [
                    (ID_A.as_str(), Reason::Deselected, None),
                    (ID_B.as_str(), Reason::InputDeselected, Some(ID_A.as_str())),
                ]
            );
        }

        /// Spec 1717 T003 (data-model `DeselectedDegraded`): a value made
        /// without a deselected input is present, and its consumer is
        /// recorded `input-deselected`.
        #[test]
        fn s1717_a_value_produced_without_a_deselected_input_is_present_and_recorded() {
            let dir = tree(&[]);
            let a = producer(ID_A, "a");
            let b = producer(ID_B, "b").reading(reads(ID_A));
            let c = consumer(ID_C, ID_B);
            let mut out = run_unregistered(dir.path(), &[&a, &b, &c], &[], &[ID_A]);
            assert_eq!(names(&out.take_entries(ID_B)), ["saw-unavailable"]);
            assert_eq!(names(&out.take_entries(ID_C)), ["saw-present-b"]);
            assert_eq!(
                records(&mut out),
                [
                    (ID_A.as_str(), Reason::Deselected, None),
                    (ID_B.as_str(), Reason::InputDeselected, Some(ID_A.as_str())),
                    (ID_C.as_str(), Reason::InputDeselected, Some(ID_B.as_str())),
                ]
            );
        }

        /// Spec 1717 T003: a producer left unregistered and not deselected,
        /// which is how a flag keeps one out, is lost to its consumer today,
        /// with no record of its own. No cataloger reads one a flag keeps
        /// out (`go_binary`, the binary tier), so no document shows this.
        #[test]
        fn s1717_an_unregistered_producer_is_lost_to_its_consumer() {
            let dir = tree(&[]);
            let (a, b) = (producer(ID_A, "v"), consumer(ID_B, ID_A));
            let mut out = run_unregistered(dir.path(), &[&a, &b], &[ID_A], &[]);
            assert_eq!(names(&out.take_entries(ID_B)), ["saw-unavailable"]);
            assert_eq!(records(&mut out), [(ID_B.as_str(), Reason::InputUnavailable, Some(ID_A.as_str()))]);
        }

        /// The flag-and-cataloger pairs a flag keeps out of the dispatch.
        /// Spec 1956: `--no-binary-scan` deselects rather than keeps out, so
        /// the examples are the flags that still keep catalogers out.
        fn kept_out_cases() -> [(FlagState, CatalogerId); 3] {
            use crate::scan_fs::walk_registry::ReaderId;
            let no_db = crate::scan_fs::catalog::flag_state(None, true, false, false);
            let no_file_tier = crate::scan_fs::catalog::flag_state(None, false, true, false);
            [(no_db, ReaderId::GO_BINARY), (no_db, ReaderId::BINARY_TIER), (no_file_tier, ReaderId::FILE_TIER)]
        }

        /// Spec 1718 (FR-001, SC-003): a producer an operator flag keeps out
        /// is not produced to its consumer, and nothing is recorded.
        #[test]
        fn s1718_a_kept_out_producer_is_not_produced_to_its_consumer() {
            for (flags, id) in kept_out_cases() {
                let dir = tree(&[]);
                let (a, b) = (producer(id, "v"), consumer(ID_B, id));
                assert!(flags.kept_out_by(&a).is_some(), "control: {flags:?} keeps {id:?} out");
                let mut out = run_unregistered_with(dir.path(), &[&a, &b], &[id], &[], flags);
                assert_eq!(names(&out.take_entries(ID_B)), ["saw-not-produced"], "{flags:?} {id:?}");
                assert!(records(&mut out).is_empty(), "{flags:?} {id:?}");
                assert_eq!(out.take_statuses().get(&id), Some(&CatalogerStatus::KeptOut), "{flags:?} {id:?}");
            }
        }

        /// Spec 1718: the control. The same producer deselected still reads
        /// as unavailable and is recorded, with or without the flag that
        /// would keep it out: the operator's choice is checked first.
        /// Spec 1956: the binary flag's catalogers are recorded the same way,
        /// because the flag now deselects them (`Selection`), and it no
        /// longer keeps them out.
        #[test]
        fn s1718_a_deselected_producer_still_reads_unavailable() {
            use waybill_catalog::catalog::flags::BinaryScanMode::{All, Go};
            use crate::scan_fs::walk_registry::ReaderId;
            let binary_flag = [
                (crate::scan_fs::catalog::flag_state(Some(Go), false, false, false), ReaderId::GO_BINARY),
                (crate::scan_fs::catalog::flag_state(Some(All), false, false, false), ReaderId::GO_BINARY),
                (crate::scan_fs::catalog::flag_state(Some(All), false, false, false), ReaderId::BINARY_TIER),
            ];
            for (flags, id) in binary_flag {
                assert!(flags.kept_out_by(&producer(id, "v")).is_none(), "{flags:?} keeps {id:?} out");
            }
            for (flag, id) in kept_out_cases().into_iter().chain(binary_flag) {
                for flags in [FlagState::DEFAULT, flag] {
                    let dir = tree(&[]);
                    let (a, b) = (producer(id, "v"), consumer(ID_B, id));
                    let mut out = run_unregistered_with(dir.path(), &[&a, &b], &[], &[id], flags);
                    assert_eq!(names(&out.take_entries(ID_B)), ["saw-unavailable"], "{flags:?} {id:?}");
                    assert_eq!(
                        records(&mut out),
                        [
                            (id.as_str(), Reason::Deselected, None),
                            (ID_B.as_str(), Reason::InputDeselected, Some(id.as_str())),
                        ],
                        "{flags:?} {id:?}"
                    );
                }
            }
        }
    }

    // ---- Spec 1696: path claims (contracts/claims.md) ----

    use crate::scan_fs::catalog::testing::{FILE_C, ID_C, OUTSIDE_CLAIM};

    fn seen(c: &Synthetic) -> PathClaims {
        c.seen_claims.lock().unwrap().clone().unwrap()
    }

    fn ends(claims: &PathClaims) -> Vec<String> {
        let mut v: Vec<String> =
            claims.paths.iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect();
        v.sort();
        v
    }

    fn records(out: &mut CatalogOutputs) -> Vec<(&'static str, Reason, Option<&'static str>)> {
        out.take_failures().into_iter().map(|f| (f.cataloger, f.reason, f.input)).collect()
    }

    /// Items 1, 2, 12: an OS claim reaches both unions, any other claim
    /// the second only, and a claim outside the scan root is carried as
    /// given.
    #[test]
    fn os_claims_reach_both_unions_and_other_claims_one() {
        let dir = tree(&[FILE_A, FILE_B]);
        let a = Synthetic::new(ID_A, Behaviour::OsClaims);
        let b = Synthetic::new(ID_B, Behaviour::EveryKind);
        let mut out = run(dir.path(), &[&a, &b]);
        let claims = out.take_claims();
        assert_eq!(ends(&claims.os), ["owned", FILE_A]);
        assert_eq!(ends(&claims.all), ["owned", FILE_B, FILE_A]);
        assert!(claims.os.paths.contains(Path::new(OUTSIDE_CLAIM)));
        assert!(claims.os.paths.is_subset(&claims.all.paths));
        // Taken once.
        assert!(out.take_claims().all.is_empty());
    }

    /// Item 3: claims of a kind the cataloger did not declare cost it its
    /// whole output.
    #[test]
    fn undeclared_claims_discard_the_output() {
        let dir = tree(&[FILE_A, FILE_B]);
        let a = Synthetic::new(ID_A, Behaviour::UndeclaredClaims);
        let b = Synthetic::new(ID_B, Behaviour::Entries);
        let mut out = run(dir.path(), &[&a, &b]);
        assert_eq!(out.ids(), vec![ID_B]);
        assert_eq!(records(&mut out), [(ID_A.as_str(), Reason::UndeclaredFact, None)]);
        assert!(out.take_claims().all.is_empty());
        // An OS claim from a cataloger that declares the other kind, and
        // the reverse, are undeclared too.
        for (behaviour, declared) in [(Behaviour::OsClaims, ClaimKind::Other), (Behaviour::EveryKind, ClaimKind::Os)] {
            let a = Synthetic::new(ID_A, behaviour).declaring(declared);
            let mut out = run(dir.path(), &[&a]);
            assert!(out.ids().is_empty());
            assert_eq!(records(&mut out), [(ID_A.as_str(), Reason::UndeclaredFact, None)]);
        }
    }

    /// Item 4: a cataloger that fails contributes no claims.
    #[test]
    fn a_failed_cataloger_contributes_no_claims() {
        let dir = tree(&[FILE_A]);
        let a = Synthetic::new(ID_A, Behaviour::Fail).declaring(ClaimKind::Os);
        let mut out = run(dir.path(), &[&a]);
        let claims = out.take_claims();
        assert!(claims.os.is_empty() && claims.all.is_empty());
    }

    /// Items 5, 6: a claims reader is handed the claims, of both kinds, of
    /// the catalogers before it; any other cataloger is handed none.
    #[test]
    fn a_claims_reader_sees_the_claims_before_it_and_nobody_else_does() {
        let dir = tree(&[FILE_A, FILE_B, FILE_C]);
        let a = Synthetic::new(ID_A, Behaviour::OsClaims);
        let b = Synthetic::new(ID_B, Behaviour::EveryKind);
        let c = Synthetic::new(ID_C, Behaviour::Entries).reading_claims();
        let mut out = run(dir.path(), &[&a, &b, &c]);
        assert_eq!(ends(&seen(&c)), ["owned", FILE_B, FILE_A]);
        assert!(seen(&a).is_empty());
        assert!(seen(&b).is_empty(), "a cataloger that does not read claims was handed some");
        assert!(records(&mut out).is_empty());
        // The reader's view is what the scan ends with.
        assert_eq!(seen(&c), out.take_claims().all);
    }

    /// Spec 1699: a claims reader is also handed the OS-only claims, a
    /// subset of the others; a cataloger that does not read claims is
    /// handed neither.
    #[test]
    fn s1699_a_claims_reader_sees_the_os_claims_apart() {
        let dir = tree(&[FILE_A, FILE_B, FILE_C]);
        let a = Synthetic::new(ID_A, Behaviour::OsClaims);
        let b = Synthetic::new(ID_B, Behaviour::EveryKind);
        let c = Synthetic::new(ID_C, Behaviour::Entries).reading_claims();
        let mut out = run(dir.path(), &[&a, &b, &c]);
        let seen_os = |s: &Synthetic| s.seen_os_claims.lock().unwrap().clone().unwrap();
        assert_eq!(ends(&seen_os(&c)), ["owned", FILE_A]);
        assert_eq!(ends(&seen(&c)), ["owned", FILE_B, FILE_A], "control: the other claim is in the full set only");
        assert!(seen_os(&a).is_empty() && seen_os(&b).is_empty(), "a cataloger that does not read claims was handed OS claims");
        // What the reader was handed is what the scan ends with.
        assert_eq!(seen_os(&c), out.take_claims().os);
    }

    /// Spec 1960 (clarification 3): a cataloger listed first whose entries
    /// come last; control: listed first without it, its entries lead.
    #[test]
    fn s1960_entries_last_runs_first_but_lands_last() {
        let dir = tree(&[FILE_A, FILE_B]);
        let a = Synthetic::new(ID_A, Behaviour::Entries).entries_last();
        let b = Synthetic::new(ID_B, Behaviour::Entries);
        let rest = run(dir.path(), &[&a, &b]).finish();
        assert_eq!(names(&rest.entries), ["waybill-fixture-b-0", "waybill-fixture-a-0"]);
        let a = Synthetic::new(ID_A, Behaviour::Entries);
        let rest = run(dir.path(), &[&a, &b]).finish();
        assert_eq!(names(&rest.entries), ["waybill-fixture-a-0", "waybill-fixture-b-0"], "control");
    }

    /// Spec 1960 (clarification 5): an import's claims reach the shared set
    /// and a set of their own, which a claims reader is handed apart; OS
    /// and other claims stay out of it.
    #[test]
    fn s1960_imported_claims_form_their_own_set() {
        let dir = tree(&[FILE_A, FILE_B, FILE_C]);
        let a = Synthetic::new(ID_A, Behaviour::EveryKind).declaring(ClaimKind::Imported);
        let b = Synthetic::new(ID_B, Behaviour::OsClaims);
        let c = Synthetic::new(ID_C, Behaviour::Entries).reading_claims();
        let mut out = run(dir.path(), &[&a, &b, &c]);
        let seen_imported = |s: &Synthetic| s.seen_imported_claims.lock().unwrap().clone().unwrap();
        assert_eq!(ends(&seen_imported(&c)), [FILE_A]);
        assert!(seen(&c).paths.is_superset(&seen_imported(&c).paths), "imported claims are in the shared set");
        assert!(seen_imported(&a).is_empty() && seen_imported(&b).is_empty(), "a cataloger that does not read claims was handed some");
        let claims = out.take_claims();
        assert_eq!(seen_imported(&c), claims.imported);
        assert!(!claims.os.paths.iter().any(|p| claims.imported.paths.contains(p)));
        // Control: the same claims declared `Other` form no imported set.
        let a = Synthetic::new(ID_A, Behaviour::EveryKind);
        let mut out = run(dir.path(), &[&a]);
        let claims = out.take_claims();
        assert!(claims.imported.is_empty() && !claims.all.is_empty());
    }

    /// Items 7, 10: a claims reader runs without a lost producer's claims,
    /// keeps its output, and is recorded once for that producer.
    #[test]
    fn a_lost_claim_producer_is_recorded_against_each_reader() {
        let dir = tree(&[FILE_A, FILE_B, FILE_C]);
        let a = Synthetic::new(ID_A, Behaviour::Fail).declaring(ClaimKind::Os);
        let b = Synthetic::new(ID_B, Behaviour::Entries).reading_claims();
        let c = Synthetic::new(ID_C, Behaviour::Entries).reading_claims();
        let mut out = run(dir.path(), &[&a, &b, &c]);
        assert_eq!(names(&out.take_entries(ID_B)), ["waybill-fixture-b-0"]);
        assert_eq!(names(&out.take_entries(ID_C)), ["waybill-fixture-c-0"]);
        assert!(seen(&b).is_empty());
        assert_eq!(
            records(&mut out),
            [
                (ID_A.as_str(), Reason::UnsupportedLockfileVersion, None),
                (ID_B.as_str(), Reason::InputUnavailable, Some(ID_A.as_str())),
                (ID_C.as_str(), Reason::InputUnavailable, Some(ID_A.as_str())),
            ]
        );
    }

    /// Item 10: a lost cataloger that does not declare claims is not an
    /// input of a claims reader.
    #[test]
    fn a_lost_cataloger_that_does_not_claim_is_not_recorded_against_a_reader() {
        let dir = tree(&[FILE_A, FILE_B]);
        let a = Synthetic::new(ID_A, Behaviour::Fail);
        let b = Synthetic::new(ID_B, Behaviour::Entries).reading_claims();
        let mut out = run(dir.path(), &[&a, &b]);
        assert_eq!(records(&mut out), [(ID_A.as_str(), Reason::UnsupportedLockfileVersion, None)]);
    }

    /// Item 11: a claiming cataloger that is not in the list is not a lost
    /// producer.
    #[test]
    fn a_reader_with_no_producer_listed_records_nothing() {
        let dir = tree(&[FILE_B]);
        let b = Synthetic::new(ID_B, Behaviour::Entries).reading_claims();
        let mut out = run(dir.path(), &[&b]);
        assert!(records(&mut out).is_empty());
        assert!(seen(&b).is_empty());
    }

    /// A healthy producer and reader record nothing.
    #[test]
    fn a_healthy_producer_and_reader_record_nothing() {
        let dir = tree(&[FILE_A, FILE_B]);
        let a = Synthetic::new(ID_A, Behaviour::OsClaims);
        let b = Synthetic::new(ID_B, Behaviour::Entries).reading_claims();
        let mut out = run(dir.path(), &[&a, &b]);
        assert!(records(&mut out).is_empty());
        assert_eq!(ends(&seen(&b)), ["owned", FILE_A]);
    }

    /// Spec 1700: the resolved phase.
    mod s1700 {
        use super::*;
        use crate::scan_fs::catalog::testing::{component, ID_C};
        use crate::scan_fs::catalog::{Phase, ResolvedSet};
        use std::path::PathBuf;

        #[derive(Clone, Copy, PartialEq, Eq)]
        enum Late {
            /// One component per component in hand, named after it.
            Mirrors,
            /// A recoverable error.
            Fails,
            /// Package entries (the passes that read them have run).
            Entries,
            /// A main module.
            MainModule,
        }

        struct LateCataloger(Late);

        impl Cataloger for LateCataloger {
            fn id(&self) -> CatalogerId {
                crate::scan_fs::catalog::testing::ID_C
            }
            fn tags(&self) -> &'static [crate::scan_fs::catalog::Tag] {
                &[]
            }
            fn phase(&self) -> Phase {
                Phase::Resolved
            }
            fn covers(&self) -> &'static [&'static str] {
                &["generic"]
            }
            fn registration(&self, _ctx: &CatalogContext<'_>) -> anyhow::Result<ReaderRegistration> {
                Ok(ReaderRegistration::no_walk(self.id()))
            }
            fn finalize(&self, ctx: &CatalogContext<'_>, _r: &ReaderRegistration) -> Result<CatalogOutput, CatalogError> {
                match self.0 {
                    Late::Mirrors => {
                        let mut out: Vec<ResolvedComponent> =
                            ctx.resolved.components.iter().map(|c| component(&format!("late-{}", c.name))).collect();
                        out.extend(ctx.resolved.accounted.iter().map(|p| component(&format!("accounted-{}", p.display()))));
                        Ok(CatalogOutput::default().with_components(out, Vec::new()))
                    }
                    Late::Fails => Err(CatalogError::recoverable(Reason::UnreadableInput, "waybill-fixture late failure")),
                    Late::Entries => Ok(CatalogOutput::from_entries(vec![crate::scan_fs::catalog::testing::entry("x")])),
                    Late::MainModule => {
                        let mut c = component("waybill-fixture-main");
                        c.extra_annotations.insert(
                            "waybill:component-role".to_string(),
                            serde_json::Value::String("main-module".to_string()),
                        );
                        Ok(CatalogOutput::default().with_components(vec![c], Vec::new()))
                    }
                }
            }
        }

        fn run_late(cataloger: &dyn Cataloger, held: &[ResolvedComponent], accounted: &[PathBuf]) -> CatalogOutputs {
            let exclude = ExclusionSet::default();
            let options = crate::scan_fs::file_tier::FileTierOptions::OFF;
            let resolved = ResolvedSet { components: held, accounted };
            let ctx = crate::scan_fs::catalog::for_resolved_phase(Path::new("/waybill-fixture-root"), &exclude, &options, &resolved);
            run_resolved(&[cataloger], &ctx).unwrap()
        }

        fn names(out: &mut CatalogOutputs) -> Vec<String> {
            out.finish().components.into_iter().map(|c| c.name).collect()
        }

        #[test]
        fn s1700_a_resolved_phase_cataloger_sees_what_is_in_hand() {
            let held = [component("one"), component("two")];
            let mut out = run_late(&LateCataloger(Late::Mirrors), &held, &[PathBuf::from("t/x")]);
            assert!(out.take_failures().is_empty());
            assert_eq!(names(&mut out), ["late-one", "late-two", "accounted-t/x"]);
            // Control: with nothing in hand it returns nothing.
            let mut empty = run_late(&LateCataloger(Late::Mirrors), &[], &[]);
            assert!(names(&mut empty).is_empty());
        }

        #[test]
        fn s1700_a_resolved_phase_failure_is_recorded_and_loses_the_output() {
            let mut out = run_late(&LateCataloger(Late::Fails), &[component("one")], &[]);
            let failures = out.take_failures();
            assert_eq!(failures.len(), 1, "{failures:?}");
            assert_eq!((failures[0].cataloger, failures[0].reason), (ID_C.as_str(), Reason::UnreadableInput));
            assert_eq!(failures[0].ecosystems, ["generic"]);
            assert!(names(&mut out).is_empty());
        }

        #[test]
        fn s1700_package_entries_lose_the_output() {
            let mut out = run_late(&LateCataloger(Late::Entries), &[], &[]);
            let failures = out.take_failures();
            assert_eq!(failures.iter().map(|f| (f.cataloger, f.reason)).collect::<Vec<_>>(), [(ID_C.as_str(), Reason::UndeclaredFact)]);
            let rest = out.finish();
            assert!(rest.entries.is_empty() && rest.components.is_empty());
        }

        #[test]
        fn s1700_a_main_module_loses_the_output() {
            let mut out = run_late(&LateCataloger(Late::MainModule), &[], &[]);
            let failures = out.take_failures();
            assert_eq!(failures.iter().map(|f| (f.cataloger, f.reason)).collect::<Vec<_>>(), [(ID_C.as_str(), Reason::UndeclaredFact)]);
            assert!(names(&mut out).is_empty());
        }

        /// A tree-phase cataloger in the resolved list is not run, and is
        /// recorded.
        #[test]
        fn s1700_a_tree_cataloger_in_the_resolved_list_is_rejected() {
            let tree = Synthetic::new(ID_A, Behaviour::Entries);
            let mut out = run_late(&tree, &[], &[]);
            let failures = out.take_failures();
            assert_eq!(failures.iter().map(|f| (f.cataloger, f.reason)).collect::<Vec<_>>(), [(ID_A.as_str(), Reason::RegistrationFailed)]);
            assert!(tree.order.lock().unwrap().is_empty(), "it ran");
        }

        /// A resolved-phase cataloger in a tree list is not run, and is
        /// recorded; the tree cataloger beside it runs.
        #[test]
        fn s1700_a_resolved_cataloger_in_a_tree_list_is_rejected() {
            let (tree, late) = (Synthetic::new(ID_A, Behaviour::Entries), LateCataloger(Late::Mirrors));
            let (admitted, rejected) = crate::scan_fs::catalog::inputs::admit(&[&tree, &late]);
            assert_eq!(admitted.iter().map(|c| c.id()).collect::<Vec<_>>(), [ID_A]);
            assert_eq!(rejected.iter().map(|f| (f.cataloger, f.reason)).collect::<Vec<_>>(), [(ID_C.as_str(), Reason::RegistrationFailed)]);
        }

        /// The built-in resolved list holds the file tier only, and admits
        /// it; neither tree list holds it.
        #[test]
        fn s1700_the_built_in_lists_hold_the_file_tier_in_its_phase() {
            use crate::scan_fs::catalog::builtin::{BUILTIN_CATALOGERS, RESOLVED_CATALOGERS, SCAN_CATALOGERS};
            use crate::scan_fs::walk_registry::ReaderId;
            assert_eq!(RESOLVED_CATALOGERS.iter().map(|c| c.id()).collect::<Vec<_>>(), [ReaderId::FILE_TIER]);
            let (admitted, rejected) =
                crate::scan_fs::catalog::inputs::admit_in(Phase::Resolved, RESOLVED_CATALOGERS);
            assert_eq!(admitted.len(), 1);
            assert!(rejected.is_empty());
            assert!(BUILTIN_CATALOGERS.iter().chain(SCAN_CATALOGERS.iter()).all(|c| c.id() != ReaderId::FILE_TIER));
            assert!(BUILTIN_CATALOGERS.iter().chain(SCAN_CATALOGERS.iter()).all(|c| c.phase() == Phase::Tree));
        }
    }

    /// Spec 1721: the closure read's status, which the declaring pass reads.
    mod s1721 {
        use super::*;
        use crate::scan_fs::catalog::builtin::SCAN_WIDE_CATALOGERS;
        use crate::scan_fs::walk_registry::ReaderId;

        /// A deselected scan-wide cataloger has the status `Deselected`,
        /// which `finalize_unwalked` sets itself, since it drops such a
        /// cataloger before `finalize_all`. Its one C255 entry is unchanged.
        /// (At the base this had no status: the T001 probe.)
        #[test]
        fn s1721_a_deselected_unwalked_cataloger_has_a_status() {
            let exclude = ExclusionSet::default();
            let options = crate::scan_fs::file_tier::FileTierOptions::OFF;
            let resolved = crate::scan_fs::catalog::ResolvedSet::EMPTY;
            let deselected: std::collections::BTreeSet<CatalogerId> = [ReaderId::NIX_CLOSURE].into_iter().collect();
            let ctx = CatalogContext {
                deselected: &deselected,
                ..crate::scan_fs::catalog::for_resolved_phase(Path::new("/waybill-fixture-root"), &exclude, &options, &resolved)
            };
            let mut out = run_unwalked(SCAN_WIDE_CATALOGERS, &ctx).unwrap();
            let failures = out.take_failures();
            assert_eq!(
                failures.iter().map(|f| (f.cataloger, f.reason, f.input)).collect::<Vec<_>>(),
                [("nix_closure", Reason::Deselected, None)],
                "exactly one C255 entry, the cataloger's own"
            );
            assert_eq!(out.take_statuses().get(&ReaderId::NIX_CLOSURE), Some(&CatalogerStatus::Deselected));
        }
    }

    /// Spec 1701: the scan-wide list and its runner.
    mod s1701 {
        use super::*;
        use crate::scan_fs::catalog::builtin::{BUILTIN_CATALOGERS, RESOLVED_CATALOGERS, SCAN_CATALOGERS, SCAN_WIDE_CATALOGERS};
        use crate::scan_fs::catalog::Phase;
        use crate::scan_fs::walk_registry::ReaderId;

        /// The closure read is the scan-wide list's one cataloger, in the
        /// tree phase, and in no other list: under `--no-package-db` the
        /// package readers' lists do not run, and the closure always has.
        #[test]
        fn s1701_the_closure_read_is_scan_wide_only() {
            assert_eq!(SCAN_WIDE_CATALOGERS.iter().map(|c| c.id()).collect::<Vec<_>>(), [ReaderId::NIX_CLOSURE]);
            assert!(SCAN_WIDE_CATALOGERS.iter().all(|c| c.phase() == Phase::Tree));
            let elsewhere = BUILTIN_CATALOGERS.iter().chain(SCAN_CATALOGERS.iter()).chain(RESOLVED_CATALOGERS.iter());
            assert!(elsewhere.into_iter().all(|c| c.id() != ReaderId::NIX_CLOSURE));
            let (admitted, rejected) = crate::scan_fs::catalog::inputs::admit(SCAN_WIDE_CATALOGERS);
            assert_eq!(admitted.len(), 1);
            assert!(rejected.is_empty());
        }

        /// `run_unwalked` runs a tree-phase cataloger with no walk, and
        /// rejects a resolved-phase one.
        #[test]
        fn s1701_run_unwalked_runs_tree_catalogers_only() {
            let exclude = ExclusionSet::default();
            let options = crate::scan_fs::file_tier::FileTierOptions::OFF;
            let resolved = crate::scan_fs::catalog::ResolvedSet::EMPTY;
            let ctx = crate::scan_fs::catalog::for_resolved_phase(Path::new("/waybill-fixture-root"), &exclude, &options, &resolved);
            let mut out = run_unwalked(SCAN_WIDE_CATALOGERS, &ctx).unwrap();
            assert!(out.take_failures().is_empty());
            // The closure was not requested, so it returns nothing.
            assert!(out.resolve(&crate::scan_fs::package_db::nix::closure::READ).is_none());
            let mut out = run_unwalked(RESOLVED_CATALOGERS, &ctx).unwrap();
            let failures = out.take_failures();
            assert_eq!(failures.iter().map(|f| (f.cataloger, f.reason)).collect::<Vec<_>>(), [("file", Reason::RegistrationFailed)]);
        }
    }

    /// Spec 2005 (D3): `attach` names each lost file once per reader, adds
    /// nothing for a cataloger whose whole output was lost, and appends a
    /// name it could not form to that reader's C341 fact.
    #[test]
    fn s2005_attach_records_what_was_skipped() {
        use crate::scan_fs::catalog::losses::{Lost, Sink, Unnamed};
        use crate::scan_fs::package_db::identity_records::{UnnamedReason, UNNAMED_DECLARATIONS};
        use crate::scan_fs::walk_registry::ReaderId;
        let root = std::path::Path::new("/scan");
        let mut out = CatalogOutputs::default();
        out.outputs.push((ReaderId::NUGET, CatalogOutput::from_entries(Vec::new())));
        out.statuses.insert(ReaderId::GEM, CatalogerStatus::Lost);
        let sink = Sink {
            unreadable: vec![
                (ReaderId::PIP, root.join("uv.lock"), Lost::Unreadable),
                (ReaderId::PIP, root.join("uv.lock"), Lost::Unreadable),
                (ReaderId::GEM, root.join("Gemfile.lock"), Lost::Unreadable),
            ],
            unnamed: vec![(ReaderId::NUGET, "<PackageReference>".to_string(), root.join("app.csproj"), Unnamed::NotAPurl)],
        };
        out.attach(sink, root);
        let lost: Vec<(&str, Option<&str>)> = out.failures.iter().map(|f| (f.cataloger, f.file.as_deref())).collect();
        assert_eq!(lost, [("pip", Some("uv.lock"))], "once, and nothing for the lost gem reader");
        assert!(out.failures.iter().all(|f| f.reason == Reason::UnreadableEntry));
        let unnamed = out.resolve(&UNNAMED_DECLARATIONS).unwrap();
        assert_eq!(unnamed.len(), 1);
        assert_eq!((unnamed[0].file.as_str(), unnamed[0].reason), ("app.csproj", UnnamedReason::NameNotAPurl { reader: "nuget" }));
    }

    /// Spec 2007 (#2156): each kind of record becomes its own C255 reason or
    /// C341 reason; the same file twice for one reason is one entry, and for
    /// two reasons is two.
    #[test]
    fn s2007_attach_records_each_reason() {
        use crate::scan_fs::catalog::losses::{Lost, Sink, Unnamed};
        use crate::scan_fs::package_db::identity_records::{UnnamedReason, UNNAMED_DECLARATIONS};
        use crate::scan_fs::walk_registry::ReaderId;
        let root = std::path::Path::new("/scan");
        let mut out = CatalogOutputs::default();
        let sink = Sink {
            unreadable: vec![
                (ReaderId::MAVEN, root.join("app.jar"), Lost::Limit),
                (ReaderId::MAVEN, root.join("app.jar"), Lost::Limit),
                (ReaderId::MAVEN, root.join("app.jar"), Lost::Unreadable),
                (ReaderId::HASKELL, root.join("b.cabal"), Lost::NotRead),
                (ReaderId::SWIFT, root.join("Package.resolved"), Lost::UnsupportedVersion),
            ],
            unnamed: vec![(ReaderId::HASKELL, "https://example.invalid/x.git".to_string(), root.join("stack.yaml.lock"), Unnamed::FormNotRead)],
        };
        out.attach(sink, root);
        let lost: Vec<(&str, &str, Option<&str>)> =
            out.failures.iter().map(|f| (f.cataloger, f.reason.wire(), f.file.as_deref())).collect();
        assert_eq!(
            lost,
            [
                ("maven", "limit-reached", Some("app.jar")),
                ("maven", "unreadable-entry", Some("app.jar")),
                ("haskell", "lockfile-not-read", Some("b.cabal")),
                ("swift", "unsupported-lockfile-version", Some("Package.resolved")),
            ]
        );
        let unnamed = out.resolve(&UNNAMED_DECLARATIONS).unwrap();
        assert_eq!(unnamed[0].reason, UnnamedReason::FormNotRead { reader: "haskell" });
        assert_eq!(unnamed[0].reason.as_str(), "form-not-read");
    }
}
