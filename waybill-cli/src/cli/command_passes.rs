//! Spec 1719 (#1483 item 5, part 3a): the scan command's passes after the
//! closure join, as declared passes at `Place::Command`.
//!
//! The list starts at `FixedPoint::ClosureJoin`: every pass runs after the
//! closure's components and edges are in the lists. `FixedPoint::ResolvedPhase`
//! stands where the file tier runs. Each wrapper calls the step `execute`
//! called by name at the base commit (`d94b93ab`), unchanged, with its log
//! lines' text, payload, condition and target. Summaries of the final
//! state are computed by `execute` after the list (research R8).
//!
//! Three passes can end the scan, through a fatal `PassError` (clarification
//! 1): `root-contents-verdict`, `root-cpes` and `resolved-phase`. None is
//! `may_fail`, and none declares a cataloger input (research R5).

use std::collections::{BTreeSet, HashSet};
use std::path::PathBuf;

use waybill_common::resolution::{LifecycleScope, Relationship, ResolvedComponent};

use super::scan_cmd::{
    apply_cpe_map, apply_exclude_scope_filter, apply_root_cpes, apply_tier_filter, closure_root_contents_verdict,
    fill_missing_cpes, record_closure_cpe_sources, ClosureContentsSummary, TierMode,
};
use crate::generate::root_selector::{RootSelectionResult, ScanTargetKind};
use crate::generate::RootComponentOverride;
use crate::scan_fs;
use crate::scan_fs::catalog::failures::CatalogFailure;
use crate::scan_fs::catalog::passes::{
    Anchor, FixedPoint, Pass, PassError, PassId, PassState, Place, Resource, Step,
};
use crate::scan_fs::catalog::selection::FlagState;
use crate::scan_fs::catalog::CatalogerId;
use crate::scan_fs::package_db::exclude_path::ExclusionSet;
use crate::scan_fs::package_db::nix::closure::ClassifiedClosure;
use crate::scan_fs::package_db::nix::eval::reason::DegradationReason;

/// The root flags the passes read. `ScanArgs` is not `Clone`, so the state
/// holds these six instead (T001, correction 1).
#[derive(Clone, Debug, Default)]
pub(crate) struct RootConfig {
    pub(crate) root_name: Option<String>,
    pub(crate) root_version: Option<String>,
    pub(crate) root_purl_type: Option<String>,
    pub(crate) no_root_purl: bool,
    pub(crate) root_purl: Option<String>,
    pub(crate) root_cpe: Vec<String>,
    /// Spec 1977: `--repo` and `--git-ref`, which name a repository subject.
    pub(crate) repo: Option<String>,
    pub(crate) git_ref: Option<String>,
}

/// The closure flags the passes read.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct ClosureConfig {
    pub(crate) nix_closure: bool,
    pub(crate) require_root_contents: bool,
    pub(crate) no_nixpkgs_security: bool,
}

/// The scan command's state after the closure join. `execute` moves its
/// values in, runs the list, and takes them back (data-model).
pub(crate) struct CommandState {
    /// Spec 1957: where `--dump-catalogers` collects documents; the resolved
    /// phase adds the file tier's. Not a pass resource: nothing reads it.
    pub(crate) dump: Option<std::sync::Arc<crate::scan_fs::catalog::document::DumpSink>>,
    // Filled before the list (START).
    /// Spec 1967: the scan's identity catalog, whose CPE data the CPE passes read.
    pub(crate) identity: &'static crate::scan_fs::binary::identity::IdentityCatalog,
    pub(crate) components: Vec<ResolvedComponent>,
    pub(crate) relationships: Vec<Relationship>,
    /// Spec 1722: the scan's document facts, carried through to the
    /// emitters; `pass:orphan-reasons` reads the reader root anchors there.
    pub(crate) document_facts: crate::scan_fs::catalog::facts::DocumentFacts,
    pub(crate) nix_closure: Option<Result<ClassifiedClosure, DegradationReason>>,
    pub(crate) closure_contents: Option<ClosureContentsSummary>,
    pub(crate) closure_compilers:
        Option<scan_fs::package_db::nix::haskell_packages::closure_compilers::ClosureCompilers>,
    pub(crate) closure_package_set_available: bool,
    pub(crate) closure_ifd: Option<scan_fs::package_db::nix::eval::result::IfdPolicyVerified>,
    pub(crate) closure: ClosureConfig,
    pub(crate) boot_libraries: HashSet<String>,
    pub(crate) cpe_map: Option<crate::generate::cpe_table::CpeTable>,
    pub(crate) root_config: RootConfig,
    pub(crate) target_name: String,
    pub(crate) scan_target_kind: ScanTargetKind,
    pub(crate) root_path: PathBuf,
    pub(crate) anchor_seed_candidates: Vec<String>,
    pub(crate) submodule_anchors: BTreeSet<String>,
    pub(crate) exclude_set: ExclusionSet,
    pub(crate) file_tier_options: scan_fs::file_tier::FileTierOptions,
    pub(crate) deselected: BTreeSet<CatalogerId>,
    pub(crate) flags: FlagState,
    pub(crate) binary_test_inputs_skipped: Vec<PathBuf>,
    /// Spec 1992 (#1875): see `ScanResult::project_manifests`.
    pub(crate) project_manifests: Vec<PathBuf>,
    pub(crate) failures: Vec<CatalogFailure>,
    pub(crate) test_scope_inputs: scan_fs::test_scope::Inputs,
    /// Spec 2021: who owns which files.
    pub(crate) ownership: scan_fs::catalog::Ownership,
    pub(crate) tier: TierMode,
    pub(crate) exclude_scope: Vec<LifecycleScope>,
    // Written by the passes.
    pub(crate) subject_cpes: Vec<waybill_common::types::cpe::Cpe>,
    pub(crate) selection: Option<RootSelectionResult>,
    pub(crate) seeds: HashSet<String>,
    pub(crate) ecosystems_with_root: HashSet<String>,
    pub(crate) added_seeds: HashSet<String>,
    pub(crate) anchor_seeds: HashSet<String>,
    pub(crate) propagation: Option<crate::resolve::scope_propagation::PropagationSummary>,
    pub(crate) role_scope: Option<crate::resolve::closure_role_scope::RoleScopeSummary>,
    pub(crate) closure_scope_method: Option<scan_fs::package_db::nix::closure::runtime::ScopeMethodRecord>,
    pub(crate) security: Option<scan_fs::package_db::nix::declarations::NixpkgsSecuritySummary>,
    pub(crate) file_inventory_stats: Option<scan_fs::file_tier::walker::WalkerStats>,
    /// Spec 2003 (#1880): what the file tier skipped inside opened archives,
    /// added to the scan's own counters.
    pub(crate) archive_file_inventory: scan_fs::file_tier::walker::WalkerStats,
    pub(crate) test_scope_coverage: Option<String>,
    pub(crate) root_override: Option<RootComponentOverride>,
    /// Spec 2019: `--profile`, which `pass:bsi-owned-files` reads.
    pub(crate) profile: Option<crate::generate::bsi::Profile>,
}

