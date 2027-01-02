//! Spec 1538 (#1516), research R6: a CMake fetch is a dependency of the
//! project that declares it. The owner is spec 1537's: the nearest
//! enclosing main module or git submodule, up to and including the scan
//! root, found through the same `OwnerIndex`. A declaring file with no
//! owner makes the fetch a declared root anchor. On TheRock the owners are
//! the submodules (`rocm-libraries`, `rocm-systems`, …).

use std::collections::HashSet;
use std::path::Path;

use waybill_common::resolution::{EnrichmentProvenance, Relationship, RelationshipType, ResolvedComponent};

use super::cmake_search_pair::SearchRewrites;
use super::declared_attach::{relative, DeclaredAttachment, OwnerIndex};

/// What a native declaration is, for the edge's provenance; `None` for a
/// component that is not one.
///
/// A CMake fetch, or (spec 1614, research R8) a CMake package search: both
/// are a dependency of the project whose file declares them. Before spec
/// 1614 a package search reached the root only through the graph-top
/// fallback, which strands it once the root has any other edge. Spec 1995
/// (#1584): so did a `vcpkg.json` port and a Conan requirement beside
/// another ecosystem's project, orphaned there.
fn native_declaration(c: &ResolvedComponent) -> Option<&'static str> {
    use waybill_common::types::vocab::SourceMechanism;
    match waybill_common::types::vocab::source_mechanism(&c.extra_annotations)? {
        SourceMechanism::CmakeFetchcontent
        | SourceMechanism::CmakeFetchcontentGit
        | SourceMechanism::CmakeFetchcontentUrl
        | SourceMechanism::CmakeExternalproject
        | SourceMechanism::CmakeFindPackage
        | SourceMechanism::CmakePkgCheckModules => Some("cmake-fetch-declaration"),
        SourceMechanism::VcpkgManifest => Some("vcpkg-manifest-declaration"),
        SourceMechanism::ConanRecipe => Some("conan-recipe-declaration"),
        _ => None,
    }
}

/// One edge from each declaring file's owner; a file with no owner gives a
/// root anchor. No self-edge and no duplicate of an existing edge.
pub fn attach(
    components: &[ResolvedComponent],
    relationships: &[Relationship],
    index: &OwnerIndex,
    scan_root: &Path,
) -> DeclaredAttachment {
    let canonical_root = std::fs::canonicalize(scan_root).unwrap_or_else(|_| scan_root.to_path_buf());
    let mut seen: HashSet<(String, String)> =
        relationships.iter().map(|r| (r.from.clone(), r.to.clone())).collect();
    let mut out = DeclaredAttachment::default();
    for (c, kind) in components.iter().filter_map(|c| native_declaration(c).map(|kind| (c, kind))) {
        for p in &c.evidence.source_file_paths {
            let Some(rel) = relative(p, scan_root, &canonical_root) else { continue };
            match index.owner_of(&rel) {
                Some(owner) if owner == c.purl.as_str() => {}
                Some(owner) => {
                    if seen.insert((owner.to_string(), c.purl.as_str().to_string())) {
                        out.edges.push(Relationship {
                            from: owner.to_string(),
                            to: c.purl.as_str().to_string(),
                            relationship_type: RelationshipType::DependsOn,
                            provenance: EnrichmentProvenance {
                                source: rel.to_string_lossy().into_owned(),
                                data_type: kind.to_string(),
                            },
                        });
                    }
                }
                None => {
                    out.root_anchors.insert(c.purl.as_str().to_string());
                }
            }
        }
    }
    tracing::debug!(target: "waybill::scan_fs::cmake_fetch_attach", edges = out.edges.len(), root_anchors = out.root_anchors.len(), "cmake fetches: attached");
    out
}

/// Spec 1653 US3 (FR-009): an edge from the owner of each build's
/// `CMakeLists.txt` to each component its units compiled against. No
/// self-edge, no duplicate; a file with no owner gives no edge (the
/// declaration edges already anchor the target).
/// What compile evidence gave: the new edges, and how many edges in the
/// graph it supports (C246 `compile-edges`, #1717 review). An edge a
/// declaration already gives is supported but not added again.
pub struct CompileAttach {
    pub edges: Vec<Relationship>,
    pub supported: usize,
    /// Spec 1673 US1: distinct (owner, captured target) pairs whose target no
    /// component stands for after pairing (C246 `compile-edges-dropped`).
    pub dropped: usize,
}

/// The components a compile edge captured as `to` now lands on: the
/// components that absorbed it when pairing removed it (spec 1673 US1), else
/// itself; either way only components still present.
fn compile_targets(to: &str, rewrites: &SearchRewrites, present: &HashSet<&str>) -> Vec<String> {
    let candidates: Vec<String> = match rewrites.0.get(to) {
        Some(targets) => targets.iter().cloned().collect(),
        None => vec![to.to_string()],
    };
    candidates.into_iter().filter(|t| present.contains(t.as_str())).collect()
}

