//! Milestone 158 — `waybill:graph-completeness-reason` code vocabulary.
//!
//! The closed 8-code vocabulary per spec.md SC-005 + contracts/
//! graph-completeness-vocabulary.md. Adding a new code is a spec/
//! CHANGELOG event — not a silent code change.
//!
//! Under Q1 caution-first: waybill MUST NOT emit `partial` with a
//! reason-code outside this documented vocabulary. If a gap can't
//! be classified into one of these 8 variants, callers emit
//! `unknown` instead.

use std::fmt::Write as _;

/// The finite reason-code vocabulary. Each variant carries the
/// numeric or ecosystem-list detail required by the vocabulary
/// contract's detail-format column.
///
/// Under Q1 caution-first, ALL 8 variants MUST remain reachable
/// via `to_reason_string`, even if some (e.g., #494 / #495 / #496
/// deferred-milestone codes) aren't yet emitted at construction
/// time. SC-005 vocabulary stability treats the full closed set
/// as the public contract; individual emission call-sites will
/// wire the remaining variants in follow-on milestones.
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(dead_code)]
pub enum ReasonCode {
    /// Root-selection identified N workspace peers but only linked
    /// M < N to the root. Detail: `root links to M of N detected
    /// workspace peers`.
    WorkspacePeerDetectionDegraded {
        linked: usize,
        detected: usize,
    },
    /// Multiple candidate roots with no confident tiebreaker.
    /// Detail: `K candidate roots, no confident tiebreaker`.
    RootSelectionAmbiguous {
        candidate_count: usize,
    },
    /// No root component could be selected. Detail: `no root
    /// component could be selected`.
    RootSelectionFailed,
    /// Declared edges dropped by the graph resolver (e.g., pnpm/
    /// yarn npm-alias syntax — issue #493). Detail: `K declared
    /// edge(s) dropped by graph resolver`.
    EdgeResolutionDegraded {
        dropped_count: usize,
    },
    /// Go transitive-edge coverage <100% (issue #495). Detail: `K
    /// transitive edge(s) not populated`.
    GoTransitiveCoverageDegraded {
        missing_count: usize,
    },
    /// Go workspace-mode false edges detected (issue #494). Detail:
    /// `K anomalous edge(s) detected in go.work mode`.
    GoWorkspaceModeAnomaly {
        anomaly_count: usize,
    },
    /// Components emitted but not reachable from any per-ecosystem
    /// root (Q2 clarification 2026-07-03). Detail: `K component(s)
    /// not reachable from root`.
    OrphanedComponentsDetected {
        orphan_count: usize,
    },
    /// Per-ecosystem root identification failed for one or more
    /// ecosystems (Q3 clarification 2026-07-03). Detail:
    /// `<comma-separated ecosystem names>`.
    MultiEcosystemPartialRoot {
        ecosystems: Vec<String>,
    },
    /// Milestone 177 — emitted when the scan produced ≥1 component
    /// at design-tier or analyzed-tier (`sbom_tier ∈ {"design",
    /// "analyzed"}`) that lacks a same-package source-tier-or-higher
    /// counterpart. Same-package identity is determined by PURL type
    /// plus name (version ignored — design-tier version is empty by
    /// definition).
    ///
    /// Signals to downstream reachability consumers that the
    /// transitive-edge closure past these components is unreliable:
    /// hash-match resolution (analyzed-tier) identifies components
    /// but doesn't emit transitive edges; constraint-only
    /// declarations (design-tier) have no version to resolve past.
    ///
    /// Detail: `<comma-separated PURL-type-canonical ecosystem
    /// list>`, alphabetically sorted, deduplicated. Format precedent:
    /// `MultiEcosystemPartialRoot`. Non-empty precondition — the
    /// classifier constructs this variant only when at least one
    /// affected ecosystem is present.
    TransitiveEdgesUnresolvable {
        ecosystems: Vec<String>,
        /// Spec 1677 (#1766) — the subset of `ecosystems` named through a
        /// **design-tier** component: an unresolved declaration, whose own
        /// dependencies are therefore absent from the document. The rest were
        /// named only through analyzed-tier components (a binary's BuildInfo,
        /// a hash match), whose inventory may be whole. CycloneDX
        /// `compositions` reads this to decide `assemblies`; it is not part of
        /// the reason string.
        inventory: Vec<String>,
        /// Spec 1986 (research R4) — the subset of `ecosystems` named only
        /// through a component whose own dependency list was not read (the
        /// dependencies-unread mark). Such a component is `unknown` on its
        /// own in CycloneDX `compositions`, so these ecosystems are not
        /// degraded as a whole. Not part of the reason string.
        unread_only: Vec<String>,
    },
    /// Milestone 1273 (FR-005) — a manifest was dispatched to a reader and
    /// not read, so the component set's emptiness (or thinness) is a reader
    /// outcome rather than a property of the project.
    ///
    /// This exists because `compute_graph_completeness` cannot infer it.
    /// `trivially_complete()` is correct for a genuinely dependency-free
    /// project and wrong for one whose manifest went unread, and at that
    /// point in the code the *reason* the set is empty is out of scope — so
    /// the fact is carried here from the reader.
    ///
    /// The detail deliberately carries a COUNT and an ecosystem, never a
    /// file path: this value is pinned by goldens compared across hosts, and
    /// a path would make the same project's document differ by machine. The
    /// files themselves are named by C200 `waybill:hpack-read-outcome`.
    ManifestUnread {
        ecosystem: String,
        count: usize,
    },
    /// Spec 1994 (#1339) — manifests a reader read only partly: a
    /// `package.yaml` using a construct outside the modelled subset (C200
    /// names it), so its declared dependencies may not all be in the
    /// document. Same shape as `ManifestUnread`.
    ManifestPartial {
        ecosystem: String,
        count: usize,
    },
    /// Spec 1995 (#1207) — file-tier components the emitted graph neither
    /// reaches nor leaves (a source scan's scripts). They are outside the
    /// orphan count; this says how many were set aside.
    FileComponentsUnattached {
        count: usize,
    },
    /// Spec 1981 (FR-014) — dependency declarations a reader saw and could
    /// not turn into a coordinate: a Gradle notation it cannot evaluate, a
    /// Maven coordinate whose group or artifact keeps a `${…}` placeholder,
    /// a `conan.lock` in a format it does not read. Each is also a C341
    /// `waybill:unnamed-declarations` record. `counts` holds `(reader, n)`
    /// pairs, readers sorted; the reader is `gradle`, `maven` or `conan`.
    DeclarationsUnread {
        counts: Vec<(String, usize)>,
    },
    /// Spec 2004 (#2077) — inputs no reader reads, by kind, sorted (C348
    /// `waybill:inputs-without-reader` names each file). The dependencies
    /// they declare are not in the document.
    InputsWithoutReader {
        kinds: Vec<String>,
    },
    /// Spec 1992 (FR-004, research R4) — declared dependency names that
    /// resolved to no component, counted from each component's own C115
    /// `waybill:unresolved-declared-dep`. `counts` holds `(ecosystem, n)`
    /// pairs, ecosystems sorted; this spec counts `npm` only. The names are
    /// on the declaring components, not in the reason.
    DeclaredDependenciesUnresolved {
        counts: Vec<(String, usize)>,
    },
    /// Spec 1652 (FR-005) — `--project-discovery=root-only` or `strict`
    /// dropped main modules whose manifests were read. The graph that remains
    /// may be internally complete; the project is not, and saying `complete`
    /// over a document emptied of a whole ecosystem was #1676.
    ///
    /// Detail: the count and the dropped main modules' PURL types, sorted and
    /// unique. The PURLs themselves are C244 `waybill:project-discovery-dropped`.
    ProjectDiscoveryScope {
        count: usize,
        ecosystems: Vec<String>,
    },
    /// Spec 1653 (FR-005) — GHC boot libraries whose dependency edges the
    /// document cannot carry: `incomplete` ones depend on a library that is
    /// not a component (`rts`, `ghc-internal`); `unknown` ones are not in the
    /// committed table. Read from each boot library's C247
    /// `waybill:boot-library-dependencies`.
    BootLibraryEdgesIncomplete {
        incomplete: usize,
        unknown: usize,
    },
    /// Spec 1656 (#1720) — the closure reader left store-path declarations
    /// unconsulted (`waybill:nix-closure-read`, milestone 1278). Counts only:
    /// the fields are named in that row, and this value is pinned by goldens
    /// compared across hosts.
    ClosureDeclarationsUnconsulted {
        declarations: usize,
        derivations: usize,
        carrier_disagreements: usize,
    },
    /// Spec 1656 (#1720) — closure members whose contents this scan could not
    /// read (C213 absent, partial or failed), out of all members.
    ClosureContentsUnread { unread: usize, members: usize },
    /// Spec 1692 (FR-008, FR-009) — a cataloger's whole output is missing
    /// from the document because it met input waybill explicitly does not
    /// support (a lockfile in a format version it does not read). A known
    /// gap: the document is incomplete, and C255
    /// `waybill:cataloger-failures` says in what. `ecosystems` is what
    /// those catalogers cover.
    ///
    /// Detail: the catalogers' identifiers, sorted and unique. No path and
    /// no message: this value is pinned by goldens compared across hosts.
    CatalogerInputUnsupported {
        catalogers: Vec<String>,
        ecosystems: Vec<String>,
    },
    /// Spec 1994 (#1864) — a cataloger returned its output and recorded part
    /// of an input it could not read (C255 says which file and why). The
    /// document's completeness is `partial`. Same detail as the code above.
    CatalogerInputPartial {
        catalogers: Vec<String>,
        ecosystems: Vec<String>,
    },
    /// Spec 2004 (#2040) — files catalogers read, under `build`, `dist`,
    /// `target` or `out` directories the skip set did not enter (C255
    /// `directory-skipped` names each). Completeness is `partial`. Same
    /// detail as the code above.
    InputsInSkippedDirectories {
        catalogers: Vec<String>,
        ecosystems: Vec<String>,
    },
    /// Spec 1692 — a cataloger failed: its output is missing and waybill
    /// does not know what was lost. The document's completeness is
    /// `unknown`, not `partial`. Same detail as the code above.
    CatalogerFailed {
        catalogers: Vec<String>,
        ecosystems: Vec<String>,
    },
    /// Spec 1693 — a cataloger ran, and its results are in the document,
    /// but a cataloger it reads from was lost, so they may differ from a
    /// healthy scan's. Completeness is `unknown`. Same detail as above;
    /// C255 names the missing producer.
    CatalogerInputUnavailable {
        catalogers: Vec<String>,
        ecosystems: Vec<String>,
    },
    /// Spec 1703 — the operator chose not to run these catalogers
    /// (`--catalogers`). A known gap: completeness is `partial`, and
    /// `ecosystems` (the catalogers' ecosystem tags) is what the document
    /// does not hold whole. Same detail as above.
    CatalogerDeselected {
        catalogers: Vec<String>,
        ecosystems: Vec<String>,
    },
}