use Resource::{
    AddedSeeds, AnchorSeedCandidates, AnchorSeeds, BinaryTestInputsSkipped, BootLibraries, DocumentFacts as DocumentFactsRes,
    ClosureCompilers as ClosureCompilersRes, ClosureConfig as ClosureConfigRes, ClosureContents, ClosureIfd,
    ClosurePackageSetAvailable, ClosureScopeMethod, Components, CpeMap, EcosystemsWithRoot, ExcludeScope,
    Failures, FileInventoryStats, NixClosure, PropagationSummary, Relationships, ResolvedContext,
    RoleScopeSummary, Root, RootConfig as RootConfigRes, RootOverride, ScanTarget, Seeds, SecuritySummary,
    Ownership, Selection, SubjectCpes, SubmoduleAnchors, TestScopeCoverage, TestScopeInputs, TierConfig,
};

impl PassState for CommandState {
    const PLACE: Place = Place::Command;
    const START: &'static [Resource] = &[
        Components,
        Relationships,
        DocumentFactsRes,
        Resource::IdentityCatalog,
        NixClosure,
        ClosureContents,
        ClosureCompilersRes,
        ClosurePackageSetAvailable,
        ClosureIfd,
        ClosureConfigRes,
        BootLibraries,
        CpeMap,
        RootConfigRes,
        ScanTarget,
        Root,
        AnchorSeedCandidates,
        SubmoduleAnchors,
        ResolvedContext,
        BinaryTestInputsSkipped,
        Failures,
        TestScopeInputs,
        Ownership,
        TierConfig,
        ExcludeScope,
    ];
    /// No pass is `may_fail` (research R6).
    type Saved = ();
    fn save(&self, _writes: &[Resource]) -> Self::Saved {}
    fn restore(&mut self, _saved: Self::Saved) {}
}

struct Simple {
    id: &'static str,
    reads: &'static [Resource],
    writes: &'static [Resource],
    after: &'static [Anchor],
    before: &'static [FixedPoint],
    run: fn(&mut CommandState) -> Result<(), PassError>,
}

impl Pass<CommandState> for Simple {
    fn id(&self) -> PassId {
        PassId::new(self.id)
    }
    fn reads(&self) -> &'static [Resource] {
        self.reads
    }
    fn writes(&self) -> &'static [Resource] {
        self.writes
    }
    fn after(&self) -> &'static [Anchor] {
        self.after
    }
    fn before(&self) -> &'static [FixedPoint] {
        self.before
    }
    fn run(&self, state: &mut CommandState) -> Result<(), PassError> {
        (self.run)(state)
    }
}

/// The two spellings of the scan root, as the scope passes have always
/// built them.
fn roots(root_path: &PathBuf) -> Vec<PathBuf> {
    let canonical = std::fs::canonicalize(root_path).unwrap_or_else(|_| root_path.clone());
    if &canonical == root_path { vec![canonical] } else { vec![canonical, root_path.clone()] }
}

// ---------------------------------------------------------------------
// Before the resolved phase
// ---------------------------------------------------------------------

/// Milestone 1378 (#1396), FR-015a/b: an unread closure root, under
/// `--nix-closure-require-root-contents`, ends the scan here, before any
/// document exists. First after the closure join, so the strict path leaves
/// nothing behind.
static ROOT_CONTENTS_VERDICT: Simple = Simple {
    id: "pass:root-contents-verdict",
    reads: &[NixClosure, ClosureContents, ClosureConfigRes],
    writes: &[],
    after: &[Anchor::Point(FixedPoint::ClosureJoin)],
    before: &[],
    run: |s| {
        closure_root_contents_verdict(
            s.closure.nix_closure,
            s.closure.require_root_contents,
            s.nix_closure.as_ref().map(|r| r.as_ref().map(|_| ()).map_err(|e| e.wire().to_string())),
            s.closure_contents.as_ref(),
        )
        .map_err(PassError::fatal)
    },
};

/// Milestone 1367 (#1371): every component's synthesizable CPE candidates.
/// After the closure's identity pass, which is before the closure join.
static FILL_MISSING_CPES: Simple = Simple {
    id: "pass:fill-missing-cpes",
    reads: &[Components, Resource::IdentityCatalog],
    writes: &[Components],
    after: &[],
    before: &[],
    run: |s| {
        fill_missing_cpes(&mut s.components, s.identity);
        Ok(())
    },
};

/// Spec 1491 (FR-005): the operator's CPE map, after every synthesized and
/// declared CPE, so it outranks them.
static CPE_MAP: Simple = Simple {
    id: "pass:cpe-map",
    reads: &[Components, CpeMap],
    writes: &[Components],
    after: &[],
    before: &[],
    run: |s| {
        if let Some(map) = &s.cpe_map {
            apply_cpe_map(&mut s.components, map);
        }
        Ok(())
    },
};

/// Spec 1491: `--root-cpe`, last of the CPE sources. Ends the scan when the
/// scan has no named subject to give it to.
static ROOT_CPES: Simple = Simple {
    id: "pass:root-cpes",
    reads: &[Components, RootConfigRes, ScanTarget, DocumentFactsRes],
    writes: &[Components, SubjectCpes],
    after: &[],
    before: &[],
    run: |s| {
        s.subject_cpes = apply_root_cpes(
            &s.root_config,
            &mut s.components,
            s.document_facts.get(&crate::scan_fs::package_db::maven::SCAN_TARGET_COORD_DOC),
            &s.target_name,
            s.scan_target_kind,
        )
        .map_err(|e| PassError::fatal(e.to_string()))?;
        Ok(())
    },
};

/// Milestone 1377 US3: where each closure component's CPE came from, once
/// both sources have run.
static CLOSURE_CPE_SOURCES: Simple = Simple {
    id: "pass:closure-cpe-sources",
    reads: &[Components, Resource::IdentityCatalog],
    writes: &[Components],
    after: &[],
    before: &[],
    run: |s| {
        record_closure_cpe_sources(&mut s.components, s.identity);
        Ok(())
    },
};

/// #1209: the root the propagation seeds from, by the emitters' own seed
/// derivation.
static SCOPE_SEEDS: Simple = Simple {
    id: "pass:scope-seeds",
    reads: &[Components, RootConfigRes, ScanTarget, DocumentFactsRes],
    writes: &[Selection, Seeds, EcosystemsWithRoot],
    after: &[],
    before: &[],
    run: |s| {
        let root_override_for_seeds = RootComponentOverride {
            name: s.root_config.root_name.clone(),
            version: s.root_config.root_version.clone(),
            purl_type: s.root_config.root_purl_type.clone(),
            omit_purl: s.root_config.no_root_purl,
            full_purl: s.root_config.root_purl.clone(),
            full_purl_name: None,
            full_purl_version: None,
            cpes: Vec::new(),
        };
        let selection = crate::generate::root_selector::select_root(
            &s.components,
            &root_override_for_seeds,
            s.document_facts.get(&crate::scan_fs::package_db::maven::SCAN_TARGET_COORD_DOC),
            &s.target_name,
            "0.0.0",
            s.scan_target_kind,
            crate::scan_fs::repository::subject_of(&s.document_facts),
        );
        let (seeds, per_ecosystem_root) =
            crate::generate::graph_completeness::bfs::component_root_seeds(&s.components, &selection);
        s.ecosystems_with_root = per_ecosystem_root.into_keys().collect();
        s.seeds = seeds;
        s.selection = Some(selection);
        Ok(())
    },
};

