//! Milestone 925 (#946) — Nix `flake.lock` reader.
//!
//! waybill claimed none of a Nix repository's files. On the reference
//! repository `waybill repo report` recorded 65 of 70 files unclaimed, every
//! Nix file among them — so the artefact that actually pins the build was
//! absent from the emitted document.
//!
//! `flake.lock` pins every input by exact revision with a hash. That is a
//! stronger pin than most lockfiles waybill already reads. This reader emits
//! one source-tier component per pinned input, connected to whatever declares
//! it.
//!
//! Scope is the lockfile. No Nix evaluation, no subprocess, no network
//! (SC-002). Resolving package versions *through* a pinned input — taking a
//! Haskell project from 0 resolved versions to 12 with source hashes — is a
//! separate feature (#947); it needs network, a revision-keyed cache, and a
//! decision about GHC boot libraries whose version belongs to the compiler.

pub(crate) mod closure;
pub(crate) mod declarations;
pub(crate) mod eval;
pub(crate) mod haskell_packages;
pub(crate) mod identity;
pub(crate) mod lockfile;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde_json::json;

use crate::scan_fs::walk_registry::{
    globset_from_patterns, ReaderId, ReaderRegistration, SharedWalkerContext,
};

use super::PackageDbEntry;
use lockfile::FlakeLockDocument;

/// Internal marker on an input the lockfile's root node declares directly,
/// consumed by [`attach_inputs_to_projects`] and never emitted (filtered by
/// `root_selector::is_internal_emission_key`).
pub const ROOT_INPUT_KEY: &str = "waybill:nix-root-input";

/// Spec 1972 (FR-010): internal marker on a node another node of the same
/// lock references (the root node included, follows resolved). Read by the
/// orphan classifier, which needs it because the edges themselves carry
/// bare names: a lock pinning two `nixpkgs` revisions resolves both edges to
/// one of them. Never emitted.
pub const LOCK_REFERENCED_KEY: &str = "waybill:nix-lock-referenced";

#[derive(Debug, Default)]
pub(crate) struct NixDiscoveredPaths {
    pub(crate) flake_locks: Vec<PathBuf>,
}

fn on_nix_file(path: &Path, ctx: &SharedWalkerContext<'_>) {
    let Some(state) = ctx.state::<Mutex<NixDiscoveredPaths>>(ReaderId::NIX) else {
        return;
    };
    let mut guard = match state.lock() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    };
    guard.flake_locks.push(path.to_path_buf());
}

/// Spec 1689: this reader as a cataloger. The one way it is run.
pub(crate) struct NixCataloger;

impl crate::scan_fs::catalog::Cataloger for NixCataloger {
    fn tags(&self) -> &'static [crate::scan_fs::catalog::Tag] {
        use crate::scan_fs::catalog::Tag::{Ecosystem, Evidence, Tier};
        &[Ecosystem("github"), Ecosystem("gitlab"), Ecosystem("sourcehut"), Ecosystem("generic"), Tier("source"), Evidence("lockfile")]
    }

    fn id(&self) -> crate::scan_fs::catalog::CatalogerId {
        crate::scan_fs::walk_registry::ReaderId::NIX
    }

    fn covers(&self) -> &'static [&'static str] {
        &["github", "gitlab", "sourcehut", "generic"]
    }

    fn registration(
        &self,
        _ctx: &crate::scan_fs::catalog::CatalogContext<'_>,
    ) -> anyhow::Result<crate::scan_fs::walk_registry::ReaderRegistration> {
        registration()
    }

    fn finalize(
        &self,
        _ctx: &crate::scan_fs::catalog::CatalogContext<'_>,
        registration: &crate::scan_fs::walk_registry::ReaderRegistration,
    ) -> Result<crate::scan_fs::catalog::CatalogOutput, crate::scan_fs::catalog::CatalogError> {
        Ok(crate::scan_fs::catalog::CatalogOutput::from_entries(finalize(extract_paths(registration))))
    }
}

/// FR-001 — discovery. No `on_dir` and no `descend_into`: the file is found
/// wherever the shared walker already goes (research R6).
fn registration() -> anyhow::Result<ReaderRegistration> {
    let patterns = globset_from_patterns(&["**/flake.lock"])?;
    Ok(ReaderRegistration {
        reader_id: ReaderId::NIX,
        state: Some(Arc::new(Mutex::new(NixDiscoveredPaths::default()))),
        patterns,
        on_file: Some(on_nix_file),
        on_dir: None,
        descend_into: None,
    })
}

