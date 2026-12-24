use std::collections::BTreeMap;

use serde_json::json;

use waybill_common::attestation::integrity::TraceIntegrity;
use waybill_common::resolution::ResolvedComponent;

/// The CycloneDX `compositions[]` aggregate for the scan target itself.
///
/// Derived from trace integrity, NOT from ecosystem membership:
/// probe-attach failure -> `"unknown"`; ring-buffer overflow or drops
/// -> `"incomplete"`; otherwise `"incomplete_first_party_only"`.
///
/// Shared with the SPDX bridges (#1001), which previously carried only
/// `complete_ecosystems` on the rationale that consumers "can
/// reconstruct the aggregate claim from membership". They cannot: this
/// depends on the trace, so an SPDX consumer had no way to recover it.
pub fn target_aggregate(integrity: &TraceIntegrity) -> &'static str {
    let has_probe_failures = !integrity.uprobe_attach_failures.is_empty()
        || !integrity.kprobe_attach_failures.is_empty();
    let has_data_loss = integrity.ring_buffer_overflows > 0 || integrity.events_dropped > 0;
    if has_probe_failures {
        "unknown"
    } else if has_data_loss {
        "incomplete"
    } else {
        "incomplete_first_party_only"
    }
}

/// The scan root's own dependency claim: trace integrity is clean, there are
/// components, and (milestone 1278) the closure read consulted every
/// declaration. Read only through [`Coverage::root_complete`], so CycloneDX's
/// root record, the SPDX bridges' E1 condition and SPDX 3's root claim cannot
/// disagree (spec 1654).
fn root_claim_complete(
    integrity: &TraceIntegrity,
    components: &[ResolvedComponent],
    closure_read_partial: bool,
) -> bool {
    target_aggregate(integrity) == "incomplete_first_party_only" && !components.is_empty() && !closure_read_partial
}

/// Milestone 1069 (#878) — which components carry a dependency-graph claim.
///
/// The one predicate behind both CycloneDX `compositions[].dependencies` and
/// SPDX 3 relationship `completeness`, so the two formats agree by
/// construction rather than by two copies of the same rule. Since spec 1677 it
/// is a projection of [`Coverage`].
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct DependencyClaims {
    /// Components whose ecosystem's dependency graph was resolved.
    pub complete: std::collections::HashSet<String>,
    /// Every other covered component.
    pub unknown: std::collections::HashSet<String>,
    /// The scan root's own dependency claim: trace integrity is clean and
    /// there are components.
    pub root_complete: bool,
    /// Spec 1692: a cataloger's results are missing, so the root's
    /// dependency list is not complete even when the root is a member of
    /// an ecosystem whose claim is.
    pub root_lowered: bool,
}

/// Spec 1677 — the group file-tier components are covered under. Not a PURL
/// type: their PURL is in-process identity only (milestone 133).
pub(crate) const FILE_TIER_GROUP: &str = "file-tier";

/// Spec 1677 (#1765, #1766) — a covered group's `assemblies` aggregate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Aggregate {
    Complete,
    Incomplete,
    Unknown,
}

impl Aggregate {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Complete => "complete",
            Self::Incomplete => "incomplete",
            Self::Unknown => "unknown",
        }
    }
}

/// Spec 1677 — what one document says about one group: an ecosystem (PURL
/// type), or [`FILE_TIER_GROUP`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct EcosystemCoverage {
    /// Every component of the group, as bom-refs, in component order, each once
    /// (CycloneDX 1.6 requires unique items).
    pub refs: Vec<String>,
    pub assemblies: Aggregate,
    pub dependencies_complete: bool,
    /// Spec 1986 (research R3): the refs whose component carries the
    /// dependencies-unread mark, in `refs` order. They claim `unknown`
    /// whatever `dependencies_complete` says for the rest of the group.
    pub unread: Vec<String>,
}

impl EcosystemCoverage {
    /// The refs whose dependencies the group claims `complete`.
    fn read_refs(&self) -> Vec<String> {
        self.refs.iter().filter(|r| !self.unread.contains(r)).cloned().collect()
    }
}

/// Spec 1677 — one decision per document, read by CycloneDX `compositions`,
/// the SPDX 2.3 and SPDX 3 E1 annotation, and SPDX 3 dependency-claims, so
/// none of them can say something the others do not.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Coverage {
    pub ecosystems: BTreeMap<String, EcosystemCoverage>,
    pub root_complete: bool,
    /// Spec 1692: a cataloger's results are missing, so the root's own
    /// dependency claim is stated as `incomplete` (a known gap) or
    /// `unknown` (a failure), whatever its ecosystem's claim is. Never
    /// `Complete`; `None` when no cataloger was lost.
    pub root_lowered: Option<Aggregate>,
}

impl Coverage {
    /// The E1 payload: groups whose `assemblies` is `complete`, sorted.
    pub(crate) fn complete_ecosystems(&self) -> Vec<String> {
        self.ecosystems
            .iter()
            .filter(|(_, e)| e.assemblies == Aggregate::Complete)
            .map(|(k, _)| k.clone())
            .collect()
    }

    /// Whether CycloneDX emits at least one `aggregate: "complete"` record:
    /// the condition catalog row E1 keys on (#1001), so the SPDX bridges fire
    /// on exactly it.
    pub(crate) fn has_complete_record(&self) -> bool {
        self.root_complete
            || self.ecosystems.values().any(|e| {
                e.assemblies == Aggregate::Complete || (e.dependencies_complete && e.refs.len() > e.unread.len())
            })
    }

    pub(crate) fn dependency_claims(&self) -> DependencyClaims {
        let mut claims = DependencyClaims {
            root_complete: self.root_complete,
            root_lowered: self.root_lowered.is_some(),
            ..Default::default()
        };
        for e in self.ecosystems.values() {
            if e.dependencies_complete {
                claims.complete.extend(e.read_refs());
                claims.unknown.extend(e.unread.iter().cloned());
            } else {
                claims.unknown.extend(e.refs.iter().cloned());
            }
        }
        claims
    }
}

/// Spec 1677 — what the reason codes say about inventory, as opposed to
/// edges (`measurements/survey.md`, research R3).
#[derive(Debug, Default, Clone, PartialEq, Eq)]
struct InventorySignal {
    /// Ecosystems a code names as possibly missing members.
    named: std::collections::HashSet<String>,
    /// Spec 1692: ecosystems a failed cataloger covers. What is missing is
    /// not known, so their inventory is `unknown`, not `incomplete`.
    failed: std::collections::HashSet<String>,
    /// A closure read gap: an unconsulted declaration or an unread member may
    /// hide a package of any ecosystem, so every one is affected (decided at
    /// spec 1677's T006 checkpoint; milestone 1278's reasoning for the root
    /// claim, applied per ecosystem).
    every: bool,
}

