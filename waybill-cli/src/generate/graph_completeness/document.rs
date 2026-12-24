//! Spec 1541 (#1593), research R1: one reachability answer per document.
//!
//! Before this module the inputs to [`compute_graph_completeness`] were
//! prepared in four places: the CycloneDX builder, the SPDX 2.3 and SPDX 3
//! document builders, and the orphan classifier. The classifier skipped the
//! operator's root override and the anchoring rewrites, so on TheRock it
//! counted components reachable that the document counted unreachable, and
//! gave them no orphan reason. Every caller now prepares through
//! [`for_document`].

use waybill_common::resolution::{Relationship, ResolvedComponent};

use super::{
    anchor_resolve_components, anchor_retained_mainmod_edges, root_main_modules,
    compute_graph_completeness, GraphCompletenessResult, UnreadManifests,
};
use crate::generate::root_selector::{
    apply_main_module_drop_or_demote, select_root, ResolvedRootSubject, RootSelectionHeuristic,
    RootSelectionResult, ScanTargetKind,
};
use crate::generate::RootComponentOverride;
use crate::scan_fs::package_db::maven::ScanTargetCoord;

/// What a document is about: the inputs that decide its root.
pub struct DocumentSubject<'a> {
    pub root_override: &'a RootComponentOverride,
    pub scan_target_coord: Option<&'a ScanTargetCoord>,
    pub target_name: &'a str,
    pub target_kind: ScanTargetKind,
    /// Spec 1722: what the root must depend on, the supplement's and the
    /// reader's (`supplement::root_anchors`).
    pub root_anchors: &'a [String],
    /// Spec 1977: the repository subject, when `pass:repository-subject`
    /// made one (`repository::subject_of`).
    pub repository: Option<&'a crate::scan_fs::repository::RepositorySubject>,
}

/// The document's graph, prepared once.
pub struct DocumentGraph {
    /// The components after the override's main-module drop, when an
    /// override is active. `None` means the input components unchanged.
    effective_components: Option<Vec<ResolvedComponent>>,
    pub retained_main_module_purls: Vec<String>,
    /// #1626: see `root_selector::DropOrDemoteResult::subject_alias`.
    pub subject_alias: Option<String>,
    /// Spec 1618: the PURL of the main module the selector made the subject,
    /// if any.
    pub subject_main_module: Option<String>,
    /// The graph root's ref: the subject main module's PURL, or
    /// `<name>@<version>` for a synthetic subject.
    pub target_ref: String,
    /// Spec 1972: the main modules the root reaches by an edge
    /// (`graph_completeness::root_main_modules`), whether or not it was
    /// named. Each format builds the edges from its own root reference.
    pub root_main_modules: Vec<String>,
    /// Spec 1972: whether the root also reaches every graph-top
    /// (`root_edges::attaches_graph_tops`).
    pub attaches_graph_tops: bool,
    pub completeness: GraphCompletenessResult,
}

impl DocumentGraph {
    pub fn effective<'a>(&'a self, components: &'a [ResolvedComponent]) -> &'a [ResolvedComponent] {
        self.effective_components.as_deref().unwrap_or(components)
    }
}