/// #1283 (invariant I9): a reader's own non-runtime scope on a package the
/// compiler supplies is withdrawn, before the propagation, so the withdrawn
/// mark seeds nothing.
static WITHDRAW_COMPILER_SUPPLIED_SCOPE: Simple = Simple {
    id: "pass:withdraw-compiler-supplied-scope",
    reads: &[Components, Relationships, BootLibraries],
    writes: &[Components, Relationships],
    after: &[],
    before: &[],
    run: |s| {
        crate::resolve::scope_propagation::withdraw_compiler_supplied_scope(
            &mut s.components,
            &mut s.relationships,
            &s.boot_libraries,
        );
        Ok(())
    },
};

/// Specs 1616 and 1642: every other runtime main module, and every runtime
/// root anchor, also protects what it reaches. Logs the owner census.
static PROPAGATION_SEEDS: Simple = Simple {
    id: "pass:propagation-seeds",
    reads: &[Components, Seeds, Selection, Root, AnchorSeedCandidates, SubmoduleAnchors],
    writes: &[AddedSeeds, AnchorSeeds],
    after: &[],
    before: &[],
    run: |s| {
        s.added_seeds =
            crate::resolve::scope_propagation::added_seeds(&s.components, &s.seeds, &roots(&s.root_path));
        s.anchor_seeds = crate::resolve::scope_propagation::anchor_seeds(
            &s.components,
            &s.anchor_seed_candidates,
            &roots(&s.root_path),
        );
        for a in &s.anchor_seeds {
            let kind = if s.submodule_anchors.contains(a) { "submodule" } else { "declared" };
            tracing::debug!(target: "waybill::owner_census", event = "anchor_seed", payload = %serde_json::json!({"purl": a, "kind": kind}));
        }
        // Spec 1642 census (research R6): the non-runtime main modules.
        let root_purl = match s.selection.as_ref().map(|sel| &sel.subject) {
            Some(crate::generate::root_selector::ResolvedRootSubject::MainModule(i)) => {
                s.components.get(*i).map(|c| c.purl.as_str().to_string())
            }
            _ => None,
        };
        for c in s.components.iter().filter(|c| {
            c.extra_annotations.get("waybill:component-role").and_then(|v| v.as_str()) == Some("main-module")
                && c.lifecycle_scope.is_some_and(|s| s.is_non_runtime())
        }) {
            tracing::debug!(
                target: "waybill::owner_census",
                event = "dev_only_main_module",
                payload = %serde_json::json!({
                    "purl": c.purl.as_str(),
                    "derivation": c.extra_annotations.get("waybill:optional-derivation"),
                    "first_path": c.evidence.source_file_paths.first(),
                    "is_root": root_purl.as_deref() == Some(c.purl.as_str()),
                    "added_seed": s.added_seeds.contains(c.purl.as_str()),
                }),
            );
        }
        Ok(())
    },
};

// Moved verbatim from `execute` (spec 1719, FR-010):
// #1209 — propagate non-runtime lifecycle scope transitively.
//
// Three constraints pin this to exactly here (research R1):
//
//   1. The component set must be final. This is the constraint the
//      first placement got wrong, and the correction is why the
//      call sits here rather than beside the m191 reconciler.
//      "Final" was checked against `deduplicate()` and both
//      reconciler passes — all of which precede that earlier
//      site — and NOT against the component *producers*
//      downstream of it. The nixpkgs-haskell runtime-closure
//      resolver and the m1035 nix-closure tier both add
//      components and edges after the reconcilers; on
//      `haskell-language-server` they add 232 components and
//      2,126 edges, including every one of that target's 26
//      invariant-I3 violators. A pass placed before them saw a
//      set that was final only for the ecosystems with no
//      post-reconciler producer, which is why `python-flask`
//      worked and all three hackage targets silently did not.
//      Measured: relocating here took them 26→0, 13→0 and 9→0
//      with `python-flask`, `npm-express` and `rust-ripgrep`
//      unchanged. Anything added after this point — currently
//      only the file-tier walker — is outside the pass's view,
//      deliberately: a file-tier component is not a dependency
//      and has no scope to inherit.
//   2. It must run once, before all three format builders, or the
//      formats could disagree. One pass upstream is what makes the
//      cross-format requirements hold by construction rather than
//      by three parallel implementations.
//   3. It must see no anchoring edge, which the assertion below
//      enforces; see the paragraph after this list.
//
// `--exclude-scope` was ABOVE this call when the pass first
// landed, and has been moved BELOW it (see its own call site, and
// `measurements/t043-exclude-scope-ordering.md` for the before and
// after). While it was above, an operator excluding a scope got
// the declared members dropped and their exclusive transitives
// kept — and kept *unscoped*, because the filter had removed the
// seeds this pass propagates from. Measured on `go-opentelemetry`,
// `--exclude-scope test`: 33 survivors before, 0 after.
//
// That gap was reasoned from code position for two reviews before
// anyone measured it, and the measurement corrected the reasoning
// as well as confirming it: on `haskell-language-server` the old
// order already dropped all 37 development-scoped components, not
// because the filter was placed correctly but because removing the
// 11 declared dev members starved the nixpkgs-haskell closure
// resolver below it, so the 26 transitives were never produced.
// Same flag, same release, opposite behaviour per ecosystem.
//
// It also has to run before the builders for correctness, not just
// tidiness: every anchoring pass (m868 resolve-ownership, m860
// retained-main-module, m158 peer linkage, and the CDX
// "primary depends on every component nothing else depends on"
// fallback) synthesizes edges FROM the subject inside the
// builders. An anchoring edge here would make the orphaned
// non-runtime closure look runtime-reachable and silently exempt
// it from propagation — the population this pass exists to mark.
// The pass asserts it sees none of them.
/// #1209: non-runtime lifecycle scope, propagated transitively. The
/// component set must be final, and the file tier is deliberately outside
/// its view: a file-tier component is not a dependency and has no scope to
/// inherit. Hence `before: ResolvedPhase`, which the data flow implies too.
static PROPAGATE_SCOPE: Simple = Simple {
    id: "pass:propagate-scope",
    reads: &[Components, Relationships, Seeds, AddedSeeds, AnchorSeeds, EcosystemsWithRoot, BootLibraries],
    writes: &[Components, PropagationSummary],
    after: &[],
    before: &[FixedPoint::ResolvedPhase],
    run: |s| {
        s.propagation = Some(crate::resolve::scope_propagation::propagate_non_runtime_scope_seeded(
            &mut s.components,
            &s.relationships,
            &s.seeds,
            &s.added_seeds,
            &s.anchor_seeds,
            &s.ecosystems_with_root,
            &s.boot_libraries,
        ));
        Ok(())
    },
};

/// Re-types edges into anything the propagation just marked; a no-op on
/// what the reader-side call already typed.
static EDGE_SCOPE_TYPES: Simple = Simple {
    id: "pass:edge-scope-types",
    reads: &[Components, Relationships],
    writes: &[Relationships],
    after: &[],
    before: &[],
    run: |s| {
        crate::scan_fs::apply_lifecycle_scope_to_edges(&s.components, &mut s.relationships);
        Ok(())
    },
};

