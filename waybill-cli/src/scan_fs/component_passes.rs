//! Spec 1717 (#1483 item 5, part 2a): the scan's outer function's components
//! stage, as declared passes.
//!
//! Contract: `specs/1717-outer-pass-hooks/contracts/component-passes.md`.
//!
//! The stage runs after the conversion from entries to components, over
//! [`ComponentPassState`], at [`Place::Components`]. Each pass wraps the
//! function the outer function called, in the base commit's order
//! (`measurements/steps.md`, research R1). Every pass reads or writes the
//! components or their relationships, so the list is the data flow and
//! admission keeps its order (research R7).

use std::collections::BTreeMap;
use std::path::PathBuf;

use waybill_common::resolution::{Relationship, ResolvedComponent};

use super::catalog::inputs::{input_state, Availability, CatalogerStatus, Input};
use super::catalog::passes::{Pass, PassError, PassId, PassState, Place, Resource, Step};
use super::catalog::CatalogerId;
use super::package_db;
use super::walk_registry::ReaderId;
use super::{cmake_fetch_attach, cmake_link_attach, cmake_search_pair, declared_attach, ScanMode};

/// What the components stage reads and writes. The outer function moves its
/// locals in before the list runs and takes them back after.
pub(crate) struct ComponentPassState {
    pub(crate) components: Vec<ResolvedComponent>,
    /// Spec 1961: cryptographic assets, beside the components; the provider
    /// pass resolves their providers to components.
    pub(crate) crypto_assets: Vec<waybill_common::crypto::CryptoAsset>,
    pub(crate) relationships: Vec<Relationship>,
    pub(crate) root: PathBuf,
    pub(crate) scan_mode: ScanMode,
    pub(crate) submodule_dirs: package_db::git_submodule::SubmoduleDirs,
    pub(crate) cmake_links: Vec<package_db::cmake::links::LinkDeclaration>,
    pub(crate) cmake_compile_edges: Vec<(PathBuf, String)>,
    /// Spec 1723: the scan's document facts, which the owner-edge pass edits
    /// (C246's compile-edge counts).
    pub(crate) document_facts: crate::scan_fs::catalog::facts::DocumentFacts,
    pub(crate) search_pairings: Vec<cmake_search_pair::Pairing>,
    pub(crate) search_rewrites: cmake_search_pair::SearchRewrites,
    /// `pants_go`'s BUILD files, `None` when it returned none.
    pub(crate) pants_go_build_files: Option<Vec<PathBuf>>,
    pub(crate) root_anchors: Vec<String>,
    pub(crate) non_runtime_root_anchors: Vec<String>,
    /// Spec 1973: the root inputs of flakes no project owns, from
    /// `pass:nix-flake-inputs` (before de-duplication) for `pass:root-anchors`.
    pub(crate) flake_root_anchors: Vec<waybill_common::types::purl::Purl>,
    /// What became of each cataloger in this scan's dispatch (empty when
    /// nothing was dispatched).
    pub(crate) statuses: BTreeMap<CatalogerId, CatalogerStatus>,
    /// Spec 1967: the scan's identity catalog, whose CPE data the CPE pass reads.
    pub(crate) identity: &'static crate::scan_fs::binary::identity::IdentityCatalog,
}

impl PassState for ComponentPassState {
    const PLACE: Place = Place::Components;
    const START: &'static [Resource] = &[
        Resource::Components,
        Resource::CryptoAssets,
        Resource::Relationships,
        Resource::Root,
        Resource::ScanMode,
        Resource::SubmoduleDirs,
        Resource::CmakeLinks,
        Resource::DocumentFacts,
        Resource::PantsGoBuildFiles,
        Resource::IdentityCatalog,
    ];
    const INPUTS: &'static [CatalogerId] = &[ReaderId::PANTS_GO];
    /// No component pass may fail (FR-009, `measurements/steps.md`): none
    /// returns an error, so nothing is ever saved or restored.
    type Saved = ();
    fn save(&self, _writes: &[Resource]) -> Self::Saved {}
    fn restore(&mut self, _saved: Self::Saved) {}
    fn status(&self, producer: CatalogerId) -> Option<CatalogerStatus> {
        self.statuses.get(&producer).copied()
    }
}

