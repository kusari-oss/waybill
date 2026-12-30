//! Milestone 926 (#947) — resolve Haskell dependency versions through the
//! nixpkgs revision pinned in `flake.lock`.
//!
//! A Nix-built Haskell project declares ranges in `.cabal` and ships no
//! `cabal.project.freeze`, so every dependency lands at design tier with no
//! version. Those versions are not unknown: the pinned nixpkgs revision
//! determines them, and m925 already reads the lockfile without consulting
//! what it points at.
//!
//! Boundaries this module holds to:
//!
//! - It **enriches** components the Haskell reader already emitted. It never
//!   introduces one (Constitution Principle XII constraint 1, FR-001a). The
//!   transitive closure is deliberately out of scope — see #962.
//! - It never synthesises a version, hash or versioned identifier for a
//!   dependency it could not resolve (Principle IX, FR-005).
//! - A package supplied by the compiler has no version in the package set at
//!   all, and is reported as such rather than resolved from the default set
//!   (FR-014c).

pub mod boot_dependencies;
pub mod boot_libraries;
pub mod boot_table;
pub mod closure;
pub mod closure_compilers;
pub mod closure_identity;
pub mod cache;
pub mod fetch;
pub mod hackage;
pub mod nix_base32;
pub mod overlay_pins;
pub mod package_set;
pub mod project_compiler;
pub mod twin_merge;
pub mod version_range;

use std::collections::BTreeSet;

use super::lockfile::{FlakeLockDocument, LockedRef, OriginalPinState};
use fetch::{FetchError, Location};

/// Path of the generated Haskell package set within a nixpkgs checkout.
pub const HACKAGE_PACKAGES_PATH: &str =
    "pkgs/development/haskell-modules/hackage-packages.nix";

/// Cache key for that file.
pub const HACKAGE_PACKAGES_KEY: &str = "hackage-packages.nix";

/// Issue #1033 — the shared override file. `hackage-packages.nix` is
/// generated from Hackage; this is where nixpkgs rebinds some of those names
/// to a pinned alternative, and reading only the generated file emits the
/// superseded version.
pub const CONFIGURATION_COMMON_PATH: &str =
    "pkgs/development/haskell-modules/configuration-common.nix";

/// Cache key for that file.
pub const CONFIGURATION_COMMON_KEY: &str = "configuration-common.nix";

/// How an input came to be recognised as nixpkgs-shaped (FR-015b).
///
/// Recorded so an operator can see why resolution did or did not engage,
/// rather than having to infer it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NixpkgsMatch {
    /// The root flake input is named `nixpkgs` — the near-universal
    /// convention.
    RootInputName,
    /// The locked entry's repository component is `nixpkgs`, which is what a
    /// fork or an internal mirror looks like: different owner or host, same
    /// repository name.
    RepositoryName,
}

impl NixpkgsMatch {
    pub fn as_str(self) -> &'static str {
        match self {
            NixpkgsMatch::RootInputName => "root-input-name",
            NixpkgsMatch::RepositoryName => "repository-name",
        }
    }
}

/// The nixpkgs input as `flake.lock` records it.
#[derive(Debug, Clone)]
pub struct PinnedNixpkgs {
    /// Exact commit the lock pins.
    pub revision: String,
    /// Where to retrieve it from — derived from the locked entry, never
    /// assumed to be upstream (FR-016).
    pub location: Option<Location>,
    /// Which rule recognised this input (FR-015b).
    pub matched_by: NixpkgsMatch,
    /// Whether re-locking would move this revision: `exact`,
    /// `branch-or-tag`, or `default-branch`. Provenance, not a gate — a
    /// consumer deciding how much to trust a resolved version wants it, but
    /// it is not a reason to withhold one.
    pub pin_state: &'static str,
}

/// Why a declared dependency has no version.
///
/// A closed set. Each variant calls for different operator action, which is
/// the whole reason they are not collapsed into one "unresolved".
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UnresolvedReason {
    /// The compiler supplies it; nixpkgs has no version to give (FR-014a).
    CompilerSupplied,
    /// Reached the revision; the package set does not contain this name.
    AbsentFromPackageSet,
    /// Could not reach, refused, unauthorized, or timed out (FR-017).
    SourceUnreachable,
    /// The lock pins a shape this reader cannot retrieve one file from —
    /// a bare git URL, a tarball. Distinct from `SourceUnreachable` because
    /// the remedy is different: nothing about the network is wrong.
    SourceUnsupported,
    /// The lock pins a moving reference, so there is no reproducible
    /// revision to resolve against (FR-012).
    NoExactRevision,
    /// The operator requested offline operation (FR-009).
    Offline,
    /// #1457 — the package set has a version, and the project's own declared
    /// requirement rules it out. The package set does not see a flake's
    /// overlays, so this is what a project pinning another release through
    /// one looks like. Never a whole-pass degradation: it is per dependency.
    NixpkgsVersionViolatesRequirement,
}

impl UnresolvedReason {
    pub fn as_str(&self) -> &'static str {
        match self {
            UnresolvedReason::CompilerSupplied => "compiler-supplied",
            UnresolvedReason::AbsentFromPackageSet => "absent-from-package-set",
            UnresolvedReason::SourceUnreachable => "source-unreachable",
            UnresolvedReason::SourceUnsupported => "source-unsupported",
            UnresolvedReason::NoExactRevision => "no-exact-revision",
            UnresolvedReason::Offline => "offline",
            UnresolvedReason::NixpkgsVersionViolatesRequirement => {
                "nixpkgs-version-violates-requirement"
            }
        }
    }
}

impl From<&FetchError> for UnresolvedReason {
    fn from(e: &FetchError) -> Self {
        // A 404 at the package-set path means the source was reached but
        // carries no Haskell package set. That is not "absent from the
        // package set" — there is no package set — so it degrades the same
        // way an unreachable source does.
        //
        // There is no arm for an unsupported source shape: that is detected
        // before any retrieval, when `Location::from_locked` declines.
        match e {
            FetchError::NotFound
            | FetchError::Unauthorized
            | FetchError::Unreachable(_)
            | FetchError::TimedOut => UnresolvedReason::SourceUnreachable,
            // #975: nothing was attempted, so the source is not implicated.
            FetchError::OfflineCacheMiss => UnresolvedReason::Offline,
        }
    }
}

/// What resolution concluded about one declared dependency.
///
/// Two variants with no shared fields: there is no representable state in
/// which a dependency carries half a resolution (Principle IV). FR-005 and
/// SC-003 are assertions about this type.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResolutionOutcome {
    Resolved {
        version: String,
        /// Hex SHA-256 of the source tarball. `None` when the revision
        /// records no hash — a version without a hash is still worth having.
        source_hash: Option<String>,
        /// The revision this came from, recorded as provenance (FR-007).
        revision: String,
        /// Milestone 1273 (FR-010) — the license this entry declares.
        ///
        /// Carried on the outcome rather than looked up again at the call
        /// site, for the same reason `source_hash` is: `classify` resolves
        /// aliases, so the entry it matched may live under a different
        /// attribute name than the component's, and a second lookup by the
        /// component's own name would miss it.
        license: Option<package_set::DeclaredLicense>,
        /// Spec 1675 — the overlay pin that set this version, if any. Boxed:
        /// rare, and it would otherwise triple the enum's size.
        origin: Option<Box<package_set::OverlayOrigin>>,
        /// Spec 1675 (FR-007) — an overlay pin bound this name unreadably.
        overlay_unread: Option<Box<package_set::OverlayUnread>>,
    },
    Unresolved {
        reason: UnresolvedReason,
    },
}

impl ResolutionOutcome {
    pub fn unresolved(reason: UnresolvedReason) -> Self {
        ResolutionOutcome::Unresolved { reason }
    }
}

/// Find the nixpkgs-shaped input in a parsed lockfile (FR-015b).
///
/// Classified **from the lockfile alone, with no network access**. Probing an
/// input to see whether it exposes a Haskell package set would be more
/// precise and would retrieve for repositories that do not qualify, breaking
/// SC-009 — so shape is judged by name.
///
/// Two rules, in order:
///
/// 1. the root flake input named `nixpkgs` — the near-universal convention;
/// 2. any locked entry whose repository component is `nixpkgs`, which is what
///    a fork or internal mirror looks like (FR-016).
pub fn find_nixpkgs_input(doc: &FlakeLockDocument) -> Option<(&LockedRef, NixpkgsMatch)> {
    // Rule 1: the root's input named `nixpkgs`.
    if let Some(root) = doc.nodes.get(&doc.root_key) {
        if let Some(edge) = root.inputs.get("nixpkgs") {
            if let Some(key) = doc.resolve(edge) {
                if let Some(locked) = doc.nodes.get(key).and_then(|n| n.locked.as_ref()) {
                    return Some((locked, NixpkgsMatch::RootInputName));
                }
            }
        }
    }
    // Rule 2: any node whose repository is `nixpkgs`. Deterministic because
    // `nodes` is a BTreeMap.
    doc.nodes
        .values()
        .filter_map(|n| n.locked.as_ref())
        .find(|l| l.repo.as_deref() == Some("nixpkgs"))
        .map(|l| (l, NixpkgsMatch::RepositoryName))
}

/// Resolve the pinned nixpkgs, or say why there is none to resolve.
///
/// `Err` carries the reason every declared dependency will take, so the
/// caller never has to invent one.
pub fn pinned_nixpkgs(doc: &FlakeLockDocument) -> Result<PinnedNixpkgs, UnresolvedReason> {
    let Some((locked, matched_by)) = find_nixpkgs_input(doc) else {
        return Err(UnresolvedReason::NoExactRevision);
    };

    // FR-012: the gate is whether the **lock** pins an exact revision, not
    // whether the author wrote one in `flake.nix`.
    //
    // Those are very different populations. Measured against two real
    // Nix-built Haskell repositories, both write
    // `nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable"` and both locks
    // pin an exact 40-hex revision. Requiring the *original* to be exact
    // rejected both and resolved nothing — the rare case (a revision written
    // directly into `flake.nix`) was being treated as the only case.
    //
    // A lock resolving a branch to a concrete revision is what a lockfile is
    // for. Re-locking moves it, but that is true of every lockfile-derived
    // version in every ecosystem: `cargo update` moves `Cargo.lock` too, and
    // waybill does not decline to read it for that reason. The volatility is
    // provenance, recorded below and already annotated by m925 as C167 —
    // not grounds to refuse.
    let Some(revision) = locked.rev.clone().filter(|r| !r.is_empty()) else {
        return Err(UnresolvedReason::NoExactRevision);
    };

    // Whether re-locking would move this revision, for the provenance record.
    let pin_state = doc
        .nodes
        .values()
        .filter(|n| n.locked.as_ref().is_some_and(|l| std::ptr::eq(l, locked)))
        .filter_map(|n| n.original.as_ref())
        .map(|o| match o.pin_state(locked) {
            OriginalPinState::Exact => "exact",
            OriginalPinState::NamedRef(_) => "branch-or-tag",
            OriginalPinState::DefaultBranch => "default-branch",
        })
        .next()
        .unwrap_or("unknown");

    Ok(PinnedNixpkgs {
        revision,
        location: Location::from_locked(locked),
        matched_by,
        pin_state,
    })
}

/// Classify one declared dependency against a package set and boot set.
///
/// The ordering is deliberate: boot status is checked **before** package-set
/// membership, because a boot library is often present in the package set
/// with a version the build does not use. Checking membership first would
/// resolve it and produce exactly the invented version FR-014c forbids.
pub fn classify(
    name: &str,
    packages: &package_set::PackageSet,
    boot: &BTreeSet<String>,
    aliases: &std::collections::BTreeMap<String, String>,
    revision: &str,
) -> ResolutionOutcome {
    if boot_libraries::is_boot_library(name, boot) {
        return ResolutionOutcome::unresolved(UnresolvedReason::CompilerSupplied);
    }
    // #984: the compiler configuration can bind a bare name to a versioned
    // attribute (`os-string = doDistribute self.os-string_2_0_10;`), in which
    // case the bare name exists nowhere in the package set. Consulted only
    // AFTER a direct hit, so an alias can never override a name the package
    // set defines in its own right.
    let entry = packages.get(name).or_else(|| {
        aliases
            .get(name)
            .and_then(|target| packages.get(target.as_str()))
    });
    match entry {
        Some(entry) => ResolutionOutcome::Resolved {
            version: entry.version.clone(),
            source_hash: entry.source_hash.clone(),
            revision: revision.to_string(),
            license: entry.license.clone(),
            origin: entry.origin.clone().map(Box::new),
            overlay_unread: entry.overlay_unread.clone().map(Box::new),
        },
        None => ResolutionOutcome::unresolved(UnresolvedReason::AbsentFromPackageSet),
    }
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;
    use crate::nix::lockfile::parse_flake_lock_str;

    const EXACT_LOCK: &str = r#"{
      "nodes": {
        "nixpkgs": {
          "locked": { "type": "github", "owner": "NixOS", "repo": "nixpkgs",
                      "rev": "a799d3e3886da994fa307f817a6bc705ae538eeb" },
          "original": { "type": "github", "owner": "NixOS", "repo": "nixpkgs",
                        "ref": "nixos-unstable" }
        },
        "root": { "inputs": { "nixpkgs": "nixpkgs" } }
      },
      "root": "root", "version": 7
    }"#;

    const MOVING_LOCK: &str = r#"{
      "nodes": {
        "nixpkgs": {
          "locked": { "type": "github", "owner": "NixOS", "repo": "nixpkgs" },
          "original": { "type": "github", "owner": "NixOS", "repo": "nixpkgs",
                        "ref": "nixos-unstable" }
        },
        "root": { "inputs": { "nixpkgs": "nixpkgs" } }
      },
      "root": "root", "version": 7
    }"#;

    fn pkgs(pairs: &[(&str, &str)]) -> package_set::PackageSet {
        let body: String = pairs
            .iter()
            // Real shape: a top-level attribute binding, which is what the
            // parser keys on (#970). A bare `mkDerivation` block with no
            // attribute head is not something nixpkgs ever emits, and a
            // fixture in that shape is why #970 went unnoticed.
            .map(|(n, v)| {
                format!(
                    "  {n} = callPackage ({{ mkDerivation }}: mkDerivation {{\n\
                           pname = \"{n}\"; version = \"{v}\";\n\
                     }}) {{ }};\n"
                )
            })
            .collect::<Vec<_>>()
            .join("\n");
        package_set::parse(&body)
    }

    #[test]
    fn m926_recognises_the_root_input_named_nixpkgs() {
        let doc = parse_flake_lock_str(EXACT_LOCK).unwrap();
        let (_, how) = find_nixpkgs_input(&doc).unwrap();
        assert_eq!(how, NixpkgsMatch::RootInputName);
    }

    /// FR-016: a fork or internal mirror keeps the repository name and
    /// changes the owner or host.
    #[test]
    fn m926_recognises_a_fork_by_repository_name() {
        let forked = EXACT_LOCK.replace("\"nixpkgs\": {\n          \"locked\"", "\"upstream\": {\n          \"locked\"")
            .replace("\"inputs\": { \"nixpkgs\": \"nixpkgs\" }", "\"inputs\": { \"upstream\": \"upstream\" }")
            .replace("\"owner\": \"NixOS\"", "\"owner\": \"some-org\"");
        let doc = parse_flake_lock_str(&forked).unwrap();
        let (locked, how) = find_nixpkgs_input(&doc).unwrap();
        assert_eq!(how, NixpkgsMatch::RepositoryName);
        assert_eq!(locked.owner.as_deref(), Some("some-org"));
    }

    #[test]
    fn m926_exact_pin_resolves() {
        let doc = parse_flake_lock_str(EXACT_LOCK).unwrap();
        let p = pinned_nixpkgs(&doc).unwrap();
        assert_eq!(p.revision, "a799d3e3886da994fa307f817a6bc705ae538eeb");
        assert!(p.location.is_some());
    }

    /// FR-012: the gate is the LOCK's revision, not the author's reference.
    /// A lock carrying no `rev` at all has nothing reproducible to resolve
    /// against. A lock that resolved a branch to a revision DOES — that is
    /// what a lockfile is for, and both real repositories measured have
    /// exactly that shape.
    #[test]
    fn m926_a_lock_without_a_revision_is_not_resolvable() {
        let doc = parse_flake_lock_str(MOVING_LOCK).unwrap();
        assert!(matches!(
            pinned_nixpkgs(&doc),
            Err(UnresolvedReason::NoExactRevision)
        ));
    }

    #[test]
    fn m926_a_lock_without_nixpkgs_is_not_resolvable() {
        let none = r#"{"nodes":{"root":{"inputs":{}}},"root":"root","version":7}"#;
        let doc = parse_flake_lock_str(none).unwrap();
        assert!(pinned_nixpkgs(&doc).is_err());
    }

    /// The ordering that matters: a boot library present in the package set
    /// must NOT resolve, or the document carries a version the build never
    /// uses (FR-014c, Principle IX).
    #[test]
    fn m926_boot_status_is_checked_before_package_set_membership() {
        let ps = pkgs(&[("base", "4.22.0.0"), ("aeson", "2.2.4.1")]);
        let boot: BTreeSet<String> = ["base".to_string()].into_iter().collect();

        assert_eq!(
            classify("base", &ps, &boot, &Default::default(), "rev"),
            ResolutionOutcome::unresolved(UnresolvedReason::CompilerSupplied),
            "base is in the package set with a version, and must still not resolve"
        );
        match classify("aeson", &ps, &boot, &Default::default(), "rev") {
            ResolutionOutcome::Resolved { version, .. } => assert_eq!(version, "2.2.4.1"),
            other => panic!("expected aeson to resolve, got {other:?}"),
        }
    }

    #[test]
    fn m926_a_name_in_neither_is_absent_from_the_package_set() {
        let ps = pkgs(&[("aeson", "2.2.4.1")]);
        assert_eq!(
            classify("nowhere", &ps, &BTreeSet::new(), &Default::default(), "rev"),
            ResolutionOutcome::unresolved(UnresolvedReason::AbsentFromPackageSet)
        );
    }

    /// Reason strings are a consumer-visible contract, so they are asserted
    /// rather than left to whatever `Debug` happens to print.
    #[test]
    fn m926_reason_strings_are_stable() {
        use UnresolvedReason::*;
        for (r, s) in [
            (CompilerSupplied, "compiler-supplied"),
            (AbsentFromPackageSet, "absent-from-package-set"),
            (SourceUnreachable, "source-unreachable"),
            (SourceUnsupported, "source-unsupported"),
            (NoExactRevision, "no-exact-revision"),
            (Offline, "offline"),
            (NixpkgsVersionViolatesRequirement, "nixpkgs-version-violates-requirement"),
        ] {
            assert_eq!(r.as_str(), s);
        }
    }
}

