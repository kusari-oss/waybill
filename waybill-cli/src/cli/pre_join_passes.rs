//! Spec 1720 (#1483 item 5, part 3b-1): the scan command's passes before the
//! closure join, as declared passes at `Place::Command`.
//!
//! The list ends at `FixedPoint::ClosureJoin`, where part 3a's
//! (`command_passes`) starts. Spec 1721 (part 3b-2) appended the closure
//! join's eight steps, which `execute` ran by name between the two lists
//! until then. Each pass runs the step `execute` ran by name at its base
//! commit (`9620aa56`, and `7aa8cc3` for the join), unchanged, with its log
//! lines' text, payload, condition and target (`waybill::cli::scan_cmd`).
//!
//! - **Four passes are async** (clarification 1): the deps.dev and
//!   ClearlyDefined enrichments, which await requests they spawn
//!   (`specs/1720-pre-join-pass-hooks/measurements/awaits.md`). Each declares
//!   the switches that change what it does (FR-003a).
//! - **Five can end the scan** (clarification 3), with the error the step
//!   returned before it was a pass, cause chain included
//!   (`PassError::fatal_from`): `pkg-alias`, `bind-to-source`,
//!   `user-metadata`, `supplement`, `nix-eval-config`.
//! - **One writes a thread-local guard** into the state (`supplement`);
//!   `execute` holds it until it returns (FR-006). Spec 1722:
//!   `reader-root-anchors` writes its anchors into the document facts.
//!
//! - **Spec 1721: two more are async** (`closure-ecosystem-identity`,
//!   `closure-contents`, deps.dev confirmation), and `closure-identity` is a
//!   network pass that blocks (Hackage) rather than awaits.
//!
//! None is `may_fail`. One declares a cataloger input (spec 1721,
//! clarification 2): `closure-compilers`, the closure read's first reader,
//! where a deselected or lost closure is recorded (C255). The later readers
//! take the read as a starting resource and declare nothing, as part 3a's
//! do (spec 1718 clarification 1).

use std::collections::{BTreeSet, HashSet};
use std::path::PathBuf;

use anyhow::Context;
use waybill_common::resolution::{Relationship, ResolvedComponent};

use super::command_passes::{ClosureConfig, RootConfig};
use super::scan_cmd::{
    apply_tier_filter, attach_bindings_to_components, build_pkg_alias_map, image_auto_identifier,
    log_unused_pkg_aliases, merge_closure_components, run_closure_contents, run_closure_ecosystem_identity,
    scan_created_timestamp, warn_if_root_heuristic_outranked, ClosureContentsSummary, EnrichConfig, TierMode,
};
use crate::enrich::clearly_defined_source::{enrich_components as cd_enrich_components, ClearlyDefinedSource};
use crate::enrich::deps_dev_client::DepsDevClient;
use crate::enrich::depsdev_source::{enrich_components, DepsDevSource, EnrichmentPass, LinkMappingSkips};
use crate::generate::project_discovery::{ProjectDiscoveryDrop, ProjectDiscoveryMode};
use crate::generate::root_selector::ScanTargetKind;
use crate::scan_fs;
use crate::scan_fs::catalog::failures::CatalogFailure;
use crate::scan_fs::catalog::inputs::CatalogerStatus;
use crate::scan_fs::catalog::CatalogerId;
use crate::scan_fs::walk_registry::ReaderId;
use crate::scan_fs::catalog::passes::{
    Anchor, FixedPoint, Pass, PassError, PassFuture, PassId, PassState, Place, Resource, Step,
};
use crate::scan_fs::package_db::exclude_path::ExclusionSet;
use crate::scan_fs::package_db::nix::closure::ClassifiedClosure;
use crate::scan_fs::package_db::nix::eval::reason::DegradationReason;

/// What the enrichment passes are built from: the enabled sources, the
/// deps.dev client and source (built before the list, as before, and taken
/// back after it), and how the ClearlyDefined source is built, which pass 4
/// does only when that source is enabled.
pub(crate) struct EnrichmentInputs {
    pub(crate) cfg: EnrichConfig,
    pub(crate) deps_dev_client: DepsDevClient,
    pub(crate) deps_dev_source: DepsDevSource,
    pub(crate) include_declared: bool,
    /// `ClearlyDefinedSource::new` in production; a test points it at a mock.
    pub(crate) clearly_defined: fn(bool) -> ClearlyDefinedSource,
}

/// `--bind-to-source`, and whether `--image` was given (binding annotates
/// image scans only).
#[derive(Clone, Debug, Default)]
pub(crate) struct BindConfig {
    pub(crate) source: Option<PathBuf>,
    pub(crate) image_scan: bool,
}

/// What the identifiers pass reads besides the image and the root.
#[derive(Clone, Debug, Default)]
pub(crate) struct IdentifierInputs {
    pub(crate) image: Option<PathBuf>,
    pub(crate) registry_digest: Option<String>,
    pub(crate) keep_credentials: bool,
    /// `assemble_manual_identifiers`: pure, so computed before the list.
    pub(crate) manual: Vec<waybill::binding::identifiers::Identifier>,
}

/// The user-metadata flags.
#[derive(Clone, Debug, Default)]
pub(crate) struct MetadataInputs {
    pub(crate) metadata_file: Option<PathBuf>,
    pub(crate) creator: Vec<String>,
    pub(crate) annotator: Vec<String>,
    pub(crate) annotation_comment: Vec<String>,
    pub(crate) metadata_comment: Option<String>,
    pub(crate) scan_target_name: Option<String>,
}

/// `--nix-allow-ifd`, `--nix-eval`, `--nix-eval-system`,
/// `--nix-eval-timeout-secs`, and the policy they make.
#[derive(Clone, Debug)]
pub(crate) struct NixEvalFlags {
    pub(crate) allow_ifd: bool,
    pub(crate) eval: bool,
    pub(crate) system: Option<String>,
    pub(crate) timeout_secs: Option<u64>,
    pub(crate) ifd_policy: scan_fs::package_db::nix::eval::preflight::IfdPolicy,
}

/// The nixpkgs-haskell flags.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct NixpkgsConfig {
    pub(crate) timeout_secs: u64,
    pub(crate) disabled: bool,
    pub(crate) closure_disabled: bool,
}

/// `--no-hackage-lookup` (spec 1721). The lookup's timeout is the
/// nixpkgs-haskell one, as before.
#[derive(Default)]
pub(crate) struct HackageConfig {
    pub(crate) lookup_disabled: bool,
}

/// The scan command's state before the closure join. `execute` moves its
/// values in, runs the list, and takes them back (data-model).
pub(crate) struct PreJoinState {
    // Filled before the list (START).
    pub(crate) components: Vec<ResolvedComponent>,
    pub(crate) relationships: Vec<Relationship>,
    pub(crate) failures: Vec<CatalogFailure>,
    /// Spec 1967: the scan's identity catalog; the closure join compares
    /// declared CPEs with its curated ones.
    pub(crate) identity: &'static crate::scan_fs::binary::identity::IdentityCatalog,
    pub(crate) root_path: PathBuf,
    pub(crate) scan_mode: scan_fs::ScanMode,
    pub(crate) target_name: String,
    pub(crate) scan_target_kind: ScanTargetKind,
    pub(crate) root_config: RootConfig,
    pub(crate) closure: ClosureConfig,
    pub(crate) offline: bool,
    pub(crate) enrichment: EnrichmentInputs,
    pub(crate) tier: TierMode,
    pub(crate) alias_flags: Vec<waybill::binding::alias::PurlAlias>,
    pub(crate) bind: BindConfig,
    pub(crate) identifier_inputs: IdentifierInputs,
    /// Owns the image's extracted rootfs; taken back after the list and held
    /// until `execute` returns (research R4).
    pub(crate) extracted_image: Option<scan_fs::docker_image::ExtractedImage>,
    pub(crate) metadata_inputs: MetadataInputs,
    pub(crate) supplement_path: Option<PathBuf>,
    pub(crate) declared_root_anchors: Vec<String>,
    pub(crate) non_runtime_declared_anchors: Vec<String>,
    pub(crate) project_discovery: ProjectDiscoveryMode,
    pub(crate) conclude_licenses: bool,
    pub(crate) nix_eval_flags: NixEvalFlags,
    pub(crate) nixpkgs: NixpkgsConfig,
    pub(crate) exclude_set: ExclusionSet,
    pub(crate) nix_closure: Option<Result<ClassifiedClosure, DegradationReason>>,
    pub(crate) closure_system: Option<String>,
    pub(crate) hackage: HackageConfig,
    /// What the dispatcher decided for the closure read (spec 1721), read
    /// through `PassState::status` by the pass that declares it.
    pub(crate) nix_closure_status: Option<CatalogerStatus>,
    /// Spec 1722: the scan's document facts, carried through the list and
    /// taken back for the emitters.
    pub(crate) document_facts: scan_fs::catalog::facts::DocumentFacts,
    // Written by the passes.
    pub(crate) enrichment_degraded: Option<String>,
    pub(crate) m776_skips: LinkMappingSkips,
    pub(crate) graph_added: usize,
    pub(crate) pkg_alias_map: waybill::binding::alias::AliasMap,
    pub(crate) bind_source: Option<waybill::binding::SourceSbomContext>,
    pub(crate) identifiers: Vec<waybill::binding::identifiers::Identifier>,
    pub(crate) user_metadata: Option<waybill::binding::user_metadata::UserMetadata>,
    pub(crate) supplement_guard: Option<crate::supplement::InstalledSupplementGuard>,
    pub(crate) anchor_seed_candidates: Vec<String>,
    pub(crate) submodule_anchors: BTreeSet<String>,
    pub(crate) project_discovery_mode: Option<ProjectDiscoveryMode>,
    pub(crate) project_discovery_dropped: Option<ProjectDiscoveryDrop>,
    pub(crate) nix_eval_config: Option<scan_fs::package_db::nix::eval::TierConfig>,
    pub(crate) closure_compilers:
        Option<scan_fs::package_db::nix::haskell_packages::closure_compilers::ClosureCompilers>,
    pub(crate) stack_applied: scan_fs::package_db::haskell::stack_compiler::StackApplied,
    pub(crate) nixpkgs_haskell_summary: Option<scan_fs::package_db::nix::haskell_packages::EnrichmentSummary>,
    // Written by the closure join's passes (spec 1721).
    pub(crate) appended_identities: HashSet<(String, String)>,
    pub(crate) closure_package_set_available: bool,
    pub(crate) closure_ecosystem_identity:
        Option<scan_fs::package_db::nix::closure::ecosystem_identity::ConfirmationRecord>,
    pub(crate) closure_contents: Option<ClosureContentsSummary>,
}

use Resource::{
    AliasFlags, AnchorSeedCandidates, AppendedIdentities, BindConfig as BindConfigRes, BindSource,
    ClosureCompilers as ClosureCompilersRes, ClosureConfig as ClosureConfigRes, ClosureContents,
    ClosureEcosystemIdentity, ClosurePackageSetAvailable, ClosureSystem, Components, ConcludeLicenses, Enrichment,
    EnrichmentOutcome, Exclusions, ExtractedImage, Failures, GraphAdded, HackageConfig as HackageConfigRes,
    DocumentFacts as DocumentFactsRes, IdentifierInputs as IdentifierInputsRes,
    Identifiers, MetadataInputs as MetadataInputsRes, NixClosure, NixEvalConfig, NixEvalFlags as NixEvalFlagsRes,
    NixpkgsConfig as NixpkgsConfigRes, NixpkgsHaskellSummary, Offline, PkgAliasMap, ProjectDiscovery,
    ProjectDiscoveryConfig, Relationships, Root, RootAnchors, RootConfig as RootConfigRes,
    ScanMode, ScanTarget, StackApplied, SubmoduleAnchors, SupplementGuard, SupplementPath, TierConfig,
    UserMetadata,
};

impl PassState for PreJoinState {
    const PLACE: Place = Place::Command;
    const START: &'static [Resource] = &[
        Components,
        Relationships,
        Failures,
        Resource::IdentityCatalog,
        Root,
        ScanMode,
        ScanTarget,
        RootConfigRes,
        ClosureConfigRes,
        Offline,
        Enrichment,
        TierConfig,
        AliasFlags,
        BindConfigRes,
        IdentifierInputsRes,
        ExtractedImage,
        MetadataInputsRes,
        SupplementPath,
        RootAnchors,
        ProjectDiscoveryConfig,
        DocumentFactsRes,
        ConcludeLicenses,
        NixEvalFlagsRes,
        NixpkgsConfigRes,
        Exclusions,
        NixClosure,
        ClosureSystem,
        HackageConfigRes,
    ];
    const ASYNC: bool = true;
    /// Spec 1721: the closure read, declared at `pass:closure-compilers`.
    const INPUTS: &'static [CatalogerId] = &[ReaderId::NIX_CLOSURE];
    /// No pass is `may_fail` (research R1, `measurements/steps.md`).
    type Saved = ();
    fn save(&self, _writes: &[Resource]) -> Self::Saved {}
    fn restore(&mut self, _saved: Self::Saved) {}
    fn status(&self, producer: CatalogerId) -> Option<CatalogerStatus> {
        if producer == ReaderId::NIX_CLOSURE {
            self.nix_closure_status
        } else {
            None
        }
    }
}

struct Simple {
    id: &'static str,
    reads: &'static [Resource],
    writes: &'static [Resource],
    after: &'static [Anchor],
    before: &'static [FixedPoint],
    run: fn(&mut PreJoinState) -> Result<(), PassError>,
}

impl Pass<PreJoinState> for Simple {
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
    fn run(&self, state: &mut PreJoinState) -> Result<(), PassError> {
        (self.run)(state)
    }
}

/// A pass that declares a cataloger input (spec 1721): a [`Simple`]'s
/// declarations, plus the input.
struct Reading {
    pass: Simple,
    inputs: &'static [CatalogerId],
}

impl Pass<PreJoinState> for Reading {
    fn id(&self) -> PassId {
        self.pass.id()
    }
    fn reads(&self) -> &'static [Resource] {
        self.pass.reads
    }
    fn writes(&self) -> &'static [Resource] {
        self.pass.writes
    }
    fn after(&self) -> &'static [Anchor] {
        self.pass.after
    }
    fn before(&self) -> &'static [FixedPoint] {
        self.pass.before
    }
    fn inputs(&self) -> &'static [CatalogerId] {
        self.inputs
    }
    fn run(&self, state: &mut PreJoinState) -> Result<(), PassError> {
        (self.pass.run)(state)
    }
}