// Spec 1981 added the eighth: each argument is a separate document fact or
// scan outcome, and bundling them would only rename the list.
#[allow(clippy::too_many_arguments)]
pub fn for_document(
    components: &[ResolvedComponent],
    relationships: &[Relationship],
    subject: &DocumentSubject<'_>,
    unread_manifests: UnreadManifests<'_>,
    // Spec 1994 (#1339): manifests read only partly.
    partial_manifests: UnreadManifests<'_>,
    // Spec 1981 (FR-014): declarations readers saw and could not read.
    unread_declarations: UnreadManifests<'_>,
    // Spec 2004 (#2077): the kinds of inputs no reader reads (C348).
    inputs_without_reader: &[String],
    scope_drop: Option<&crate::generate::project_discovery::ProjectDiscoveryDrop>,
    // Spec 1656 (#1720): a partial closure read, appended after the scope
    // drop. `None` from a caller that needs only the reachable set.
    closure_read: Option<&super::ClosureReadGaps>,
    // Spec 1692: catalogers whose results are missing, appended last.
    cataloger_failures: &[crate::scan_fs::catalog::failures::CatalogFailure],
) -> DocumentGraph {
    let root_override = subject.root_override;
    let drop_result = apply_main_module_drop_or_demote(components, root_override);
    let effective_components_owned = if root_override.is_active() {
        Some(drop_result.effective_components)
    } else {
        None
    };
    let retained_main_module_purls = drop_result.retained_main_module_purls;
    let subject_alias = drop_result.subject_alias;
    let effective_components: &[ResolvedComponent] =
        effective_components_owned.as_deref().unwrap_or(components);

    let selection = select_root(
        effective_components,
        root_override,
        subject.scan_target_coord,
        subject.target_name,
        "0.0.0",
        subject.target_kind,
        subject.repository,
    );

    let target_ref = target_ref_for(effective_components, &selection, subject);
    let subject_main_module = match &selection.subject {
        ResolvedRootSubject::MainModule(idx) => effective_components.get(*idx).map(|c| c.purl.as_str().to_string()),
        _ => None,
    };

    let root_main_modules = root_main_modules(
        components,
        root_override.is_active(),
        &retained_main_module_purls,
        subject_main_module.as_deref(),
    );
    let attaches_graph_tops = crate::generate::root_edges::attaches_graph_tops(components, subject.target_kind);

    // Milestone 192: re-anchor a dropped main module's edges onto the root
    // before the BFS, or the root cannot reach the dependencies that hung
    // off it. Spec 1972: and give the root an edge to every main module.
    let relationships: Vec<Relationship> = anchor_resolve_components(
        &anchor_retained_mainmod_edges(
            relationships,
            &root_main_modules,
            subject_alias.as_deref(),
            &target_ref,
        ),
        effective_components,
        &target_ref,
    );

    let completeness = super::apply_cataloger_failures(super::apply_closure_read(
        super::apply_scope_drop(
            super::apply_unresolved_declarations(
                super::apply_inputs_without_reader(super::apply_unread_declarations(
                    super::apply_partial_manifests(
                        super::apply_unattached_files(
                            compute_graph_completeness(
                                effective_components,
                                &relationships,
                                &selection,
                                &target_ref,
                                unread_manifests,
                                subject.root_anchors,
                                attaches_graph_tops,
                            ),
                            // Spec 1995 (#1207): file-tier components the
                            // emitted graph does not reach.
                            super::unattached_file_components(
                                effective_components,
                                &relationships,
                                &target_ref,
                                subject.root_anchors,
                                attaches_graph_tops,
                            ),
                        ),
                        partial_manifests,
                    ),
                    unread_declarations,
                ), inputs_without_reader),
                super::unresolved_declared_counts(effective_components),
            ),
            scope_drop,
        ),
        closure_read,
    ), cataloger_failures);

    DocumentGraph {
        effective_components: effective_components_owned,
        retained_main_module_purls,
        subject_alias,
        subject_main_module,
        target_ref,
        root_main_modules,
        attaches_graph_tops,
        completeness,
    }
}

fn target_ref_for(
    effective_components: &[ResolvedComponent],
    selection: &RootSelectionResult,
    subject: &DocumentSubject<'_>,
) -> String {
    let root_override = subject.root_override;
    // #1626: the resolved name and version, which `--root-purl` sets
    // through the PURL alone. The raw fields are `None` under it, and the
    // ref fell back to the directory name, matching no emitted root.
    let name = root_override
        .resolved_name()
        .unwrap_or(subject.target_name)
        .to_string();
    let version = root_override.resolved_version().unwrap_or("0.0.0").to_string();
    let main_module = match &selection.subject {
        ResolvedRootSubject::MainModule(idx) => effective_components.get(*idx),
        _ => None,
    };
    // Milestone 1377 (#1398): the evaluated Nix package is a component the
    // selector chose by tag, and roots the graph even for an image.
    let main_module_purl = if selection.heuristic == Some(RootSelectionHeuristic::NixEvaluatedPackage)
    {
        main_module
    } else if !root_override.is_active() && subject.target_kind != ScanTargetKind::ExplicitImage {
        // #1186: an explicitly named image is the subject, so an in-image
        // main module must not root the graph. #1572: the main module the
        // selector chose, not the first one found.
        main_module
    } else {
        None
    };
    match main_module_purl {
        Some(c) => c.purl.as_str().to_string(),
        // Spec 1972 (#1980): a JAR subject is its own package, named by its
        // package URL in every format; the placeholder reference named a
        // component the document did not contain.
        None => match (&selection.subject, subject.scan_target_coord) {
            (ResolvedRootSubject::MavenCoord, Some(coord))
                if !root_override.is_active() && subject.target_kind != ScanTargetKind::ExplicitImage =>
            {
                coord.purl()
            }
            // Spec 1977: the repository subject's reference, as CycloneDX
            // writes its `bom-ref` (`<name>@<version>`).
            (ResolvedRootSubject::Repository(r), _) => format!("{}@{}", r.name, r.version),
            _ => format!("{name}@{version}"),
        },
    }
}
