//! Spec 1671 (#1708) — the bootstrap compiler's boot libraries are not in the
//! artifact.
//!
//! A closure that builds GHC from source holds two compilers: the project's
//! (`ghc-9.10.3`) and the one that built it (`ghc-binary-9.8.4`). Milestones
//! 1276 and 1277 exempt a compiler-supplied boot library from every
//! non-runtime scope, because GHC links boot libraries into a static
//! executable from its own store path, where the runtime closure cannot see
//! them. That holds for the project's compiler only: the bootstrap compiler
//! builds the project's compiler, and none of its libraries is linked into
//! the project's output.
//!
//! Decided by the compiler's role, not by graph reachability. On
//! nix-closure-moat and -shellcheck a runtime package reaches the bootstrap
//! `base` through one edge suspected wrong (#1751); a reachability rule would
//! leave those libraries `required` and move when the edge is fixed
//! (research R3).
//!
//! Runs after `boot_library_edges::apply`, which adds the boot libraries
//! present ones reach (spec 1655), and before
//! `scan_fs::type_artifact_absent_edges`, which then types the edges into
//! them as build dependencies.

use waybill_common::resolution::{ArtifactPresence, ResolvedComponent, ScopeEvidence};

use crate::scan_fs::package_db::nix::haskell_packages::closure_compilers::ClosureCompilers;
use crate::scan_fs::package_db::nix::haskell_packages::ANN_BOOT_LIBRARY_COMPILER;

/// Mark every boot library of a bootstrap compiler not in the artifact, and
/// return how many were marked.
///
/// The compiler's role comes from the closure (`GhcRelease.bootstrap`, read
/// from the store path), matched on C218's label. A component that already
/// carries a presence is left as it is (FR-008): this pass assigns, it never
/// overrides.
pub(crate) fn apply(components: &mut [ResolvedComponent], compilers: Option<&ClosureCompilers>) -> usize {
    let Some(compilers) = compilers else {
        return 0;
    };
    // A bootstrap release that is also the project's compiler builds the
    // project, so its libraries are linked and keep the exemption.
    let project = compilers.project.as_ref().map(|r| r.label.as_str());
    let bootstrap: std::collections::HashSet<&str> = compilers
        .seen
        .iter()
        .filter(|r| r.bootstrap && Some(r.label.as_str()) != project)
        .map(|r| r.label.as_str())
        .collect();
    if bootstrap.is_empty() {
        return 0;
    }
    let mut marked = 0usize;
    for c in components.iter_mut() {
        if c.artifact_presence.is_some() {
            continue;
        }
        let Some(label) = c.extra_annotations.get(ANN_BOOT_LIBRARY_COMPILER).and_then(|v| v.as_str()) else {
            continue;
        };
        if !bootstrap.contains(label) {
            continue;
        }
        c.artifact_presence = Some(ArtifactPresence::NotInArtifact);
        c.scope_evidence = Some(ScopeEvidence::BootstrapCompiler);
        marked += 1;
    }
    marked
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;
    use crate::scan_fs::package_db::nix::haskell_packages::closure_compilers::GhcRelease;

    fn release(label: &str) -> GhcRelease {
        GhcRelease {
            version: label.rsplit('-').next().unwrap().to_string(),
            bootstrap: label.starts_with("ghc-binary-"),
            label: label.to_string(),
        }
    }

    fn compilers(project: Option<&str>, seen: &[&str]) -> ClosureCompilers {
        ClosureCompilers {
            project: project.map(release),
            seen: seen.iter().map(|l| release(l)).collect(),
            ..Default::default()
        }
    }

    fn boot(name: &str, version: &str, label: Option<&str>) -> ResolvedComponent {
        let mut c = crate::generate::graph_completeness::test_support::mk_component(&format!("pkg:hackage/{name}@{version}"));
        if let Some(l) = label {
            c.extra_annotations.insert(ANN_BOOT_LIBRARY_COMPILER.to_string(), serde_json::json!(l));
        }
        c
    }

    fn marked(c: &ResolvedComponent) -> bool {
        c.artifact_presence == Some(ArtifactPresence::NotInArtifact)
            && c.scope_evidence == Some(ScopeEvidence::BootstrapCompiler)
    }

    #[test]
    fn m1671_a_bootstrap_compilers_library_is_not_in_the_artifact() {
        let mut c = vec![boot("base", "4.19.2.0", Some("ghc-binary-9.8.4"))];
        let cc = compilers(Some("ghc-9.10.3"), &["ghc-9.10.3", "ghc-binary-9.8.4"]);
        assert_eq!(apply(&mut c, Some(&cc)), 1);
        assert!(marked(&c[0]));
    }

    #[test]
    fn m1671_a_project_compilers_library_is_left_alone() {
        let mut c = vec![boot("base", "4.20.2.0", Some("ghc-9.10.3"))];
        let cc = compilers(Some("ghc-9.10.3"), &["ghc-9.10.3", "ghc-binary-9.8.4"]);
        assert_eq!(apply(&mut c, Some(&cc)), 0);
        assert_eq!(c[0].artifact_presence, None);
        assert_eq!(c[0].scope_evidence, None);
    }

    /// A closure whose project is built by a binary GHC links that GHC's
    /// libraries: the role, not the `ghc-binary-` name, decides.
    #[test]
    fn m1671_a_binary_compiler_that_is_the_projects_is_left_alone() {
        let mut c = vec![boot("base", "4.19.2.0", Some("ghc-binary-9.8.4"))];
        let cc = compilers(Some("ghc-binary-9.8.4"), &["ghc-binary-9.8.4"]);
        assert_eq!(apply(&mut c, Some(&cc)), 0);
        assert_eq!(c[0].artifact_presence, None);
    }

    /// FR-008: assign only, never override.
    #[test]
    fn m1671_an_existing_presence_is_kept() {
        let mut c = vec![boot("base", "4.19.2.0", Some("ghc-binary-9.8.4"))];
        c[0].artifact_presence = Some(ArtifactPresence::ExemptCompilerSupplied);
        let cc = compilers(Some("ghc-9.10.3"), &["ghc-9.10.3", "ghc-binary-9.8.4"]);
        assert_eq!(apply(&mut c, Some(&cc)), 0);
        assert_eq!(c[0].artifact_presence, Some(ArtifactPresence::ExemptCompilerSupplied));
        assert_eq!(c[0].scope_evidence, None);
    }

    #[test]
    fn m1671_without_compilers_or_c218_nothing_is_marked() {
        let mut c = vec![boot("base", "4.19.2.0", Some("ghc-binary-9.8.4")), boot("text", "2.1", None)];
        assert_eq!(apply(&mut c, None), 0);
        let cc = compilers(Some("ghc-9.10.3"), &["ghc-9.10.3", "ghc-binary-9.8.4"]);
        let mut only_text = vec![boot("text", "2.1", None)];
        assert_eq!(apply(&mut only_text, Some(&cc)), 0);
        assert!(c.iter().all(|c| c.artifact_presence.is_none()));
    }
}