/// A pass whose declarations are constants and whose body is a function.
struct Simple {
    id: &'static str,
    reads: &'static [Resource],
    writes: &'static [Resource],
    run: fn(&mut ComponentPassState),
}

impl Pass<ComponentPassState> for Simple {
    fn id(&self) -> PassId {
        PassId::new(self.id)
    }
    fn reads(&self) -> &'static [Resource] {
        self.reads
    }
    fn writes(&self) -> &'static [Resource] {
        self.writes
    }
    fn run(&self, state: &mut ComponentPassState) -> Result<(), PassError> {
        (self.run)(state);
        Ok(())
    }
}

use Resource::{
    CmakeLinks, Components, DocumentFacts, FlakeRootAnchors, PantsGoBuildFiles, Relationships, Root, RootAnchors,
    SearchPairing, SubmoduleDirs,
};

/// Feature 008 US2 (G6): cache-ZIP Go components the BuildInfo does not
/// confirm are dropped.
static GO_CACHE_ZIP_FILTER: Simple = Simple {
    id: "pass:go-cache-zip-filter",
    reads: &[Components],
    writes: &[Components],
    run: |s| super::apply_go_cache_zip_filter(&mut s.components),
};

/// Milestone 925 FR-007: flake inputs attach to the project that builds
/// with them, before the scope rewrite types those edges. Spec 1973: by the
/// owner index, and the root inputs of a flake no project owns go to the
/// subject through `pass:root-anchors`. Before de-duplication, while each
/// input still has one lock path.
static NIX_FLAKE_INPUTS: Simple = Simple {
    id: "pass:nix-flake-inputs",
    reads: &[Components, Relationships, SubmoduleDirs, Root, Resource::ScanMode],
    writes: &[Relationships, FlakeRootAnchors],
    run: |s| {
        s.flake_root_anchors = crate::scan_fs::flake_attach::attach_inputs_to_projects(
            &s.components,
            &mut s.relationships,
            &s.root,
            s.scan_mode,
            &s.submodule_dirs,
        );
    },
};

/// Spec 1614: a CMake package search for something already present is not
/// a second component. Before dedup, one entry per call site.
static CMAKE_SEARCH_PAIR: Simple = Simple {
    id: "pass:cmake-search-pair",
    reads: &[Components, SubmoduleDirs, DocumentFacts],
    writes: &[Components, SearchPairing, DocumentFacts],
    run: |s| {
        let (pairings, rewrites) =
            cmake_search_pair::pair(
                &mut s.components,
                &s.submodule_dirs,
                s.document_facts.get_mut(&package_db::cmake::searches::FIND_COVERAGE_DOC),
            );
        s.search_pairings = pairings;
        s.search_rewrites = rewrites;
    },
};

/// Spec 1618 (research R10): the vendored signal only submodules give.
static CMAKE_MARK_VENDORED: Simple = Simple {
    id: "pass:cmake-mark-vendored",
    reads: &[Components, SubmoduleDirs, Root],
    writes: &[Components],
    run: |s| package_db::cmake::projects::mark_vendored(&mut s.components, &s.submodule_dirs, &s.root),
};

/// Spec 2000 (#1585): a main module inside a git submodule is not a root
/// candidate.
static MARK_IN_SUBMODULE: Simple = Simple {
    id: "pass:mark-in-submodule",
    reads: &[Components, SubmoduleDirs, Root, Resource::ScanMode],
    writes: &[Components],
    run: |s| crate::generate::root_selector::mark_in_submodule(&mut s.components, &s.submodule_dirs, &s.root, s.scan_mode),
};

