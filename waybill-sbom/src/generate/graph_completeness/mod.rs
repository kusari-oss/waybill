//! Milestone 158 — graph-completeness signal (issue #492).
//!
//! Runs a multi-root BFS-reachability pass over the assembled dep-
//! graph at emit-time. Determines the three-value `waybill:graph-
//! completeness` annotation per spec.md FR-006 + FR-008 + FR-012:
//!
//!   - `complete` iff 100% of emitted components are reachable
//!     from the multi-root seed set AND no gap class fired.
//!   - `partial` iff a gap was detected AND classified into one of
//!     the 8 documented reason codes.
//!   - `unknown` in all other cases (default fallback per Q1
//!     caution-first — prefer `unknown` over guessing).
//!
//! Public API: [`compute_graph_completeness`]. Called once per
//! scan at emit-time (after `select_root` has run + dependency
//! edges have been assembled) and BEFORE serialization to any of
//! the three formats. Result is threaded through to the CDX +
//! SPDX 2.3 + SPDX 3 emitters via new required parameters.

use std::collections::HashSet;

use waybill_common::resolution::{
    EnrichmentProvenance, Relationship, RelationshipType, ResolvedComponent,
};

use crate::generate::root_selector::RootSelectionResult;

pub mod bfs;
pub mod document;
pub mod reason_codes;
#[cfg(any(test, feature = "testing"))]
// `pub` since #1209: `resolve::scope_propagation`'s tests build
// the same `ResolvedComponent` fixtures, and one helper is better than
// two that can drift apart. Test-only (the binary's tests reach it through
// the `testing` feature, spec 2025 phase 4h), so nothing reaches the shipped binary.
pub mod test_support;

pub use document::{for_document, DocumentSubject};
pub use reason_codes::{join_reason_codes, ReasonCode};

/// The three-valued completeness domain per FR-006. Serialized as
/// lowercase kebab-case string via `as_str`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GraphCompletenessValue {
    Complete,
    Partial,
    Unknown,
}

impl GraphCompletenessValue {
    /// Wire value for the `waybill:graph-completeness` annotation.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Complete => "complete",
            Self::Partial => "partial",
            Self::Unknown => "unknown",
        }
    }
}

impl std::fmt::Display for GraphCompletenessValue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// The output of the graph-completeness pass. Consumed by the three
/// format emitters (CDX / SPDX 2.3 / SPDX 3) to produce the two
/// document-scope annotations per FR-003 + FR-004.
///
/// Field invariants (asserted at construction + in tests):
///
///   - `total_count == components.len()` at pass time.
///   - `reachable_count + orphan_count == total_count`.
///   - `orphan_count > 0` REQUIRES a `OrphanedComponentsDetected`
///     variant in `reason_codes` OR a `MultiEcosystemPartialRoot`
///     variant that accounts for those orphans (caution-first
///     unknown otherwise).
///   - `value == Complete` REQUIRES `reason_codes.is_empty()`.
#[derive(Debug, Clone)]
pub struct GraphCompletenessResult {
    pub value: GraphCompletenessValue,
    pub reason_codes: Vec<ReasonCode>,
    pub total_count: usize,
    pub reachable_count: usize,
    pub orphan_count: usize,
    // Milestone 167 (T002): expose the BFS-computed reachable set,
    // intersected with the emitted components' PURL keys, so the
    // emit-time orphan-reason classifier (`generate::orphan_reason`)
    // can decide per-component orphan status without recomputing BFS.
    //
    // Invariant: `reachable_set.len() == reachable_count`.
    //
    // `#[allow(dead_code)]` until T011 wires the call-site in
    // `scan_fs::mod.rs`; removed as part of T011.
    #[allow(dead_code)]
    pub reachable_set: HashSet<String>,
}

impl GraphCompletenessResult {
    /// Trivially-complete result — used for empty SBOMs and by
    /// tests. An empty SBOM is a well-defined complete graph
    /// (nothing to reach, nothing missing).
    pub fn trivially_complete() -> Self {
        Self {
            value: GraphCompletenessValue::Complete,
            reason_codes: Vec::new(),
            total_count: 0,
            reachable_count: 0,
            orphan_count: 0,
            reachable_set: HashSet::new(),
        }
    }

    /// Caution-first `unknown` result — used when the pass can't
    /// run (e.g. root-selection failed) or when a gap was detected
    /// but couldn't be classified. Currently unused inside
    /// `compute_graph_completeness` (all paths classify), but
    /// retained as public API for external callers who need to
    /// signal `unknown` without running BFS.
    #[allow(dead_code)]
    pub fn unknown(total_count: usize, reason_codes: Vec<ReasonCode>) -> Self {
        Self {
            value: GraphCompletenessValue::Unknown,
            reason_codes,
            total_count,
            reachable_count: 0,
            orphan_count: total_count,
            reachable_set: HashSet::new(),
        }
    }
}