// Moved verbatim from `execute` (spec 1719, FR-010):
// Milestone 1277 (#1342) — the non-runtime classification the nix
// closure role establishes.
//
// Placed beside the propagation because both inputs are already here
// and nothing else needs plumbing: `boot_libraries` is the set
// milestone 1276 threads out of the nixpkgs-haskell pass, and the
// C182 role is on each component's `extra_annotations` by now.
//
// Runs for every scan, like the propagation does, and is a no-op when
// no component carries a closure role — which is every scan without
// `--nix-closure` and every scan whose closure tier degraded
// (FR-007, FR-008).
//
// Order against the propagation does not matter: the two write
// disjoint fields, `lifecycle_scope` and `artifact_presence`, and
// neither ever asserts runtime presence. Every combination of the
// two is enumerated in `contracts/role-scope.md`; none requires a
// precedence rule. Should a future mechanism assert `required`, that
// stops being true.
//
// Milestone 1423 (#1423, T017) — the evidence the pass decides from:
// the evaluated output's runtime closure plus what is statically
// linked into it, read against the document as it stands now (after
// the identity, contents and edge passes), so the declared edges and
// the host → module edges are final. With no runtime closure the
// reachability walk from the evaluated package decides (US2); with no
// single evaluated package the role rule decides, exactly as before.
// C216 records which, and why.
/// Milestones 1277 and 1423: the artifact presence the closure role and the
/// runtime evidence establish. Order against the propagation is free (they
/// write disjoint fields); it stays where it was.
static ROLE_SCOPE: Simple = Simple {
    id: "pass:role-scope",
    reads: &[Components, Relationships, NixClosure, ClosurePackageSetAvailable, BootLibraries],
    writes: &[Components, RoleScopeSummary, ClosureScopeMethod],
    after: &[],
    before: &[],
    run: |s| {
        let (runtime_evidence, scope_method) = match &s.nix_closure {
            Some(Ok(classified)) => scan_fs::package_db::nix::closure::runtime::evidence(
                classified,
                &s.components,
                &s.relationships,
                s.closure_package_set_available,
            ),
            _ => (scan_fs::package_db::nix::closure::runtime::RuntimeEvidence::None, None),
        };
        s.closure_scope_method = scope_method;
        s.role_scope = Some(crate::resolve::closure_role_scope::assign_role_scope(
            &mut s.components,
            &s.boot_libraries,
            &runtime_evidence,
            &s.relationships,
        ));
        Ok(())
    },
};

/// #1465: runtime evidence wins over a reader's non-runtime scope. After
/// the role pass, whose verdict it reads; before `--exclude-scope`.
static WITHDRAW_RUNTIME_CONTRADICTED_SCOPE: Simple = Simple {
    id: "pass:withdraw-runtime-contradicted-scope",
    reads: &[Components, Relationships],
    writes: &[Components, Relationships],
    after: &[],
    before: &[],
    run: |s| {
        crate::resolve::closure_role_scope::withdraw_scope_runtime_evidence_contradicts(
            &mut s.components,
            &mut s.relationships,
        );
        Ok(())
    },
};

/// Spec 1650 (#1681): a component the closure resolved is not `design`.
/// Before the second `--tier`, which then sees the final tiers (#1360).
static RETIER: Simple = Simple {
    id: "pass:retier",
    reads: &[Components],
    writes: &[Components],
    after: &[],
    before: &[],
    run: |s| {
        let retier = crate::resolve::closure_resolved_tier::retier(&mut s.components);
        if retier.evaluated_package + retier.compiler_supplied > 0 {
            tracing::info!(
                target: "waybill::cli::scan_cmd",
                evaluated_package = retier.evaluated_package,
                compiler_supplied = retier.compiler_supplied,
                "closure: re-tiered closure-resolved components from design to build (#1681)",
            );
        }
        Ok(())
    },
};

/// Spec 1653 (#1688): edges between one compiler's boot libraries. After
/// the scope passes, so no scope moves; before orphan classification.
/// Only when the closure tier ran (FR-007).
static BOOT_LIBRARY_EDGES: Simple = Simple {
    id: "pass:boot-library-edges",
    reads: &[Components, Relationships, NixClosure, ClosureCompilersRes],
    writes: &[Components, Relationships],
    after: &[],
    before: &[],
    run: |s| {
        let boot_edges = if matches!(s.nix_closure, Some(Ok(_))) {
            crate::resolve::boot_library_edges::apply(
                &mut s.components,
                &mut s.relationships,
                s.closure_compilers.as_ref(),
            )
        } else {
            crate::resolve::boot_library_edges::BootEdgeSummary::default()
        };
        if boot_edges != crate::resolve::boot_library_edges::BootEdgeSummary::default() {
            tracing::info!(
                target: "waybill::cli::scan_cmd",
                edges = boot_edges.edges,
                complete = boot_edges.complete,
                incomplete = boot_edges.incomplete,
                unknown = boot_edges.unknown,
                added = boot_edges.added,
                whole_set = boot_edges.whole_set,
                bootstrap_set = boot_edges.bootstrap_set,
                "closure: GHC boot-library dependency edges drawn (#1688, #1696, #1709, #1759)",
            );
        }
        Ok(())
    },
};

/// Spec 1671 (#1708): the bootstrap compiler's boot libraries are not in
/// the artifact. Before the absent-edge typing, which then types the edges
/// into them. Closure only.
static BOOTSTRAP_BOOT_SCOPE: Simple = Simple {
    id: "pass:bootstrap-boot-scope",
    reads: &[Components, NixClosure, ClosureCompilersRes],
    writes: &[Components],
    after: &[],
    before: &[],
    run: |s| {
        if matches!(s.nix_closure, Some(Ok(_))) {
            let marked =
                crate::resolve::bootstrap_boot_scope::apply(&mut s.components, s.closure_compilers.as_ref());
            if marked > 0 {
                tracing::info!(
                    target: "waybill::cli::scan_cmd",
                    marked,
                    "closure: bootstrap compiler's boot libraries marked not in the artifact (#1708)"
                );
            }
        }
        Ok(())
    },
};

/// Spec 1654 (#1695, R4b): edges into members absent from the artifact
/// become build dependencies, now that presence is known.
static ABSENT_EDGE_TYPES: Simple = Simple {
    id: "pass:absent-edge-types",
    reads: &[Components, Relationships],
    writes: &[Relationships],
    after: &[],
    before: &[],
    run: |s| {
        crate::scan_fs::type_artifact_absent_edges(&s.components, &mut s.relationships);
        Ok(())
    },
};

/// Milestone 1050 (#1039, #1040): what nixpkgs declares about the packages
/// this build contains. Runs `nix`; degrades to a log line on its own,
/// independently of the closure query.
static NIXPKGS_DECLARATIONS: Simple = Simple {
    id: "pass:nixpkgs-declarations",
    reads: &[Components, NixClosure, ClosureIfd, ClosureConfigRes, Root],
    writes: &[Components, SecuritySummary],
    after: &[],
    before: &[],
    run: |s| {
        s.security = match (&s.nix_closure, &s.closure_ifd) {
            (Some(Ok(classified)), Some(ifd)) if !s.closure.no_nixpkgs_security => {
                use scan_fs::package_db::nix::declarations;
                let started = std::time::Instant::now();
                let by_name: std::collections::HashMap<String, String> =
                    s.components.iter().map(|c| (c.name.clone(), c.purl.as_str().to_string())).collect();
                let system = scan_fs::package_db::nix::eval::invoke::detect_host_system(
                    std::time::Duration::from_secs(60),
                );
                match system.and_then(|sys| {
                    declarations::run(
                        classified,
                        &s.root_path,
                        sys.as_str(),
                        std::time::Duration::from_secs(300),
                        ifd,
                        &|pname| by_name.get(pname).cloned(),
                    )
                }) {
                    Ok((mut summary, resolutions)) => {
                        let stamped = declarations::annotate_prose(&mut s.components, &resolutions);
                        summary.reconciliations_withheld =
                            declarations::withheld_pairs(&s.components, &summary.findings).len();
                        tracing::info!(
                            target: "waybill::cli::scan_cmd",
                            checked = summary.members_checked,
                            unchecked = summary.members_unchecked,
                            declarations = summary.declarations_total,
                            without_cve = summary.declarations_without_cve,
                            distinct_cves = summary.distinct_cves,
                            without_identifier = summary.declarations_without_identifier,
                            distinct_identifiers = summary.distinct_identifiers,
                            withheld = summary.reconciliations_withheld,
                            prose_components = stamped,
                            elapsed_ms = started.elapsed().as_millis(),
                            "nixpkgs-declarations: what the package set says"
                        );
                        Some(summary)
                    }
                    Err(reason) => {
                        tracing::info!(
                            target: "waybill::cli::scan_cmd",
                            reason = reason.wire(),
                            detail = %reason,
                            elapsed_ms = started.elapsed().as_millis(),
                            "nixpkgs-declarations: degrading; the closure is unaffected"
                        );
                        None
                    }
                }
            }
            _ => None,
        };
        Ok(())
    },
};