// ---------------------------------------------------------------------------
// Orchestration (T016): retrieve, classify, and enrich in place.
// ---------------------------------------------------------------------------

use std::path::Path;

use waybill_common::resolution::ResolvedComponent;
use waybill_common::types::hash::ContentHash;

/// Annotation keys. Registered as catalog rows by T031.
pub const ANN_RESOLVED_VIA: &str = "waybill:nixpkgs-resolved-via";
/// Milestone 985 (#962) — declared vs transitively reached, per component.
///
/// Recorded explicitly rather than inferred from graph position: CycloneDX's
/// primary-dependency fallback (milestone 894) synthesizes a root edge to
/// every unreferenced component when the root has no declared edges, under
/// which every closure member would read as declared (FR-006).
pub const ANN_COMPONENT_ORIGIN: &str = "waybill:nixpkgs-component-origin";
pub const ANN_UNRESOLVED_REASON: &str = "waybill:haskell-version-unresolved-reason";
pub const ANN_CANDIDATE_COMPILERS: &str = "waybill:nixpkgs-candidate-compilers";
pub const ANN_VERSION_DISAGREEMENT: &str = "waybill:nixpkgs-version-disagreement";
/// C218 (milestone 966) — the compiler release whose shipped version a boot
/// library carries, as the closure names it (`ghc-9.10.3`).
pub const ANN_BOOT_LIBRARY_COMPILER: &str = "waybill:boot-library-compiler";

/// Options the operator controls.
#[derive(Debug, Clone)]
pub struct ResolveOptions {
    /// `--offline` (FR-009).
    pub offline: bool,
    /// The feature's own opt-out (FR-015a).
    pub disabled: bool,
    /// Milestone 985 (#962) — `--no-nixpkgs-haskell-closure`.
    ///
    /// Narrower than `disabled`: suppresses the transitive closure while
    /// leaving milestone 926's declared-dependency resolution active, because
    /// an operator who wants versions on declared dependencies but not a 3.8×
    /// document should not have to give up both (FR-016).
    pub closure_disabled: bool,
    /// Milestone 1034 (#971 part A) — `--nix-eval`.
    ///
    /// `None` is the default and means no `nix` process is started at all
    /// (spec FR-002), which is what makes the flag-off path byte-identical.
    pub nix_eval: Option<super::eval::TierConfig>,
    /// Milestone 966 (#966) — the GHCs the derivation closure names, when
    /// `--nix-closure` ran.
    ///
    /// With a project compiler the boot-library table has, the
    /// compiler-supplied set is that release's libraries (FR-006) and each
    /// one takes the release's version (FR-005). `None` — no closure — is the
    /// union rule, byte-identical to before (FR-011).
    pub compilers: Option<closure_compilers::ClosureCompilers>,
    /// Spec 1675 (#1763) — the repository's overlay pins, read by the caller
    /// (which holds the scan's exclusions). `None` reads none.
    pub overlay_pins: Option<overlay_pins::OverlayPins>,
}

// The FR-019 budget is not carried here: it belongs to the retrieval
// boundary, and `HttpSource` already owns it. Duplicating it would create two
// places to change and one of them would drift.

/// Outcome of one enrichment pass, for the document-scope record (T044).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EnrichmentSummary {
    /// Dependencies that gained a version.
    pub resolved: usize,
    /// Dependencies left versionless, by reason.
    pub unresolved: std::collections::BTreeMap<String, usize>,
    /// Revision resolved against, when there was one.
    pub revision: Option<String>,
    /// Set when the whole pass degraded (FR-008, contract C7).
    pub degraded_reason: Option<String>,
    /// Components whose locally-established version differs from the pinned
    /// revision's (FR-013). The local value is kept; the difference is
    /// recorded. Since #1457 also components whose declared requirement
    /// rules out the pinned revision's version, which is then withheld.
    pub disagreements: usize,
    /// Milestone 985 (#962) — what the transitive runtime closure did, and
    /// the edges it produced. `None` when the closure did not run.
    pub closure: Option<closure::ClosureSummary>,
    /// Edges the closure produced, endpoints as ATTRIBUTE names. The caller
    /// converts them to relationships and MUST apply `renames` to them in the
    /// same step identities are rewritten (#980).
    pub closure_edges: Vec<closure::ClosureEdge>,
    /// Milestone 1273 (FR-007, FR-008) — what the optional-mark
    /// reconciliation did.
    ///
    /// `None` means it **did not run**. `Some` with an empty `withdrawn`
    /// means it ran and withdrew nothing. Those were the same output before
    /// this milestone, which is the condition under which a feature that
    /// *cannot* fire looks like a feature with nothing to do.
    pub optional_reconciliation: Option<OptionalReconciliation>,
    /// PURL rewrites this pass performed, as `(before, after)` (#980).
    ///
    /// Assigning a version changes the component's PURL, and the PURL is the
    /// identity the dependency graph keys on — `Relationship::from` / `::to`
    /// are PURL strings. The edges were built before this pass ran, so every
    /// rewrite silently orphans its component unless the endpoints are
    /// rewritten too. The caller MUST apply these; `apply_renames` does it.
    pub renames: Vec<(String, String)>,
    /// Milestone 1034 (#971 part A) — what the `nix eval` tier did, when the
    /// operator opted in. `None` when `--nix-eval` was absent, which is what
    /// keeps the default path byte-identical (spec FR-002).
    pub nix_eval: Option<NixEvalSummary>,
    /// Milestone 1276 — the packages the pinned revision's compiler supplies,
    /// handed on to the lifecycle-scope propagation.
    ///
    /// This pass computes the set to classify with and then drops it. The
    /// propagation needs it to treat a compiler-supplied package as immune
    /// (#1340): such a package is installed in every build, so the CycloneDX
    /// definitions of `optional` and `excluded` are both false of it, and a
    /// non-runtime scope propagated to it is a conformance defect.
    ///
    /// Carried here rather than re-derived because the propagation runs for
    /// scans that never enable `--nix-closure` — the two affected corpus
    /// targets are both offline scans — so milestone 1275's boot-set load,
    /// which lives inside the closure arm, is unreachable from there.
    ///
    /// `None` when this pass did not run or degraded, which exempts nothing
    /// (FR-005). Unearned immunity is the dangerous default.
    pub boot_libraries: Option<BTreeSet<String>>,
    /// Spec 1678 — what the evaluation source concluded about the project
    /// compiler. `None` under `--nix-closure`, where the closure is the only
    /// source (FR-010), and when the pass did not run.
    pub project_compiler: Option<project_compiler::CompilerOutcome>,
    /// Milestone 1275 — the parsed package set this pass loaded, handed on to
    /// the closure-identity pass so the scan parses it once.
    ///
    /// Measured: re-parsing costs 1,121 ms for a 16 MB file the process
    /// already read (T005, findings F2). Deliberately NOT rendered into
    /// `to_document_value` — it is 19,437 entries of input, not a record of
    /// what the pass did.
    pub package_set: Option<package_set::PackageSet>,
    /// Milestone 966 (T015) — boot libraries that took the closure compiler's
    /// version from the boot-library table.
    ///
    /// Counted apart from `resolved`, which means "resolved from the pinned
    /// nixpkgs", so C174's meaning does not shift. Logged, not rendered: the
    /// components themselves carry C218.
    pub resolved_from_compiler: usize,
}

/// What the evaluation tier did for one scan.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NixEvalSummary {
    /// Platform evaluated for; `None` when the tier degraded before
    /// establishing one.
    pub system: Option<String>,
    /// Attribute names evaluation returned a result for.
    pub evaluated: usize,
    /// Components whose evaluated version superseded the file-parsed one.
    pub superseded: usize,
    /// Why the tier contributed nothing, when it did not. Wire form of
    /// `DegradationReason`, a closed set.
    pub degraded_reason: Option<String>,
    /// Milestone 1283 — C217, the import-from-derivation policy the tier's
    /// pre-flight verified (or could not). `None` when no pre-flight ran
    /// (`--offline`).
    pub policy: Option<crate::nix::closure::summary::NixEvaluationPolicy>,
}

/// Rewrite dependency-edge endpoints after a pass changed component PURLs
/// (#980, invariant I2).
///
/// I2 — "every edge endpoint must resolve to a component present in the
/// document" — is named in `generate::graph_completeness` (m860, FR-001,
/// C-3.3). Before #980 it was only ever asserted against a hand-built
/// fixture, never against a real emission, which is how a pass that rewrote
/// identities without touching edges shipped: CycloneDX kept edges pointing
/// at the old PURL, and SPDX dropped the relationships entirely — 66% of the
/// graph on a real project, with neither format raising an error.
pub fn apply_renames(
    renames: &[(String, String)],
    relationships: &mut [waybill_common::resolution::Relationship],
) -> usize {
    if renames.is_empty() {
        return 0;
    }
    let map: std::collections::HashMap<&str, &str> = renames
        .iter()
        .map(|(a, b)| (a.as_str(), b.as_str()))
        .collect();
    let mut rewritten = 0usize;
    for r in relationships.iter_mut() {
        if let Some(new) = map.get(r.from.as_str()) {
            r.from = (*new).to_string();
            rewritten += 1;
        }
        if let Some(new) = map.get(r.to.as_str()) {
            r.to = (*new).to_string();
            rewritten += 1;
        }
    }
    rewritten
}

impl EnrichmentSummary {
    /// Render this pass as the C174 document-scope value (#973).
    ///
    /// The summary has always carried every field a consumer wants, but
    /// only `degraded_reason` ever reached the document: a scan that
    /// resolved 97 components said so in a log line and nothing else, so a
    /// regression that disabled the pass outright left the document's
    /// property set byte-identical to a healthy one. This renders the whole
    /// record, so the artifact that outlives the run carries it.
    ///
    /// `degraded_reason` is deliberately *not* folded in: C173 already
    /// carries it and consumers key on it. This is additive.
    ///
    /// Keys are emitted through `serde_json::Map`, which is a `BTreeMap`
    /// here (no `preserve_order` feature), so field order is sorted and
    /// stable across runs — a golden can pin the string.
    pub fn to_document_value(&self) -> serde_json::Value {
        let mut v = serde_json::json!({
            "resolved": self.resolved,
            "unresolved": self.unresolved,
            "disagreements": self.disagreements,
            "revision": self.revision,
        });
        // Milestone 1273 (FR-007, FR-008, FR-018) — the optional-mark
        // reconciliation, in the DOCUMENT and not only the log. Additive to
        // C173 rather than a new catalog row, which is what FR-019 asks for:
        // this annotation already means "what the nixpkgs pass concluded".
        //
        // The key is ABSENT when the reconciliation did not run, which keeps
        // a scan that never reached it byte-identical and makes FR-008's
        // three states readable from the artifact: no C173 at all (the pass
        // did not run), C173 without this key (the closure is disabled or
        // the pass degraded), C173 with it (it ran, and says what it did).
        if let Some(r) = self.optional_reconciliation.as_ref() {
            if let Some(map) = v.as_object_mut() {
                map.insert(
                    "optional-reconciliation".to_string(),
                    r.to_document_value(),
                );
            }
        }
        v
    }

    fn note_unresolved(&mut self, reason: &UnresolvedReason) {
        *self
            .unresolved
            .entry(reason.as_str().to_string())
            .or_insert(0) += 1;
    }
}

/// Milestone 1273 (FR-007, FR-008, FR-009) — the account of one
/// optional-mark reconciliation, for the document.
///
/// `BTreeMap` rather than `HashMap`: this reaches the emitted document and a
/// golden has to be able to pin the string, so iteration order is part of the
/// contract. Same reasoning as `ClosureSummary`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OptionalReconciliation {
    /// Marks under review — components carrying
    /// `cabal-flag-disabled-stanza`.
    pub reviewed: usize,
    /// FR-007 — each withdrawal, mapped to the non-seed parent whose closure
    /// edge justified it, so an operator can tell which path was taken.
    pub withdrawn: std::collections::BTreeMap<String, String>,
    /// FR-009 — declined, so both the scope and its derivation stand.
    pub declined: usize,
}

impl OptionalReconciliation {
    /// The document-scope value. Keys sort through `serde_json::Map`, which is
    /// a `BTreeMap` here, so the string is stable across runs.
    pub fn to_document_value(&self) -> serde_json::Value {
        serde_json::json!({
            "reviewed": self.reviewed,
            "withdrawn": self
                .withdrawn
                .iter()
                .map(|(k, v)| serde_json::json!({
                    "component": k,
                    "justified-by": v,
                }))
                .collect::<Vec<_>>(),
            "declined": self.declined,
        })
    }
}

/// Is this a Haskell component this pass is concerned with at all?
/// Issue #955 + #1281 — withdraw an optional mark only on evidence that is
/// not the mark itself.
///
/// The `.cabal` reader marks a dependency `Optional` when the only stanza
/// declaring it is excluded by `buildable:` under the flag defaults the
/// manifest DECLARES (milestone 955 / PR #1030). nixpkgs' Haskell package set
/// is generated by cabal2nix, which finalises each package under ITS flag
/// assignment — usually those same defaults, but nixpkgs overrides flags per
/// package, and where it does the two disagree. Left alone the document would
/// say both "optional, not in the default build" and, through a closure edge,
/// "runtime dependency", with nothing to tell a consumer that the two
/// sentences describe different build configurations.
///
/// # Why the previous test could only ever confirm the mark
///
/// The withdrawal used to ask whether the marked name appeared anywhere in
/// the closure's edge endpoints:
///
/// ```text
/// in_closure := { e.from } ∪ { e.to }   for every edge e
/// withdraw c ⟸ c.marked ∧ c.name ∈ in_closure
/// ```
///
/// A marked component is a closure **seed** — the walk is seeded from the
/// declared dependency set, which contains it — so the walk expands it and it
/// appears as `e.from` of its own out-edges. Membership was therefore true by
/// construction for every marked component, and `restored=2` on the measured
/// fixture meant only that two marks had been handed in. Nothing in the
/// project reached either one.
///
/// # What replaces it
///
/// A second closure, seeded from `declared \ marked`. A component that walk
/// still reaches really is built; one it does not reach keeps its mark, and so
/// does everything below it.
///
/// Two cheaper-looking fixes were considered and are both wrong:
///
/// - **`e.to` only.** Still unsound: a marked component reached by another
///   marked component is a `to`, so a pair of marks confirms itself.
/// - **`reached_from` with one parent outside the marked set.** Correct for a
///   directly-marked component, wrong one level down. Probe D measured 8
///   non-boot components reachable from the root *only* through the marked
///   pair on the public library #955 was filed against; each has a parent that
///   is not itself marked, so a parent-local test withdraws nothing for the
///   pair and still publishes all 8 as runtime-reachable. The error fans out,
///   so the test has to be global.
///
/// Re-seeding costs one extra breadth-first walk over an already-parsed
/// in-memory package set: no new I/O, no fetch.
pub fn reconcile_optional_with_closure(
    reachable_without_marks: &std::collections::BTreeMap<String, std::collections::BTreeSet<String>>,
    components: &mut [ResolvedComponent],
) -> OptionalReconciliation {
    let mut record = OptionalReconciliation::default();
    for c in components.iter_mut() {
        let marked = c
            .extra_annotations
            .get("waybill:optional-derivation")
            .and_then(|v| v.as_str())
            == Some("cabal-flag-disabled-stanza");
        if !marked {
            continue;
        }
        record.reviewed += 1;
        let Some(parents) = reachable_without_marks.get(c.name.as_str()) else {
            // FR-009 — declined. The scope AND its derivation both stand;
            // restoring one without the other would publish a scope with no
            // account of where it came from.
            record.declined += 1;
            continue;
        };
        // FR-007 — name the parent that justified it. A seed of the second
        // walk has no parent, in which case the project declares it directly
        // through a stanza that IS built.
        let justification = parents
            .iter()
            .next()
            .cloned()
            .unwrap_or_else(|| "declared by a buildable stanza".to_string());
        // Back to what it was before the mark: the reader only ever overrides
        // a Runtime scope, so Runtime is what it displaced.
        c.lifecycle_scope = Some(waybill_common::resolution::LifecycleScope::Runtime);
        c.extra_annotations.remove("waybill:optional-derivation");
        record.withdrawn.insert(c.name.clone(), justification);
    }
    record
}

