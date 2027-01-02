//! SPDX 2.3 Relationship struct + mapping from internal
//! `Relationship.kind` (milestone 010, T022 / T024).
//!
//! SPDX 2.3 models every edge in an SBOM's graph as an entry in
//! `relationships[]` (spec §11). Waybill's internal model carries:
//!
//!   * `Relationship { from: PURL, to: PURL, kind: RelationshipType }`
//!     — the dependency-graph edges the CDX serializer consumes.
//!   * `ResolvedComponent.parent_purl` — the containment edge for
//!     CycloneDX nested components (shade-jar children, image layers).
//!
//! Both surfaces have to be flattened into explicit SPDX relationships
//! here (FR-010, FR-011). The document-level `DESCRIBES` edge from
//! `SPDXRef-DOCUMENT` to the root package is also emitted from this
//! builder so callers get a complete edge list in one place.

use std::collections::BTreeMap;

use waybill_common::resolution::RelationshipType;

use super::ids::SpdxId;
use crate::generate::ScanArtifacts;

/// SPDX 2.3 relationship-type enum (spec §11.1).
///
/// Waybill emits a subset today; unused variants from the spec are
/// added as new ecosystems or US2 annotations demand them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
#[allow(dead_code)] // ContainedBy is the symmetric inverse of Contains, included for spec completeness against the SPDX 2.3 relationshipType enum.
pub enum SpdxRelationshipType {
    Describes,
    DependsOn,
    DevDependencyOf,
    BuildDependencyOf,
    TestDependencyOf,
    /// Milestone 178 — SPDX 2.3 §11.1 native semantic for npm peer
    /// deps: "SPDXRef-A depends on SPDXRef-B as a provided
    /// dependency" (source consumer provides the target dep).
    /// Emitted reversed-direction per m228 convention: internal
    /// `A DependsOn B` where B appears in A's `waybill:peer-edge-
    /// targets` annotation → SPDX `B PROVIDED_DEPENDENCY_OF A`
    /// under `Spdx2RelationshipCompat::Full`. Under `Basic` mode,
    /// peer edges fall through to the existing catch-all Basic arm
    /// (natural-direction `DEPENDS_ON`) per m228 escape hatch.
    ProvidedDependencyOf,
    /// Milestone 179 — SPDX 2.3 §11.1 native semantic for
    /// declared-optional dependencies. Emitted reversed-direction per
    /// m228 convention: internal `A OptionalDependsOn B` (A declares
    /// B as optional per its manifest) → SPDX `B OPTIONAL_DEPENDENCY_OF
    /// A` under `Spdx2RelationshipCompat::Full`. Under `Basic` mode,
    /// optional edges collapse to natural-direction `DEPENDS_ON` via
    /// the catch-all Basic arm (m228 escape hatch). Populated by
    /// ecosystem readers that detect first-class optional-dep
    /// manifest constructs: Cargo `optional = true`, npm
    /// `optionalDependencies`, pip extras, Maven `<optional>`, Gradle
    /// `compileOnly`, Erlang `optional_applications`. See
    /// specs/179-spdx23-transitive-devscope for full context.
    OptionalDependencyOf,
    /// Milestone 1277 — SPDX 2.3 §11.1 native semantic for a closure
    /// member that builds the artifact and is not in it: "Is to be used
    /// as a build tool of". Emitted `member BUILD_TOOL_OF root`, which is
    /// the direction the spec's own wording gives.
    ///
    /// **Not a dependency edge, and deliberately not treated as one.** It
    /// is absent from the corpus harness's
    /// `SPDX_INVERSE_DEPENDENCY_TYPES`, so invariant I4's root-edge parity
    /// does not see it — correctly, because a build tool is not something
    /// the artifact depends on, and counting it would make SPDX disagree
    /// with CycloneDX about the subject's direct dependency set when both
    /// are right.
    ///
    /// Gated on `Spdx2RelationshipCompat::Full`, following m178 and m179:
    /// `Basic` exists for consumers that want only the basic vocabulary,
    /// and in that mode the classification is carried by the target
    /// package's C203 annotation instead.
    BuildToolOf,
    Contains,
    ContainedBy,
    /// Milestone 072 / T012 — the `--bind-to-source` cross-tier edge:
    /// this build/deployment document descends from the source-tier
    /// one. Cross-document: the target SPDXID is namespaced as
    /// `DocumentRef-source-sbom:SPDXRef-DOCUMENT` (SPDX 2.3 §7.2).
    /// Emitted as `DESCENDANT_OF`; it was `BUILT_FROM`, which SPDX 2.3
    /// does not define, so every bound document failed the schema
    /// (#1147).
    DescendantOf,
    /// Spec 1960 (research R2): SPDX 2.3's relationship for one its list
    /// lacks, with a comment saying which. `provides` is written this way.
    Other,
}

/// The SPDX edge a synthesized root→component link should carry, given
/// the target's `lifecycle_scope` (#1000).
///
/// Returns `(source, target, kind)` already in emission order, because
/// the `*_DEPENDENCY_OF` verbs are reversed-direction per the m228
/// convention: internal `root DependsOn dep` with a dev-scoped dep
/// becomes SPDX `dep DEV_DEPENDENCY_OF root`.
///
/// Exists because the issue-#236 root fallback in `document.rs`
/// synthesizes its edges AFTER `apply_lifecycle_scope_to_edges` has
/// run, so it never saw the typed rewrite and hardcoded `DependsOn`.
/// CycloneDX's twin fallback keeps the distinction for free — CDX
/// carries scope on the component as native `scope: "excluded"`, while
/// SPDX can only express it on the relationship. Sharing this mapping
/// keeps the fallback and the main path from drifting again.
pub(super) fn synthesized_root_edge(
    compat: crate::generate::Spdx2RelationshipCompat,
    root: &SpdxId,
    target: &SpdxId,
    scope: Option<waybill_common::resolution::LifecycleScope>,
) -> (SpdxId, SpdxId, SpdxRelationshipType) {
    use waybill_common::resolution::LifecycleScope;
    // Basic mode collapses every scope to natural-direction
    // DEPENDS_ON per the m228 escape hatch; scope stays recoverable
    // from the target's `waybill:lifecycle-scope` annotation.
    if matches!(compat, crate::generate::Spdx2RelationshipCompat::Basic) {
        return (root.clone(), target.clone(), SpdxRelationshipType::DependsOn);
    }
    match scope {
        Some(LifecycleScope::Development) => (
            target.clone(),
            root.clone(),
            SpdxRelationshipType::DevDependencyOf,
        ),
        Some(LifecycleScope::Build) => (
            target.clone(),
            root.clone(),
            SpdxRelationshipType::BuildDependencyOf,
        ),
        Some(LifecycleScope::Test) => (
            target.clone(),
            root.clone(),
            SpdxRelationshipType::TestDependencyOf,
        ),
        Some(LifecycleScope::Optional) => (
            target.clone(),
            root.clone(),
            SpdxRelationshipType::OptionalDependencyOf,
        ),
        Some(LifecycleScope::Runtime) | None => {
            (root.clone(), target.clone(), SpdxRelationshipType::DependsOn)
        }
    }
}