impl ReasonCode {
    /// Render this reason-code as `<code>: <detail>` per the spec
    /// reason-string grammar. The `<detail>` portion MUST NOT
    /// contain `;` so that `join_reason_codes` remains reversible.
    pub fn to_reason_string(&self) -> String {
        match self {
            Self::WorkspacePeerDetectionDegraded { linked, detected } => format!(
                "workspace-peer-detection-degraded: root links to {linked} of {detected} detected workspace peers"
            ),
            Self::RootSelectionAmbiguous { candidate_count } => format!(
                "root-selection-ambiguous: {candidate_count} candidate roots, no confident tiebreaker"
            ),
            Self::RootSelectionFailed => {
                "root-selection-failed: no root component could be selected".to_string()
            }
            Self::EdgeResolutionDegraded { dropped_count } => format!(
                "edge-resolution-degraded: {dropped_count} declared edge(s) dropped by graph resolver"
            ),
            Self::GoTransitiveCoverageDegraded { missing_count } => format!(
                "go-transitive-coverage-degraded: {missing_count} transitive edge(s) not populated"
            ),
            Self::GoWorkspaceModeAnomaly { anomaly_count } => format!(
                "go-workspace-mode-anomaly: {anomaly_count} anomalous edge(s) detected in go.work mode"
            ),
            Self::OrphanedComponentsDetected { orphan_count } => format!(
                "orphaned-components-detected: {orphan_count} component(s) not reachable from root"
            ),
            Self::MultiEcosystemPartialRoot { ecosystems } => format!(
                "multi-ecosystem-partial-root: {}",
                ecosystems.join(", ")
            ),
            Self::TransitiveEdgesUnresolvable { ecosystems, .. } => format!(
                "transitive-edges-unresolvable: {}",
                ecosystems.join(", ")
            ),
            Self::ManifestUnread { ecosystem, count } => format!(
                "manifest-unread: {count} {ecosystem} manifest(s) found but not read"
            ),
            Self::ManifestPartial { ecosystem, count } => format!(
                "manifest-partial: {count} {ecosystem} manifest(s) partly read"
            ),
            Self::FileComponentsUnattached { count } => format!("file-components-unattached: {count}"),
            Self::DeclarationsUnread { counts } => format!(
                "declarations-unread: {}",
                counts.iter().map(|(reader, n)| format!("{n} {reader}")).collect::<Vec<_>>().join(", ")
            ),
            Self::DeclaredDependenciesUnresolved { counts } => format!(
                "declared-dependencies-unresolved: {}",
                counts.iter().map(|(ecosystem, n)| format!("{n} {ecosystem}")).collect::<Vec<_>>().join(", ")
            ),
            Self::ClosureDeclarationsUnconsulted { declarations, derivations, carrier_disagreements } => {
                let mut s = format!(
                    "closure-declarations-unconsulted: {declarations} declaration(s) in {derivations} derivation(s)"
                );
                if *carrier_disagreements > 0 {
                    s.push_str(&format!(", {carrier_disagreements} carrier disagreement(s)"));
                }
                s
            }
            Self::ClosureContentsUnread { unread, members } => {
                format!("closure-contents-unread: {unread} of {members} member(s)")
            }
            Self::CatalogerInputUnsupported { catalogers, .. } => {
                format!("cataloger-input-unsupported: {}", catalogers.join(", "))
            }
            Self::CatalogerInputPartial { catalogers, .. } => {
                format!("cataloger-input-partial: {}", catalogers.join(", "))
            }
            Self::CatalogerFailed { catalogers, .. } => {
                format!("cataloger-failed: {}", catalogers.join(", "))
            }
            Self::InputsWithoutReader { kinds } => format!("inputs-without-reader: {}", kinds.join(", ")),
            Self::InputsInSkippedDirectories { catalogers, .. } => {
                format!("inputs-in-skipped-directories: {}", catalogers.join(", "))
            }
            Self::CatalogerInputUnavailable { catalogers, .. } => {
                format!("cataloger-input-unavailable: {}", catalogers.join(", "))
            }
            Self::CatalogerDeselected { catalogers, .. } => {
                format!("cataloger-deselected: {}", catalogers.join(", "))
            }
            Self::BootLibraryEdgesIncomplete { incomplete, unknown } => format!(
                "boot-library-edges-incomplete: {} hackage boot librar(ies), {incomplete} with dependencies not in the document, {unknown} without dependency data",
                incomplete + unknown
            ),
            Self::ProjectDiscoveryScope { count, ecosystems } => format!(
                "project-discovery-scope: {count} project(s) dropped from {}",
                ecosystems.join(", ")
            ),
        }
    }
}