/// Is this the project being scanned, rather than one of its dependencies?
///
/// Mirrors the detection in `nix/mod.rs`, which keys on `source_type` ending
/// in `main-module`.
fn is_main_module(c: &ResolvedComponent) -> bool {
    c.source_type
        .as_deref()
        .is_some_and(|t| t.ends_with("main-module"))
}

/// Spec 1666 (#1682): C172's note names what produced the emitted version,
/// read from the component's own source type and source files.
fn disagreement_note(c: &ResolvedComponent) -> String {
    let kind = match c.source_type.as_deref() {
        Some("hackage-stack-lock") => "the Stack lock file",
        Some("hackage-freeze") => "the freeze file",
        Some(other) => other,
        None => "an unrecorded source",
    };
    let mut files: Vec<&str> = c
        .evidence
        .source_file_paths
        .iter()
        .map(String::as_str)
        .filter(|f| !f.is_empty())
        .collect();
    files.sort_unstable();
    files.dedup();
    if files.is_empty() {
        format!("the emitted version came from {kind} and takes precedence")
    } else {
        format!(
            "the emitted version came from {kind} {} and takes precedence",
            files.join(", ")
        )
    }
}

fn is_haskell(c: &ResolvedComponent) -> bool {
    c.purl.as_str().starts_with("pkg:hackage/")
}

/// Is this component one this pass may *assign* a version to?
///
/// Deliberately narrow. Enrichment never introduces a component
/// (Principle XII constraint 1) and never overwrites a version that came
/// from a project-local freeze file, which outranks a nixpkgs-resolved one
/// (FR-013, contract C6).
fn is_enrichable(c: &ResolvedComponent) -> bool {
    is_haskell(c) && c.version.is_empty()
}

/// Enrich Haskell components with versions from the pinned nixpkgs.
///
/// Returns `None` when the gate (contract C1) did not open, which is the
/// common case: a repository with no flake, or no Haskell dependencies, does
/// no work and produces no annotation (SC-009).
pub fn enrich(
    scan_root: &Path,
    components: &mut Vec<ResolvedComponent>,
    opts: ResolveOptions,
    source: &dyn fetch::RevisionSource,
) -> Option<EnrichmentSummary> {
    if opts.disabled {
        return None;
    }
    // Gate half 2 first: it is free, and a repository with no Haskell
    // dependencies must not even read the lockfile (SC-009).
    if !components.iter().any(is_enrichable) {
        return None;
    }
    // The acquisition sequence lives in `load_package_set` so the milestone
    // 1275 closure-identity pass can reach the same package set without
    // inheriting the two gates above. Those gates are correct for THIS pass
    // and wrong for that one: `is_enrichable` accepts only versionless
    // components, so a repository whose only Haskell content arrives through
    // the derivation closure returns `None` here -- and that is exactly the
    // scan #1282 is about.
    let (pinned, location, mut packages) = match load_package_set(
        scan_root,
        opts.offline,
        source,
    ) {
        PackageSetLoad::NoLockfile => return None,
        PackageSetLoad::Degraded(reason) => {
            let mut s = degrade_all(components, reason);
            // Spec 1678 — the evaluation was never reached: the set it would
            // have evaluated against is unavailable.
            let reason = match eval_not_reached(&opts) {
                project_compiler::NoCompilerReason::EvaluationFailed => {
                    project_compiler::NoCompilerReason::PackageSetUnavailable
                }
                other => other,
            };
            s.project_compiler = opts.compilers.is_none().then(|| Err(project_compiler::NoCompiler::new(reason)));
            // #1418 — a requested eval tier records why it contributed
            // nothing even when the pass stopped before reaching it. Under
            // `--offline` that is the refusal the tier records anyway.
            if opts.nix_eval.is_some() {
                use super::eval::reason::DegradationReason;
                let r = if opts.offline {
                    DegradationReason::OfflineRequested
                } else {
                    DegradationReason::PackageSetUnavailable
                };
                tracing::info!(
                    target: "waybill::scan_fs::package_db::nix::haskell_packages",
                    reason = r.wire(),
                    "nix-eval: not reached, the nixpkgs Haskell package set was unavailable"
                );
                s.nix_eval = Some(NixEvalSummary {
                    degraded_reason: Some(r.wire().to_string()),
                    ..Default::default()
                });
            }
            return Some(s);
        }
        PackageSetLoad::Loaded(l) => (l.pinned, l.location, l.packages),
    };
    let mut nix_eval_divergences = Vec::new();

    // Milestone 1034 (#971 part A) — the opt-in evaluation tier.
    //
    // Last in the ladder because it is the most authoritative: parsing the
    // generated set, then the override file (#1033), then asking Nix. Every
    // failure here degrades to whatever the earlier rungs produced, so a
    // missing or unusable `nix` costs nothing that was already established.
    let mut nix_eval_summary: Option<NixEvalSummary> = None;
    let mut nix_eval_asked: std::collections::HashSet<String> = Default::default();
    // Captured where the tier finishes rather than read off `nix_eval_summary`,
    // which is moved into the summary struct further down.
    let mut nix_eval_ran_early = false;
    // Spec 1678 — the package set `flake.nix` names, and what evaluation
    // concluded about its compiler. Overwritten only by a successful run.
    let set_ref = package_set_ref(scan_root);
    let mut eval_compiler: project_compiler::CompilerOutcome =
        Err(project_compiler::NoCompiler::new(eval_not_reached(&opts)));
    if opts.nix_eval.is_some() && opts.offline {
        // `--offline` promises no outbound network calls. Evaluation resolves
        // the pinned revision through `getFlake`, which fetches when the nix
        // store lacks it, so the tier cannot honour that promise -- and nix's
        // own `--offline` does not stop it.
        let reason = super::eval::reason::DegradationReason::OfflineRequested;
        nix_eval_summary = Some(NixEvalSummary {
            degraded_reason: Some(reason.wire().to_string()),
            ..Default::default()
        });
        tracing::info!(
            target: "waybill::scan_fs::package_db::nix::haskell_packages",
            reason = reason.wire(),
            "nix-eval: skipped, --offline forbids the network this tier may need"
        );
    } else if let Some(cfg) = &opts.nix_eval {
        // Every Haskell component, not just the ones awaiting a version.
        // `is_enrichable` excludes components that already have one, but a
        // version that is present and *wrong* is precisely the #1033 case this
        // tier exists to correct — filtering those out would leave the tier
        // unable to supersede anything, which is the whole point of it.
        //
        // The scanned project itself is excluded. Asking nixpkgs about it is
        // not just useless but actively unsafe: a project shares its name with
        // whatever nixpkgs publishes under that name, and those are different
        // artifacts. Measured on one real project — the local source is
        // 2.2.2.0 and nixpkgs carries 2.2.0.0 under the same name. Applying
        // that answer would make the document claim the scanned tree is a
        // version it is not. The m926 local-version guard happens to prevent
        // it today; this removes the question instead of relying on that.
        let names: Vec<String> = components
            .iter()
            .filter(|c| is_haskell(c) && !is_main_module(c))
            .map(|c| c.name.clone())
            .collect();
        nix_eval_asked = names.iter().cloned().collect();
        let evaluator = super::eval::invoke::NixEvaluator;
        // Spec 1678 (FR-005) — the compiler of the set the flake names, read
        // in this same evaluation. Not asked under the closure, which wins.
        let query = if opts.compilers.is_none() { set_ref.query() } else { None };
        let (policy, ran) = super::eval::run(&pinned.revision, &names, query.as_ref(), cfg, &evaluator);
        match ran {
            Ok(outcome) => {
                nix_eval_ran_early = true;
                eval_compiler = compiler_outcome_from(&set_ref, &outcome);
                nix_eval_divergences = packages.apply_evaluated_versions(&outcome.versions);
                nix_eval_summary = Some(NixEvalSummary {
                    system: Some(outcome.system.as_str().to_string()),
                    evaluated: outcome.versions.len(),
                    superseded: nix_eval_divergences.len(),
                    degraded_reason: None,
                    policy: Some(policy),
                });
                tracing::info!(
                    target: "waybill::scan_fs::package_db::nix::haskell_packages",
                    // the outcome's own revision, not the caller's: this is
                    // the revision the versions actually describe
                    revision = %outcome.revision,
                    system = outcome.system.as_str(),
                    evaluated = outcome.versions.len(),
                    superseded = nix_eval_divergences.len(),
                    "nix-eval: evaluation superseded file-parsed versions"
                );
            }
            Err(reason) => {
                nix_eval_summary = Some(NixEvalSummary {
                    degraded_reason: Some(reason.wire().to_string()),
                    policy: Some(policy),
                    ..Default::default()
                });
                tracing::info!(
                    target: "waybill::scan_fs::package_db::nix::haskell_packages",
                    revision = %pinned.revision,
                    reason = reason.wire(),
                    detail = %reason,
                    "nix-eval: degrading to file-parsed versions"
                );
            }
        }
    }

    // Spec 1675 (#1763) — the repository's overlay pins outrank the parsed
    // and the evaluated package set: neither sees the overlay, and the build
    // uses what it binds (research R2). Applied here, before anything reads
    // a version, so the declared loop, the m985 walk and the m1273
    // reconciliation all see the pinned version and relations.
    //
    // The closure-identity pass gets this same set (FR-009, revised): a
    // closure member whose exact version a pin holds is confirmed against
    // the pin (C201 `confirmed-repository-overlay`), and takes the identity
    // the declared component took, so the two merge into one.
    let mut overlaid: std::collections::BTreeSet<String> = Default::default();
    if let Some(pins) = opts.overlay_pins.as_ref().filter(|p| !p.is_empty()) {
        let done = packages.apply_overlay_pins(pins);
        overlaid = pins
            .iter()
            .filter(|(_, v)| matches!(v, overlay_pins::PinVerdict::Apply(_)))
            .map(|(k, _)| k.clone())
            .collect();
        // The evaluated version an overlay replaced is the pin's `superseded`;
        // a C177 beside it would name a version the component does not carry.
        nix_eval_divergences.retain(|d| !overlaid.contains(&d.name));
        tracing::info!(
            target: "waybill::scan_fs::package_db::nix::haskell_packages",
            replaced = done.replaced,
            inserted = done.inserted,
            unread = done.unread,
            "nixpkgs-haskell: applied the repository's overlay pins (spec 1675)"
        );
    }
    let packages = packages;
    tracing::debug!(
        target: "waybill::scan_fs::package_db::nix::haskell_packages",
        revision = %pinned.revision,
        packages = packages.len(),
        nix_eval_superseded = nix_eval_divergences.len(),
        "nixpkgs-haskell: package set parsed"
    );
    if packages.is_empty() {
        // The tier ran before this rung; a later failure must not
        // erase what it established, or the document goes silent
        // about an evaluation that actually happened.
        let mut s = degrade_all(components, UnresolvedReason::SourceUnreachable);
        s.nix_eval = nix_eval_summary;
        s.project_compiler = opts.compilers.is_none().then(|| eval_compiler.clone());
        if nix_eval_ran_early {
            annotate_nix_eval_provenance(components, &nix_eval_asked, &nix_eval_divergences);
        }
        return Some(s);
    }

    // Boot libraries, unioned across every candidate compiler (FR-014a).
    // #975: a partial cache must not half-resolve. An offline miss on any
    // compiler configuration degrades the whole pass rather than proceeding
    // with an empty boot set.
    let BootSet { boot, aliases, candidates } =
        match boot_set(source, &location, &pinned.revision, scan_root, opts.offline) {
            Ok(v) => v,
            Err(e) => {
                let reason = UnresolvedReason::from(&e);
                tracing::info!(
                    target: "waybill::scan_fs::package_db::nix::haskell_packages",
                    revision = %pinned.revision,
                    reason = reason.as_str(),
                    "nixpkgs-haskell: degrading, compiler configuration unavailable"
                );
                // The tier ran before this rung; a later failure must not
                // erase what it established, or the document goes silent
                // about an evaluation that actually happened.
                let mut s = degrade_all(components, reason);
                s.nix_eval = nix_eval_summary;
                s.project_compiler = opts.compilers.is_none().then(|| eval_compiler.clone());
                if nix_eval_ran_early {
                    annotate_nix_eval_provenance(components, &nix_eval_asked, &nix_eval_divergences);
                }
                return Some(s);
            }
        };

    // Milestone 966 (FR-006) — with the project's compiler known from the
    // closure and present in the boot-library table, the compiler-supplied
    // set is exactly what that release ships, not the union over candidate
    // series: on a 9.6.6 closure `os-string`, nulled only by the 9.10+
    // configurations, is then resolved like any other dependency. `aliases`
    // and the offline-degradation rule above still come from the
    // configurations. Absent from the table, the union stands (FR-008).
    //
    // Spec 1678 (FR-002, FR-003) — without the closure, the release the
    // evaluation established narrows the set the same way. The closure, when
    // present, is the only source: its absence from the table does not let
    // the evaluation in.
    let from_closure = opts.compilers.is_some();
    let project_compiler: Option<(closure_compilers::GhcRelease, String)> = match &opts.compilers {
        Some(cc) => cc.project_in_table().map(|g| (g.clone(), cc.system.clone())),
        None => eval_compiler
            .as_ref()
            .ok()
            .filter(|c| boot_table::table().has_release(&c.release.version))
            .map(|c| (c.release.clone(), c.system.clone())),
    };
    let boot = match &project_compiler {
        Some((g, _)) => boot_table::table().names(&g.version).unwrap_or(boot),
        None => boot,
    };
    let compiler_version = |name: &str| -> Option<(&closure_compilers::GhcRelease, &'static str)> {
        let (g, system) = project_compiler.as_ref()?;
        boot_table::table().version_of(&g.version, name, system).map(|v| (g, v))
    };

    let nix_eval_ran = nix_eval_ran_early;
    let mut summary = EnrichmentSummary {
        revision: Some(pinned.revision.clone()),
        nix_eval: nix_eval_summary,
        project_compiler: (!from_closure).then(|| eval_compiler.clone()),
        ..Default::default()
    };
    let candidate_note = (candidates.len() > 1).then(|| {
        serde_json::Value::String(candidates.join(","))
    });

    // FR-013 / C6: a version already established locally wins, but a
    // disagreement with the pinned revision is recorded rather than silently
    // resolved. Without this the local value simply shadows nixpkgs and a
    // consumer never learns the two sources differ — which is exactly the
    // question someone comparing a Nix build to a cabal build is asking.
    //
    // Spec 1666 (#1682): a main module is skipped. Its version is the working
    // tree's and nixpkgs carries the project's last release, so the two are
    // not sources disagreeing about one build.
    for c in components.iter_mut().filter(|c| is_haskell(c) && !c.version.is_empty()) {
        if boot_libraries::is_boot_library(&c.name, &boot) || is_main_module(c) {
            continue;
        }
        if let Some(entry) = packages.get(&c.name) {
            if entry.version != c.version {
                summary.disagreements += 1;
                let note = disagreement_note(c);
                c.extra_annotations.insert(
                    ANN_VERSION_DISAGREEMENT.to_string(),
                    serde_json::json!({
                        "emitted": c.version,
                        "nixpkgs": entry.version,
                        "revision": pinned.revision,
                        "note": note,
                    }),
                );
            }
        }
    }

    for c in components.iter_mut().filter(|c| is_enrichable(c)) {
        // Milestone 966 (FR-005) — the compiler that built the scanned output
        // ships this library; its version is the table's. Ahead of
        // `classify`, which could only say "compiler-supplied".
        if let Some((g, v)) = compiler_version(&c.name) {
            apply_compiler_version(c, g, v, from_closure, &mut summary.renames);
            summary.resolved_from_compiler += 1;
            continue;
        }
        match classify(&c.name, &packages, &boot, &aliases, &pinned.revision) {
            // #1457: the package set does not see the flake's overlays, so
            // its version can be one the project's own declaration rules
            // out. Emitting it beside that declaration makes the document
            // contradict itself, so the version is withheld and the
            // disagreement counted. The rejected version is kept in C172 so
            // the evidence is not discarded along with the claim.
            ResolutionOutcome::Resolved { version, revision, .. }
                if version_range::contradicts(&c.requirement_ranges, &version) =>
            {
                let reason = UnresolvedReason::NixpkgsVersionViolatesRequirement;
                summary.note_unresolved(&reason);
                summary.disagreements += 1;
                c.extra_annotations.insert(
                    ANN_UNRESOLVED_REASON.to_string(),
                    serde_json::Value::String(reason.as_str().to_string()),
                );
                c.extra_annotations.insert(
                    ANN_VERSION_DISAGREEMENT.to_string(),
                    serde_json::json!({
                        "emitted": serde_json::Value::Null,
                        "nixpkgs": version,
                        "requirement-ranges": c.requirement_ranges,
                        "revision": revision,
                        "note": "the pinned revision's version does not satisfy \
                                 the project's declared requirement, so it was \
                                 not emitted; a flake overlay may pin another",
                    }),
                );
            }
            ResolutionOutcome::Resolved {
                version,
                source_hash,
                revision,
                license,
                origin,
                overlay_unread,
            } => {
                apply_resolved(
                    c,
                    ResolvedFacts {
                        version: &version,
                        source_hash: source_hash.as_deref(),
                        revision: &revision,
                        matched_by: pinned.matched_by,
                        pin_state: pinned.pin_state,
                        license: license.as_ref(),
                        origin: origin.as_deref(),
                        overlay_unread: overlay_unread.as_deref(),
                    },
                    &mut summary.renames,
                );
                summary.resolved += 1;
            }
            ResolutionOutcome::Unresolved { reason } => {
                summary.note_unresolved(&reason);
                c.extra_annotations.insert(
                    ANN_UNRESOLVED_REASON.to_string(),
                    serde_json::Value::String(reason.as_str().to_string()),
                );
                // FR-014b: only meaningful when the compiler was ambiguous.
                if reason == UnresolvedReason::CompilerSupplied {
                    if let Some(v) = candidate_note.clone() {
                        c.extra_annotations
                            .insert(ANN_CANDIDATE_COMPILERS.to_string(), v);
                    }
                    // Milestone 1273 (#1279, FR-014) — correct the reader's
                    // C151, which an operator filters on.
                    //
                    // The reader stamped "no cabal.project.freeze fallback",
                    // which was its best answer with no version in hand. For
                    // a package the COMPILER supplies it is the wrong answer:
                    // a freeze file would not pin it either. `cabal
                    // v2-freeze` declines to pin exactly this set (#938) —
                    // two independent tools declining for the same reason —
                    // so an operator told to go and produce one is being
                    // sent after something that does not exist.
                    //
                    // FR-014 asks that the reason distinguish
                    // compiler-supplied from undeterminable. This is where
                    // the pass learns which of the two it is, so this is
                    // where C151 is corrected rather than left stale.
                    c.extra_annotations.insert(
                        "waybill:unresolved-reason".to_string(),
                        serde_json::Value::String(
                            "supplied by the compiler; nixpkgs has no version \
                             to give and a freeze file would not pin it either"
                                .to_string(),
                        ),
                    );
                }
            }
        }
    }
    // ------------------------------------------------------------------
    // Milestone 985 (#962) — the transitive runtime closure.
    //
    // Runs AFTER declared classification so the declared set is known: a
    // package reachable both ways must be recorded as declared, and that
    // decision needs the declared set complete (FR-007).
    // ------------------------------------------------------------------
    if !opts.closure_disabled {
        // `is_haskell`, NOT `is_enrichable`. The declared loop above has
        // already assigned versions, and `is_enrichable` means "Haskell AND
        // still versionless" — so filtering on it here would seed the walk
        // with only the dependencies that FAILED to resolve. Measured while
        // building this: the closure reported declared=2 on a fixture
        // declaring four, and walked zero relations.
        let declared: Vec<String> = components
            .iter()
            .filter(|c| is_haskell(c))
            .map(|c| c.name.clone())
            .collect();

        let relations_of = |n: &str| packages.get(n).map(|e| e.runtime_relations.clone());
        let is_boot = |n: &str| boot_libraries::is_boot_library(n, &boot);
        let lookup = closure::RelationLookup { relations_of: &relations_of, is_boot: &is_boot };
        let mut result = closure::walk(&declared, &lookup);

        // Haskell components only (#1764). A crate or npm package named
        // `zlib` is not the Hackage `zlib`; keying on the bare name across
        // ecosystems suppressed the member, and its edges then had no
        // endpoint.
        let existing: std::collections::BTreeSet<String> =
            components.iter().filter(|c| is_haskell(c)).map(|c| c.name.clone()).collect();

        for member in &result.members {
            // Origin is recorded on EVERY member, declared ones included:
            // marking only transitive components makes absence ambiguous,
            // indistinguishable from a component the resolver never examined
            // (FR-006a).
            if !existing.contains(&member.name) {
                let mut c = new_closure_component(&member.name);
                // Milestone 966 — a boot library the walk reached carries the
                // project compiler's version too (FR-005: every boot-library
                // component).
                if let Some((g, v)) = compiler_version(&c.name) {
                    apply_compiler_version(&mut c, g, v, from_closure, &mut summary.renames);
                    summary.resolved_from_compiler += 1;
                    components.push(c);
                    continue;
                }
                // #984: the closure resolves aliased names too, so a
                // transitively-reached package whose bare name exists only
                // via the compiler configuration gets its version rather
                // than `absent-from-package-set`. This is the call site that
                // closes the one remaining nix-eval disagreement measured in
                // #962 -- `os-string`, reached through
                // `directory-ospath-streaming`.
                match classify(&c.name, &packages, &boot, &aliases, &pinned.revision) {
                    ResolutionOutcome::Resolved {
                        version,
                        source_hash,
                        revision,
                        license,
                        origin,
                        overlay_unread,
                    } => {
                        apply_resolved(
                            &mut c,
                            ResolvedFacts {
                                version: &version,
                                source_hash: source_hash.as_deref(),
                                revision: &revision,
                                matched_by: pinned.matched_by,
                                pin_state: pinned.pin_state,
                                license: license.as_ref(),
                                origin: origin.as_deref(),
                                overlay_unread: overlay_unread.as_deref(),
                            },
                            &mut summary.renames,
                        );
                    }
                    ResolutionOutcome::Unresolved { reason } => {
                        // FR-005a — emitted versionless with a reason, never
                        // dropped. The dependency is known to exist; it was
                        // read from another package's relation list.
                        *result
                            .summary
                            .unresolved
                            .entry(reason.as_str().to_string())
                            .or_insert(0) += 1;
                        c.extra_annotations.insert(
                            ANN_UNRESOLVED_REASON.to_string(),
                            serde_json::Value::String(reason.as_str().to_string()),
                        );
                    }
                }
                components.push(c);
            }
        }

        // Second pass so declared components added before the walk also get
        // their origin.
        let origin_of: std::collections::BTreeMap<&str, closure::ComponentOrigin> = result
            .members
            .iter()
            .map(|m| (m.name.as_str(), m.origin))
            .collect();
        // Also `is_haskell` — every Haskell component the resolver touched
        // carries an origin, resolved ones included (FR-006a).
        for c in components.iter_mut().filter(|c| is_haskell(c)) {
            if let Some(origin) = origin_of.get(c.name.as_str()) {
                c.extra_annotations.insert(
                    ANN_COMPONENT_ORIGIN.to_string(),
                    serde_json::Value::String(origin.as_str().to_string()),
                );
            }
        }

        tracing::info!(
            target: "waybill::scan_fs::package_db::nix::haskell_packages",
            declared = result.summary.declared,
            transitive = result.summary.transitive,
            relations_walked = result.summary.relations_walked,
            unresolved = ?result.summary.unresolved,
            "nixpkgs-haskell: runtime closure resolved"
        );
        summary.closure_edges = std::mem::take(&mut result.edges);
        summary.closure = Some(result.summary);

        // Milestone 1273 (#1281) — the optional-mark reconciliation.
        //
        // A SECOND walk, seeded from the declared set with the marked names
        // removed. The first walk cannot answer the question: it is seeded
        // from the set containing those names, so it reaches every one of
        // them by construction and can only confirm the marks it was handed.
        //
        // Reuses the same `RelationLookup` over the same already-parsed
        // package set, so this is one extra breadth-first traversal and no
        // new I/O.
        let marked: std::collections::BTreeSet<String> = components
            .iter()
            .filter(|c| {
                c.extra_annotations
                    .get("waybill:optional-derivation")
                    .and_then(|v| v.as_str())
                    == Some("cabal-flag-disabled-stanza")
            })
            .map(|c| c.name.clone())
            .collect();
        let reconciliation = if marked.is_empty() {
            // Ran, with nothing to review. Distinct from "did not run"
            // (FR-008), which is `None`.
            OptionalReconciliation::default()
        } else {
            let unmarked_seed: Vec<String> = declared
                .iter()
                .filter(|n| !marked.contains(*n))
                .cloned()
                .collect();
            let without = closure::walk(&unmarked_seed, &lookup);
            let reachable: std::collections::BTreeMap<
                String,
                std::collections::BTreeSet<String>,
            > = without
                .members
                .into_iter()
                .map(|m| (m.name, m.reached_from))
                .collect();
            reconcile_optional_with_closure(&reachable, components)
        };
        // DEBUG, not INFO. `scan_cmd` owns the operator-facing report and
        // distinguishes all three FR-008 states there; a second INFO line
        // here said roughly the same thing twice.
        //
        // Mutation M31 is what surfaced it: demoting this line changed
        // nothing any test could observe, because the report that matters
        // still fired. A log nobody would miss is a log that should not be
        // competing for an operator's attention at INFO.
        tracing::debug!(
            target: "waybill::scan_fs::package_db::nix::haskell_packages",
            reviewed = reconciliation.reviewed,
            withdrawn = reconciliation.withdrawn.len(),
            declined = reconciliation.declined,
            "nixpkgs-haskell: optional-mark reconciliation computed; a mark is \
             withdrawn only where a closure seeded WITHOUT the marked set \
             still reaches the component (#1281)"
        );
        summary.optional_reconciliation = Some(reconciliation);
    }

    // Phase 2 of the tier: the closure has now added components the first
    // evaluation never saw. Phase 1 corrected the package set before the walk,
    // so those components inherited any correction that applied to an entry it
    // touched -- but nix was never *asked* about a package that appears only
    // transitively, which on real projects is most of them (34 of 53 on one,
    // 146 of 190 on another). Asking now closes that gap; the measured cost of
    // a second evaluation is a fraction of a second.
    if nix_eval_ran {
        if let Some(cfg) = &opts.nix_eval {
            let unasked: Vec<String> = components
                .iter()
                .filter(|c| is_haskell(c) && !is_main_module(c))
                .map(|c| c.name.clone())
                .filter(|n| !nix_eval_asked.contains(n))
                .collect();
            if !unasked.is_empty() {
                let evaluator = super::eval::invoke::NixEvaluator;
                // The first pass's C217 record stands: this pass evaluates
                // only with its own verified token, under the same policy,
                // and a failed pre-flight here evaluates nothing.
                match super::eval::run(&pinned.revision, &unasked, None, cfg, &evaluator).1 {
                    Ok(outcome) => {
                        let mut corrected = 0usize;
                        // Spec 1675: an overlay pin outranks evaluation here too.
                        for c in components
                            .iter_mut()
                            .filter(|c| is_haskell(c) && !overlaid.contains(&c.name))
                        {
                            let Some(Some(evaluated)) = outcome.versions.get(&c.name) else {
                                continue;
                            };
                            if !c.version.is_empty() && &c.version != evaluated {
                                nix_eval_divergences.push(
                                    package_set::EvaluatedDivergence {
                                        name: c.name.clone(),
                                        file_parsed: c.version.clone(),
                                        evaluated: evaluated.clone(),
                                    },
                                );
                                correct_version_in_place(
                                    c,
                                    evaluated,
                                    &mut summary.renames,
                                );
                                corrected += 1;
                            }
                        }
                        nix_eval_asked.extend(unasked.iter().cloned());
                        if let Some(n) = summary.nix_eval.as_mut() {
                            n.evaluated += outcome.versions.len();
                            n.superseded += corrected;
                        }
                        tracing::info!(
                            target: "waybill::scan_fs::package_db::nix::haskell_packages",
                            transitive_evaluated = outcome.versions.len(),
                            corrected,
                            "nix-eval: second pass over transitively-reached packages"
                        );
                    }
                    Err(reason) => {
                        // Phase 1's results stand; only the extra coverage is
                        // lost, so this is not a degradation of the pass.
                        tracing::info!(
                            target: "waybill::scan_fs::package_db::nix::haskell_packages",
                            reason = reason.wire(),
                            "nix-eval: second pass unavailable; declared-only coverage"
                        );
                    }
                }
            }
        }
        annotate_nix_eval_provenance(components, &nix_eval_asked, &nix_eval_divergences);
    }

    // Milestone 1276 — hand the compiler-supplied set on to the scope
    // propagation, which cannot re-derive it: it runs for scans with no
    // `--nix-closure`, where nothing else reads the compiler configurations.
    summary.boot_libraries = Some(boot.clone());
    if let Some((g, _)) = &project_compiler {
        tracing::info!(
            target: "waybill::scan_fs::package_db::nix::haskell_packages",
            compiler = %g.label,
            boot_libraries = boot.len(),
            versioned = summary.resolved_from_compiler,
            "nixpkgs-haskell: boot libraries versioned from the closure's compiler"
        );
    }

    // Milestone 1275 — hand the parsed set on rather than making the
    // closure-identity pass re-read it. Moved, not cloned, and set here
    // because this is the first point at which nothing else needs it.
    // Measured: a second parse of this file costs 1,121 ms (T005).
    summary.package_set = Some(packages);

    Some(summary)
}