/// What a switch does to a network pass (FR-003a).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SwitchEffect {
    /// The pass makes no request and enriches nothing; its existing
    /// "skipped" INFO line is unchanged. For an opt-in switch
    /// (`--clearly-defined`), its absence skips the pass.
    Skips,
    /// The pass still runs but requests nothing (`--offline`).
    StopsRequests,
}

/// One operator switch a network pass declares (FR-003a). Read by the
/// declaration test, which checks each flag is an option of `sbom scan`.
#[derive(Clone, Copy, Debug)]
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) struct Switch {
    pub(crate) flag: &'static str,
    pub(crate) effect: SwitchEffect,
}

/// How a network pass runs (spec 1721): awaiting a service, or blocking on
/// one (the Hackage lookup, on its own thread).
#[derive(Clone, Copy)]
enum Runner {
    Async(for<'a> fn(&'a mut PreJoinState) -> PassFuture<'a>),
    Blocking(fn(&mut PreJoinState) -> Result<(), PassError>),
}

/// A pass that asks a service.
struct Network {
    id: &'static str,
    reads: &'static [Resource],
    writes: &'static [Resource],
    #[cfg_attr(not(test), allow(dead_code))]
    switches: &'static [Switch],
    run: Runner,
}

impl Pass<PreJoinState> for Network {
    fn id(&self) -> PassId {
        PassId::new(self.id)
    }
    fn reads(&self) -> &'static [Resource] {
        self.reads
    }
    fn writes(&self) -> &'static [Resource] {
        self.writes
    }
    fn is_async(&self) -> bool {
        matches!(self.run, Runner::Async(_))
    }
    /// For an async pass, unreachable: `admit` refuses an async pass in a
    /// state that is not async, and `run_passes_async` calls `run_async`.
    fn run(&self, state: &mut PreJoinState) -> Result<(), PassError> {
        match self.run {
            Runner::Blocking(run) => run(state),
            Runner::Async(_) => {
                Err(PassError::fatal(format!("{} is async; it runs only through run_passes_async", self.id)))
            }
        }
    }
    fn run_async<'a>(&'a self, state: &'a mut PreJoinState) -> PassFuture<'a> {
        match self.run {
            Runner::Async(run) => run(state),
            Runner::Blocking(run) => Box::pin(std::future::ready(run(state))),
        }
    }
}

const OFFLINE_STOPS_REQUESTS: Switch = Switch { flag: "--offline", effect: SwitchEffect::StopsRequests };
const ENRICH_SOURCES_SKIPS: Switch = Switch { flag: "--enrich-sources", effect: SwitchEffect::Skips };

// ---------------------------------------------------------------------
// Before enrichment
// ---------------------------------------------------------------------

/// Spec 1695 (#1851): the lost-reader records are final here (the archive
/// merge in `scan_fs::scan` is the last step that adds any) and no root has
/// been selected yet. Mark the main modules that do not contain what the
/// scan lost; every later root selection reads the mark.
static MARK_UNCONTAINED: Simple = Simple {
    id: "pass:mark-uncontained",
    reads: &[Components, Failures, Root, ScanMode],
    writes: &[Components],
    after: &[],
    before: &[],
    run: |s| {
        crate::generate::root_selector::mark_uncontained(&mut s.components, &s.failures, &s.root_path, s.scan_mode);
        Ok(())
    },
};

/// Milestone 127 FR-007. A closure that may resolve defers it: the subject
/// of a `--nix-closure` scan is decided once the closure resolves (milestone
/// 1377), and the warning runs there instead. It reads the root selection,
/// which skips what `mark-uncontained` marked, over the components before
/// enrichment changes them; it writes nothing.
static ROOT_HEURISTIC_WARNING: Simple = Simple {
    id: "pass:root-heuristic-warning",
    reads: &[Components, ScanTarget, DocumentFactsRes, RootConfigRes, ClosureConfigRes, Offline],
    writes: &[],
    after: &[],
    before: &[],
    run: |s| {
        if !s.closure.nix_closure || s.offline {
            warn_if_root_heuristic_outranked(
                &s.root_config,
                &s.components,
                s.document_facts.get(&crate::scan_fs::package_db::maven::SCAN_TARGET_COORD_DOC),
                &s.target_name,
                s.scan_target_kind,
                None,
                super::scan_cmd::RootWarningStage::BeforeRepository,
            );
        }
        Ok(())
    },
};

// ---------------------------------------------------------------------
// Enrichment (async)
// ---------------------------------------------------------------------

/// deps.dev enrichment runs after the local scan so it only sees the
/// deduped component set. Components in unsupported ecosystems
/// (deb/apk/generic) are skipped silently inside the enrichment; offline
/// mode serves only the disk cache. Failures are warnings, not errors: the
/// scan still produces a valid SBOM if deps.dev is unreachable.
static DEPS_DEV_LICENCES: Network = Network {
    id: "pass:deps-dev-licences",
    reads: &[Components, Enrichment, Offline],
    writes: &[Components, EnrichmentOutcome],
    switches: &[
        OFFLINE_STOPS_REQUESTS,
        Switch { flag: "--no-deps-dev", effect: SwitchEffect::Skips },
        Switch { flag: "--no-deps-dev-license", effect: SwitchEffect::Skips },
        ENRICH_SOURCES_SKIPS,
    ],
    run: Runner::Async(deps_dev_licences),
};

fn deps_dev_licences(s: &mut PreJoinState) -> PassFuture<'_> {
    Box::pin(async move {
        if s.enrichment.cfg.deps_dev {
            let (enriched, skips, degradation, _stats) =
                enrich_components(&s.enrichment.deps_dev_source, &mut s.components, EnrichmentPass::Initial).await;
            // Milestone 839 (FR-017a): carried to the emitters so a
            // degraded run is distinguishable from a clean one by
            // inspecting the SBOM, not by comparing component counts
            // against an expectation nobody holds.
            s.enrichment_degraded = degradation.annotation_value();
            s.m776_skips = skips;
            if enriched > 0 {
                tracing::info!(target: "waybill::cli::scan_cmd", enriched, "deps.dev added licenses to components");
            }
        } else if !s.offline {
            tracing::info!(target: "waybill::cli::scan_cmd", "deps.dev license enrichment skipped (disabled by flags)");
        }
        Ok(())
    })
}

/// ClearlyDefined enrichment runs after deps.dev and populates each
/// component's `concluded_licenses` with CD's curated SPDX expression. Off by
/// default since #930; a no-op under `--offline`. Its source is built here,
/// only when enabled, as before.
static CLEARLY_DEFINED: Network = Network {
    id: "pass:clearly-defined",
    reads: &[Components, Enrichment, Offline],
    writes: &[Components],
    switches: &[
        OFFLINE_STOPS_REQUESTS,
        Switch { flag: "--clearly-defined", effect: SwitchEffect::Skips },
        Switch { flag: "--no-clearly-defined", effect: SwitchEffect::Skips },
        ENRICH_SOURCES_SKIPS,
    ],
    run: Runner::Async(clearly_defined),
};

fn clearly_defined(s: &mut PreJoinState) -> PassFuture<'_> {
    Box::pin(async move {
        if s.enrichment.cfg.clearly_defined {
            let cd_source = (s.enrichment.clearly_defined)(s.offline);
            let cd_enriched = cd_enrich_components(&cd_source, &mut s.components).await;
            if cd_enriched > 0 {
                tracing::info!(
                    target: "waybill::cli::scan_cmd",
                    cd_enriched,
                    "ClearlyDefined added concluded licenses to components"
                );
            }
        } else if !s.offline {
            tracing::info!(
                target: "waybill::cli::scan_cmd",
                "ClearlyDefined enrichment skipped (off by default; pass --clearly-defined to enable)"
            );
        }
        Ok(())
    })
}

/// deps.dev transitive dep-graph enrichment fills in edges the local scan
/// couldn't produce. Writes how many components it added (#877): the
/// post-graph licence pass exists for them.
static DEPS_DEV_GRAPH: Network = Network {
    id: "pass:deps-dev-graph",
    reads: &[Components, Relationships, Enrichment, Offline],
    writes: &[Components, Relationships, GraphAdded],
    switches: &[
        OFFLINE_STOPS_REQUESTS,
        Switch { flag: "--no-deps-dev", effect: SwitchEffect::Skips },
        Switch { flag: "--no-deps-dev-graph", effect: SwitchEffect::Skips },
        ENRICH_SOURCES_SKIPS,
    ],
    run: Runner::Async(deps_dev_graph),
};

fn deps_dev_graph(s: &mut PreJoinState) -> PassFuture<'_> {
    Box::pin(async move {
        let pre_graph_count = s.components.len();
        if s.enrichment.cfg.deps_dev_graph {
            let new_dep_graph_edges = crate::enrich::deps_dev_graph::enrich_dep_graph(
                &s.enrichment.deps_dev_client,
                &mut s.components,
                s.offline,
                s.enrichment.include_declared,
            )
            .await;
            if !new_dep_graph_edges.is_empty() {
                tracing::info!(
                    target: "waybill::cli::scan_cmd",
                    count = new_dep_graph_edges.len(),
                    "deps.dev added transitive dep-graph edges",
                );
                s.relationships.extend(new_dep_graph_edges);
            }
        } else if !s.offline {
            tracing::info!(target: "waybill::cli::scan_cmd", "deps.dev dep-graph enrichment skipped (disabled by flags)");
        }
        s.graph_added = s.components.len().saturating_sub(pre_graph_count);
        Ok(())
    })
}

/// Cross-source dedup (Fix A): `enrich_dep_graph` pushed
/// `declared-not-cached` entries after the scan's own dedup, so pass-2's
/// fold has them only here. Spec 1714: the archive merge can bring one file
/// PURL from two sub-scans, so the milestone-148 union runs again too.
static ENRICHED_DEDUP: Simple = Simple {
    id: "pass:enriched-dedup",
    reads: &[Components],
    writes: &[Components],
    after: &[],
    before: &[],
    run: |s| {
        let pre_fold_count = s.components.len();
        s.components = crate::resolve::deduplicator::deduplicate(std::mem::take(&mut s.components));
        crate::resolve::deduplicator::canonicalize_source_files_by_purl(&mut s.components);
        let folded = pre_fold_count.saturating_sub(s.components.len());
        if folded > 0 {
            tracing::info!(target: "waybill::cli::scan_cmd", folded, "folded declared-not-cached entries into on-disk twins",);
        }
        Ok(())
    },
};

/// Milestone 842 (#842): licence the components the dep-graph pass added,
/// sharing the initial pass's source and its in-memory cache. Skipped when
/// the graph added nothing (#877).
static DEPS_DEV_LICENCES_POST_GRAPH: Network = Network {
    id: "pass:deps-dev-licences-post-graph",
    reads: &[Components, Enrichment, GraphAdded, EnrichmentOutcome],
    writes: &[Components, EnrichmentOutcome],
    switches: &[
        OFFLINE_STOPS_REQUESTS,
        Switch { flag: "--no-deps-dev", effect: SwitchEffect::Skips },
        Switch { flag: "--no-deps-dev-license", effect: SwitchEffect::Skips },
        ENRICH_SOURCES_SKIPS,
    ],
    run: Runner::Async(deps_dev_licences_post_graph),
};

fn deps_dev_licences_post_graph(s: &mut PreJoinState) -> PassFuture<'_> {
    Box::pin(async move {
        if s.enrichment.cfg.deps_dev && s.graph_added > 0 && !s.components.is_empty() {
            let (second_pass, second_skips, second_degradation, _stats) =
                enrich_components(&s.enrichment.deps_dev_source, &mut s.components, EnrichmentPass::PostGraph).await;
            if second_pass > 0 {
                tracing::info!(
                    target: "waybill::cli::scan_cmd",
                    count = second_pass,
                    "deps.dev licensed components contributed by the dep-graph pass",
                );
            }
            s.m776_skips.unmapped_label += second_skips.unmapped_label;
            s.m776_skips.malformed_url += second_skips.malformed_url;
            // Counters live on the source, so this record is cumulative
            // across both passes rather than describing only the second.
            if let Some(v) = second_degradation.annotation_value() {
                s.enrichment_degraded = Some(v);
            }
        }
        Ok(())
    })
}

// ---------------------------------------------------------------------
// After enrichment
// ---------------------------------------------------------------------

/// Milestone 191 (#560): second-pass reconciliation, post-dedup and
/// post-enrichment. Rewrites relationship edges.
static ENRICHED_DESIGN_SOURCE_RECONCILE: Simple = Simple {
    id: "pass:enriched-design-source-reconcile",
    reads: &[Components, Relationships],
    writes: &[Components, Relationships],
    after: &[],
    before: &[],
    run: |s| {
        s.components = crate::resolve::reconciler::reconcile_design_source_tiers(
            std::mem::take(&mut s.components),
            &mut s.relationships,
        );
        Ok(())
    },
};

/// Milestone 232 (#660): the first `--tier` call. Part 3a's `tier-filter`
/// applies it again over what the Nix tiers and the file tier add (#1360).
static EARLY_TIER_FILTER: Simple = Simple {
    id: "pass:early-tier-filter",
    reads: &[Components, Relationships, TierConfig],
    writes: &[Components, Relationships],
    after: &[],
    before: &[],
    run: |s| {
        apply_tier_filter(&mut s.components, &mut s.relationships, s.tier);
        Ok(())
    },
};

// ---------------------------------------------------------------------
// Operator input
// ---------------------------------------------------------------------

/// Milestone 111: the operator's `--pkg-alias` declarations (flags, then
/// `WAYBILL_PKG_ALIAS`). A conflict ends the scan, after the enrichment
/// requests, as before (FR-005).
static PKG_ALIAS: Simple = Simple {
    id: "pass:pkg-alias",
    reads: &[AliasFlags, BindConfigRes],
    writes: &[PkgAliasMap],
    after: &[Anchor::Pass(PassId::new("pass:deps-dev-licences-post-graph"))],
    before: &[],
    run: |s| {
        s.pkg_alias_map = build_pkg_alias_map(&s.alias_flags).map_err(PassError::fatal_from)?;
        // FR-010: warn when `--pkg-alias` was supplied without
        // `--bind-to-source`. The alias has no effect (binding is the only
        // consumer); the warning makes the no-op explicit.
        if !s.pkg_alias_map.is_empty() && s.bind.source.is_none() {
            tracing::warn!(
                target: "waybill::cli::scan_cmd",
                count = s.pkg_alias_map.len(),
                "--pkg-alias declared but --bind-to-source was not supplied; \
                 the aliases have no effect on this scan and will not appear \
                 in the emitted SBOM. Add --bind-to-source <SOURCE_SBOM> to \
                 enable cross-tier binding (milestone 072)."
            );
        }
        Ok(())
    },
};