// ---------------------------------------------------------------------
// The resolved phase, and after it
// ---------------------------------------------------------------------

/// Spec 2019 (#1926): under `--profile bsi-tr-03183`, on an installed tree or
/// image, each executable file an installed package owns becomes a component
/// contained in the package (BSI TR-03183-2 §3.2.1, §8.1.4). Before the file
/// tier, whose dedupe then sees their hashes, so an owned file is never also
/// a file-tier orphan.
static BSI_OWNED_FILES: Simple = Simple {
    id: "pass:bsi-owned-files",
    reads: &[Components, Root, TestScopeInputs, Ownership],
    writes: &[Components],
    // Listed just before `pass:resolved-phase`; no anchor of its own (the
    // three anchors are research R7's, FR-010).
    after: &[],
    before: &[],
    run: |s| {
        use crate::scan_fs::test_scope::InstalledTree;
        if s.profile != Some(crate::generate::bsi::Profile::BsiTr03183) {
            return Ok(());
        }
        if !matches!(s.test_scope_inputs.installed_tree, InstalledTree::Image | InstalledTree::Recognised) {
            tracing::debug!(
                installed_tree = s.test_scope_inputs.installed_tree.as_str(),
                "BSI profile: not an installed tree or image; no package-owned file is a component"
            );
            return Ok(());
        }
        let out = scan_fs::package_db::owned_files::components(&s.root_path, &s.components, &s.ownership);
        let k = &out.skipped;
        tracing::info!(
            added = out.components.len(),
            not_executable = out.not_executable,
            not_in_tree = k.not_in_tree,
            not_regular = k.not_regular,
            too_large = k.too_large,
            unreadable = k.unreadable,
            outside_root = k.outside_root,
            already_a_component = k.already_a_component,
            adopted = k.adopted,
            another_path = k.another_path,
            "BSI profile: package-owned executable files as components"
        );
        for (i, owner) in out.adopted {
            s.components[i].parent_purl = Some(owner);
        }
        s.components.extend(out.components);
        Ok(())
    },
};

/// Spec 1700: the file tier, after the propagation and before the CI and
/// test scope. Its catalogers' own failures are recorded by the dispatch;
/// a fatal cataloger error ends the scan.
static RESOLVED_PHASE: Simple = Simple {
    id: "pass:resolved-phase",
    reads: &[Components, ResolvedContext, BinaryTestInputsSkipped, Root],
    writes: &[Components, Relationships, Failures, FileInventoryStats],
    after: &[Anchor::Point(FixedPoint::ResolvedPhase)],
    before: &[],
    run: |s| resolved_phase(s, scan_fs::catalog::builtin::RESOLVED_CATALOGERS),
};

/// The resolved phase over `catalogers`: the built-in list in a scan, a
/// synthetic one in a test.
fn resolved_phase(
    s: &mut CommandState,
    catalogers: &[&dyn scan_fs::catalog::Cataloger],
) -> Result<(), PassError> {
    let mut outputs = {
        let accounted: Vec<PathBuf> = s.binary_test_inputs_skipped.iter().chain(&s.project_manifests).cloned().collect();
        let resolved = scan_fs::catalog::ResolvedSet {
            components: &s.components,
            accounted: &accounted,
        };
        let ctx = scan_fs::catalog::CatalogContext {
            deselected: &s.deselected,
            dump: s.dump.as_deref(),
            flags: s.flags,
            ..scan_fs::catalog::CatalogContext::for_resolved_phase(
                &s.root_path,
                &s.exclude_set,
                &s.file_tier_options,
                &resolved,
            )
        };
        scan_fs::catalog::dispatch::run_resolved(catalogers, &ctx).map_err(|e| PassError::fatal(e.to_string()))?
    };
    if let Some(mut stats) = outputs.resolve(&scan_fs::file_tier::WALKER_STATS) {
        stats.add_skips(&s.archive_file_inventory);
        s.file_inventory_stats = Some(stats);
    }
    s.failures.extend(outputs.take_failures());
    let rest = outputs.finish();
    s.components.extend(rest.components);
    s.relationships.extend(rest.relationships.into_iter().map(|(_, r)| r));
    Ok(())
}

/// Spec 1613 (#1610): what is declared only in CI or docs dot-directories
/// is Development. After the propagation, so this scope never seeds it.
static CI_SCOPE: Simple = Simple {
    id: "pass:ci-scope",
    reads: &[Components, Root],
    writes: &[Components],
    after: &[],
    before: &[],
    run: |s| {
        scan_fs::ci_scope::apply(&mut s.components, &roots(&s.root_path));
        Ok(())
    },
};

/// Spec 1533 (#1564): the test scope for an installed tree's test payload.
/// After the file tier and the propagation; before `--exclude-scope`.
static TEST_SCOPE: Simple = Simple {
    id: "pass:test-scope",
    reads: &[Components, Relationships, TestScopeInputs, Root],
    writes: &[Components, TestScopeCoverage],
    after: &[],
    before: &[],
    run: |s| {
        s.test_scope_coverage =
            scan_fs::test_scope::apply(&mut s.components, &s.relationships, &s.test_scope_inputs, &roots(&s.root_path));
        Ok(())
    },
};

/// Spec 1705 (#1893): after every pass that scopes a container, so a
/// component compiled into a test binary is test too.
static INHERIT_NESTED_SCOPE: Simple = Simple {
    id: "pass:inherit-nested-scope",
    reads: &[Components],
    writes: &[Components],
    after: &[],
    before: &[],
    run: |s| {
        crate::resolve::scope_propagation::inherit_nested_scope(&mut s.components);
        Ok(())
    },
};