/// The owner-edge block (research R2): declared, fetch, compile, link and
/// search-pair edges, project enclosure, and the scopes they decide. One
/// pass: its steps share one owner index and a snapshot taken before the
/// first edge, so their order is data flow inside it.
static OWNER_EDGES: Simple = Simple {
    id: "pass:owner-edges",
    reads: &[Components, Relationships, SubmoduleDirs, Root, Resource::ScanMode, CmakeLinks, SearchPairing, DocumentFacts],
    writes: &[Components, Relationships, DocumentFacts],
    run: owner_edges,
};

fn owner_edges(s: &mut ComponentPassState) {
    let root = s.root.as_path();
    let targeted_before = cmake_link_attach::depended_on(&s.components, &s.relationships);
    let index = declared_attach::OwnerIndex::build(&s.components, &s.submodule_dirs, root, s.scan_mode);
    let declared = declared_attach::attach(&s.components, &s.relationships, &index, root);
    s.relationships.extend(declared.edges);
    // Spec 1538 (research R6): a CMake fetch is a dependency of the project
    // whose tree declares it, by the same owner rule.
    let fetches = cmake_fetch_attach::attach(&s.components, &s.relationships, &index, root);
    s.relationships.extend(fetches.edges);
    // Spec 1653 US3 (FR-009), spec 1673 US1: what a build's own units
    // compiled against, deduplicated against the edges above.
    let compiled = cmake_fetch_attach::attach_compile(
        &s.components,
        &s.relationships,
        &s.cmake_compile_edges,
        &s.search_rewrites,
        &index,
        root,
    );
    s.relationships.extend(compiled.edges);
    // C246 `compile-edges` is the edges compile evidence supports, known
    // only once owners are resolved here (#1717 review).
    if let Some(cov) = s.document_facts.get_mut(&package_db::cmake::build_tree::BUILD_TREE_COVERAGE_DOC) {
        if let Ok(mut v) = serde_json::from_str::<serde_json::Value>(cov) {
            v["compile-edges"] = serde_json::json!(compiled.supported);
            v["compile-edges-dropped"] = serde_json::json!(compiled.dropped);
            *cov = v.to_string();
        }
    }
    // Spec 1543 (#1602): a vendored library linked by link directory is a
    // dependency of the project that links it.
    let links = cmake_link_attach::attach(&s.components, &s.relationships, &s.cmake_links, &index, root);
    s.relationships.extend(links.attached.edges);
    // Spec 1614: a paired search is a dependency of its project.
    let paired = cmake_search_pair::attach(&s.relationships, &s.search_pairings, &index, root);
    s.relationships.extend(paired.edges);
    // Spec 1618 (#1616) FR-006: every in-tree project is reached.
    let enclosed = cmake_search_pair::enclose_projects(&s.components, &s.relationships, &paired.root_anchors, &index, root);
    s.relationships.extend(enclosed.edges);
    let scopes =
        cmake_search_pair::record_scopes(&s.components, &s.search_pairings, &links.linked, &links.conditional, &targeted_before);
    let mut link_conditional = links.conditional;
    link_conditional.retain(|purl, _| !scopes.required.contains(purl));
    cmake_link_attach::apply_scope(&mut s.components, &link_conditional);
    cmake_search_pair::apply_scope(&mut s.components, &scopes);
}

/// Spec 1976 (#2020): cargo scopes derived from every workspace member over
/// typed edges, with each walk kept on its own lockfile's edges (research
/// R5, R6). Before edge typing, which reads these scopes.
static CARGO_SCOPES: Simple = Simple {
    id: "pass:cargo-scopes",
    reads: &[Components, Relationships, DocumentFacts],
    writes: &[Components],
    run: |s| {
        // Spec 1976 (#2021): the applied `--cargo-build-args`, from C338.
        let configured = s
            .document_facts
            .get(&super::package_db::cargo::configured::CONFIGURATIONS_DOC)
            .map(|c| c.configured_roots())
            .unwrap_or_default();
        crate::resolve::cargo_scope::apply_whole_document(&mut s.components, &s.relationships, &configured)
    },
};