/// Compute graph-completeness for the emitted SBOM. Runs the full
/// pass per contracts/reachability-algorithm.md:
///
///   Step 1: build the seed set (primary root + per-ecosystem tops).
///   Step 2: (in `bfs::pick_ecosystem_top`) pick each ecosystem's
///           top main-module.
///   Step 3: multi-source BFS from the seed set.
///   Step 4: classify — count reachable vs orphans, fire the
///           applicable reason codes, apply Q1 caution-first
///           fallback.
///
/// O(V + E) — meets FR-008.
/// Manifests a reader found and could not read, as `(ecosystem, count)`.
///
/// Milestone 1273 FR-005. Passed in rather than inferred because the reason a
/// component set is empty is not knowable here — see
/// [`ReasonCode::ManifestUnread`]. A caller with nothing to report passes
/// `&[]`; the parameter is explicit so that adding a call site is a decision
/// rather than an omission.
pub type UnreadManifests<'a> = &'a [(&'a str, usize)];

/// Spec 1541 (#1593): the key a component is reached by. A top-level
/// component is its PURL. A nested one is `<purl>#<container purl>`, the
/// shape of its CycloneDX `bom-ref`, because one PURL can be nested in
/// several binaries and reported at the top level as well (`gotcha` on a
/// ROCm SDK: two nested copies and one top-level copy nothing depends on).
/// Keyed by PURL alone, reaching a nested copy made the top-level one count
/// as reachable while the document's own graph could not reach it.
pub fn node_key(c: &ResolvedComponent) -> String {
    match &c.parent_purl {
        Some(parent) => format!("{}#{parent}", c.purl.as_str()),
        None => c.purl.as_str().to_string(),
    }
}

/// Spec 1541 (#1593), FR-003: a nested component is reached through its
/// container. CycloneDX nests it and SPDX says CONTAINS; neither is a
/// dependency edge, so without this every bundled library under a reachable
/// binary counted as an orphan (644 on a ROCm SDK).
///
/// - Each container (every component carrying the parent PURL) reaches the
///   child's [`node_key`].
/// - A nested child's own dependency edges, keyed by its PURL, leave its
///   node key too.
/// - A PURL that exists only nested resolves a dependency edge to its nested
///   copies, as before this module keyed by node.
fn add_containment_edges(
    components: &[ResolvedComponent],
    edges: &mut std::collections::HashMap<String, Vec<String>>,
) {
    use std::collections::HashMap;
    let mut keys_by_purl: HashMap<&str, Vec<String>> = HashMap::new();
    for c in components {
        keys_by_purl.entry(c.purl.as_str()).or_default().push(node_key(c));
    }
    let top_level: HashSet<&str> = components
        .iter()
        .filter(|c| c.parent_purl.is_none())
        .map(|c| c.purl.as_str())
        .collect();
    // Spec 1542 (#1600): a child's own dependency edges are read from the
    // graph as it stood before this loop. Reading the live map picked up the
    // bare-PURL links this loop adds below, so a nested copy visited after a
    // sibling gained edges to it, and reachability followed component order
    // (which varies between scans). This was spec 1541's defect.
    let dependency_edges = edges.clone();
    for c in components {
        let Some(parent) = &c.parent_purl else { continue };
        let child = node_key(c);
        let containers = keys_by_purl.get(parent.as_str()).cloned().unwrap_or_else(|| vec![parent.clone()]);
        for container in containers {
            edges.entry(container).or_default().push(child.clone());
        }
        if let Some(own) = dependency_edges.get(c.purl.as_str()).cloned() {
            edges.entry(child.clone()).or_default().extend(own);
        }
        if !top_level.contains(c.purl.as_str()) {
            edges.entry(c.purl.as_str().to_string()).or_default().push(child);
        }
    }
}

pub fn compute_graph_completeness(
    components: &[ResolvedComponent],
    relationships: &[Relationship],
    selection: &RootSelectionResult,
    target_ref: &str,
    unread_manifests: UnreadManifests<'_>,
    // Spec 1722: the root's anchors, which were read from thread-local state.
    root_anchors: &[String],
    // Spec 1972: `root_edges::attaches_graph_tops` for this document.
    attach: bool,
) -> GraphCompletenessResult {
    // Milestone 194 US3: file-tier components (m133, `waybill:component-tier:
    // file`) are unattributed file inventory, not package-graph participants,
    // so they are left out of the orphan count. They are not edgeless by
    // design: an image's root reaches them, a source scan's does not. Spec
    // 1995 (#1207): those with no edge are counted separately, by
    // `unattached_file_components` in `for_document`, as
    // `file-components-unattached`. File-tier components remain in the
    // emitted SBOM verbatim; this filter only affects the counts here.
    let non_file_tier: Vec<ResolvedComponent> = components
        .iter()
        .filter(|c| {
            c.extra_annotations
                .get(waybill_scan::scan_fs::file_tier::COMPONENT_TIER_KEY)
                .and_then(|v| v.as_str())
                != Some(waybill_scan::scan_fs::file_tier::COMPONENT_TIER_FILE_VALUE)
        })
        .cloned()
        .collect();
    // Spec 2000 (#2149): the selection indexes the unfiltered list, so a
    // file-tier component sorting before the subject would shift it onto
    // another component. Re-find the subject, by package URL, in the list
    // the counts use.
    let reindexed;
    let selection = match &selection.subject {
        crate::generate::root_selector::ResolvedRootSubject::MainModule(i) => {
            let purl = components.get(*i).map(|c| c.purl.as_str());
            let mut fresh = selection.clone();
            fresh.subject = match non_file_tier.iter().position(|c| Some(c.purl.as_str()) == purl) {
                Some(j) => crate::generate::root_selector::ResolvedRootSubject::MainModule(j),
                None => crate::generate::root_selector::ResolvedRootSubject::MainModule(usize::MAX),
            };
            reindexed = fresh;
            &reindexed
        }
        _ => selection,
    };
    let components: &[ResolvedComponent] = non_file_tier.as_slice();
    let total_count = components.len();

    // Empty SBOM = trivially complete (nothing to reach, nothing
    // missing). Also handles the pathological "no components emitted"
    // path.
    if total_count == 0 {
        // Milestone 1273 FR-005 — an empty component set is a well-defined
        // complete graph ONLY when it is empty because the project has no
        // dependencies. If a manifest was found and not read, the emptiness
        // is a reader outcome and claiming completeness over it is #1278.
        if let Some(code) = manifest_unread_code(unread_manifests) {
            return GraphCompletenessResult::unknown(0, vec![code]);
        }
        return GraphCompletenessResult::trivially_complete();
    }

    // Step 1 + Step 2 — seed set.
    // Milestone 192: `target_ref` is threaded through so
    // `build_ecosystem_root_set` can synthesize per-ecosystem
    // placeholder roots when the primary selection subject is NOT
    // a MainModule (operator-override / synthetic-placeholder /
    // maven-coord roots). Prevents the MultiEcosystemPartialRoot
    // classifier below from over-firing on operator-supplied roots.
    let mut root_set = bfs::build_ecosystem_root_set(components, selection, target_ref);
    // Also seed with the EMITTED `metadata.component` / SPDX root ref
    // (target_ref) — for the SyntheticPlaceholder / MavenCoord /
    // OperatorOverride cases where the emitted root doesn't map back
    // to a component in `components[]`. The CDX + SPDX emitters
    // guarantee this identity appears in the wire output as the BOM
    // subject, and their primary-dep-fallback logic (cyclonedx/
    // dependencies.rs:74-99, v3_document.rs:637-662) synthesizes
    // edges from it to every graph-top when it has no explicit
    // outbound edges. We mirror that here to keep BFS-reachability
    // aligned with the emitted graph.
    if !target_ref.is_empty() {
        root_set.roots.insert(target_ref.to_string());
        root_set
            .ecosystems_without_root
            .retain(|e| e != "generic");
    }

    // Step 3 — multi-source BFS over the graph the document emits. The
    // root's adjacency is `generate::root_edges::root_targets`, the same
    // function every emitter uses (spec 1537, research R6), not a copy of
    // their fallback. The copy this replaces never saw root anchors
    // (#1009, spec 1530), so a git submodule's anchor left the mirror
    // firing here while the emitters' gate was closed, and the document
    // said `complete` with its requirements stranded (#1566).
    let mut edges = bfs::build_edge_adjacency(relationships);
    if !target_ref.is_empty() && !components.is_empty() {
        let anchors = root_anchors.to_vec();
        let targets = crate::generate::root_edges::root_targets(
            components,
            relationships,
            target_ref,
            &anchors,
            attach,
        );
        if !targets.is_empty() {
            edges.insert(target_ref.to_string(), targets.into_iter().collect());
        }
    }

    add_containment_edges(components, &mut edges);

    let visited = bfs::multi_source_bfs(&root_set.roots, &edges);

    // Step 4 — classify.
    // A component "counts" toward reachability only if it appears in
    // the emitted `components[]` (not the edge closure). Compute the
    // component-key set once for the intersection.
    let component_keys: HashSet<String> = components.iter().map(node_key).collect();
    // Milestone 167 (T002): materialize the reachable-set (intersected
    // with emitted component PURL keys) so the orphan-reason classifier
    // can key on it without recomputing BFS. `reachable_component_count`
    // == `reachable_set.len()` invariant asserted by construction below.
    let reachable_set: HashSet<String> = visited
        .intersection(&component_keys)
        .cloned()
        .collect();
    let reachable_component_count = reachable_set.len();
    let orphan_count = total_count.saturating_sub(reachable_component_count);
    // Spec 1714: each unreachable component's node key, at debug level, so
    // a measurement can ask the binary which components its own search left
    // unreachable instead of re-implementing the search (multiple seeds,
    // containment, nested-PURL resolution).
    if tracing::enabled!(target: "waybill::graph_completeness::unreachable", tracing::Level::DEBUG) {
        let mut unreachable: Vec<&String> = component_keys.difference(&reachable_set).collect();
        unreachable.sort();
        for key in unreachable {
            tracing::debug!(target: "waybill::graph_completeness::unreachable", key = %key);
        }
    }

    let mut reason_codes: Vec<ReasonCode> = Vec::new();

    // Q2/Q3 classification — only trigger when there ARE actual
    // unreachable components. If BFS reached everything (e.g., because
    // the primary-dep-fallback covered the graph), the ecosystems-
    // without-root aren't a gap in practice.
    if orphan_count > 0 {
        let ecos_without_root: HashSet<String> = root_set
            .ecosystems_without_root
            .iter()
            .cloned()
            .collect();

        // Ecosystems whose orphans are ATTRIBUTABLE to a missing per-
        // ecosystem root (Q3 `multi-ecosystem-partial-root`). Only
        // include an ecosystem if it has at least one unreachable
        // component in ecos_without_root.
        let mut q3_ecosystems: Vec<String> = components
            .iter()
            .filter(|c| !visited.contains(&node_key(c)))
            .map(|c| c.purl.ecosystem().to_string())
            .filter(|eco| ecos_without_root.contains(eco))
            .collect::<HashSet<_>>()
            .into_iter()
            .collect();
        q3_ecosystems.sort();
        if !q3_ecosystems.is_empty() {
            reason_codes.push(ReasonCode::MultiEcosystemPartialRoot {
                ecosystems: q3_ecosystems,
            });
        }

        // Residual orphans — components NOT in a q3 ecosystem AND not
        // reachable. Q2 `orphaned-components-detected`.
        let residual_orphan_count = components
            .iter()
            .filter(|c| !visited.contains(&node_key(c)))
            .filter(|c| !ecos_without_root.contains(c.purl.ecosystem()))
            .count();
        if residual_orphan_count > 0 {
            reason_codes.push(ReasonCode::OrphanedComponentsDetected {
                orphan_count: residual_orphan_count,
            });
        }
    }

    // Q1 caution-first classification:
    // - `Complete` iff no reason codes AND all components reachable.
    // - `Partial` iff reason codes are present.
    // - `Unknown` in the pathological case: components not reachable
    //   AND no classifier fired. Should be impossible given the
    //   coverage above, but caution-first says emit `unknown` rather
    //   than lying.
    // Milestone 177 — classify tier-based reachability gaps
    // (design-tier or analyzed-tier components without same-package
    // source-tier-or-higher counterpart). Orthogonal to BFS-orphan
    // classification above — CAN fire even when orphan_count == 0.
    // Placement (after MultiEcosystemPartialRoot + OrphanedComponentsDetected,
    // before the final value computation) matters for reason-string
    // ordering: BFS-orphan-derived codes appear FIRST, m177 code
    // appears LAST when both fire.
    if let Some(code) = classify_transitive_edges_unresolvable(components) {
        reason_codes.push(code);
    }

    // Milestone 866 (FR-003, #829) — independent coverage check.
    //
    // Reachability alone is not enough. A scan can attach every
    // component to something and still have failed to resolve the
    // transitive graph, in which case `complete` is asserted over a
    // graph nobody verified. That is what `pants-example-golang`
    // exhibited: zero orphans, so no reachability signal fired, while
    // every non-main component carried
    // `waybill:go-transitive-source = go-sum-fallback` and the document
    // reported `go-transitive-coverage = unknown`. The graph was
    // declared complete and the evidence for the opposite sat on the
    // components.
    //
    // This check does not depend on graph shape, so it still holds if a
    // future fallback attaches components to something real but wrong —
    // the failure mode reachability cannot see.
    //
    // `GoTransitiveCoverageDegraded` has existed in the reason-code
    // vocabulary since m158 with a formatter and a unit test, and was
    // never constructed. This is its first production caller.
    if let Some(code) = manifest_unread_code(unread_manifests) {
        reason_codes.push(code);
    }
    if let Some(code) = classify_go_transitive_coverage_degraded(components) {
        reason_codes.push(code);
    }
    if let Some(code) = classify_boot_library_edges_incomplete(components) {
        reason_codes.push(code);
    }

    let value = if reason_codes.is_empty() && orphan_count == 0 {
        GraphCompletenessValue::Complete
    } else if !reason_codes.is_empty() {
        GraphCompletenessValue::Partial
    } else {
        // Defensive: orphans exist but no reason code fired. Caution-
        // first fallback per Q1.
        GraphCompletenessValue::Unknown
    };

    GraphCompletenessResult {
        value,
        reason_codes,
        total_count,
        reachable_count: reachable_component_count,
        orphan_count,
        reachable_set,
    }
}

/// Milestone 866 (FR-003) — did Go transitive resolution actually
/// Spec 1656 (#1720) — closure members whose contents (C213) this scan
/// cannot vouch for: absent, partial or failed, out of all members. Carried
/// as counts, not a flag, so the reason code can say how many without the
/// rendered C213 record being parsed back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ContentsUnread {
    pub unread: usize,
    pub members: usize,
}

/// Spec 1656 — a closure read that left dependency declarations unconsulted
/// (`waybill:nix-closure-read`, milestone 1278).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeclarationGap {
    pub declarations: usize,
    pub derivations: usize,
    pub carrier_disagreements: usize,
}

/// Spec 1656 — both ways a closure read can be partial. The one predicate
/// behind CycloneDX's root claim, the SPDX bridges' claim and C105's
/// closure-read codes, so the native fields and C104 cannot disagree again.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ClosureReadGaps {
    pub declarations: Option<DeclarationGap>,
    pub contents: Option<ContentsUnread>,
}

impl ClosureReadGaps {
    /// Whether the closure read was partial in either way.
    pub fn any(&self) -> bool {
        self.declarations.is_some() || self.contents.is_some()
    }
}

/// Build [`ClosureReadGaps`] from what the closure reader recorded.
pub fn closure_read_gaps(
    read_outcome: Option<&waybill_scan::scan_fs::package_db::nix::closure::derivation::ReadOutcome>,
    contents: Option<ContentsUnread>,
) -> ClosureReadGaps {
    ClosureReadGaps {
        declarations: read_outcome.filter(|r| r.has_gap()).map(|r| DeclarationGap {
            declarations: r.declarations_unconsulted,
            derivations: r.derivations_affected,
            carrier_disagreements: r.carrier_disagreements.len(),
        }),
        contents,
    }
}

/// Spec 1656 (#1720) — a partial closure read makes the verdict not
/// `complete`, as it already withholds CycloneDX's and SPDX's root claim.
///
/// Applied after classification and after [`apply_scope_drop`], for the
/// reason that one is: it changes the verdict and its reasons, never the
/// reachable set. Declarations before contents, both after every other code.
/// The value follows the same rule as the scope drop: codes present means
/// `partial`, except an empty set already `unknown` stays `unknown`. Neither
/// code degrades an ecosystem: which ecosystem an unread declaration or
/// member would have touched is unknown (milestone 1278).
pub fn apply_closure_read(mut result: GraphCompletenessResult, gaps: Option<&ClosureReadGaps>) -> GraphCompletenessResult {
    let Some(gaps) = gaps.filter(|g| g.any()) else {
        return result;
    };
    if let Some(d) = gaps.declarations {
        result.reason_codes.push(ReasonCode::ClosureDeclarationsUnconsulted {
            declarations: d.declarations,
            derivations: d.derivations,
            carrier_disagreements: d.carrier_disagreements,
        });
    }
    if let Some(c) = gaps.contents {
        result.reason_codes.push(ReasonCode::ClosureContentsUnread { unread: c.unread, members: c.members });
    }
    let empty_and_unread = result.total_count == 0 && result.value == GraphCompletenessValue::Unknown;
    if !empty_and_unread {
        result.value = GraphCompletenessValue::Partial;
    }
    result
}