/// Milestone 072: `--bind-to-source`. Failure to load the source SBOM ends
/// the scan with its cause chain (FR-011 of milestone 072; FR-005).
static BIND_TO_SOURCE: Simple = Simple {
    id: "pass:bind-to-source",
    reads: &[Components, PkgAliasMap, BindConfigRes],
    writes: &[Components, BindSource],
    after: &[],
    before: &[],
    run: |s| {
        let Some(source_sbom_path) = s.bind.source.clone() else { return Ok(()) };
        let ctx = waybill::binding::SourceSbomContext::load(&source_sbom_path)
            .with_context(|| format!("failed to load --bind-to-source SBOM at {}", source_sbom_path.display()))
            .map_err(PassError::fatal_from)?;
        tracing::info!(
            target: "waybill::cli::scan_cmd",
            source_sbom = %source_sbom_path.display(),
            source_purls = ctx.source_purls.len(),
            sha256 = %ctx.source_doc_id.sha256,
            "loaded --bind-to-source SBOM"
        );
        // Per the contract: only emit on non-source-tier SBOMs (i.e., this
        // scan must be `build` or `deployed`). For `--image` scans the tier
        // is `deployed`; for `--path` it's typically `source` and we should
        // NOT emit.
        if s.bind.image_scan {
            let consumed = attach_bindings_to_components(&mut s.components, &ctx, &s.pkg_alias_map);
            log_unused_pkg_aliases(&s.pkg_alias_map, &consumed);
        } else {
            tracing::warn!(
                target: "waybill::cli::scan_cmd",
                "--bind-to-source supplied with --path; binding annotations only \
                 emit on image-tier (--image) scans per milestone 072. \
                 Source-tier components stay unmodified."
            );
        }
        s.bind_source = Some(ctx);
        Ok(())
    },
};

/// Milestone 073: identifiers. Auto-detected `repo:` on `--path` scans (a
/// `git` subprocess, so it stays here), auto-detected `image:` on `--image`
/// scans, then the manual ones; manual wins on `(scheme, value)`.
static IDENTIFIERS: Simple = Simple {
    id: "pass:identifiers",
    reads: &[IdentifierInputsRes, ExtractedImage, Root],
    writes: &[Identifiers],
    after: &[],
    before: &[],
    run: |s| {
        let auto_detected_id: Option<waybill::binding::identifiers::Identifier> =
            if s.identifier_inputs.image.is_some() {
                image_auto_identifier(
                    s.extracted_image.as_ref(),
                    s.identifier_inputs.image.as_deref(),
                    s.identifier_inputs.registry_digest.as_deref(),
                )
            } else {
                // Milestone 075 — `keep_credentials` controls userinfo
                // sanitization (default: strip for security).
                waybill::binding::identifiers::auto_detect::auto_detect_repo_identifier(
                    &s.root_path,
                    s.identifier_inputs.keep_credentials,
                )
            };
        s.identifiers = waybill::binding::identifiers::resolve_identifiers(
            auto_detected_id.into_iter().collect(),
            &s.identifier_inputs.manual,
        );
        Ok(())
    },
};

/// Milestone 080: user-supplied SBOM metadata. The strict-interleaving check
/// runs on the raw argv first, so the operator gets a pairing diagnostic
/// rather than a count mismatch. Each failure ends the scan, after a bad
/// source SBOM would have (FR-005).
static USER_METADATA: Simple = Simple {
    id: "pass:user-metadata",
    reads: &[MetadataInputsRes, RootConfigRes],
    writes: &[UserMetadata],
    after: &[Anchor::Pass(PassId::new("pass:bind-to-source"))],
    before: &[],
    run: |s| {
        let argv: Vec<String> = std::env::args().collect();
        if let Err(diag) = waybill::binding::user_metadata::validate_annotator_pair_interleaving(&argv) {
            return Err(PassError::fatal_from(anyhow::anyhow!(diag)));
        }
        let metadata_file = match s.metadata_inputs.metadata_file.as_deref() {
            Some(p) => Some(
                waybill::binding::user_metadata::load_metadata_file(p)
                    .map_err(|e| PassError::fatal_from(anyhow::anyhow!(e)))?,
            ),
            None => None,
        };
        let user_metadata = waybill::binding::user_metadata::merge_file_and_flags(
            metadata_file,
            s.metadata_inputs.creator.clone(),
            s.metadata_inputs.annotator.clone(),
            s.metadata_inputs.annotation_comment.clone(),
            s.metadata_inputs.metadata_comment.clone(),
            s.metadata_inputs.scan_target_name.clone(),
            scan_created_timestamp(),
        )
        .map_err(|e| PassError::fatal_from(anyhow::anyhow!(e)))?;
        // Stderr warning on the multi-Organization edge case for CDX
        // (research §1: CDX `metadata.manufacturer` is single-valued; 2nd+
        // Organization creators route to bom.annotations[]).
        let org_count = user_metadata
            .creators
            .iter()
            .filter(|c| matches!(c.kind, waybill::binding::user_metadata::CreatorKind::Organization))
            .count();
        if org_count > 1 {
            eprintln!(
                "warning: {} `--creator \"Organization: ...\"` entries supplied; \
                 CDX 1.6 permits exactly one `metadata.manufacturer` so the \
                 first Organization creator populates that slot and the rest \
                 are routed to `bom.annotations[]`.",
                org_count
            );
        }
        if user_metadata.scan_target_name.is_some() && s.root_config.root_name.is_some() {
            eprintln!(
                "warning: --root-name overrides --scan-target-name for CDX \
                 metadata.component.name; SPDX 2.3 / SPDX 3 honor both \
                 independently."
            );
        }
        s.user_metadata = Some(user_metadata);
        Ok(())
    },
};

/// Milestone 119 (#326): `--supplement-cdx`, merged into the scanner's
/// stream so every format builder sees the same combined view. Its
/// provenance and services go on the supplement module's thread-local; the
/// guard is written to the state and held by `execute` until emission ends
/// (FR-006). Load and merge failures end the scan with their cause chains,
/// after a bad metadata input would have (FR-005).
static SUPPLEMENT: Simple = Simple {
    id: "pass:supplement",
    reads: &[Components, Relationships, SupplementPath],
    writes: &[Components, Relationships, SupplementGuard],
    after: &[Anchor::Pass(PassId::new("pass:user-metadata"))],
    before: &[],
    run: |s| {
        let Some(path) = s.supplement_path.clone() else { return Ok(()) };
        let supp = crate::supplement::load(&path)
            .with_context(|| format!("loading supplement file `{}` (see --supplement-cdx)", path.display()))
            .map_err(PassError::fatal_from)?;
        let outcome = crate::supplement::merge(
            std::mem::take(&mut s.components),
            std::mem::take(&mut s.relationships),
            supp,
        )
        .with_context(|| format!("merging supplement file `{}` into scanner output", path.display()))
        .map_err(PassError::fatal_from)?;
        s.components = outcome.components;
        s.relationships = outcome.dependencies;
        s.supplement_guard =
            Some(crate::supplement::install(outcome.supplement_provenance, outcome.services, outcome.root_anchors));
        Ok(())
    },
};

/// Spec 1530 (#1515) FR-010, research R5: every top-level git submodule is a
/// dependency of the document root. "Top-level" = no other submodule
/// component depends on it. Spec 1537 (#1566) adds the requirements declared
/// at the scan root; spec 1642 the seed candidates. Spec 1722: the anchors
/// go into the document facts, where the emitters and graph completeness
/// read them (`supplement::root_anchors`).
static READER_ROOT_ANCHORS: Simple = Simple {
    id: "pass:reader-root-anchors",
    reads: &[Components, Relationships, RootAnchors],
    writes: &[DocumentFactsRes, AnchorSeedCandidates, SubmoduleAnchors],
    after: &[],
    before: &[],
    run: |s| {
        // A submodule merged into another reader's component of the same
        // PURL (FR-009) keeps that reader's C55, so it is recognised by C57
        // (`waybill:build-reference`), which only the git-submodule reader
        // emits.
        let is_submodule = |c: &ResolvedComponent| {
            waybill_common::types::vocab::source_mechanism(&c.extra_annotations)
                == Some(crate::scan_fs::package_db::git_submodule::SOURCE_MECHANISM)
                || c.extra_annotations.contains_key("waybill:build-reference")
        };
        let submodules: BTreeSet<&str> =
            s.components.iter().filter(|c| is_submodule(c)).map(|c| c.purl.as_str()).collect();
        let nested: BTreeSet<&str> = s
            .relationships
            .iter()
            .filter(|r| {
                r.relationship_type == waybill_common::resolution::RelationshipType::DependsOn
                    && submodules.contains(r.from.as_str())
            })
            .map(|r| r.to.as_str())
            .collect();
        let mut anchors: Vec<String> =
            submodules.iter().filter(|p| !nested.contains(*p)).map(|p| p.to_string()).collect();
        let submodule_anchors: BTreeSet<String> = anchors.iter().cloned().collect();
        // Spec 2013 (#2108, D2): so is every Helm chart of the scanned tree
        // that no other chart depends on (a subchart is reached through its
        // parent). A chart is the tree's own, not a main module: it is never
        // the document's subject.
        let charts: BTreeSet<&str> = s
            .components
            .iter()
            .filter(|c| {
                c.purl.as_str().starts_with("pkg:helm/local/")
                    && waybill_common::types::vocab::source_mechanism(&c.extra_annotations)
                        == Some(waybill_common::types::vocab::SourceMechanism::HelmChartYaml)
            })
            .map(|c| c.purl.as_str())
            .collect();
        let subcharts: BTreeSet<&str> = s
            .relationships
            .iter()
            .filter(|r| {
                r.relationship_type == waybill_common::resolution::RelationshipType::DependsOn
                    && charts.contains(r.from.as_str())
            })
            .map(|r| r.to.as_str())
            .collect();
        anchors.extend(charts.iter().filter(|p| !subcharts.contains(*p)).map(|p| p.to_string()));
        anchors.extend(s.declared_root_anchors.iter().cloned());
        anchors.sort();
        anchors.dedup();
        // Spec 1642 (research R5): an anchor may protect what it anchors
        // from transitive non-runtime scope, unless only non-runtime
        // requirements files declare it.
        let non_runtime: BTreeSet<&str> = s.non_runtime_declared_anchors.iter().map(String::as_str).collect();
        let seed_candidates: Vec<String> =
            anchors.iter().filter(|a| !non_runtime.contains(a.as_str())).cloned().collect();
        if !anchors.is_empty() {
            s.document_facts.insert(&crate::supplement::READER_ROOT_ANCHORS_DOC, anchors);
        }
        s.anchor_seed_candidates = seed_candidates;
        s.submodule_anchors = submodule_anchors;
        Ok(())
    },
};

/// Milestone 133 US2.2 (FR-013): `waybill:layer-digest` on every component
/// whose first source path the OCI layer extractor recorded. A no-op for
/// non-image scans.
static LAYER_DIGEST: Simple = Simple {
    id: "pass:layer-digest",
    reads: &[Components, ExtractedImage],
    writes: &[Components],
    after: &[],
    before: &[],
    run: |s| {
        scan_fs::tag_components_with_layer_digest(
            &mut s.components,
            s.extracted_image.as_ref().map(|e| &e.layer_path_map),
        );
        Ok(())
    },
};

/// Milestone 176 (US1 / FR-001): `waybill:workspace-member` on every
/// component whose source paths yield a workspace root, from the
/// canonicalized scan root.
static WORKSPACE_MEMBER: Simple = Simple {
    id: "pass:workspace-member",
    reads: &[Components, Root, ScanMode],
    writes: &[Components],
    after: &[],
    before: &[],
    run: |s| {
        let canonical_root = std::fs::canonicalize(&s.root_path).unwrap_or_else(|_| s.root_path.clone());
        let given = (canonical_root != s.root_path).then_some(s.root_path.as_path());
        scan_fs::tag_components_with_workspace_member(&mut s.components, &canonical_root, given, s.scan_mode);
        Ok(())
    },
};

/// Milestone 220: the post-discovery scope filter, after the
/// workspace-member tags it reads. A zero-op under `All`. Under
/// `RootOnly`/`Strict` it drops out-of-scope main modules and what only they
/// reach; with no root-level manifest it WARNs and keeps everything (FR-008).
/// Spec 1652: C200 records which manifests belong to a dropped package.
static PROJECT_DISCOVERY: Simple = Simple {
    id: "pass:project-discovery",
    reads: &[Components, Relationships, Root, ProjectDiscoveryConfig, DocumentFactsRes],
    writes: &[Components, Relationships, ProjectDiscovery, DocumentFactsRes],
    after: &[],
    before: &[],
    run: |s| {
        let mode = s.project_discovery;
        let dropped_manifest_candidates: Vec<PathBuf> = if mode == ProjectDiscoveryMode::All {
            Vec::new()
        } else {
            let canonical_root = std::fs::canonicalize(&s.root_path).unwrap_or_else(|_| s.root_path.clone());
            let comps_owned = std::mem::take(&mut s.components);
            let rels_owned = std::mem::take(&mut s.relationships);
            // Spec 1652 (FR-003): a root `cabal.project` / `stack.yaml`
            // `packages:` list, as directories. Spec 1985 (FR-010): and the
            // modules a root `pom.xml`'s `<modules>` reaches.
            let mut declared_member_dirs: Vec<String> = s
                .document_facts
                .get(&scan_fs::package_db::haskell::PARSE_SUMMARY_DOC)
                .map(|h| h.root_declared_member_dirs.clone())
                .unwrap_or_default();
            if let Some(dirs) = s.document_facts.get(&scan_fs::package_db::maven::ROOT_MODULE_DIRS_DOC) {
                declared_member_dirs.extend(dirs.iter().cloned());
            }
            let (out_c, out_r, report) = crate::generate::project_discovery::filter::apply_scope_filter(
                comps_owned,
                rels_owned,
                mode,
                &canonical_root,
                &declared_member_dirs,
            );
            if report.root_main_modules == 0 {
                // FR-008 fallback: `out_c`/`out_r` are the full-scope slices,
                // returned untouched when nothing is in scope (#1045).
                tracing::warn!(
                    target: "waybill::cli::scan_cmd",
                    mode = %mode,
                    components = out_c.len(),
                    "scan: project-discovery=<mode> found zero root-level manifests; falling back to full-scope emission",
                );
                s.components = out_c;
                s.relationships = out_r;
                Vec::new()
            } else {
                tracing::info!(
                    target: "waybill::cli::scan_cmd",
                    mode = %report.mode,
                    root_main_modules = report.root_main_modules,
                    workspace_members_followed = report.workspace_members_followed,
                    nested_projects_ignored = report.nested_projects_ignored,
                    "scan: project-discovery mode complete",
                );
                s.components = out_c;
                s.relationships = out_r;
                // Spec 1652 (FR-006): each dropped main module's manifest,
                // relative to the scan root (spec 1667, research R4).
                s.project_discovery_mode = Some(mode);
                s.project_discovery_dropped = ProjectDiscoveryDrop::from_report(&report);
                report.dropped_evidence_paths.iter().map(PathBuf::from).collect()
            }
        };
        if let Some(summary) = s.document_facts.get_mut(&scan_fs::package_db::haskell::PARSE_SUMMARY_DOC) {
            summary.amend_scope_dropped(&dropped_manifest_candidates);
        }
        Ok(())
    },
};