// Moved verbatim from `execute` (spec 1719, FR-010):
// `--exclude-scope` (m052/part-3, #101), relocated here by #1209.
//
// Its own comment used to call it "the final step before
// serialization", and that stopped being true when the
// nixpkgs-haskell and m1035 nix-closure tiers landed above it.
// Here it is true: nothing below this point adds, drops or
// re-scopes a component.
//
// Four properties pin it to exactly here, and each one is a
// position it must be *after*, not merely a tidiness preference:
//
//   1. **After `propagate_non_runtime_scope`** (~line 4700). This
//      is the reason for the move. A scope the pass inferred is
//      invisible to a filter that ran before the pass, so an
//      operator asking to drop a scope got the declared members
//      and kept their exclusive transitives. Worse than missing
//      them: running the filter first DESTROYS the information,
//      because dropping the declared members removes the seeds
//      Phase B would have walked from, so the transitives come out
//      carrying no scope at all — byte-identical on the wire to a
//      runtime dependency. Measured on `go-opentelemetry` with
//      `--exclude-scope test`: 33 of the 50 test-scoped
//      components survived the filter unscoped before this move.
//   2. **After the file-tier walker** (just above), which builds
//      its dedupe index from `components`. Filtering first shrinks
//      that index, so files covered by a dropped package stop
//      being deduped and reappear as file-tier entries — an
//      operator who asked for *less* would get more. Here the
//      index is the unfiltered one. This constraint is the one
//      argued from the code rather than measured: no available
//      input puts a file in the scanned tree that a dropped
//      package covers, and for Go it cannot, since module sources
//      live in `$GOMODCACHE`. File-tier output was confirmed
//      unchanged under the flag, which corroborates and does not
//      prove; the measurement says so in those words.
//   3. **Before the m167 orphan-reason classifier** (just below),
//      which must see the graph that will actually be emitted.
//      Dropping a component can orphan its neighbours; classified
//      first, those orphans would reach the document with no
//      reason, which is exactly what #1218 exists to prevent.
//   4. **Before all three format builders**, for the same reason
//      the propagation pass is: one filter upstream is what makes
//      the three formats agree by construction.
//
// #1360 — `--tier` again, here, over every component added since its
// first call: the nixpkgs-haskell and m1035 nix-closure producers and
// the file-tier walker all run below that call, so `--tier source-only
// --nix-closure` emitted every build-tier closure component. The first
// call stays where it is, because the passes between the two read the
// set it leaves; this one is idempotent over what that call kept. The
// two filters commute (disjoint fields), so their order here is free.
/// #1360: `--tier` again, over everything added since its first call (the
/// closure tier and the file tier). It commutes with `--exclude-scope`.
static TIER_FILTER: Simple = Simple {
    id: "pass:tier-filter",
    reads: &[Components, Relationships, TierConfig],
    writes: &[Components, Relationships],
    after: &[],
    before: &[],
    run: |s| {
        apply_tier_filter(&mut s.components, &mut s.relationships, s.tier);
        Ok(())
    },
};

/// `--exclude-scope` (m052, #101), relocated by #1209: after the
/// propagation and the file tier, before orphan classification. Nothing
/// after it adds, drops or re-scopes a component.
static EXCLUDE_SCOPE_FILTER: Simple = Simple {
    id: "pass:exclude-scope-filter",
    reads: &[Components, Relationships, ExcludeScope],
    writes: &[Components, Relationships],
    after: &[],
    before: &[],
    run: |s| {
        // The counts are logged by the callee; they are returned for its tests.
        let _ = apply_exclude_scope_filter(&mut s.components, &mut s.relationships, &s.exclude_scope);
        Ok(())
    },
};

/// Spec 1977 (#2015): a binary, archive or file-tier component every one of
/// whose paths a checked-out submodule's pinned commit lists is contained in
/// that submodule. After the resolved phase, so the file tier's components
/// are there; before the scope passes, as the binary tier's containment is.
static SUBMODULE_FILES: Simple = Simple {
    id: "pass:submodule-files",
    reads: &[Components, Root, DocumentFactsRes],
    writes: &[Components],
    after: &[],
    before: &[],
    run: |s| {
        let Some(tracked) = s.document_facts.get(&crate::scan_fs::package_db::git_submodule::TRACKED_DOC) else {
            return Ok(());
        };
        let cov = crate::scan_fs::package_db::git_submodule::contain::contain_tracked(&mut s.components, tracked, &s.root_path);
        tracing::info!(contained = cov.contained, copies = cov.copies, submodules_listed = tracked.len(), "submodule files contained");
        Ok(())
    },
};

/// Spec 1977 (#2053, #2050): where the subject would be the placeholder on
/// a `--path` scan, the repository at its commit, with the root licence
/// file's licence; C339 says what was found (`contracts/repository-subject.md`).
static REPOSITORY_SUBJECT: Simple = Simple {
    id: "pass:repository-subject",
    reads: &[Components, RootConfigRes, ScanTarget, Root, DocumentFactsRes],
    writes: &[DocumentFactsRes],
    after: &[],
    before: &[],
    run: |s| {
        let root_override = RootComponentOverride {
            name: s.root_config.root_name.clone(),
            version: s.root_config.root_version.clone(),
            purl_type: s.root_config.root_purl_type.clone(),
            omit_purl: s.root_config.no_root_purl,
            full_purl: s.root_config.root_purl.clone(),
            full_purl_name: None,
            full_purl_version: None,
            cpes: Vec::new(),
        };
        let record = crate::scan_fs::repository::decide(&crate::scan_fs::repository::Inputs {
            components: &s.components,
            root_override: &root_override,
            scan_target_coord: s.document_facts.get(&crate::scan_fs::package_db::maven::SCAN_TARGET_COORD_DOC),
            target_name: &s.target_name,
            target_kind: s.scan_target_kind,
            root: &s.root_path,
            repo: s.root_config.repo.as_deref(),
            git_ref: s.root_config.git_ref.as_deref(),
            root_licences: s
                .document_facts
                .get(&crate::scan_fs::package_db::licence_files::ROOT_LICENCES_DOC)
                .map(Vec::as_slice)
                .unwrap_or(&[]),
        });
        if let Some(record) = record {
            s.document_facts.insert(&crate::scan_fs::repository::REPOSITORY_SUBJECT_DOC, record);
        }
        Ok(())
    },
};

/// Spec 2001 (#2059): the root-heuristic warning for a `--path` scan whose
/// placeholder the repository subject may replace, decided once that
/// subject is known. Not logged when the repository is the subject.
static REPOSITORY_ROOT_WARNING: Simple = Simple {
    id: "pass:repository-root-warning",
    reads: &[Components, RootConfigRes, ScanTarget, DocumentFactsRes],
    writes: &[],
    // Listed right after `pass:repository-subject` in the step list.
    after: &[],
    before: &[],
    run: |s| {
        super::scan_cmd::warn_if_root_heuristic_outranked(
            &s.root_config,
            &s.components,
            s.document_facts.get(&crate::scan_fs::package_db::maven::SCAN_TARGET_COORD_DOC),
            &s.target_name,
            s.scan_target_kind,
            crate::scan_fs::repository::subject_of(&s.document_facts),
            super::scan_cmd::RootWarningStage::AfterRepository,
        );
        Ok(())
    },
};