/// Spec 1692 (FR-008, FR-009) — a cataloger whose results are missing makes
/// the document's verdict not `complete`, in one of two ways:
///
/// - a **known gap** (input waybill explicitly does not support): the
///   verdict is `partial`, as for any other named gap;
/// - a **failure** (anything else): the verdict is `unknown`, because what
///   was lost is not known. A failure outranks every other reason;
/// - a cataloger that **ran without an input** (spec 1693): `unknown` too,
///   under its own code, because its results are in the document.
///
/// Applied after classification, as the scope drop and the closure read
/// are: it changes the verdict and its reasons, never the reachable set.
/// The compositions read the ecosystems from these codes, so they and this
/// row cannot disagree about a lost cataloger.
pub fn apply_cataloger_failures(
    mut result: GraphCompletenessResult,
    failures: &[waybill_scan::scan_fs::catalog::failures::CatalogFailure],
) -> GraphCompletenessResult {
    use waybill_scan::scan_fs::catalog::failures::{catalogers_of, ecosystems_of, Loss};
    let (gaps, failed) = (catalogers_of(failures, Loss::KnownGap), catalogers_of(failures, Loss::Failure));
    let ran_without = catalogers_of(failures, Loss::InputUnavailable);
    if !gaps.is_empty() {
        result.reason_codes.push(ReasonCode::CatalogerInputUnsupported {
            catalogers: gaps,
            ecosystems: ecosystems_of(failures, Loss::KnownGap),
        });
        let empty_and_unread = result.total_count == 0 && result.value == GraphCompletenessValue::Unknown;
        if !empty_and_unread {
            result.value = GraphCompletenessValue::Partial;
        }
    }
    // Spec 1994 (#1864): parts of inputs lost; the output is there.
    let partial = catalogers_of(failures, Loss::Partial);
    if !partial.is_empty() {
        result.reason_codes.push(ReasonCode::CatalogerInputPartial {
            catalogers: partial,
            ecosystems: ecosystems_of(failures, Loss::Partial),
        });
        if result.value == GraphCompletenessValue::Complete {
            result.value = GraphCompletenessValue::Partial;
        }
    }
    if !failed.is_empty() {
        result.reason_codes.push(ReasonCode::CatalogerFailed {
            catalogers: failed,
            ecosystems: ecosystems_of(failures, Loss::Failure),
        });
        result.value = GraphCompletenessValue::Unknown;
    }
    // Spec 1703 (FR-009a): a deselection is a known gap. A consumer that
    // ran without a deselected input adds nothing of its own (FR-009).
    let deselected = catalogers_of(failures, Loss::Chosen);
    if !deselected.is_empty() {
        result.reason_codes.push(ReasonCode::CatalogerDeselected {
            catalogers: deselected,
            ecosystems: ecosystems_of(failures, Loss::Chosen),
        });
        let empty_and_unread = result.total_count == 0 && result.value == GraphCompletenessValue::Unknown;
        if !empty_and_unread && result.value == GraphCompletenessValue::Complete {
            result.value = GraphCompletenessValue::Partial;
        }
    }
    // Spec 2004 (#2040): a file a reader reads, under a directory the skip
    // set did not enter: a known gap, named under its own code.
    let skipped = catalogers_of(failures, Loss::Skipped);
    if !skipped.is_empty() {
        result.reason_codes.push(ReasonCode::InputsInSkippedDirectories {
            catalogers: skipped,
            ecosystems: ecosystems_of(failures, Loss::Skipped),
        });
        // As for unread declarations: an empty document is not a complete
        // graph when inputs went unread.
        result.value = if result.total_count == 0 || result.value == GraphCompletenessValue::Unknown {
            GraphCompletenessValue::Unknown
        } else {
            GraphCompletenessValue::Partial
        };
    }
    // Spec 1693: a cataloger that ran without an input did not fail, so it
    // is named under its own code. What its results lack is not known.
    if !ran_without.is_empty() {
        result.reason_codes.push(ReasonCode::CatalogerInputUnavailable {
            catalogers: ran_without,
            ecosystems: ecosystems_of(failures, Loss::InputUnavailable),
        });
        result.value = GraphCompletenessValue::Unknown;
    }
    result
}

/// Spec 1652 (FR-005, contracts/wire.md) — what `--project-discovery`
/// dropped makes the document's verdict not `complete`.
///
/// Applied after classification rather than threaded through it, because it
/// changes only the verdict and its reasons, never the reachable set, and so
/// cannot disturb the classifier's invariants. The code is appended after any
/// `manifest-unread`, and the value follows the classifier's own rule —
/// reason codes present means `partial` — with one exception: an empty set
/// that is already `unknown` because a manifest went unread stays `unknown`.
/// Spec 1981 (FR-014) — declarations readers saw and could not read, as
/// `(reader, count)`. Appended after the classifier's own codes and before a
/// project-discovery drop. Any count makes a non-empty document `partial`; an
/// empty one `unknown`, as `manifest-unread` does: an empty set is not a
/// complete graph when declarations went unread.
pub fn apply_unread_declarations(
    mut result: GraphCompletenessResult,
    unread: UnreadManifests<'_>,
) -> GraphCompletenessResult {
    let mut counts: std::collections::BTreeMap<&str, usize> = std::collections::BTreeMap::new();
    for (reader, n) in unread.iter().copied().filter(|(_, n)| *n > 0) {
        *counts.entry(reader).or_default() += n;
    }
    if counts.is_empty() {
        return result;
    }
    result.reason_codes.push(ReasonCode::DeclarationsUnread {
        counts: counts.into_iter().map(|(r, n)| (r.to_string(), n)).collect(),
    });
    result.value = if result.total_count == 0 || result.value == GraphCompletenessValue::Unknown {
        GraphCompletenessValue::Unknown
    } else {
        GraphCompletenessValue::Partial
    };
    result
}

/// Spec 2004 (#2077) — inputs no reader reads (C348), by kind. Any makes a
/// non-empty document `partial` and an empty one `unknown`, as
/// [`apply_unread_declarations`] does.
pub fn apply_inputs_without_reader(mut result: GraphCompletenessResult, kinds: &[String]) -> GraphCompletenessResult {
    if kinds.is_empty() {
        return result;
    }
    result.reason_codes.push(ReasonCode::InputsWithoutReader { kinds: kinds.to_vec() });
    result.value = if result.total_count == 0 || result.value == GraphCompletenessValue::Unknown {
        GraphCompletenessValue::Unknown
    } else {
        GraphCompletenessValue::Partial
    };
    result
}

/// Spec 1992 (FR-004, research R4) — the ecosystems whose declared
/// dependencies count when they resolve to nothing. Spec 1995 (#2146,
/// research R1) adds gem, whose C115 names are dependencies the lock lacks.
/// Spec 2006 (#2157) adds deb, opkg and pypi, once their C115 no longer names
/// virtual packages, satisfied alternatives or marker-excluded requirements.
const UNRESOLVED_COUNTED: &[&str] = &["deb", "gem", "npm", "opkg", "pypi"];

/// Spec 1992 (FR-004) — the number of names in each counted ecosystem's C115
/// (`waybill:unresolved-declared-dep`), read from the components themselves.
/// The value is one name, or several as a JSON array or a JSON-encoded one.
pub fn unresolved_declared_counts(components: &[ResolvedComponent]) -> Vec<(String, usize)> {
    let mut counts: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    for c in components {
        let ecosystem = c.purl.ecosystem();
        if !UNRESOLVED_COUNTED.contains(&ecosystem) {
            continue;
        }
        let n = match c.extra_annotations.get("waybill:unresolved-declared-dep") {
            Some(serde_json::Value::Array(names)) => names.len(),
            Some(serde_json::Value::String(s)) => match serde_json::from_str::<Vec<String>>(s) {
                Ok(names) => names.len(),
                Err(_) => usize::from(!s.is_empty()),
            },
            _ => 0,
        };
        if n > 0 {
            *counts.entry(ecosystem.to_string()).or_default() += n;
        }
    }
    counts.into_iter().collect()
}

/// Spec 1992 (FR-004) — declared dependencies that resolved to no component
/// make a non-empty document `partial`, as an unread declaration does
/// ([`apply_unread_declarations`]); an `unknown` verdict stays `unknown`.
pub fn apply_unresolved_declarations(mut result: GraphCompletenessResult, counts: Vec<(String, usize)>) -> GraphCompletenessResult {
    if counts.is_empty() {
        return result;
    }
    result.reason_codes.push(ReasonCode::DeclaredDependenciesUnresolved { counts });
    result.value = if result.total_count == 0 || result.value == GraphCompletenessValue::Unknown {
        GraphCompletenessValue::Unknown
    } else {
        GraphCompletenessValue::Partial
    };
    result
}

pub fn apply_scope_drop(
    mut result: GraphCompletenessResult,
    scope_drop: Option<&crate::generate::project_discovery::ProjectDiscoveryDrop>,
) -> GraphCompletenessResult {
    let Some(drop) = scope_drop else {
        return result;
    };
    result.reason_codes.push(ReasonCode::ProjectDiscoveryScope {
        count: drop.main_modules.len(),
        ecosystems: drop.ecosystems.clone(),
    });
    let empty_and_unread = result.total_count == 0
        && result.value == GraphCompletenessValue::Unknown;
    if !empty_and_unread {
        result.value = GraphCompletenessValue::Partial;
    }
    result
}

/// Spec 1653 (FR-005) — boot libraries whose dependency edges the document
/// cannot carry, read from their own C247. Like
/// [`classify_go_transitive_coverage_degraded`], it reads what each component
/// says about itself, so no fact is threaded in from the scan.
///
/// Only on the classified path: a C247 is carried by a boot library, which is
/// never a file-tier component, so an empty set has none to count.
fn classify_boot_library_edges_incomplete(components: &[ResolvedComponent]) -> Option<ReasonCode> {
    let (mut incomplete, mut unknown) = (0usize, 0usize);
    for c in components {
        let Some(raw) = c
            .extra_annotations
            .get(waybill_scan::resolve::boot_library_edges::ANN_BOOT_LIBRARY_DEPENDENCIES)
            .and_then(|v| v.as_str())
        else {
            continue;
        };
        let Ok(v) = serde_json::from_str::<serde_json::Value>(raw) else {
            unknown += 1;
            continue;
        };
        if v.get("reason").is_some() {
            unknown += 1;
        } else if v.get("absent").and_then(|a| a.as_array()).is_some_and(|a| !a.is_empty()) {
            incomplete += 1;
        }
    }
    (incomplete + unknown > 0).then_some(ReasonCode::BootLibraryEdgesIncomplete { incomplete, unknown })
}

/// Spec 1995 (#1207): file-tier components the emitted graph does not reach
/// or leave: neither end of a relationship, not a direct target of the root
/// (`root_edges::root_targets`, over every component as the emitters compute
/// it), and not nested in a container.
pub fn unattached_file_components(
    components: &[ResolvedComponent],
    relationships: &[waybill_common::resolution::Relationship],
    target_ref: &str,
    root_anchors: &[String],
    attach: bool,
) -> usize {
    let is_file = |c: &&ResolvedComponent| {
        c.extra_annotations.get(waybill_scan::scan_fs::file_tier::COMPONENT_TIER_KEY).and_then(|v| v.as_str())
            == Some(waybill_scan::scan_fs::file_tier::COMPONENT_TIER_FILE_VALUE)
    };
    if !components.iter().any(|c| is_file(&c)) {
        return 0;
    }
    let mut touched: HashSet<&str> = HashSet::new();
    for r in relationships {
        touched.insert(r.from.as_str());
        touched.insert(r.to.as_str());
    }
    let root = if target_ref.is_empty() {
        std::collections::BTreeSet::new()
    } else {
        crate::generate::root_edges::root_targets(components, relationships, target_ref, root_anchors, attach)
    };
    components
        .iter()
        .filter(is_file)
        .filter(|c| c.parent_purl.is_none())
        .filter(|c| !touched.contains(c.purl.as_str()) && !root.contains(c.purl.as_str()))
        .count()
}

/// Spec 1995 (#1207): unattached file-tier components lower a `complete`
/// verdict to `partial` and add `file-components-unattached`; an `unknown`
/// one stays.
pub fn apply_unattached_files(mut result: GraphCompletenessResult, count: usize) -> GraphCompletenessResult {
    if count == 0 {
        return result;
    }
    result.reason_codes.push(ReasonCode::FileComponentsUnattached { count });
    if result.value == GraphCompletenessValue::Complete {
        result.value = GraphCompletenessValue::Partial;
    }
    result
}

/// Spec 1994 (#1339): manifests a reader read only partly lower a
/// `complete` verdict to `partial` and add `manifest-partial`. Appended after
/// the classifier's own codes; an `unknown` verdict stays `unknown`.
pub fn apply_partial_manifests(mut result: GraphCompletenessResult, partial: UnreadManifests<'_>) -> GraphCompletenessResult {
    let mut named: Vec<(&str, usize)> = partial.iter().copied().filter(|(_, n)| *n > 0).collect();
    if named.is_empty() {
        return result;
    }
    named.sort_by(|a, b| a.0.cmp(b.0));
    result.reason_codes.push(ReasonCode::ManifestPartial {
        ecosystem: named.iter().map(|(e, _)| *e).collect::<Vec<_>>().join(", "),
        count: named.iter().map(|(_, n)| *n).sum(),
    });
    if result.value == GraphCompletenessValue::Complete {
        result.value = GraphCompletenessValue::Partial;
    }
    result
}

/// Milestone 1273 FR-005 — one reason code for every unread manifest.
///
/// Counts are summed per call rather than per ecosystem pair, and the
/// ecosystems are sorted, so the rendered string is stable across runs and a
/// golden can pin it.
fn manifest_unread_code(unread: UnreadManifests<'_>) -> Option<ReasonCode> {
    let mut named: Vec<(&str, usize)> = unread.iter().copied().filter(|(_, n)| *n > 0).collect();
    if named.is_empty() {
        return None;
    }
    named.sort_by(|a, b| a.0.cmp(b.0));
    let total = named.iter().map(|(_, n)| *n).sum();
    let ecosystems: Vec<&str> = named.iter().map(|(e, _)| *e).collect();
    Some(ReasonCode::ManifestUnread {
        ecosystem: ecosystems.join(", "),
        count: total,
    })
}