/// A component for a package the closure reached that nothing else emitted.
///
/// Mirrors what the design-tier readers produce: no version yet (the caller
/// classifies), design tier, and a PURL without a version so
/// `apply_resolved` rewrites it — and records the rewrite, so the edges
/// pointing at it are rewritten too (#980).
fn new_closure_component(name: &str) -> ResolvedComponent {
    use waybill_common::resolution::{ResolutionEvidence, ResolutionTechnique};
    let purl = waybill_common::types::purl::Purl::new(&format!("pkg:hackage/{name}"))
        .unwrap_or_else(|_| {
            // Unreachable for a Hackage name, but Principle IV forbids
            // `.unwrap()` in production; fall back to a name-only PURL.
            waybill_common::types::purl::Purl::new("pkg:hackage/unknown")
                .expect("static fallback purl is valid")
        });
    ResolvedComponent {
        build_inclusion: None,
        artifact_presence: None,
        scope_evidence: None,
        name: name.to_string(),
        version: String::new(),
        purl,
        evidence: ResolutionEvidence {
            technique: ResolutionTechnique::UrlPattern,
            confidence: 0.95,
            source_connection_ids: vec![],
            source_file_paths: vec![],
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
        source_type: None,
        sbom_tier: Some(waybill_common::types::vocab::SbomTier::Design),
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
        extra_annotations: Default::default(),
        binary_role: None,
    }
}

/// Attach a resolved version, its hash and its provenance.
///
/// The hash goes into `hashes`, which every emitter already maps to its
/// format's **native** checksum field — research R2 verified this value is a
/// flat SHA-256 of the source tarball, so a `waybill:` annotation would
/// violate Principle V.
/// Correct one component's version in place, recording the PURL rewrite.
///
/// Narrower than [`apply_resolved`] on purpose: this runs on a component that
/// has already been resolved and annotated, so it must change the version and
/// the identity and nothing else. Re-running `apply_resolved` would re-stamp
/// provenance annotations that describe the earlier, superseded resolution.
fn correct_version_in_place(
    c: &mut ResolvedComponent,
    version: &str,
    renames: &mut Vec<(String, String)>,
) {
    c.version = version.to_string();
    if let Ok(p) = waybill_common::types::purl::Purl::new(&format!(
        "pkg:hackage/{}@{}",
        c.name, version
    )) {
        let before = c.purl.as_str().to_string();
        let after = p.as_str().to_string();
        if before != after {
            renames.push((before, after));
        }
        c.purl = p;
    }
}

/// Attach C177 / C181 to every Haskell component the document will carry.
///
/// Called from the normal path AND from every degradation path that runs after
/// the tier. The tier's work must not be erased by a later, unrelated failure:
/// a scan that evaluated 21 attributes and then degraded for want of a compiler
/// configuration still knows which components were checked, and saying so is
/// the point of C181.
fn annotate_nix_eval_provenance(
    components: &mut [ResolvedComponent],
    asked: &std::collections::HashSet<String>,
    divergences: &[package_set::EvaluatedDivergence],
) {
    let superseded: std::collections::HashMap<&str, &str> = divergences
        .iter()
        .map(|d| (d.name.as_str(), d.file_parsed.as_str()))
        .collect();
    for c in components.iter_mut().filter(|c| is_haskell(c)) {
        let origin = if asked.contains(&c.name) {
            "evaluated"
        } else {
            "file-parsed"
        };
        c.extra_annotations.insert(
            ANN_NIX_EVAL_ORIGIN.to_string(),
            serde_json::Value::String(origin.to_string()),
        );
        if let Some(file_parsed) = superseded.get(c.name.as_str()) {
            c.extra_annotations.insert(
                ANN_NIX_EVAL_SUPERSEDED.to_string(),
                serde_json::Value::String((*file_parsed).to_string()),
            );
        }
    }
}

/// C181 — whether this component's version came from evaluating Nix or from
/// parsing the package-set files.
///
/// Emitted on **every** component the tier examined, agreements included.
/// Marking only the superseded ones would make absence ambiguous: a consumer
/// could not tell "the tier checked this and agreed" from "the tier never
/// looked at it", and those are different claims. This is the trap C175
/// documents for declared-vs-transitive, applied here.
const ANN_NIX_EVAL_ORIGIN: &str = "waybill:nix-eval-origin";

/// C177 — the file-parsed version an evaluated one superseded.
///
/// Retained rather than dropped: the divergence between the two sources is how
/// issue #1033 was found, and discarding the loser would remove the signal
/// that catches the next one.
const ANN_NIX_EVAL_SUPERSEDED: &str = "waybill:nix-eval-superseded-version";

/// Milestone 1273 (#1280, FR-010/FR-011/FR-012) — attach the license the
/// pinned revision declares.
///
/// Called only from [`apply_resolved`], which is the single place this pass
/// assigns a version. That is what makes FR-012 structural rather than
/// asserted: a component the resolution did not resolve is never reached by
/// this code, so no license can be invented for it.
///
/// A canonical expression goes into `licenses`, the field every emitter
/// already maps to its own format's **native** license slot. Principle V's
/// primary case: no `waybill:` annotation carries the license itself.
///
/// Which slot each format uses is deliberately NOT named here. This is
/// resolution code and must stay format-neutral, an invariant
/// `spdx3_us3_acceptance::scenario_1` enforces by grepping this tree for
/// format-specific identifiers — prose included, which is how naming one in
/// this very comment turned the gate red. The per-format mapping lives in
/// `docs/reference/sbom-format-mapping.md` and in the emitters.
///
/// FR-011's uncanonicalisable declaration becomes `LicenseRef-<sanitized>`
/// through the shared `sanitize_license_operand_to_ref` helper — the standard
/// mechanism for a license that is not on the SPDX list, and the one
/// milestone 185 (rpm) and milestone 202 already emit, byte-identically
/// across formats. The `LicenseRef-` prefix **is** the record that the value
/// is not a canonical identifier, so FR-011's "record that it is
/// uncanonicalised" is satisfied by a standards-native construct rather than
/// a new annotation.
/// Shared with the milestone 1275 closure-identity pass, so that "by the same
/// rules the existing resolution uses" (FR-002, C3) is one implementation
/// rather than two that agree today.
pub fn attach_declared_license(
    c: &mut ResolvedComponent,
    license: Option<&package_set::DeclaredLicense>,
) {
    use waybill_common::types::license::{
        sanitize_license_operand_to_ref, SpdxExpression,
    };
    // A license already present outranks this one: a project-local
    // declaration (milestone 1010) or an earlier enrichment is closer to the
    // artifact than a distro's package set.
    if !c.licenses.is_empty() {
        return;
    }
    let Some(declared) = license else { return };
    // FR-020 — the signal is logged as well as emitted, so an operator can
    // see what the revision declared and whether it canonicalised without
    // diffing the document.
    tracing::debug!(
        target: "waybill::scan_fs::package_db::nix::haskell_packages",
        component = %c.name,
        declared = %declared.as_declared(),
        canonical = declared.is_canonical(),
        "nixpkgs-haskell: attaching the license the pinned revision declares"
    );
    match declared {
        package_set::DeclaredLicense::Canonical(e) => c.licenses.push(e.clone()),
        package_set::DeclaredLicense::Uncanonical(raw) => {
            if let Some(id) = sanitize_license_operand_to_ref(raw) {
                if let Ok(e) = SpdxExpression::new(&format!("LicenseRef-{id}")) {
                    c.licenses.push(e);
                }
            }
        }
    }
}

/// Attach the revision's source hash, or no hash at all.
///
/// `ContentHash::sha256` validates both the alphabet and the 64-char width. A
/// value that fails here contributes no hash rather than a malformed one,
/// which is the same posture the base32 decoder takes (Principle IX). It
/// should be unreachable: the decoder already rejected anything that was not
/// 32 bytes.
///
/// Shared with the milestone 1275 closure-identity pass (FR-003, C4), so the
/// "hex or nothing, never malformed" rule has one implementation.
pub fn attach_source_hash(c: &mut ResolvedComponent, source_hash: Option<&str>) {
    let Some(hex) = source_hash else { return };
    match ContentHash::sha256(hex) {
        Ok(h) => c.hashes.push(h),
        Err(e) => tracing::debug!(
            target: "waybill::scan_fs::package_db::nix::haskell_packages",
            error = %e,
            package = %c.name,
            "nixpkgs-haskell: refusing a source hash that failed validation"
        ),
    }
}

/// What the pinned revision says about one resolved component.
///
/// A struct rather than eight positional parameters. Milestone 1273 added the
/// license and crossed clippy's argument threshold, which is a fair signal:
/// `version`, `source_hash` and `license` all come from the same package-set
/// entry and `revision`, `matched_by` and `pin_state` all describe the same
/// pin, so passing them separately was already losing that structure.
pub struct ResolvedFacts<'a> {
    pub version: &'a str,
    pub source_hash: Option<&'a str>,
    pub revision: &'a str,
    pub matched_by: NixpkgsMatch,
    pub pin_state: &'a str,
    pub license: Option<&'a package_set::DeclaredLicense>,
    /// Spec 1675 — the overlay pin that set `version`, when one did.
    pub origin: Option<&'a package_set::OverlayOrigin>,
    /// Spec 1675 (FR-007) — an overlay pin this name could not take.
    pub overlay_unread: Option<&'a package_set::OverlayUnread>,
}