pub fn attach_compile(
    components: &[ResolvedComponent],
    relationships: &[Relationship],
    compile_edges: &[(std::path::PathBuf, String)],
    rewrites: &SearchRewrites,
    index: &OwnerIndex,
    scan_root: &Path,
) -> CompileAttach {
    let canonical_root = std::fs::canonicalize(scan_root).unwrap_or_else(|_| scan_root.to_path_buf());
    let present: HashSet<&str> = components.iter().map(|c| c.purl.as_str()).collect();
    let mut seen: HashSet<(String, String)> = relationships.iter().map(|r| (r.from.clone(), r.to.clone())).collect();
    let mut out = Vec::new();
    let mut supported: HashSet<(String, String)> = HashSet::new();
    let mut dropped: HashSet<(String, String)> = HashSet::new();
    for (file, captured) in compile_edges {
        let p = file.to_string_lossy();
        let Some(rel) = relative(&p, scan_root, &canonical_root) else { continue };
        let Some(owner) = index.owner_of(&rel) else { continue };
        let targets = compile_targets(captured, rewrites, &present);
        if targets.is_empty() {
            dropped.insert((owner.to_string(), captured.clone()));
            continue;
        }
        for to in targets {
            if owner == to {
                continue;
            }
            supported.insert((owner.to_string(), to.clone()));
            if seen.insert((owner.to_string(), to.clone())) {
                out.push(Relationship {
                    from: owner.to_string(),
                    to,
                    relationship_type: RelationshipType::DependsOn,
                    provenance: EnrichmentProvenance {
                        source: rel.to_string_lossy().into_owned(),
                        data_type: "cmake-compile-include".to_string(),
                    },
                });
            }
        }
    }
    tracing::debug!(
        target: "waybill::scan_fs::cmake_fetch_attach",
        edges = out.len(),
        supported = supported.len(),
        dropped = dropped.len(),
        "cmake compile includes: attached"
    );
    CompileAttach { edges: out, supported: supported.len(), dropped: dropped.len() }
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;
    use waybill_catalog::fixtures::mk_component;
    use std::collections::BTreeMap;
    use std::path::PathBuf;

    const ROOT: &str = "/nonexistent-waybill-fixture-root";

    fn fetch(purl: &str, files: &[&str]) -> ResolvedComponent {
        let mut c = mk_component(purl);
        c.evidence.source_file_paths = files.iter().map(|f| f.to_string()).collect();
        waybill_common::types::vocab::set_source_mechanism(&mut c.extra_annotations, waybill_common::types::vocab::SourceMechanism::CmakeFetchcontentUrl);
        c
    }

    /// Spec 1954: the mechanisms that mark a CMake declaration. It was a prefix
    /// check (`cmake-fetchcontent*`), so the plain `cmake-fetchcontent` a
    /// build tree records (spec 1653) counted; the variant list keeps it.
    /// Spec 1995 (#1584): a vcpkg manifest and a Conan recipe are native
    /// declarations too, each with its own provenance kind.
    #[test]
    fn s1954_s1995_the_native_declarations_are_these_eight() {
        use waybill_common::types::vocab::SourceMechanism;
        let declared = [
            (SourceMechanism::CmakeFetchcontent, "cmake-fetch-declaration"),
            (SourceMechanism::CmakeFetchcontentGit, "cmake-fetch-declaration"),
            (SourceMechanism::CmakeFetchcontentUrl, "cmake-fetch-declaration"),
            (SourceMechanism::CmakeExternalproject, "cmake-fetch-declaration"),
            (SourceMechanism::CmakeFindPackage, "cmake-fetch-declaration"),
            (SourceMechanism::CmakePkgCheckModules, "cmake-fetch-declaration"),
            (SourceMechanism::VcpkgManifest, "vcpkg-manifest-declaration"),
            (SourceMechanism::ConanRecipe, "conan-recipe-declaration"),
        ];
        for &m in SourceMechanism::ALL {
            let mut c = mk_component("pkg:generic/waybill-fixture-decl@1.0");
            waybill_common::types::vocab::set_source_mechanism(&mut c.extra_annotations, m);
            let expected = declared.iter().find(|(d, _)| *d == m).map(|(_, kind)| *kind);
            assert_eq!(native_declaration(&c), expected, "{m}");
        }
        assert_eq!(native_declaration(&mk_component("pkg:generic/waybill-fixture-none@1.0")), None);
    }

    #[test]
    fn a_submodule_owns_the_fetches_in_its_tree_and_the_rest_are_root_anchors() {
        let sub = "pkg:github/waybill-fixture/x@abc";
        let a = "pkg:generic/waybill-fixture-a@1.0";
        let b = "pkg:generic/waybill-fixture-b@1.0";
        let comps = [fetch(a, &["third_party/x/CMakeLists.txt"]), fetch(b, &["tools/CMakeLists.txt"])];
        let dirs: BTreeMap<PathBuf, String> = [(Path::new(ROOT).join("third_party/x"), sub.to_string())].into();
        let index = OwnerIndex::build(&comps, &dirs, Path::new(ROOT), crate::scan_fs::ScanMode::Path);
        let d = attach(&comps, &[], &index, Path::new(ROOT));
        let edges: Vec<(String, String)> = d.edges.iter().map(|r| (r.from.clone(), r.to.clone())).collect();
        assert_eq!(edges, vec![(sub.to_string(), a.to_string())]);
        assert_eq!(d.root_anchors.into_iter().collect::<Vec<_>>(), vec![b.to_string()]);
    }

    /// Spec 1614 research R8: a package search attaches as a fetch does
    /// (before, spec 1538 attached fetches only). Any other mechanism does not.
    #[test]
    fn fetches_and_package_searches_are_attached_and_nothing_else() {
        let with = |purl: &str, mechanism: &str| {
            let mut c = mk_component(purl);
            c.evidence.source_file_paths = vec!["sub/CMakeLists.txt".into()];
            c.extra_annotations.insert("waybill:source-mechanism".into(), serde_json::json!(mechanism));
            c
        };
        let comps = [
            with("pkg:generic/waybill-fixture-fp", "cmake-find-package"),
            with("pkg:generic/waybill-fixture-pc", "cmake-pkg-check-modules"),
            with("pkg:generic/waybill-fixture-other@1.0", "cmake-package-version"),
        ];
        let index = OwnerIndex::build(&[], &BTreeMap::new(), Path::new(ROOT), crate::scan_fs::ScanMode::Path);
        let d = attach(&comps, &[], &index, Path::new(ROOT));
        assert!(d.edges.is_empty());
        assert_eq!(
            d.root_anchors.into_iter().collect::<Vec<_>>(),
            vec!["pkg:generic/waybill-fixture-fp".to_string(), "pkg:generic/waybill-fixture-pc".to_string()]
        );
    }

    /// Spec 1673 US1: compile edges against `ROOT/app/CMakeLists.txt`, owned
    /// by the `app` submodule.
    fn compile(comps: &[ResolvedComponent], to: &str, rewrites: &SearchRewrites) -> CompileAttach {
        let owner = "pkg:github/waybill-fixture/app@abc";
        let dirs: BTreeMap<PathBuf, String> = [(Path::new(ROOT).join("app"), owner.to_string())].into();
        let index = OwnerIndex::build(comps, &dirs, Path::new(ROOT), crate::scan_fs::ScanMode::Path);
        let edges = vec![(Path::new(ROOT).join("app/CMakeLists.txt"), to.to_string())];
        attach_compile(comps, &[], &edges, rewrites, &index, Path::new(ROOT))
    }

    fn targets(c: &CompileAttach) -> Vec<&str> {
        c.edges.iter().map(|r| r.to.as_str()).collect()
    }

    /// A search pairing absorbed lands on the component that absorbed it.
    #[test]
    fn a_paired_search_target_is_rewritten_to_the_absorbing_component() {
        let search = "pkg:generic/waybill-fixture-foo";
        let record = "pkg:generic/waybill-fixture-foo@1.2.3";
        let comps = [mk_component(record)];
        let rewrites = SearchRewrites([(search.to_string(), [record.to_string()].into())].into());
        let c = compile(&comps, search, &rewrites);
        assert_eq!(targets(&c), vec![record]);
        assert_eq!((c.supported, c.dropped), (1, 0));
    }

    /// Pairing case 4 (a name the tree builds itself) leaves no component.
    #[test]
    fn a_search_nothing_absorbed_is_dropped_and_counted() {
        let search = "pkg:generic/waybill-fixture-intree";
        let rewrites = SearchRewrites([(search.to_string(), Default::default())].into());
        let c = compile(&[], search, &rewrites);
        assert!(c.edges.is_empty());
        assert_eq!((c.supported, c.dropped), (0, 1));
    }

    /// A captured target no component carries, for any other reason, is
    /// dropped too; one that is present is kept unchanged.
    #[test]
    fn an_absent_target_is_dropped_and_a_present_one_kept() {
        let kept = "pkg:generic/waybill-fixture-kept@1.0";
        let comps = [mk_component(kept)];
        let c = compile(&comps, "pkg:generic/waybill-fixture-gone@1.0", &SearchRewrites::default());
        assert!(c.edges.is_empty());
        assert_eq!(c.dropped, 1);
        let c = compile(&comps, kept, &SearchRewrites::default());
        assert_eq!(targets(&c), vec![kept]);
        assert_eq!(c.dropped, 0);
    }
}