/// Milestone 167: `waybill:orphan-reason` on what the emitted graph leaves
/// unreachable, from the root the emitters use (spec 1541), which it builds
/// and keeps for them. Last.
static ORPHAN_REASONS: Simple = Simple {
    id: "pass:orphan-reasons",
    reads: &[Components, Relationships, RootConfigRes, SubjectCpes, ScanTarget, DocumentFactsRes],
    writes: &[Components, RootOverride],
    after: &[],
    before: &[],
    run: |s| {
        let (full_purl, full_name, full_version) = match s.root_config.root_purl.as_deref() {
            Some(raw) => {
                let parsed = waybill_common::types::purl::Purl::new(raw)
                    .expect("--root-purl already validated at clap parse time via validate_root_purl");
                let name = match parsed.namespace() {
                    Some(ns) => format!("{ns}/{}", parsed.name()),
                    None => parsed.name().to_string(),
                };
                let version = parsed.version().unwrap_or("").to_string();
                (Some(parsed.as_str().to_string()), Some(name), Some(version))
            }
            None => (None, None, None),
        };
        let root_override = RootComponentOverride {
            name: s.root_config.root_name.clone(),
            version: s.root_config.root_version.clone(),
            purl_type: s.root_config.root_purl_type.clone(),
            omit_purl: s.root_config.no_root_purl,
            full_purl,
            full_purl_name: full_name,
            full_purl_version: full_version,
            cpes: s.subject_cpes.clone(),
        };
        let _m167_orphan_reason_counts = crate::generate::orphan_reason::classify_orphans_pre_emit(
            &mut s.components,
            &s.relationships,
            &root_override,
            s.document_facts.get(&crate::scan_fs::package_db::maven::SCAN_TARGET_COORD_DOC),
            &s.target_name,
            s.scan_target_kind,
            &crate::supplement::root_anchors(&s.document_facts),
        );
        s.root_override = Some(root_override);
        Ok(())
    },
};

/// The built-in list, in the base commit's order (research R1).
pub(crate) static COMMAND_PASSES: &[Step<CommandState>] = &[
    Step::Point(FixedPoint::ClosureJoin),
    Step::Pass(&ROOT_CONTENTS_VERDICT),
    Step::Pass(&FILL_MISSING_CPES),
    Step::Pass(&CPE_MAP),
    Step::Pass(&ROOT_CPES),
    Step::Pass(&CLOSURE_CPE_SOURCES),
    Step::Pass(&SCOPE_SEEDS),
    Step::Pass(&WITHDRAW_COMPILER_SUPPLIED_SCOPE),
    Step::Pass(&PROPAGATION_SEEDS),
    Step::Pass(&PROPAGATE_SCOPE),
    Step::Pass(&EDGE_SCOPE_TYPES),
    Step::Pass(&ROLE_SCOPE),
    Step::Pass(&WITHDRAW_RUNTIME_CONTRADICTED_SCOPE),
    Step::Pass(&RETIER),
    Step::Pass(&BOOT_LIBRARY_EDGES),
    Step::Pass(&BOOTSTRAP_BOOT_SCOPE),
    Step::Pass(&ABSENT_EDGE_TYPES),
    Step::Pass(&NIXPKGS_DECLARATIONS),
    Step::Point(FixedPoint::ResolvedPhase),
    Step::Pass(&BSI_OWNED_FILES),
    Step::Pass(&RESOLVED_PHASE),
    Step::Pass(&SUBMODULE_FILES),
    Step::Pass(&CI_SCOPE),
    Step::Pass(&TEST_SCOPE),
    Step::Pass(&INHERIT_NESTED_SCOPE),
    Step::Pass(&TIER_FILTER),
    Step::Pass(&EXCLUDE_SCOPE_FILTER),
    Step::Pass(&REPOSITORY_SUBJECT),
    Step::Pass(&REPOSITORY_ROOT_WARNING),
    Step::Pass(&ORPHAN_REASONS),
];