fn apply_resolved(
    c: &mut ResolvedComponent,
    facts: ResolvedFacts<'_>,
    renames: &mut Vec<(String, String)>,
) {
    let ResolvedFacts {
        version,
        source_hash,
        revision,
        matched_by,
        pin_state,
        license,
        origin,
        overlay_unread,
    } = facts;
    c.version = version.to_string();
    attach_declared_license(c, license);
    // Milestone 1273 (#1279, FR-013) — the reader's C151 is now stale.
    //
    // It was correct when stamped: at read time the component had no version
    // and the reason named the artifact that would have supplied one
    // (`no cabal.project.freeze fallback`, `no stack.yaml.lock fallback`).
    // This pass has just supplied it from the pinned revision, so the
    // annotation describes a situation that no longer exists — and a
    // consumer filtering on it to find what waybill could not identify is
    // actively misled rather than merely under-informed.
    //
    // Removed HERE, in the same mutation that assigns the version, rather
    // than swept at emission time. The fact changed here; a sweep would also
    // have to decide what to do about every other reader's C151, which
    // FR-015 puts out of scope.
    c.extra_annotations.remove("waybill:unresolved-reason");
    // The PURL must carry the version too, or the component is versioned in
    // one place and not the other.
    //
    // #980: the PURL is also the dependency graph's identity
    // (`Relationship::from`/`::to` are PURL strings) and the edges were built
    // before this pass runs, so the rewrite is recorded and the endpoints
    // updated by `apply_renames`. Changing identity without changing the
    // edges orphans the component in every format.
    //
    // Spec 1675 (research R3): an overlay pin built from a git checkout is not
    // the Hackage release, so its PURL carries `vcs_url` and a `vcs`
    // reference, built by the closure tier's `VcsSource` so the two tiers give
    // one source one identity.
    let vcs = origin.and_then(|o| match &o.src {
        overlay_pins::PinSrc::Git { url, rev } => Some(super::closure::emit::VcsSource {
            url: url.clone(),
            rev: rev.clone(),
        }),
        overlay_pins::PinSrc::Hackage | overlay_pins::PinSrc::Other => None,
    });
    let location = vcs.as_ref().map(|v| v.location());
    let qualifiers: Vec<(&str, &str)> = location.as_deref().map(|l| vec![("vcs_url", l)]).unwrap_or_default();
    if let Ok(p) = waybill_common::types::purl::Purl::from_parts("hackage", &c.name, Some(version), &qualifiers) {
        let before = c.purl.as_str().to_string();
        let after = p.as_str().to_string();
        if before != after {
            renames.push((before, after));
        }
        c.purl = p;
    }
    if let Some(v) = &vcs {
        let reference = v.reference();
        if !c.external_references.contains(&reference) {
            c.external_references.push(reference);
        }
    }
    attach_source_hash(c, source_hash);
    c.sbom_tier = Some(waybill_common::types::vocab::SbomTier::Source);
    let mut via = serde_json::json!({
        "source": "nixpkgs",
        "revision": revision,
        "matched-by": matched_by.as_str(),
        "pin-state": pin_state,
    });
    if let Some(map) = via.as_object_mut() {
        // Spec 1675 — C169 W-1: the version came from the repository's
        // overlay, applied over the package set the other fields name.
        if let Some(o) = origin {
            map.insert("source".to_string(), "repository-overlay".into());
            map.insert("form".to_string(), o.form.as_str().into());
            map.insert("file".to_string(), o.file.clone().into());
            map.insert("src".to_string(), o.src.as_str().into());
            if let Some(old) = &o.superseded {
                map.insert("superseded".to_string(), old.clone().into());
            }
            // #1779 — the other overlays that pin the same version.
            if !o.agreeing.is_empty() {
                map.insert("agreeing-pins".to_string(), o.agreeing.clone().into());
            }
            // #1780 — the pin is the versioned alias's this name was rebound to.
            if let Some(alias) = &o.rebound_from {
                map.insert("rebound-from".to_string(), alias.clone().into());
            }
        }
        // C169 W-2 (FR-007): an overlay bound this name, unreadably.
        if let Some(u) = overlay_unread {
            map.insert(
                "overlay-unread".to_string(),
                serde_json::json!({ "reason": u.reason.as_str(), "files": u.files }),
            );
        }
    }
    c.extra_annotations.insert(ANN_RESOLVED_VIA.to_string(), via);
}

/// Milestone 966 — give a boot library the version its compiler shipped.
///
/// Not [`apply_resolved`]: that records a nixpkgs resolution (C176, the
/// source hash and license of a package-set entry, and the `source` tier),
/// and none of that is true here. The version comes from the compiler
/// release, which C218 names.
///
/// The tier is not set here. Milestone 966 kept the reader's tier on purpose
/// (clarified 2026-11-12), but under `--nix-closure` that gave one library
/// two tiers in one document. `resolve::closure_resolved_tier::retier` now
/// re-tiers every C218 component to `build` once the closure has run
/// (spec 1650, #1681).
///
/// C170 and C171 are never written on this path, and the reader's C151
/// ("no freeze file") is withdrawn because the version it was missing is now
/// present, for the reason `apply_resolved` gives.
///
/// Spec 1678 (FR-004): a release established without the closure (from
/// evaluation or a Stack lock) makes the component `source`, the tier of a
/// version taken from the project's pinned package set or lock. A closure
/// release leaves the tier alone; spec 1650's `retier` lifts it to `build`,
/// because the closure holds the compiler.
pub fn apply_compiler_version(
    c: &mut ResolvedComponent,
    compiler: &closure_compilers::GhcRelease,
    version: &str,
    from_closure: bool,
    renames: &mut Vec<(String, String)>,
) {
    correct_version_in_place(c, version, renames);
    if !from_closure {
        c.sbom_tier = Some(waybill_common::types::vocab::SbomTier::Source);
    }
    c.extra_annotations.remove("waybill:unresolved-reason");
    c.extra_annotations.remove(ANN_UNRESOLVED_REASON);
    c.extra_annotations.remove(ANN_CANDIDATE_COMPILERS);
    c.extra_annotations.insert(
        ANN_BOOT_LIBRARY_COMPILER.to_string(),
        serde_json::Value::String(compiler.label.clone()),
    );
}

/// Mark every enrichable component unresolved with one reason.
fn degrade_all(
    components: &mut [ResolvedComponent],
    reason: UnresolvedReason,
) -> EnrichmentSummary {
    let mut summary = EnrichmentSummary {
        degraded_reason: Some(reason.as_str().to_string()),
        ..Default::default()
    };
    for c in components.iter_mut().filter(|c| is_enrichable(c)) {
        summary.note_unresolved(&reason);
        c.extra_annotations.insert(
            ANN_UNRESOLVED_REASON.to_string(),
            serde_json::Value::String(reason.as_str().to_string()),
        );
    }
    summary
}

/// Read a revision's file from cache, retrieving it only on a miss.
/// Retrieve one artifact, preferring the local cache (#975).
///
/// `offline` refuses the *network* call, not the cache read. A cache read is
/// the local filesystem, which is what `--offline` promises to fall back to,
/// and the key is the pinned revision — immutable, so a hit cannot be stale.
/// Before #975 the offline check sat in `enrich`, above this function, so a
/// fully-hydrated cache resolved nothing.
/// What acquiring the pinned package set concluded.
///
/// Three variants because `enrich` has always had three behaviours here, and
/// collapsing them loses the distinction between "there is nothing to resolve
/// against" and "there is, and we could not reach it" (Principle X). An
/// `Option<Result<_, _>>` would carry the same information and say nothing
/// about what the outer `None` meant.
// `Loaded` carries a 19,437-entry package set and the other two carry almost
// nothing, which clippy flags as a large size difference. Boxing it would add
// an allocation to the only variant on the hot path to save stack on two that
// are returned once per scan, so the lint is allowed here with that reasoning
// rather than silenced by a `Box` nobody wanted.
#[allow(clippy::large_enum_variant)]
pub enum PackageSetLoad {
    /// No `flake.lock`, or one that does not parse. Nothing is pinned, so
    /// there is nothing to resolve against and nothing to report.
    NoLockfile,
    /// A revision was pinned, and the package set could not be obtained.
    Degraded(UnresolvedReason),
    /// The set is in hand.
    Loaded(LoadedPackageSet),
}

/// The pinned revision's Haskell package set, and where it came from.
pub struct LoadedPackageSet {
    /// The nixpkgs input as `flake.lock` records it.
    pub pinned: PinnedNixpkgs,
    /// Retrieval location, retained because callers fetch further files from
    /// the same revision (the compiler configurations, for one).
    pub location: Location,
    /// Parsed, with `configuration-common.nix`'s version rebinds applied.
    pub packages: package_set::PackageSet,
}

/// Acquire the pinned revision's Haskell package set.
///
/// Extracted from `enrich` (milestone 1275, T004) so that a second pass can
/// read the same set without inheriting `enrich`'s enrichability gate. The
/// sequence is unchanged: lockfile, pinned revision, retrieval location,
/// `hackage-packages.nix` preferring the cache, then
/// `configuration-common.nix`'s rebinds applied best-effort.
///
/// Retrieval goes through `cached_or_fetch`, so an already-warmed per-revision
/// cache costs no network call -- which is what lets a second caller read the
/// set without a second fetch. It does cost a second PARSE; the measured cost
/// is recorded in `specs/1275-closure-hackage-identity/measurements/findings.md`.
pub fn load_package_set(
    scan_root: &Path,
    offline: bool,
    source: &dyn fetch::RevisionSource,
) -> PackageSetLoad {
    let lock_path = scan_root.join("flake.lock");
    if !lock_path.exists() {
        return PackageSetLoad::NoLockfile;
    }
    let doc = match super::lockfile::parse_flake_lock(&lock_path) {
        Ok(d) => d,
        Err(e) => {
            tracing::debug!(target: "waybill::scan_fs::package_db::nix::haskell_packages", error = ?e, "nixpkgs-haskell: flake.lock unparseable");
            return PackageSetLoad::NoLockfile;
        }
    };
    // A nixpkgs-shaped input pinned to an exact revision.
    let pinned = match pinned_nixpkgs(&doc) {
        Ok(p) => p,
        Err(reason) => return PackageSetLoad::Degraded(reason),
    };
    // #975: the offline check used to sit HERE, above every retrieval, so a
    // scan with the pinned revision already cached resolved nothing. It now
    // lives inside `cached_or_fetch`, which refuses the network call but
    // still reads the cache, and surfaces `OfflineCacheMiss` when the cache
    // genuinely lacks the artifact. A cold offline scan degrades exactly as
    // it did before.
    let Some(location) = pinned.location.clone() else {
        return PackageSetLoad::Degraded(UnresolvedReason::SourceUnsupported);
    };

    // Retrieve the package set, preferring the cache (FR-010, SC-005).
    let text = match cached_or_fetch(
        source,
        &location,
        &pinned.revision,
        HACKAGE_PACKAGES_PATH,
        HACKAGE_PACKAGES_KEY,
        offline,
    ) {
        Ok(t) => t,
        Err(e) => {
            let reason = UnresolvedReason::from(&e);
            tracing::info!(
                target: "waybill::scan_fs::package_db::nix::haskell_packages",
                revision = %pinned.revision,
                reason = reason.as_str(),
                "nixpkgs-haskell: degrading, package set unavailable"
            );
            return PackageSetLoad::Degraded(reason);
        }
    };
    let mut packages = package_set::parse(&text);
    // Issue #1033 — apply the shared override file's version rebinds.
    //
    // Best-effort by design: this file supplements the generated set, so if it
    // cannot be retrieved the resolution proceeds on the generated versions
    // exactly as it did before. Degrading the whole scan because a supplement
    // is unavailable would trade a small, bounded inaccuracy for none at all.
    match cached_or_fetch(
        source,
        &location,
        &pinned.revision,
        CONFIGURATION_COMMON_PATH,
        CONFIGURATION_COMMON_KEY,
        offline,
    ) {
        Ok(common) => {
            let rebinds = package_set::parse_top_level_version_rebinds(&common);
            let changed = packages.apply_version_rebinds(&rebinds);
            tracing::debug!(
                target: "waybill::scan_fs::package_db::nix::haskell_packages",
                revision = %pinned.revision,
                rebinds = rebinds.len(),
                changed,
                "nixpkgs-haskell: applied configuration-common.nix version rebinds"
            );
        }
        Err(e) => {
            tracing::info!(
                target: "waybill::scan_fs::package_db::nix::haskell_packages",
                revision = %pinned.revision,
                error = ?e,
                "nixpkgs-haskell: configuration-common.nix unavailable; \
                 resolving on the generated package set alone (#1033)"
            );
        }
    }
    PackageSetLoad::Loaded(LoadedPackageSet { pinned, location, packages })
}

fn cached_or_fetch(
    source: &dyn fetch::RevisionSource,
    location: &Location,
    rev: &str,
    path: &str,
    key: &str,
    offline: bool,
) -> Result<String, FetchError> {
    if let Some(hit) = cache::read(rev, key) {
        return Ok(hit);
    }
    if offline {
        return Err(FetchError::OfflineCacheMiss);
    }
    let text = source.fetch(location, rev, path)?;
    cache::write(rev, key, &text);
    Ok(text)
}

/// GHC series a flake might name, newest first.
const KNOWN_GHC_SERIES: &[&str] = &[
    "9.16.x", "9.14.x", "9.12.x", "9.10.x", "9.8.x", "9.6.x", "9.4.x", "9.0.x",
];