impl SpdxRelationshipType {
    /// The SPDX 2.3 `relationshipType` string, matching the serde rename.
    ///
    /// Written as an exhaustive match rather than derived from the enum's
    /// declaration order: sorting on a discriminant would silently reorder
    /// every emitted document the next time a variant is inserted in the
    /// middle of the list, and a new variant added here is a compile error
    /// rather than a wrong sort key.
    fn as_spdx_str(self) -> &'static str {
        match self {
            Self::Describes => "DESCRIBES",
            Self::DependsOn => "DEPENDS_ON",
            Self::DevDependencyOf => "DEV_DEPENDENCY_OF",
            Self::BuildDependencyOf => "BUILD_DEPENDENCY_OF",
            Self::TestDependencyOf => "TEST_DEPENDENCY_OF",
            Self::ProvidedDependencyOf => "PROVIDED_DEPENDENCY_OF",
            Self::OptionalDependencyOf => "OPTIONAL_DEPENDENCY_OF",
            Self::BuildToolOf => "BUILD_TOOL_OF",
            Self::Contains => "CONTAINS",
            Self::ContainedBy => "CONTAINED_BY",
            Self::DescendantOf => "DESCENDANT_OF",
            Self::Other => "OTHER",
        }
    }

    /// A dependency verb written dependency→dependent (the m228 reversal),
    /// i.e. a typed counterpart of `DEPENDS_ON`.
    pub(super) fn is_reversed_dependency(self) -> bool {
        match self {
            Self::DevDependencyOf
            | Self::BuildDependencyOf
            | Self::TestDependencyOf
            | Self::ProvidedDependencyOf
            | Self::OptionalDependencyOf => true,
            Self::Describes
            | Self::DependsOn
            | Self::BuildToolOf
            | Self::Contains
            | Self::ContainedBy
            | Self::DescendantOf
            | Self::Other => false,
        }
    }
}

/// Spec 1960: the comment that makes an SPDX `OTHER` / `other`
/// relationship a `provides`.
pub const PROVIDES_COMMENT: &str = "provides";

/// One SPDX 2.3 relationship edge.
#[derive(Debug, Clone, serde::Serialize)]
pub struct SpdxRelationship {
    #[serde(rename = "spdxElementId")]
    pub source: SpdxId,
    #[serde(rename = "relatedSpdxElement")]
    pub target: SpdxId,
    #[serde(rename = "relationshipType")]
    pub kind: SpdxRelationshipType,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub comment: Option<String>,
}

