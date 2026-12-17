//! Spec 1537 (#1566, #1538), research R2: the document root's direct
//! dependency targets, computed once for every consumer.
//!
//! Before this module the rule "attach every graph-top to a root that has
//! no edges" lived in four copies: the CycloneDX dependency builder, the
//! SPDX 2.3 and SPDX 3 document builders, and the graph-completeness
//! classifier that mirrors them. Each was patched separately, and they
//! drifted. They added root anchors on different sides of the gate, so a
//! git submodule switched the fallback off in two formats and not the
//! third, and the classifier never saw anchors at all, so every document
//! said `complete`. They also disagreed about which roots get the fallback,
//! which edges close it, and whether nested components count.
//!
//! The rule, one definition for all four:
//!
//! - **Gate.** The root reaches every graph-top only when the scan is an
//!   explicit image, or has no main module (spec 1972, #2014). It is a
//!   property of the scan, computed once per document by
//!   [`attaches_graph_tops`] over the components *before* a named root
//!   demotes its main modules, so naming the root cannot change it. Until
//!   spec 1972 the gate closed on any relationship from the root, so a named
//!   root's edges to the main modules, or a promoted root's own
//!   dependencies, switched it off, and the flag decided reach.
//! - **Installed packages.** A package an installed-package database lists
//!   is a graph-top the root reaches whatever the gate
//!   ([`is_installed_package`]).
//! - **Main modules.** Every root reaches the scan's main modules
//!   (`graph_completeness::root_main_modules`), as ordinary relationships.
//! - **Anchors** are root edges supplied out of band: a supplement's
//!   subject's dependencies (#1009), top-level git submodules (spec 1530)
//!   and requirements declared at the scan root (spec 1537). They are added
//!   whatever the gate.
//! - **Graph-tops** are components with no container (`parent_purl` is
//!   `None`) that no relationship targets. A nested component is reached
//!   through its container, not as a dependency of the root.

use std::collections::{BTreeSet, HashSet};

use waybill_common::resolution::{Relationship, ResolvedComponent};

use crate::generate::root_selector::ScanTargetKind;

/// Spec 1972 (#2014): whether the root reaches every graph-top. An image
/// contains everything installed in it, and a scan with no project has
/// nothing else for its root to reach; a directory with projects is those
/// projects, and what none of them reaches is an orphan with a reason.
///
/// `components` must be the scan's components before a named root's
/// demotion (`root_selector::apply_main_module_drop_or_demote`), which
/// removes the main-module role this reads.
pub(crate) fn attaches_graph_tops(components: &[ResolvedComponent], kind: ScanTargetKind) -> bool {
    kind == ScanTargetKind::ExplicitImage
        || !components.iter().any(crate::generate::root_selector::is_main_module)
}

/// Spec 1972: a package an installed-package database lists (dpkg, apk, the
/// rpm database, pacman, opkg, Homebrew), or an installed library's own
/// record (a pkg-config file, a CMake package config or version file). The
/// root reaches it whether or not the scan has projects: it is the scanned
/// tree's contents, as an image's packages are, not a dependency a project
/// failed to declare. Not the `deployed` tier alone, which pip, npm and
/// Composer installs share, where an unreached package is an orphan with
/// its own reason; and not a binary no package owns, which stays an
/// `unowned-binary` orphan in a scan with projects.
pub(crate) fn is_installed_package(c: &ResolvedComponent) -> bool {
    use waybill_common::types::vocab::{EvidenceKind, SbomTier, SourceMechanism};
    if matches!(
        waybill_common::types::vocab::source_mechanism(&c.extra_annotations),
        Some(SourceMechanism::PkgConfig | SourceMechanism::CmakePackageVersion | SourceMechanism::CmakePackageConfig)
    ) {
        return true;
    }
    match c.evidence_kind {
        Some(
            EvidenceKind::RpmdbSqlite
            | EvidenceKind::AlpmLocalDb
            | EvidenceKind::OpkgStatusDb
            | EvidenceKind::BrewInstallReceipt
            | EvidenceKind::BrewCaskMetadata,
        ) => true,
        _ => matches!(c.purl.ecosystem(), "deb" | "apk") && c.sbom_tier == Some(SbomTier::Deployed),
    }
}

