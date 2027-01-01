//! FR-007 (milestone 961, spec 1973): a flake's own inputs attach to the
//! project that builds with them. A pass over every reader's components, so
//! it is the scanner's, not the Nix reader's (spec 2025).

use std::collections::BTreeMap;
use std::path::Path;

use serde_json::json;

use crate::scan_fs::package_db::nix::ROOT_INPUT_KEY;

/// FR-007 — attach the flake's own inputs to the project that builds with them.
///
/// Runs after every reader, because the thing an input attaches to comes from a
/// different reader entirely: the project's main module. A reader cannot emit
/// this edge from where it sits — relationships are built from `entry.depends`
/// resolved by name with `from` set to the entry's own PURL, and the document
/// root is chosen by the root selector at emit time.
///
/// Exactly the inputs the lockfile's root node declares are attached, as
/// recorded by the reader in [`ROOT_INPUT_KEY`] (`package_db::nix`). This is read from the
/// lockfile, not inferred from edge shape: an input the root declares AND
/// another input reaches through `follows` (nixpkgs, almost always) is still a
/// direct input of the project. An input only other inputs declare keeps its
/// edge from that declarer alone (FR-008).
///
/// The edge is emitted as `DependsOn` and rewritten to `BuildDependsOn` by
/// `apply_lifecycle_scope_to_edges`, because every emitted input carries
/// `LifecycleScope::Build`.
///
/// Spec 1973: the owners are the owner index's (`OwnerIndex::flake_owners`):
/// every main module of the nearest directory, from the flake's own up to
/// the scan root, that holds a project, or the submodule when that is all
/// there is. A flake with no project above it returns its root inputs,
/// which become the document's subject's anchors. Runs before
/// de-duplication, while each input still has one lock path.
pub(crate) fn attach_inputs_to_projects(
    components: &[waybill_common::resolution::ResolvedComponent],
    relationships: &mut Vec<waybill_common::resolution::Relationship>,
    scan_root: &Path,
    mode: crate::scan_fs::ScanMode,
    submodule_dirs: &BTreeMap<std::path::PathBuf, String>,
) -> Vec<waybill_common::types::purl::Purl> {
    use crate::scan_fs::declared_attach::{relative, FlakeOwners, OwnerIndex};
    use waybill_common::resolution::{EnrichmentProvenance, Relationship, RelationshipType};

    let flake_inputs: Vec<&waybill_common::resolution::ResolvedComponent> = components
        .iter()
        .filter(|c| c.source_type.as_deref() == Some("nix-flake-input"))
        .filter(|c| c.extra_annotations.get(ROOT_INPUT_KEY) == Some(&json!(true)))
        .collect();
    if flake_inputs.is_empty() {
        return Vec::new();
    }

    // Spec 1973 (FR-001): the owner index requirements files and CMake
    // fetches use, so any ecosystem's main module, or a submodule, owns a
    // flake, by its own directory.
    let index = OwnerIndex::build(components, submodule_dirs, scan_root, mode);
    let canonical_root = std::fs::canonicalize(scan_root).unwrap_or_else(|_| scan_root.to_path_buf());
    let mut anchors: Vec<waybill_common::types::purl::Purl> = Vec::new();
    let mut added = 0usize;
    for input in &flake_inputs {
        let Some(flake_path) = input.evidence.source_file_paths.first() else {
            continue;
        };
        let Some(rel) = relative(flake_path, scan_root, &canonical_root) else {
            continue;
        };
        match index.flake_owners(&rel) {
            // FR-005: no project from the flake's directory up to the root.
            FlakeOwners::Subject => anchors.push(input.purl.clone()),
            FlakeOwners::Projects(owners) => {
                for owner in owners {
                    if owner.as_str() == input.purl.as_str() {
                        continue;
                    }
                    relationships.push(Relationship {
                        from: owner.as_str().to_string(),
                        to: input.purl.as_str().to_string(),
                        relationship_type: RelationshipType::DependsOn,
                        provenance: EnrichmentProvenance {
                            source: flake_path.clone(),
                            data_type: "nix-flake-input".to_string(),
                        },
                    });
                    added += 1;
                }
            }
        }
    }
    if added > 0 {
        tracing::info!(
            target: "waybill::scan_fs::package_db::nix",
            edges = added,
            "nix: attached flake inputs to the projects they build (FR-007, build-scoped)"
        );
    }
    anchors.sort_by(|a, b| a.as_str().cmp(b.as_str()));
    anchors.dedup_by(|a, b| a.as_str() == b.as_str());
    if !anchors.is_empty() {
        tracing::debug!(target: "waybill::scan_fs::package_db::nix", anchors = anchors.len(), "nix: flake inputs no project owns are the subject's (spec 1973)");
    }
    anchors
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;
    use crate::scan_fs::package_db::nix::LOCK_REFERENCED_KEY;

    fn rc(purl: &str, source_type: &str, path: &str) -> waybill_common::resolution::ResolvedComponent {
        use waybill_common::resolution::{ResolutionEvidence, ResolutionTechnique};
        let p = waybill_common::types::purl::Purl::new(purl).unwrap();
        waybill_common::resolution::ResolvedComponent {
            build_inclusion: None,
            artifact_presence: None,
            scope_evidence: None,
            name: p.name().to_string(),
            version: p.version().unwrap_or("0.0.0").to_string(),
            purl: p,
            evidence: ResolutionEvidence {
                technique: ResolutionTechnique::PackageDatabase,
                confidence: 1.0,
                source_connection_ids: vec![],
                source_file_paths: vec![path.to_string()],
                deps_dev_match: None,
                also: Vec::new(),
            },
            licenses: vec![],
            concluded_licenses: vec![],
            hashes: vec![],
            supplier: None,
            cpes: vec![],
            advisories: vec![],
            occurrences: vec![],
            lifecycle_scope: None,
            requirement_ranges: Vec::new(),
            source_type: Some(source_type.to_string()),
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
            external_references: vec![],
            extra_annotations: if source_type.ends_with("main-module") {
                [("waybill:component-role".to_string(), json!("main-module"))].into_iter().collect()
            } else {
                Default::default()
            },
            binary_role: None,
        }
    }

    /// Spec 1973: the flake attach over a scan rooted at `/r`, with no
    /// submodules; returns the flake root anchors as strings. Main modules
    /// record root-relative manifest paths, as readers' paths are by this
    /// pass; flake inputs may be absolute, which the owner index relativizes.
    fn attach(
        components: &[waybill_common::resolution::ResolvedComponent],
        rels: &mut Vec<waybill_common::resolution::Relationship>,
    ) -> Vec<String> {
        attach_inputs_to_projects(components, rels, Path::new("/r"), crate::scan_fs::ScanMode::Path, &BTreeMap::new())
            .into_iter()
            .map(|p| p.as_str().to_string())
            .collect()
    }

    /// A flake input as the reader emits it for a root-declared input.
    fn root_input(mut c: waybill_common::resolution::ResolvedComponent) -> waybill_common::resolution::ResolvedComponent {
        c.extra_annotations.insert(ROOT_INPUT_KEY.to_string(), json!(true));
        c
    }

    fn edges(rels: &[waybill_common::resolution::Relationship]) -> Vec<(String, String)> {
        let mut v: Vec<_> = rels.iter().map(|r| (r.from.clone(), r.to.clone())).collect();
        v.sort();
        v
    }

    /// FR-007 — a root-declared input attaches to the project that builds it.
    #[test]
    fn a_root_declared_input_attaches_to_the_projects_main_module() {
        let components = vec![
            rc("pkg:hackage/proj@1.0", "hackage-main-module", "proj.cabal"),
            root_input(rc("pkg:github/o/nixpkgs@abc", "nix-flake-input", "/r/flake.lock")),
        ];
        let mut rels = Vec::new();
        attach(&components, &mut rels);
        assert_eq!(rels.len(), 1, "expected one project->input edge, got {rels:?}");
        assert_eq!(rels[0].from, "pkg:hackage/proj@1.0");
        assert_eq!(rels[0].to, "pkg:github/o/nixpkgs@abc");
    }

    /// FR-008 — an input only another input declares is NOT re-parented.
    #[test]
    fn a_transitively_declared_input_is_not_attached_to_the_project() {
        let components = vec![
            rc("pkg:hackage/proj@1.0", "hackage-main-module", "proj.cabal"),
            root_input(rc("pkg:github/o/parent@aaa", "nix-flake-input", "/r/flake.lock")),
            rc("pkg:github/o/child@bbb", "nix-flake-input", "/r/flake.lock"),
        ];
        let mut rels = Vec::new();
        attach(&components, &mut rels);
        assert_eq!(
            edges(&rels),
            vec![("pkg:hackage/proj@1.0".to_string(), "pkg:github/o/parent@aaa".to_string())],
            "the child is declared by its parent input, not the root (FR-008)"
        );
    }

    /// FR-007 — the slack-web shape. The root declares nixpkgs AND another input
    /// reaches it through `follows`. It is still the project's own input; an
    /// earlier version attached only inputs nothing else pointed at, and
    /// dropped this edge on every flake whose inputs follow the root's nixpkgs.
    #[test]
    fn a_root_input_that_is_also_followed_still_attaches_to_the_project() {
        use waybill_common::resolution::{EnrichmentProvenance, Relationship, RelationshipType};
        let components = vec![
            rc("pkg:hackage/proj@1.0", "hackage-main-module", "proj.cabal"),
            root_input(rc("pkg:github/o/hooks@aaa", "nix-flake-input", "/r/flake.lock")),
            root_input(rc("pkg:github/o/nixpkgs@bbb", "nix-flake-input", "/r/flake.lock")),
        ];
        let mut rels = vec![Relationship {
            from: "pkg:github/o/hooks@aaa".to_string(),
            to: "pkg:github/o/nixpkgs@bbb".to_string(),
            relationship_type: RelationshipType::DependsOn,
            provenance: EnrichmentProvenance {
                source: "/r/flake.lock".to_string(),
                data_type: "package-database-depends".to_string(),
            },
        }];
        attach(&components, &mut rels);
        assert!(
            edges(&rels).contains(&(
                "pkg:hackage/proj@1.0".to_string(),
                "pkg:github/o/nixpkgs@bbb".to_string()
            )),
            "nixpkgs is root-declared; the follows edge from hooks does not make it \
             hooks' input instead of the project's. got {rels:?}"
        );
    }

    #[test]
    fn the_marker_is_never_emitted() {
        assert!(waybill_common::types::annotation_keys::is_internal_emission_key(ROOT_INPUT_KEY));
        assert!(waybill_common::types::annotation_keys::is_internal_emission_key(LOCK_REFERENCED_KEY));
    }

    /// FR-011 — a flake in one directory does not attach to another directory's
    /// project. The #938 scoping rule, applied to this edge too.
    #[test]
    fn a_flake_attaches_to_the_nearest_project_not_an_unrelated_one() {
        let components = vec![
            rc("pkg:hackage/outer@1.0", "hackage-main-module", "outer.cabal"),
            rc("pkg:hackage/inner@2.0", "hackage-main-module", "sub/inner.cabal"),
            root_input(rc("pkg:github/o/dep@abc", "nix-flake-input", "/r/sub/flake.lock")),
        ];
        let mut rels = Vec::new();
        attach(&components, &mut rels);
        assert_eq!(rels.len(), 1);
        assert_eq!(
            rels[0].from, "pkg:hackage/inner@2.0",
            "the flake in /r/sub belongs to the project in /r/sub, not the outer one"
        );
    }

    /// The moat shape: a root flake beside the root project, with a nested
    /// example project. The flake is the root project's. An earlier version
    /// took the longest matching directory and gave it to the example.
    #[test]
    fn a_root_flake_belongs_to_the_root_project_not_a_nested_one() {
        let components = vec![
            rc("pkg:hackage/moat@0.1", "hackage-main-module", "moat.cabal"),
            rc("pkg:hackage/readme@0.1", "hackage-main-module", "examples/readme/readme.cabal"),
            root_input(rc("pkg:github/o/nixpkgs@abc", "nix-flake-input", "/r/flake.lock")),
        ];
        let mut rels = Vec::new();
        attach(&components, &mut rels);
        assert_eq!(
            edges(&rels),
            vec![("pkg:hackage/moat@0.1".to_string(), "pkg:github/o/nixpkgs@abc".to_string())]
        );
    }

    /// Spec 1973 (clarification 1): a project below a flake does not own it,
    /// unique or not; with nothing beside or above it, the flake's root
    /// inputs are the document's subject's.
    #[test]
    fn a_project_below_the_flake_does_not_own_it_the_subject_does() {
        for components in [
            vec![
                rc("pkg:hackage/a@1", "hackage-main-module", "pkgs/a/a.cabal"),
                rc("pkg:hackage/deep@1", "hackage-main-module", "pkgs/a/x/deep.cabal"),
                root_input(rc("pkg:github/o/nixpkgs@abc", "nix-flake-input", "/r/flake.lock")),
            ],
            vec![
                rc("pkg:hackage/a@1", "hackage-main-module", "pkgs/a/a.cabal"),
                rc("pkg:hackage/b@1", "hackage-main-module", "pkgs/b/b.cabal"),
                root_input(rc("pkg:github/o/nixpkgs@abc", "nix-flake-input", "/r/flake.lock")),
            ],
        ] {
            let mut rels = Vec::new();
            let anchors = attach(&components, &mut rels);
            assert!(rels.is_empty(), "got {rels:?}");
            assert_eq!(anchors, vec!["pkg:github/o/nixpkgs@abc".to_string()]);
        }
    }

    /// Directories compare as paths: `/r/foo` does not contain `/r/foobar`.
    #[test]
    fn directory_matching_is_by_path_component_not_string_prefix() {
        let components = vec![
            rc("pkg:hackage/other@1", "hackage-main-module", "foobar/other.cabal"),
            root_input(rc("pkg:github/o/nixpkgs@abc", "nix-flake-input", "/r/foo/flake.lock")),
        ];
        let mut rels = Vec::new();
        attach(&components, &mut rels);
        assert!(rels.is_empty(), "got {rels:?}");
    }

    /// Spec 1973 (tasks clarification): a project above the flake owns it
    /// when nothing nearer does (#961 ruled the opposite).
    #[test]
    fn a_project_above_the_flake_owns_it_when_nothing_nearer_does() {
        let components = vec![
            rc("pkg:hackage/outer@1", "hackage-main-module", "outer.cabal"),
            root_input(rc("pkg:github/o/nixpkgs@abc", "nix-flake-input", "/r/sub/flake.lock")),
        ];
        let mut rels = Vec::new();
        let anchors = attach(&components, &mut rels);
        assert_eq!(edges(&rels), vec![("pkg:hackage/outer@1".to_string(), "pkg:github/o/nixpkgs@abc".to_string())]);
        assert!(anchors.is_empty());
    }

    /// Spec 1973 (#2026): any ecosystem's main module owns a flake, a cargo
    /// crate by the directory its reader's hint names, not its lockfile's.
    #[test]
    fn a_crate_owns_the_flake_in_its_own_directory() {
        let mut a = rc("pkg:cargo/a@0.1.0", "x", "/r/Cargo.lock");
        a.extra_annotations.insert("waybill:component-role".to_string(), json!("main-module"));
        a.extra_annotations.insert(waybill_catalog::entry::MANIFEST_DIR_KEY.to_string(), json!("path+file:///r/tools/a"));
        let mut b = rc("pkg:cargo/b@0.1.0", "x", "/r/Cargo.lock");
        b.extra_annotations.insert("waybill:component-role".to_string(), json!("main-module"));
        b.extra_annotations.insert(waybill_catalog::entry::MANIFEST_DIR_KEY.to_string(), json!("path+file:///r/tools/b"));
        let components = vec![a, b, root_input(rc("pkg:github/o/nixpkgs@abc", "nix-flake-input", "/r/tools/a/flake.lock"))];
        let mut rels = Vec::new();
        let anchors = attach(&components, &mut rels);
        assert_eq!(edges(&rels), vec![("pkg:cargo/a@0.1.0".to_string(), "pkg:github/o/nixpkgs@abc".to_string())]);
        assert!(anchors.is_empty());
    }
}