fn extract_paths(registration: &ReaderRegistration) -> NixDiscoveredPaths {
    let Some(state_arc) = registration.state.as_ref() else {
        return NixDiscoveredPaths::default();
    };
    let Some(mutex) = state_arc.downcast_ref::<Mutex<NixDiscoveredPaths>>() else {
        return NixDiscoveredPaths::default();
    };
    let mut guard = match mutex.lock() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    };
    std::mem::take(&mut *guard)
}

/// Build the components for one lockfile.
///
/// Each lockfile governs the directory that contains it (FR-011). One never
/// speaks for another directory — the rule #938 established for Haskell
/// lockfiles, applied here from the start rather than after a defect.
fn emit_for_lockfile(path: &Path, doc: &FlakeLockDocument) -> Vec<PackageDbEntry> {
    let source_path = path.to_string_lossy().into_owned();

    // FR-004 — a `follows` alias names an existing pin. Collect the node keys
    // aliases resolve to so no second component is minted for one pin.
    let mut out: Vec<PackageDbEntry> = Vec::new();
    let root_inputs = doc.root_input_keys();
    let referenced: std::collections::HashSet<&str> = doc
        .nodes
        .values()
        .flat_map(|n| n.inputs.values())
        .filter_map(|edge| doc.resolve(edge))
        .collect();

    for (node_key, node, locked) in doc.emittable_nodes() {
        let Some(id) = identity::identify(node_key, locked) else {
            // FR-003 / FR-002: unpublishable type, or no revision. Recorded
            // rather than passed over silently (Principle VIII).
            tracing::debug!(
                lockfile = %path.display(),
                input = node_key,
                kind = %locked.kind,
                "nix: input not emitted — no publishable identity at a known revision"
            );
            continue;
        };

        // `waybill:source-type` is NOT written here. The typed `source_type`
        // field below is its carrier, and the emitters render both — writing
        // both is what makes the property appear twice on every component
        // (#940). Every other reader that sets both has the same defect; this
        // one does not add to it.
        let mut extra: BTreeMap<String, serde_json::Value> = BTreeMap::new();

        // FR-009a — the NAR hash, verbatim, SRI prefix intact, in an
        // annotation and never in a native checksum field. It is a SHA-256
        // over a NAR *serialization of a directory tree*, not over the
        // component's bytes, and it is base64 rather than hex; a native
        // checksum field would be wrong in both semantics and encoding, and a
        // consumer that verified it would be misled by a value that looks
        // correct. Principle IX over Principle V, settled in clarification Q2.
        if let Some(nar) = locked.nar_hash.as_deref() {
            extra.insert("waybill:nix-nar-hash".to_string(), json!(nar));
        }

        // FR-006 — what was asked for, when it differs from what was resolved.
        //
        // Two carriers because these are two facts. The pin STATE answers
        // "would re-locking move this?" for every input; the ref NAME says
        // which branch or tag, and only exists when the author wrote one.
        // Folding them into one string would make a value of `default-branch`
        // indistinguishable from a branch actually called `default-branch`.
        if let Some(orig) = node.original.as_ref() {
            let state = orig.pin_state(locked);
            if let Some(s) = state.as_annotation() {
                extra.insert("waybill:nix-original-pin-state".to_string(), json!(s));
            }
            if let lockfile::OriginalPinState::NamedRef(r) = state {
                extra.insert("waybill:nix-original-ref".to_string(), json!(r));
            }
        }

        if let Some(url) = id.source_url.as_deref() {
            // Spec 1640 (#1647, D7).
            let url = waybill::identifiers::sanitize::sanitize_declared_url(url, &source_path);
            extra.insert("waybill:source-url".to_string(), json!(url));
        }

        // FR-007 — which inputs the project itself declares is a fact of the
        // lockfile's root node, so it is recorded here rather than inferred
        // later from edge shape. Internal only; see `ROOT_INPUT_KEY`.
        if root_inputs.contains(node_key) {
            extra.insert(ROOT_INPUT_KEY.to_string(), json!(true));
        }
        if referenced.contains(node_key) {
            extra.insert(LOCK_REFERENCED_KEY.to_string(), json!(true));
        }

        // FR-008 — an input that declares its own inputs gets an edge to each,
        // rather than having them flattened onto the root. `Follows` edges
        // resolve to the node they alias, so an alias contributes an edge
        // without contributing a component.
        //
        // Spec 1973 (#2027): `depends` carries each target's package URL,
        // which the scan resolves exactly. A bare name resolved to whichever
        // component of that name the scan indexed last: another lock's
        // revision, or another repository of the same name in this lock.
        let depends: Vec<String> = node
            .inputs
            .values()
            .filter_map(|edge| doc.resolve(edge))
            .filter_map(|target_key| {
                doc.nodes
                    .get(target_key)
                    .and_then(|n| n.locked.as_ref())
                    .and_then(|l| identity::identify(target_key, l))
                    .map(|t| t.purl.as_str().to_string())
            })
            .collect();
        let depends = {
            let mut d = depends;
            d.sort();
            d.dedup();
            d
        };

        out.push(PackageDbEntry {
            extra_source_paths: Vec::new(),
            depends_ecosystem: None,
            purl: id.purl,
            name: id.name,
            version: id.version,
            arch: None,
            source_path: source_path.clone(),
            depends,
            maintainer: None,
            licenses: Vec::new(),
            // FR-007a — a flake input is part of the BUILD ENVIRONMENT, not of
            // the project's dependency closure. This makes
            // `apply_lifecycle_scope_to_edges` rewrite any edge pointing here
            // from `DependsOn` to `BuildDependsOn`, which emits SPDX 2.3
            // `BUILD_DEPENDENCY_OF` and a filterable CycloneDX non-runtime
            // scope. A consumer filtering to runtime drops these on that signal.
            lifecycle_scope: Some(waybill_common::resolution::LifecycleScope::Build),
            requirement_ranges: Vec::new(),
            source_type: Some(id.source_type.to_string()),
            buildinfo_status: None,
            // The lockfile states what the build resolves to: a stronger claim
            // than a declared range, weaker than an observation of a built
            // artefact.
            sbom_tier: Some(waybill_common::types::vocab::SbomTier::Source),
            evidence_kind: Some(waybill_common::types::vocab::EvidenceKind::NixFlakeLock),
            binary_class: None,
            binary_stripped: None,
            linkage_kind: None,
            detected_go: None,
            confidence: None,
            binary_packed: None,
            raw_version: None,
            parent_purl: None,
            npm_role: None,
            co_owned_by: None,
            hashes: Vec::new(),
            shade_relocation: None,
            extra_annotations: extra,
            binary_role: None,
            build_inclusion: None,
        });
    }

    // SC-006 — deterministic order, independent of anything the scan happened
    // to produce. `nodes` is a JSON object; its iteration order is not a
    // guarantee. This is #948's failure mode, where SPDX 2.3 inherited an
    // unstable order and two scans of one tree differed in bytes.
    out.sort_by(|a, b| a.purl.as_str().cmp(b.purl.as_str()));
    out
}