/// Classify every reason code. No `_` arm: a new code does not compile until
/// it is classified (#892).
fn inventory_signal(gc: &crate::generate::graph_completeness::GraphCompletenessResult) -> InventorySignal {
    use crate::generate::graph_completeness::ReasonCode;
    let mut s = InventorySignal::default();
    for code in &gc.reason_codes {
        match code {
            // Only the design-tier cause: an unresolved declaration's own
            // dependencies are absent. The analyzed-tier cause may come from a
            // whole inventory (a binary's BuildInfo).
            ReasonCode::TransitiveEdgesUnresolvable { inventory, .. } => s.named.extend(inventory.iter().cloned()),
            ReasonCode::ManifestUnread { ecosystem, .. } => s.named.extend(ecosystem.split(", ").map(str::to_string)),
            // Spec 1994 (#1339): so may a manifest read partly.
            ReasonCode::ManifestPartial { ecosystem, .. } => s.named.extend(ecosystem.split(", ").map(str::to_string)),
            // Spec 1981: a declaration not read is a component missing from
            // that reader's ecosystem (Gradle's components are `pkg:maven`).
            ReasonCode::DeclarationsUnread { counts } => {
                s.named.extend(counts.iter().map(|(reader, _)| unread_reader_ecosystem(reader).to_string()))
            }
            // Spec 1992: a declared dependency that resolved to nothing is a
            // component missing from that ecosystem.
            ReasonCode::DeclaredDependenciesUnresolved { counts } => {
                s.named.extend(counts.iter().map(|(ecosystem, _)| ecosystem.clone()))
            }
            ReasonCode::ProjectDiscoveryScope { ecosystems, .. } => s.named.extend(ecosystems.iter().cloned()),
            ReasonCode::ClosureDeclarationsUnconsulted { .. } | ReasonCode::ClosureContentsUnread { .. } => {
                s.every = true;
            }
            // Edges only: the components exist; what is missing or doubtful is
            // how they connect, which `dependencies` already answers.
            ReasonCode::WorkspacePeerDetectionDegraded { .. }
            | ReasonCode::RootSelectionAmbiguous { .. }
            | ReasonCode::RootSelectionFailed
            | ReasonCode::EdgeResolutionDegraded { .. }
            | ReasonCode::GoTransitiveCoverageDegraded { .. }
            | ReasonCode::GoWorkspaceModeAnomaly { .. }
            | ReasonCode::OrphanedComponentsDetected { .. }
            | ReasonCode::MultiEcosystemPartialRoot { .. }
            | ReasonCode::BootLibraryEdgesIncomplete { .. }
            // Spec 1995 (#1207): file-tier components are not any
            // ecosystem's inventory, so no ecosystem record is lowered.
            | ReasonCode::FileComponentsUnattached { .. } => {}
            // Spec 1692 (FR-008): a known gap leaves members of what the
            // cataloger covers out of the document. Spec 1703: so does a
            // deselection, the operator's own known gap (FR-009a).
            ReasonCode::CatalogerInputUnsupported { ecosystems, .. }
            | ReasonCode::CatalogerDeselected { ecosystems, .. }
            // Spec 1994 (#1864): so does a part of an input lost.
            | ReasonCode::CatalogerInputPartial { ecosystems, .. }
            // Spec 2004 (#2040): and a file under a skipped directory.
            | ReasonCode::InputsInSkippedDirectories { ecosystems, .. } => s.named.extend(ecosystems.iter().cloned()),
            // Spec 2004 (#2077): an input no reader reads leaves out what it
            // declares, in the ecosystem its kind's packages are named in.
            ReasonCode::InputsWithoutReader { kinds } => s.named.extend(kinds.iter().filter_map(|k| kind_ecosystem(k)).map(str::to_string)),
            // A failure: what is missing is not known.
            ReasonCode::CatalogerFailed { ecosystems, .. }
            // Spec 1693: so is a cataloger that ran without an input.
            | ReasonCode::CatalogerInputUnavailable { ecosystems, .. } => s.failed.extend(ecosystems.iter().cloned()),
        }
    }
    s
}

/// A first-party main module, kept or demoted under a root override. Never
/// evidence that its ecosystem's inventory is whole (#1766).
fn is_project(c: &ResolvedComponent) -> bool {
    c.extra_annotations.get("waybill:component-role").and_then(|v| v.as_str()) == Some("main-module")
        || c.extra_annotations
            .get(crate::generate::root_selector::DEMOTED_FROM_MAIN_MODULE_KEY)
            .and_then(|v| v.as_str())
            == Some("true")
}

fn is_file_tier(c: &ResolvedComponent) -> bool {
    c.extra_annotations.get(crate::scan_fs::file_tier::COMPONENT_TIER_KEY).and_then(|v| v.as_str())
        == Some(crate::scan_fs::file_tier::COMPONENT_TIER_FILE_VALUE)
}

/// A version that came from a lockfile, database, closure or artifact, not a
/// declaration.
fn is_resolved(c: &ResolvedComponent) -> bool {
    matches!(c.sbom_tier, Some(waybill_common::types::vocab::SbomTier::Source | waybill_common::types::vocab::SbomTier::Deployed | waybill_common::types::vocab::SbomTier::Build | waybill_common::types::vocab::SbomTier::Analyzed))
}

/// Spec 1692 — what lost catalogers do to the root's own dependency claim:
/// `Unknown` when any failed, `Incomplete` when every loss is a known gap,
/// `None` when no cataloger was lost.
pub(crate) fn root_loss(failures: &[crate::scan_fs::catalog::failures::CatalogFailure]) -> Option<Aggregate> {
    use crate::scan_fs::catalog::failures::Loss;
    let mut loss = None;
    for f in failures {
        match Loss::of(f.reason) {
            Loss::Failure | Loss::InputUnavailable => return Some(Aggregate::Unknown),
            // Spec 1703: a deselection is a known gap (FR-009a).
            // Spec 1994 (#1864): so does a part of an input lost.
            // Spec 2004 (#2040): and a file under a skipped directory.
            Loss::KnownGap | Loss::Chosen | Loss::Partial | Loss::Skipped => loss = Some(Aggregate::Incomplete),
            // Spec 1703 (FR-009): lowers nothing on its own account.
            Loss::InputChosen => {}
        }
    }
    loss
}

/// Spec 1677 — decide [`Coverage`] for one document (data-model.md).
///
/// - `inventory_evidence`: the ecosystems `scan_fs` saw an entry that
///   enumerates the whole ecosystem for, main modules excluded.
/// - `graph`: the document's completeness result. Its reason codes decide
///   what is degraded, and its reachable set decides `dependencies`. `None`
///   only for callers with no completeness result, where every component
///   counts as reached and nothing as degraded.
pub(crate) fn coverage(
    components: &[ResolvedComponent],
    inventory_evidence: &[String],
    graph: Option<&crate::generate::graph_completeness::GraphCompletenessResult>,
    integrity: &TraceIntegrity,
    // Milestone 1278 (#1348): the root claim's own input, unchanged.
    closure_read_partial: bool,
    // Spec 1683 (FR-004, research R6): an archive was not descended into, so
    // what it holds is unknown and no ecosystem's inventory can be complete.
    opaque_archives: bool,
    // Spec 1692 (FR-008): a cataloger's results are missing, so the root's
    // own dependency claim is `incomplete` (a known gap) or `unknown` (a
    // failure); see [`root_loss`]. The per-ecosystem effect comes from the
    // completeness result's reason codes, not from this value.
    root_lowered: Option<Aggregate>,
) -> Coverage {
    let signal = graph.map(inventory_signal).unwrap_or_default();
    let degraded = graph.map(degraded_ecosystems).unwrap_or_default();
    // Spec 2004 (#2077): an input no reader reads may declare the root's own
    // dependencies, so the root's list is not proven complete.
    let root_lowered = root_lowered.or_else(|| {
        graph
            .filter(|g| {
                g.reason_codes
                    .iter()
                    .any(|c| matches!(c, crate::generate::graph_completeness::ReasonCode::InputsWithoutReader { .. }))
            })
            .map(|_| Aggregate::Incomplete)
    });
    let reached = |c: &ResolvedComponent| match graph {
        // Spec 1541: reachability is keyed by component, not PURL.
        Some(g) => g.reachable_set.contains(&crate::generate::graph_completeness::node_key(c)),
        None => true,
    };

    let mut groups: BTreeMap<String, Vec<&ResolvedComponent>> = BTreeMap::new();
    for c in components {
        let key = if is_file_tier(c) { FILE_TIER_GROUP.to_string() } else { c.purl.ecosystem().to_string() };
        groups.entry(key).or_default().push(c);
    }

    let mut ecosystems = BTreeMap::new();
    for (key, members) in groups {
        let mut seen = std::collections::HashSet::new();
        let refs: Vec<String> = members
            .iter()
            .map(|c| c.purl.as_str().to_string())
            .filter(|r| seen.insert(r.clone()))
            .collect();
        // Spec 1986 (research R3): a member whose own dependency list the scan
        // did not read claims `unknown`, alone.
        let marked: std::collections::HashSet<&str> = members
            .iter()
            .filter(|c| crate::scan_fs::package_db::DependenciesUnread::of(&c.extra_annotations).is_some())
            .map(|c| c.purl.as_str())
            .collect();
        let unread: Vec<String> = refs.iter().filter(|r| marked.contains(r.as_str())).cloned().collect();
        let (assemblies, dependencies_complete) = if key == FILE_TIER_GROUP {
            // Unattributed files: waybill makes no claim that the file
            // inventory is exhaustive, nor about their edges (research R2).
            (Aggregate::Unknown, false)
        } else {
            let others: Vec<&&ResolvedComponent> = members.iter().filter(|c| !is_project(c)).collect();
            let inventory_degraded = signal.every || signal.named.contains(&key);
            let evidence = inventory_evidence.iter().any(|e| e == &key);
            // Spec 1683 (FR-004): an archive not opened turns what would be
            // `complete` into `incomplete`.
            let complete = !inventory_degraded && (others.is_empty() || evidence);
            let assemblies = if signal.failed.contains(&key) {
                // Spec 1692: a cataloger covering this ecosystem failed.
                Aggregate::Unknown
            } else if complete && !opaque_archives {
                Aggregate::Complete
            } else if complete || others.iter().any(|c| is_resolved(c)) {
                Aggregate::Incomplete
            } else {
                Aggregate::Unknown
            };
            // Milestone 866: all-or-nothing per ecosystem. Spec 1677 (T006):
            // a closure read gap withholds it everywhere.
            let deps = members.iter().all(|c| reached(c)) && !degraded.contains(&key) && !signal.every;
            (assemblies, deps)
        };
        ecosystems.insert(key, EcosystemCoverage { refs, assemblies, dependencies_complete, unread });
    }
    Coverage {
        ecosystems,
        // Spec 1986 (research R3): a project whose declared dependencies the
        // scan did not emit leaves the root's own list unproven.
        root_complete: root_lowered.is_none()
            && root_claim_complete(integrity, components, closure_read_partial)
            && !components.iter().any(|c| {
                crate::scan_fs::package_db::DependenciesUnread::of(&c.extra_annotations)
                    == Some(crate::scan_fs::package_db::DependenciesUnread::Declarations)
            }),
        root_lowered,
    }
}