/// Build the `relationships[]` array for an SPDX 2.3 document (T024).
///
/// Emits three categories:
///
/// 1. **Document root**: one `DESCRIBES` edge from
///    `SPDXRef-DOCUMENT` to the caller-chosen root SPDXID.
///
/// 2. **Dependency edges** (FR-010): one SPDX edge per
///    `ScanArtifacts.relationships` entry. `from`/`to` are PURL
///    strings; we resolve them back to SPDXIDs via
///    [`SpdxId::for_purl`]. If a PURL fails to parse or doesn't
///    correspond to any component in the scan, the edge is skipped
///    with a debug log rather than crashing — edge corruption from
///    upstream enrichment shouldn't poison the SBOM. Direction and
///    verb depend on `ScanArtifacts.spdx2_relationship_compat`
///    (issue #228):
///
///    **`Spdx2RelationshipCompat::Full` (default)** — per the
///    data-model.md §3.4 table:
///
///    | internal `RelationshipType` | SPDX `relationshipType`          | direction |
///    |-----------------------------|----------------------------------|-----------|
///    | `DependsOn`                 | `DEPENDS_ON`                     | same      |
///    | `DevDependsOn`              | `DEV_DEPENDENCY_OF`              | reversed  |
///    | `BuildDependsOn`            | `BUILD_DEPENDENCY_OF`            | reversed  |
///    | `TestDependsOn`             | `TEST_DEPENDENCY_OF`             | reversed  |
///
///    Reversal for dev/build/test dep edges matches SPDX semantics —
///    `(A) DEV_DEPENDENCY_OF (B)` means "A is a dev dep of B", so
///    internal `(A DevDependsOn B)` "A needs B for dev" swaps to
///    `(B) DEV_DEPENDENCY_OF (A)` = "B is a dev dep of A". This is
///    the spec-richest emission and the SPDX 2.3 spec's full answer
///    for "what scope is this edge?".
///
///    **`Spdx2RelationshipCompat::Basic`** — every dep variant maps
///    to `DEPENDS_ON` in natural direction. Drops scope-on-edge in
///    favor of the basic SPDX 2.3 relationship vocabulary the
///    typical downstream consumer set (Trivy, Syft, and tooling
///    built on top of them) actually implements. Scope info lives
///    on the target Package's `waybill:lifecycle-scope` annotation
///    (which is set in both modes — see C42 in
///    `docs/reference/sbom-format-mapping.md`).
///
/// 3. **Containment edges** (FR-011): for each component whose
///    `parent_purl` is set AND points at a top-level component in
///    the scan, one `CONTAINS` edge from parent → child (and SPDX
///    implicitly carries `CONTAINED_BY` as the inverse — consumers
///    get both readings). Orphans (parent_purl points nowhere
///    resolvable) are dropped rather than producing dangling edges.
///
/// `purl_aliases` (issue #229): alias entries `(dropped_purl, new_id)`
/// used when milestone 077's `--root-name` override has filtered the
/// manifest-derived main-module Package out of `packages[]` and
/// replaced it with a synthesized root carrying a different PURL.
/// Without this alias step, dependency edges sourced at the dropped
/// main-module's PURL silently disappear (the PURL is no longer in
/// `artifacts.components`, so the resolver falls through the "PURL
/// not present" branch), leaving the new root with zero outgoing
/// edges. Inserting the alias rewrites those edges to source from the
/// synthetic root's SPDXID, preserving CDX↔SPDX parity. Pass `&[]`
/// when no override is active.
pub fn build_relationships(
    artifacts: &ScanArtifacts<'_>,
    roots: &[SpdxId],
    purl_aliases: &[(String, SpdxId)],
) -> Vec<SpdxRelationship> {
    let mut out: Vec<SpdxRelationship> = Vec::new();

    // 1. Document describes the root(s). Multi-root case (cargo
    //    workspace, polyglot scans with multiple per-ecosystem main-
    //    modules) emits one DESCRIBES edge per root — SPDX 2.3
    //    `documentDescribes[]` is plural by design and the
    //    DESCRIBES relationship type is many-to-many. Single-root
    //    case (the dominant flow) emits exactly one edge as before.
    for root in roots {
        out.push(SpdxRelationship {
            source: SpdxId::document(),
            target: root.clone(),
            kind: SpdxRelationshipType::Describes,
            comment: None,
        });
    }

    // Build a PURL→SpdxId map once so dependency edges don't re-hash
    // each PURL. BTreeMap keeps iteration deterministic if we ever
    // need it, though here we only do O(1) lookups.
    let mut purl_to_id: BTreeMap<String, SpdxId> = BTreeMap::new();
    for c in artifacts.components {
        purl_to_id.insert(c.purl.as_str().to_string(), SpdxId::for_purl(&c.purl));
    }
    // Aliases override component-derived entries when both exist —
    // override callers pass `(dropped_main_module_purl, synthetic_id)`.
    for (purl, id) in purl_aliases {
        purl_to_id.insert(purl.clone(), id.clone());
    }

    // Milestone 178 — pre-compute peer-edge lookup set from m147's
    // `waybill:peer-edge-targets` annotation on source components.
    // Fail-open: missing annotation or unrecognized value shape
    // silently skips — the affected component's edges fall through
    // to the existing DependsOn treatment. O(N + P) construction
    // where P is the peer-edge count. Consumed by the match block
    // below to select the SPDX 2.3 relationship type (Principle V
    // native-first migration for npm peer semantics under Full mode).
    //
    // The annotation value in the extra_annotations bag can arrive
    // as EITHER a native JSON array (m147's emission — direct storage
    // via `Vec<serde_json::Value>` → `Value::Array`) OR a JSON-encoded
    // string (some annotation channels re-serialize). Handle both.
    let peer_edges: std::collections::HashSet<(String, String)> = {
        let mut set = std::collections::HashSet::new();
        for c in artifacts.components {
            let Some(value) = c
                .extra_annotations
                .get("waybill:peer-edge-targets")
            else {
                continue;
            };
            let targets: Vec<String> = match value {
                // Native array shape (m147's storage).
                serde_json::Value::Array(arr) => arr
                    .iter()
                    .filter_map(|v| v.as_str().map(String::from))
                    .collect(),
                // String-encoded-JSON shape (some annotation channels
                // re-serialize the value into a string).
                serde_json::Value::String(s) => {
                    match serde_json::from_str::<Vec<String>>(s) {
                        Ok(v) => v,
                        Err(_) => continue,
                    }
                }
                _ => continue,
            };
            for target_purl in targets {
                set.insert((c.purl.as_str().to_string(), target_purl));
            }
        }
        set
    };

    // 2. Dependency edges.
    for rel in artifacts.relationships {
        let from_id = match purl_to_id.get(&rel.from) {
            Some(id) => id.clone(),
            None => {
                tracing::debug!(
                    target: "waybill::generate::spdx::relationships",
                    purl = %rel.from,
                    "dropping relationship: 'from' PURL not present in component set"
                );
                continue;
            }
        };
        let to_id = match purl_to_id.get(&rel.to) {
            Some(id) => id.clone(),
            None => {
                tracing::debug!(
                    target: "waybill::generate::spdx::relationships",
                    purl = %rel.to,
                    "dropping relationship: 'to' PURL not present in component set"
                );
                continue;
            }
        };
        // Issue #228: `Spdx2RelationshipCompat::Basic` collapses
        // every dep — runtime, dev, build, test — into a natural-
        // direction `DEPENDS_ON` edge, restricting emission to the
        // basic SPDX 2.3 relationship vocabulary downstream consumers
        // actually implement (Trivy, Syft, etc.). Scope info still
        // rides on the target Package's `waybill:lifecycle-scope`
        // annotation (emitted in both modes) so the dev/build/test
        // distinction is recoverable from the document regardless of
        // which compat mode is in effect.
        let (source, target, kind) = match (
            artifacts.spdx2_relationship_compat,
            rel.relationship_type.clone(),
        ) {
            // Spec 1960 (research R2): `provides` is not a dependency in
            // either mode. SPDX 2.3 has no such type; `OTHER` with a
            // comment is its own form for one it lacks.
            (_, RelationshipType::Provides) => (from_id, to_id, SpdxRelationshipType::Other),
            // Milestone 178 — peer edges under Full mode fire
            // PROVIDED_DEPENDENCY_OF reversed-direction. Matches m228
            // typed-dep-scope precedent (Dev/Build/Test DependencyOf).
            // Guard: only fires when (source, target) tuple appears in
            // the m147 peer-edge annotation lookup set. Under Basic
            // mode, peer edges fall through to the existing catch-all
            // arm below (SC-002 gate holds by construction — same
            // treatment as regular DependsOn).
            (crate::generate::Spdx2RelationshipCompat::Full, RelationshipType::DependsOn)
                if peer_edges.contains(&(rel.from.clone(), rel.to.clone())) =>
            {
                (to_id.clone(), from_id.clone(), SpdxRelationshipType::ProvidedDependencyOf)
            }
            (_, RelationshipType::DependsOn) => {
                (from_id, to_id, SpdxRelationshipType::DependsOn)
            }
            (crate::generate::Spdx2RelationshipCompat::Basic, _) => {
                (from_id, to_id, SpdxRelationshipType::DependsOn)
            }
            (crate::generate::Spdx2RelationshipCompat::Full, RelationshipType::DevDependsOn) => {
                // Reverse direction for *_DEPENDENCY_OF verbs (see
                // module docs).
                (to_id, from_id, SpdxRelationshipType::DevDependencyOf)
            }
            (crate::generate::Spdx2RelationshipCompat::Full, RelationshipType::BuildDependsOn) => {
                (to_id, from_id, SpdxRelationshipType::BuildDependencyOf)
            }
            (crate::generate::Spdx2RelationshipCompat::Full, RelationshipType::TestDependsOn) => {
                // Same direction-reversal convention as DevDependsOn /
                // BuildDependsOn — internal `(A) TestDependsOn (B)`
                // "A needs B for tests" → SPDX
                // `(B) TEST_DEPENDENCY_OF (A)` "B is a test dep of A".
                (to_id, from_id, SpdxRelationshipType::TestDependencyOf)
            }
            (
                crate::generate::Spdx2RelationshipCompat::Full,
                RelationshipType::OptionalDependsOn,
            ) => {
                // Milestone 179 — same reversed-direction convention.
                // Internal `(A) OptionalDependsOn (B)` "A declares B as
                // optional per manifest" → SPDX
                // `(B) OPTIONAL_DEPENDENCY_OF (A)` "B is an optional
                // dep of A". Populated by Cargo `optional = true`,
                // npm `optionalDependencies`, etc. Basic-mode
                // catch-all above collapses it to natural DEPENDS_ON
                // per m228 escape hatch.
                (to_id, from_id, SpdxRelationshipType::OptionalDependencyOf)
            }
        };
        let comment = (kind == SpdxRelationshipType::Other).then(|| PROVIDES_COMMENT.to_string());
        out.push(SpdxRelationship {
            source,
            target,
            kind,
            comment,
        });
    }

    // 3. Containment edges from parent_purl. A parent must be an emitted
    //    component; orphan pointers are dropped.
    //
    //    Issue #229: aliased PURLs (dropped main-module → synthetic
    //    root) also count as valid containment parents, so children
    //    whose `parent_purl` references a filtered-out main module
    //    are re-parented to the new root instead of being dropped.
    // Spec 1536 (#1567, research R5): any emitted component can contain
    // another — package → binary → identification is three levels. Before,
    // only a top-level parent counted, which was every nesting there was.
    let mut top_level: std::collections::HashSet<&str> = artifacts
        .components
        .iter()
        .map(|c| c.purl.as_str())
        .collect();
    for (purl, _) in purl_aliases {
        top_level.insert(purl.as_str());
    }
    for c in artifacts.components {
        let Some(parent_purl) = c.parent_purl.as_deref() else {
            continue;
        };
        if !top_level.contains(parent_purl) {
            continue; // orphan — CDX emits these at top-level; we just don't synthesize a containment edge
        }
        let Some(parent_id) = purl_to_id.get(parent_purl) else {
            continue;
        };
        let child_id = SpdxId::for_purl(&c.purl);
        out.push(SpdxRelationship {
            source: parent_id.clone(),
            target: child_id,
            kind: SpdxRelationshipType::Contains,
            comment: None,
        });
    }

    // Milestone 1277 (#1342) — the SPDX 2.3 native carrier for "builds the
    // artifact and is not in it".
    //
    // Principle V requires the native construct where one exists, and
    // `BUILD_TOOL_OF` is it. The alternative the plan first recommended —
    // CycloneDX only, SPDX silent — is not licensed by the parity-bridge
    // carve-out, which covers a `waybill:*` substitute only "when one format
    // has the native field but another doesn't". SPDX has one.
    //
    // One edge per root. Measured, every affected corpus target has exactly
    // one, and a closure is computed for a single flake output, so the
    // multi-root case is hypothetical here — but DESCRIBES is already
    // per-root and this follows it rather than inventing a rule.
    if artifacts.spdx2_relationship_compat == crate::generate::Spdx2RelationshipCompat::Full {
        for c in artifacts.components {
            if !c
                .artifact_presence
                .is_some_and(|p| p.is_absent_from_artifact())
            {
                continue;
            }
            let member = SpdxId::for_purl(&c.purl);
            for root in roots {
                if &member == root {
                    continue; // a root is not a build tool of itself
                }
                out.push(SpdxRelationship {
                    source: member.clone(),
                    target: root.clone(),
                    kind: SpdxRelationshipType::BuildToolOf,
                    comment: None,
                });
            }
        }
    }

    out
}