/// The root's direct targets that do not come from a relationship sourced
/// at the root: present anchors, plus the graph-tops when `attach`, and the
/// installed packages among them always ([`is_installed_package`]). Emitters
/// add an edge for each. Sorted, and never contains `root_ref` or a
/// relationship target the root already has.
pub(crate) fn synthesized_root_targets(
    components: &[ResolvedComponent],
    relationships: &[Relationship],
    root_ref: &str,
    anchors: &[String],
    attach: bool,
) -> BTreeSet<String> {
    let present: HashSet<&str> = components.iter().map(|c| c.purl.as_str()).collect();
    let existing: HashSet<&str> = relationships
        .iter()
        .filter(|r| r.from == root_ref)
        .map(|r| r.to.as_str())
        .collect();
    let mut out: BTreeSet<String> = anchors
        .iter()
        .filter(|a| present.contains(a.as_str()))
        .cloned()
        .collect();
    if !root_ref.is_empty() {
        let depended_on: HashSet<&str> = relationships.iter().map(|r| r.to.as_str()).collect();
        out.extend(
            components
                .iter()
                .filter(|c| c.parent_purl.is_none())
                .filter(|c| attach || is_installed_package(c))
                .map(|c| c.purl.as_str())
                .filter(|p| !depended_on.contains(p))
                .map(str::to_string),
        );
    }
    out.retain(|t| t != root_ref && !existing.contains(t.as_str()));
    out
}