/// Milestone 866 (#871) — ecosystems whose resolution did not actually
/// complete, derived from the completeness reason codes so the native fields
/// and `waybill:graph-completeness` cannot disagree.
/// Spec 2004 (#2077): the purl ecosystem the packages an input of this C348
/// kind declares are named in, where waybill would name them in one.
fn kind_ecosystem(kind: &str) -> Option<&'static str> {
    match kind {
        "deno" => Some("npm"),
        "python-pipenv" | "python-pixi" | "python-setuptools" | "python-conda" => Some("pypi"),
        "compose" => Some("docker"),
        _ => None,
    }
}

/// Spec 1981: the purl ecosystem of a reader named in `declarations-unread`.
/// Spec 1995 (#2126): the table is `waybill_common`'s, which the corpus
/// check reads too.
fn unread_reader_ecosystem(reader: &str) -> &str {
    waybill_common::types::vocab::reader_ecosystem(reader)
}

pub(crate) fn degraded_ecosystems(
    gc: &crate::generate::graph_completeness::GraphCompletenessResult,
) -> std::collections::HashSet<String> {
    use crate::generate::graph_completeness::ReasonCode;
    let mut degraded = std::collections::HashSet::new();
    for code in &gc.reason_codes {
        match code {
            // Spec 1986 (research R4): an ecosystem named only through an
            // unread dependency list is `unknown` per component, not whole.
            ReasonCode::TransitiveEdgesUnresolvable { ecosystems, unread_only, .. } => {
                degraded.extend(ecosystems.iter().filter(|e| !unread_only.contains(e)).cloned());
            }
            ReasonCode::GoTransitiveCoverageDegraded { .. } => {
                degraded.insert("golang".to_string());
            }
            // Milestone 1273 FR-005 — an ecosystem whose manifest went
            // unread has not completed its resolution, which is exactly
            // what this function reports.
            //
            // The `_ => {}` arm below is why this arm has to be written
            // explicitly: without it the new variant is silently dropped
            // here, CycloneDX's native `compositions[]` keeps saying
            // `complete`, and `waybill:graph-completeness` says otherwise —
            // the disagreement this function's doc comment exists to
            // prevent. An enum allowlist falling out of date has bitten
            // this repository before (#892, ~2 years undetected).
            ReasonCode::ManifestUnread { ecosystem, .. } | ReasonCode::ManifestPartial { ecosystem, .. } => {
                degraded.extend(ecosystem.split(", ").map(str::to_string));
            }
            // Spec 1652 (FR-005) — an ecosystem `--project-discovery` dropped
            // projects from is not complete in this document, however the
            // graph that remains reads. Explicit for the same reason as the
            // arm above: the `_` arm would drop it silently (#892).
            ReasonCode::ProjectDiscoveryScope { ecosystems, .. } => {
                degraded.extend(ecosystems.iter().cloned());
            }
            // Spec 1981 — declarations went unread, so the ecosystem's
            // components are not all here. Explicit for the reason above.
            ReasonCode::DeclarationsUnread { counts } => {
                degraded.extend(counts.iter().map(|(reader, _)| unread_reader_ecosystem(reader).to_string()));
            }
            // Spec 1992 — a declared dependency resolved to nothing, so the
            // ecosystem's components are not all here.
            ReasonCode::DeclaredDependenciesUnresolved { counts } => {
                degraded.extend(counts.iter().map(|(ecosystem, _)| ecosystem.clone()));
            }
            // Spec 1653 (FR-005) — boot libraries are Hackage packages; their
            // edges are incomplete, so the ecosystem's graph is not complete.
            ReasonCode::BootLibraryEdgesIncomplete { .. } => {
                degraded.insert("hackage".to_string());
            }
            // Spec 1692 (FR-008) — what a lost cataloger covers has not
            // completed its resolution, for a known gap and a failure
            // alike. Explicit for the same reason as the arms above: the
            // `_` arm would drop them silently (#892).
            ReasonCode::CatalogerInputUnsupported { ecosystems, .. }
            | ReasonCode::CatalogerFailed { ecosystems, .. }
            | ReasonCode::CatalogerInputUnavailable { ecosystems, .. }
            | ReasonCode::CatalogerDeselected { ecosystems, .. }
            | ReasonCode::CatalogerInputPartial { ecosystems, .. }
            // Spec 2004 (#2040). Explicit for the reason above.
            | ReasonCode::InputsInSkippedDirectories { ecosystems, .. } => {
                degraded.extend(ecosystems.iter().cloned());
            }
            // Spec 2004 (#2077). Explicit for the reason above.
            ReasonCode::InputsWithoutReader { kinds } => {
                degraded.extend(kinds.iter().filter_map(|k| kind_ecosystem(k)).map(str::to_string));
            }
            _ => {}
        }
    }
    degraded
}