/// Put the relationship array in a deterministic order.
///
/// Called once at document assembly, AFTER every producer has contributed —
/// `build_relationships` is not the only one. `document.rs` appends
/// file-tier and view edges, and `mod.rs` appends the m072 cross-tier
/// DESCENDANT_OF edge. Sorting inside `build_relationships` alone leaves those
/// trailing, which is how the first attempt at this fix was caught.
///
/// Every edge is pushed while walking `artifacts.components` or
/// `artifacts.relationships`, so the array inherited whatever order the scan
/// produced — and that is not stable across runs since the walker and resolver
/// became parallel (m772-m774). The other two emitters were already immune:
/// CycloneDX accumulates into `BTreeMap<String, BTreeSet<String>>`
/// (`cyclonedx/dependencies.rs`), and SPDX 3 sorts explicitly
/// (`v3_relationships::sort_by_spdx_id`). SPDX 2.3 alone preserved input order.
///
/// Caught by the #898 corpus target: the same pinned revision emitted an
/// identical SET of 111 relationships in two CI runs, in different orders, so
/// the golden comparison failed while packages, CycloneDX and SPDX 3 matched.
///
/// **And deduplicate (#1444)**, for the same reason and at the same layer. The
/// internal edge list may name a pair more than once — several sources can
/// observe one relation, e.g. a project's manifest and the milestone-1280 Nix
/// build graph — and the other two emitters already collapse that: CycloneDX
/// into its `BTreeSet`, SPDX 3 in `group_dependency_relationships`'s target
/// set. SPDX 2.3 wrote one row per edge: 331 exact duplicates on moat, and the
/// root's out-edges read 40 against CycloneDX's and SPDX 3's 28.
///
/// Two rules, applied after every producer has contributed:
///
/// 1. A typed `*_DEPENDENCY_OF` is dropped when the same dependent→dependency
///    pair also carries a plain `DEPENDS_ON`. A dependency needed at runtime is
///    needed, whatever else it is used for: keeping only the narrower claim
///    would let a consumer that filters out development dependencies drop a
///    package the dependent cannot run without, while dropping it loses only
///    "also used in development". It is also what the other two formats say.
///    CycloneDX carries one edge and the scope on the component, and SPDX 3
///    applies this rule in `group_dependency_relationships`. Seen in the
///    haskell-language-server corpus golden: six pairs carried both, with the
///    target's CycloneDX `scope` unset, i.e. required.
/// 2. Rows identical in every field collapse to one.
pub fn sort_and_dedup_relationships(relationships: &mut Vec<SpdxRelationship>) {
    let runtime: std::collections::HashSet<(SpdxId, SpdxId)> = relationships
        .iter()
        .filter(|r| r.kind == SpdxRelationshipType::DependsOn)
        .map(|r| (r.source.clone(), r.target.clone()))
        .collect();
    relationships.retain(|r| {
        !r.kind.is_reversed_dependency()
            || !runtime.contains(&(r.target.clone(), r.source.clone()))
    });
    relationships.sort_by(|a, b| {
        a.source
            .as_str()
            .cmp(b.source.as_str())
            .then_with(|| a.kind.as_spdx_str().cmp(b.kind.as_spdx_str()))
            .then_with(|| a.target.as_str().cmp(b.target.as_str()))
            .then_with(|| a.comment.cmp(&b.comment))
    });
    relationships.dedup_by(|a, b| {
        a.source == b.source && a.kind == b.kind && a.target == b.target && a.comment == b.comment
    });
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;
    use waybill_common::attestation::integrity::TraceIntegrity;
    use waybill_common::attestation::metadata::GenerationContext;
    use waybill_common::resolution::{
        EnrichmentProvenance, Relationship, ResolutionEvidence, ResolutionTechnique,
        ResolvedComponent,
    };
    use waybill_common::types::purl::Purl;

    fn mk_component(purl: &str, name: &str, version: &str) -> ResolvedComponent {
        ResolvedComponent {
            build_inclusion: None,
            artifact_presence: None,
            scope_evidence: None,
            purl: Purl::new(purl).unwrap(),
            name: name.to_string(),
            version: version.to_string(),
            evidence: ResolutionEvidence {
                technique: ResolutionTechnique::UrlPattern,
                confidence: 0.9,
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
            external_references: Vec::new(),
            extra_annotations: Default::default(),
            binary_role: None,
        }
    }

    fn prov() -> EnrichmentProvenance {
        EnrichmentProvenance {
            source: "test".to_string(),
            data_type: "runtime".to_string(),
        }
    }

    fn empty_integrity() -> TraceIntegrity {
        TraceIntegrity {
            ring_buffer_overflows: 0,
            events_dropped: 0,
            uprobe_attach_failures: vec![],
            kprobe_attach_failures: vec![],
            partial_captures: vec![],
            bloom_filter_capacity: 0,
            bloom_filter_false_positive_rate: 0.0,
            filter_categories_applied: vec![],
            unresolved_relative_opens: 0,
            ..Default::default()
        }
    }

    fn mk_artifacts<'a>(
        comps: &'a [ResolvedComponent],
        rels: &'a [Relationship],
        integ: &'a TraceIntegrity,
    ) -> ScanArtifacts<'a> {
        ScanArtifacts {
            crypto_assets: &[],
            document_facts: &waybill_scan::scan_fs::catalog::facts::NO_DOCUMENT_FACTS,
            target_name: "demo",
            components: comps,
            relationships: rels,
            integrity: integ,
            inventory_evidence: &[],
            unresolved_declared_dep_count: 0,
            cross_ecosystem_edges_report: None,
            nix_closure_summary: None,
            nixpkgs_security_summary: None,
            resolve_identity: None,
            no_binary_scan_mode: None,
            image_source: None,
            scan_target_kind: Default::default(),
            generation_context: GenerationContext::FilesystemScan,
            include_dev: false,
            include_hashes: true,
            include_source_files: false,
            scan_roots: Vec::new(),
            // Milestone 221 US4 — test default preserves pre-m221 behavior.
            sbom_version: None,
            cyclonedx_version: crate::generate::cyclonedx::CycloneDxVersion::V1_6,
            profile: None,
            enrichment_degraded: None,
            scope_mode: crate::generate::ScopeMode::Artifact,
            source_document_binding: None,
            identifiers: &[],
            component_identifiers: &[],
            file_inventory_stats: None,
            nixpkgs_haskell_degraded: None,
            nix_eval_tier: None,
            nix_eval_degraded: None,
            nix_closure_degraded: None,
            binary_test_inputs_skipped: 0,
            installed_library_coverage: None,
            test_scope_coverage: None,
            bundled_source_trees: None,
            archives_not_opened: None,
            licence_coverage: None,
            cataloger_failures: &[],
            catalogers_selected: None,
            python_owned_binaries: None,
            closure_ecosystem_identity: None,
            cpe_coverage: None,
            closure_graph_admission: None,
            nix_evaluation_policy: None,
            ghc_boot_libraries: None,
            compiler_advisory_identity: None,
            nix_closure_contents: None,
            nix_closure_contents_unread: None,
            deps_dev_online: false,
            nix_eval_system: None,
            nixpkgs_haskell_resolution: None,
            nixpkgs_haskell_closure: None,
            scope_exemptions: None,
            file_inventory_mode: None,
            file_inventory_source_shapes: None,
            root_override: crate::generate::RootComponentOverride::default(),
            preserve_manifest_main_module: false,
            user_metadata: crate::binding::user_metadata::UserMetadata::default(),
            sbom_type_override: None,
            spdx2_relationship_compat: crate::generate::Spdx2RelationshipCompat::Full,
            collisions_summary: None,
            compiler_pipeline: None,
            project_discovery_mode: None,
            project_discovery_dropped: None,
        }
    }

    #[test]
    fn emits_describes_edge_from_document_to_root() {
        let integ = empty_integrity();
        let comps: Vec<ResolvedComponent> = vec![];
        let arts = mk_artifacts(&comps, &[], &integ);
        let root = SpdxId::synthetic_root("AAAAAAAAAAAAAAAA");
        let rels = build_relationships(&arts, std::slice::from_ref(&root), &[]);
        assert_eq!(rels.len(), 1);
        assert_eq!(rels[0].source, SpdxId::document());
        assert_eq!(rels[0].target, root);
        assert_eq!(rels[0].kind, SpdxRelationshipType::Describes);
    }

    #[test]
    fn depends_on_keeps_same_direction() {
        let a = mk_component("pkg:cargo/a@1", "a", "1");
        let b = mk_component("pkg:cargo/b@1", "b", "1");
        let rel = Relationship {
            from: a.purl.as_str().to_string(),
            to: b.purl.as_str().to_string(),
            relationship_type: RelationshipType::DependsOn,
            provenance: prov(),
        };
        let integ = empty_integrity();
        let comps = vec![a, b];
        let rels_arr = [rel];
        let arts = mk_artifacts(&comps, &rels_arr, &integ);
        let root = SpdxId::for_purl(&comps[0].purl);
        let rels = build_relationships(&arts, std::slice::from_ref(&root), &[]);
        let dep = rels
            .iter()
            .find(|r| r.kind == SpdxRelationshipType::DependsOn)
            .expect("DEPENDS_ON edge present");
        assert_eq!(dep.source, SpdxId::for_purl(&comps[0].purl));
        assert_eq!(dep.target, SpdxId::for_purl(&comps[1].purl));
    }

    /// Issue #228 — helper that builds artifacts in basic-vocabulary
    /// compat mode for the regression tests. Stand-alone helper
    /// rather than a param on `mk_artifacts` so the other ~10 tests
    /// stay unchanged.
    fn mk_artifacts_basic<'a>(
        comps: &'a [ResolvedComponent],
        rels: &'a [Relationship],
        integ: &'a TraceIntegrity,
    ) -> ScanArtifacts<'a> {
        let mut a = mk_artifacts(comps, rels, integ);
        a.spdx2_relationship_compat = crate::generate::Spdx2RelationshipCompat::Basic;
        a
    }

    #[test]
    fn basic_compat_collapses_dev_to_depends_on() {
        // Issue #228 — under Spdx2RelationshipCompat::Basic, internal
        // DevDependsOn / BuildDependsOn / TestDependsOn must all emit
        // as natural-direction DEPENDS_ON. Scope info lives on the
        // target Package's `waybill:lifecycle-scope` annotation, not
        // on the edge.
        let a = mk_component("pkg:npm/a@1", "a", "1");
        let b = mk_component("pkg:npm/b@1", "b", "1");
        for variant in [
            RelationshipType::DevDependsOn,
            RelationshipType::BuildDependsOn,
            RelationshipType::TestDependsOn,
        ] {
            let rel = Relationship {
                from: a.purl.as_str().to_string(),
                to: b.purl.as_str().to_string(),
                relationship_type: variant.clone(),
                provenance: prov(),
            };
            let integ = empty_integrity();
            let comps = vec![a.clone(), b.clone()];
            let rels_arr = [rel];
            let arts = mk_artifacts_basic(&comps, &rels_arr, &integ);
            let root = SpdxId::for_purl(&comps[0].purl);
            let rels = build_relationships(&arts, std::slice::from_ref(&root), &[]);
            let dep = rels
                .iter()
                .find(|r| r.kind == SpdxRelationshipType::DependsOn && r.source != SpdxId::document())
                .unwrap_or_else(|| panic!("variant {variant:?}: expected DEPENDS_ON, got {rels:#?}"));
            assert_eq!(
                dep.source,
                SpdxId::for_purl(&comps[0].purl),
                "variant {variant:?}: natural direction (A->B)"
            );
            assert_eq!(dep.target, SpdxId::for_purl(&comps[1].purl));
            // And no typed `*_DEPENDENCY_OF` variant should leak through.
            let leaked: Vec<_> = rels
                .iter()
                .filter(|r| matches!(
                    r.kind,
                    SpdxRelationshipType::DevDependencyOf
                        | SpdxRelationshipType::BuildDependencyOf
                        | SpdxRelationshipType::TestDependencyOf
                ))
                .collect();
            assert!(
                leaked.is_empty(),
                "variant {variant:?}: no typed scoped edges expected in Basic mode, got {leaked:#?}"
            );
        }
    }

    #[test]
    fn full_is_the_default_relationship_compat() {
        // Default compat mode preserves the milestone-052/part-2
        // typed reversed-direction emission. Belt-and-suspenders
        // alongside `dev_depends_on_reverses_to_dev_dependency_of`:
        // asserts that the *default* value of Spdx2RelationshipCompat
        // is Full (so a caller that constructs
        // `ScanArtifacts { .. spdx2_relationship_compat: Default::default(), .. }`
        // gets the spec-rich emission).
        assert_eq!(
            crate::generate::Spdx2RelationshipCompat::default(),
            crate::generate::Spdx2RelationshipCompat::Full,
        );
    }

    #[test]
    fn dev_depends_on_reverses_to_dev_dependency_of() {
        let a = mk_component("pkg:npm/a@1", "a", "1");
        let b = mk_component("pkg:npm/b@1", "b", "1");
        let rel = Relationship {
            from: a.purl.as_str().to_string(),
            to: b.purl.as_str().to_string(),
            relationship_type: RelationshipType::DevDependsOn,
            provenance: prov(),
        };
        let integ = empty_integrity();
        let comps = vec![a, b];
        let rels_arr = [rel];
        let arts = mk_artifacts(&comps, &rels_arr, &integ);
        let root = SpdxId::for_purl(&comps[0].purl);
        let rels = build_relationships(&arts, std::slice::from_ref(&root), &[]);
        let dev = rels
            .iter()
            .find(|r| r.kind == SpdxRelationshipType::DevDependencyOf)
            .expect("DEV_DEPENDENCY_OF edge present");
        // Internal A DevDependsOn B  =>  SPDX B DEV_DEPENDENCY_OF A.
        assert_eq!(dev.source, SpdxId::for_purl(&comps[1].purl));
        assert_eq!(dev.target, SpdxId::for_purl(&comps[0].purl));
    }

    #[test]
    fn containment_parent_to_child_contains_edge() {
        let parent = mk_component("pkg:maven/com/example/parent@1", "parent", "1");
        let mut child = mk_component("pkg:maven/com/example/child@1", "child", "1");
        child.parent_purl = Some(parent.purl.as_str().to_string());
        let integ = empty_integrity();
        let comps = vec![parent, child];
        let arts = mk_artifacts(&comps, &[], &integ);
        let root = SpdxId::for_purl(&comps[0].purl);
        let rels = build_relationships(&arts, std::slice::from_ref(&root), &[]);
        let contains = rels
            .iter()
            .find(|r| r.kind == SpdxRelationshipType::Contains)
            .expect("CONTAINS edge for parent→child");
        assert_eq!(contains.source, SpdxId::for_purl(&comps[0].purl));
        assert_eq!(contains.target, SpdxId::for_purl(&comps[1].purl));
    }

    #[test]
    fn orphan_containment_is_dropped() {
        // child's parent_purl points at a PURL that isn't in the scan.
        let mut child = mk_component("pkg:maven/x/y/child@1", "child", "1");
        child.parent_purl = Some("pkg:maven/x/y/not-present@9".to_string());
        let integ = empty_integrity();
        let comps = vec![child];
        let arts = mk_artifacts(&comps, &[], &integ);
        let root = SpdxId::synthetic_root("AAAAAAAAAAAAAAAA");
        let rels = build_relationships(&arts, std::slice::from_ref(&root), &[]);
        // Only the DESCRIBES edge; the orphan containment is dropped.
        assert_eq!(rels.len(), 1);
        assert_eq!(rels[0].kind, SpdxRelationshipType::Describes);
    }

    #[test]
    fn purl_alias_rewrites_depends_on_source_to_synthetic_root() {
        // Issue #229 regression: when --root-name drops the manifest-
        // derived main module and synthesizes a new root, dep edges
        // sourced at the dropped PURL must be rewritten to source from
        // the synthetic root's SPDXID (otherwise the new root ends up
        // orphaned from the dependency graph, and the SPDX output
        // diverges from CDX). Only `direct_dep` is in the components
        // view here — the old main module's PURL is gone, but its
        // outgoing edge is present in `relationships`; the alias step
        // is what reconnects it.
        let direct_dep = mk_component("pkg:cargo/dep@1", "dep", "1");
        let rel = Relationship {
            from: "pkg:cargo/old-main@1".to_string(),
            to: direct_dep.purl.as_str().to_string(),
            relationship_type: RelationshipType::DependsOn,
            provenance: prov(),
        };
        let integ = empty_integrity();
        let comps = vec![direct_dep];
        let rels_arr = [rel];
        let arts = mk_artifacts(&comps, &rels_arr, &integ);
        let synth_root = SpdxId::synthetic_root("FFFFFFFFFFFFFFFF");
        let aliases = vec![("pkg:cargo/old-main@1".to_string(), synth_root.clone())];
        let rels = build_relationships(&arts, std::slice::from_ref(&synth_root), &aliases);
        let dep = rels
            .iter()
            .find(|r| r.kind == SpdxRelationshipType::DependsOn)
            .expect("DEPENDS_ON edge present after alias rewrite");
        assert_eq!(dep.source, synth_root, "edge source rewritten to synthetic root");
        assert_eq!(dep.target, SpdxId::for_purl(&comps[0].purl));
    }

    #[test]
    fn purl_alias_rewrites_reversed_dev_dependency_of_target() {
        // Issue #229: the alias also has to win for direction-reversed
        // edges (DevDependsOn / BuildDependsOn / TestDependsOn).
        // Internal `(old-main DevDependsOn dep)` becomes SPDX
        // `(dep) DEV_DEPENDENCY_OF (synthetic-root)` after the alias.
        let direct_dep = mk_component("pkg:npm/dep@1", "dep", "1");
        let rel = Relationship {
            from: "pkg:npm/old-main@1".to_string(),
            to: direct_dep.purl.as_str().to_string(),
            relationship_type: RelationshipType::DevDependsOn,
            provenance: prov(),
        };
        let integ = empty_integrity();
        let comps = vec![direct_dep];
        let rels_arr = [rel];
        let arts = mk_artifacts(&comps, &rels_arr, &integ);
        let synth_root = SpdxId::synthetic_root("DEADBEEFDEADBEEF");
        let aliases = vec![("pkg:npm/old-main@1".to_string(), synth_root.clone())];
        let rels = build_relationships(&arts, std::slice::from_ref(&synth_root), &aliases);
        let dev = rels
            .iter()
            .find(|r| r.kind == SpdxRelationshipType::DevDependencyOf)
            .expect("DEV_DEPENDENCY_OF edge present");
        assert_eq!(dev.source, SpdxId::for_purl(&comps[0].purl));
        assert_eq!(dev.target, synth_root, "edge target rewritten to synthetic root");
    }

    #[test]
    fn purl_alias_rewrites_containment_parent_to_synthetic_root() {
        // Issue #229: a child whose parent_purl pointed at the
        // dropped main module should be re-parented to the synthetic
        // root via the alias step (otherwise the CONTAINS edge is
        // dropped as orphan).
        let mut child = mk_component("pkg:maven/x/y/child@1", "child", "1");
        child.parent_purl = Some("pkg:maven/x/y/old-main@1".to_string());
        let integ = empty_integrity();
        let comps = vec![child];
        let arts = mk_artifacts(&comps, &[], &integ);
        let synth_root = SpdxId::synthetic_root("CAFEBABE12345678");
        let aliases = vec![("pkg:maven/x/y/old-main@1".to_string(), synth_root.clone())];
        let rels = build_relationships(&arts, std::slice::from_ref(&synth_root), &aliases);
        let contains = rels
            .iter()
            .find(|r| r.kind == SpdxRelationshipType::Contains)
            .expect("CONTAINS edge present after alias rewrite");
        assert_eq!(contains.source, synth_root);
        assert_eq!(contains.target, SpdxId::for_purl(&comps[0].purl));
    }

    #[test]
    fn spdx_relationship_type_optional_wire_value() {
        // Milestone 179 T005 — verify the serde SCREAMING_SNAKE_CASE
        // rename produces the SPDX 2.3 §11.1 wire-format value.
        let json = serde_json::to_string(&SpdxRelationshipType::OptionalDependencyOf)
            .expect("serialize optional-dependency-of");
        assert_eq!(json, "\"OPTIONAL_DEPENDENCY_OF\"");
    }

    #[test]
    fn optional_depends_on_reverses_to_optional_dependency_of() {
        // Milestone 179 T007 — Full-mode arm: internal
        // `A OptionalDependsOn B` "A declares B as optional" → SPDX
        // `B OPTIONAL_DEPENDENCY_OF A` (reversed direction, matching
        // the m052 convention).
        let a = mk_component("pkg:cargo/my-app@1", "my-app", "1");
        let b = mk_component("pkg:cargo/foo@1", "foo", "1");
        let rel = Relationship {
            from: a.purl.as_str().to_string(),
            to: b.purl.as_str().to_string(),
            relationship_type: RelationshipType::OptionalDependsOn,
            provenance: prov(),
        };
        let integ = empty_integrity();
        let comps = vec![a, b];
        let rels_arr = [rel];
        let arts = mk_artifacts(&comps, &rels_arr, &integ);
        let root = SpdxId::for_purl(&comps[0].purl);
        let rels = build_relationships(&arts, std::slice::from_ref(&root), &[]);
        let opt = rels
            .iter()
            .find(|r| r.kind == SpdxRelationshipType::OptionalDependencyOf)
            .expect("OPTIONAL_DEPENDENCY_OF edge present");
        // Internal A OptionalDependsOn B → SPDX B OPTIONAL_DEPENDENCY_OF A.
        assert_eq!(opt.source, SpdxId::for_purl(&comps[1].purl));
        assert_eq!(opt.target, SpdxId::for_purl(&comps[0].purl));
    }

    #[test]
    fn optional_depends_on_collapses_to_depends_on_in_basic_mode() {
        // Milestone 179 T007 — Basic-mode escape hatch: every typed
        // dep variant collapses to natural-direction DEPENDS_ON per
        // m228's contract. Verified against the same input as the
        // Full-mode test above.
        let a = mk_component("pkg:cargo/my-app@1", "my-app", "1");
        let b = mk_component("pkg:cargo/foo@1", "foo", "1");
        let rel = Relationship {
            from: a.purl.as_str().to_string(),
            to: b.purl.as_str().to_string(),
            relationship_type: RelationshipType::OptionalDependsOn,
            provenance: prov(),
        };
        let integ = empty_integrity();
        let comps = vec![a, b];
        let rels_arr = [rel];
        let arts = mk_artifacts_basic(&comps, &rels_arr, &integ);
        let root = SpdxId::for_purl(&comps[0].purl);
        let rels = build_relationships(&arts, std::slice::from_ref(&root), &[]);
        // No OPTIONAL_DEPENDENCY_OF; the dep collapses to DEPENDS_ON
        // in natural direction (source = my-app, target = foo).
        assert!(
            !rels
                .iter()
                .any(|r| r.kind == SpdxRelationshipType::OptionalDependencyOf),
            "basic mode MUST NOT emit any OPTIONAL_DEPENDENCY_OF edges"
        );
        let dep = rels
            .iter()
            .find(|r| {
                r.kind == SpdxRelationshipType::DependsOn && r.source != SpdxId::document()
            })
            .expect("DEPENDS_ON edge present in natural direction");
        assert_eq!(dep.source, SpdxId::for_purl(&comps[0].purl));
        assert_eq!(dep.target, SpdxId::for_purl(&comps[1].purl));
    }

    #[test]
    fn unknown_purl_in_relationship_is_dropped() {
        // Relationship references a PURL that's not in the component set.
        let a = mk_component("pkg:cargo/a@1", "a", "1");
        let rel = Relationship {
            from: a.purl.as_str().to_string(),
            to: "pkg:cargo/not-present@9".to_string(),
            relationship_type: RelationshipType::DependsOn,
            provenance: prov(),
        };
        let integ = empty_integrity();
        let comps = vec![a];
        let rels_arr = [rel];
        let arts = mk_artifacts(&comps, &rels_arr, &integ);
        let root = SpdxId::for_purl(&comps[0].purl);
        let rels = build_relationships(&arts, std::slice::from_ref(&root), &[]);
        // Only the DESCRIBES edge remains.
        assert_eq!(rels.len(), 1);
    }

    fn id(purl: &str) -> SpdxId {
        SpdxId::for_purl(&Purl::new(purl).unwrap())
    }

    fn rel(source: &SpdxId, kind: SpdxRelationshipType, target: &SpdxId) -> SpdxRelationship {
        SpdxRelationship {
            source: source.clone(),
            target: target.clone(),
            kind,
            comment: None,
        }
    }

    /// #1444 — two sources naming one pair produce one row, whatever order
    /// they arrived in.
    #[test]
    fn identical_relationships_collapse_to_one() {
        let (app, lib, dev) = (
            id("pkg:cargo/waybill-fixture-app@1"),
            id("pkg:cargo/waybill-fixture-lib@1"),
            id("pkg:cargo/waybill-fixture-dev@1"),
        );
        let mut rels = vec![
            rel(&app, SpdxRelationshipType::DependsOn, &lib),
            rel(&dev, SpdxRelationshipType::DevDependencyOf, &app),
            rel(&app, SpdxRelationshipType::DependsOn, &lib),
            rel(&dev, SpdxRelationshipType::DevDependencyOf, &app),
        ];
        sort_and_dedup_relationships(&mut rels);
        assert_eq!(rels.len(), 2, "{rels:#?}");
    }

    /// #1444 — a pair carrying both a plain `DEPENDS_ON` and a typed
    /// `*_DEPENDENCY_OF` keeps `DEPENDS_ON`. A typed edge whose reversed pair
    /// has no `DEPENDS_ON` (here `lib DEV_DEPENDENCY_OF app`, while the
    /// `DEPENDS_ON` runs `lib -> app`, a different pair) is untouched.
    #[test]
    fn depends_on_supersedes_a_typed_dependency_for_the_same_pair() {
        let (app, dev, lib) = (
            id("pkg:cargo/waybill-fixture-app@1"),
            id("pkg:cargo/waybill-fixture-dev@1"),
            id("pkg:cargo/waybill-fixture-lib@1"),
        );
        let mut rels = vec![
            rel(&dev, SpdxRelationshipType::DevDependencyOf, &app),
            rel(&app, SpdxRelationshipType::DependsOn, &dev),
            rel(&lib, SpdxRelationshipType::DevDependencyOf, &app),
            rel(&lib, SpdxRelationshipType::DependsOn, &app),
        ];
        sort_and_dedup_relationships(&mut rels);
        let mut kept: Vec<_> = rels
            .iter()
            .map(|r| (r.source.clone(), r.kind, r.target.clone()))
            .collect();
        let mut want = vec![
            (app.clone(), SpdxRelationshipType::DependsOn, dev),
            (lib.clone(), SpdxRelationshipType::DependsOn, app.clone()),
            (lib, SpdxRelationshipType::DevDependencyOf, app),
        ];
        let key = |t: &(SpdxId, SpdxRelationshipType, SpdxId)| {
            (t.0.as_str().to_string(), t.1.as_spdx_str(), t.2.as_str().to_string())
        };
        kept.sort_by_key(key);
        want.sort_by_key(key);
        assert_eq!(kept, want);
    }

    /// Spec 1960 (research R2): `provides` is `OTHER` with the comment
    /// `provides`, natural direction, in both compat modes.
    #[test]
    fn s1960_provides_is_other_with_its_comment() {
        for compat in [crate::generate::Spdx2RelationshipCompat::Full, crate::generate::Spdx2RelationshipCompat::Basic] {
            let a = mk_component("pkg:generic/cryptolib@3", "cryptolib", "3");
            let b = mk_component("pkg:generic/crypto-api@1", "crypto-api", "1");
            let rel = Relationship {
                from: a.purl.as_str().to_string(),
                to: b.purl.as_str().to_string(),
                relationship_type: RelationshipType::Provides,
                provenance: prov(),
            };
            let integ = empty_integrity();
            let comps = vec![a, b];
            let rels_arr = [rel];
            let mut arts = mk_artifacts(&comps, &rels_arr, &integ);
            arts.spdx2_relationship_compat = compat;
            let root = SpdxId::for_purl(&comps[0].purl);
            let rels = build_relationships(&arts, std::slice::from_ref(&root), &[]);
            let other: Vec<&SpdxRelationship> = rels.iter().filter(|r| r.kind == SpdxRelationshipType::Other).collect();
            assert_eq!(other.len(), 1, "{compat:?}");
            assert_eq!(other[0].source, SpdxId::for_purl(&comps[0].purl));
            assert_eq!(other[0].target, SpdxId::for_purl(&comps[1].purl));
            assert_eq!(other[0].comment.as_deref(), Some("provides"));
            assert!(
                !rels.iter().any(|r| r.kind == SpdxRelationshipType::DependsOn && r.target == other[0].target),
                "{compat:?}: not a dependency"
            );
            assert_eq!(serde_json::to_value(other[0]).unwrap()["relationshipType"], "OTHER");
        }
    }
}