/// complete?
///
/// Counts components whose own evidence says their transitive edges
/// came from a degraded tier. `go-sum-fallback` means the resolver's
/// high-fidelity steps did not reach the module and go.sum was used
/// instead; go.sum carries no parent-child topology, so those edges
/// were never resolved. `unresolved` means no source produced edges at
/// all.
///
/// The synthetic `pkg:golang/stdlib` node is excluded: it is emitted
/// unconditionally and carries no resolution provenance.
fn classify_go_transitive_coverage_degraded(
    components: &[ResolvedComponent],
) -> Option<ReasonCode> {
    let degraded = components
        .iter()
        .filter(|c| {
            c.extra_annotations
                .get("waybill:go-transitive-source")
                .and_then(|v| v.as_str())
                .is_some_and(|v| v == "go-sum-fallback" || v == "unresolved")
        })
        .count();
    if degraded == 0 {
        return None;
    }
    Some(ReasonCode::GoTransitiveCoverageDegraded {
        missing_count: degraded,
    })
}

/// Milestone 866 — package identity for the same-package tier lookup.
///
/// `Purl::name()` is the LAST path segment, which collides across
/// distinct packages in exactly the ecosystems this classifier covers:
/// Go modules with a major-version suffix
/// (`blackfriday/v2` and `go-md2man/v2` both report `"v2"`) and scoped
/// npm packages (`@types/node` and `@babel/node` both report `"node"`).
/// Keying on it lets one package's tier vouch for an unrelated one.
///
/// The versionless PURL is the actual package identity.
fn versionless_identity(purl: &waybill_common::types::purl::Purl) -> String {
    let s = purl.as_str();
    match s.split_once('@') {
        Some((base, _version)) => base.to_string(),
        None => s.to_string(),
    }
}

/// Milestone 177 classifier — identify ecosystems where the
/// transitive-edge closure is unwalkable due to design-tier or
/// analyzed-tier components lacking a same-package source-tier-or-
/// higher counterpart.
///
/// Two-pass algorithm per data-model.md §Entity 3:
///
///   1. Build a same-package lookup table keyed by `(purl.ecosystem(),
///      purl.name())`. Value: `true` iff any component with that key
///      has `sbom_tier ∈ {"source", "deployed", "build"}` (the "safe"
///      set per spec Q2).
///   2. Iterate components filtered to `sbom_tier ∈ {"design",
///      "analyzed"}` (the "triggering" set per spec Q2). For each
///      triggering component whose same-package key has no safe
///      counterpart in the lookup, add its PURL type to the affected-
///      ecosystems set.
///
/// Returns `Some(TransitiveEdgesUnresolvable { ecosystems })` when
/// the affected-ecosystems set is non-empty (sorted-deduplicated);
/// `None` otherwise.
///
/// Complexity: O(N) time, O(N) auxiliary space. Pure function.
fn classify_transitive_edges_unresolvable(
    components: &[ResolvedComponent],
) -> Option<ReasonCode> {
    use std::collections::HashMap;

    // Pass 1: same-package safety lookup.
    let mut safe_packages: HashMap<(String, String), bool> = HashMap::new();
    for c in components {
        let key = (c.purl.ecosystem().to_string(), versionless_identity(&c.purl));
        let is_safe = matches!(
            c.sbom_tier,
            Some(waybill_common::types::vocab::SbomTier::Source) | Some(waybill_common::types::vocab::SbomTier::Deployed) | Some(waybill_common::types::vocab::SbomTier::Build)
        );
        let entry = safe_packages.entry(key).or_insert(false);
        *entry = *entry || is_safe;
    }

    // Pass 2: collect affected ecosystems, and (spec 1677) the ones named
    // through a design-tier component, from the same loop.
    let mut affected_ecosystems: HashSet<String> = HashSet::new();
    let mut inventory: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    // Spec 1986 (research R4): the ecosystems a tier cause names, which
    // degrade as a whole; the rest are named only by an unread list.
    let mut tier_named: HashSet<String> = HashSet::new();
    for c in components {
        // Spec 1986: a component whose own dependency list was not read
        // leaves its ecosystem's transitive edges unwalkable, whatever its
        // tier. A `declarations` mark is `declarations-unread`'s to name.
        if waybill_scan::scan_fs::package_db::DependenciesUnread::of(&c.extra_annotations)
            == Some(waybill_scan::scan_fs::package_db::DependenciesUnread::List)
        {
            affected_ecosystems.insert(c.purl.ecosystem().to_string());
        }
        let is_triggering_tier = matches!(
            c.sbom_tier,
            Some(waybill_common::types::vocab::SbomTier::Design) | Some(waybill_common::types::vocab::SbomTier::Analyzed)
        );
        if !is_triggering_tier {
            continue;
        }
        let key = (c.purl.ecosystem().to_string(), versionless_identity(&c.purl));
        if !safe_packages.get(&key).copied().unwrap_or(false) {
            affected_ecosystems.insert(c.purl.ecosystem().to_string());
            tier_named.insert(c.purl.ecosystem().to_string());
            if c.sbom_tier == Some(waybill_common::types::vocab::SbomTier::Design) {
                inventory.insert(c.purl.ecosystem().to_string());
            }
        }
    }

    if affected_ecosystems.is_empty() {
        return None;
    }
    let mut sorted: Vec<String> = affected_ecosystems.into_iter().collect();
    sorted.sort();
    let unread_only = sorted.iter().filter(|e| !tier_named.contains(*e)).cloned().collect();
    Some(ReasonCode::TransitiveEdgesUnresolvable { ecosystems: sorted, inventory: inventory.into_iter().collect(), unread_only })
}

/// Spec 1972 (#2014, FR-008): the main modules the root reaches by an edge.
///
/// With a named root, the main modules it retained (milestone 860, every
/// one except the subject alias). Otherwise, every component marked as a
/// main module except the selected subject. Both are the same set, so a
/// named and an unnamed root reach the same components. It replaces
/// milestone 158's workspace-peer edges, which gave a promoted root edges to
/// its losers only, and for Go only to those sharing a workspace directory,
/// and gave a placeholder root none, leaving the flat attach to supply them.
///
/// `components` are the scan's components before the override's demotion.
pub fn root_main_modules(
    components: &[ResolvedComponent],
    override_active: bool,
    retained: &[String],
    subject_main_module: Option<&str>,
) -> Vec<String> {
    if override_active {
        return retained.to_vec();
    }
    let mut seen: HashSet<String> = HashSet::new();
    components
        .iter()
        .filter(|c| crate::generate::root_selector::is_main_module(c))
        .map(|c| c.purl.as_str().to_string())
        .filter(|p| Some(p.as_str()) != subject_main_module)
        .filter(|p| seen.insert(p.clone()))
        .collect()
}

/// Milestone 192 pre-rewrite: re-anchor DependsOn edges whose `.from`
/// is a dropped-main-module PURL onto `target_ref`. Called from the
/// three format emitters BEFORE `compute_graph_completeness` runs, so
/// the classifier sees the same edge topology that the emitters will
/// later serialize (via the m086 rewrite at build_dependencies /
/// build_relationships time).
///
/// Without this, operator-override scans (`--root-name X`) that drop
/// a native main-module leave stale `.from = <dropped-purl>` edges in
/// the relationships vec; BFS from the synthetic target_ref then
/// can't reach the transitive deps that used to hang off the dropped
/// mainmod, and the classifier over-fires
/// `partial: orphaned-components-detected: N`.
///
/// Extracted in milestone 194 US4 from `cyclonedx/builder.rs` (added
/// by #570) so SPDX 2.3 + SPDX 3 emitters get the same pre-rewrite,
/// closing the format-parity gap for graph-completeness on operator-
/// override scans (SC-005: pico corpus SBOMs → `complete` across all
/// three formats).
/// Milestone 868 (#887) — anchor the document root to each resolve component.
///
/// A resolve's graph is read correctly and, without this, connected to
/// nothing: on the measured target 760 well-formed edges sat in a document
/// where 1 of 331 components was reachable from the root.
///
/// This is the only relationship the feature INTRODUCES — the
/// resolve→requirement edges are read from the lockfile's declared
/// `requirements`. It is distinguishable from a declared dependency by its
/// target, which is explicitly marked as a resolve rather than a package
/// (FR-004 / contract A-3), which is why the edge itself carries no marker
/// and stays an ordinary dependency edge that consumers traverse unmodified.
/// Milestone 1280 (#1346) — **no edge-specific reachability pass exists, and
/// that is the finding rather than an omission.**
///
/// The nix closure tier began contributing dependency edges in milestone 1280.
/// Nothing here needed to change: the BFS already seeds from the document root
/// and walks whatever is in `relationships`, so a closure component the
/// projection connects simply stops being an orphan. Measured on the
/// aarch64-darwin moat closure, orphans fell 359 → 25 with no change to this
/// module.
///
/// What *did* need narrowing is the orphan *reason* rule, in
/// `generate/orphan_reason.rs`: its milestone-1218 guard treated
/// `waybill:closure-role` as a sufficient explanation for any orphan, which is
/// true only of the `unreferenced` role.
pub fn anchor_resolve_components(
    relationships: &[Relationship],
    components: &[ResolvedComponent],
    target_ref: &str,
) -> Vec<Relationship> {
    let existing: HashSet<(&str, &str)> = relationships
        .iter()
        .map(|r| (r.from.as_str(), r.to.as_str()))
        .collect();
    let mut out = relationships.to_vec();
    for c in components {
        let is_resolve = c
            .extra_annotations
            .get("waybill:component-kind")
            .and_then(|v| v.as_str())
            == Some("lockfile-resolve");
        if !is_resolve {
            continue;
        }
        let purl = c.purl.as_str();
        if purl == target_ref || existing.contains(&(target_ref, purl)) {
            continue;
        }
        out.push(Relationship {
            from: target_ref.to_string(),
            to: purl.to_string(),
            relationship_type: RelationshipType::DependsOn,
            provenance: EnrichmentProvenance {
                source: "milestone-868-resolve-ownership".to_string(),
                data_type: "dependency-graph".to_string(),
            },
        });
    }
    out
}

/// #1626: re-key edges at the subject alias (the main module FR-011
/// dropped because the override names its coordinate) onto the root's
/// ref. Edges between the alias and the root become self-edges and are
/// dropped; duplicates the re-keying creates are dropped too.
fn rekey_subject_alias(
    relationships: &[Relationship],
    subject_alias: Option<&str>,
    target_ref: &str,
) -> Vec<Relationship> {
    let Some(alias) = subject_alias.filter(|a| *a != target_ref) else {
        return relationships.to_vec();
    };
    let mut seen: HashSet<(String, String, RelationshipType)> = HashSet::new();
    let mut out = Vec::with_capacity(relationships.len());
    for r in relationships {
        let mut r = r.clone();
        if r.from == alias {
            r.from = target_ref.to_string();
        }
        if r.to == alias {
            r.to = target_ref.to_string();
        }
        if r.from == r.to {
            continue;
        }
        if seen.insert((r.from.clone(), r.to.clone(), r.relationship_type.clone())) {
            out.push(r);
        }
    }
    out
}