/// Milestone 052: `DependsOn` edges typed by the target's scope.
static LIFECYCLE_SCOPE_EDGES: Simple = Simple {
    id: "pass:lifecycle-scope-edges",
    reads: &[Components, Relationships],
    writes: &[Relationships],
    run: |s| super::apply_lifecycle_scope_to_edges(&s.components, &mut s.relationships),
};

static DEDUPLICATE: Simple = Simple {
    id: "pass:deduplicate",
    reads: &[Components],
    writes: &[Components],
    run: |s| s.components = super::deduplicate(std::mem::take(&mut s.components)),
};

/// Milestone 191: design-tier and source-tier reconciliation, right after
/// dedup.
static DESIGN_SOURCE_RECONCILE: Simple = Simple {
    id: "pass:design-source-reconcile",
    reads: &[Components, Relationships],
    writes: &[Components, Relationships],
    run: |s| {
        s.components = crate::resolve::reconciler::reconcile_design_source_tiers(
            std::mem::take(&mut s.components),
            &mut s.relationships,
        );
    },
};

/// Milestone 226: Pants Go targets annotate the Go components they build.
/// It reads `pants_go`'s BUILD files (spec 1717 FR-005).
struct PantsGoEnrich;

static PANTS_GO_ENRICH: PantsGoEnrich = PantsGoEnrich;

impl Pass<ComponentPassState> for PantsGoEnrich {
    fn id(&self) -> PassId {
        PassId::new("pass:pants-go-enrich")
    }
    fn reads(&self) -> &'static [Resource] {
        &[Components, Root, PantsGoBuildFiles]
    }
    fn writes(&self) -> &'static [Resource] {
        &[Components]
    }
    fn inputs(&self) -> &'static [CatalogerId] {
        &[ReaderId::PANTS_GO]
    }
    /// Spec 1717 (#1889): the input by the rule catalogers follow. A
    /// deselected or lost `pants_go` is unavailable, and nothing is
    /// annotated; `run_passes` has already recorded it.
    fn run(&self, s: &mut ComponentPassState) -> Result<(), PassError> {
        let (availability, _) = input_state(s.status(ReaderId::PANTS_GO));
        let input = match (availability, s.pants_go_build_files.as_ref()) {
            (Availability::Unavailable, _) => Input::Unavailable,
            (Availability::Readable, Some(files)) => Input::Present(files),
            (Availability::Readable, None) => Input::NotProduced,
        };
        package_db::pants_go::enrich(&s.root, &mut s.components, &input);
        Ok(())
    }
}

/// Milestone 148: one sorted `source-files` union per PURL.
static SOURCE_FILES_UNION: Simple = Simple {
    id: "pass:source-files-union",
    reads: &[Components],
    writes: &[Components],
    run: |s| crate::resolve::deduplicator::canonicalize_source_files_by_purl(&mut s.components),
};

/// Spec 1961 (research R7): each crypto asset's providers, on the merged
/// components (after de-duplication and the source-files union, so every
/// manifest and binary path is on its component).
static CRYPTO_PROVIDERS: Simple = Simple {
    id: "pass:crypto-providers",
    reads: &[Components, Resource::CryptoAssets, Root, DocumentFacts],
    writes: &[Resource::CryptoAssets, DocumentFacts],
    run: |s| {
        if s.crypto_assets.is_empty() {
            return;
        }
        let unresolved = crate::scan_fs::package_db::go_crypto::providers::resolve(&mut s.crypto_assets, &s.components, &s.root);
        // C331: the occurrences with no provider.
        if let Some(coverage) = s.document_facts.get_mut(&crate::scan_fs::package_db::go_crypto::COVERAGE_DOC) {
            coverage.providers_unresolved += unresolved;
        }
    },
};

/// CPEs on the merged set.
static CPE_SYNTHESIS: Simple = Simple {
    id: "pass:cpe-synthesis",
    reads: &[Components, Resource::IdentityCatalog],
    writes: &[Components],
    run: |s| {
        let catalog = s.identity;
        for c in s.components.iter_mut() {
            c.cpes = crate::generate::cpe::synthesize_cpes(c, catalog);
        }
    },
};