#[cfg(test)]
thread_local! {
    /// Passes a test appends to the built-in list on its own thread.
    pub(crate) static TEST_PASSES: std::cell::RefCell<Vec<Step<CommandState>>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// The list a scan runs: the built-in passes, then a test thread's.
pub(crate) fn list() -> Vec<Step<CommandState>> {
    #[allow(unused_mut)]
    let mut steps: Vec<Step<CommandState>> = COMMAND_PASSES.to_vec();
    #[cfg(test)]
    TEST_PASSES.with(|extra| steps.extend(extra.borrow().iter().copied()));
    steps
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;
    use crate::scan_fs::catalog::passes::{admit, run_passes, AdmissionError, PassErrorKind};

    /// A state with nothing in it.
    fn empty() -> CommandState {
        CommandState {
            dump: None,
            identity: crate::scan_fs::binary::identity::embedded(),
            components: Vec::new(),
            relationships: Vec::new(),
            document_facts: Default::default(),
            nix_closure: None,
            closure_contents: None,
            closure_compilers: None,
            closure_package_set_available: false,
            closure_ifd: None,
            closure: ClosureConfig::default(),
            boot_libraries: HashSet::new(),
            cpe_map: None,
            root_config: RootConfig::default(),
            target_name: "waybill-fixture-target".to_string(),
            scan_target_kind: ScanTargetKind::default(),
            root_path: PathBuf::from("/waybill-fixture-root"),
            anchor_seed_candidates: Vec::new(),
            submodule_anchors: BTreeSet::new(),
            exclude_set: ExclusionSet::default(),
            file_tier_options: scan_fs::file_tier::FileTierOptions::OFF,
            deselected: BTreeSet::new(),
            flags: FlagState::DEFAULT,
            binary_test_inputs_skipped: Vec::new(),
            project_manifests: Vec::new(),
            failures: Vec::new(),
            test_scope_inputs: scan_fs::test_scope::Inputs::default(),
            ownership: scan_fs::catalog::Ownership::default(),
            tier: TierMode::default(),
            exclude_scope: Vec::new(),
            subject_cpes: Vec::new(),
            selection: None,
            seeds: HashSet::new(),
            ecosystems_with_root: HashSet::new(),
            added_seeds: HashSet::new(),
            anchor_seeds: HashSet::new(),
            propagation: None,
            role_scope: None,
            closure_scope_method: None,
            security: None,
            file_inventory_stats: None,
            archive_file_inventory: Default::default(),
            test_scope_coverage: None,
            root_override: None,
            profile: None,
        }
    }

    fn ids(order: &[Step<CommandState>]) -> Vec<String> {
        order
            .iter()
            .map(|s| match s {
                Step::Pass(p) => p.id().as_str().to_string(),
                Step::Point(p) => format!("{p:?}"),
            })
            .collect()
    }

    fn passes() -> Vec<&'static dyn Pass<CommandState>> {
        COMMAND_PASSES
            .iter()
            .filter_map(|s| match s {
                Step::Pass(p) => Some(*p),
                Step::Point(_) => None,
            })
            .collect()
    }

    /// T008: research R1's order, the closure join first and the resolved
    /// phase immediately before `resolved-phase`.
    #[test]
    fn s1719_the_built_in_list_is_admitted_in_its_order() {
        let want = [
            "ClosureJoin",
            "pass:root-contents-verdict",
            "pass:fill-missing-cpes",
            "pass:cpe-map",
            "pass:root-cpes",
            "pass:closure-cpe-sources",
            "pass:scope-seeds",
            "pass:withdraw-compiler-supplied-scope",
            "pass:propagation-seeds",
            "pass:propagate-scope",
            "pass:edge-scope-types",
            "pass:role-scope",
            "pass:withdraw-runtime-contradicted-scope",
            "pass:retier",
            "pass:boot-library-edges",
            "pass:bootstrap-boot-scope",
            "pass:absent-edge-types",
            "pass:nixpkgs-declarations",
            "ResolvedPhase",
            "pass:bsi-owned-files",
            "pass:resolved-phase",
            "pass:submodule-files",
            "pass:ci-scope",
            "pass:test-scope",
            "pass:inherit-nested-scope",
            "pass:tier-filter",
            "pass:exclude-scope-filter",
            "pass:repository-subject",
            "pass:repository-root-warning",
            "pass:orphan-reasons",
        ];
        assert_eq!(ids(&admit(&list()).unwrap()), want);
        assert_eq!(passes().len(), 28);
    }

    /// T008 (research R5, R6): no pass may fail and continue, and none
    /// declares a cataloger input.
    #[test]
    fn s1719_no_pass_may_fail_and_none_declares_an_input() {
        assert!(<CommandState as PassState>::INPUTS.is_empty());
        for p in passes() {
            assert!(!p.may_fail(), "{} is may_fail", p.id().as_str());
            assert!(p.inputs().is_empty(), "{} declares an input", p.id().as_str());
        }
    }

    /// T008 (research R7): the three anchors.
    #[test]
    fn s1719_the_anchors() {
        let find = |id: &str| passes().into_iter().find(|p| p.id().as_str() == id).unwrap();
        assert_eq!(find("pass:root-contents-verdict").after(), &[Anchor::Point(FixedPoint::ClosureJoin)]);
        assert_eq!(find("pass:resolved-phase").after(), &[Anchor::Point(FixedPoint::ResolvedPhase)]);
        assert_eq!(find("pass:propagate-scope").before(), &[FixedPoint::ResolvedPhase]);
        let anchored: Vec<_> =
            passes().into_iter().filter(|p| !p.after().is_empty() || !p.before().is_empty()).map(|p| p.id()).collect();
        assert_eq!(anchored.len(), 3, "an anchor without a stated reason (FR-010): {anchored:?}");
    }

    /// T008: the resolved phase binds. A pass declared before it and
    /// listed before it runs before `resolved-phase`; listed after it, while
    /// reading what `resolved-phase` writes, it is refused.
    #[test]
    fn s1719_the_resolved_phase_point_binds() {
        static BEFORE: Simple = Simple {
            id: "pass:test-before-resolved",
            reads: &[Components],
            writes: &[Components],
            after: &[],
            before: &[FixedPoint::ResolvedPhase],
            run: |_| Ok(()),
        };
        let ahead = [
            Step::Point(FixedPoint::ClosureJoin),
            Step::Pass(&BEFORE),
            Step::Point(FixedPoint::ResolvedPhase),
            Step::Pass(&RESOLVED_PHASE),
        ];
        assert_eq!(
            ids(&admit(&ahead).unwrap()),
            ["ClosureJoin", "pass:test-before-resolved", "ResolvedPhase", "pass:resolved-phase"]
        );
        let behind = [
            Step::Point(FixedPoint::ClosureJoin),
            Step::Point(FixedPoint::ResolvedPhase),
            Step::Pass(&RESOLVED_PHASE),
            Step::Pass(&BEFORE),
        ];
        assert!(matches!(admit(&behind), Err(AdmissionError::Cycle(_))), "{:?}", admit(&behind).err());
    }

    /// T013 (FR-003): the verdict ends the scan, with the base commit's
    /// message, under `--nix-closure-require-root-contents` when no closure
    /// was taken. Control: without the flag it passes.
    #[test]
    fn s1719_the_verdict_is_fatal() {
        let mut s = empty();
        s.closure = ClosureConfig { nix_closure: true, require_root_contents: true, no_nixpkgs_security: false };
        let e = ROOT_CONTENTS_VERDICT.run(&mut s).unwrap_err();
        assert_eq!(e.kind(), PassErrorKind::Fatal);
        assert_eq!(
            e.to_string(),
            "--nix-closure-require-root-contents: no closure was taken, so there is no root to read"
        );
        s.closure.require_root_contents = false;
        assert_eq!(ROOT_CONTENTS_VERDICT.run(&mut s), Ok(()), "control");
    }

    /// T013 (FR-003): `--root-cpe` with no named subject ends the scan, with
    /// the base commit's message. Control: no `--root-cpe`, no error.
    #[test]
    fn s1719_root_cpes_is_fatal_without_a_named_subject() {
        let mut s = empty();
        s.root_config.root_cpe = vec!["cpe:2.3:a:waybill-fixture:x:1:*:*:*:*:*:*:*".to_string()];
        let e = ROOT_CPES.run(&mut s).unwrap_err();
        assert_eq!(e.kind(), PassErrorKind::Fatal);
        assert_eq!(
            e.to_string(),
            "--root-cpe: this scan has no named subject to give a CPE to. Name it with --root-name \
             (and --root-version) or --root-purl"
        );
        s.root_config.root_cpe.clear();
        assert_eq!(ROOT_CPES.run(&mut s), Ok(()), "control");
    }

    /// A resolved-phase cataloger that fails fatally.
    struct FatalLate;

    impl scan_fs::catalog::Cataloger for FatalLate {
        fn id(&self) -> CatalogerId {
            crate::scan_fs::catalog::testing::ID_C
        }
        fn tags(&self) -> &'static [scan_fs::catalog::Tag] {
            &[]
        }
        fn phase(&self) -> scan_fs::catalog::Phase {
            scan_fs::catalog::Phase::Resolved
        }
        fn covers(&self) -> &'static [&'static str] {
            &["generic"]
        }
        fn registration(
            &self,
            _ctx: &scan_fs::catalog::CatalogContext<'_>,
        ) -> anyhow::Result<crate::scan_fs::walk_registry::ReaderRegistration> {
            Ok(crate::scan_fs::walk_registry::ReaderRegistration::no_walk(self.id()))
        }
        fn finalize(
            &self,
            _ctx: &scan_fs::catalog::CatalogContext<'_>,
            _r: &crate::scan_fs::walk_registry::ReaderRegistration,
        ) -> Result<scan_fs::catalog::CatalogOutput, scan_fs::catalog::CatalogError> {
            Err(scan_fs::catalog::CatalogError::fatal(
                scan_fs::catalog::Reason::UnreadableInput,
                &std::io::Error::other("waybill-fixture fatal"),
            ))
        }
    }

    /// T013 (FR-003): a fatal resolved-phase error is a fatal pass error
    /// with the cataloger's message, and the list stops there: a pass
    /// listed after it does not run (spec 1719's `run_passes` contract).
    #[test]
    fn s1719_a_fatal_resolved_phase_error_ends_the_list() {
        let mut s = empty();
        let e = resolved_phase(&mut s, &[&FatalLate]).unwrap_err();
        assert_eq!((e.kind(), e.to_string()), (PassErrorKind::Fatal, "waybill-fixture fatal".to_string()));

        static LATE: Simple = Simple {
            id: "pass:test-late",
            reads: &[Components],
            writes: &[Components],
            after: &[],
            before: &[],
            run: |s| resolved_phase(s, &[&FatalLate]),
        };
        static AFTER: Simple = Simple {
            id: "pass:test-after",
            reads: &[Components],
            writes: &[Components],
            after: &[],
            before: &[],
            run: |s| {
                s.target_name = "ran".to_string();
                Ok(())
            },
        };
        let order = admit(&[Step::Pass(&LATE), Step::Pass(&AFTER)]).unwrap();
        let mut s = empty();
        let mut recorded = Vec::new();
        assert!(run_passes(&order, &mut s, &mut recorded).is_err());
        assert_ne!(s.target_name, "ran", "a pass after the fatal one ran");
        assert!(recorded.is_empty());
        // Control: the built-in resolved phase, with the file tier off,
        // passes and adds nothing.
        let mut s = empty();
        assert_eq!(RESOLVED_PHASE.run(&mut s), Ok(()));
        assert!(s.components.is_empty() && s.failures.is_empty());
    }
}