/// Issue #363: operator-asserted license-concluded promotion, after every
/// external enricher so the empty-concluded check sees what they could not
/// fill.
static CONCLUDE_LICENSES: Simple = Simple {
    id: "pass:conclude-licenses",
    reads: &[Components, ConcludeLicenses],
    writes: &[Components],
    after: &[],
    before: &[],
    run: |s| {
        if s.conclude_licenses {
            let promoted = scan_fs::apply_operator_asserted_conclusions(&mut s.components);
            tracing::info!(
                target: "waybill::cli::scan_cmd",
                promoted_components = promoted,
                "operator-asserted license-concluded promotion (per --conclude-licenses): \
                 you assert the declared licenses have been reviewed."
            );
        }
        Ok(())
    },
};

// ---------------------------------------------------------------------
// The Nix and Haskell passes, which precede the closure join
// ---------------------------------------------------------------------

/// Milestone 1283 and 1034: the import-from-derivation note under
/// `--offline`, and the `--nix-eval` configuration. An unparseable
/// `--nix-eval-system` ends the scan, after a bad supplement would have.
static NIX_EVAL_CONFIG: Simple = Simple {
    id: "pass:nix-eval-config",
    reads: &[NixEvalFlagsRes, Offline],
    writes: &[NixEvalConfig],
    after: &[Anchor::Pass(PassId::new("pass:supplement"))],
    before: &[],
    run: |s| {
        if s.nix_eval_flags.allow_ifd && s.offline {
            // Contract cli-nix-allow-ifd: accepted, but no tier runs offline.
            tracing::info!(
                target: "waybill::cli::scan_cmd",
                "--nix-allow-ifd had no effect: --offline admits no Nix tier, so nothing was evaluated"
            );
        }
        s.nix_eval_config = if s.nix_eval_flags.eval {
            use scan_fs::package_db::nix::eval::TierConfig;
            let system = match s.nix_eval_flags.system.as_deref() {
                Some(sys) => Some(
                    sys.parse()
                        .map_err(|e| PassError::fatal_from(anyhow::anyhow!("--nix-eval-system: {e}")))?,
                ),
                None => None,
            };
            Some(TierConfig::from_flags(system, s.nix_eval_flags.timeout_secs, s.nix_eval_flags.ifd_policy))
        } else {
            None
        };
        Ok(())
    },
};

/// Milestone 966 (#966): which GHC built what, read from the closure before
/// the Haskell enrichment so it classifies with the exact compiler, and
/// before `pass:closure-identity`, which reads it (data).
///
/// Spec 1721 (clarification 2): the closure read's first reader, so the one
/// pass that declares it. A deselected or lost read is recorded here by the
/// rule every input follows (spec 1717); its value is then `None`, as it
/// always was, and nothing below changes.
static CLOSURE_COMPILERS: Reading = Reading {
    inputs: &[ReaderId::NIX_CLOSURE],
    pass: Simple {
        id: "pass:closure-compilers",
        reads: &[NixClosure, ClosureSystem],
        writes: &[ClosureCompilersRes],
        after: &[],
        before: &[],
        run: closure_compilers,
    },
};

fn closure_compilers(s: &mut PreJoinState) -> Result<(), PassError> {
    s.closure_compilers = match &s.nix_closure {
        Some(Ok(c)) => {
            let cc = scan_fs::package_db::nix::haskell_packages::closure_compilers::ClosureCompilers::from_closure(
                c,
                s.closure_system.as_deref().unwrap_or_default(),
            );
            tracing::info!(
                target: "waybill::cli::scan_cmd",
                project = cc.project.as_ref().map(|g| g.label.as_str()).unwrap_or("none"),
                compilers = cc.seen.len(),
                system = %cc.system,
                "nix-closure: GHC compilers identified"
            );
            Some(cc)
        }
        _ => None,
    };
    Ok(())
}

/// Spec 1678 (#1790): the Stack source of the project compiler, ahead of the
/// nixpkgs pass so a Stack-versioned boot library is no longer enrichable
/// there (FR-002). Not under a closure that resolved (FR-010). Before the
/// closure join's passes, which read the components and edges it writes;
/// the two never both act in one scan, since the join acts only on a
/// resolved closure.
static STACK_COMPILER: Simple = Simple {
    id: "pass:stack-compiler",
    reads: &[Components, Relationships, NixClosure, Root, Exclusions, NixpkgsConfigRes, Offline],
    writes: &[Components, Relationships, StackApplied],
    after: &[],
    before: &[],
    run: |s| {
        s.stack_applied = if matches!(s.nix_closure, Some(Ok(_))) {
            scan_fs::package_db::haskell::stack_compiler::StackApplied::default()
        } else {
            use scan_fs::package_db::haskell::{stack_compiler, stack_projects};
            let projects = stack_projects(&s.root_path, &s.exclude_set);
            let mut renames: Vec<(String, String)> = Vec::new();
            let applied = stack_compiler::apply(
                &mut s.components,
                &s.root_path,
                &projects,
                &stack_compiler::HttpSnapshotSource::new(s.nixpkgs.timeout_secs),
                s.offline,
                &mut renames,
            );
            let rewritten =
                scan_fs::package_db::nix::haskell_packages::apply_renames(&renames, &mut s.relationships);
            if rewritten > 0 {
                tracing::info!(
                    target: "waybill::cli::scan_cmd",
                    renamed_components = renames.len(),
                    rewritten_endpoints = rewritten,
                    "stack-compiler: rewrote dependency-edge endpoints after version assignment"
                );
            }
            applied
        };
        Ok(())
    },
};

/// Milestone 926 (#947): Haskell dependency versions through the nixpkgs
/// revision pinned in `flake.lock`. Synchronous, but it blocks: HTTP, and
/// `nix` under `--nix-eval`. It gates itself (SC-009). Before the closure
/// join, which edits the components it versions (spec 1701; the anchor on
/// `pass:closure-merge`).
static NIXPKGS_HASKELL: Simple = Simple {
    id: "pass:nixpkgs-haskell",
    reads: &[Components, Root, Exclusions, NixpkgsConfigRes, NixEvalConfig, ClosureCompilersRes, Offline],
    writes: &[Components, NixpkgsHaskellSummary],
    after: &[],
    before: &[],
    run: |s| {
        use scan_fs::package_db::nix::haskell_packages as nhp;
        let source = nhp::fetch::HttpSource::new(s.nixpkgs.timeout_secs);
        s.nixpkgs_haskell_summary = nhp::enrich(
            &s.root_path,
            &mut s.components,
            nhp::ResolveOptions {
                offline: s.offline,
                disabled: s.nixpkgs.disabled,
                closure_disabled: s.nixpkgs.closure_disabled,
                // Milestone 1034 (#971 part A). `None` unless the operator
                // opted in, and `None` starts no `nix` process.
                nix_eval: s.nix_eval_config.clone(),
                compilers: s.closure_compilers.clone(),
                // Spec 1675 (#1763): the repository's overlay pins, read only
                // when the pass can run at all.
                overlay_pins: (!s.nixpkgs.disabled && s.root_path.join("flake.lock").is_file()).then(|| {
                    let files = scan_fs::package_db::haskell::discover_nix_files(&s.root_path, &s.exclude_set);
                    nhp::overlay_pins::read(&s.root_path, &files)
                }),
            },
            &source,
        );
        Ok(())
    },
};

/// #980, #962 / milestone 985, milestone 1273: what the nixpkgs-haskell pass
/// assigned, applied to the edges. Endpoint renames first (a version
/// changes a PURL, and edges key on PURLs); then the closure's edges, built
/// from final identities; then the optional-mark report and the summary.
/// Before the closure join, which reads the edges it writes (the anchor on
/// `pass:closure-merge`).
static NIXPKGS_HASKELL_EDGES: Simple = Simple {
    id: "pass:nixpkgs-haskell-edges",
    reads: &[Components, Relationships, NixpkgsHaskellSummary],
    writes: &[Relationships],
    after: &[],
    before: &[],
    run: nixpkgs_haskell_edges,
};

fn nixpkgs_haskell_edges(state: &mut PreJoinState) -> Result<(), PassError> {
    let PreJoinState { components, relationships, nixpkgs_haskell_summary, .. } = state;
    if let Some(s) = &nixpkgs_haskell_summary {
        let rewritten = scan_fs::package_db::nix::haskell_packages::apply_renames(&s.renames, relationships);
        if rewritten > 0 {
            tracing::info!(
                target: "waybill::cli::scan_cmd",
                renamed_components = s.renames.len(),
                rewritten_endpoints = rewritten,
                "nixpkgs-haskell: rewrote dependency-edge endpoints after version assignment"
            );
        }
    }

    if let Some(s) = &nixpkgs_haskell_summary {
        if !s.closure_edges.is_empty() {
            let purl_of: std::collections::HashMap<&str, &str> = components
                .iter()
                .filter(|c| c.purl.as_str().starts_with("pkg:hackage/"))
                .map(|c| (c.name.as_str(), c.purl.as_str()))
                .collect();
            // Dedupe against edges that already exist: SPDX would carry one
            // extra relationship row per duplicate (measured: 225 on the
            // corpus Haskell target).
            let mut present: std::collections::HashSet<(String, String)> = relationships
                .iter()
                .filter(|r| r.relationship_type == waybill_common::resolution::RelationshipType::DependsOn)
                .map(|r| (r.from.clone(), r.to.clone()))
                .collect();
            let mut added = 0usize;
            let mut duplicate = 0usize;
            let mut skipped: Vec<String> = Vec::new();
            for e in &s.closure_edges {
                // Invariant I2: an edge only when both endpoints name a
                // component present in the document.
                let (Some(from), Some(to)) = (purl_of.get(e.from.as_str()), purl_of.get(e.to.as_str())) else {
                    skipped.push(format!("{} -> {}", e.from, e.to));
                    continue;
                };
                if !present.insert(((*from).to_string(), (*to).to_string())) {
                    duplicate += 1;
                    continue;
                }
                relationships.push(waybill_common::resolution::Relationship {
                    from: (*from).to_string(),
                    to: (*to).to_string(),
                    relationship_type: waybill_common::resolution::RelationshipType::DependsOn,
                    // Principle X: the edge says where it came from.
                    provenance: waybill_common::resolution::EnrichmentProvenance {
                        source: "nixpkgs".to_string(),
                        data_type: "haskell-runtime-closure".to_string(),
                    },
                });
                added += 1;
            }
            if !skipped.is_empty() {
                // The edges are named (#1764).
                tracing::warn!(
                    target: "waybill::cli::scan_cmd",
                    skipped = skipped.len(),
                    edges = ?skipped,
                    "nixpkgs-haskell: closure edges skipped because an endpoint \
                     had no Hackage component; this should be unreachable (invariant I2)"
                );
            }
            tracing::info!(
                target: "waybill::cli::scan_cmd",
                closure_edges = added,
                duplicate,
                "nixpkgs-haskell: closure dependency edges emitted"
            );
        }

        // Milestone 1273 (#1281): the optional-mark report (FR-020), in
        // three states (FR-008).
        match s.optional_reconciliation.as_ref() {
            None => tracing::info!(
                target: "waybill::cli::scan_cmd",
                "nixpkgs-haskell: optional-mark reconciliation DID NOT RUN \
                 (the closure is disabled or the pass degraded); any \
                 `buildable: False` mark stands unexamined"
            ),
            Some(r) if r.withdrawn.is_empty() => tracing::info!(
                target: "waybill::cli::scan_cmd",
                reviewed = r.reviewed,
                declined = r.declined,
                "nixpkgs-haskell: optional-mark reconciliation ran and \
                 withdrew nothing; every mark reviewed is reached only by \
                 the marked set itself"
            ),
            Some(r) => tracing::info!(
                target: "waybill::cli::scan_cmd",
                reviewed = r.reviewed,
                withdrawn = r.withdrawn.len(),
                declined = r.declined,
                justifications = ?r.withdrawn,
                "nixpkgs-haskell: optional-mark reconciliation withdrew marks \
                 a non-seed closure path reaches"
            ),
        }
    }

    if let Some(s) = &nixpkgs_haskell_summary {
        tracing::info!(
            target: "waybill::cli::scan_cmd",
            resolved = s.resolved,
            unresolved = ?s.unresolved,
            revision = ?s.revision,
            degraded = ?s.degraded_reason,
            "nixpkgs-haskell: version resolution complete"
        );
    }
    Ok(())
}

// ---------------------------------------------------------------------
// The closure join (spec 1721)
// ---------------------------------------------------------------------

/// Milestone 1035 (#1034, #1040) — insert the closure's contribution.
///
/// Deliberately after the nixpkgs-haskell enrichment rather than beside
/// the closure query above. That enrichment assigns versions and rewrites
/// dependency-edge endpoints, and running before it meant the closure's
/// components were present, versionless-adjacent and name-matchable while
/// it worked. Measured: 41 components that a flag-off scan emitted as
/// `pkg:hackage/QuickCheck@2.15.0.1` came out of a flag-on scan as
/// `pkg:generic/QuickCheck@2.15.0.1` -- enabling the closure *downgraded*
/// precise PURLs to the generic fallback the closure uses because
/// `pkg:nix` is not a purl-spec type. More information, emphatically not
/// less, is the whole point of the tier.
///
/// Spec 1721: that order is the `after` anchor, on the last Haskell pass.
/// It replaces spec 1720's four `before: [ClosureJoin]` anchors: listed
/// before the Haskell passes, this pass is refused rather than admitted
/// there (`measurements/order.md`).
///
/// #1446 — a degraded closure is a WARN, for every reason including
/// `offline-requested`: `nix_closure` is `Some` only when the operator
/// passed `--nix-closure`, and a scan that exits 0 without the closure they
/// asked for must say so above INFO.
static CLOSURE_MERGE: Simple = Simple {
    id: "pass:closure-merge",
    reads: &[NixClosure, Components, ScanTarget, Resource::IdentityCatalog],
    writes: &[Components, ScanTarget, AppendedIdentities],
    after: &[Anchor::Pass(PassId::new("pass:nixpkgs-haskell-edges"))],
    before: &[],
    run: closure_merge,
};