fn finalize(paths: NixDiscoveredPaths) -> Vec<PackageDbEntry> {
    let mut lock_paths = paths.flake_locks;
    lock_paths.sort();

    let mut out = Vec::new();
    for path in &lock_paths {
        match lockfile::parse_flake_lock(path) {
            Ok(doc) => {
                if doc.nodes.len() <= 1 {
                    // A lockfile with no inputs is a truthful statement that
                    // nothing is pinned, not an error.
                    tracing::debug!(
                        path = %path.display(),
                        "nix: flake.lock pins no inputs"
                    );
                }
                out.extend(emit_for_lockfile(path, &doc));
            }
            Err(failure) => {
                // FR-010 — warn naming the file, continue. A malformed
                // lockfile must not perturb any other ecosystem's output
                // (SC-007).
                tracing::warn!(
                    path = %path.display(),
                    error = %failure,
                    "nix: flake.lock not read; no inputs emitted from it"
                );
            }
        }
    }
    out
}

/// FR-007 — attach the flake's own inputs to the project that builds with them.
///
/// Runs after every reader, because the thing an input attaches to comes from a
/// different reader entirely: the project's main module. A reader cannot emit
/// this edge from where it sits — relationships are built from `entry.depends`
/// resolved by name with `from` set to the entry's own PURL, and the document
/// root is chosen by the root selector at emit time.
///
/// Exactly the inputs the lockfile's root node declares are attached, as
/// recorded by the reader in [`ROOT_INPUT_KEY`]. This is read from the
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
            edges = added,
            "nix: attached flake inputs to the projects they build (FR-007, build-scoped)"
        );
    }
    anchors.sort_by(|a, b| a.as_str().cmp(b.as_str()));
    anchors.dedup_by(|a, b| a.as_str() == b.as_str());
    if !anchors.is_empty() {
        tracing::debug!(anchors = anchors.len(), "nix: flake inputs no project owns are the subject's (spec 1973)");
    }
    anchors
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::lockfile::*;
    use super::*;

    /// Verbatim shape of a real `flake.lock`, including the `original` naming a
    /// moving branch. Copied from a measured lockfile, not hand-written — a
    /// parser fixture that did not come from the tool it parses is testing the
    /// fixture, which is how #937 shipped a parser that matched nothing real.
    const REAL_SINGLE_INPUT: &str = r#"{
      "nodes": {
        "nixpkgs": {
          "locked": {
            "lastModified": 1780749050,
            "narHash": "sha256-3av0pIjlOWQ6rDbNOmpUSvbNnJkGORQKKjb4LtCZsIY=",
            "owner": "NixOS", "repo": "nixpkgs",
            "rev": "a799d3e3886da994fa307f817a6bc705ae538eeb",
            "type": "github"
          },
          "original": {
            "owner": "NixOS", "ref": "nixos-unstable", "repo": "nixpkgs", "type": "github"
          }
        },
        "root": { "inputs": { "nixpkgs": "nixpkgs" } }
      },
      "root": "root",
      "version": 7
    }"#;

    /// A `follows` alias and a nested input — the two shapes Phase 0 found
    /// that a single-input lockfile cannot exercise.
    const REAL_FOLLOWS_AND_NESTED: &str = r#"{
      "nodes": {
        "flake-parts": {
          "inputs": { "nixpkgs-lib": ["nixpkgs"] },
          "locked": { "owner": "hercules-ci", "repo": "flake-parts",
                      "rev": "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
                      "narHash": "sha256-AAAA", "type": "github" },
          "original": { "owner": "hercules-ci", "repo": "flake-parts", "type": "github" }
        },
        "nixpkgs": {
          "locked": { "owner": "NixOS", "repo": "nixpkgs",
                      "rev": "cccccccccccccccccccccccccccccccccccccccc",
                      "narHash": "sha256-BBBB", "type": "github" },
          "original": { "owner": "NixOS", "ref": "nixos-unstable", "repo": "nixpkgs", "type": "github" }
        },
        "root": { "inputs": { "flake-parts": "flake-parts", "nixpkgs": "nixpkgs" } }
      },
      "root": "root",
      "version": 7
    }"#;

    #[test]
    fn a_follows_entry_parses_as_follows_not_as_a_node_key() {
        let doc = parse_flake_lock_str(REAL_FOLLOWS_AND_NESTED).unwrap();
        let edge = doc.nodes["flake-parts"].inputs.get("nixpkgs-lib").unwrap();
        assert!(
            matches!(edge, InputEdge::Follows(_)),
            "an array-valued `inputs` entry is a follows alias. Treating it as a \
             node key is the defect Phase 0 research R3 exists to prevent; got {edge:?}"
        );
        // And it resolves to the pin it aliases, not to itself.
        assert_eq!(doc.resolve(edge), Some("nixpkgs"));
    }

    #[test]
    fn a_follows_alias_does_not_mint_a_second_component() {
        let doc = parse_flake_lock_str(REAL_FOLLOWS_AND_NESTED).unwrap();
        let entries = emit_for_lockfile(Path::new("/x/flake.lock"), &doc);
        let purls: Vec<_> = entries.iter().map(|e| e.purl.as_str()).collect();
        assert_eq!(
            purls.len(), 2,
            "two pins are declared; the `nixpkgs-lib` follows alias names one of \
             them and must not become a third component (FR-004). got {purls:?}"
        );
    }

    #[test]
    fn an_unrecognised_version_is_reported_not_parsed() {
        let bad = REAL_SINGLE_INPUT.replace("\"version\": 7", "\"version\": 99");
        match parse_flake_lock_str(&bad) {
            Err(ParseFailure::UnrecognisedVersion { found }) => assert_eq!(found, 99),
            other => panic!("expected UnrecognisedVersion, got {other:?}"),
        }
    }

    #[test]
    fn malformed_json_is_distinguished_from_an_unknown_version() {
        match parse_flake_lock_str("{ not json") {
            Err(ParseFailure::Malformed { .. }) => {}
            other => panic!("expected Malformed, got {other:?}"),
        }
    }

    #[test]
    fn the_nar_hash_is_annotated_and_never_a_native_hash() {
        let doc = parse_flake_lock_str(REAL_SINGLE_INPUT).unwrap();
        let entries = emit_for_lockfile(Path::new("/x/flake.lock"), &doc);
        let e = &entries[0];
        assert!(
            e.hashes.is_empty(),
            "FR-009: a narHash covers a NAR serialization, not the component's \
             bytes, and is base64 not hex — it must never populate a native \
             checksum field"
        );
        assert_eq!(
            e.extra_annotations.get("waybill:nix-nar-hash").and_then(|v| v.as_str()),
            Some("sha256-3av0pIjlOWQ6rDbNOmpUSvbNnJkGORQKKjb4LtCZsIY="),
            "the SRI prefix is preserved so the value stays self-describing"
        );
    }

    #[test]
    fn an_input_tracking_the_default_branch_says_so() {
        // The gap this test exists for: an `original` with neither `ref` nor
        // `rev` means "track the default branch", which is the MOST moving
        // reference there is — and it was emitting nothing at all. On a real
        // repository that silence covered five of six inputs, so a consumer
        // asking "would re-locking move this?" got no answer for any of them.
        let lock = REAL_SINGLE_INPUT.replace(
            r#""owner": "NixOS", "ref": "nixos-unstable", "repo": "nixpkgs", "type": "github""#,
            r#""owner": "NixOS", "repo": "nixpkgs", "type": "github""#,
        );
        let doc = parse_flake_lock_str(&lock).unwrap();
        let e = &emit_for_lockfile(Path::new("/x/flake.lock"), &doc)[0];
        assert_eq!(
            e.extra_annotations.get("waybill:nix-original-pin-state").and_then(|v| v.as_str()),
            Some("default-branch")
        );
        assert!(
            !e.extra_annotations.contains_key("waybill:nix-original-ref"),
            "no ref was written, so there is no name to report — the pin STATE \
             carries the fact, the ref NAME carries the name"
        );
    }

    #[test]
    fn the_pin_state_and_the_ref_name_are_separate_carriers() {
        // A branch literally called `default-branch` must stay distinguishable
        // from an input that names no branch at all. That is why these are two
        // keys rather than one string with a sentinel value.
        let lock = REAL_SINGLE_INPUT.replace(r#""ref": "nixos-unstable""#, r#""ref": "default-branch""#);
        let doc = parse_flake_lock_str(&lock).unwrap();
        let e = &emit_for_lockfile(Path::new("/x/flake.lock"), &doc)[0];
        assert_eq!(
            e.extra_annotations.get("waybill:nix-original-pin-state").and_then(|v| v.as_str()),
            Some("branch-or-tag"),
            "a branch NAMED `default-branch` is still a named branch"
        );
        assert_eq!(
            e.extra_annotations.get("waybill:nix-original-ref").and_then(|v| v.as_str()),
            Some("default-branch")
        );
    }

    #[test]
    fn the_original_ref_is_recorded_only_when_it_differs() {
        let doc = parse_flake_lock_str(REAL_SINGLE_INPUT).unwrap();
        let entries = emit_for_lockfile(Path::new("/x/flake.lock"), &doc);
        assert_eq!(
            entries[0].extra_annotations.get("waybill:nix-original-ref").and_then(|v| v.as_str()),
            Some("nixos-unstable"),
            "FR-006: a moving reference that has been pinned must be visible as such"
        );

        // `original` already exact -> nothing to record (US3 scenario 2).
        let exact = REAL_SINGLE_INPUT.replace(
            r#""owner": "NixOS", "ref": "nixos-unstable", "repo": "nixpkgs", "type": "github""#,
            r#""owner": "NixOS", "repo": "nixpkgs", "rev": "a799d3e3886da994fa307f817a6bc705ae538eeb", "type": "github""#,
        );
        let doc2 = parse_flake_lock_str(&exact).unwrap();
        let e2 = emit_for_lockfile(Path::new("/x/flake.lock"), &doc2);
        assert!(
            !e2[0].extra_annotations.contains_key("waybill:nix-original-ref"),
            "an original that already names the locked revision adds nothing"
        );
        assert!(
            !e2[0].extra_annotations.contains_key("waybill:nix-original-pin-state"),
            "an exact revision cannot move, so there is no pin-state to report"
        );
    }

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

    /// The reader marks exactly the root's inputs, with follows resolved.
    #[test]
    fn only_root_declared_inputs_carry_the_marker() {
        let doc = parse_flake_lock_str(REAL_FOLLOWS_AND_NESTED).unwrap();
        let marked: Vec<String> = emit_for_lockfile(Path::new("/x/flake.lock"), &doc)
            .into_iter()
            .filter(|e| e.extra_annotations.get(ROOT_INPUT_KEY) == Some(&json!(true)))
            .map(|e| e.name)
            .collect();
        assert_eq!(marked, vec!["flake-parts".to_string(), "nixpkgs".to_string()]);
    }

    #[test]
    fn the_marker_is_never_emitted() {
        assert!(crate::generate::root_selector::is_internal_emission_key(ROOT_INPUT_KEY));
        assert!(crate::generate::root_selector::is_internal_emission_key(LOCK_REFERENCED_KEY));
    }

    /// Spec 1972 (FR-010): every node another node of the lock references
    /// is marked, the root's inputs and nested ones alike; a node nothing
    /// references is not.
    #[test]
    fn referenced_nodes_carry_the_lock_marker() {
        let node = |repo: &str, rev: &str, inputs: &str| {
            format!(
                r#""{repo}": {{ {inputs}"locked": {{ "lastModified": 1, "narHash": "sha256-AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=", "owner": "waybill-fixture", "repo": "{repo}", "rev": "{rev}", "type": "github" }}, "original": {{ "owner": "waybill-fixture", "repo": "{repo}", "type": "github" }} }}"#
            )
        };
        let lock = format!(
            "{{ \"nodes\": {{ {}, {}, {}, \"root\": {{ \"inputs\": {{ \"a\": \"a\" }} }} }}, \"root\": \"root\", \"version\": 7 }}",
            node("a", "0123456789abcdef0123456789abcdef01234567", r#""inputs": { "b": "b" }, "#),
            node("b", "89abcdef0123456789abcdef0123456789abcdef", ""),
            node("c", "fedcba9876543210fedcba9876543210fedcba98", ""),
        );
        let doc = parse_flake_lock_str(&lock).unwrap();
        let mut marked: Vec<String> = emit_for_lockfile(Path::new("/x/flake.lock"), &doc)
            .into_iter()
            .filter(|e| e.extra_annotations.get(LOCK_REFERENCED_KEY) == Some(&json!(true)))
            .map(|e| e.name)
            .collect();
        marked.sort();
        assert_eq!(marked, vec!["a".to_string(), "b".to_string()]);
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
        a.extra_annotations.insert(crate::generate::root_selector::MANIFEST_DIR_KEY.to_string(), json!("path+file:///r/tools/a"));
        let mut b = rc("pkg:cargo/b@0.1.0", "x", "/r/Cargo.lock");
        b.extra_annotations.insert("waybill:component-role".to_string(), json!("main-module"));
        b.extra_annotations.insert(crate::generate::root_selector::MANIFEST_DIR_KEY.to_string(), json!("path+file:///r/tools/b"));
        let components = vec![a, b, root_input(rc("pkg:github/o/nixpkgs@abc", "nix-flake-input", "/r/tools/a/flake.lock"))];
        let mut rels = Vec::new();
        let anchors = attach(&components, &mut rels);
        assert_eq!(edges(&rels), vec![("pkg:cargo/a@0.1.0".to_string(), "pkg:github/o/nixpkgs@abc".to_string())]);
        assert!(anchors.is_empty());
    }

    /// Spec 1973 (#2027): a node's `depends` names its target's package URL,
    /// so two repositories of one name in one lock stay apart.
    #[test]
    fn each_node_names_its_own_targets_package_url() {
        let lock = r#"{ "nodes": {
            "compat": { "locked": { "lastModified": 1, "narHash": "sha256-A=", "owner": "o", "repo": "flake-compat", "rev": "aaa", "type": "github" }, "original": { "owner": "o", "repo": "flake-compat", "type": "github" } },
            "compat_2": { "locked": { "lastModified": 1, "narHash": "sha256-B=", "owner": "p", "repo": "flake-compat", "rev": "bbb", "type": "github" }, "original": { "owner": "p", "repo": "flake-compat", "type": "github" } },
            "hooks": { "inputs": { "flake-compat": "compat" }, "locked": { "lastModified": 1, "narHash": "sha256-C=", "owner": "o", "repo": "hooks", "rev": "ccc", "type": "github" }, "original": { "owner": "o", "repo": "hooks", "type": "github" } },
            "root": { "inputs": { "flake-compat": "compat_2", "hooks": "hooks" } } },
          "root": "root", "version": 7 }"#;
        let doc = parse_flake_lock_str(lock).unwrap();
        let entries = emit_for_lockfile(Path::new("/x/flake.lock"), &doc);
        let hooks = entries.iter().find(|e| e.name == "hooks").unwrap();
        assert_eq!(hooks.depends, vec!["pkg:github/o/flake-compat@aaa".to_string()]);
    }

    /// FR-007a — the edge must be build-scoped once the scope rewrite runs.
    /// Asserting only that an edge exists would pass under a plain DependsOn,
    /// which is the thing FR-007a forbids.
    #[test]
    fn every_emitted_input_carries_build_scope() {
        let doc = parse_flake_lock_str(REAL_SINGLE_INPUT).unwrap();
        for e in emit_for_lockfile(Path::new("/x/flake.lock"), &doc) {
            assert_eq!(
                e.lifecycle_scope,
                Some(waybill_common::resolution::LifecycleScope::Build),
                "a flake input is part of the build environment, not the \
                 dependency closure (FR-007a). Without Build scope the edge \
                 stays a plain DependsOn and claims the project depends on \
                 nixpkgs the way it depends on its libraries"
            );
        }
    }

    #[test]
    fn source_type_is_carried_once_not_twice() {
        // #940: a reader that sets BOTH the typed `source_type` field and a
        // `waybill:source-type` annotation makes the property appear twice on
        // every emitted component, because the emitters render both. This
        // reader carries it in the typed field only.
        let doc = parse_flake_lock_str(REAL_SINGLE_INPUT).unwrap();
        let e = &emit_for_lockfile(Path::new("/x/flake.lock"), &doc)[0];
        assert!(e.source_type.is_some(), "the typed field is the carrier");
        assert!(
            !e.extra_annotations.contains_key("waybill:source-type"),
            "writing the annotation as well duplicates the property on the wire"
        );
    }

    #[test]
    fn emission_order_is_deterministic() {
        let doc = parse_flake_lock_str(REAL_FOLLOWS_AND_NESTED).unwrap();
        let a: Vec<String> = emit_for_lockfile(Path::new("/x/flake.lock"), &doc)
            .iter().map(|e| e.purl.as_str().to_string()).collect();
        let b: Vec<String> = emit_for_lockfile(Path::new("/x/flake.lock"), &doc)
            .iter().map(|e| e.purl.as_str().to_string()).collect();
        assert_eq!(a, b);
        let mut sorted = a.clone();
        sorted.sort();
        assert_eq!(a, sorted, "SC-006: order must be total over the identifier");
    }

    #[test]
    fn a_nested_input_is_an_edge_from_its_declarer_not_the_root() {
        let doc = parse_flake_lock_str(REAL_FOLLOWS_AND_NESTED).unwrap();
        let entries = emit_for_lockfile(Path::new("/x/flake.lock"), &doc);
        let fp = entries
            .iter()
            .find(|e| e.name == "flake-parts")
            .expect("flake-parts is emitted");
        assert_eq!(
            fp.depends,
            vec!["pkg:github/nixos/nixpkgs@cccccccccccccccccccccccccccccccccccccccc".to_string()],
            "FR-008: `flake-parts` declares `nixpkgs-lib`, which FOLLOWS to `nixpkgs`. \
             The edge belongs to flake-parts, not the root, and the alias must \
             resolve to the pin it names rather than to itself (named by its \
             package URL since spec 1973)"
        );
    }
}