/// Build the CycloneDX `compositions[]` section from [`Coverage`].
///
/// Per group, in key order (data-model.md):
/// - `assemblies` `complete` with `dependencies` complete: one
///   `{complete, assemblies, dependencies}` record (the milestone 866 shape);
/// - `assemblies` `complete` without: `{complete, assemblies}`, and the refs
///   join the shared `{unknown, dependencies}` record;
/// - `assemblies` `incomplete`/`unknown`: `{<aggregate>, assemblies}`, plus a
///   `{complete, dependencies}` record when the graph was resolved, else the
///   refs join the shared `unknown` record.
///
/// Then the shared `unknown` dependencies record, the target record (its
/// `aggregate` encodes trace integrity, raw counters on `metadata.properties`
/// since CDX 1.6 forbids `properties` here), and the root's own claim.
pub fn build_compositions(integrity: &TraceIntegrity, target_ref: &str, coverage: &Coverage) -> serde_json::Value {
    let mut out: Vec<serde_json::Value> = Vec::new();
    let mut unresolved: Vec<String> = Vec::new();
    for e in coverage.ecosystems.values() {
        // Spec 1986 (research R3): unread refs leave the `complete`
        // dependencies record for the shared `unknown` one.
        let read = e.read_refs();
        match (e.assemblies, e.dependencies_complete) {
            (Aggregate::Complete, true) if !read.is_empty() => {
                out.push(json!({ "aggregate": "complete", "assemblies": e.refs, "dependencies": read }));
                unresolved.extend(e.unread.iter().cloned());
            }
            (aggregate, true) => {
                out.push(json!({ "aggregate": aggregate.as_str(), "assemblies": e.refs }));
                if !read.is_empty() {
                    out.push(json!({ "aggregate": "complete", "dependencies": read }));
                }
                unresolved.extend(e.unread.iter().cloned());
            }
            (aggregate, false) => {
                out.push(json!({ "aggregate": aggregate.as_str(), "assemblies": e.refs }));
                unresolved.extend(e.refs.iter().cloned());
            }
        }
    }
    if !unresolved.is_empty() {
        unresolved.sort();
        unresolved.dedup();
        // CycloneDX's own vocabulary for "real components whose dependency
        // graph we could not determine" (milestone 866).
        out.push(json!({ "aggregate": "unknown", "dependencies": unresolved }));
    }

    out.push(json!({
        "aggregate": target_aggregate(integrity),
        "assemblies": [target_ref],
    }));

    // sbomqs `comp_with_dependencies` wants the primary under an
    // `aggregate: complete` record with `dependencies`. Milestone 1278: read
    // from the shared decision, never recomputed here.
    if coverage.root_complete {
        out.push(json!({
            "aggregate": "complete",
            "dependencies": [target_ref],
        }));
    }

    // Spec 1692: a cataloger's results are missing. The root's dependency
    // list is then not complete, even when the root is a main module of an
    // ecosystem whose own graph is: take it out of every other
    // `dependencies` list and state it once, as `incomplete` or `unknown`.
    if let Some(lowered) = coverage.root_lowered {
        for record in &mut out {
            let Some(deps) = record.get_mut("dependencies").and_then(|d| d.as_array_mut()) else { continue };
            deps.retain(|d| d.as_str() != Some(target_ref));
            if deps.is_empty() {
                if let Some(map) = record.as_object_mut() {
                    map.remove("dependencies");
                }
            }
        }
        out.retain(|r| r.get("assemblies").is_some() || r.get("dependencies").is_some());
        out.push(json!({
            "aggregate": lowered.as_str(),
            "dependencies": [target_ref],
        }));
    }

    json!(out)
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;
    use waybill_common::resolution::{ResolutionEvidence, ResolutionTechnique};
    use waybill_common::types::purl::Purl;

    fn clean_integrity() -> TraceIntegrity {
        TraceIntegrity {
            ring_buffer_overflows: 0,
            events_dropped: 0,
            uprobe_attach_failures: vec![],
            kprobe_attach_failures: vec![],
            partial_captures: vec![],
            bloom_filter_capacity: 100_000,
            bloom_filter_false_positive_rate: 0.01,
            filter_categories_applied: vec![],
            unresolved_relative_opens: 0,
            ..Default::default()
        }
    }

    fn make_component(purl: &str) -> ResolvedComponent {
        let p = Purl::new(purl).expect("valid purl");
        ResolvedComponent {
            build_inclusion: None,
            artifact_presence: None,
            scope_evidence: None,
            name: p.name().to_string(),
            version: p.version().unwrap_or("").to_string(),
            purl: p,
            evidence: ResolutionEvidence {
                technique: ResolutionTechnique::PackageDatabase,
                confidence: 0.85,
                source_connection_ids: vec![],
                source_file_paths: vec![],
                deps_dev_match: None,
                also: Vec::new(),
            },
            licenses: vec![],
            concluded_licenses: Vec::new(),
            hashes: vec![],
            supplier: None,
            cpes: vec![],
            advisories: vec![],
            occurrences: vec![],
            lifecycle_scope: None,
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

    fn set(items: &[&str]) -> std::collections::HashSet<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    fn tiered(purl: &str, tier: &str) -> ResolvedComponent {
        let mut c = make_component(purl);
        c.sbom_tier = Some(tier.parse().unwrap());
        c
    }

    fn main_module(purl: &str) -> ResolvedComponent {
        let mut c = tiered(purl, "source");
        c.extra_annotations.insert("waybill:component-role".into(), serde_json::json!("main-module"));
        c
    }

    fn gc_with(
        codes: Vec<crate::generate::graph_completeness::ReasonCode>,
        reachable: &[&str],
    ) -> crate::generate::graph_completeness::GraphCompletenessResult {
        let mut gc = crate::generate::graph_completeness::GraphCompletenessResult::trivially_complete();
        gc.reason_codes = codes;
        gc.reachable_set = set(reachable);
        gc
    }

    fn all_reached(cs: &[ResolvedComponent]) -> Vec<String> {
        cs.iter().map(crate::generate::graph_completeness::node_key).collect()
    }

    fn cov(
        cs: &[ResolvedComponent],
        evidence: &[&str],
        codes: Vec<crate::generate::graph_completeness::ReasonCode>,
    ) -> Coverage {
        let reach = all_reached(cs);
        let reach: Vec<&str> = reach.iter().map(String::as_str).collect();
        let ev: Vec<String> = evidence.iter().map(|s| s.to_string()).collect();
        coverage(cs, &ev, Some(&gc_with(codes, &reach)), &clean_integrity(), false, false, None)
    }

    fn of<'a>(c: &'a Coverage, eco: &str) -> &'a EcosystemCoverage {
        c.ecosystems.get(eco).unwrap_or_else(|| panic!("{eco} not covered: {c:?}"))
    }

    // ── spec 1677: coverage and the `assemblies` rule (data-model.md) ──

    /// FR-003 (#1765): every ecosystem present is covered, whatever the
    /// evidence list says.
    #[test]
    fn s1677_every_ecosystem_is_covered() {
        let cs = [tiered("pkg:hackage/a@1.0", "source"), tiered("pkg:composer/b/c@2.0", "source")];
        let c = cov(&cs, &[], vec![]);
        assert_eq!(c.ecosystems.keys().cloned().collect::<Vec<_>>(), vec!["composer", "hackage"]);
    }

    /// #1766: a main module is not evidence, and design-tier declarations the
    /// reason code names make the ecosystem `unknown` (nothing else resolved).
    #[test]
    fn s1677_design_declarations_under_a_main_module_are_unknown() {
        use crate::generate::graph_completeness::ReasonCode;
        let cs = [main_module("pkg:pypi/app@0.1.0"), tiered("pkg:pypi/a", "design"), tiered("pkg:pypi/b", "design")];
        let teu = ReasonCode::TransitiveEdgesUnresolvable { ecosystems: vec!["pypi".into()], inventory: vec!["pypi".into()], unread_only: vec![] };
        let c = cov(&cs, &["pypi"], vec![teu]);
        assert_eq!(of(&c, "pypi").assemblies, Aggregate::Unknown);
        assert!(c.complete_ecosystems().is_empty());
    }

    /// Edge case 2: a lockfile plus one leftover declaration is `incomplete`.
    #[test]
    fn s1677_resolved_plus_a_leftover_declaration_is_incomplete() {
        use crate::generate::graph_completeness::ReasonCode;
        let cs = [tiered("pkg:pypi/a@1.0", "source"), tiered("pkg:pypi/b", "design")];
        let teu = ReasonCode::TransitiveEdgesUnresolvable { ecosystems: vec!["pypi".into()], inventory: vec!["pypi".into()], unread_only: vec![] };
        assert_eq!(of(&cov(&cs, &["pypi"], vec![teu]), "pypi").assemblies, Aggregate::Incomplete);
    }

    /// Edge case 1: only project components, no declared dependencies.
    #[test]
    fn s1677_a_project_alone_is_complete() {
        let cs = [main_module("pkg:pypi/app@0.1.0")];
        assert_eq!(of(&cov(&cs, &[], vec![]), "pypi").assemblies, Aggregate::Complete);
    }

    /// Without inventory evidence, resolved components are `incomplete`
    /// (a maven JAR-only scan, research R3).
    #[test]
    fn s1677_no_evidence_is_incomplete() {
        let cs = [tiered("pkg:maven/g/a@1.0", "analyzed")];
        assert_eq!(of(&cov(&cs, &[], vec![]), "maven").assemblies, Aggregate::Incomplete);
        assert_eq!(of(&cov(&cs, &["maven"], vec![]), "maven").assemblies, Aggregate::Complete);
    }

    /// D5: the analyzed-tier cause alone (Go BuildInfo) leaves `assemblies`
    /// `complete` and withholds only `dependencies` (edge case 3).
    #[test]
    fn s1677_the_analyzed_cause_is_edges_only() {
        use crate::generate::graph_completeness::ReasonCode;
        let cs = [tiered("pkg:golang/example.com/m@v1.0.0", "analyzed")];
        let teu = ReasonCode::TransitiveEdgesUnresolvable { ecosystems: vec!["golang".into()], inventory: vec![], unread_only: vec![] };
        let c = cov(&cs, &["golang"], vec![teu]);
        assert_eq!(of(&c, "golang").assemblies, Aggregate::Complete);
        assert!(!of(&c, "golang").dependencies_complete);
    }

    /// Edge case 3, per edges-only code: `dependencies` withheld where the code
    /// names the ecosystem, `assemblies` untouched.
    #[test]
    fn s1677_edges_only_codes_leave_assemblies_complete() {
        use crate::generate::graph_completeness::ReasonCode;
        let cs = [tiered("pkg:golang/example.com/m@v1.0.0", "source"), tiered("pkg:hackage/base@4.20.2.0", "build")];
        for (code, eco, deps_withheld) in [
            (ReasonCode::GoTransitiveCoverageDegraded { missing_count: 1 }, "golang", true),
            (ReasonCode::BootLibraryEdgesIncomplete { incomplete: 1, unknown: 0 }, "hackage", true),
            (ReasonCode::EdgeResolutionDegraded { dropped_count: 2 }, "golang", false),
            (ReasonCode::OrphanedComponentsDetected { orphan_count: 1 }, "golang", false),
            (ReasonCode::MultiEcosystemPartialRoot { ecosystems: vec!["golang".into()] }, "golang", false),
        ] {
            let c = cov(&cs, &["golang", "hackage"], vec![code.clone()]);
            assert_eq!(of(&c, eco).assemblies, Aggregate::Complete, "{code:?}");
            assert_eq!(of(&c, eco).dependencies_complete, !deps_withheld, "{code:?}");
        }
    }

    /// `manifest-unread` and `project-discovery-scope` are inventory-affecting.
    #[test]
    fn s1677_unread_and_dropped_manifests_withhold_assemblies() {
        use crate::generate::graph_completeness::ReasonCode;
        let cs = [tiered("pkg:hackage/a@1.0", "source"), tiered("pkg:golang/example.com/m@v1.0.0", "source")];
        let c = cov(&cs, &["hackage", "golang"], vec![ReasonCode::ManifestUnread { ecosystem: "hackage".into(), count: 1 }]);
        assert_eq!(of(&c, "hackage").assemblies, Aggregate::Incomplete);
        assert_eq!(of(&c, "golang").assemblies, Aggregate::Complete);
        let c = cov(&cs, &["hackage", "golang"], vec![ReasonCode::ProjectDiscoveryScope { count: 1, ecosystems: vec!["golang".into()] }]);
        assert_eq!(of(&c, "golang").assemblies, Aggregate::Incomplete);
        assert_eq!(of(&c, "hackage").assemblies, Aggregate::Complete);
    }

    /// T006: either closure read-gap code withholds both claims for every
    /// ecosystem; the root claim keeps its own input.
    #[test]
    fn s1677_closure_read_gaps_withhold_every_ecosystem() {
        use crate::generate::graph_completeness::ReasonCode;
        let cs = [tiered("pkg:generic/a@1", "build"), tiered("pkg:hackage/b@1.0", "build")];
        for code in [
            ReasonCode::ClosureDeclarationsUnconsulted { declarations: 1, derivations: 1, carrier_disagreements: 0 },
            ReasonCode::ClosureContentsUnread { unread: 1, members: 2 },
        ] {
            let c = cov(&cs, &["generic", "hackage"], vec![code.clone()]);
            for e in c.ecosystems.values() {
                assert_eq!(e.assemblies, Aggregate::Incomplete, "{code:?}");
                assert!(!e.dependencies_complete, "{code:?}");
            }
        }
        assert_eq!(of(&cov(&cs, &["generic", "hackage"], vec![]), "generic").assemblies, Aggregate::Complete);
    }

    /// T008: the closure codes are present exactly when `closure_read_partial`
    /// is, so the root claim and the per-ecosystem claims read one fact.
    #[test]
    fn s1677_closure_codes_fire_exactly_when_the_read_is_partial() {
        use crate::generate::graph_completeness::{
            apply_closure_read, ClosureReadGaps, ContentsUnread, DeclarationGap, GraphCompletenessResult,
        };
        let decl = Some(DeclarationGap { declarations: 1, derivations: 1, carrier_disagreements: 0 });
        let contents = Some(ContentsUnread { unread: 1, members: 2 });
        for (declarations, contents) in [(None, None), (decl, None), (None, contents), (decl, contents)] {
            let gaps = ClosureReadGaps { declarations, contents };
            let gc = apply_closure_read(GraphCompletenessResult::trivially_complete(), Some(&gaps));
            assert_eq!(inventory_signal(&gc).every, gaps.any(), "{gaps:?}");
        }
    }

    /// File-tier components are their own group, `unknown` in both halves.
    #[test]
    fn s1677_file_tier_is_its_own_unknown_group() {
        let mut f = make_component("pkg:generic/file-tier?content-sha256=00");
        f.extra_annotations.insert(
            crate::scan_fs::file_tier::COMPONENT_TIER_KEY.into(),
            serde_json::json!(crate::scan_fs::file_tier::COMPONENT_TIER_FILE_VALUE),
        );
        let c = cov(&[f, tiered("pkg:generic/x@1", "source")], &["generic"], vec![]);
        assert_eq!(of(&c, FILE_TIER_GROUP).assemblies, Aggregate::Unknown);
        assert!(!of(&c, FILE_TIER_GROUP).dependencies_complete);
        assert_eq!(of(&c, "generic").assemblies, Aggregate::Complete);
    }

    /// Refs are unique (CycloneDX 1.6 `uniqueItems`) and in component order.
    #[test]
    fn s1677_refs_are_unique_in_component_order() {
        let cs = [tiered("pkg:generic/b@1", "build"), tiered("pkg:generic/a@1", "build"), tiered("pkg:generic/b@1", "build")];
        assert_eq!(of(&cov(&cs, &[], vec![]), "generic").refs, vec!["pkg:generic/b@1", "pkg:generic/a@1"]);
    }

    /// data-model.md record table: each shape, and every ref in exactly one
    /// `assemblies` and one `dependencies` list.
    #[test]
    fn s1677_record_shapes() {
        use crate::generate::graph_completeness::ReasonCode;
        let cs = [
            tiered("pkg:cargo/a@1", "source"),                // complete + deps
            tiered("pkg:golang/example.com/m@v1.0.0", "analyzed"), // complete, deps withheld
            tiered("pkg:maven/g/a@1.0", "analyzed"),          // incomplete (no evidence), deps complete
            tiered("pkg:pypi/p", "design"),                   // unknown, deps withheld
        ];
        let codes = vec![
            ReasonCode::GoTransitiveCoverageDegraded { missing_count: 1 },
            ReasonCode::TransitiveEdgesUnresolvable { ecosystems: vec!["pypi".into()], inventory: vec!["pypi".into()], unread_only: vec![] },
        ];
        let c = cov(&cs, &["cargo", "golang"], codes);
        let out = build_compositions(&clean_integrity(), "root", &c);
        let recs: Vec<serde_json::Value> = out.as_array().unwrap().clone();
        let shape = |r: &serde_json::Value| {
            (r["aggregate"].as_str().unwrap().to_string(), r.get("assemblies").is_some(), r.get("dependencies").is_some())
        };
        let shapes: Vec<_> = recs.iter().map(shape).collect();
        assert_eq!(
            shapes,
            vec![
                ("complete".into(), true, true),    // cargo
                ("complete".into(), true, false),   // golang
                ("incomplete".into(), true, false), // maven assemblies
                ("complete".into(), false, true),   // maven dependencies
                ("unknown".into(), true, false),    // pypi assemblies
                ("unknown".into(), false, true),    // shared unknown dependencies
                ("incomplete_first_party_only".into(), true, false),
                ("complete".into(), false, true),   // root claim
            ]
        );
        for purl in ["pkg:cargo/a@1", "pkg:golang/example.com/m@v1.0.0", "pkg:maven/g/a@1.0", "pkg:pypi/p"] {
            let count = |key: &str| recs.iter().filter(|r| r[key].as_array().is_some_and(|a| a.iter().any(|x| x == purl))).count();
            assert_eq!((count("assemblies"), count("dependencies")), (1, 1), "{purl}");
        }
    }

    // ── m1069 (#878) / spec 1654: the shared predicate, now projections ──

    /// Spec 1654 (#1695, R6): `has_complete_record` is what SPDX keys its
    /// `compositions` annotation on, so it must say "complete record" exactly
    /// when `build_compositions` emits one, including when milestone 1278
    /// withholds the root's claim because the closure read has a gap.
    #[test]
    fn s1654_has_complete_record_agrees_with_build_compositions() {
        use crate::generate::graph_completeness::ReasonCode;
        let resolved = [tiered("pkg:cargo/a@1", "source")];
        let declared = [tiered("pkg:pypi/p", "design")];
        let teu = || vec![ReasonCode::TransitiveEdgesUnresolvable { ecosystems: vec!["pypi".into()], inventory: vec!["pypi".into()], unread_only: vec![] }];
        for (cs, ecos, codes) in [
            (&resolved[..], vec![], vec![]),
            (&resolved[..], vec!["cargo".to_string()], vec![]),
            (&declared[..], vec![], teu()),
            (&[][..], vec![], vec![]),
        ] {
            for partial in [false, true] {
                let reach = all_reached(cs);
                let reach: Vec<&str> = reach.iter().map(String::as_str).collect();
                let c = coverage(cs, &ecos, Some(&gc_with(codes.clone(), &reach)), &clean_integrity(), partial, false, None);
                let emitted = build_compositions(&clean_integrity(), "root", &c);
                let any_complete = emitted.as_array().unwrap().iter().any(|r| r["aggregate"] == "complete");
                assert_eq!(c.has_complete_record(), any_complete, "{cs:?} {ecos:?} partial={partial}: {emitted}");
            }
        }
    }

    /// Spec 1692 (FR-008): a known gap makes its ecosystem `incomplete` and
    /// a failure makes it `unknown`; an ecosystem with only a declaration
    /// stays `unknown`; another ecosystem is untouched; and the root's own
    /// claim is lowered to the matching word.
    #[test]
    fn s1692_a_lost_cataloger_lowers_its_ecosystem_and_the_root() {
        use crate::generate::graph_completeness::ReasonCode;
        let cs = [tiered("pkg:npm/a@1", "source"), tiered("pkg:cargo/b@1", "source"), tiered("pkg:pypi/p", "design")];
        let ev = ["npm".to_string(), "cargo".to_string()];
        let reach = all_reached(&cs);
        let reach: Vec<&str> = reach.iter().map(String::as_str).collect();
        let named = || (vec!["npm".to_string(), "x".to_string()], vec!["npm".to_string(), "pypi".to_string()]);

        // A known gap.
        let (catalogers, ecosystems) = named();
        let gap = coverage(
            &cs,
            &ev,
            Some(&gc_with(vec![ReasonCode::CatalogerInputUnsupported { catalogers, ecosystems }], &reach)),
            &clean_integrity(),
            false,
            false,
            Some(Aggregate::Incomplete),
        );
        assert_eq!(of(&gap, "npm").assemblies, Aggregate::Incomplete);
        assert!(!of(&gap, "npm").dependencies_complete);
        assert_eq!(of(&gap, "pypi").assemblies, Aggregate::Unknown);
        assert_eq!(of(&gap, "cargo").assemblies, Aggregate::Complete);
        assert!(of(&gap, "cargo").dependencies_complete);
        assert!(!gap.root_complete);
        assert_eq!(gap.root_lowered, Some(Aggregate::Incomplete));

        // A failure.
        let (catalogers, ecosystems) = named();
        let failed = coverage(
            &cs,
            &ev,
            Some(&gc_with(vec![ReasonCode::CatalogerFailed { catalogers, ecosystems }], &reach)),
            &clean_integrity(),
            false,
            false,
            Some(Aggregate::Unknown),
        );
        assert_eq!(of(&failed, "npm").assemblies, Aggregate::Unknown);
        assert!(!of(&failed, "npm").dependencies_complete);
        assert_eq!(of(&failed, "cargo").assemblies, Aggregate::Complete);
        assert!(!failed.root_complete);

        // Spec 1693: a cataloger that ran without an input, as a failure.
        let (catalogers, ecosystems) = named();
        let ran_without = coverage(
            &cs,
            &ev,
            Some(&gc_with(vec![ReasonCode::CatalogerInputUnavailable { catalogers, ecosystems }], &reach)),
            &clean_integrity(),
            false,
            false,
            Some(Aggregate::Unknown),
        );
        assert_eq!(of(&ran_without, "npm").assemblies, Aggregate::Unknown);
        assert!(!of(&ran_without, "npm").dependencies_complete);
        assert_eq!(of(&ran_without, "cargo").assemblies, Aggregate::Complete);
        assert!(!ran_without.root_complete);
        assert_eq!(ran_without.root_lowered, Some(Aggregate::Unknown));

        // Control: no loss, every claim as before.
        let clean = coverage(&cs, &ev, Some(&gc_with(vec![], &reach)), &clean_integrity(), false, false, None);
        assert_eq!(of(&clean, "npm").assemblies, Aggregate::Complete);
        assert!(of(&clean, "npm").dependencies_complete);
        assert_eq!(of(&clean, "pypi").assemblies, Aggregate::Unknown);
        assert!(clean.root_complete);
        assert_eq!(clean.root_lowered, None);

        // A failure that names no ecosystem lowers the root's claim only.
        let nameless = vec![ReasonCode::CatalogerFailed { catalogers: vec!["x".into()], ecosystems: vec![] }];
        let c = coverage(&cs, &ev, Some(&gc_with(nameless, &reach)), &clean_integrity(), false, false, Some(Aggregate::Unknown));
        assert_eq!(of(&c, "npm").assemblies, Aggregate::Complete);
        assert!(!c.root_complete);
    }

    /// Spec 1692: a lowered root is stated once, and is in no `complete`
    /// record, even when it is a main module of a complete ecosystem.
    #[test]
    fn s1692_a_lowered_root_is_in_no_complete_record() {
        let root = "pkg:cargo/app@1";
        let cs = [tiered(root, "source"), tiered("pkg:cargo/b@1", "source")];
        let ev = ["cargo".to_string()];
        let reach = all_reached(&cs);
        let reach: Vec<&str> = reach.iter().map(String::as_str).collect();
        let root_records = |lowered: Option<Aggregate>| -> Vec<String> {
            let c = coverage(&cs, &ev, Some(&gc_with(vec![], &reach)), &clean_integrity(), false, false, lowered);
            build_compositions(&clean_integrity(), root, &c)
                .as_array()
                .unwrap()
                .iter()
                .filter(|r| r["dependencies"].as_array().is_some_and(|d| d.iter().any(|x| x == root)))
                .map(|r| r["aggregate"].as_str().unwrap().to_string())
                .collect()
        };
        assert_eq!(root_records(Some(Aggregate::Incomplete)), ["incomplete"]);
        assert_eq!(root_records(Some(Aggregate::Unknown)), ["unknown"]);
        // Control: with no loss the root is in cargo's record and its own.
        assert_eq!(root_records(None), ["complete", "complete"]);
        // The other cargo component keeps its claim when the root is lowered.
        let c = coverage(&cs, &ev, Some(&gc_with(vec![], &reach)), &clean_integrity(), false, false, Some(Aggregate::Unknown));
        let out = build_compositions(&clean_integrity(), root, &c);
        assert!(out.as_array().unwrap().iter().any(|r| r["aggregate"] == "complete"
            && r["dependencies"].as_array().is_some_and(|d| d.iter().any(|x| x == "pkg:cargo/b@1"))));
    }

    /// Spec 1683 (FR-004, research R6): an archive not descended into caps a
    /// `complete` inventory at `incomplete`; `dependencies` is unchanged.
    #[test]
    fn an_unopened_archive_caps_complete_inventory() {
        let cs = [make_component("pkg:cargo/a@1")];
        let gc = gc_with(vec![], &["pkg:cargo/a@1"]);
        let closed = coverage(&cs, &["cargo".into()], Some(&gc), &clean_integrity(), false, false, None);
        let opaque = coverage(&cs, &["cargo".into()], Some(&gc), &clean_integrity(), false, true, None);
        assert_eq!(closed.ecosystems["cargo"].assemblies, Aggregate::Complete);
        assert_eq!(opaque.ecosystems["cargo"].assemblies, Aggregate::Incomplete);
        assert_eq!(closed.dependency_claims().complete, opaque.dependency_claims().complete);
        assert!(closed.complete_ecosystems().contains(&"cargo".to_string()));
        assert!(!opaque.complete_ecosystems().contains(&"cargo".to_string()));
    }

    #[test]
    fn a_resolved_ecosystem_is_complete() {
        let cs = [make_component("pkg:cargo/a@1"), make_component("pkg:cargo/b@1")];
        let c = coverage(&cs, &["cargo".into()], Some(&gc_with(vec![], &["pkg:cargo/a@1", "pkg:cargo/b@1"])), &clean_integrity(), false, false, None)
            .dependency_claims();
        assert_eq!(c.complete, set(&["pkg:cargo/a@1", "pkg:cargo/b@1"]));
        assert!(c.unknown.is_empty());
    }

    #[test]
    fn one_unreachable_component_makes_the_whole_ecosystem_unknown() {
        let cs = [make_component("pkg:cargo/a@1"), make_component("pkg:cargo/b@1")];
        let c = coverage(&cs, &["cargo".into()], Some(&gc_with(vec![], &["pkg:cargo/a@1"])), &clean_integrity(), false, false, None)
            .dependency_claims();
        assert!(c.complete.is_empty());
        assert_eq!(c.unknown, set(&["pkg:cargo/a@1", "pkg:cargo/b@1"]));
    }

    #[test]
    fn a_degraded_ecosystem_is_unknown_even_when_reachable() {
        use crate::generate::graph_completeness::ReasonCode;
        let gc = gc_with(vec![ReasonCode::GoTransitiveCoverageDegraded { missing_count: 1 }], &["pkg:golang/example.com/m@v1.0.0"]);
        assert_eq!(degraded_ecosystems(&gc), set(&["golang"]));
        let cs = [make_component("pkg:golang/example.com/m@v1.0.0")];
        let c = coverage(&cs, &["golang".into()], Some(&gc), &clean_integrity(), false, false, None).dependency_claims();
        assert!(c.complete.is_empty());
        assert_eq!(c.unknown.len(), 1);
    }

    /// Spec 1653 (FR-005): incomplete boot-library edges degrade hackage.
    #[test]
    fn incomplete_boot_library_edges_degrade_hackage() {
        use crate::generate::graph_completeness::ReasonCode;
        let gc = gc_with(vec![ReasonCode::BootLibraryEdgesIncomplete { incomplete: 1, unknown: 0 }], &[]);
        assert_eq!(degraded_ecosystems(&gc), set(&["hackage"]));
    }

    /// Spec 1656 (#1720, FR-004): a partial closure read names no ecosystem in
    /// `degraded_ecosystems`. Spec 1677 withholds every ecosystem's claims
    /// through `inventory_signal` instead (`s1677_closure_read_gaps_*`).
    #[test]
    fn the_closure_read_codes_degrade_no_ecosystem() {
        use crate::generate::graph_completeness::ReasonCode;
        let gc = gc_with(
            vec![
                ReasonCode::ClosureDeclarationsUnconsulted { declarations: 211, derivations: 16, carrier_disagreements: 0 },
                ReasonCode::ClosureContentsUnread { unread: 1284, members: 2045 },
            ],
            &[],
        );
        assert!(degraded_ecosystems(&gc).is_empty());
    }

    /// Spec 1652 (FR-005): an ecosystem `--project-discovery` dropped
    /// projects from is degraded, so no record claims it complete.
    #[test]
    fn a_scope_dropped_ecosystem_is_degraded() {
        use crate::generate::graph_completeness::ReasonCode;
        let gc = gc_with(vec![ReasonCode::ProjectDiscoveryScope { count: 3, ecosystems: vec!["golang".into(), "hackage".into()] }], &[]);
        assert_eq!(degraded_ecosystems(&gc), set(&["golang", "hackage"]));
    }

    #[test]
    fn the_root_claim_follows_trace_integrity_and_needs_components() {
        let cs = [make_component("pkg:cargo/a@1")];
        assert!(coverage(&cs, &[], None, &clean_integrity(), false, false, None).root_complete);
        assert!(!coverage(&[], &[], None, &clean_integrity(), false, false, None).root_complete);
        assert!(!coverage(&cs, &[], None, &clean_integrity(), true, false, None).root_complete);
        let mut failed = clean_integrity();
        failed.uprobe_attach_failures.push("libssl.so:SSL_write".to_string());
        assert!(!coverage(&cs, &[], None, &failed, false, false, None).root_complete);
    }

    fn compositions_of(integrity: &TraceIntegrity, components: &[ResolvedComponent], ecosystems: &[String]) -> serde_json::Value {
        build_compositions(integrity, "myapp@0.1.0", &coverage(components, ecosystems, None, integrity, false, false, None))
    }

    #[test]
    fn clean_trace_with_no_components_emits_single_record() {
        let result = compositions_of(&clean_integrity(), &[], &[]);
        let arr = result.as_array().expect("array");
        assert_eq!(arr.len(), 1);
        assert_eq!(arr[0]["aggregate"], "incomplete_first_party_only");
    }

    #[test]
    fn data_loss_maps_to_incomplete() {
        let mut integrity = clean_integrity();
        integrity.ring_buffer_overflows = 5;
        assert_eq!(compositions_of(&integrity, &[], &[])[0]["aggregate"], "incomplete");
        let mut integrity2 = clean_integrity();
        integrity2.events_dropped = 3;
        assert_eq!(compositions_of(&integrity2, &[], &[])[0]["aggregate"], "incomplete");
    }

    #[test]
    fn probe_failures_map_to_unknown() {
        let mut integrity = clean_integrity();
        integrity.uprobe_attach_failures = vec!["libssl.so:SSL_write".to_string()];
        assert_eq!(compositions_of(&integrity, &[], &[])[0]["aggregate"], "unknown");
    }

    #[test]
    fn probe_failures_take_priority_over_data_loss() {
        let mut integrity = clean_integrity();
        integrity.ring_buffer_overflows = 10;
        integrity.kprobe_attach_failures = vec!["sys_connect".to_string()];
        assert_eq!(compositions_of(&integrity, &[], &[])[0]["aggregate"], "unknown");
    }

    #[test]
    fn target_ref_appears_in_assemblies() {
        assert_eq!(compositions_of(&clean_integrity(), &[], &[])[0]["assemblies"][0], "myapp@0.1.0");
    }

    #[test]
    fn compositions_do_not_carry_properties_per_cdx_1_6_schema() {
        // CDX 1.6 `compositions` sets additionalProperties=false; trace
        // integrity counters live on metadata.properties instead.
        let mut integrity = clean_integrity();
        integrity.ring_buffer_overflows = 2;
        integrity.events_dropped = 3;
        let components = [tiered("pkg:cargo/a@1", "source")];
        let result = compositions_of(&integrity, &components, &["cargo".to_string()]);
        for r in result.as_array().unwrap() {
            assert!(r.get("properties").is_none(), "composition records must not carry properties: {r}");
        }
        assert!(result.as_array().unwrap().iter().any(|r| r["aggregate"] == "incomplete"));
    }

    #[test]
    fn per_ecosystem_records_are_emitted_before_target_record() {
        let components = vec![
            make_component("pkg:deb/debian/jq@1.6-2.1?distro=bookworm"),
            make_component("pkg:deb/debian/libjq1@1.6-2.1?distro=bookworm"),
            make_component("pkg:apk/alpine/musl@1.2.4-r2"),
        ];
        let result = compositions_of(&clean_integrity(), &components, &["deb".to_string(), "apk".to_string()]);
        let arr = result.as_array().expect("array");
        // apk, deb (key order), the target record, the root claim.
        assert_eq!(arr.len(), 4);
        assert_eq!(arr[0]["aggregate"], "complete");
        assert_eq!(arr[0]["assemblies"][0], "pkg:apk/alpine/musl@1.2.4-r2");
        assert_eq!(arr[1]["aggregate"], "complete");
        assert_eq!(arr[2]["aggregate"], "incomplete_first_party_only");
        assert_eq!(arr[2]["assemblies"][0], "myapp@0.1.0");
        assert_eq!(arr[3]["aggregate"], "complete");
        assert_eq!(arr[3]["dependencies"][0], "myapp@0.1.0");
    }

    #[test]
    fn assemblies_filter_to_their_own_ecosystem() {
        let components = vec![
            make_component("pkg:deb/debian/jq@1.6-2.1?distro=bookworm"),
            tiered("pkg:cargo/serde@1.0.197", "analyzed"),
        ];
        let result = compositions_of(&clean_integrity(), &components, &["deb".to_string()]);
        let arr = result.as_array().expect("array");
        // cargo is covered too (spec 1677): no evidence, so `incomplete`.
        assert_eq!(arr[0]["aggregate"], "incomplete");
        assert_eq!(arr[0]["assemblies"], serde_json::json!(["pkg:cargo/serde@1.0.197"]));
        assert_eq!(arr[2]["aggregate"], "complete");
        assert_eq!(arr[2]["assemblies"], serde_json::json!(["pkg:deb/debian/jq@1.6-2.1?distro=bookworm"]));
    }

    /// Spec 1981: unread declarations leave their ecosystems' inventory and
    /// graph incomplete; Gradle's components are `pkg:maven`.
    #[test]
    fn spec1981_unread_declarations_degrade_their_ecosystems() {
        use crate::generate::graph_completeness::ReasonCode;
        let gc = gc_with(
            vec![ReasonCode::DeclarationsUnread { counts: vec![("conan".into(), 1), ("gradle".into(), 2)] }],
            &[],
        );
        assert_eq!(degraded_ecosystems(&gc), set(&["conan", "maven"]));
        assert_eq!(inventory_signal(&gc).named, set(&["conan", "maven"]));
    }

    // ── spec 1986: the per-component claim (research R3) ──

    fn marked(mut c: ResolvedComponent, kind: crate::scan_fs::package_db::DependenciesUnread) -> ResolvedComponent {
        kind.mark(&mut c.extra_annotations);
        c
    }

    fn records(v: &serde_json::Value, kind: &str) -> Vec<(String, Vec<String>)> {
        v.as_array()
            .unwrap()
            .iter()
            .filter_map(|r| {
                let refs = r.get(kind)?.as_array()?.iter().map(|x| x.as_str().unwrap().to_string()).collect();
                Some((r["aggregate"].as_str().unwrap().to_string(), refs))
            })
            .collect()
    }

    /// A component whose own list was not read claims `unknown` alone; the
    /// rest of its ecosystem keeps `complete`, in `compositions` and in the
    /// claims SPDX 3 reads.
    #[test]
    fn spec1986_an_unread_member_claims_unknown_alone() {
        use crate::scan_fs::package_db::DependenciesUnread::List;
        let cs = [main_module("pkg:maven/g/app@1"), marked(tiered("pkg:maven/x/dep@1", "source"), List)];
        let c = cov(&cs, &["maven"], vec![]);
        assert_eq!(of(&c, "maven").unread, vec!["pkg:maven/x/dep@1".to_string()]);
        let v = build_compositions(&clean_integrity(), "pkg:maven/g/app@1", &c);
        let deps = records(&v, "dependencies");
        assert!(deps.contains(&("complete".into(), vec!["pkg:maven/g/app@1".into()])), "{v}");
        assert!(deps.contains(&("unknown".into(), vec!["pkg:maven/x/dep@1".into()])), "{v}");
        assert!(!deps.iter().any(|(a, refs)| a == "complete" && refs.contains(&"pkg:maven/x/dep@1".to_string())), "{v}");
        let claims = c.dependency_claims();
        assert!(claims.complete.contains("pkg:maven/g/app@1") && !claims.complete.contains("pkg:maven/x/dep@1"));
        assert!(claims.unknown.contains("pkg:maven/x/dep@1"));
        assert!(c.has_complete_record());
    }

    /// A group whose every member is unread keeps its `assemblies` record and
    /// loses its `complete` dependencies record; with nothing else complete,
    /// no `complete` record is left, and the E1 condition agrees.
    #[test]
    fn spec1986_a_wholly_unread_group_has_no_complete_dependencies_record() {
        use crate::scan_fs::package_db::DependenciesUnread::List;
        let cs = [marked(tiered("pkg:maven/x/dep@1", "source"), List)];
        let complete = cov(&cs, &["maven"], vec![]);
        let v = build_compositions(&clean_integrity(), "target", &complete);
        assert!(records(&v, "assemblies").contains(&("complete".into(), vec!["pkg:maven/x/dep@1".into()])), "{v}");
        assert!(!records(&v, "dependencies").iter().any(|(a, r)| a == "complete" && r.contains(&"pkg:maven/x/dep@1".to_string())), "{v}");
        let incomplete = cov(&cs, &[], vec![]);
        let mut no_root = incomplete.clone();
        no_root.root_complete = false;
        let v = build_compositions(&clean_integrity(), "target", &no_root);
        assert!(!records(&v, "dependencies").iter().any(|(a, _)| a == "complete"), "{v}");
        assert!(!no_root.has_complete_record());
    }

    /// Research R4: an ecosystem named only through unread lists is not
    /// degraded as a whole; a tier cause still degrades it.
    #[test]
    fn spec1986_unread_only_ecosystems_are_not_degraded() {
        use crate::generate::graph_completeness::ReasonCode;
        let teu = |unread_only: Vec<String>| ReasonCode::TransitiveEdgesUnresolvable {
            ecosystems: vec!["maven".into(), "pypi".into()],
            inventory: vec![],
            unread_only,
        };
        assert_eq!(degraded_ecosystems(&gc_with(vec![teu(vec!["maven".into()])], &[])), set(&["pypi"]));
        assert_eq!(degraded_ecosystems(&gc_with(vec![teu(vec![])], &[])), set(&["maven", "pypi"]));
    }

    /// A project whose declared dependencies were not emitted leaves the
    /// root's own claim unproven, and claims `unknown` itself.
    #[test]
    fn spec1986_a_declarations_mark_withdraws_the_root_claim() {
        use crate::scan_fs::package_db::DependenciesUnread::Declarations;
        let read = cov(&[main_module("pkg:cargo/app@1")], &[], vec![]);
        assert!(read.root_complete, "the control");
        let c = cov(&[marked(main_module("pkg:cargo/app@1"), Declarations)], &[], vec![]);
        assert!(!c.root_complete);
        assert_eq!(of(&c, "cargo").unread, vec!["pkg:cargo/app@1".to_string()]);
        let v = build_compositions(&clean_integrity(), "pkg:cargo/app@1", &c);
        assert!(!records(&v, "dependencies").iter().any(|(a, r)| a == "complete" && r.contains(&"pkg:cargo/app@1".to_string())), "{v}");
        assert!(records(&v, "dependencies").contains(&("unknown".into(), vec!["pkg:cargo/app@1".into()])), "{v}");
    }

}