fn closure_merge(s: &mut PreJoinState) -> Result<(), PassError> {
    match &s.nix_closure {
        Some(Err(reason)) => tracing::warn!(
            target: "waybill::cli::scan_cmd",
            reason = reason.wire(),
            detail = %reason,
            "nix-closure: degrading; --nix-closure was requested but no Nix closure \
             components were added; the document contains only manifest-derived \
             components.{}",
            reason.explanation().map(|e| format!(" {e}")).unwrap_or_default()
        ),
        Some(Ok(classified)) => {
            let added = scan_fs::package_db::nix::closure::emit::components(classified, &|c| crate::generate::cpe::synthesize_cpes(c, s.identity));
            let (merged, appended, appended_identities) = merge_closure_components(&mut s.components, added, s.identity);
            // Milestone 1377 (#1398) — a resolved closure names the subject:
            // the derivation the evaluated attribute built, which
            // `emit::components` tagged. Set only here, so a degraded or
            // unrequested closure leaves the scan exactly as it was.
            // `--image` is unaffected: the closure tier never runs on one.
            if s.scan_target_kind == ScanTargetKind::Path {
                s.scan_target_kind = ScanTargetKind::NixClosure;
            }
            tracing::info!(
                target: "waybill::cli::scan_cmd",
                appended,
                merged,
                existing = s.components.len() - appended,
                "nix-closure: supplementing the manifest-derived set"
            );
            s.appended_identities = appended_identities;
        }
        None => {}
    }
    Ok(())
}

/// Milestone 1275 (#1282) — give a closure-appended member the identity the
/// pinned package set already holds for it.
///
/// HERE, after the merge, and that placement is measured rather than
/// preferred. Milestone 1035 tried the obvious alternative -- moving the
/// merge above `haskell_packages::enrich` so the existing pass would reach
/// these components -- and measured 41 PURLs DOWNGRADED from
/// `pkg:hackage/QuickCheck@2.15.0.1` to `pkg:generic/...`; see
/// `pass:closure-merge`. And `is_enrichable` accepts only versionless
/// components, while a closure member always carries the version nix
/// recorded, so that pass would skip them whatever the order.
///
/// The package set comes from `enrich` when it ran, which costs nothing:
/// re-parsing the 16 MB file measures 1,121 ms (T005). When `enrich`
/// declined -- a repository whose only Haskell content arrives through the
/// closure, which research R2 says is the scan #1282 is about -- the set is
/// loaded from the per-revision cache WITHOUT a network fetch, so FR-010
/// holds and a cold cache degrades through `PackageSetUnavailable` rather
/// than reaching for the network (findings F3).
///
/// Milestone 1423 (#1423) — whether it had the pinned package set, which
/// decides whether its declared edges can say which Haskell libraries are
/// statically linked. (C216 is decided by `pass:role-scope`, spec 1719.)
///
/// Synchronous, but it blocks on Hackage (#1046), on its own thread; a
/// network pass that is not async (spec 1721).
static CLOSURE_IDENTITY: Network = Network {
    id: "pass:closure-identity",
    reads: &[
        NixClosure,
        Components,
        Relationships,
        Root,
        ClosureCompilersRes,
        NixpkgsHaskellSummary,
        NixpkgsConfigRes,
        HackageConfigRes,
        Offline,
    ],
    writes: &[Components, Relationships, ClosurePackageSetAvailable],
    switches: &[OFFLINE_STOPS_REQUESTS, Switch { flag: "--no-hackage-lookup", effect: SwitchEffect::StopsRequests }],
    run: Runner::Blocking(closure_identity),
};

fn closure_identity(s: &mut PreJoinState) -> Result<(), PassError> {
    let Some(Ok(classified)) = &s.nix_closure else {
        return Ok(());
    };
    use scan_fs::package_db::nix::haskell_packages as nhp;
    let loaded_set: Option<nhp::package_set::PackageSet> =
        match s.nixpkgs_haskell_summary.as_ref().and_then(|summary| summary.package_set.clone()) {
            Some(set) => Some(set),
            None => match nhp::load_package_set(&s.root_path, true, &nhp::fetch::HttpSource::new(s.nixpkgs.timeout_secs)) {
                nhp::PackageSetLoad::Loaded(l) => Some(l.packages),
                nhp::PackageSetLoad::NoLockfile => None,
                nhp::PackageSetLoad::Degraded(reason) => {
                    tracing::info!(
                        target: "waybill::cli::scan_cmd",
                        reason = reason.as_str(),
                        "nix-closure: identity pass degrading, package set unavailable"
                    );
                    None
                }
            },
        };
    // FR-012c's targets are GHC boot libraries, identified from the
    // revision's own configuration rather than from a maintained list
    // (m926). Cache-only, like the package set above.
    //
    // Milestone 966 (FR-006, T022) — with the project compiler in the
    // boot-library table, the set is that release's libraries, the
    // same set `enrich` classified with; computed from the table
    // directly so a closure-only scan, where `enrich` declined, gets
    // it too. Otherwise the union, as before.
    let exact_boot = s.closure_compilers.as_ref().and_then(|cc| {
        let g = cc.project_in_table()?;
        nhp::boot_table::table().names(&g.version)
    });
    let boot = match exact_boot {
        Some(b) => b,
        None => match nhp::load_package_set(&s.root_path, true, &nhp::fetch::HttpSource::new(s.nixpkgs.timeout_secs)) {
            nhp::PackageSetLoad::Loaded(l) => nhp::boot_set(
                &nhp::fetch::HttpSource::new(s.nixpkgs.timeout_secs),
                &l.location,
                &l.pinned.revision,
                &s.root_path,
                true,
            )
            .map(|b| b.boot)
            .unwrap_or_default(),
            _ => Default::default(),
        },
    };
    s.closure_package_set_available = loaded_set.is_some();
    // #1046 — the Hackage publication check, gated like every other
    // network source: refused under `--offline`, and by its own flag.
    let hackage_http = nhp::hackage::HttpHackage::new(s.nixpkgs.timeout_secs);
    let hackage = if s.offline {
        nhp::closure_identity::HackageLookup::Offline
    } else if s.hackage.lookup_disabled {
        nhp::closure_identity::HackageLookup::OptedOut
    } else {
        nhp::closure_identity::HackageLookup::Source(&hackage_http)
    };
    let identity = nhp::closure_identity::reclassify(
        &mut s.components,
        &mut s.relationships,
        classified,
        loaded_set.as_ref(),
        &boot,
        s.closure_compilers.as_ref(),
        &hackage,
    );
    tracing::info!(
        target: "waybill::cli::scan_cmd",
        confirmed = identity.confirmed(),
        outcomes = %identity.to_document_value(),
        "nix-closure: identity pass"
    );
    Ok(())
}

/// #1046 — one component per Haskell dependency the manifest declares and
/// the closure built. HERE: after the identity pass, so the build-tier
/// identity the twin folds into is final; before
/// `qualify_backport_identities` and the edge build below, so both see the
/// survivor and no edge is built against the removed twin. Not in
/// `merge_closure_components`, which runs before the identity pass (m1035
/// measured that reordering it downgrades PURLs).
static CLOSURE_TWIN_MERGE: Simple = Simple {
    id: "pass:closure-twin-merge",
    reads: &[NixClosure, Components, Relationships, NixpkgsHaskellSummary],
    writes: &[Components, Relationships, NixpkgsHaskellSummary],
    after: &[],
    before: &[],
    run: |s| {
        if let Some(Ok(classified)) = &s.nix_closure {
            let twins = scan_fs::package_db::nix::haskell_packages::twin_merge::merge(
                &mut s.components,
                &mut s.relationships,
                &classified.raw,
            );
            tracing::info!(
                target: "waybill::cli::scan_cmd",
                merged = twins.merged,
                out_of_range = twins.out_of_range,
                declined = ?twins.declined,
                c172_removed = twins.c172_removed,
                "nix-closure: design/build twins merged"
            );
            // Spec 1666 (R5): C174 counts the C172 annotations that remain.
            if let Some(summary) = s.nixpkgs_haskell_summary.as_mut() {
                twins.adjust_disagreements(&mut summary.disagreements);
            }
        }
        Ok(())
    },
};

/// The deps.dev switches of the join's two confirmation passes: each stops
/// requests and leaves the pass running (spec 1721 R5). The source is
/// passed only when `enrich_cfg.deps_dev && !offline`.
const DEPS_DEV_CONFIRMATION: &[Switch] = &[
    OFFLINE_STOPS_REQUESTS,
    Switch { flag: "--no-deps-dev", effect: SwitchEffect::StopsRequests },
    Switch { flag: "--no-deps-dev-license", effect: SwitchEffect::StopsRequests },
    Switch { flag: "--enrich-sources", effect: SwitchEffect::StopsRequests },
];

/// Milestone 1366 (#1365) — an ecosystem identity for the closure's PyPI
/// components.
///
/// HERE: after the m1275 identity pass, and strictly BEFORE the edge build
/// below. The edge join reads `c.purl` from the live component slice at
/// call time, so a correction made here flows into the edges for free;
/// made after, it would orphan every component this pass fixes, because
/// relationship endpoints are PURL strings.
///
/// `--no-deps-dev` means no deps.dev. The one corpus target that runs a
/// closure passes it, so a corpus run never confirms anything and always
/// records why — see the spec's R7.
///
/// C208, the document-scope record of what the pass did, is `None` when no
/// closure was produced, which is what makes its presence alone say the
/// pass was reached.
static CLOSURE_ECOSYSTEM_IDENTITY: Network = Network {
    id: "pass:closure-ecosystem-identity",
    reads: &[NixClosure, Components, AppendedIdentities, Enrichment, Offline],
    writes: &[Components, ClosureEcosystemIdentity],
    switches: DEPS_DEV_CONFIRMATION,
    run: Runner::Async(closure_ecosystem_identity),
};

fn closure_ecosystem_identity(s: &mut PreJoinState) -> PassFuture<'_> {
    Box::pin(async move {
        if let Some(Ok(classified)) = &s.nix_closure {
            s.closure_ecosystem_identity = Some(
                run_closure_ecosystem_identity(
                    classified,
                    &mut s.components,
                    &s.appended_identities,
                    (s.enrichment.cfg.deps_dev && !s.offline).then_some(&s.enrichment.deps_dev_source),
                )
                .await,
            );
        }
        Ok(())
    })
}

/// Milestone 1378 (#1396) — what is compiled into each member's output, for
/// the outputs already present in the store.
///
/// HERE, between the identity pass and the edges, for the reason that pass
/// is here: this one may promote a member's identifier (a binary names its
/// own module; the registry confirms it), and the edge join below reads
/// `c.purl` from the live slice.
///
/// C213, what it read, is `None` when no closure was produced, for the same
/// reason C208 is: its presence says the pass ran.
static CLOSURE_CONTENTS: Network = Network {
    id: "pass:closure-contents",
    reads: &[NixClosure, Components, Relationships, Enrichment, Offline],
    writes: &[Components, Relationships, ClosureContents],
    switches: DEPS_DEV_CONFIRMATION,
    run: Runner::Async(closure_contents),
};

fn closure_contents(s: &mut PreJoinState) -> PassFuture<'_> {
    Box::pin(async move {
        if let Some(Ok(classified)) = &s.nix_closure {
            let contents = run_closure_contents(
                classified,
                &mut s.components,
                &scan_fs::package_db::nix::closure::contents::store_dir(),
                (s.enrichment.cfg.deps_dev && !s.offline).then_some(&s.enrichment.deps_dev_source),
            )
            .await;
            s.relationships.extend(contents.relationships);
            s.closure_contents = Some(contents.summary);
        }
        Ok(())
    })
}

/// Milestone 1280 (#1346) — the closure's dependency edges, in two passes:
/// this one, then `pass:closure-graph-edges`.
///
/// HERE, after the identity pass, because the identity -> PURL join reads
/// whatever PURL the document finally gave each component and that pass
/// rewrites 104 of 381 of them. It is NOT because an earlier placement
/// would dangle: `apply_renames` moves relationship endpoints alongside
/// identities (#980/#981), which this milestone's research R1 got wrong and
/// has retracted.
///
/// Before this, the tier emitted components and no dependency edges at
/// all, so every closure component was an orphan by construction --
/// measured, 352 of 406 on the pinned golden.
///
/// #1436 (FR-001, research R6) — restore the `nix_drv` qualifier on every
/// CVE-resolving backport first. `emit::components` applied it, but the
/// three identity passes above rebuild a PURL from its parts, and a member
/// merged into another reader's component takes that component's PURL.
/// Done here, the closure edges below are built from the qualified PURL;
/// edges that already name the old one (the manifest's, the contents
/// pass's) are moved with it.
static CLOSURE_BACKPORT_IDENTITIES: Simple = Simple {
    id: "pass:closure-backport-identities",
    reads: &[Components, Relationships, NixClosure],
    writes: &[Components, Relationships],
    after: &[],
    before: &[],
    run: |s| {
        if matches!(s.nix_closure, Some(Ok(_))) {
            let qualified = scan_fs::package_db::nix::closure::emit::qualify_backport_identities(&mut s.components);
            if !qualified.is_empty() {
                let moved =
                    scan_fs::package_db::nix::haskell_packages::apply_renames(&qualified, &mut s.relationships);
                tracing::info!(
                    target: "waybill::cli::scan_cmd",
                    components = qualified.len(),
                    rewritten_endpoints = moved,
                    "nix-closure: build identity restored on backported components"
                );
            }
            scan_fs::package_db::nix::closure::emit::log_backport_census(&s.components);
        }
        Ok(())
    },
};

/// Milestone 1280 (#1346): the closure's dependency edges, built from the
/// final PURLs (see `pass:closure-backport-identities`).
static CLOSURE_GRAPH_EDGES: Simple = Simple {
    id: "pass:closure-graph-edges",
    reads: &[NixClosure, Components, Relationships],
    writes: &[Relationships],
    after: &[],
    before: &[],
    run: |s| {
        if let Some(Ok(classified)) = &s.nix_closure {
            let (edges, unanchored) =
                scan_fs::package_db::nix::closure::graph::relationships(&classified.graph, &classified.raw, &s.components);
            tracing::info!(
                target: "waybill::cli::scan_cmd",
                edges = edges.len(),
                unanchored_root_edges = unanchored,
                "nix-closure: contributing dependency edges"
            );
            if unanchored > 0 {
                // The closure root resolved to no component, so its direct
                // dependencies lost their anchor. Per-emitter anchoring onto
                // `target_ref` is the proper fix and cannot be done from here
                // -- see `closure::graph::relationships`.
                tracing::warn!(
                    target: "waybill::cli::scan_cmd",
                    unanchored,
                    "nix-closure: the closure root is not a component, so its \
                     direct dependencies are not anchored to the subject"
                );
            }
            s.relationships.extend(edges);
        }
        Ok(())
    },
};