/// Milestone 127 FR-012: a Maven main module matching the JAR walker's
/// coordinate suppresses it.
static SCAN_TARGET_COORD: Simple = Simple {
    id: "pass:scan-target-coord",
    reads: &[Components, DocumentFacts],
    writes: &[DocumentFacts],
    run: |s| {
        let coord = s.document_facts.remove(&package_db::maven::SCAN_TARGET_COORD_DOC);
        if let Some(kept) = super::maybe_suppress_scan_target_coord(&s.components, coord) {
            s.document_facts.insert(&package_db::maven::SCAN_TARGET_COORD_DOC, kept);
        }
    },
};

/// Milestone 127 FR-001: main modules tagged with whether they are a
/// workspace root.
static WORKSPACE_ROOT_TAG: Simple = Simple {
    id: "pass:workspace-root-tag",
    reads: &[Components, Root],
    writes: &[Components],
    run: |s| super::tag_main_modules_with_workspace_root(&mut s.components, &s.root),
};

/// The root anchors: what each attachment rule would anchor to the
/// document's root. Its edges are recomputed and discarded.
static ROOT_ANCHORS: Simple = Simple {
    id: "pass:root-anchors",
    reads: &[Components, Relationships, SubmoduleDirs, Root, Resource::ScanMode, CmakeLinks, SearchPairing, FlakeRootAnchors],
    writes: &[RootAnchors],
    run: root_anchors,
};

fn root_anchors(s: &mut ComponentPassState) {
    let root = s.root.as_path();
    let index = declared_attach::OwnerIndex::build(&s.components, &s.submodule_dirs, root, s.scan_mode);
    let declared = declared_attach::attach(&s.components, &s.relationships, &index, root);
    let non_runtime: Vec<String> = declared.root_anchors.difference(&declared.runtime_root_anchors).cloned().collect();
    let mut anchors = declared.root_anchors;
    anchors.extend(cmake_fetch_attach::attach(&s.components, &s.relationships, &index, root).root_anchors);
    anchors.extend(cmake_link_attach::attach(&s.components, &s.relationships, &s.cmake_links, &index, root).attached.root_anchors);
    let searched = cmake_search_pair::attach(&s.relationships, &s.search_pairings, &index, root).root_anchors;
    anchors.extend(cmake_search_pair::enclose_projects(&s.components, &s.relationships, &searched, &index, root).root_anchors);
    anchors.extend(searched);
    anchors.extend(super::workspace_root_anchors(&s.components, &s.relationships));
    // Spec 1973 (research R5): a flake's inputs are build inputs, so its
    // anchors shield nothing from non-runtime scope.
    let flakes: Vec<String> = s.flake_root_anchors.iter().map(|p| p.as_str().to_string()).collect();
    anchors.extend(flakes.iter().cloned());
    let mut non_runtime = non_runtime;
    non_runtime.extend(flakes);
    s.root_anchors = anchors.into_iter().collect();
    s.non_runtime_root_anchors = non_runtime;
}

/// The components stage, in the base commit's order (contract C1).
///
/// Spec 1973: `pass:nix-flake-inputs` runs after the two CMake passes, so
/// its owner index sees the components `pass:owner-edges` sees:
/// `pass:cmake-search-pair` removes a CMake project a submodule or record
/// absorbs (spec 1618), which would otherwise still own a flake. Neither
/// CMake pass appends relationships, so the relationship order is unchanged.
pub(crate) static COMPONENT_PASSES: &[Step<ComponentPassState>] = &[
    Step::Pass(&GO_CACHE_ZIP_FILTER),
    Step::Pass(&CMAKE_SEARCH_PAIR),
    Step::Pass(&CMAKE_MARK_VENDORED),
    Step::Pass(&MARK_IN_SUBMODULE),
    Step::Pass(&NIX_FLAKE_INPUTS),
    Step::Pass(&OWNER_EDGES),
    Step::Pass(&CARGO_SCOPES),
    Step::Pass(&LIFECYCLE_SCOPE_EDGES),
    Step::Pass(&DEDUPLICATE),
    Step::Pass(&DESIGN_SOURCE_RECONCILE),
    Step::Pass(&PANTS_GO_ENRICH),
    Step::Pass(&SOURCE_FILES_UNION),
    Step::Pass(&CRYPTO_PROVIDERS),
    Step::Pass(&CPE_SYNTHESIS),
    Step::Pass(&SCAN_TARGET_COORD),
    Step::Pass(&WORKSPACE_ROOT_TAG),
    Step::Pass(&ROOT_ANCHORS),
];