pub fn anchor_retained_mainmod_edges(
    relationships: &[Relationship],
    retained_main_module_purls: &[String],
    subject_alias: Option<&str>,
    target_ref: &str,
) -> Vec<Relationship> {
    let relationships = rekey_subject_alias(relationships, subject_alias, target_ref);
    let relationships = relationships.as_slice();
    if retained_main_module_purls.is_empty() {
        return relationships.to_vec();
    }

    // Milestone 860 (#863). This function used to REWRITE every edge
    // sourced at a dropped main module so it sourced from the override
    // root instead. That made sense while the modules were being
    // deleted — the edges had to go somewhere. Now the modules are
    // retained, so their edges stay with them, and the root is anchored
    // TO them instead.
    //
    // Rewriting here would flatten the workspace: on maven-guice all
    // sixteen modules' dependencies would collapse onto one root and the
    // module layer would carry nothing.
    let mut out = relationships.to_vec();
    let existing: HashSet<(&str, &str)> = relationships
        .iter()
        .map(|r| (r.from.as_str(), r.to.as_str()))
        .collect();

    for purl in retained_main_module_purls {
        // FR-011: a module whose identity equals the root IS the root.
        // Anchoring it to itself would be a self-edge.
        if purl.as_str() == target_ref {
            continue;
        }
        if existing.contains(&(target_ref, purl.as_str())) {
            continue;
        }
        out.push(Relationship {
            from: target_ref.to_string(),
            to: purl.clone(),
            relationship_type: RelationshipType::DependsOn,
            provenance: EnrichmentProvenance {
                source: "milestone-860-retained-main-module".to_string(),
                data_type: "dependency-graph".to_string(),
            },
        });
    }
    out
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;

    /// Spec 1717 research R5: a lost `pants_go` already makes the verdict
    /// `unknown`; the pass's `input-unavailable` entry adds its reason code and
    /// does not move the verdict. (Spec 2025 moved it here from
    /// `scan_fs/component_passes.rs`, which is in `waybill-scan`.)
    #[test]
    fn s1717_a_lost_pants_go_adds_a_reason_code_and_keeps_the_verdict() {
        use super::{apply_cataloger_failures, join_reason_codes, GraphCompletenessResult};
        use waybill_scan::scan_fs::catalog::failures::CatalogFailure;
        use waybill_scan::scan_fs::catalog::Reason;
        let lost = CatalogFailure {
            cataloger: waybill_scan::scan_fs::walk_registry::ReaderId::PANTS_GO.as_str(),
            reason: Reason::RegistrationFailed,
            file: None,
            input: None,
            ecosystems: vec!["generic"],
        };
        let pass = CatalogFailure {
            cataloger: "pass:pants-go-enrich",
            reason: Reason::InputUnavailable,
            file: None,
            input: Some(waybill_scan::scan_fs::walk_registry::ReaderId::PANTS_GO.as_str()),
            ecosystems: Vec::new(),
        };
        let without = apply_cataloger_failures(GraphCompletenessResult::trivially_complete(), std::slice::from_ref(&lost));
        let with = apply_cataloger_failures(GraphCompletenessResult::trivially_complete(), &[lost, pass]);
        assert_eq!(with.value, without.value, "the verdict does not move");
        let rendered = join_reason_codes(&with.reason_codes);
        assert!(rendered.contains("cataloger-input-unavailable: pass:pants-go-enrich"), "{rendered}");
        assert!(!join_reason_codes(&without.reason_codes).contains("cataloger-input-unavailable"), "control");
    }

    /// Spec 1994 (#1339): a partly read manifest lowers `complete` to
    /// `partial` and says how many; zero counts add nothing.
    #[test]
    fn s1994_a_partly_read_manifest_lowers_complete_only() {
        let lowered = apply_partial_manifests(GraphCompletenessResult::trivially_complete(), &[("haskell", 1)]);
        assert_eq!(lowered.value, GraphCompletenessValue::Partial);
        assert_eq!(join_reason_codes(&lowered.reason_codes), "manifest-partial: 1 haskell manifest(s) partly read");
        let none = apply_partial_manifests(GraphCompletenessResult::trivially_complete(), &[("haskell", 0)]);
        assert_eq!((none.value, none.reason_codes.len()), (GraphCompletenessValue::Complete, 0));
        let unknown = GraphCompletenessResult { value: GraphCompletenessValue::Unknown, ..GraphCompletenessResult::trivially_complete() };
        assert_eq!(apply_partial_manifests(unknown, &[("haskell", 2)]).value, GraphCompletenessValue::Unknown);
    }

    /// Spec 1994 (#1864): a partial loss lowers `complete` to `partial`,
    /// names its cataloger, and never raises `unknown`.
    #[test]
    fn s1994_a_partial_loss_lowers_complete_only() {
        use waybill_scan::scan_fs::catalog::failures::CatalogFailure;
        let loss = CatalogFailure {
            cataloger: "brew",
            reason: waybill_scan::scan_fs::catalog::Reason::UnreadableEntry,
            file: Some("Cellar/x/1/INSTALL_RECEIPT.json".to_string()),
            input: None,
            ecosystems: vec!["brew"],
        };
        let lowered = apply_cataloger_failures(GraphCompletenessResult::trivially_complete(), std::slice::from_ref(&loss));
        assert_eq!(lowered.value, GraphCompletenessValue::Partial);
        assert_eq!(join_reason_codes(&lowered.reason_codes), "cataloger-input-partial: brew");
        let unknown = GraphCompletenessResult { value: GraphCompletenessValue::Unknown, ..GraphCompletenessResult::trivially_complete() };
        assert_eq!(apply_cataloger_failures(unknown, &[loss]).value, GraphCompletenessValue::Unknown);
        assert_eq!(apply_cataloger_failures(GraphCompletenessResult::trivially_complete(), &[]).value, GraphCompletenessValue::Complete);
    }

    fn rel(from: &str, to: &str) -> Relationship {
        Relationship {
            from: from.to_string(),
            to: to.to_string(),
            relationship_type: RelationshipType::DependsOn,
            provenance: EnrichmentProvenance {
                source: "test".to_string(),
                data_type: "dependency-graph".to_string(),
            },
        }
    }

    /// #1626: the subject alias is re-keyed onto the root at both ends.
    /// An edge between the alias and the root becomes a self-edge and is
    /// dropped; an edge the re-keying duplicates is emitted once.
    #[test]
    fn s1626_subject_alias_is_rekeyed_onto_the_root() {
        let app = "pkg:cargo/app@1.0.0";
        let rels = vec![
            rel(app, "pkg:cargo/dep@2.0.0"),
            rel("pkg:cargo/sibling@1.0.0", app),
            rel("root@1", "pkg:cargo/dep@2.0.0"),
            rel("root@1", app),
            rel("pkg:cargo/dep@2.0.0", "pkg:cargo/leaf@3.0.0"),
        ];
        let out = anchor_retained_mainmod_edges(&rels, &[], Some(app), "root@1");
        let pairs: Vec<(&str, &str)> =
            out.iter().map(|r| (r.from.as_str(), r.to.as_str())).collect();
        assert_eq!(
            pairs,
            [
                ("root@1", "pkg:cargo/dep@2.0.0"),
                ("pkg:cargo/sibling@1.0.0", "root@1"),
                ("pkg:cargo/dep@2.0.0", "pkg:cargo/leaf@3.0.0"),
            ]
        );
        // No alias, or an alias equal to the root's ref: unchanged.
        assert_eq!(anchor_retained_mainmod_edges(&rels, &[], None, "root@1").len(), rels.len());
        assert_eq!(anchor_retained_mainmod_edges(&rels, &[], Some("root@1"), "root@1").len(), rels.len());
    }

    /// T014 — invariant I2 (FR-001, C-3.3). Every edge endpoint must
    /// resolve to a component present in the document.
    #[test]
    fn m860_no_edge_dangles_after_anchoring() {
        // crate-a is a retained module; dep-x is its dependency.
        let rels = vec![rel("pkg:cargo/crate-a@1.0.0", "pkg:cargo/dep-x@2.0.0")];
        let retained = vec!["pkg:cargo/crate-a@1.0.0".to_string()];
        let out = anchor_retained_mainmod_edges(&rels, &retained, None, "root@1");

        // The component set that will be emitted: root + module + dep.
        let present: HashSet<&str> =
            ["root@1", "pkg:cargo/crate-a@1.0.0", "pkg:cargo/dep-x@2.0.0"]
                .into_iter()
                .collect();
        for r in &out {
            assert!(present.contains(r.from.as_str()), "I2: dangling from {}", r.from);
            assert!(present.contains(r.to.as_str()), "I2: dangling to {}", r.to);
        }
        assert!(
            out.iter().any(|r| r.from == "pkg:cargo/crate-a@1.0.0"),
            "FR-007: the module MUST keep its own outbound edge",
        );
    }

    /// T015 — invariant I3 (FR-008). Every retained module reachable
    /// from the subject, including one that nothing else depends on.
    #[test]
    fn m860_every_retained_module_is_reachable_from_the_root() {
        let rels = vec![rel("pkg:cargo/crate-a@1.0.0", "pkg:cargo/crate-b@1.0.0")];
        let retained = vec![
            "pkg:cargo/crate-a@1.0.0".to_string(),
            "pkg:cargo/crate-b@1.0.0".to_string(),
        ];
        let out = anchor_retained_mainmod_edges(&rels, &retained, None, "root@1");
        for m in &retained {
            assert!(
                out.iter().any(|r| r.from == "root@1" && &r.to == m),
                "I3/FR-008: root must depend on {m} — flat fan-out, not only the un-depended-upon",
            );
        }
        // crate-b is depended upon by crate-a AND anchored to the root.
        // FR-008 rejects selecting only the graph's top, because a
        // missing inbound edge would then orphan a module silently.
        assert_eq!(out.len(), 3, "1 original edge + 2 anchors");
    }

    /// FR-011 — a module whose identity equals the root is the root; no
    /// self-edge is emitted.
    #[test]
    fn m860_module_matching_the_root_gets_no_self_edge() {
        let retained = vec!["root@1".to_string(), "pkg:cargo/other@1.0.0".to_string()];
        let out = anchor_retained_mainmod_edges(&[], &retained, None, "root@1");
        assert!(
            !out.iter().any(|r| r.from == r.to),
            "FR-011: no self-edge; got {out:?}",
        );
        assert_eq!(out.len(), 1, "only the non-colliding module is anchored");
    }

    /// Passthrough guard: with nothing retained the graph is untouched,
    /// which is what keeps the eight zero-main-module corpus targets
    /// byte-identical (SC-005).
    #[test]
    fn m860_no_retained_modules_leaves_the_graph_untouched() {
        let rels = vec![rel("a", "b"), rel("b", "c")];
        let out = anchor_retained_mainmod_edges(&rels, &[], None, "root@1");
        assert_eq!(out, rels, "SC-005: no retained modules ⇒ no change at all");
    }
    use crate::generate::graph_completeness::test_support::{
        mk_component, mk_main_module, mk_rel, selection_with_main_module,
    };
    use crate::generate::root_selector::RootSelectionResult;

    fn unresolved(purl: &str, names: &[&str]) -> ResolvedComponent {
        let mut c = mk_component(purl);
        c.extra_annotations.insert("waybill:unresolved-declared-dep".to_string(), serde_json::json!(names));
        c
    }

    fn file(purl: &str) -> ResolvedComponent {
        let mut c = mk_component(purl);
        c.extra_annotations.insert(
            waybill_scan::scan_fs::file_tier::COMPONENT_TIER_KEY.to_string(),
            serde_json::json!(waybill_scan::scan_fs::file_tier::COMPONENT_TIER_FILE_VALUE),
        );
        c
    }

    /// Spec 1995 (#2146) counts gem beside npm; spec 2006 (#2157) adds deb,
    /// opkg and pypi. Others are not counted.
    #[test]
    fn s2006_deb_gem_npm_opkg_pypi_are_counted() {
        let comps = vec![
            unresolved("pkg:gem/waybill-fixture-a@1", &["diff-lcs"]),
            unresolved("pkg:npm/waybill-fixture-b@1", &["x", "y"]),
            unresolved("pkg:pypi/waybill-fixture-c@1", &["waybill-fixture-gone"]),
            unresolved("pkg:deb/debian/waybill-fixture-d@1", &["a | b"]),
            unresolved("pkg:opkg/waybill-fixture-e@1", &["f"]),
            unresolved("pkg:cargo/waybill-fixture-g@1", &["h"]),
        ];
        assert_eq!(
            unresolved_declared_counts(&comps),
            vec![
                ("deb".to_string(), 1),
                ("gem".to_string(), 1),
                ("npm".to_string(), 2),
                ("opkg".to_string(), 1),
                ("pypi".to_string(), 1)
            ]
        );
    }

    /// Spec 1995 (#1207): a file-tier component no edge touches is counted;
    /// one an edge or the root reaches, or a container holds, is not.
    #[test]
    fn s1995_unattached_file_components() {
        let root = "pkg:generic/waybill-fixture-root@1";
        let mut nested = file("pkg:generic/waybill-fixture-inner@1");
        nested.parent_purl = Some("pkg:generic/waybill-fixture-box@1".to_string());
        let comps = vec![
            file("pkg:generic/waybill-fixture-loose@1"),
            file("pkg:generic/waybill-fixture-linked@1"),
            file("pkg:generic/waybill-fixture-anchored@1"),
            file("pkg:generic/waybill-fixture-target@1"),
            nested,
        ];
        // `linked` leaves an edge; `target` is one's target, as an image's
        // root reaches its files.
        let rels = vec![
            mk_rel("pkg:generic/waybill-fixture-linked@1", "pkg:generic/waybill-fixture-x@1"),
            mk_rel("pkg:generic/waybill-fixture-x@1", "pkg:generic/waybill-fixture-target@1"),
        ];
        let anchors = vec!["pkg:generic/waybill-fixture-anchored@1".to_string()];
        assert_eq!(unattached_file_components(&comps, &rels, root, &anchors, false), 1);
        // With the image gate open the root reaches every graph-top.
        assert_eq!(unattached_file_components(&comps, &rels, root, &anchors, true), 0);
        assert_eq!(unattached_file_components(&[mk_component("pkg:cargo/a@1")], &[], root, &[], false), 0);
    }

    #[test]
    fn s1995_unattached_files_lower_complete_only() {
        let lowered = apply_unattached_files(GraphCompletenessResult::trivially_complete(), 2);
        assert_eq!(lowered.value, GraphCompletenessValue::Partial);
        assert_eq!(join_reason_codes(&lowered.reason_codes), "file-components-unattached: 2");
        let none = apply_unattached_files(GraphCompletenessResult::trivially_complete(), 0);
        assert_eq!((none.value, none.reason_codes.len()), (GraphCompletenessValue::Complete, 0));
        let unknown = GraphCompletenessResult { value: GraphCompletenessValue::Unknown, ..GraphCompletenessResult::trivially_complete() };
        assert_eq!(apply_unattached_files(unknown, 3).value, GraphCompletenessValue::Unknown);
    }

    /// Spec 2000 (#2149): the selection indexes the list with its file-tier
    /// components; one that sorts before the subject must not shift the
    /// seed onto the next component (here an archive, which then read as
    /// reachable and lost its orphan reason).
    #[test]
    fn s2000_a_file_tier_component_before_the_subject_does_not_shift_it() {
        let mut file = mk_component("pkg:generic/file-tier?content-sha256=00");
        file.extra_annotations.insert(
            waybill_scan::scan_fs::file_tier::COMPONENT_TIER_KEY.to_string(),
            serde_json::json!(waybill_scan::scan_fs::file_tier::COMPONENT_TIER_FILE_VALUE),
        );
        let components = vec![
            file,
            mk_main_module("pkg:generic/waybill-fixture-a@1.0.0"),
            mk_component("pkg:generic/waybill-fixture-b-2.0.0.tar.gz"),
        ];
        // `MainModule(1)` against the list above: the main module.
        let result = compute_graph_completeness(&components, &[], &selection_with_main_module(1), "", &[], &[], false);
        assert!(result.reachable_set.contains("pkg:generic/waybill-fixture-a@1.0.0"), "{:?}", result.reachable_set);
        assert!(!result.reachable_set.contains("pkg:generic/waybill-fixture-b-2.0.0.tar.gz"), "{:?}", result.reachable_set);
        assert_eq!(result.orphan_count, 1);
    }

    #[test]
    fn empty_components_is_trivially_complete() {
        let result = compute_graph_completeness(&[], &[], &selection_with_main_module(0), "", &[], &[], false);
        assert_eq!(result.value, GraphCompletenessValue::Complete);
        assert_eq!(result.total_count, 0);
        assert_eq!(result.reachable_count, 0);
        assert_eq!(result.orphan_count, 0);
        assert!(result.reason_codes.is_empty());
    }

    #[test]
    fn single_package_no_peers_is_complete_sc007a() {
        // T017a / SC-007(a) — single-package repo, root + 3 direct
        // deps, no losers. Value MUST be Complete.
        let components = vec![
            mk_main_module("pkg:npm/root@1.0.0"),
            mk_component("pkg:npm/a@1.0.0"),
            mk_component("pkg:npm/b@1.0.0"),
            mk_component("pkg:npm/c@1.0.0"),
        ];
        let relationships = vec![
            mk_rel("pkg:npm/root@1.0.0", "pkg:npm/a@1.0.0"),
            mk_rel("pkg:npm/root@1.0.0", "pkg:npm/b@1.0.0"),
            mk_rel("pkg:npm/root@1.0.0", "pkg:npm/c@1.0.0"),
        ];
        let result = compute_graph_completeness(
            &components,
            &relationships,
            &selection_with_main_module(0),
            "",
            &[],
            &[],
            false,
        );
        assert_eq!(result.value, GraphCompletenessValue::Complete);
        assert!(result.reason_codes.is_empty());
        assert_eq!(result.total_count, 4);
        assert_eq!(result.reachable_count, 4);
        assert_eq!(result.orphan_count, 0);
    }

    #[test]
    fn orphan_present_produces_partial_with_orphaned_reason_q2() {
        // T027 / SC-007(g) — Q2 orphan classification.
        let components = vec![
            mk_main_module("pkg:npm/root@1.0.0"),
            mk_component("pkg:npm/reachable-a@1.0.0"),
            mk_component("pkg:npm/reachable-b@1.0.0"),
            mk_component("pkg:npm/reachable-c@1.0.0"),
            mk_component("pkg:npm/orphan@1.0.0"),
        ];
        let relationships = vec![
            mk_rel("pkg:npm/root@1.0.0", "pkg:npm/reachable-a@1.0.0"),
            mk_rel("pkg:npm/root@1.0.0", "pkg:npm/reachable-b@1.0.0"),
            mk_rel("pkg:npm/root@1.0.0", "pkg:npm/reachable-c@1.0.0"),
        ];
        let result = compute_graph_completeness(
            &components,
            &relationships,
            &selection_with_main_module(0),
            "",
            &[],
            &[],
            false,
        );
        assert_eq!(result.value, GraphCompletenessValue::Partial);
        assert_eq!(result.orphan_count, 1);
        assert_eq!(result.reason_codes.len(), 1);
        assert!(matches!(
            result.reason_codes[0],
            ReasonCode::OrphanedComponentsDetected { orphan_count: 1 }
        ));
        assert_eq!(
            join_reason_codes(&result.reason_codes),
            "orphaned-components-detected: 1 component(s) not reachable from root"
        );
    }

    #[test]
    fn multi_root_bfs_two_ecosystems_complete_q3() {
        // T028 / SC-007(i) — Q3 multi-root BFS with 2 ecosystems, each
        // with its own main-module and reachable set.
        let components = vec![
            mk_main_module("pkg:npm/npm-root@1.0.0"),
            mk_component("pkg:npm/npm-a@1.0.0"),
            mk_component("pkg:npm/npm-b@1.0.0"),
            mk_component("pkg:npm/npm-c@1.0.0"),
            mk_main_module("pkg:gem/gem-root@1.0.0"),
            mk_component("pkg:gem/gem-a@1.0.0"),
            mk_component("pkg:gem/gem-b@1.0.0"),
        ];
        let relationships = vec![
            mk_rel("pkg:npm/npm-root@1.0.0", "pkg:npm/npm-a@1.0.0"),
            mk_rel("pkg:npm/npm-root@1.0.0", "pkg:npm/npm-b@1.0.0"),
            mk_rel("pkg:npm/npm-root@1.0.0", "pkg:npm/npm-c@1.0.0"),
            mk_rel("pkg:gem/gem-root@1.0.0", "pkg:gem/gem-a@1.0.0"),
            mk_rel("pkg:gem/gem-root@1.0.0", "pkg:gem/gem-b@1.0.0"),
        ];
        let result = compute_graph_completeness(
            &components,
            &relationships,
            &selection_with_main_module(0),
            "",
            &[],
            &[],
            false,
        );
        assert_eq!(result.value, GraphCompletenessValue::Complete);
        assert!(result.reason_codes.is_empty());
        assert_eq!(result.total_count, 7);
        assert_eq!(result.reachable_count, 7);
    }

    #[test]
    fn combined_reason_multi_eco_plus_orphan_q3() {
        // T029 / SC-007(j) — Q3 combined-reason. npm root fine + gem
        // ecosystem has emitted components but no main-module → drives
        // multi-ecosystem-partial-root: gem. Plus a floating orphan
        // in a THIRD ecosystem that CAN pick a main-module but the
        // orphan isn't reachable from it.
        let components = vec![
            mk_main_module("pkg:npm/npm-root@1.0.0"),
            mk_component("pkg:npm/npm-a@1.0.0"),
            // gem has an emitted component but NO main-module →
            // multi-ecosystem-partial-root: gem.
            mk_component("pkg:gem/gem-orphan@1.0.0"),
            // cargo has a main-module but a residual orphan not
            // reachable from it.
            mk_main_module("pkg:cargo/cargo-root@1.0.0"),
            mk_component("pkg:cargo/cargo-orphan@1.0.0"),
        ];
        let relationships = vec![
            mk_rel("pkg:npm/npm-root@1.0.0", "pkg:npm/npm-a@1.0.0"),
            // Note: NO edge from cargo-root to cargo-orphan.
        ];
        let result = compute_graph_completeness(
            &components,
            &relationships,
            &selection_with_main_module(0),
            "",
            &[],
            &[],
            false,
        );
        assert_eq!(result.value, GraphCompletenessValue::Partial);
        // Should have BOTH reason codes.
        let has_multi = result.reason_codes.iter().any(|c| {
            matches!(c, ReasonCode::MultiEcosystemPartialRoot { ecosystems }
                     if ecosystems == &vec!["gem".to_string()])
        });
        let has_orphan = result.reason_codes.iter().any(|c| {
            matches!(c, ReasonCode::OrphanedComponentsDetected { orphan_count: 1 })
        });
        assert!(has_multi, "expected multi-ecosystem-partial-root: gem");
        assert!(has_orphan, "expected orphaned-components-detected: 1");
        // Joined string format.
        let joined = join_reason_codes(&result.reason_codes);
        assert_eq!(
            joined,
            "multi-ecosystem-partial-root: gem; orphaned-components-detected: 1 component(s) not reachable from root"
        );
    }

    #[test]
    fn caution_first_partial_with_multi_ecosystem_when_no_seed_q1() {
        // T026 / SC-007(h) — Q1 caution-first. selection.subject
        // points to an index that doesn't exist in components[], and
        // target_ref is empty. The seed set is empty AND the classifier
        // detects an npm ecosystem with no root → emits `partial` with
        // `multi-ecosystem-partial-root: npm`. This IS the caution-first
        // behavior: no positive claim of `complete`, and we CAN name the
        // gap class, so `partial` is honest (not `unknown`).
        let components = vec![mk_component("pkg:npm/orphan@1.0.0")];
        let selection = RootSelectionResult {
            subject: crate::generate::root_selector::ResolvedRootSubject::MainModule(99), // invalid idx
            heuristic: None,
            losers: Vec::new(),
            lost_catalogers: Vec::new(),
        };
        let result = compute_graph_completeness(&components, &[], &selection, "", &[], &[], false);
        assert_eq!(result.value, GraphCompletenessValue::Partial);
        assert!(result.reason_codes.iter().any(|c| matches!(
            c,
            ReasonCode::MultiEcosystemPartialRoot { ecosystems } if ecosystems == &vec!["npm".to_string()]
        )));
    }
}