/// Union the boot libraries of every candidate compiler, and name the
/// candidates.
///
/// Candidates come from an explicit `haskell.packages.ghc<NN>` path in the
/// project's flake when one is found, and from every known series otherwise.
/// A configuration that cannot be retrieved contributes nothing rather than
/// aborting: a missing series is not a reason to stop resolving.
/// Shared with the milestone 1275 closure-identity pass, which needs the
/// same nulled set to tell a GHC boot library from a package the closure
/// merely lacks (FR-012c).
pub fn boot_set(
    source: &dyn fetch::RevisionSource,
    location: &Location,
    rev: &str,
    scan_root: &Path,
    offline: bool,
) -> Result<BootSet, FetchError> {
    let candidates = candidate_series(scan_root);
    let mut texts: Vec<String> = Vec::new();
    for series in &candidates {
        let path = format!("pkgs/development/haskell-modules/configuration-ghc-{series}.nix");
        let key = format!("configuration-ghc-{series}.nix");
        match cached_or_fetch(source, location, rev, &path, &key, offline) {
            Ok(text) => texts.push(text),
            // #975 — the one error that must NOT be tolerated. Every other
            // failure means the series genuinely is not there, and the union
            // rule makes a missing series safe. An offline cache miss means
            // the opposite: the configuration exists and we simply declined
            // to look. Tolerating it yields an EMPTY boot set, so every boot
            // library takes a version from the package set instead of being
            // classified `compiler-supplied` — a version the build never
            // uses, asserted with a source hash. Principle III: fail closed.
            Err(e @ FetchError::OfflineCacheMiss) => return Err(e),
            Err(_) => {}
        }
    }
    let boot = boot_libraries::union_nulled(texts.iter().map(String::as_str));
    // #984: the same files also rebind bare names onto versioned attributes.
    let aliases = boot_libraries::union_aliases(texts.iter().map(String::as_str));
    Ok(BootSet { boot, aliases, candidates })
}

/// What one pass learns from the candidate compiler configurations.
///
/// Both halves come from the same files and are always read together, so they
/// travel together rather than as a widening tuple.
pub struct BootSet {
    /// Names the compiler supplies; never resolved from Hackage.
    pub boot: BTreeSet<String>,
    /// #984 — bare name → the versioned attribute it actually refers to.
    pub aliases: std::collections::BTreeMap<String, String>,
    /// The GHC series considered, for the document-scope record.
    pub candidates: Vec<String>,
}

/// Spec 1678 (research R3) — the package set `flake.nix` builds with, read
/// as text. `flake.nix` is a program, and evaluating the repository's own
/// expressions is what `--nix-eval` never does (FR-005), so the literal
/// reference is the available signal. The same file `candidate_series` reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PackageSetRef {
    /// `haskellPackages` and no `haskell.packages.<name>`.
    HaskellPackages,
    /// Exactly one literal `haskell.packages.<name>`.
    Named(String),
    /// `haskell.packages.${…}`: chosen by an expression.
    NotLiteral,
    /// More than one literal name.
    Several(Vec<String>),
    /// Neither, or no `flake.nix`.
    NotNamed,
}

impl PackageSetRef {
    /// The compiler query for the evaluation, when the reference names one
    /// set.
    fn query(&self) -> Option<super::eval::result::CompilerQuery> {
        use super::eval::result::CompilerQuery;
        match self {
            Self::HaskellPackages => Some(CompilerQuery::HaskellPackages),
            Self::Named(n) => Some(CompilerQuery::Named(n.clone())),
            _ => None,
        }
    }

    /// The names C219 reports (`sets`).
    fn sets(&self) -> Vec<String> {
        match self {
            Self::HaskellPackages => vec!["haskellPackages".to_string()],
            Self::Named(n) => vec![n.clone()],
            Self::Several(v) => v.clone(),
            Self::NotLiteral | Self::NotNamed => Vec::new(),
        }
    }
}

/// The package-set reference in `<scan_root>/flake.nix`.
pub fn package_set_ref(scan_root: &Path) -> PackageSetRef {
    std::fs::read_to_string(scan_root.join("flake.nix"))
        .map(|t| package_set_ref_of(&t))
        .unwrap_or(PackageSetRef::NotNamed)
}