#[cfg(test)]
thread_local! {
    /// Passes a test appends to the list, for this thread only.
    pub(crate) static TEST_PASSES: std::cell::RefCell<Vec<Step<ComponentPassState>>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// The list a scan runs: the built-in passes, then a test thread's.
pub(crate) fn list() -> Vec<Step<ComponentPassState>> {
    #[allow(unused_mut)]
    let mut steps: Vec<Step<ComponentPassState>> = COMPONENT_PASSES.to_vec();
    #[cfg(test)]
    TEST_PASSES.with(|extra| steps.extend(extra.borrow().iter().copied()));
    steps
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;
    use crate::scan_fs::catalog::passes::{admit, AdmissionError};

    /// Guards the panic in the outer function: the built-in list is
    /// admitted, in its own order.
    #[test]
    fn s1717_the_built_in_list_is_admitted_in_its_order() {
        let order = admit(&list()).unwrap();
        let ids: Vec<&str> = order
            .iter()
            .map(|s| match s {
                Step::Pass(p) => p.id().as_str(),
                Step::Point(_) => "point",
            })
            .collect();
        assert_eq!(
            ids,
            [
                "pass:go-cache-zip-filter",
                "pass:cmake-search-pair",
                "pass:cmake-mark-vendored",
                "pass:mark-in-submodule",
                "pass:nix-flake-inputs",
                "pass:owner-edges",
                // Spec 1976: cargo scopes, before edge typing reads them.
                "pass:cargo-scopes",
                "pass:lifecycle-scope-edges",
                "pass:deduplicate",
                "pass:design-source-reconcile",
                "pass:pants-go-enrich",
                "pass:source-files-union",
                "pass:crypto-providers",
                "pass:cpe-synthesis",
                "pass:scan-target-coord",
                "pass:workspace-root-tag",
                "pass:root-anchors",
            ]
        );
    }

    /// US1 scenario 3: a pass reading the search pairings before the pass
    /// that writes them is refused.
    #[test]
    fn s1717_a_read_before_its_writer_is_refused() {
        let list: [Step<ComponentPassState>; 2] = [Step::Pass(&OWNER_EDGES), Step::Pass(&CMAKE_SEARCH_PAIR)];
        assert_eq!(
            admit(&list).unwrap_err(),
            AdmissionError::Unprovided { pass: "pass:owner-edges", resource: Resource::SearchPairing }
        );
    }

    fn component(purl: &str, tier: &str, range: Option<&str>) -> ResolvedComponent {
        let version = if tier == "source" { "1.0.0" } else { "" };
        make(purl, "waybill-fixture-left", version, tier, range)
    }

    fn make(purl: &str, name: &str, version: &str, tier: &str, range: Option<&str>) -> ResolvedComponent {
        use waybill_common::resolution::{LifecycleScope, ResolutionEvidence, ResolutionTechnique};
        let mut extra = BTreeMap::new();
        extra.insert("waybill:source-manifests".to_string(), serde_json::json!(["package.json"]));
        ResolvedComponent {
            purl: waybill_common::types::purl::Purl::new(purl).unwrap(),
            name: name.to_string(),
            version: version.to_string(),
            supplier: None,
            licenses: Vec::new(),
            concluded_licenses: Vec::new(),
            cpes: Vec::new(),
            advisories: Vec::new(),
            evidence: ResolutionEvidence {
                technique: ResolutionTechnique::PackageDatabase,
                confidence: 0.85,
                deps_dev_match: None,
                source_connection_ids: Vec::new(),
                source_file_paths: vec!["package.json".to_string()],
                also: Vec::new(),
            },
            hashes: Vec::new(),
            occurrences: Vec::new(),
            lifecycle_scope: Some(LifecycleScope::Runtime),
            build_inclusion: None,
            artifact_presence: None,
            scope_evidence: None,
            requirement_ranges: range.map(|r| vec![r.to_string()]).unwrap_or_default(),
            source_type: None,
            sbom_tier: Some(tier.parse().unwrap()),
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
            extra_annotations: extra,
            binary_role: None,
        }
    }

    fn state(root: &std::path::Path, components: Vec<ResolvedComponent>) -> ComponentPassState {
        ComponentPassState {
            components,
            crypto_assets: Vec::new(),
            relationships: Vec::new(),
            root: root.to_path_buf(),
            scan_mode: ScanMode::Path,
            submodule_dirs: Default::default(),
            cmake_links: Vec::new(),
            cmake_compile_edges: Vec::new(),
            document_facts: Default::default(),
            search_pairings: Vec::new(),
            search_rewrites: Default::default(),
            pants_go_build_files: None,
            root_anchors: Vec::new(),
            non_runtime_root_anchors: Vec::new(),
            flake_root_anchors: Vec::new(),
            statuses: BTreeMap::new(),
            identity: crate::scan_fs::binary::identity::embedded(),
        }
    }

    /// The one pair whose order the code makes matter (T012,
    /// `measurements/swaps.md`): two copies of one design-tier dependency
    /// and its resolved package. De-duplicated first, the copies are one,
    /// and its range reaches the survivor once. Reconciled first, each copy
    /// folds its range in, and the range is listed twice.
    #[test]
    fn s1717_deduplicate_runs_before_design_source_reconcile() {
        let dir = tempfile::tempdir().unwrap();
        let input = || {
            vec![
                component("pkg:npm/waybill-fixture-left", "design", Some("^1.0.0")),
                component("pkg:npm/waybill-fixture-left", "design", Some("^1.0.0")),
                component("pkg:npm/waybill-fixture-left@1.0.0", "source", None),
            ]
        };
        let ranges = |s: &ComponentPassState| -> Vec<serde_json::Value> {
            s.components.iter().filter_map(|c| c.extra_annotations.get("waybill:requirement-ranges").cloned()).collect()
        };
        // The built-in list's order.
        let mut s = state(dir.path(), input());
        let order = admit(&list()).unwrap();
        crate::scan_fs::catalog::passes::run_passes(&order, &mut s, &mut Vec::new()).unwrap();
        assert_eq!(ranges(&s), [serde_json::json!(["^1.0.0"])]);
        // Control: the two passes the other way round double the range.
        let mut s = state(dir.path(), input());
        let swapped = admit(&[Step::Pass(&DESIGN_SOURCE_RECONCILE), Step::Pass(&DEDUPLICATE)]).unwrap();
        crate::scan_fs::catalog::passes::run_passes(&swapped, &mut s, &mut Vec::new()).unwrap();
        assert_eq!(ranges(&s), [serde_json::json!(["^1.0.0", "^1.0.0"])], "control: the order matters on this input");
    }

    /// Spec 1717 US2 (#1889), T016: `pants-go-enrich` annotates only from
    /// its input, and a missing input is recorded as the rule says. The tree
    /// is the `minimal_3rdparty_go` fixture, whose `go_mod` target owns the
    /// component; a present list annotates it (the positive control).
    #[test]
    fn s1717_pants_go_enrich_reads_only_its_input() {
        use crate::scan_fs::catalog::Reason;
        use CatalogerStatus::*;
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/pants_go/minimal_3rdparty_go");
        let build = vec![root.join("3rdparty/go/BUILD")];
        /// (status, BUILD files, annotated, recorded reason).
        type Case = (Option<CatalogerStatus>, Option<Vec<PathBuf>>, bool, Option<Reason>);
        let cases: [Case; 6] = [
            (Some(Ran), Some(build.clone()), true, None),
            (Some(Ran), Some(Vec::new()), false, None),
            (None, None, false, None),
            (Some(Deselected), None, false, Some(Reason::InputDeselected)),
            (Some(Lost), None, false, Some(Reason::InputUnavailable)),
            // A lost producer is unavailable even if a value were present.
            (Some(Lost), Some(build.clone()), false, Some(Reason::InputUnavailable)),
        ];
        let order = admit(&[Step::Pass(&PANTS_GO_ENRICH)]).unwrap();
        for (status, files, annotated, record) in cases {
            let mut go =
                make("pkg:golang/github.com/waybill-fixture/bar@v2.1.3", "github.com/waybill-fixture/bar", "v2.1.3", "source", None);
            // Matched by its source file lying under the `go_mod` root.
            go.evidence.source_file_paths = vec!["3rdparty/go/go.sum".to_string()];
            let mut s = state(&root, vec![go]);
            s.pants_go_build_files = files.clone();
            if let Some(st) = status {
                s.statuses.insert(ReaderId::PANTS_GO, st);
            }
            let mut failures = Vec::new();
            crate::scan_fs::catalog::passes::run_passes(&order, &mut s, &mut failures).unwrap();
            let has = s.components[0].extra_annotations.contains_key("waybill:pants-target");
            assert_eq!(has, annotated, "{status:?} {files:?}");
            let got: Vec<_> = failures.iter().map(|f| (f.cataloger, f.reason, f.input)).collect();
            match record {
                None => assert!(got.is_empty(), "{status:?}: {got:?}"),
                Some(reason) => assert_eq!(got, [("pass:pants-go-enrich", reason, Some(ReaderId::PANTS_GO.as_str()))], "{status:?}"),
            }
        }
    }

    /// Research R5: a lost `pants_go` already makes the verdict `unknown`;
    /// the pass's `input-unavailable` entry adds its reason code and does not
    /// move the verdict.
    #[test]
    fn s1717_a_lost_pants_go_adds_a_reason_code_and_keeps_the_verdict() {
        use crate::generate::graph_completeness::{apply_cataloger_failures, join_reason_codes, GraphCompletenessResult};
        use crate::scan_fs::catalog::failures::CatalogFailure;
        use crate::scan_fs::catalog::Reason;
        let lost = CatalogFailure {
            cataloger: ReaderId::PANTS_GO.as_str(),
            reason: Reason::RegistrationFailed,
            file: None,
            input: None,
            ecosystems: vec!["generic"],
        };
        let pass = CatalogFailure {
            cataloger: "pass:pants-go-enrich",
            reason: Reason::InputUnavailable,
            file: None,
            input: Some(ReaderId::PANTS_GO.as_str()),
            ecosystems: Vec::new(),
        };
        let without = apply_cataloger_failures(GraphCompletenessResult::trivially_complete(), std::slice::from_ref(&lost));
        let with = apply_cataloger_failures(GraphCompletenessResult::trivially_complete(), &[lost, pass]);
        assert_eq!(with.value, without.value, "the verdict does not move");
        let rendered = join_reason_codes(&with.reason_codes);
        assert!(rendered.contains("cataloger-input-unavailable: pass:pants-go-enrich"), "{rendered}");
        assert!(!join_reason_codes(&without.reason_codes).contains("cataloger-input-unavailable"), "control");
    }

    /// FR-009: no component pass declares that it may fail.
    #[test]
    fn s1717_no_component_pass_may_fail() {
        for step in COMPONENT_PASSES {
            if let Step::Pass(p) = step {
                assert!(!p.may_fail(), "{}", p.id().as_str());
            }
        }
    }
}