/// Spec 1537 (#1566), T008: the classifier reads the root's adjacency from
/// `root_edges::root_targets`, anchors included, so its verdict matches what
/// the emitters attach.
#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod s1537_root_edges_tests {
    use super::*;
    use crate::generate::graph_completeness::test_support::{
        mk_component, mk_rel, selection_with_operator_override,
    };

    const ROOT: &str = "pkg:generic/waybill-fixture-root@1";
    const A: &str = "pkg:pypi/waybill-fixture-a@1.0.0";
    const B: &str = "pkg:pypi/waybill-fixture-b@2.0.0";
    const C: &str = "pkg:pypi/waybill-fixture-c@3.0.0";
    const DEP: &str = "pkg:generic/waybill-fixture-dep@1";

    fn grade(components: &[ResolvedComponent], rels: &[Relationship], anchors: &[&str], attach: bool) -> GraphCompletenessResult {
        let anchors: Vec<String> = anchors.iter().map(|a| a.to_string()).collect();
        compute_graph_completeness(components, rels, &selection_with_operator_override(), ROOT, &[], &anchors, attach)
    }

    /// #1566's shape: an anchor, no relationship edge and no project. The
    /// gate is open, so every graph-top is attached and the verdict is
    /// `complete`.
    #[test]
    fn an_anchored_root_with_no_edges_is_complete() {
        let comps = vec![mk_component(A), mk_component(B), mk_component(DEP)];
        let r = grade(&comps, &[], &[DEP], true);
        assert_eq!(r.value, GraphCompletenessValue::Complete, "{:?}", r.reason_codes);
        assert_eq!(r.orphan_count, 0);
    }

    /// With the gate closed (a scan with a project, spec 1972), an
    /// undeclared package is stranded and the verdict must not say
    /// `complete`.
    #[test]
    fn a_closed_gate_strands_an_undeclared_package() {
        let comps = vec![mk_component(A), mk_component(C), mk_component(DEP)];
        let r = grade(&comps, &[mk_rel(ROOT, C)], &[DEP], false);
        assert_ne!(r.value, GraphCompletenessValue::Complete);
        assert_eq!(r.orphan_count, 1);
        assert!(!r.reachable_set.contains(A));
        assert!(r.reachable_set.contains(DEP), "the anchor is reachable");
    }

    /// I-2 by construction (contract I-2, A1): what the classifier reaches
    /// from the root is exactly what `root_targets` licenses, plus their
    /// closure. The seed set is not re-derived here.
    #[test]
    fn the_reachable_set_is_root_targets_and_their_closure() {
        let cases: Vec<(Vec<ResolvedComponent>, Vec<Relationship>, Vec<&str>)> = vec![
            (vec![mk_component(A), mk_component(B), mk_component(DEP)], vec![], vec![DEP]),
            (vec![mk_component(A), mk_component(C), mk_component(DEP)], vec![mk_rel(ROOT, C)], vec![DEP]),
            (vec![mk_component(A), mk_component(B)], vec![mk_rel(A, B)], vec![]),
        ];
        for (comps, rels, anchors) in cases {
            let owned: Vec<String> = anchors.iter().map(|a| a.to_string()).collect();
            let attach = crate::generate::root_edges::attaches_graph_tops(
                &comps,
                crate::generate::root_selector::ScanTargetKind::Path,
            );
            let mut want: HashSet<String> =
                crate::generate::root_edges::root_targets(&comps, &rels, ROOT, &owned, attach).into_iter().collect();
            loop {
                let more: Vec<String> = rels
                    .iter()
                    .filter(|r| want.contains(&r.from) && !want.contains(&r.to))
                    .map(|r| r.to.clone())
                    .collect();
                if more.is_empty() {
                    break;
                }
                want.extend(more);
            }
            want.retain(|p| comps.iter().any(|c| c.purl.as_str() == p));
            let got = grade(&comps, &rels, &anchors, attach).reachable_set;
            assert_eq!(got, want);
        }
    }
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod s1541_containment_tests {
    use super::*;
    use crate::generate::graph_completeness::test_support::{
        mk_component, mk_rel, selection_with_operator_override,
    };

    const ROOT: &str = "pkg:generic/waybill-fixture-root@1";
    const BIN: &str = "pkg:generic/waybill-fixture-bin@1";
    const LIB: &str = "pkg:generic/waybill-fixture-bundled@2";
    const LOOSE: &str = "pkg:generic/waybill-fixture-loose@3";
    const INNER: &str = "pkg:generic/waybill-fixture-inner@4";

    fn nested(purl: &str, parent: &str) -> ResolvedComponent {
        let mut c = mk_component(purl);
        c.parent_purl = Some(parent.to_string());
        c
    }

    /// The gate closed: these cases model a scan with a project, where a
    /// loose top-level component is not attached (spec 1972).
    fn grade(components: &[ResolvedComponent], rels: &[Relationship]) -> GraphCompletenessResult {
        compute_graph_completeness(components, rels, &selection_with_operator_override(), ROOT, &[], &[], false)
    }

    /// FR-003: a component nested in a reachable container is reachable.
    #[test]
    fn a_child_of_a_reachable_container_is_reachable() {
        let comps = vec![mk_component(BIN), nested(LIB, BIN)];
        let r = grade(&comps, &[mk_rel(ROOT, BIN)]);
        assert!(r.reachable_set.contains(&node_key(&nested(LIB, BIN))), "{:?}", r.reachable_set);
        assert_eq!(r.orphan_count, 0, "{:?}", r.reason_codes);
    }

    /// Containment chains: a component nested two deep is reached through both.
    #[test]
    fn containment_is_transitive() {
        let comps = vec![mk_component(BIN), nested(LIB, BIN), nested(INNER, LIB)];
        let r = grade(&comps, &[mk_rel(ROOT, BIN)]);
        assert!(r.reachable_set.contains(&node_key(&nested(INNER, LIB))));
    }

    /// A child of an unreachable container stays unreachable.
    #[test]
    fn a_child_of_an_unreachable_container_is_not_reachable() {
        let comps = vec![mk_component(BIN), mk_component(LOOSE), nested(LIB, LOOSE)];
        let r = grade(&comps, &[mk_rel(ROOT, BIN)]);
        assert!(!r.reachable_set.contains(LOOSE));
        assert!(!r.reachable_set.contains(&node_key(&nested(LIB, LOOSE))));
        assert_eq!(r.orphan_count, 2);
    }

    /// Containment runs container to child only: a reachable child does not
    /// make its container reachable.
    #[test]
    fn a_reachable_child_does_not_reach_its_container() {
        let comps = vec![mk_component(LOOSE), nested(LIB, LOOSE)];
        let r = grade(&comps, &[mk_rel(ROOT, LIB)]);
        assert!(r.reachable_set.contains(&node_key(&nested(LIB, LOOSE))), "a nested-only PURL resolves a dependency edge");
        assert!(!r.reachable_set.contains(LOOSE));
    }

    /// ROCm SDK's `gotcha`: one PURL nested in a reachable binary and also
    /// reported at the top level, where nothing depends on it. The nested copy
    /// is reachable; the top-level copy is not.
    #[test]
    fn a_top_level_copy_of_a_nested_purl_is_not_reached_through_containment() {
        let comps = vec![mk_component(BIN), nested(LIB, BIN), mk_component(LIB)];
        let r = grade(&comps, &[mk_rel(ROOT, BIN)]);
        assert!(r.reachable_set.contains(&node_key(&nested(LIB, BIN))));
        assert!(!r.reachable_set.contains(LIB), "{:?}", r.reachable_set);
        assert_eq!(r.orphan_count, 1);
    }

    /// A nested component's own dependencies are reached through it.
    #[test]
    fn a_nested_components_dependencies_are_reached() {
        let comps = vec![mk_component(BIN), nested(LIB, BIN), mk_component(LOOSE)];
        let r = grade(&comps, &[mk_rel(ROOT, BIN), mk_rel(LIB, LOOSE)]);
        assert!(r.reachable_set.contains(LOOSE), "{:?}", r.reachable_set);
        assert_eq!(r.orphan_count, 0);
    }

    /// Spec 1542 (#1600): reachability does not depend on component order.
    /// The trace's shape: one PURL nested in a reachable binary and in an
    /// unreachable one, plus a top-level copy whose declared container is not
    /// emitted. The nested copy under the reachable binary must not make its
    /// siblings reachable in any order.
    #[test]
    fn s1542_reachability_is_the_same_in_every_component_order() {
        const GONE: &str = "pkg:generic/waybill-fixture-merged-away@1";
        let base = [
            mk_component(BIN),
            mk_component(LOOSE),
            nested(LIB, BIN),
            nested(LIB, LOOSE),
            nested(LIB, GONE),
        ];
        let rels = vec![mk_rel(ROOT, BIN)];
        let mut answers: std::collections::BTreeSet<Vec<String>> = std::collections::BTreeSet::new();
        let mut order: Vec<usize> = (0..base.len()).collect();
        // Every permutation of five components (120 orders).
        fn permute(k: usize, order: &mut Vec<usize>, f: &mut dyn FnMut(&[usize])) {
            if k == order.len() {
                f(order);
                return;
            }
            for i in k..order.len() {
                order.swap(k, i);
                permute(k + 1, order, f);
                order.swap(k, i);
            }
        }
        permute(0, &mut order, &mut |o: &[usize]| {
            let comps: Vec<ResolvedComponent> = o.iter().map(|&i| base[i].clone()).collect();
            let mut reached: Vec<String> = grade(&comps, &rels).reachable_set.into_iter().collect();
            reached.sort();
            answers.insert(reached);
        });
        assert_eq!(answers.len(), 1, "reachability varies with component order: {answers:?}");
        let only = answers.into_iter().next().unwrap();
        assert!(only.contains(&node_key(&nested(LIB, BIN))));
        assert!(!only.contains(&node_key(&nested(LIB, LOOSE))), "an unreachable container's copy stays unreachable");
        assert!(!only.contains(&node_key(&nested(LIB, GONE))), "a copy whose container is gone stays unreachable");
    }
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod s1652_scope_drop_tests {
    //! Spec 1652: `apply_scope_drop` (FR-005, contracts/wire.md).
    use super::*;

    fn drop_of(n: usize) -> crate::generate::project_discovery::ProjectDiscoveryDrop {
        crate::generate::project_discovery::ProjectDiscoveryDrop {
            main_modules: (0..n).map(|i| format!("pkg:hackage/waybill-fixture-{i}@0.1.0")).collect(),
            ecosystems: vec!["hackage".to_string()],
        }
    }

    #[test]
    fn scope_drop_none_changes_nothing() {
        let r = apply_scope_drop(GraphCompletenessResult::trivially_complete(), None);
        assert_eq!(r.value, GraphCompletenessValue::Complete);
        assert!(r.reason_codes.is_empty());
    }

    /// #1676: a document emptied of its Haskell side read `complete`.
    #[test]
    fn scope_drop_on_an_empty_set_is_partial() {
        let r = apply_scope_drop(GraphCompletenessResult::trivially_complete(), Some(&drop_of(2)));
        assert_eq!(r.value, GraphCompletenessValue::Partial);
        assert_eq!(
            join_reason_codes(&r.reason_codes),
            "project-discovery-scope: 2 project(s) dropped from hackage"
        );
    }

    /// Spec 1981 (FR-014): unread declarations make a complete document
    /// `partial`, an empty one `unknown`; zero counts change nothing.
    #[test]
    fn spec1981_unread_declarations_lower_completeness() {
        let r = apply_unread_declarations(GraphCompletenessResult::trivially_complete(), &[("gradle", 2), ("maven", 0)]);
        assert_eq!(r.value, GraphCompletenessValue::Unknown, "empty set: unknown");
        assert_eq!(join_reason_codes(&r.reason_codes), "declarations-unread: 2 gradle");
        let mut nonempty = GraphCompletenessResult::trivially_complete();
        nonempty.total_count = 3;
        let r = apply_unread_declarations(nonempty.clone(), &[("maven", 1), ("gradle", 2), ("gradle", 1)]);
        assert_eq!(r.value, GraphCompletenessValue::Partial);
        assert_eq!(join_reason_codes(&r.reason_codes), "declarations-unread: 3 gradle, 1 maven");
        let r = apply_unread_declarations(nonempty.clone(), &[("gradle", 0)]);
        assert_eq!(r.value, nonempty.value, "zero counts change nothing");
        assert!(r.reason_codes.is_empty());
    }

    /// contracts/wire.md: an empty set already `unknown` because a manifest
    /// went unread stays `unknown`, listing both, `manifest-unread` first.
    #[test]
    fn scope_drop_with_an_unread_manifest_on_an_empty_set_stays_unknown() {
        let unread = GraphCompletenessResult::unknown(
            0,
            vec![ReasonCode::ManifestUnread { ecosystem: "haskell".into(), count: 1 }],
        );
        let r = apply_scope_drop(unread, Some(&drop_of(1)));
        assert_eq!(r.value, GraphCompletenessValue::Unknown);
        assert!(matches!(r.reason_codes[0], ReasonCode::ManifestUnread { .. }));
        assert!(matches!(r.reason_codes[1], ReasonCode::ProjectDiscoveryScope { .. }));
    }

    #[test]
    fn scope_drop_on_a_complete_non_empty_graph_is_partial() {
        let mut complete = GraphCompletenessResult::trivially_complete();
        complete.total_count = 3;
        complete.reachable_count = 3;
        let r = apply_scope_drop(complete, Some(&drop_of(1)));
        assert_eq!(r.value, GraphCompletenessValue::Partial);
        assert_eq!(r.reason_codes.len(), 1);
    }

}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod s1653_boot_library_edges_tests {
    //! Spec 1653: `classify_boot_library_edges_incomplete` (FR-005).
    use super::*;

    fn boot_with(c245: &str) -> ResolvedComponent {
        let mut c = crate::generate::graph_completeness::test_support::mk_component("pkg:hackage/base@4.20.2.0");
        c.extra_annotations.insert(
            waybill_scan::resolve::boot_library_edges::ANN_BOOT_LIBRARY_DEPENDENCIES.to_string(),
            serde_json::Value::String(c245.to_string()),
        );
        c
    }

    #[test]
    fn boot_library_edges_incomplete_counts_absent_and_unknown() {
        let cs = vec![
            boot_with(r#"{"absent":["rts"],"source":"ghc-boot-dependencies/2026-11-24"}"#),
            boot_with(r#"{"absent":["ghc-internal"],"source":"ghc-boot-dependencies/2026-11-24"}"#),
            boot_with(r#"{"reason":"release-not-in-table"}"#),
            boot_with(r#"{"source":"ghc-boot-dependencies/2026-11-24"}"#),
        ];
        assert_eq!(
            classify_boot_library_edges_incomplete(&cs),
            Some(ReasonCode::BootLibraryEdgesIncomplete { incomplete: 2, unknown: 1 })
        );
    }

    #[test]
    fn boot_library_edges_complete_fires_nothing() {
        let cs = vec![boot_with(r#"{"source":"ghc-boot-dependencies/2026-11-24"}"#)];
        assert_eq!(classify_boot_library_edges_incomplete(&cs), None);
        assert_eq!(classify_boot_library_edges_incomplete(&[]), None);
    }
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod s1656_closure_read_tests {
    //! Spec 1656 (#1720): the closure-read reason codes and the shared
    //! predicate (FR-001 to FR-003).
    use super::*;
    use waybill_scan::scan_fs::package_db::nix::closure::derivation::ReadOutcome;

    fn decl(declarations: usize, derivations: usize, carrier: usize) -> DeclarationGap {
        DeclarationGap { declarations, derivations, carrier_disagreements: carrier }
    }

    fn contents(unread: usize, members: usize) -> ContentsUnread {
        ContentsUnread { unread, members }
    }

    #[test]
    fn the_wire_text_is_counts_only() {
        let d = |a, b, c| {
            ReasonCode::ClosureDeclarationsUnconsulted { declarations: a, derivations: b, carrier_disagreements: c }
                .to_reason_string()
        };
        assert_eq!(d(211, 16, 0), "closure-declarations-unconsulted: 211 declaration(s) in 16 derivation(s)");
        assert_eq!(
            d(211, 16, 2),
            "closure-declarations-unconsulted: 211 declaration(s) in 16 derivation(s), 2 carrier disagreement(s)"
        );
        // Spec edge case: a gap made only of carrier disagreements.
        assert_eq!(
            d(0, 0, 2),
            "closure-declarations-unconsulted: 0 declaration(s) in 0 derivation(s), 2 carrier disagreement(s)"
        );
        assert_eq!(
            ReasonCode::ClosureContentsUnread { unread: 1284, members: 2045 }.to_reason_string(),
            "closure-contents-unread: 1284 of 2045 member(s)"
        );
    }

    #[test]
    fn neither_gap_changes_nothing() {
        for gaps in [None, Some(ClosureReadGaps::default())] {
            let r = apply_closure_read(GraphCompletenessResult::trivially_complete(), gaps.as_ref());
            assert_eq!(r.value, GraphCompletenessValue::Complete);
            assert!(r.reason_codes.is_empty());
        }
    }

    #[test]
    fn each_gap_alone_names_only_itself() {
        let g = ClosureReadGaps { declarations: Some(decl(1, 1, 0)), contents: None };
        let r = apply_closure_read(GraphCompletenessResult::trivially_complete(), Some(&g));
        assert_eq!(r.value, GraphCompletenessValue::Partial);
        assert_eq!(
            join_reason_codes(&r.reason_codes),
            "closure-declarations-unconsulted: 1 declaration(s) in 1 derivation(s)"
        );

        let g = ClosureReadGaps { declarations: None, contents: Some(contents(4, 4)) };
        let r = apply_closure_read(GraphCompletenessResult::trivially_complete(), Some(&g));
        assert_eq!(r.value, GraphCompletenessValue::Partial);
        assert_eq!(join_reason_codes(&r.reason_codes), "closure-contents-unread: 4 of 4 member(s)");
    }

    /// Declarations before contents, both after every other code, including
    /// a `project-discovery-scope` the scope drop appended.
    #[test]
    fn both_gaps_follow_every_other_code() {
        let drop = crate::generate::project_discovery::ProjectDiscoveryDrop {
            main_modules: vec!["pkg:hackage/waybill-fixture-a@0.1.0".to_string()],
            ecosystems: vec!["hackage".to_string()],
        };
        let base = apply_scope_drop(GraphCompletenessResult::trivially_complete(), Some(&drop));
        let g = ClosureReadGaps { declarations: Some(decl(211, 16, 0)), contents: Some(contents(1284, 2045)) };
        let r = apply_closure_read(base, Some(&g));
        assert_eq!(r.value, GraphCompletenessValue::Partial);
        assert!(matches!(r.reason_codes[0], ReasonCode::ProjectDiscoveryScope { .. }));
        assert!(matches!(r.reason_codes[1], ReasonCode::ClosureDeclarationsUnconsulted { .. }));
        assert!(matches!(r.reason_codes[2], ReasonCode::ClosureContentsUnread { .. }));
        assert_eq!(r.reason_codes.len(), 3);
    }

    /// The scope drop's rule: an empty set already `unknown` stays `unknown`.
    #[test]
    fn an_empty_unknown_set_stays_unknown() {
        let unread = GraphCompletenessResult::unknown(
            0,
            vec![ReasonCode::ManifestUnread { ecosystem: "haskell".into(), count: 1 }],
        );
        let g = ClosureReadGaps { declarations: None, contents: Some(contents(1, 1)) };
        let r = apply_closure_read(unread, Some(&g));
        assert_eq!(r.value, GraphCompletenessValue::Unknown);
        assert!(matches!(r.reason_codes[1], ReasonCode::ClosureContentsUnread { .. }));
    }

    /// FR-003: for every combination, the predicate the native claims use is
    /// true exactly when a code is appended.
    #[test]
    fn the_predicate_and_the_codes_agree() {
        let gap = ReadOutcome {
            fields_unconsulted: ["defaultNativeBuildInputs".to_string()].into_iter().collect(),
            declarations_unconsulted: 211,
            derivations_affected: 16,
            ..Default::default()
        };
        let none = ReadOutcome::default();
        for (read, c) in [
            (None, None),
            (Some(&none), None),
            (Some(&gap), None),
            (None, Some(contents(4, 4))),
            (Some(&gap), Some(contents(4, 4))),
        ] {
            let g = closure_read_gaps(read, c);
            let r = apply_closure_read(GraphCompletenessResult::trivially_complete(), Some(&g));
            assert_eq!(g.any(), !r.reason_codes.is_empty(), "{read:?} {c:?}");
        }
        let g = closure_read_gaps(Some(&gap), None);
        assert_eq!(g.declarations, Some(decl(211, 16, 0)));
    }

    /// Spec 1677 — `inventory` is the subset named through a design-tier
    /// component; an analyzed-only naming, or a design component with a
    /// resolved twin, is not in it.
    #[test]
    fn s1677_transitive_edges_unresolvable_inventory_is_the_design_cause() {
        use crate::generate::graph_completeness::test_support::mk_component;
        let tiered = |purl: &str, tier: &str| {
            let mut c = mk_component(purl);
            c.sbom_tier = Some(tier.parse().unwrap());
            c
        };
        let classify = |cs: &[ResolvedComponent]| match classify_transitive_edges_unresolvable(cs) {
            Some(ReasonCode::TransitiveEdgesUnresolvable { ecosystems, inventory, .. }) => (ecosystems, inventory),
            other => panic!("expected TransitiveEdgesUnresolvable, got {other:?}"),
        };
        let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();

        // Design only.
        assert_eq!(classify(&[tiered("pkg:pypi/a", "design")]), (s(&["pypi"]), s(&["pypi"])));
        // Analyzed only: named, not inventory.
        assert_eq!(classify(&[tiered("pkg:golang/a@v1.0.0", "analyzed")]), (s(&["golang"]), s(&[])));
        // Mixed, one ecosystem each.
        assert_eq!(
            classify(&[tiered("pkg:generic/b@1", "analyzed"), tiered("pkg:npm/a", "design")]),
            (s(&["generic", "npm"]), s(&["npm"])),
        );
        // A design component with a resolved twin names nothing; the analyzed one still does.
        assert_eq!(
            classify(&[
                tiered("pkg:npm/a", "design"),
                tiered("pkg:npm/a@1.0.0", "source"),
                tiered("pkg:npm/b@2.0.0", "analyzed"),
            ]),
            (s(&["npm"]), s(&[])),
        );
    }

    /// Spec 1986 (research R4): a component whose own dependency list was not
    /// read names its ecosystem, with the reason string unchanged; an
    /// ecosystem named only that way is `unread_only`; a `declarations` mark
    /// names nothing (`declarations-unread` explains it).
    #[test]
    fn spec1986_an_unread_list_names_its_ecosystem_alone() {
        use crate::generate::graph_completeness::test_support::mk_component;
        use waybill_scan::scan_fs::package_db::DependenciesUnread;
        let tiered = |purl: &str, tier: &str, mark: Option<DependenciesUnread>| {
            let mut c = mk_component(purl);
            c.sbom_tier = Some(tier.parse().unwrap());
            if let Some(m) = mark {
                m.mark(&mut c.extra_annotations);
            }
            c
        };
        let unread = tiered("pkg:maven/x/dep@1", "source", Some(DependenciesUnread::List));
        let Some(code) = classify_transitive_edges_unresolvable(std::slice::from_ref(&unread)) else { panic!("not named") };
        assert_eq!(code.to_reason_string(), "transitive-edges-unresolvable: maven");
        let ReasonCode::TransitiveEdgesUnresolvable { unread_only, inventory, .. } = &code else { panic!("{code:?}") };
        assert_eq!(unread_only, &vec!["maven".to_string()]);
        assert!(inventory.is_empty());
        // A design-tier cause in the same ecosystem degrades it as a whole.
        let both = [unread.clone(), tiered("pkg:maven/x/other", "design", None)];
        let Some(ReasonCode::TransitiveEdgesUnresolvable { unread_only, .. }) = classify_transitive_edges_unresolvable(&both) else {
            panic!("not named")
        };
        assert!(unread_only.is_empty());
        // The control: the same component, read, names nothing.
        assert!(classify_transitive_edges_unresolvable(&[tiered("pkg:maven/x/dep@1", "source", None)]).is_none());
        // A project whose declarations went unread is not this reason's.
        let project = tiered("pkg:cargo/app@1", "source", Some(DependenciesUnread::Declarations));
        assert!(classify_transitive_edges_unresolvable(&[project]).is_none());
    }
}