/// Milestone 127 FR-007, deferred from `pass:root-heuristic-warning` for a
/// closure that could resolve: the kind is now final, NixClosure or not.
/// It writes nothing.
static CLOSURE_ROOT_HEURISTIC_WARNING: Simple = Simple {
    id: "pass:closure-root-heuristic-warning",
    reads: &[Components, ScanTarget, DocumentFactsRes, RootConfigRes, ClosureConfigRes, Offline],
    writes: &[],
    after: &[],
    before: &[],
    run: |s| {
        if s.closure.nix_closure && !s.offline {
            warn_if_root_heuristic_outranked(
                &s.root_config,
                &s.components,
                s.document_facts.get(&crate::scan_fs::package_db::maven::SCAN_TARGET_COORD_DOC),
                &s.target_name,
                s.scan_target_kind,
                None,
                super::scan_cmd::RootWarningStage::BeforeRepository,
            );
        }
        Ok(())
    },
};

/// The built-in list, in the base commit's order (research R1), then the
/// closure join's (spec 1721), ending where part 3a's list starts.
pub(crate) static PRE_JOIN_PASSES: &[Step<PreJoinState>] = &[
    Step::Pass(&MARK_UNCONTAINED),
    Step::Pass(&ROOT_HEURISTIC_WARNING),
    Step::Pass(&DEPS_DEV_LICENCES),
    Step::Pass(&CLEARLY_DEFINED),
    Step::Pass(&DEPS_DEV_GRAPH),
    Step::Pass(&ENRICHED_DEDUP),
    Step::Pass(&DEPS_DEV_LICENCES_POST_GRAPH),
    Step::Pass(&ENRICHED_DESIGN_SOURCE_RECONCILE),
    Step::Pass(&EARLY_TIER_FILTER),
    Step::Pass(&PKG_ALIAS),
    Step::Pass(&BIND_TO_SOURCE),
    Step::Pass(&IDENTIFIERS),
    Step::Pass(&USER_METADATA),
    Step::Pass(&SUPPLEMENT),
    Step::Pass(&READER_ROOT_ANCHORS),
    Step::Pass(&LAYER_DIGEST),
    Step::Pass(&WORKSPACE_MEMBER),
    Step::Pass(&PROJECT_DISCOVERY),
    Step::Pass(&CONCLUDE_LICENSES),
    Step::Pass(&NIX_EVAL_CONFIG),
    Step::Pass(&CLOSURE_COMPILERS),
    Step::Pass(&STACK_COMPILER),
    Step::Pass(&NIXPKGS_HASKELL),
    Step::Pass(&NIXPKGS_HASKELL_EDGES),
    Step::Pass(&CLOSURE_MERGE),
    Step::Pass(&CLOSURE_IDENTITY),
    Step::Pass(&CLOSURE_TWIN_MERGE),
    Step::Pass(&CLOSURE_ECOSYSTEM_IDENTITY),
    Step::Pass(&CLOSURE_CONTENTS),
    Step::Pass(&CLOSURE_BACKPORT_IDENTITIES),
    Step::Pass(&CLOSURE_GRAPH_EDGES),
    Step::Pass(&CLOSURE_ROOT_HEURISTIC_WARNING),
    Step::Pass(&PASSED_OVER_INPUTS),
    Step::Point(FixedPoint::ClosureJoin),
];

/// Spec 2004 (#2040, #2077): what a `--path` scan passed over, once the
/// components are final: files a reader reads under the skipped `build`,
/// `dist`, `target` and `out` directories (C255 `directory-skipped`), and
/// inputs no reader reads (C348), as the shared walk collected them. A file
/// a component lists is read, and is never reported.
static PASSED_OVER_INPUTS: Simple = Simple {
    id: "pass:passed-over-inputs",
    reads: &[Components, Root],
    writes: &[Failures, DocumentFactsRes],
    after: &[],
    before: &[],
    run: |s| {
        // Collected in the shared walk, on a `--path` scan only (D6).
        let Some(found) = s.document_facts.get(&crate::scan_fs::passed_over::FOUND_DOC).cloned() else {
            return Ok(());
        };
        let roots = [s.root_path.clone(), std::fs::canonicalize(&s.root_path).unwrap_or_else(|_| s.root_path.clone())];
        let read: BTreeSet<String> = s
            .components
            .iter()
            .flat_map(|c| crate::scan_fs::sbom_path::emitted_source_files(&c.evidence.source_file_paths, &roots))
            .collect();
        let found = crate::scan_fs::passed_over::unread(&found, &read);
        crate::scan_fs::passed_over::warn(&found);
        s.failures.extend(crate::scan_fs::passed_over::skipped_failures(&found.skipped));
        if !found.without_reader.is_empty() {
            s.document_facts.insert(&crate::scan_fs::passed_over::INPUTS_WITHOUT_READER_DOC, found.without_reader);
        }
        Ok(())
    },
};