/// Join a slice of reason-codes into a single reason-string per
/// FR-012, separated by `; ` (semicolon + space). Returns the empty
/// string when `codes` is empty (caller decides whether to emit the
/// annotation at all).
pub fn join_reason_codes(codes: &[ReasonCode]) -> String {
    let mut out = String::new();
    for (i, c) in codes.iter().enumerate() {
        if i > 0 {
            out.push_str("; ");
        }
        let _ = write!(&mut out, "{}", c.to_reason_string());
    }
    out
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;

    // SC-005 — the 8 documented codes emit their exact
    // vocabulary-contract detail strings. Byte-precise.

    #[test]
    fn workspace_peer_detection_degraded_detail() {
        let c = ReasonCode::WorkspacePeerDetectionDegraded {
            linked: 3,
            detected: 12,
        };
        assert_eq!(
            c.to_reason_string(),
            "workspace-peer-detection-degraded: root links to 3 of 12 detected workspace peers"
        );
    }

    #[test]
    fn root_selection_ambiguous_detail() {
        let c = ReasonCode::RootSelectionAmbiguous { candidate_count: 4 };
        assert_eq!(
            c.to_reason_string(),
            "root-selection-ambiguous: 4 candidate roots, no confident tiebreaker"
        );
    }

    #[test]
    fn root_selection_failed_detail() {
        let c = ReasonCode::RootSelectionFailed;
        assert_eq!(
            c.to_reason_string(),
            "root-selection-failed: no root component could be selected"
        );
    }

    #[test]
    fn edge_resolution_degraded_detail() {
        let c = ReasonCode::EdgeResolutionDegraded { dropped_count: 6 };
        assert_eq!(
            c.to_reason_string(),
            "edge-resolution-degraded: 6 declared edge(s) dropped by graph resolver"
        );
    }

    #[test]
    fn go_transitive_coverage_degraded_detail() {
        let c = ReasonCode::GoTransitiveCoverageDegraded { missing_count: 87 };
        assert_eq!(
            c.to_reason_string(),
            "go-transitive-coverage-degraded: 87 transitive edge(s) not populated"
        );
    }

    #[test]
    fn go_workspace_mode_anomaly_detail() {
        let c = ReasonCode::GoWorkspaceModeAnomaly { anomaly_count: 57 };
        assert_eq!(
            c.to_reason_string(),
            "go-workspace-mode-anomaly: 57 anomalous edge(s) detected in go.work mode"
        );
    }

    #[test]
    fn orphaned_components_detected_detail() {
        let c = ReasonCode::OrphanedComponentsDetected { orphan_count: 3 };
        assert_eq!(
            c.to_reason_string(),
            "orphaned-components-detected: 3 component(s) not reachable from root"
        );
    }

    #[test]
    fn multi_ecosystem_partial_root_detail_single_ecosystem() {
        let c = ReasonCode::MultiEcosystemPartialRoot {
            ecosystems: vec!["npm".to_string()],
        };
        assert_eq!(c.to_reason_string(), "multi-ecosystem-partial-root: npm");
    }

    #[test]
    fn multi_ecosystem_partial_root_detail_multi_ecosystem() {
        let c = ReasonCode::MultiEcosystemPartialRoot {
            ecosystems: vec!["npm".to_string(), "gem".to_string()],
        };
        assert_eq!(
            c.to_reason_string(),
            "multi-ecosystem-partial-root: npm, gem"
        );
    }

    #[test]
    fn spec1981_declarations_unread_renders_counts_by_reader() {
        let code = ReasonCode::DeclarationsUnread { counts: vec![("gradle".into(), 3), ("maven".into(), 1)] };
        assert_eq!(code.to_reason_string(), "declarations-unread: 3 gradle, 1 maven");
    }

    #[test]
    fn s1992_declared_dependencies_unresolved_string() {
        let code = ReasonCode::DeclaredDependenciesUnresolved { counts: vec![("npm".into(), 2)] };
        assert_eq!(code.to_reason_string(), "declared-dependencies-unresolved: 2 npm");
    }

    #[test]
    fn join_reason_codes_empty() {
        assert_eq!(join_reason_codes(&[]), "");
    }

    #[test]
    fn join_reason_codes_single() {
        let codes = vec![ReasonCode::OrphanedComponentsDetected { orphan_count: 2 }];
        assert_eq!(
            join_reason_codes(&codes),
            "orphaned-components-detected: 2 component(s) not reachable from root"
        );
    }

    #[test]
    fn join_reason_codes_multi_uses_semicolon_space() {
        // FR-012 — joined by "; " (semicolon + space).
        let codes = vec![
            ReasonCode::MultiEcosystemPartialRoot {
                ecosystems: vec!["npm".to_string()],
            },
            ReasonCode::OrphanedComponentsDetected { orphan_count: 3 },
        ];
        assert_eq!(
            join_reason_codes(&codes),
            "multi-ecosystem-partial-root: npm; orphaned-components-detected: 3 component(s) not reachable from root"
        );
    }

    // ------------------------------------------------------------
    // Milestone 177 — TransitiveEdgesUnresolvable wire-format tests.
    // ------------------------------------------------------------

    #[test]
    fn transitive_edges_unresolvable_single_ecosystem() {
        let c = ReasonCode::TransitiveEdgesUnresolvable {
            ecosystems: vec!["pypi".to_string()],
            inventory: vec!["pypi".to_string()],
            unread_only: vec![],
        };
        assert_eq!(
            c.to_reason_string(),
            "transitive-edges-unresolvable: pypi"
        );
    }

    #[test]
    fn transitive_edges_unresolvable_multi_ecosystem() {
        // Ecosystems arrive alphabetically-sorted from the classifier.
        let c = ReasonCode::TransitiveEdgesUnresolvable {
            ecosystems: vec!["composer".to_string(), "pypi".to_string()],
            inventory: vec![],
            unread_only: vec![],
        };
        assert_eq!(
            c.to_reason_string(),
            "transitive-edges-unresolvable: composer, pypi"
        );
    }

    #[test]
    fn transitive_edges_unresolvable_composes_with_orphaned() {
        // FR-004: joined by "; " alongside existing codes. Order
        // follows Vec insertion — orphaned appears before the new
        // m177 code per the classifier placement in
        // compute_graph_completeness (m177 classifier runs AFTER
        // BFS-orphan classification).
        let codes = vec![
            ReasonCode::OrphanedComponentsDetected { orphan_count: 3 },
            ReasonCode::TransitiveEdgesUnresolvable {
                ecosystems: vec!["pypi".to_string()],
                inventory: vec!["pypi".to_string()],
                unread_only: vec![],
            },
        ];
        assert_eq!(
            join_reason_codes(&codes),
            "orphaned-components-detected: 3 component(s) not reachable from root; transitive-edges-unresolvable: pypi"
        );
    }

    /// Spec 1677 — `inventory` is not part of the wire string: the same
    /// ecosystems render identically whichever cause named them.
    #[test]
    fn s1677_inventory_subset_does_not_change_the_reason_string() {
        let render = |inventory: Vec<String>| {
            ReasonCode::TransitiveEdgesUnresolvable {
                ecosystems: vec!["generic".to_string(), "golang".to_string()],
                inventory,
                unread_only: vec![],
            }
            .to_reason_string()
        };
        let expected = "transitive-edges-unresolvable: generic, golang";
        assert_eq!(render(vec![]), expected);
        assert_eq!(render(vec!["golang".to_string()]), expected);
        assert_eq!(render(vec!["generic".to_string(), "golang".to_string()]), expected);
    }

    /// Spec 1652 (FR-005).
    #[test]
    fn project_discovery_scope_renders() {
        let c = ReasonCode::ProjectDiscoveryScope {
            count: 2,
            ecosystems: vec!["golang".into(), "hackage".into()],
        };
        assert_eq!(
            c.to_reason_string(),
            "project-discovery-scope: 2 project(s) dropped from golang, hackage"
        );
        assert!(!c.to_reason_string().contains(';'), "the detail must not break join_reason_codes");
    }

    /// Spec 1653 (FR-005).
    #[test]
    fn boot_library_edges_incomplete_renders() {
        let c = ReasonCode::BootLibraryEdgesIncomplete { incomplete: 2, unknown: 1 };
        assert_eq!(
            c.to_reason_string(),
            "boot-library-edges-incomplete: 3 hackage boot librar(ies), 2 with dependencies not in the document, 1 without dependency data"
        );
        assert!(!c.to_reason_string().contains(';'));
    }
}