/// Every direct target of the root: relationships sourced at the root, plus
/// [`synthesized_root_targets`].
pub(crate) fn root_targets(
    components: &[ResolvedComponent],
    relationships: &[Relationship],
    root_ref: &str,
    anchors: &[String],
    attach: bool,
) -> BTreeSet<String> {
    let mut out: BTreeSet<String> = relationships
        .iter()
        .filter(|r| r.from == root_ref)
        .map(|r| r.to.clone())
        .collect();
    out.extend(synthesized_root_targets(components, relationships, root_ref, anchors, attach));
    out
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;
    use crate::generate::graph_completeness::test_support::{mk_component as make_component, mk_rel as rel};

    const ROOT: &str = "pkg:generic/waybill-fixture-root@0.0.0";
    const A: &str = "pkg:pypi/waybill-fixture-a@1.0.0";
    const B: &str = "pkg:pypi/waybill-fixture-b@2.0.0";
    const DEP: &str = "pkg:generic/waybill-fixture-dep@1";
    const C: &str = "pkg:pypi/waybill-fixture-c@3.0.0";

    fn s(items: &[&str]) -> BTreeSet<String> {
        items.iter().map(|x| x.to_string()).collect()
    }

    fn main_module(purl: &str) -> ResolvedComponent {
        let mut c = make_component(purl);
        c.extra_annotations
            .insert("waybill:component-role".to_string(), serde_json::json!("main-module"));
        c
    }

    #[test]
    fn anchors_attach_with_the_gate_open_or_closed() {
        let comps = vec![make_component(A), make_component(B), make_component(DEP)];
        assert_eq!(root_targets(&comps, &[], ROOT, &[DEP.to_string()], true), s(&[A, B, DEP]));
        assert_eq!(root_targets(&comps, &[], ROOT, &[DEP.to_string()], false), s(&[DEP]));
    }

    #[test]
    fn a_closed_gate_keeps_relationships_and_anchors() {
        let comps = vec![make_component(A), make_component(C), make_component(DEP)];
        let got = root_targets(&comps, &[rel(ROOT, C)], ROOT, &[DEP.to_string()], false);
        assert_eq!(got, s(&[C, DEP]), "A is not a declared target and the gate is closed");
    }

    /// Spec 1972: a relationship from the root no longer closes the gate.
    #[test]
    fn an_open_gate_attaches_whatever_the_root_already_targets() {
        let comps = vec![make_component(A), make_component(C)];
        assert_eq!(root_targets(&comps, &[rel(ROOT, C)], ROOT, &[], true), s(&[A, C]));
    }

    #[test]
    fn a_nested_component_is_not_a_graph_top() {
        let mut nested = make_component("pkg:generic/waybill-fixture-nested@1");
        nested.parent_purl = Some(A.to_string());
        let comps = vec![make_component(A), nested];
        assert_eq!(root_targets(&comps, &[], ROOT, &[], true), s(&[A]));
    }

    #[test]
    fn a_depended_on_component_is_not_a_graph_top() {
        let comps = vec![make_component(A), make_component(B)];
        let rels = vec![rel(A, B)];
        assert_eq!(root_targets(&comps, &rels, ROOT, &[], true), s(&[A]));
    }

    #[test]
    fn the_root_is_never_its_own_target_and_a_missing_anchor_is_dropped() {
        let comps = vec![make_component(ROOT), make_component(A)];
        let got = root_targets(&comps, &[], ROOT, &[ROOT.to_string(), "pkg:generic/waybill-fixture-gone@1".to_string()], true);
        assert_eq!(got, s(&[A]));
    }

    #[test]
    fn synthesized_targets_exclude_existing_root_edges() {
        let comps = vec![make_component(C), make_component(DEP)];
        let got = synthesized_root_targets(&comps, &[rel(ROOT, C)], ROOT, &[C.to_string(), DEP.to_string()], false);
        assert_eq!(got, s(&[DEP]));
    }

    /// Spec 1972: the gate is a property of the scan. A main module anywhere
    /// closes it for a directory; an image keeps it open; no main module
    /// opens it.
    #[test]
    fn the_gate_is_decided_by_the_scan() {
        let none = vec![make_component(A), make_component(B)];
        let with_project = vec![make_component(A), main_module(C)];
        assert!(attaches_graph_tops(&none, ScanTargetKind::Path));
        assert!(!attaches_graph_tops(&with_project, ScanTargetKind::Path));
        assert!(attaches_graph_tops(&with_project, ScanTargetKind::ExplicitImage));
        assert!(attaches_graph_tops(&none, ScanTargetKind::NixClosure));
        let mut nested = main_module(DEP);
        nested.parent_purl = Some(A.to_string());
        assert!(
            !attaches_graph_tops(&[make_component(A), nested], ScanTargetKind::Path),
            "a nested main module is a project too: a named root keeps it"
        );
    }

    /// Spec 1972: an installed-package database's packages are the tree's
    /// contents, reached with the gate closed; a `deployed` pip package is
    /// not one of them.
    #[test]
    fn installed_packages_are_reached_with_the_gate_closed() {
        use waybill_common::types::vocab::{EvidenceKind, SbomTier};
        let mut deb = make_component("pkg:deb/debian/waybill-fixture-libalpha@1.2.3-1?arch=amd64");
        deb.sbom_tier = Some(SbomTier::Deployed);
        let mut brew = make_component("pkg:brew/waybill-fixture-keg@1.0");
        brew.evidence_kind = Some(EvidenceKind::BrewInstallReceipt);
        let mut wheel = make_component(A);
        wheel.sbom_tier = Some(SbomTier::Deployed);
        let mut pc = make_component("pkg:generic/waybill-fixture-pc@3.1");
        waybill_common::types::vocab::set_source_mechanism(
            &mut pc.extra_annotations,
            waybill_common::types::vocab::SourceMechanism::PkgConfig,
        );
        let comps = vec![deb, brew, wheel, pc, main_module(C)];
        let got = root_targets(&comps, &[], ROOT, &[], false);
        assert_eq!(
            got,
            s(&[
                "pkg:deb/debian/waybill-fixture-libalpha@1.2.3-1?arch=amd64",
                "pkg:brew/waybill-fixture-keg@1.0",
                "pkg:generic/waybill-fixture-pc@3.1",
            ])
        );
    }

    /// Contract I-4: every target is a relationship target, an anchor, or,
    /// only while the gate is open, a graph-top without a container.
    #[test]
    fn every_target_is_declared_anchored_or_an_open_gate_graph_top() {
        let mut nested = make_component("pkg:generic/waybill-fixture-nested@1");
        nested.parent_purl = Some(A.to_string());
        let cases: Vec<(Vec<ResolvedComponent>, Vec<Relationship>, Vec<String>)> = vec![
            (vec![make_component(A), make_component(B), nested.clone()], vec![], vec![]),
            (vec![make_component(A), make_component(B), main_module(C)], vec![rel(ROOT, C)], vec![A.to_string()]),
            (vec![make_component(A), make_component(B)], vec![rel(A, B)], vec![DEP.to_string()]),
        ];
        for (comps, rels, anchors) in cases {
            let open = attaches_graph_tops(&comps, ScanTargetKind::Path);
            for t in root_targets(&comps, &rels, ROOT, &anchors, open) {
                let declared = rels.iter().any(|r| r.from == ROOT && r.to == t);
                let anchored = anchors.contains(&t);
                let top = comps.iter().any(|c| c.purl.as_str() == t && c.parent_purl.is_none())
                    && !rels.iter().any(|r| r.to == t);
                assert!(declared || anchored || (open && top), "{t} is not licensed");
            }
        }
    }
}