#[cfg(test)]
thread_local! {
    /// Passes a test appends to the built-in list on its own thread.
    pub(crate) static TEST_PASSES: std::cell::RefCell<Vec<Step<PreJoinState>>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// The list a scan runs: the built-in passes, then a test thread's.
pub(crate) fn list() -> Vec<Step<PreJoinState>> {
    #[allow(unused_mut)]
    let mut steps: Vec<Step<PreJoinState>> = PRE_JOIN_PASSES.to_vec();
    #[cfg(test)]
    TEST_PASSES.with(|extra| steps.extend(extra.borrow().iter().copied()));
    steps
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;
    use crate::scan_fs::catalog::passes::{admit, run_passes_async, AdmissionError, PassErrorKind};

    /// A state with nothing in it: offline, no deps.dev disk cache, every
    /// source enabled as the defaults enable them.
    pub(crate) fn empty() -> PreJoinState {
        let client = DepsDevClient::new(std::time::Duration::from_secs(5));
        PreJoinState {
            components: Vec::new(),
            relationships: Vec::new(),
            failures: Vec::new(),
            identity: crate::scan_fs::binary::identity::embedded(),
            root_path: PathBuf::from("/waybill-fixture-root"),
            scan_mode: scan_fs::ScanMode::Path,
            target_name: "waybill-fixture-target".to_string(),
            scan_target_kind: ScanTargetKind::default(),
            root_config: RootConfig::default(),
            closure: ClosureConfig::default(),
            offline: true,
            enrichment: EnrichmentInputs {
                cfg: EnrichConfig { deps_dev: true, clearly_defined: false, deps_dev_graph: true },
                deps_dev_client: client.clone(),
                deps_dev_source: DepsDevSource::new(client, true),
                include_declared: false,
                clearly_defined: ClearlyDefinedSource::new,
            },
            tier: TierMode::default(),
            alias_flags: Vec::new(),
            bind: BindConfig::default(),
            identifier_inputs: IdentifierInputs::default(),
            extracted_image: None,
            metadata_inputs: MetadataInputs::default(),
            supplement_path: None,
            declared_root_anchors: Vec::new(),
            non_runtime_declared_anchors: Vec::new(),
            project_discovery: ProjectDiscoveryMode::All,
            conclude_licenses: false,
            nix_eval_flags: NixEvalFlags {
                allow_ifd: false,
                eval: false,
                system: None,
                timeout_secs: None,
                ifd_policy: scan_fs::package_db::nix::eval::preflight::IfdPolicy::default(),
            },
            nixpkgs: NixpkgsConfig::default(),
            exclude_set: ExclusionSet::default(),
            nix_closure: None,
            closure_system: None,
            hackage: HackageConfig::default(),
            enrichment_degraded: None,
            m776_skips: LinkMappingSkips::default(),
            graph_added: 0,
            pkg_alias_map: waybill::binding::alias::AliasMap::new(),
            bind_source: None,
            identifiers: Vec::new(),
            user_metadata: None,
            supplement_guard: None,
            anchor_seed_candidates: Vec::new(),
            submodule_anchors: BTreeSet::new(),
            project_discovery_mode: None,
            project_discovery_dropped: None,
            nix_eval_config: None,
            closure_compilers: None,
            stack_applied: Default::default(),
            nixpkgs_haskell_summary: None,
            appended_identities: HashSet::new(),
            closure_package_set_available: false,
            closure_ecosystem_identity: None,
            closure_contents: None,
            nix_closure_status: None,
            document_facts: Default::default(),
        }
    }

    fn label<S: PassState + 'static>(step: &Step<S>) -> String {
        match step {
            Step::Pass(p) => p.id().as_str().to_string(),
            Step::Point(p) => format!("{p:?}"),
        }
    }

    fn ids(order: &[Step<PreJoinState>]) -> Vec<String> {
        order.iter().map(label).collect()
    }

    const NETWORK: [&Network; 4] =
        [&DEPS_DEV_LICENCES, &CLEARLY_DEFINED, &DEPS_DEV_GRAPH, &DEPS_DEV_LICENCES_POST_GRAPH];

    /// T010: the built-in list is admitted in exactly its order, research
    /// R1's, then (spec 1721) the closure join's, ending where part 3a's
    /// list starts.
    #[test]
    fn s1720_the_list_is_admitted_in_its_order() {
        let order = admit(&list()).unwrap();
        assert_eq!(
            ids(&order),
            [
                "pass:mark-uncontained",
                "pass:root-heuristic-warning",
                "pass:deps-dev-licences",
                "pass:clearly-defined",
                "pass:deps-dev-graph",
                "pass:enriched-dedup",
                "pass:deps-dev-licences-post-graph",
                "pass:enriched-design-source-reconcile",
                "pass:early-tier-filter",
                "pass:pkg-alias",
                "pass:bind-to-source",
                "pass:identifiers",
                "pass:user-metadata",
                "pass:supplement",
                "pass:reader-root-anchors",
                "pass:layer-digest",
                "pass:workspace-member",
                "pass:project-discovery",
                "pass:conclude-licenses",
                "pass:nix-eval-config",
                "pass:closure-compilers",
                "pass:stack-compiler",
                "pass:nixpkgs-haskell",
                "pass:nixpkgs-haskell-edges",
                "pass:closure-merge",
                "pass:closure-identity",
                "pass:closure-twin-merge",
                "pass:closure-ecosystem-identity",
                "pass:closure-contents",
                "pass:closure-backport-identities",
                "pass:closure-graph-edges",
                "pass:closure-root-heuristic-warning",
                "pass:passed-over-inputs",
                "ClosureJoin",
            ]
        );
    }

    /// T010: no pass may fail and continue (FR-010). Spec 1721 (T013,
    /// clarification 2): one pass declares a cataloger input, the closure
    /// read, at its first reader; the others read what it writes.
    #[test]
    fn s1721_no_pass_may_fail_and_one_declares_the_closure() {
        assert_eq!(PreJoinState::INPUTS, &[ReaderId::NIX_CLOSURE]);
        let mut declaring = Vec::new();
        for step in PRE_JOIN_PASSES {
            if let Step::Pass(p) = step {
                assert!(!p.may_fail(), "{} is may_fail", p.id().as_str());
                if !p.inputs().is_empty() {
                    declaring.push((p.id().as_str(), p.inputs()));
                }
            }
        }
        assert_eq!(declaring, [("pass:closure-compilers", &[ReaderId::NIX_CLOSURE][..])]);
    }

    /// Spec 1721 (T013, US2): the closure read's status, as the dispatcher
    /// decided it, recorded by the one rule (spec 1717) at the pass that
    /// declares it. Every other status records nothing.
    #[tokio::test]
    async fn s1721_the_closure_reads_status_is_recorded_where_it_is_declared() {
        use crate::scan_fs::catalog::inputs::CatalogerStatus::*;
        use crate::scan_fs::catalog::Reason;
        let order = admit(&list()).unwrap();
        let cases: [(Option<CatalogerStatus>, Option<Reason>); 5] = [
            (Some(Deselected), Some(Reason::InputDeselected)),
            (Some(Lost), Some(Reason::InputUnavailable)),
            (Some(Ran), None),
            (Some(KeptOut), None),
            (None, None),
        ];
        for (status, record) in cases {
            let mut state = empty();
            state.nix_closure_status = status;
            let mut failures = Vec::new();
            run_passes_async(&order, &mut state, &mut failures).await.unwrap();
            let got: Vec<_> = failures.iter().map(|f| (f.cataloger, f.reason, f.input)).collect();
            match record {
                None => assert!(got.is_empty(), "{status:?}: {got:?}"),
                Some(reason) => assert_eq!(
                    got,
                    [("pass:closure-compilers", reason, Some(ReaderId::NIX_CLOSURE.as_str()))],
                    "{status:?}"
                ),
            }
        }
    }

    /// Spec 1721 (T007): the async passes are exactly the six network passes
    /// that await: spec 1720's four and the join's two deps.dev passes.
    /// `closure-identity`, a network pass too, blocks instead.
    #[test]
    fn s1721_the_async_passes_are_the_six_that_await() {
        let asynchronous: Vec<&str> = PRE_JOIN_PASSES
            .iter()
            .filter_map(|s| match s {
                Step::Pass(p) if p.is_async() => Some(p.id().as_str()),
                _ => None,
            })
            .collect();
        let mut awaiting: Vec<&str> = NETWORK.iter().map(|n| n.id).collect();
        awaiting.extend([CLOSURE_ECOSYSTEM_IDENTITY.id, CLOSURE_CONTENTS.id]);
        assert_eq!(asynchronous, awaiting);
        assert!(matches!(CLOSURE_IDENTITY.run, Runner::Blocking(_)));
    }

    /// T010 (research R8): C255 names a pass by id alone, so ids are unique
    /// across every place's list.
    #[test]
    fn s1720_pass_ids_are_unique_across_every_list() {
        fn of<S: PassState + 'static>(list: &[Step<S>]) -> Vec<String> {
            list.iter()
                .filter_map(|s| match s {
                    Step::Pass(p) => Some(p.id().as_str().to_string()),
                    Step::Point(_) => None,
                })
                .collect()
        }
        let mut all = Vec::new();
        all.extend(crate::scan_fs::package_db::entry_pass_ids().into_iter().map(String::from));
        all.extend(of(crate::scan_fs::joined_entry_passes::JOINED_ENTRY_PASSES));
        all.extend(of(crate::scan_fs::component_passes::COMPONENT_PASSES));
        all.extend(of(super::super::command_passes::COMMAND_PASSES));
        all.extend(of(PRE_JOIN_PASSES));
        let mut seen = std::collections::BTreeSet::new();
        let repeated: Vec<&String> = all.iter().filter(|id| !seen.insert(id.as_str())).collect();
        assert!(repeated.is_empty(), "repeated pass ids: {repeated:?}");
        assert!(all.len() > PRE_JOIN_PASSES.len(), "control: the other lists were read");
    }

    /// T010 (moved from T007): a network pass's own `run` is never the way it
    /// runs; called anyway, it ends the scan naming itself.
    #[test]
    fn s1720_a_network_pass_never_runs_synchronously() {
        for n in NETWORK {
            let error = n.run(&mut empty()).unwrap_err();
            assert_eq!(error.kind(), PassErrorKind::Fatal);
            assert!(error.to_string().contains(n.id), "{error}");
        }
    }

    /// T010 (FR-003a), table-driven since spec 1721 (T017, R5): every switch
    /// a network pass declares is an option of `waybill [--offline] sbom
    /// scan`, with that pass's own effect. Spec 1720's enrichments are
    /// skipped by their source switches and stop requests under `--offline`;
    /// the join's three keep running under every switch and only stop
    /// asking.
    #[test]
    fn s1721_each_switch_is_an_option_of_sbom_scan_with_its_effect() {
        use clap::CommandFactory;
        use SwitchEffect::{Skips, StopsRequests};
        fn longs(cmd: &clap::Command, out: &mut std::collections::BTreeSet<String>) {
            out.extend(cmd.get_arguments().filter_map(|a| a.get_long()).map(|l| format!("--{l}")));
            for sub in cmd.get_subcommands() {
                if matches!(sub.get_name(), "sbom" | "scan") {
                    longs(sub, out);
                }
            }
        }
        let mut options = std::collections::BTreeSet::new();
        longs(&crate::Cli::command(), &mut options);
        assert!(options.contains("--path"), "control: `sbom scan`'s own options were read");
        let enrichment = |flag: &str| if flag == "--offline" { StopsRequests } else { Skips };
        let join = |_: &str| StopsRequests;
        let deps_dev = ["--offline", "--no-deps-dev", "--no-deps-dev-license", "--enrich-sources"];
        type Rule<'a> = &'a dyn Fn(&str) -> SwitchEffect;
        let table: [(&Network, Rule<'_>, Option<&[&str]>); 7] = [
            (&DEPS_DEV_LICENCES, &enrichment, None),
            (&CLEARLY_DEFINED, &enrichment, None),
            (&DEPS_DEV_GRAPH, &enrichment, None),
            (&DEPS_DEV_LICENCES_POST_GRAPH, &enrichment, None),
            (&CLOSURE_IDENTITY, &join, Some(&["--offline", "--no-hackage-lookup"])),
            (&CLOSURE_ECOSYSTEM_IDENTITY, &join, Some(&deps_dev)),
            (&CLOSURE_CONTENTS, &join, Some(&deps_dev)),
        ];
        let listed: Vec<&str> = PRE_JOIN_PASSES
            .iter()
            .filter_map(|s| match s {
                Step::Pass(p) => Some(p.id().as_str()),
                Step::Point(_) => None,
            })
            .collect();
        for (n, rule, flags) in table {
            assert!(listed.contains(&n.id), "{} is not in the list", n.id);
            assert!(n.switches.iter().any(|s| s.flag == "--offline"), "{} does not declare --offline", n.id);
            for s in n.switches {
                assert!(options.contains(s.flag), "{}: {} is not an option", n.id, s.flag);
                assert_eq!(s.effect, rule(s.flag), "{}: {}", n.id, s.flag);
            }
            if let Some(flags) = flags {
                assert_eq!(n.switches.iter().map(|s| s.flag).collect::<Vec<_>>(), flags, "{}", n.id);
            }
        }
    }

    /// A copy of `pass` with no `after`, leaked so it is `'static`.
    fn without_after(pass: &Simple) -> &'static Simple {
        Box::leak(Box::new(Simple {
            id: pass.id,
            reads: pass.reads,
            writes: pass.writes,
            after: &[],
            before: pass.before,
            run: pass.run,
        }))
    }

    /// The built-in list with `moved` first.
    fn moved_first(moved: &'static Simple) -> Vec<Step<PreJoinState>> {
        let mut steps: Vec<Step<PreJoinState>> =
            PRE_JOIN_PASSES.iter().copied().filter(|s| label(s) != moved.id).collect();
        steps.insert(0, Step::Pass(moved));
        steps
    }

    /// T010 (U1, research R8): the built-in list is already in order, so an
    /// anchor is invisible there. Listed first, each anchored pass is placed
    /// after its anchor, or the list is refused because nothing else can
    /// hold it; without the anchor it stays first.
    #[test]
    fn s1720_each_anchor_holds() {
        let anchored: [(&'static Simple, &str); 4] = [
            (&PKG_ALIAS, "pass:deps-dev-licences-post-graph"),
            (&USER_METADATA, "pass:bind-to-source"),
            (&SUPPLEMENT, "pass:user-metadata"),
            (&NIX_EVAL_CONFIG, "pass:supplement"),
        ];
        for (pass, target) in anchored {
            assert_eq!(pass.after, &[Anchor::Pass(PassId::new(target))], "{}", pass.id);
            match admit(&moved_first(pass)) {
                Ok(order) => {
                    let at = |id: &str| ids(&order).iter().position(|x| x == id).unwrap();
                    assert!(at(pass.id) > at(target), "{} admitted before {target}", pass.id);
                }
                Err(e) => assert!(matches!(e, AdmissionError::Cycle(_)), "{}: {e}", pass.id),
            }
            let loose = admit(&moved_first(without_after(pass))).unwrap();
            assert_eq!(label(&loose[0]), pass.id, "control: without its anchor it stays first");
        }
    }

    /// Spec 1721 (T007, research R6 as measured): each join pass listed just
    /// before its data predecessor. `admit` adds an edge only from an
    /// earlier-listed writer, so such a list is refused only where the
    /// predecessor is the sole writer of something the pass reads
    /// (`Unprovided`), or where an anchor contradicts it (`Cycle`).
    /// Otherwise it is admitted as listed: there the list is the data flow
    /// (spec 1704), held by `s1720_the_list_is_admitted_in_its_order`.
    #[test]
    fn s1721_a_join_pass_listed_before_its_predecessor() {
        #[derive(Debug, PartialEq)]
        enum Outcome {
            Unprovided(Resource),
            Cycle,
            AsListed,
        }
        fn listed_before(list: &[Step<PreJoinState>], pass: &str, predecessor: &str) -> Vec<Step<PreJoinState>> {
            let moved = *list.iter().find(|s| label(s) == pass).unwrap();
            let mut steps: Vec<Step<PreJoinState>> = list.iter().copied().filter(|s| label(s) != pass).collect();
            let at = steps.iter().position(|s| label(s) == predecessor).unwrap();
            steps.insert(at, moved);
            steps
        }
        fn outcome(steps: &[Step<PreJoinState>], pass: &str) -> Outcome {
            match admit(steps) {
                Err(AdmissionError::Unprovided { pass: p, resource }) if p == pass => Outcome::Unprovided(resource),
                Err(AdmissionError::Cycle(_)) => Outcome::Cycle,
                Ok(order) => {
                    assert_eq!(ids(&order), ids(steps), "{pass}: admitted, but not as listed");
                    Outcome::AsListed
                }
                Err(e) => panic!("{pass}: {e}"),
            }
        }
        use Outcome::{AsListed, Cycle, Unprovided};
        let table = [
            ("pass:closure-identity", "pass:closure-compilers", Unprovided(ClosureCompilersRes)),
            ("pass:closure-identity", "pass:nixpkgs-haskell", Unprovided(NixpkgsHaskellSummary)),
            // Milestone 1035's measured order, the one anchor in the join.
            ("pass:closure-merge", "pass:nixpkgs-haskell-edges", Cycle),
            ("pass:closure-identity", "pass:closure-merge", AsListed),
            ("pass:closure-twin-merge", "pass:closure-identity", AsListed),
            ("pass:closure-ecosystem-identity", "pass:closure-merge", Unprovided(AppendedIdentities)),
            ("pass:closure-ecosystem-identity", "pass:closure-twin-merge", AsListed),
            ("pass:closure-contents", "pass:closure-ecosystem-identity", AsListed),
            ("pass:closure-backport-identities", "pass:closure-contents", AsListed),
            ("pass:closure-graph-edges", "pass:closure-backport-identities", AsListed),
            ("pass:closure-root-heuristic-warning", "pass:closure-merge", AsListed),
        ];
        for (pass, predecessor, want) in table {
            assert_eq!(outcome(&listed_before(PRE_JOIN_PASSES, pass, predecessor), pass), want, "{pass} before {predecessor}");
        }
        // Control: without its anchor, the merge is admitted before the
        // Haskell pass it must follow.
        assert_eq!(CLOSURE_MERGE.after, &[Anchor::Pass(PassId::new("pass:nixpkgs-haskell-edges"))]);
        let loose: Vec<Step<PreJoinState>> = PRE_JOIN_PASSES
            .iter()
            .map(|s| if label(s) == CLOSURE_MERGE.id { Step::Pass(without_after(&CLOSURE_MERGE)) } else { *s })
            .collect();
        let steps = listed_before(&loose, CLOSURE_MERGE.id, "pass:nixpkgs-haskell-edges");
        assert_eq!(outcome(&steps, CLOSURE_MERGE.id), AsListed, "control: the anchor is what refuses it");
    }

    #[tokio::test]
    async fn s1720_an_empty_state_runs_the_whole_list() {
        let order = admit(&list()).unwrap();
        let mut state = empty();
        let mut failures = Vec::new();
        run_passes_async(&order, &mut state, &mut failures).await.unwrap();
        assert!(failures.is_empty());
        assert!(state.user_metadata.is_some(), "pass:user-metadata did not run");
    }

    // ---- Spec 1721 T016 (US3): the join's deps.dev passes ask as the base did ----

    /// A fixture closure under `tests/fixtures`, classified as
    /// `closure::resolve` classifies one.
    fn classified(fixture: &str) -> ClassifiedClosure {
        use crate::scan_fs::package_db::nix::closure::{classify::classify, derivation::RawClosure, emit, graph};
        let json = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(fixture))
            .unwrap();
        let raw = RawClosure::parse(&json).unwrap();
        let roles = classify(&raw);
        let graph = graph::project(&raw, &emit::emitted_drv_keys(&raw, &roles));
        ClassifiedClosure {
            runtime: None,
            attribute: "default".into(),
            raw,
            roles,
            graph_admitted: Default::default(),
            graph_admission: Default::default(),
            read_outcome: Default::default(),
            graph,
            identifiers: Default::default(),
            licenses: Default::default(),
            degraded_licenses: None,
            license_coverage: Default::default(),
        }
    }

    /// The two passes that confirm identities with deps.dev ask it only when
    /// it is enabled and the scan is online, as the base's
    /// `(enrich_cfg.deps_dev && !offline).then_some(&deps_dev_source)` did.
    /// Under either switch they still run and record (R5: the switches stop
    /// requests, never the pass). Each case has its own mock, answering 404
    /// to everything, and no disk cache. The closures are milestone 1366's
    /// and 1378's fixtures; the contents pass reads a store holding the
    /// fixture's Go program, its one askable member, through
    /// `NIX_STORE_DIR` as a scan does. Positive control: the enabled online
    /// case of each asks at least once.
    #[test]
    fn s1721_the_join_confirmation_passes_ask_only_when_enabled_and_online() {
        use crate::scan_fs::binary::embedded::fixtures;
        use wiremock::{matchers::any, Mock, MockServer, ResponseTemplate};
        let store = tempfile::tempdir().unwrap();
        let bin = store.path().join("h0-waybill-fixture-app-1.2.3/bin");
        std::fs::create_dir_all(&bin).unwrap();
        let program = fixtures::go_binary(
            "example.test/waybill-fixture-app",
            "(devel)",
            &[("example.test/waybill-fixture-goa", "v1.0.0")],
        );
        std::fs::write(bin.join("app"), program).unwrap();
        let mut env = crate::testing::EnvGuard::acquire();
        env.set("NIX_STORE_DIR", store.path());
        let ran = |id: &str, s: &PreJoinState| match id {
            "pass:closure-ecosystem-identity" => s.closure_ecosystem_identity.is_some(),
            _ => s.closure_contents.is_some(),
        };
        // The base passed no source unless both held, which each pass
        // records as `disabled`: an offline source would ask nothing either,
        // and would not say so.
        let given_no_source = |id: &str, s: &PreJoinState| match id {
            "pass:closure-ecosystem-identity" => {
                use crate::scan_fs::package_db::nix::closure::ecosystem_identity::UncheckedReason;
                s.closure_ecosystem_identity.as_ref().and_then(|r| r.reason) == Some(UncheckedReason::Disabled)
            }
            _ => {
                use crate::scan_fs::package_db::nix::closure::contents::ANN_BINARY_IDENTITY;
                let app = s.components.iter().find(|c| c.name == "waybill-fixture-app").unwrap();
                let identity: serde_json::Value =
                    serde_json::from_str(app.extra_annotations[ANN_BINARY_IDENTITY].as_str().unwrap()).unwrap();
                identity["reason"] == "disabled"
            }
        };
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        runtime.block_on(async {
            for (pass, fixture) in [
                (&CLOSURE_ECOSYSTEM_IDENTITY, "nix_closure_ecosystem/closure.json"),
                (&CLOSURE_CONTENTS, "nix_closure_contents/app.json"),
            ] {
                for (deps_dev, offline, asks) in [(true, false, true), (true, true, false), (false, false, false)] {
                    let server = MockServer::start().await;
                    Mock::given(any()).respond_with(ResponseTemplate::new(404)).mount(&server).await;
                    let client = DepsDevClient::new(std::time::Duration::from_secs(5))
                        .with_base_url(format!("{}/v3", server.uri()));
                    let mut s = empty();
                    s.offline = offline;
                    s.enrichment.cfg.deps_dev = deps_dev;
                    s.enrichment.deps_dev_source =
                        DepsDevSource::new(client, offline).with_batch(true).with_disk_cache(false, None);
                    s.nix_closure = Some(Ok(classified(fixture)));
                    closure_merge(&mut s).unwrap();
                    pass.run_async(&mut s).await.unwrap();
                    let requests = server.received_requests().await.unwrap_or_default().len();
                    let case = format!("{} deps.dev {deps_dev}, offline {offline}: {requests} requests", pass.id);
                    assert_eq!(requests > 0, asks, "{case}");
                    assert!(ran(pass.id, &s), "{case}: the pass did not run");
                    assert_eq!(given_no_source(pass.id, &s), !asks, "{case}");
                }
            }
        });
    }

    // ---- T015 (US2): the fatal passes end the scan as the base did ----

    /// The error the base binary printed for `site`
    /// (`tests/fixtures/pre_join_passes/<site>.stderr.txt`), without
    /// `Error: `, with `<inputs>` as `inputs`.
    fn base_error(site: &str, inputs: &std::path::Path) -> String {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/pre_join_passes")
            .join(format!("{site}.stderr.txt"));
        let text = std::fs::read_to_string(path).unwrap();
        text.replacen("Error: ", "", 1).replace("<inputs>", inputs.to_str().unwrap())
    }

    /// What `main` prints for the error after `Error: `, empty lines
    /// dropped as the baseline drops them, and any backtrace cut.
    fn rendered(error: PassError) -> String {
        assert_eq!(error.kind(), PassErrorKind::Fatal);
        let debug = format!("{:?}", error.into_anyhow());
        let debug = debug.split("\n\nStack backtrace:").next().unwrap();
        debug.lines().filter(|l| !l.trim().is_empty()).collect::<Vec<_>>().join("\n") + "\n"
    }

    fn alias(raw: &str) -> waybill::binding::alias::PurlAlias {
        waybill::binding::alias::parse_pkg_alias(raw).unwrap()
    }

    /// FR-005: each fatal pass, over a state built as the T002 site's
    /// invocation builds it, returns the error the base printed, cause chain
    /// included. The interleaving site reads the process's own argv, so the
    /// binary test (`tests/pre_join_passes.rs`) is its only check.
    #[test]
    fn s1720_each_fatal_pass_ends_with_the_base_error() {
        let inputs = tempfile::tempdir().unwrap();
        let dir = inputs.path();
        std::fs::write(
            dir.join("dangling.cdx.json"),
            r#"{"bomFormat":"CycloneDX","specVersion":"1.6","components":[{"bom-ref":"a","type":"library","name":"waybill-fixture-x","version":"1","purl":"pkg:generic/waybill-fixture-x@1"}],"dependencies":[{"ref":"a","dependsOn":["pkg:generic/waybill-fixture-ghost@9"]}]}"#,
        )
        .unwrap();
        type Build = Box<dyn Fn(&mut PreJoinState)>;
        let cases: [(&str, &Simple, Build); 7] = [
            ("pkg-alias-conflict", &PKG_ALIAS, Box::new(|s: &mut PreJoinState| {
                s.alias_flags = vec![
                    alias("pkg:generic/waybill-fixture-a@1=pkg:cargo/waybill-fixture-b@1"),
                    alias("pkg:generic/waybill-fixture-a@1=pkg:cargo/waybill-fixture-c@1"),
                ];
            })),
            ("bind-to-source-missing", &BIND_TO_SOURCE, Box::new(|s: &mut PreJoinState| {
                s.bind.source = Some(s.root_path.join("none.cdx.json"));
            })),
            ("metadata-file-missing", &USER_METADATA, Box::new(|s: &mut PreJoinState| {
                s.metadata_inputs.metadata_file = Some(s.root_path.join("none.json"));
            })),
            ("metadata-merge-error", &USER_METADATA, Box::new(|s: &mut PreJoinState| {
                s.metadata_inputs.creator = vec!["Bot: rogue".to_string()];
            })),
            ("supplement-missing", &SUPPLEMENT, Box::new(|s: &mut PreJoinState| {
                s.supplement_path = Some(s.root_path.join("none.cdx.json"));
            })),
            ("supplement-merge-error", &SUPPLEMENT, Box::new(|s: &mut PreJoinState| {
                s.supplement_path = Some(s.root_path.join("dangling.cdx.json"));
            })),
            ("nix-eval-system-bad", &NIX_EVAL_CONFIG, Box::new(|s: &mut PreJoinState| {
                s.nix_eval_flags.eval = true;
                s.nix_eval_flags.system = Some("bogus".to_string());
            })),
        ];
        for (site, pass, build) in cases {
            let mut state = empty();
            // The inputs directory stands where the binary test's was.
            state.root_path = dir.to_path_buf();
            build(&mut state);
            let error = pass.run(&mut state).unwrap_err();
            assert_eq!(rendered(error), base_error(site, dir), "{site}");
        }
    }

    /// FR-005: a pass after a fatal one does not run.
    #[tokio::test]
    async fn s1720_nothing_runs_after_a_fatal_pass() {
        static MARKER: Simple = Simple {
            id: "pass:test-marker",
            reads: &[],
            writes: &[GraphAdded],
            after: &[],
            before: &[],
            run: |s| {
                s.graph_added = 99;
                Ok(())
            },
        };
        let mut state = empty();
        state.alias_flags = vec![
            alias("pkg:generic/waybill-fixture-a@1=pkg:cargo/waybill-fixture-b@1"),
            alias("pkg:generic/waybill-fixture-a@1=pkg:cargo/waybill-fixture-c@1"),
        ];
        let mut failures = Vec::new();
        let order = [Step::Pass(&PKG_ALIAS as &dyn Pass<PreJoinState>), Step::Pass(&MARKER)];
        let error = run_passes_async(&order, &mut state, &mut failures).await.unwrap_err();
        assert_eq!(error.kind(), PassErrorKind::Fatal);
        assert_eq!(state.graph_added, 0, "a pass after the fatal one ran");
        assert!(failures.is_empty());
        let mut control = empty();
        run_passes_async(&order, &mut control, &mut failures).await.unwrap();
        assert_eq!(control.graph_added, 99, "control: the marker runs when nothing fails");
    }

    /// FR-006: the supplement pass installs its thread-local state on this
    /// thread and hands the guard to the state; dropping the state clears
    /// it, as the early return always has. Spec 1722: the reader-anchor pass
    /// writes the anchors into the document facts instead.
    #[test]
    fn s1720_the_guards_live_in_the_state() {
        let inputs = tempfile::tempdir().unwrap();
        let path = inputs.path().join("supplement.cdx.json");
        std::fs::write(
            &path,
            r#"{"bomFormat":"CycloneDX","specVersion":"1.6","services":[{"bom-ref":"waybill-fixture-svc","name":"waybill-fixture-service"}]}"#,
        )
        .unwrap();
        let mut state = empty();
        state.supplement_path = Some(path);
        state.declared_root_anchors = vec!["pkg:generic/waybill-fixture-anchor@1".to_string()];
        assert!(crate::supplement::current_services().is_none(), "control: nothing installed yet");
        SUPPLEMENT.run(&mut state).unwrap();
        READER_ROOT_ANCHORS.run(&mut state).unwrap();
        assert!(state.supplement_guard.is_some());
        assert_eq!(crate::supplement::current_services().map(|s| s.len()), Some(1));
        assert_eq!(
            state.document_facts.get(&crate::supplement::READER_ROOT_ANCHORS_DOC),
            Some(&vec!["pkg:generic/waybill-fixture-anchor@1".to_string()])
        );
        assert!(crate::supplement::root_anchors(&state.document_facts).contains(&"pkg:generic/waybill-fixture-anchor@1".to_string()));
        drop(state);
        assert!(crate::supplement::current_services().is_none(), "the supplement's state outlived its guard");
    }

    // ---- T016 (US2, SC-004): the network passes against mock servers ----

    use wiremock::matchers::{method, path, path_regex};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    thread_local! {
        /// Where `cd_mock` points ClearlyDefined; a `fn` pointer cannot
        /// capture it.
        static CD_URL: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) };
    }

    /// ClearlyDefined at the test's mock, with no disk cache.
    fn cd_mock(offline: bool) -> ClearlyDefinedSource {
        CD_URL.with(|u| {
            ClearlyDefinedSource::with_parts(
                crate::enrich::clearly_defined_client::ClearlyDefinedClient::with_base_url(
                    std::time::Duration::from_secs(5),
                    &u.borrow(),
                ),
                offline,
                crate::enrich::clearly_defined_disk_cache::CdDiskCache::disabled(),
            )
        })
    }

    const FIXTURE_A: &str = "pkg:maven/org.waybill/fixture-a@1.0.0";

    struct Servers {
        deps_dev: MockServer,
        clearly_defined: MockServer,
    }

    /// deps.dev answers the batch with MIT for anything and the graph with
    /// `graph_dep` as a dependency of fixture-a (or none); ClearlyDefined
    /// answers anything.
    async fn servers(graph_dep: bool) -> Servers {
        let deps_dev = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v3alpha/versionbatch"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "responses": [
                    {"request": {"versionKey": {"system": "MAVEN", "name": "org.waybill:fixture-a", "version": "1.0.0"}},
                     "version": {"licenses": ["MIT"], "links": []}},
                    {"request": {"versionKey": {"system": "MAVEN", "name": "org.waybill:fixture-b", "version": "2.0.0"}},
                     "version": {"licenses": ["MIT"], "links": []}},
                ],
                "nextPageToken": "",
            })))
            .mount(&deps_dev)
            .await;
        let mut nodes = vec![serde_json::json!({"versionKey": {"system": "MAVEN", "name": "org.waybill:fixture-a", "version": "1.0.0"}, "relation": "SELF"})];
        let mut edges = Vec::new();
        if graph_dep {
            nodes.push(serde_json::json!({"versionKey": {"system": "MAVEN", "name": "org.waybill:fixture-b", "version": "2.0.0"}, "relation": "DIRECT"}));
            edges.push(serde_json::json!({"fromNode": 0, "toNode": 1, "requirement": "2.0.0"}));
        }
        Mock::given(method("GET"))
            .and(path_regex(r"^/v3/systems/maven/packages/.+:dependencies$"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({"nodes": nodes, "edges": edges})))
            .mount(&deps_dev)
            .await;
        let clearly_defined = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({})))
            .mount(&clearly_defined)
            .await;
        Mock::given(method("GET"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({"licensed": {"declared": "MIT"}})))
            .mount(&clearly_defined)
            .await;
        CD_URL.with(|u| *u.borrow_mut() = clearly_defined.uri());
        Servers { deps_dev, clearly_defined }
    }

    /// A state over fixture-a, online, with every client at the mocks.
    fn state_at(servers: &Servers, cfg: EnrichConfig, offline: bool) -> PreJoinState {
        let client = DepsDevClient::new(std::time::Duration::from_secs(5))
            .with_base_url(format!("{}/v3", servers.deps_dev.uri()));
        let mut s = empty();
        s.offline = offline;
        s.components = vec![crate::enrich::depsdev_source::tests::make_component(FIXTURE_A)];
        s.enrichment = EnrichmentInputs {
            cfg,
            deps_dev_client: client.clone(),
            deps_dev_source: DepsDevSource::new(client, offline).with_batch(true),
            include_declared: true,
            clearly_defined: cd_mock,
        };
        s
    }

    /// The requests a server received since `seen`, as a sorted set of
    /// `METHOD path`; and the new count.
    async fn since(server: &MockServer, seen: usize) -> (Vec<String>, usize) {
        let all = server.received_requests().await.unwrap_or_default();
        let mut new: Vec<String> = all[seen..].iter().map(|r| format!("{} {}", r.method, r.url.path())).collect();
        new.sort();
        new.dedup();
        (new, all.len())
    }

    /// Runs the network passes, with the dedup between graph and post-graph
    /// as in the list, and returns each pass's requests to each server.
    async fn run_network(s: &mut PreJoinState, servers: &Servers) -> Vec<(&'static str, Vec<String>, Vec<String>)> {
        let steps: [&dyn Pass<PreJoinState>; 5] =
            [&DEPS_DEV_LICENCES, &CLEARLY_DEFINED, &DEPS_DEV_GRAPH, &ENRICHED_DEDUP, &DEPS_DEV_LICENCES_POST_GRAPH];
        let (mut dd, mut cd) = (0, 0);
        let mut out = Vec::new();
        for pass in steps {
            pass.run_async(s).await.unwrap();
            let (dd_new, dd_n) = since(&servers.deps_dev, dd).await;
            let (cd_new, cd_n) = since(&servers.clearly_defined, cd).await;
            (dd, cd) = (dd_n, cd_n);
            out.push((pass.id().as_str(), dd_new, cd_new));
        }
        out
    }

    const DEFAULTS: EnrichConfig = EnrichConfig { deps_dev: true, clearly_defined: false, deps_dev_graph: true };
    const BATCH: &str = "POST /v3alpha/versionbatch";
    const GRAPH_A: &str = "GET /v3/systems/maven/packages/org.waybill%3Afixture-a/versions/1.0.0:dependencies";

    /// SC-004, the defaults: deps.dev licences and graph ask; ClearlyDefined
    /// is off (#930); the post-graph pass asks for what the graph added.
    #[tokio::test]
    async fn s1720_the_network_passes_ask_as_the_defaults_say() {
        let servers = servers(true).await;
        let mut s = state_at(&servers, DEFAULTS, false);
        let got = run_network(&mut s, &servers).await;
        let none: Vec<String> = Vec::new();
        assert_eq!(got[0], ("pass:deps-dev-licences", vec![BATCH.to_string()], none.clone()));
        assert_eq!(got[1], ("pass:clearly-defined", none.clone(), none.clone()));
        assert_eq!(got[2].1, vec![GRAPH_A.to_string()], "{got:?}");
        assert_eq!(s.graph_added, 1, "the graph added fixture-b");
        assert_eq!(got[4], ("pass:deps-dev-licences-post-graph", vec![BATCH.to_string()], none));
        assert!(s.components.iter().all(|c| !c.licenses.is_empty()), "control: the mock's licences arrived");
    }

    /// SC-004: ClearlyDefined asks when enabled; with a graph that adds
    /// nothing, the post-graph pass asks nothing (#877).
    #[tokio::test]
    async fn s1720_clearly_defined_on_and_a_graph_that_adds_nothing() {
        let servers = servers(false).await;
        let mut s = state_at(&servers, EnrichConfig { clearly_defined: true, ..DEFAULTS }, false);
        let got = run_network(&mut s, &servers).await;
        assert!(!got[1].2.is_empty(), "ClearlyDefined asked nothing: {got:?}");
        assert_eq!(s.graph_added, 0);
        assert!(got[4].1.is_empty() && got[4].2.is_empty(), "the post-graph pass asked: {got:?}");
    }

    /// SC-004: under `--offline`, and with every source switched off,
    /// neither server is asked anything.
    #[tokio::test]
    async fn s1720_offline_or_switched_off_asks_nothing() {
        for (cfg, offline) in [
            (EnrichConfig { clearly_defined: true, ..DEFAULTS }, true),
            (EnrichConfig { deps_dev: false, clearly_defined: false, deps_dev_graph: false }, false),
        ] {
            let servers = servers(true).await;
            let mut s = state_at(&servers, cfg, offline);
            let got = run_network(&mut s, &servers).await;
            assert!(got.iter().all(|(_, dd, cd)| dd.is_empty() && cd.is_empty()), "{cfg:?} offline={offline}: {got:?}");
        }
    }
}