fn package_set_ref_of(text: &str) -> PackageSetRef {
    use std::sync::OnceLock;
    static NON_LITERAL: OnceLock<Option<regex::Regex>> = OnceLock::new();
    static LITERAL: OnceLock<Option<regex::Regex>> = OnceLock::new();
    static HP: OnceLock<Option<regex::Regex>> = OnceLock::new();
    let non_literal = NON_LITERAL.get_or_init(|| regex::Regex::new(r#"haskell\.packages\.("?\$\{)"#).ok());
    let literal = LITERAL
        .get_or_init(|| regex::Regex::new(r#"haskell\.packages\.(?:"([A-Za-z0-9_.-]+)"|([A-Za-z0-9_-]+))"#).ok());
    let hp = HP.get_or_init(|| regex::Regex::new(r"\bhaskellPackages\b").ok());
    let (Some(non_literal), Some(literal), Some(hp)) = (non_literal, literal, hp) else {
        return PackageSetRef::NotNamed;
    };
    if non_literal.is_match(text) {
        return PackageSetRef::NotLiteral;
    }
    let names: BTreeSet<String> = literal
        .captures_iter(text)
        .filter_map(|c| c.get(1).or_else(|| c.get(2)).map(|m| m.as_str().to_string()))
        .collect();
    match names.len() {
        0 if hp.is_match(text) => PackageSetRef::HaskellPackages,
        0 => PackageSetRef::NotNamed,
        1 => names.into_iter().next().map(PackageSetRef::Named).unwrap_or(PackageSetRef::NotNamed),
        _ => PackageSetRef::Several(names.into_iter().collect()),
    }
}

/// Spec 1678 — why the evaluation established nothing when it did not run.
fn eval_not_reached(opts: &ResolveOptions) -> project_compiler::NoCompilerReason {
    use project_compiler::NoCompilerReason as R;
    match (&opts.nix_eval, opts.offline) {
        (None, _) => R::NotRequested,
        (Some(_), true) => R::Offline,
        // Requested and online: the tier degraded, or the pass stopped
        // before reaching it. C181 / C174 carry the tier's own detail.
        (Some(_), false) => R::EvaluationFailed,
    }
}

/// Spec 1678 (FR-005, FR-006) — the compiler a successful evaluation
/// established, or why it did not.
fn compiler_outcome_from(
    set_ref: &PackageSetRef,
    outcome: &super::eval::result::EvaluationOutcome,
) -> project_compiler::CompilerOutcome {
    use super::eval::result::SetCompiler;
    use project_compiler::{CompilerSource, NoCompiler, NoCompilerReason as R, ProjectCompiler};
    let no = |reason| Err(NoCompiler { reason, sets: set_ref.sets() });
    match set_ref {
        PackageSetRef::NotNamed => return no(R::PackageSetNotNamed),
        PackageSetRef::NotLiteral => return no(R::PackageSetNotLiteral),
        PackageSetRef::Several(_) => return no(R::SeveralPackageSets),
        PackageSetRef::HaskellPackages | PackageSetRef::Named(_) => {}
    }
    match &outcome.compiler {
        Some(SetCompiler::Version(v)) => match closure_compilers::GhcRelease::from_version(v) {
            Some(release) => Ok(ProjectCompiler {
                release,
                source: CompilerSource::NixEval,
                system: outcome.system.as_str().to_string(),
                evidence: None,
                sets: set_ref.sets(),
            }),
            None => no(R::ReleaseUnparseable),
        },
        // FR-006: a set the pinned nixpkgs does not define is the
        // repository's own. Its release is not inferred from its name.
        Some(SetCompiler::Absent) => no(R::NonStockPackageSet),
        Some(SetCompiler::Failed) | None => no(R::EvaluationFailed),
    }
}

/// Which compiler package sets the project might build against.
///
/// Scans the flake textually for `haskell.packages.ghc<NN>`. `flake.nix` is a
/// program rather than data, and evaluating it would need a host `nix`
/// (Principle I), so an explicit attribute path is the available signal.
/// Finding none falls back to every known series — conservative, and the
/// union rule makes that safe (FR-014a).
fn candidate_series(scan_root: &Path) -> Vec<String> {
    let Ok(text) = std::fs::read_to_string(scan_root.join("flake.nix")) else {
        return KNOWN_GHC_SERIES.iter().map(|s| s.to_string()).collect();
    };
    let mut found: BTreeSet<String> = BTreeSet::new();
    for series in KNOWN_GHC_SERIES {
        // `9.6.x` in a config filename is `ghc96` in an attribute path.
        let attr: String = format!("ghc{}", series.trim_end_matches(".x").replace('.', ""));
        if text.contains(&attr) {
            found.insert((*series).to_string());
        }
    }
    if found.is_empty() {
        KNOWN_GHC_SERIES.iter().map(|s| s.to_string()).collect()
    } else {
        found.into_iter().collect()
    }
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod enrich_tests {
    use super::*;
    use waybill_catalog::env_guard::EnvGuard;

    /// C6 / FR-004 / FR-004a — the exempt class comes from the series the
    /// flake names, with the union across candidates only as the fallback.
    ///
    /// **Asserted, not built**: `candidate_series` already behaves this way
    /// (milestone 1276 research R2), and that is a claim about code which can
    /// change. The figures make the distinction checkable rather than
    /// rhetorical: at revision `a799d3e3` the union across eight series holds
    /// 50 nulled names while `9.10.x` alone holds 41, so an implementation
    /// that silently unioned would exempt up to **15** packages a given
    /// compiler does not ship — over-exemption, which is the defect milestone
    /// 1276 fixes pointing the other way.
    /// Spec 1678 (research R3): the textual package-set reference.
    #[test]
    fn s1678_package_set_ref_cases() {
        use PackageSetRef as R;
        assert_eq!(package_set_ref_of("x = pkgs.haskellPackages.callCabal2nix"), R::HaskellPackages);
        assert_eq!(
            package_set_ref_of("a = pkgs.haskellPackages; b = pkgs.haskell.packages.ghc96.override { };"),
            R::Named("ghc96".into()),
            "a literal set outranks a haskellPackages mention"
        );
        assert_eq!(
            package_set_ref_of("a = haskell.packages.ghc96; b = haskell.packages.ghc98;"),
            R::Several(vec!["ghc96".into(), "ghc98".into()])
        );
        assert_eq!(package_set_ref_of("a = pkgs.haskell.packages.${compiler};"), R::NotLiteral);
        assert_eq!(package_set_ref_of(r#"a = pkgs.haskell.packages."${c}";"#), R::NotLiteral);
        assert_eq!(package_set_ref_of("{ outputs = _: { }; }"), R::NotNamed);
        assert_eq!(
            package_set_ref_of("a = pkgs.haskell.packages.ghc9122-patched;"),
            R::Named("ghc9122-patched".into()),
            "a fork's name is one literal name, never its ghc912 prefix"
        );
        assert_eq!(package_set_ref_of(r#"a = pkgs.haskell.packages."ghc9.6";"#), R::Named("ghc9.6".into()));
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(package_set_ref(dir.path()), R::NotNamed, "no flake.nix");
    }

    #[test]
    fn m1276_candidate_series_narrows_to_what_the_flake_names() {
        let dir = tempfile::tempdir().unwrap();
        // A flake naming one series, in the attribute spelling nixpkgs uses.
        std::fs::write(
            dir.path().join("flake.nix"),
            "{ outputs = { self, nixpkgs }: {\n  packages.default =\n    nixpkgs.haskell.packages.ghc910.waybill-fixture-app;\n}; }\n",
        )
        .unwrap();
        let named = candidate_series(dir.path());
        assert_eq!(
            named,
            vec!["9.10.x".to_string()],
            "the named series was not the only candidate; got {named:?}"
        );

        // No flake.nix at all: every known series, which is the conservative
        // fallback and the only case where a union is formed.
        let empty = tempfile::tempdir().unwrap();
        let fallback = candidate_series(empty.path());
        assert_eq!(
            fallback.len(),
            KNOWN_GHC_SERIES.len(),
            "the fallback is not the full candidate list"
        );
        assert!(
            fallback.len() > named.len(),
            "the fallback must be strictly wider than a named series, or the \
             narrowing this test exists to assert is not happening"
        );
    }

    const LOCK: &str = r#"{
      "nodes": {
        "nixpkgs": {
          "locked": { "type": "github", "owner": "NixOS", "repo": "nixpkgs",
                      "rev": "a799d3e3886da994fa307f817a6bc705ae538eeb" },
          "original": { "type": "github", "owner": "NixOS", "repo": "nixpkgs",
                        "ref": "nixos-unstable" }
        },
        "root": { "inputs": { "nixpkgs": "nixpkgs" } }
      },
      "root": "root", "version": 7
    }"#;

    /// Hermetic stand-in for the network. Records every path requested so a
    /// test can assert that nothing was retrieved at all (SC-009).
    struct StubSource {
        packages: String,
        config: String,
        requests: std::cell::RefCell<Vec<String>>,
        fail: Option<FetchError>,
    }

    impl StubSource {
        fn new(packages: &str, config: &str) -> Self {
            Self {
                packages: packages.to_string(),
                config: config.to_string(),
                requests: std::cell::RefCell::new(Vec::new()),
                fail: None,
            }
        }
        fn failing(e: FetchError) -> Self {
            Self {
                packages: String::new(),
                config: String::new(),
                requests: std::cell::RefCell::new(Vec::new()),
                fail: Some(e),
            }
        }
        fn request_count(&self) -> usize {
            self.requests.borrow().len()
        }
    }

    impl fetch::RevisionSource for StubSource {
        fn fetch(&self, _l: &Location, _rev: &str, path: &str) -> Result<String, FetchError> {
            self.requests.borrow_mut().push(path.to_string());
            if let Some(e) = &self.fail {
                return Err(e.clone());
            }
            if path.ends_with("hackage-packages.nix") {
                Ok(self.packages.clone())
            } else {
                Ok(self.config.clone())
            }
        }
    }

    /// Spec 1678 (FR-004): a release established without the closure makes
    /// the boot library `source`; a closure release leaves the reader's tier
    /// for spec 1650's `retier`.
    #[test]
    fn s1678_off_closure_compiler_version_is_source() {
        let g = closure_compilers::GhcRelease::from_version("9.10.3").unwrap();
        let mut renames = Vec::new();
        let mut off = comp("base");
        off.sbom_tier = Some(waybill_common::types::vocab::SbomTier::Design);
        off.extra_annotations.insert("waybill:unresolved-reason".into(), "x".into());
        off.extra_annotations.insert(ANN_UNRESOLVED_REASON.into(), "compiler-supplied".into());
        apply_compiler_version(&mut off, &g, "4.20.2.0", false, &mut renames);
        assert_eq!(off.version, "4.20.2.0");
        assert_eq!(off.sbom_tier, Some(waybill_common::types::vocab::SbomTier::Source));
        assert_eq!(off.extra_annotations.get(ANN_BOOT_LIBRARY_COMPILER), Some(&serde_json::json!("ghc-9.10.3")));
        assert!(!off.extra_annotations.contains_key("waybill:unresolved-reason"));
        assert!(!off.extra_annotations.contains_key(ANN_UNRESOLVED_REASON));

        let mut on = comp("base");
        on.sbom_tier = Some(waybill_common::types::vocab::SbomTier::Design);
        apply_compiler_version(&mut on, &g, "4.20.2.0", true, &mut renames);
        assert_eq!(on.sbom_tier, Some(waybill_common::types::vocab::SbomTier::Design), "the closure path keeps the reader's tier");
    }

    /// A design-tier Haskell dependency: named, versionless, no hash.
    pub(super) fn comp(name: &str) -> ResolvedComponent {
        use waybill_common::resolution::{ResolutionEvidence, ResolutionTechnique};
        let purl =
            waybill_common::types::purl::Purl::new(&format!("pkg:hackage/{name}")).unwrap();
        ResolvedComponent {
            build_inclusion: None,
            artifact_presence: None,
            scope_evidence: None,
            name: name.to_string(),
            version: String::new(),
            purl,
            evidence: ResolutionEvidence {
                technique: ResolutionTechnique::UrlPattern,
                confidence: 0.95,
                source_connection_ids: vec![],
                source_file_paths: vec![],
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
            source_type: None,
            sbom_tier: Some(waybill_common::types::vocab::SbomTier::Design),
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
            extra_annotations: Default::default(),
            binary_role: None,
        }
    }

    /// A non-Haskell component, for the "nothing to enrich" gate.
    fn other_comp() -> ResolvedComponent {
        let mut c = comp("x");
        c.purl = waybill_common::types::purl::Purl::new("pkg:cargo/serde@1.0.0").unwrap();
        c.version = "1.0.0".to_string();
        c
    }

    fn fixture_root(lock: Option<&str>, flake: Option<&str>) -> tempfile::TempDir {
        let d = tempfile::tempdir().unwrap();
        if let Some(l) = lock {
            std::fs::write(d.path().join("flake.lock"), l).unwrap();
        }
        if let Some(f) = flake {
            std::fs::write(d.path().join("flake.nix"), f).unwrap();
        }
        d
    }

    const PACKAGES: &str = r#"
  waybill-fixture-liba = callPackage ({ mkDerivation }: mkDerivation {
      pname = "waybill-fixture-liba";
      version = "1.2.3";
      sha256 = "1zym9yia0is8wxfd6d1ldwvvghwxg4ww3y4lrxnyb2nk60ig29ly";
  }) { };

  waybill-fixture-boot = callPackage ({ mkDerivation }: mkDerivation {
      pname = "waybill-fixture-boot";
      version = "9.9.9";
      sha256 = "091h1ifc1srv803rrkzc8mgvhpsnw6cn6r0mqqs44ss1shjaan6r";
  }) { };
"#;
    const CONFIG: &str = r#"self: super: { waybill-fixture-boot = null; }"#;

    fn opts() -> ResolveOptions {
        ResolveOptions {
            offline: false,
            disabled: false,
            closure_disabled: false,
            // These tests exercise the file-parsing ladder; the eval tier is
            // off, which is also the default and the byte-identical path.
            nix_eval: None,
            compilers: None,
            overlay_pins: None,
        }
    }

    fn isolated_cache() -> tempfile::TempDir {
        let t = tempfile::tempdir().unwrap();
        std::env::set_var(cache::CACHE_ENV, t.path());
        t
    }

    /// US1: a declared dependency the revision carries gains an exact version
    /// and a native SHA-256, and leaves design tier.
    #[test]
    fn m926_resolves_a_declared_dependency_with_a_native_hash() {
        let _g = EnvGuard::acquire();
        let _c = isolated_cache();
        let root = fixture_root(Some(LOCK), Some("haskell.packages.ghc96"));
        let src = StubSource::new(PACKAGES, CONFIG);
        let mut comps = vec![comp("waybill-fixture-liba")];

        let s = enrich(root.path(), &mut comps, opts(), &src).unwrap();

        assert_eq!(s.resolved, 1);
        assert_eq!(comps[0].version, "1.2.3");
        assert_eq!(comps[0].sbom_tier, Some(waybill_common::types::vocab::SbomTier::Source));
        assert_eq!(comps[0].hashes.len(), 1);
        assert_eq!(
            comps[0].hashes[0].value.as_str(),
            "9e26f12230d38ae56dcf94f8c139799dc3b7376f3434d35ce74847a0a24fd5ff"
        );
        assert!(comps[0].extra_annotations.contains_key(ANN_RESOLVED_VIA));
        std::env::remove_var(cache::CACHE_ENV);
    }

    /// US2 + FR-014c: a boot library is present in the package set WITH a
    /// version, and must still not resolve.
    #[test]
    fn m926_a_boot_library_never_takes_the_package_sets_version() {
        let _g = EnvGuard::acquire();
        let _c = isolated_cache();
        let root = fixture_root(Some(LOCK), Some("haskell.packages.ghc96"));
        let src = StubSource::new(PACKAGES, CONFIG);
        let mut comps = vec![comp("waybill-fixture-boot")];

        let s = enrich(root.path(), &mut comps, opts(), &src).unwrap();

        assert_eq!(s.resolved, 0);
        assert!(comps[0].version.is_empty(), "no version may be invented");
        assert!(comps[0].hashes.is_empty(), "no hash either");
        assert_ne!(comps[0].sbom_tier, Some(waybill_common::types::vocab::SbomTier::Source));
        assert_eq!(
            comps[0].extra_annotations.get(ANN_UNRESOLVED_REASON),
            Some(&serde_json::Value::String("compiler-supplied".into()))
        );
        std::env::remove_var(cache::CACHE_ENV);
    }

    /// SC-009: a repository with no Haskell dependencies retrieves nothing.
    #[test]
    fn m926_no_haskell_dependencies_means_no_retrieval() {
        let _g = EnvGuard::acquire();
        let _c = isolated_cache();
        let root = fixture_root(Some(LOCK), None);
        let src = StubSource::new(PACKAGES, CONFIG);
        let mut comps = vec![other_comp()];

        assert!(enrich(root.path(), &mut comps, opts(), &src).is_none());
        assert_eq!(src.request_count(), 0);
        std::env::remove_var(cache::CACHE_ENV);
    }

    /// FR-012 / SC-007: no flake.lock means no change at all.
    #[test]
    fn m926_no_flake_lock_means_no_change() {
        let _g = EnvGuard::acquire();
        let _c = isolated_cache();
        let root = fixture_root(None, None);
        let src = StubSource::new(PACKAGES, CONFIG);
        let mut comps = vec![comp("waybill-fixture-liba")];

        assert!(enrich(root.path(), &mut comps, opts(), &src).is_none());
        assert_eq!(src.request_count(), 0);
        assert!(comps[0].version.is_empty());
        assert!(comps[0].extra_annotations.is_empty());
        std::env::remove_var(cache::CACHE_ENV);
    }

    /// FR-009: offline degrades without retrieving.
    #[test]
    fn m926_offline_degrades_without_retrieving() {
        let _g = EnvGuard::acquire();
        let _c = isolated_cache();
        let root = fixture_root(Some(LOCK), None);
        let src = StubSource::new(PACKAGES, CONFIG);
        let mut comps = vec![comp("waybill-fixture-liba")];

        let s = enrich(root.path(), &mut comps, ResolveOptions { offline: true, ..opts() }, &src).unwrap();

        assert_eq!(src.request_count(), 0);
        assert_eq!(s.degraded_reason.as_deref(), Some("offline"));
        assert!(comps[0].version.is_empty());
        std::env::remove_var(cache::CACHE_ENV);
    }

    /// FR-015a: the opt-out disables this feature and nothing else.
    #[test]
    fn m926_the_opt_out_flag_disables_the_pass() {
        let _g = EnvGuard::acquire();
        let _c = isolated_cache();
        let root = fixture_root(Some(LOCK), None);
        let src = StubSource::new(PACKAGES, CONFIG);
        let mut comps = vec![comp("waybill-fixture-liba")];

        assert!(enrich(root.path(), &mut comps, ResolveOptions { disabled: true, ..opts() }, &src).is_none());
        assert_eq!(src.request_count(), 0);
        std::env::remove_var(cache::CACHE_ENV);
    }

    /// #1418 — `--nix-eval` was requested and the package set could not be
    /// retrieved, so the enrichment stopped before the tier. The tier still
    /// records why it contributed nothing; before, it recorded nothing, which
    /// read the same as `--nix-eval` not having been passed.
    #[test]
    fn m1418_an_unreachable_package_set_records_why_the_eval_tier_did_not_run() {
        let _g = EnvGuard::acquire();
        let _c = isolated_cache();
        let root = fixture_root(Some(LOCK), None);
        let src = StubSource::failing(FetchError::Unauthorized);
        let mut comps = vec![comp("waybill-fixture-liba")];
        let eval = super::super::eval::TierConfig::from_flags(
            None,
            None,
            super::super::eval::preflight::IfdPolicy::Refuse,
        );

        let s = enrich(root.path(), &mut comps, ResolveOptions { nix_eval: Some(eval), ..opts() }, &src)
            .unwrap();

        // CONTROL: the package set really was unreachable.
        assert_eq!(s.degraded_reason.as_deref(), Some("source-unreachable"));
        let n = s.nix_eval.expect("a requested eval tier must leave a record");
        assert_eq!(n.degraded_reason.as_deref(), Some("package-set-unavailable"));
        assert_eq!((n.evaluated, n.superseded), (0, 0));
        std::env::remove_var(cache::CACHE_ENV);
    }

    /// #1418 — under `--offline` the same early stop records the tier's
    /// offline refusal, which is what it records when the package set loads.
    #[test]
    fn m1418_offline_with_no_package_set_records_offline_requested() {
        let _g = EnvGuard::acquire();
        let _c = isolated_cache();
        let root = fixture_root(Some(LOCK), None);
        let src = StubSource::new(PACKAGES, CONFIG);
        let mut comps = vec![comp("waybill-fixture-liba")];
        let eval = super::super::eval::TierConfig::from_flags(
            None,
            None,
            super::super::eval::preflight::IfdPolicy::Refuse,
        );

        let s = enrich(
            root.path(),
            &mut comps,
            ResolveOptions { offline: true, nix_eval: Some(eval), ..opts() },
            &src,
        )
        .unwrap();

        assert_eq!(s.degraded_reason.as_deref(), Some("offline"), "CONTROL");
        assert_eq!(
            s.nix_eval.and_then(|n| n.degraded_reason).as_deref(),
            Some("offline-requested")
        );
        std::env::remove_var(cache::CACHE_ENV);
    }

    /// Spec 1678 — when the package set is unavailable, the pass stops before
    /// evaluating. The project compiler then says so, in step with the
    /// tier's own C181 value, rather than claiming an evaluation failed. The
    /// same stop offline, or without `--nix-eval`, gives those reasons.
    #[test]
    fn s1678_unavailable_package_set_reason() {
        use project_compiler::NoCompilerReason as R;
        let _g = EnvGuard::acquire();
        let _c = isolated_cache();
        let root = fixture_root(Some(LOCK), None);
        let src = StubSource::failing(FetchError::Unauthorized);
        let eval = || super::super::eval::TierConfig::from_flags(None, None, super::super::eval::preflight::IfdPolicy::Refuse);
        let reason = |o: ResolveOptions| {
            let mut comps = vec![comp("waybill-fixture-liba")];
            let s = enrich(root.path(), &mut comps, o, &src).unwrap();
            s.project_compiler.unwrap().unwrap_err().reason
        };
        assert_eq!(reason(ResolveOptions { nix_eval: Some(eval()), ..opts() }), R::PackageSetUnavailable);
        assert_eq!(reason(ResolveOptions { nix_eval: Some(eval()), offline: true, ..opts() }), R::Offline);
        assert_eq!(reason(opts()), R::NotRequested);
        std::env::remove_var(cache::CACHE_ENV);
    }

    /// Without `--nix-eval` the early stop records no tier, as before.
    #[test]
    fn m1418_no_eval_tier_requested_records_none() {
        let _g = EnvGuard::acquire();
        let _c = isolated_cache();
        let root = fixture_root(Some(LOCK), None);
        let src = StubSource::failing(FetchError::Unauthorized);
        let mut comps = vec![comp("waybill-fixture-liba")];

        let s = enrich(root.path(), &mut comps, opts(), &src).unwrap();

        assert_eq!(s.degraded_reason.as_deref(), Some("source-unreachable"));
        assert!(s.nix_eval.is_none());
        std::env::remove_var(cache::CACHE_ENV);
    }

    /// FR-017 / C7: an unreachable source degrades every dependency with a
    /// reason, and invents nothing.
    #[test]
    fn m926_an_unreachable_source_degrades_with_a_reason() {
        let _g = EnvGuard::acquire();
        let _c = isolated_cache();
        let root = fixture_root(Some(LOCK), None);
        let src = StubSource::failing(FetchError::Unauthorized);
        let mut comps = vec![comp("waybill-fixture-liba")];

        let s = enrich(root.path(), &mut comps, opts(), &src).unwrap();

        assert_eq!(s.degraded_reason.as_deref(), Some("source-unreachable"));
        assert!(comps[0].version.is_empty());
        assert_eq!(
            comps[0].extra_annotations.get(ANN_UNRESOLVED_REASON),
            Some(&serde_json::Value::String("source-unreachable".into()))
        );
        std::env::remove_var(cache::CACHE_ENV);
    }

    /// FR-010 / SC-005: a revision already retrieved is not retrieved again.
    #[test]
    fn m926_a_cached_revision_is_not_retrieved_again() {
        let _g = EnvGuard::acquire();
        let _c = isolated_cache();
        let root = fixture_root(Some(LOCK), Some("haskell.packages.ghc96"));
        let mut comps = vec![comp("waybill-fixture-liba")];

        let first = StubSource::new(PACKAGES, CONFIG);
        enrich(root.path(), &mut comps, opts(), &first).unwrap();
        assert!(first.request_count() > 0, "the first scan must retrieve");

        let mut comps2 = vec![comp("waybill-fixture-liba")];
        let second = StubSource::new(PACKAGES, CONFIG);
        enrich(root.path(), &mut comps2, opts(), &second).unwrap();

        assert_eq!(second.request_count(), 0, "the second scan must not retrieve");
        assert_eq!(comps2[0].version, "1.2.3", "and must still resolve");
        std::env::remove_var(cache::CACHE_ENV);
    }

    /// FR-013 / C6: a locally-established version wins and is not overwritten.
    #[test]
    fn m926_a_local_version_wins_over_nixpkgs() {
        let _g = EnvGuard::acquire();
        let _c = isolated_cache();
        let root = fixture_root(Some(LOCK), Some("haskell.packages.ghc96"));
        let src = StubSource::new(PACKAGES, CONFIG);
        let mut c = comp("waybill-fixture-liba");
        c.version = "0.0.1-from-freeze".to_string();
        // A second, versionless dependency keeps the gate open so the
        // comparison path actually runs.
        let mut comps = vec![c, comp("waybill-fixture-absent")];

        enrich(root.path(), &mut comps, opts(), &src).unwrap();

        assert_eq!(comps[0].version, "0.0.1-from-freeze", "local value must survive");
        assert!(comps[0].hashes.is_empty(), "and must not gain a nixpkgs hash");
        std::env::remove_var(cache::CACHE_ENV);
    }

    /// FR-013: when the two sources disagree, the difference is recorded
    /// rather than silently resolved. Without this a consumer cannot tell
    /// that the Nix build and the cabal build would use different versions.
    #[test]
    fn m926_a_disagreement_with_nixpkgs_is_recorded() {
        let _g = EnvGuard::acquire();
        let _c = isolated_cache();
        let root = fixture_root(Some(LOCK), Some("haskell.packages.ghc96"));
        let src = StubSource::new(PACKAGES, CONFIG);
        let mut c = comp("waybill-fixture-liba");
        c.version = "0.0.1-from-freeze".to_string();
        let mut comps = vec![c, comp("waybill-fixture-absent")];

        let s = enrich(root.path(), &mut comps, opts(), &src).unwrap();

        assert_eq!(s.disagreements, 1);
        let rec = comps[0]
            .extra_annotations
            .get(ANN_VERSION_DISAGREEMENT)
            .expect("the disagreement must be recorded");
        assert_eq!(rec.get("emitted").and_then(|v| v.as_str()), Some("0.0.1-from-freeze"));
        assert_eq!(rec.get("nixpkgs").and_then(|v| v.as_str()), Some("1.2.3"));
        std::env::remove_var(cache::CACHE_ENV);
    }

    fn pinned_by(source_type: &str, files: &[&str]) -> ResolvedComponent {
        let mut c = comp("waybill-fixture-liba");
        c.version = "0.0.1".to_string();
        c.source_type = Some(source_type.to_string());
        c.evidence.source_file_paths = files.iter().map(|f| f.to_string()).collect();
        c
    }

    fn note_for(c: ResolvedComponent) -> (EnrichmentSummary, Option<serde_json::Value>) {
        let _g = EnvGuard::acquire();
        let _c = isolated_cache();
        let root = fixture_root(Some(LOCK), Some("haskell.packages.ghc96"));
        let src = StubSource::new(PACKAGES, CONFIG);
        let mut comps = vec![c, comp("waybill-fixture-absent")];
        let s = enrich(root.path(), &mut comps, opts(), &src).unwrap();
        std::env::remove_var(cache::CACHE_ENV);
        (s, comps[0].extra_annotations.get(ANN_VERSION_DISAGREEMENT).cloned())
    }

    /// Spec 1666 US1: a Stack-lock pin's note names the Stack lock file.
    #[test]
    fn s1666_stack_lock_note_names_the_lock() {
        let (s, rec) = note_for(pinned_by("hackage-stack-lock", &["stack.yaml.lock"]));
        assert_eq!(s.disagreements, 1);
        let note = rec.unwrap()["note"].as_str().unwrap().to_string();
        assert_eq!(
            note,
            "the emitted version came from the Stack lock file stack.yaml.lock and takes precedence"
        );
    }

    /// Spec 1666 US1: a freeze pin's note names the freeze file.
    #[test]
    fn s1666_freeze_note_names_the_freeze_file() {
        let (_, rec) = note_for(pinned_by("hackage-freeze", &["cabal.project.freeze"]));
        let note = rec.unwrap()["note"].as_str().unwrap().to_string();
        assert_eq!(
            note,
            "the emitted version came from the freeze file cabal.project.freeze and takes precedence"
        );
    }

    /// Spec 1666: a pin from two lock files (spec 1665) names both, sorted.
    #[test]
    fn s1666_two_lock_files_are_named_sorted() {
        let (_, rec) =
            note_for(pinned_by("hackage-stack-lock", &["sub/stack.yaml.lock", "stack.yaml.lock"]));
        let note = rec.unwrap()["note"].as_str().unwrap().to_string();
        assert!(
            note.contains("stack.yaml.lock, sub/stack.yaml.lock"),
            "both files, sorted: {note}"
        );
    }

    /// Spec 1666 US2: a main module ahead of its nixpkgs release is no
    /// disagreement.
    #[test]
    fn s1666_main_module_carries_no_disagreement() {
        let (s, rec) = note_for(pinned_by("hackage-main-module", &["waybill-fixture-liba.cabal"]));
        assert_eq!(s.disagreements, 0);
        assert!(rec.is_none());
    }

    /// Agreement is not a disagreement: no annotation when the two match.
    #[test]
    fn m926_agreement_records_nothing() {
        let _g = EnvGuard::acquire();
        let _c = isolated_cache();
        let root = fixture_root(Some(LOCK), Some("haskell.packages.ghc96"));
        let src = StubSource::new(PACKAGES, CONFIG);
        let mut c = comp("waybill-fixture-liba");
        c.version = "1.2.3".to_string(); // same as the package set
        let mut comps = vec![c, comp("waybill-fixture-absent")];

        let s = enrich(root.path(), &mut comps, opts(), &src).unwrap();

        assert_eq!(s.disagreements, 0);
        assert!(!comps[0].extra_annotations.contains_key(ANN_VERSION_DISAGREEMENT));
        std::env::remove_var(cache::CACHE_ENV);
    }

    /// A boot library carrying a local version is not a disagreement: nixpkgs
    /// has no version for it to disagree with.
    #[test]
    fn m926_a_boot_library_with_a_local_version_is_not_a_disagreement() {
        let _g = EnvGuard::acquire();
        let _c = isolated_cache();
        let root = fixture_root(Some(LOCK), Some("haskell.packages.ghc96"));
        let src = StubSource::new(PACKAGES, CONFIG);
        let mut c = comp("waybill-fixture-boot");
        c.version = "4.17.0.0".to_string();
        let mut comps = vec![c, comp("waybill-fixture-absent")];

        let s = enrich(root.path(), &mut comps, opts(), &src).unwrap();

        assert_eq!(s.disagreements, 0);
        assert!(!comps[0].extra_annotations.contains_key(ANN_VERSION_DISAGREEMENT));
        std::env::remove_var(cache::CACHE_ENV);
    }

    /// Spec 1666 (R5): after the twin merge removes a C172, C174's count
    /// equals the C172 annotations left in the document.
    #[test]
    fn s1666_c174_counts_the_c172_left_after_the_merge() {
        let _g = EnvGuard::acquire();
        let _c = isolated_cache();
        let root = fixture_root(Some(LOCK), Some("haskell.packages.ghc96"));
        let src = StubSource::new(PACKAGES, CONFIG);
        let mut comps = vec![ranged("waybill-fixture-liba", ">= 1.3")];
        let mut s = enrich(root.path(), &mut comps, opts(), &src).unwrap();
        std::env::remove_var(cache::CACHE_ENV);
        assert_eq!(s.disagreements, 1, "the #1457 form is counted");

        comps[0].sbom_tier = Some(waybill_common::types::vocab::SbomTier::Design);
        let mut built = comp("waybill-fixture-liba");
        built.version = "1.2.3".to_string();
        built.purl =
            waybill_common::types::purl::Purl::new("pkg:hackage/waybill-fixture-liba@1.2.3").unwrap();
        built.sbom_tier = Some(waybill_common::types::vocab::SbomTier::Build);
        built.extra_annotations.insert(
            crate::nix::closure::emit::ANN_CLOSURE_ROLE.to_string(),
            serde_json::json!("artifact-input"),
        );
        comps.push(built);
        let raw = crate::nix::closure::derivation::RawClosure::parse(
            r#"{"derivations":{}}"#,
        )
        .unwrap();
        let twins = super::twin_merge::merge(&mut comps, &mut Vec::new(), &raw);
        twins.adjust_disagreements(&mut s.disagreements);

        let left = comps
            .iter()
            .filter(|c| c.extra_annotations.contains_key(ANN_VERSION_DISAGREEMENT))
            .count();
        assert_eq!((twins.merged, left), (1, 0));
        assert_eq!(s.disagreements, left);
    }

    fn ranged(name: &str, range: &str) -> ResolvedComponent {
        let mut c = comp(name);
        c.requirement_ranges = vec![range.to_string()];
        c
    }

    /// #1457: the package set carries 1.2.3 and the project requires
    /// `>= 1.3`. The package set's version is not what was built (an overlay
    /// pinned another), so it must not be presented as fact.
    #[test]
    fn m1457_a_version_the_requirement_rules_out_is_withheld() {
        let _g = EnvGuard::acquire();
        let _c = isolated_cache();
        let root = fixture_root(Some(LOCK), Some("haskell.packages.ghc96"));
        let src = StubSource::new(PACKAGES, CONFIG);
        let mut comps = vec![ranged("waybill-fixture-liba", ">= 1.3")];

        let s = enrich(root.path(), &mut comps, opts(), &src).unwrap();

        assert!(comps[0].version.is_empty(), "1.2.3 violates >= 1.3");
        assert_eq!(comps[0].purl.as_str(), "pkg:hackage/waybill-fixture-liba");
        assert!(comps[0].hashes.is_empty(), "nor may its hash be attached");
        assert!(!comps[0].extra_annotations.contains_key(ANN_RESOLVED_VIA));
        assert_eq!(
            comps[0].extra_annotations.get(ANN_UNRESOLVED_REASON),
            Some(&serde_json::Value::String(
                "nixpkgs-version-violates-requirement".into()
            ))
        );
        let rec = comps[0]
            .extra_annotations
            .get(ANN_VERSION_DISAGREEMENT)
            .expect("the rejected version must be recorded");
        assert!(rec["emitted"].is_null(), "nothing was emitted: {rec}");
        assert_eq!(rec["nixpkgs"].as_str(), Some("1.2.3"));
        assert_eq!(rec["requirement-ranges"], serde_json::json!([">= 1.3"]));
        assert_eq!(s.resolved, 0);
        assert_eq!(s.disagreements, 1);
        assert_eq!(s.unresolved.get("nixpkgs-version-violates-requirement"), Some(&1));
        assert!(s.renames.is_empty(), "the identity did not change");
        std::env::remove_var(cache::CACHE_ENV);
    }

    /// Control: a range the package set's version satisfies changes nothing.
    #[test]
    fn m1457_a_version_the_requirement_admits_resolves_as_before() {
        let _g = EnvGuard::acquire();
        let _c = isolated_cache();
        let root = fixture_root(Some(LOCK), Some("haskell.packages.ghc96"));
        let src = StubSource::new(PACKAGES, CONFIG);
        let mut comps = vec![ranged("waybill-fixture-liba", ">= 1.2 && < 2")];

        let s = enrich(root.path(), &mut comps, opts(), &src).unwrap();

        assert_eq!(comps[0].version, "1.2.3");
        assert_eq!(s.resolved, 1);
        assert_eq!(s.disagreements, 0);
        assert!(!comps[0].extra_annotations.contains_key(ANN_UNRESOLVED_REASON));
        assert!(!comps[0].extra_annotations.contains_key(ANN_VERSION_DISAGREEMENT));
        std::env::remove_var(cache::CACHE_ENV);
    }
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod license_attach_tests {
    //! Milestone 1273 US3 (#1280) — `attach_declared_license`, tested
    //! directly.
    //!
    //! The precedence guard ("a license already present outranks this one")
    //! survived mutation M23, and investigation showed why: no component
    //! reaching `apply_resolved` can have a pre-existing license today.
    //! `build_main_module` is the only reader path that sets one, and the
    //! main module carries a version, so `is_enrichable` excludes it.
    //!
    //! That made the guard **untested defensive code**. Rather than delete a
    //! precedence invariant that a future caller would need — the m1010
    //! manifest-declared licenses are exactly such a caller — it is tested
    //! here against the helper, where the case is reachable without inventing
    //! a scan input that does not exist.

    use super::enrich_tests::comp;
    use super::*;
    use package_set::DeclaredLicense;
    use waybill_common::types::license::SpdxExpression;

    #[test]
    fn a_canonical_declaration_lands_in_the_native_field() {
        let mut c = comp("waybill-fixture-x");
        let lic = DeclaredLicense::Canonical(
            SpdxExpression::try_canonical("BSD-3-Clause").unwrap(),
        );
        attach_declared_license(&mut c, Some(&lic));
        assert_eq!(c.licenses.len(), 1);
        assert_eq!(c.licenses[0].as_str(), "BSD-3-Clause");
    }

    #[test]
    fn an_uncanonical_declaration_becomes_a_license_ref() {
        let mut c = comp("waybill-fixture-x");
        let lic = DeclaredLicense::Uncanonical("GPL".to_string());
        attach_declared_license(&mut c, Some(&lic));
        assert_eq!(c.licenses.len(), 1);
        // SPDX's own mechanism for a license off its list. The prefix IS the
        // record that the value is not a canonical identifier (FR-011).
        assert_eq!(c.licenses[0].as_str(), "LicenseRef-GPL");
    }

    /// The case mutation M23 removed. A license already on the component —
    /// a project-local declaration (milestone 1010), or an earlier
    /// enrichment — is closer to the artifact than a distro's package set,
    /// so it stands.
    #[test]
    fn an_existing_license_is_not_overwritten() {
        let mut c = comp("waybill-fixture-x");
        c.licenses
            .push(SpdxExpression::try_canonical("MIT").unwrap());
        let lic = DeclaredLicense::Canonical(
            SpdxExpression::try_canonical("BSD-3-Clause").unwrap(),
        );
        attach_declared_license(&mut c, Some(&lic));
        assert_eq!(
            c.licenses.iter().map(|l| l.as_str()).collect::<Vec<_>>(),
            vec!["MIT"],
            "the package set must not displace a closer declaration"
        );
    }

    /// FR-012 — nothing is invented when the revision declares nothing.
    #[test]
    fn no_declaration_attaches_nothing() {
        let mut c = comp("waybill-fixture-x");
        attach_declared_license(&mut c, None);
        assert!(c.licenses.is_empty());
    }

    /// A declaration that sanitizes to nothing attaches nothing rather than
    /// an empty `LicenseRef-`.
    #[test]
    fn an_unsanitizable_declaration_attaches_nothing() {
        let mut c = comp("waybill-fixture-x");
        let lic = DeclaredLicense::Uncanonical("!@#$".to_string());
        attach_declared_license(&mut c, Some(&lic));
        assert!(c.licenses.is_empty());
    }
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod closure_reconcile_tests {
    //! Issue #955 + #1281 — a mark is withdrawn only where a closure seeded
    //! WITHOUT the marked set still reaches the component.
    //!
    //! These were written against the pre-#1281 signature, which took the
    //! closure's edge list. They now take the reachability map of the
    //! re-seeded walk, which is the input that can actually answer the
    //! question: the edge list could not, because a marked component is a
    //! seed of the walk that produced it and therefore appears in its own
    //! out-edges.

    use super::enrich_tests::comp;
    use super::*;
    use std::collections::{BTreeMap, BTreeSet};
    use waybill_common::resolution::LifecycleScope;

    fn marked(name: &str) -> ResolvedComponent {
        let mut c = comp(name);
        c.lifecycle_scope = Some(LifecycleScope::Optional);
        c.extra_annotations.insert(
            "waybill:optional-derivation".to_string(),
            serde_json::Value::String("cabal-flag-disabled-stanza".to_string()),
        );
        c
    }

    /// `name` reached by `parents` in the walk seeded without the marks.
    fn reached(pairs: &[(&str, &[&str])]) -> BTreeMap<String, BTreeSet<String>> {
        pairs
            .iter()
            .map(|(n, ps)| {
                (
                    (*n).to_string(),
                    ps.iter().map(|p| (*p).to_string()).collect(),
                )
            })
            .collect()
    }

    #[test]
    fn a_mark_the_unmarked_closure_reaches_is_withdrawn() {
        let mut comps = vec![marked("butcher"), marked("monad-loops")];
        // The walk seeded WITHOUT the marks still reaches `butcher`, through
        // `slack-web` — so it really is built and the mark goes.
        let r = reached(&[("butcher", &["slack-web"])]);
        let record = reconcile_optional_with_closure(&r, &mut comps);

        assert_eq!(record.reviewed, 2);
        assert_eq!(record.withdrawn.len(), 1);
        assert_eq!(record.declined, 1);
        // FR-007 — the withdrawal names the non-seed parent.
        assert_eq!(record.withdrawn["butcher"], "slack-web");

        assert_eq!(comps[0].lifecycle_scope, Some(LifecycleScope::Runtime));
        assert!(!comps[0].extra_annotations.contains_key("waybill:optional-derivation"));

        // FR-009 — not reached, so BOTH the scope and its derivation stand.
        assert_eq!(comps[1].lifecycle_scope, Some(LifecycleScope::Optional));
        assert_eq!(
            comps[1].extra_annotations["waybill:optional-derivation"].as_str(),
            Some("cabal-flag-disabled-stanza"),
        );
    }

    /// #1281's defect, as a unit test. Before the fix the input was the edge
    /// list of a walk seeded FROM the marked set, so a marked component was
    /// present by construction. Here the re-seeded walk reaches neither, and
    /// both marks must stand — the case the old implementation could not
    /// produce.
    #[test]
    fn marks_reached_only_by_the_marked_set_all_stand() {
        let mut comps = vec![marked("butcher"), marked("monad-loops")];
        let record = reconcile_optional_with_closure(&reached(&[]), &mut comps);
        assert_eq!(record.reviewed, 2);
        assert!(record.withdrawn.is_empty());
        assert_eq!(record.declined, 2);
        for c in &comps {
            assert_eq!(c.lifecycle_scope, Some(LifecycleScope::Optional));
        }
    }

    /// A component the re-seeded walk reaches as a SEED of its own has no
    /// parent. It is still built — the project declares it through a stanza
    /// that is not excluded — so the mark goes, with a justification saying
    /// so rather than an empty string.
    #[test]
    fn a_seed_of_the_unmarked_walk_is_withdrawn_with_a_reason() {
        let mut comps = vec![marked("butcher")];
        let record = reconcile_optional_with_closure(&reached(&[("butcher", &[])]), &mut comps);
        assert_eq!(record.withdrawn.len(), 1);
        assert_eq!(
            record.withdrawn["butcher"],
            "declared by a buildable stanza"
        );
        assert_eq!(comps[0].lifecycle_scope, Some(LifecycleScope::Runtime));
    }

    /// The pass touches ONLY components this reader marked. An optional
    /// classification from any other ecosystem mechanism — cargo's
    /// `optional = true`, npm's `optionalDependencies` — is not ours to
    /// withdraw, whatever the closure contains. (FR-015.)
    #[test]
    fn an_optional_from_another_mechanism_is_left_alone() {
        let mut c = comp("some-lib");
        c.lifecycle_scope = Some(LifecycleScope::Optional);
        c.extra_annotations.insert(
            "waybill:optional-derivation".to_string(),
            serde_json::Value::String("cargo-optional-true".to_string()),
        );
        let mut comps = vec![c];
        let record =
            reconcile_optional_with_closure(&reached(&[("some-lib", &["x"])]), &mut comps);
        assert_eq!(
            record.reviewed, 0,
            "only `cabal-flag-disabled-stanza` marks are ours to review"
        );
        assert!(record.withdrawn.is_empty());
        assert_eq!(comps[0].lifecycle_scope, Some(LifecycleScope::Optional));
    }

    /// FR-008 — "ran and withdrew nothing" is a record, not an absence. The
    /// absence is reserved for "did not run", which `enrich` represents by
    /// leaving `optional_reconciliation` as `None`.
    #[test]
    fn an_empty_reachability_map_still_produces_a_record() {
        let mut comps = vec![marked("butcher")];
        let record = reconcile_optional_with_closure(&reached(&[]), &mut comps);
        assert_eq!(record.reviewed, 1);
        assert!(record.withdrawn.is_empty());
        assert_eq!(comps[0].lifecycle_scope, Some(LifecycleScope::Optional));
        // And it renders for the document rather than being log-only.
        let v = record.to_document_value();
        assert_eq!(v["reviewed"], 1);
        assert_eq!(v["declined"], 1);
        assert_eq!(v["withdrawn"].as_array().map(Vec::len), Some(0));
    }
}

/// Milestone 1275 T005 — what a second parse of the package set costs.
///
/// Not a test of behaviour: a committed, re-runnable probe answering one
/// question the plan asserted rather than measured. `enrich` and the
/// closure-identity pass both need the parsed set, and `EnrichmentSummary`
/// cannot carry it between them (adding a `PackageSet` field breaks that
/// struct's `PartialEq`). The per-revision disk cache means the second
/// caller performs no second FETCH; it does perform a second PARSE, and
/// whether that is material decides whether a per-scan memo is worth its
/// own failure modes.
///
/// `#[ignore]` and env-gated: it reads a real 16 MB `hackage-packages.nix`,
/// which no ordinary test may do (Principle VII). Run it deliberately:
///
/// ```sh
/// WAYBILL_T005_PACKAGE_SET=~/.cache/waybill/nixpkgs/<rev>/hackage-packages.nix \
///   cargo test -p waybill --lib m1275_t005 -- --ignored --nocapture
/// ```
#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod t005_parse_cost_probe {
    use super::package_set;

    #[test]
    #[ignore = "reads a real package set; env-gated probe, not a behaviour test"]
    fn m1275_t005_second_parse_cost() {
        let Ok(path) = std::env::var("WAYBILL_T005_PACKAGE_SET") else {
            eprintln!("WAYBILL_T005_PACKAGE_SET unset; nothing measured");
            return;
        };
        let text = std::fs::read_to_string(&path).unwrap();
        let mut ms: Vec<u128> = Vec::new();
        // N=5. One run is not a measurement -- a single observation was read
        // as a property twice in one session on this project.
        for _ in 0..5 {
            let t = std::time::Instant::now();
            let set = package_set::parse(&text);
            let elapsed = t.elapsed().as_millis();
            // Consume the result so the parse cannot be optimised away.
            assert!(!set.is_empty(), "a package set that parsed to nothing");
            ms.push(elapsed);
        }
        ms.sort_unstable();
        eprintln!(
            "T005 parse of {} bytes, N=5: min={}ms median={}ms max={}ms (entries={})",
            text.len(),
            ms[0],
            ms[2],
            ms[4],
            package_set::parse(&text).len(),
        );
    }
}
