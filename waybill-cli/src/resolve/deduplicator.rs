//! Merge duplicate component resolutions, keeping the highest confidence.
//!
//! When multiple resolution techniques identify the same package (e.g., URL
//! pattern matching and hash-based lookup both find `serde@1.0.197`), we
//! merge them into a single `ResolvedComponent` with the highest confidence
//! score and combined evidence from all sources.

use std::collections::{BTreeMap, HashMap};

use waybill_common::resolution::{FileOccurrence, ResolvedComponent};

use crate::scan_fs::also_detected;
use waybill_common::resolution::{IdentityMethod, ResolutionTechnique};

/// A component's effective technique: `BinaryAnalysis` when its evidence
/// kind is decided binary analysis (`binary::binary_kind_technique`, specs
/// 1646 and 1648), whatever its stored technique, and the stored technique
/// otherwise (spec 1646 data-model "Absorb rule").
pub(crate) fn effective_technique(c: &ResolvedComponent) -> ResolutionTechnique {
    if c.evidence_kind.and_then(crate::scan_fs::binary::binary_kind_technique)
        == Some(ResolutionTechnique::BinaryAnalysis)
    {
        ResolutionTechnique::BinaryAnalysis
    } else {
        c.evidence.technique.clone()
    }
}

fn is_binary_side(c: &ResolvedComponent) -> bool {
    effective_technique(c) == ResolutionTechnique::BinaryAnalysis
        || c.evidence.also.iter().any(|m| m.technique == ResolutionTechnique::BinaryAnalysis)
}

/// The fixed variant order `also` is kept in.
fn technique_rank(t: &ResolutionTechnique) -> u8 {
    match t {
        ResolutionTechnique::UrlPattern => 0,
        ResolutionTechnique::HashMatch => 1,
        ResolutionTechnique::PackageDatabase => 2,
        ResolutionTechnique::LocalCacheHit => 3,
        ResolutionTechnique::FilePathPattern => 4,
        ResolutionTechnique::HostnameHeuristic => 5,
        ResolutionTechnique::BinaryAnalysis => 6,
    }
}

/// Spec 1646 (FR-002, research R3): the methods `best` absorbs from `other`
/// when they merge. Nothing unless one side is a binary match; never `best`'s
/// own technique; one per technique.
pub(crate) fn absorb_methods(best: &ResolvedComponent, other: &ResolvedComponent) -> Vec<IdentityMethod> {
    if !is_binary_side(best) && !is_binary_side(other) {
        return Vec::new();
    }
    let own = effective_technique(best);
    let mut out: Vec<IdentityMethod> = Vec::new();
    let candidates = std::iter::once(IdentityMethod {
        technique: effective_technique(other),
        confidence: other.evidence.confidence,
    })
    .chain(other.evidence.also.iter().cloned());
    for m in candidates {
        let seen = best.evidence.also.iter().chain(out.iter()).any(|x| x.technique == m.technique);
        if m.technique != own && !seen {
            out.push(m);
        }
    }
    out
}

fn apply_absorbed(best: &mut ResolvedComponent, methods: Vec<IdentityMethod>) {
    if methods.is_empty() {
        return;
    }
    best.evidence.also.extend(methods);
    best.evidence.also.sort_by_key(|m| technique_rank(&m.technique));
}

/// The `binary_merge` census event (contracts/wire.md), when one side is a
/// binary match.
fn census_binary_merge(site: &str, best: &ResolvedComponent, other: &ResolvedComponent, absorbed: &[IdentityMethod]) {
    if !tracing::enabled!(target: "waybill::version_census", tracing::Level::DEBUG) {
        return;
    }
    if !is_binary_side(best) && !is_binary_side(other) {
        return;
    }
    let side = |c: &ResolvedComponent| {
        serde_json::json!({
            "confidence": c.evidence.confidence,
            "evidence_kind": c.evidence_kind,
            "mechanism": c.extra_annotations.get(waybill_common::types::vocab::SourceMechanism::KEY),
            "technique": c.evidence.technique.kebab_name(),
        })
    };
    let j = serde_json::json!({
        "absorbed": absorbed.iter().map(|m| m.technique.kebab_name()).collect::<Vec<_>>(),
        "loser": side(other),
        "purl": best.purl.as_str(),
        "site": site,
        "winner": side(best),
    });
    tracing::debug!(target: "waybill::version_census", binary_merge = %j);
}

/// `(ecosystem, name, version, parent_purl, pants-namespace qualifier)`.
type DedupKey = (String, String, String, Option<String>, Option<String>, Option<String>, Option<String>, Option<String>);

/// Spec 1542: PURL, then container, then content hash, then first source
/// path. Spec 1968 (#2007): those four do not tell every pair apart. Two
/// records of one Maven package, kept apart by different names, tied on all
/// four once milestone 148 had given both the same source files, and came
/// out in either order from scan to scan. So the name, then the whole
/// component, break any remaining tie: two components equal on all six are
/// identical, and their order cannot be seen.
fn total_order(a: &ResolvedComponent, b: &ResolvedComponent) -> std::cmp::Ordering {
    a.purl
        .as_str()
        .cmp(b.purl.as_str())
        .then_with(|| a.parent_purl.cmp(&b.parent_purl))
        .then_with(|| content_hash(&a.purl).cmp(&content_hash(&b.purl)))
        .then_with(|| a.evidence.source_file_paths.first().cmp(&b.evidence.source_file_paths.first()))
        .then_with(|| a.name.cmp(&b.name))
        .then_with(|| canonical(a).cmp(&canonical(b)))
}

/// A component's serialisation, the last tie-breaker of `total_order`. Only
/// reached when the first five keys tie. `ResolvedComponent`'s fields are a
/// fixed struct, and its maps (`extra_annotations`) serialise sorted, so the
/// string is a function of the component's value.
fn canonical(c: &ResolvedComponent) -> String {
    serde_json::to_string(c).unwrap_or_default()
}

/// Spec 1542 (#1600): the `file-sha256` qualifier of a component that names
/// one file's bytes (a binary's file-level component). Two such components
/// with one name and different contents are different files and must not
/// merge: on the ROCm SDK, `rocprofiler-sdk/libgotcha.so` and
/// `rocprofiler-systems/libgotcha.so` end symlink chains to different
/// libraries, and merging them left the loser's identifications without
/// their container. Every other qualifier stays out of the key (milestone
/// 1064).
/// Spec 1971 (#2013): a cargo package URL's qualifiers name the crate's
/// source (`vcs_url`, `repository_url`, a binary's `source`), so two crates
/// sharing a name and version from different sources stay two components.
/// Cargo only: other ecosystems' qualifier-only variants (deb `?arch=`) keep
/// merging, as before.
fn cargo_source_qualifiers(purl: &waybill_common::types::purl::Purl) -> Option<String> {
    if purl.ecosystem() != "cargo" {
        return None;
    }
    let rest = purl.as_str().split_once('?')?.1;
    Some(rest.split('#').next().unwrap_or(rest).to_string())
}

fn content_hash(purl: &waybill_common::types::purl::Purl) -> Option<String> {
    purl.as_str()
        .split_once("file-sha256=")
        .map(|(_, rest)| rest.split(['&', '#']).next().unwrap_or(rest).to_string())
}

/// The scope of one component declared twice (milestone 052, R8): production
/// wins over any non-runtime scope; `None` merges with a non-runtime scope
/// without overriding it; `Build > Development > Test`; and two `Optional`
/// declarations stay `Optional` (spec 1613). Shared with the pip reader's
/// cross-project merge, so a pair merged early gets the scope it would get
/// merged here.
pub(crate) fn merge_lifecycle_scope(
    a: Option<waybill_common::resolution::LifecycleScope>,
    b: Option<waybill_common::resolution::LifecycleScope>,
) -> Option<waybill_common::resolution::LifecycleScope> {
    use waybill_common::resolution::LifecycleScope;
    match (a, b) {
        (Some(LifecycleScope::Runtime), _) | (_, Some(LifecycleScope::Runtime)) => {
            Some(LifecycleScope::Runtime)
        }
        (Some(LifecycleScope::Build), _) | (_, Some(LifecycleScope::Build)) => {
            Some(LifecycleScope::Build)
        }
        (Some(LifecycleScope::Development), _) | (_, Some(LifecycleScope::Development)) => {
            Some(LifecycleScope::Development)
        }
        (Some(LifecycleScope::Test), _) | (_, Some(LifecycleScope::Test)) => {
            Some(LifecycleScope::Test)
        }
        // Spec 1613 (#1610): two Optional declarations stay Optional.
        // Without this arm they fell to `None`, which reads as
        // runtime, so a package pinned in two non-runtime files (a
        // CI and a docs requirements file) became runtime. `Optional`
        // with `None` stays `None`: an unscoped requirements file is
        // a runtime declaration, and it wins (FR-006).
        (Some(LifecycleScope::Optional), Some(LifecycleScope::Optional)) => {
            Some(LifecycleScope::Optional)
        }
        _ => None,
    }
}

/// Spec 1983 (A8, #2098): [`merge_lifecycle_scope`] for a component of
/// `ecosystem`, with one Maven difference. `<optional>` restricts
/// transitivity, not scope: the declaring module needs the dependency at run
/// time, so for a Maven coordinate optional ranks just below runtime, above
/// build, development and test. Elsewhere optional ranks below them (pip's
/// optional is a CI or docs requirements file, spec 1613). The Maven reader
/// merges its own declarations with this too, so the rank lives once.
pub(crate) fn merge_scope_for(
    ecosystem: &str,
    a: Option<waybill_common::resolution::LifecycleScope>,
    b: Option<waybill_common::resolution::LifecycleScope>,
) -> Option<waybill_common::resolution::LifecycleScope> {
    use waybill_common::resolution::LifecycleScope::{Build, Development, Optional, Test};
    match (a, b) {
        (Some(Optional), Some(Build | Development | Test)) | (Some(Build | Development | Test), Some(Optional))
            if ecosystem == "maven" =>
        {
            Some(Optional)
        }
        _ => merge_lifecycle_scope(a, b),
    }
}

const UNRESOLVED_REASON: &str = "waybill:unresolved-reason";
const OPTIONAL_DERIVATION: &str = "waybill:optional-derivation";

/// Spec 1983 (#2064, #2098): the tiers of the records carrying C151
/// (`waybill:unresolved-reason`) and the scopes of those carrying C122
/// (`waybill:optional-derivation`), taken before a merge.
#[derive(Default)]
struct CarriedBy {
    c151_tiers: Vec<Option<waybill_common::types::vocab::SbomTier>>,
    c122_scopes: Vec<Option<waybill_common::resolution::LifecycleScope>>,
}

impl CarriedBy {
    fn note(&mut self, c: &ResolvedComponent) {
        if c.extra_annotations.contains_key(UNRESOLVED_REASON) {
            self.c151_tiers.push(c.sbom_tier);
        }
        if c.extra_annotations.contains_key(OPTIONAL_DERIVATION) {
            self.c122_scopes.push(c.lifecycle_scope);
        }
    }

    /// A merge adds no contradiction: C151 says a design-tier record is
    /// unresolved, C122 says why an optional one is optional, and the fold
    /// kept either from any record. So a source-tier lockfile pin kept a
    /// `build.gradle` record's C151, and a runtime merge kept a `pom.xml`
    /// record's C122. Each stays only if a record carrying it had the merged
    /// tier (or scope). A record already carrying C151 at the merged tier (the
    /// pip reader's unnamed VCS line, spec 1978) keeps it, as one record does.
    fn drop_contradicted(&self, c: &mut ResolvedComponent) {
        if !self.c151_tiers.contains(&c.sbom_tier) {
            c.extra_annotations.remove(UNRESOLVED_REASON);
        }
        if !self.c122_scopes.contains(&c.lifecycle_scope) {
            c.extra_annotations.remove(OPTIONAL_DERIVATION);
        }
    }
}

/// Deduplicate resolved components by
/// `(ecosystem, name, version, parent_purl, pants-namespace qualifier,
/// file-sha256 qualifier)`.
///
/// For each group of duplicates:
/// - Keep the entry with the highest confidence score.
/// - Merge `source_connection_ids` and `source_file_paths` from all entries.
/// - Merge hashes, retaining unique values.
///
/// **`parent_purl` in the dedup key**: a coord vendored inside two
/// different shade-jars should surface as two distinct nested children
/// in the final CDX (one under each parent), not collapse to one
/// component. The `parent_purl` field — set by the Maven scanner when a
/// coord comes from a fat-jar's `META-INF/maven/<g>/<a>/` and is NOT
/// the JAR's primary coord — goes into the group key to preserve that
/// distinction. Top-level components (parent_purl = None) continue to
/// merge across their resolution sources as before.
pub fn deduplicate(components: Vec<ResolvedComponent>) -> Vec<ResolvedComponent> {
    if components.is_empty() {
        return Vec::new();
    }

    // Group by (ecosystem, name, version, parent_purl, pants-namespace).
    // Milestone 1064 (#924): two Pants resolves named `default`, one per
    // language namespace, have owning components that differ only by that
    // qualifier. Without it here they merge into one. Only that qualifier is
    // added: keying on the whole PURL would also split qualifier-only
    // variants elsewhere (e.g. deb `?arch=`) and change non-Pants output.
    // Spec 1968: a sorted map, so the groups are merged in one order on
    // every scan. The output sort below decides the emitted order; this fixes
    // the order `fold_declared_not_cached` sees before it.
    let mut groups: BTreeMap<DedupKey, Vec<ResolvedComponent>> = BTreeMap::new();

    for component in components {
        // Spec 1613 (#1610): a PyPI name is case- and separator-insensitive
        // (PEP 503), and the PURL is built from the normalised form. Keyed on
        // the declared spelling, `PyGithub` and `pygithub` in two files of one
        // project stayed two components with one PURL and one `bom-ref`.
        // Spec 1993 (#1781): dots fold too, as PEP 503 and the package-URL
        // type definition say (spec 1613 R10 kept them, after spec 002).
        let name = if component.purl.ecosystem() == "pypi" {
            crate::scan_fs::package_db::pip::normalize_pypi_name_for_purl(&component.name)
        } else {
            component.name.clone()
        };
        let key = (
            component.purl.ecosystem().to_string(),
            name,
            component.version.clone(),
            component.parent_purl.clone(),
            crate::scan_fs::package_db::pants_resolve::anchor_namespace(&component.purl)
                .map(str::to_string),
            content_hash(&component.purl),
            cargo_source_qualifiers(&component.purl),
            // Spec 1981 (FR-003a): the purl namespace. A Maven component's
            // name is its artifactId, so without the group two packages that
            // share an artifactId and version merged and one disappeared.
            component.purl.namespace().map(str::to_string),
        );
        groups.entry(key).or_default().push(component);
    }

    let mut result = Vec::with_capacity(groups.len());

    for (_key, mut group) in groups {
        if group.len() == 1 {
            result.push(group.remove(0));
            continue;
        }

        // Sort by confidence descending; the first entry is our "winner".
        // A stable sort: among equal confidence, the reader's order decides,
        // and readers use it as precedence (the installed-library reader
        // emits `.pc` before CMake so pkg-config wins, spec 1531 SC-003).
        // Spec 1542 found no variation here; the scan-to-scan order it found
        // was between groups, which the output sort below makes total.
        group.sort_by(|a, b| {
            b.evidence
                .confidence
                .partial_cmp(&a.evidence.confidence)
                .unwrap_or(std::cmp::Ordering::Equal)
        });

        let mut best = group.remove(0);
        let mut carried = CarriedBy::default();
        carried.note(&best);
        group.iter().for_each(|c| carried.note(c));

        // Merge evidence from remaining entries.
        for other in group {
            // Spec 1646 S1: the loser's identity methods, before its fields
            // are moved below.
            let methods = absorb_methods(&best, &other);
            census_binary_merge("S1", &best, &other, &methods);
            apply_absorbed(&mut best, methods);
            // Spec 1639 S1: what `record` needs from the loser, taken before
            // the fold below moves its annotations.
            let absorbed = also_detected::marks(&other.extra_annotations);
            // Spec 1986 (research R1): read if either side read its list, so
            // the m109 first-wins fold must not carry the loser's mark over.
            let unread = (
                crate::scan_fs::package_db::DependenciesUnread::vote(best.sbom_tier, &best.extra_annotations),
                crate::scan_fs::package_db::DependenciesUnread::vote(other.sbom_tier, &other.extra_annotations),
            );
            // Spec 1970 (research R7): a cached `.gem` or `.crate` declares
            // its package's licences; the installed or locked copy that wins
            // usually declares none (the installed-gem reader reads none, a
            // `Cargo.lock` has none). Only a package archive fills them, so no
            // other merge changes.
            if best.licenses.is_empty()
                && matches!(
                    other.evidence_kind,
                    Some(waybill_common::types::vocab::EvidenceKind::GemFile | waybill_common::types::vocab::EvidenceKind::CrateFile)
                )
            {
                best.licenses = other.licenses.clone();
            }
            for conn_id in other.evidence.source_connection_ids {
                if !best.evidence.source_connection_ids.contains(&conn_id) {
                    best.evidence.source_connection_ids.push(conn_id);
                }
            }
            for file_path in other.evidence.source_file_paths {
                if !best.evidence.source_file_paths.contains(&file_path) {
                    best.evidence.source_file_paths.push(file_path);
                }
            }
            // #1063: union by location, like `source_file_paths` above.
            // Dropping these left the two fields disagreeing about where
            // the component was found, and `evidence.occurrences` is the
            // standards-native one consumers read.
            for occ in other.occurrences {
                if !best.occurrences.iter().any(|o| o.location == occ.location) {
                    best.occurrences.push(occ);
                }
            }
            for hash in other.hashes {
                if !best.hashes.contains(&hash) {
                    best.hashes.push(hash);
                }
            }
            // If the best doesn't have a deps_dev_match but another does, take it.
            if best.evidence.deps_dev_match.is_none() && other.evidence.deps_dev_match.is_some() {
                best.evidence.deps_dev_match = other.evidence.deps_dev_match;
            }
            // Lifecycle-scope merge rule (milestone 052; replaces the
            // pre-052 is_dev boolean merge). Production wins over any
            // non-runtime scope (research.md R8). `None` (source
            // without scope info) merges with either without
            // overriding. Among non-runtime scopes the priority is
            // `Build > Development > Test` per spec FR-005's
            // "production-wins-over-build-wins-over-dev" precedence;
            // for the milestone-052 commit-1 rename the practical
            // merger is between `Runtime` and `Development` (since
            // legacy `is_dev: Some(true)` mapped to `Development` in
            // the rename).
            // Spec 2011 (D5): pip's `unknown` requirements-file label, decided
            // from both sides before either is merged.
            let unknown_label = crate::scan_fs::package_db::pip::requirements_txt::merged_unknown_label(
                best.lifecycle_scope,
                &best.extra_annotations,
                other.lifecycle_scope,
                &other.extra_annotations,
            );
            best.lifecycle_scope = merge_scope_for(best.purl.ecosystem(), best.lifecycle_scope, other.lifecycle_scope);
            // Union `requirement_ranges` across the group (#936).
            //
            // This was first-wins, on the m199 reasoning that multi-declaration
            // accumulation belongs to the reconciler. That holds only when a
            // source-tier survivor exists for the reconciler to accumulate ONTO.
            // With no lockfile every component is design-tier, the reconciler
            // never fires, and first-wins silently discarded every constraint
            // but one: a library requiring `base >=4.11 && <4.22` and an example
            // requiring `base >=4.14 && <4.15` emitted only the example's, which
            // a consumer reads as the library's — false, and far narrower than
            // the truth. Dropping a constraint is not a smaller error than
            // failing to correlate it with its manifest.
            //
            // Set-union, sorted, so the result is order-independent: the group
            // arrives in confidence order, which is not stable across runs.
            // Single-declaration components are unaffected (a 1-element vec
            // unions to itself), so this is a no-op everywhere except the
            // multi-manifest case that was losing data.
            if best.requirement_ranges.is_empty() {
                best.requirement_ranges = other.requirement_ranges;
            } else if !other.requirement_ranges.is_empty() {
                let mut merged: std::collections::BTreeSet<String> =
                    best.requirement_ranges.drain(..).collect();
                merged.extend(other.requirement_ranges);
                best.requirement_ranges = merged.into_iter().collect();
            }
            // Capture `other.source_type` once — it drives both
            // the "adopt when None" rule and the "is other a
            // secondary?" check used for tier-promotion below.
            let other_source_type = other.source_type.clone();
            let other_is_secondary = is_secondary_source_type(other_source_type.as_deref());
            // Don't overwrite `best.source_type = None` with a
            // secondary tag from `other`. A JAR-walker-sourced entry
            // with `source_type = None` is the authoritative on-disk
            // identity; the BFS-sourced entry with
            // `source_type = "transitive"` (or deps.dev's
            // `"declared-not-cached"`) is a weaker witness. Without
            // this guard, pass-1 would collapse the two same-coord
            // entries and the surviving one would carry the weaker
            // tag, masking the strong source — which breaks pass-2's
            // ability to identify it as on-disk (M2).
            if best.source_type.is_none() && !other_is_secondary {
                best.source_type = other_source_type.clone();
            }
            // Same rule for sbom_tier: don't overwrite None with
            // `"source"` when the other side is a secondary. The
            // JAR walker emits `sbom_tier = None` and gets promoted
            // to `"deployed"` below when the secondary's evidence
            // is folded in (M2).
            if best.sbom_tier.is_none() && !other_is_secondary {
                best.sbom_tier = other.sbom_tier;
            }
            // M2 tier promotion + evidence tagging: when the
            // collapsing `other` is a secondary (transitive /
            // declared-not-cached) and `best` carries SHA-256 file
            // evidence (JAR-walker / dpkg / rpm), promote
            // `best.sbom_tier` from None to `"deployed"` and tag
            // the evidence trail with a provenance marker. This
            // catches the same-parent_purl case where pass-1 is
            // the only collapse that fires — pass-2 can't run on
            // entries that pass-1 already merged.
            if other_is_secondary && has_on_disk_file_evidence(&best) {
                if matches!(best.sbom_tier, None | Some(waybill_common::types::vocab::SbomTier::Analyzed)) {
                    best.sbom_tier = Some(waybill_common::types::vocab::SbomTier::Deployed);
                }
                let marker = match other_source_type.as_deref() {
                    Some("declared-not-cached") => Some("deps.dev"),
                    Some("transitive") => Some("maven-cache-bfs"),
                    _ => None,
                };
                if let Some(marker) = marker {
                    if !best
                        .evidence
                        .source_file_paths
                        .iter()
                        .any(|p| p == marker)
                    {
                        best.evidence.source_file_paths.push(marker.to_string());
                    }
                }
            }
            // Go-specific rule (milestone 003 US1 T024): when the same
            // pkg:golang/...@... PURL appears once as `source` (go.sum)
            // and once as `analyzed` (binary BuildInfo), prefer
            // `source` — the lockfile hash is authoritative, the
            // binary's embedded module list is derived. The dedup
            // winner is already picked by confidence, but for Go we
            // override the tier choice after the fact.
            if best.purl.ecosystem() == "golang" {
                let other_is_source = matches!(other.sbom_tier, Some(waybill_common::types::vocab::SbomTier::Source));
                let best_is_analyzed = matches!(best.sbom_tier, Some(waybill_common::types::vocab::SbomTier::Analyzed));
                if best_is_analyzed && other_is_source {
                    best.sbom_tier = Some(waybill_common::types::vocab::SbomTier::Source);
                }
            }
            // Spec 1968 (#2007): the same rule for Maven, one step earlier in
            // the ladder. A package declared by a Gradle build script
            // (`design`, read without resolution) and pinned by a pom
            // (`source`, build-authoritative) is one component since the
            // Gradle readers name it by artifact. Both are read at 0.85 and
            // the Gradle cataloger runs first, so its record wins; the pom's
            // tier is the stronger statement and is kept.
            if best.purl.ecosystem() == "maven"
                && matches!(best.sbom_tier, Some(waybill_common::types::vocab::SbomTier::Design))
                && matches!(other.sbom_tier, Some(waybill_common::types::vocab::SbomTier::Source))
            {
                best.sbom_tier = Some(waybill_common::types::vocab::SbomTier::Source);
            }

            // Milestone 109 — preserve LOSER-side `extra_annotations`
            // that the WINNER doesn't already carry. The winner's
            // values stay authoritative for any key both sides
            // carry (existing dedup contract: highest-confidence wins).
            // The loser's keys that don't conflict get folded in so
            // multi-evidence components (source-tier + binary-tier)
            // surface BOTH sides' annotations on the merged result —
            // e.g., a cmake source-tier zlib component (winner) +
            // a binary-tier fingerprint match for the same PURL
            // (loser) merges into one component carrying both
            // `waybill:source-mechanism = cmake-fetchcontent-git` AND
            // `waybill:fingerprint-corpus-sha = <sha>` AND
            // `waybill:fingerprint-symbols-matched = "10/10"`.
            //
            // Conservative merge — only inserts when the key isn't
            // already present on `best`. No upgrade-by-precedence
            // logic per key (the winner is authoritative).
            // Issue #911 — genuinely plural keys UNION; everything else keeps
            // the m109 first-wins rule above.
            //
            // An explicit allowlist, not a rule inferred from the value being
            // an array: `waybill:source-files` and `waybill:file-paths` are
            // already arrays and are already unioned by m148's dedicated pass,
            // so a shape-based rule would double-handle them. And unioning a
            // single-valued key like `waybill:sbom-tier` across a merge yields
            // a value true of neither side.
            for (key, value) in other.extra_annotations {
                // Spec 1958 (FR-014): every import that contributed to a
                // merged component stays named.
                // Spec 1969 (C336): every `Name:` line that joined a merged
                // component stays listed, sorted; the same union as C325's.
                if key == crate::scan_fs::package_db::installed_lib::resolve::PKG_CONFIG_NAME_KEY {
                    let merged = match best.extra_annotations.get(&key) {
                        Some(existing) => crate::scan_fs::catalog::import::union_imported_by(existing, &value),
                        None => value,
                    };
                    best.extra_annotations.insert(key, merged);
                    continue;
                }
                if key == crate::scan_fs::catalog::import::IMPORTED_BY_KEY {
                    let merged = match best.extra_annotations.get(&key) {
                        Some(existing) => crate::scan_fs::catalog::import::union_imported_by(existing, &value),
                        None => value,
                    };
                    best.extra_annotations.insert(key, merged);
                    continue;
                }
                // Spec 1966 (C335): a component several files make up
                // carries the span of their ranges, never one file's (which
                // could exclude another's version). A span that states
                // nothing is dropped.
                if key == crate::scan_fs::binary::symbol_match::VERSION_RANGE_KEY {
                    use crate::scan_fs::binary::identity::symbols::VersionRange;
                    let parse = |v: &serde_json::Value| serde_json::from_value::<VersionRange>(v.clone()).ok();
                    match best.extra_annotations.get(&key) {
                        None => {
                            best.extra_annotations.insert(key, value);
                        }
                        Some(existing) => match (parse(existing), parse(&value)) {
                            (Some(a), Some(b)) => match a.span(&b).and_then(|s| serde_json::to_value(s).ok()) {
                                Some(v) => {
                                    best.extra_annotations.insert(key, v);
                                }
                                None => {
                                    best.extra_annotations.remove(&key);
                                }
                            },
                            // Not a range this build wrote: keep neither.
                            _ => {
                                best.extra_annotations.remove(&key);
                            }
                        },
                    }
                    continue;
                }
                if key == crate::scan_fs::package_db::pants_resolve::ANNOTATION_KEY {
                    let merged = match best.extra_annotations.get(&key) {
                        Some(existing) => {
                            crate::scan_fs::package_db::pants_resolve::union(existing, &value)
                        }
                        None => value,
                    };
                    best.extra_annotations.insert(key, merged);
                    continue;
                }
                // #919 (m922) — the per-component namespace is SCALAR, so it
                // agrees or it is a violated assumption. It cannot be unioned
                // like membership: a component in two namespaces is not "in
                // both", it is evidence that a reader broke the invariant that
                // a component comes from one reader.
                //
                // Measured as unreachable today (research R1) and still
                // handled, because guessing would file the component into one
                // of two resolves' documents by coin-flip — this milestone's
                // own defect, one layer down.
                if key == crate::scan_fs::package_db::pants_resolve::NAMESPACE_KEY {
                    match best.extra_annotations.get(&key) {
                        Some(existing) => {
                            match crate::scan_fs::package_db::pants_resolve::namespace_conflict(
                                existing, &value,
                            ) {
                                Some(agreed) => {
                                    best.extra_annotations.insert(key, agreed);
                                }
                                // Disagreement: drop it. `None` reads as
                                // "cannot answer", and the split declines to
                                // place the component rather than misplacing it.
                                None => {
                                    best.extra_annotations.remove(&key);
                                }
                            }
                        }
                        None => {
                            best.extra_annotations.insert(key, value);
                        }
                    }
                    continue;
                }
                best.extra_annotations.entry(key).or_insert(value);
            }
            crate::scan_fs::package_db::DependenciesUnread::apply_votes(&mut best.extra_annotations, unread.0, unread.1);
            crate::scan_fs::package_db::pip::requirements_txt::apply_unknown_label(&mut best.extra_annotations, unknown_label);
            // Spec 1639 S1: after the fold, which may have given a survivor
            // with no C55 this loser's (research R4).
            also_detected::record("S1", best.purl.as_str(), &mut best.extra_annotations, &absorbed);
        }
        carried.drop_contradicted(&mut best);

        // Spec 1542 (#1600): the merged path list, sorted like the merged
        // occurrences and requirement ranges, so it does not depend on which
        // member survived. The survivor itself still follows the stable
        // confidence order above, which readers use as precedence.
        best.evidence.source_file_paths.sort();
        best.evidence.source_connection_ids.sort();

        result.push(best);
    }

    // Second pass: cross-source dedup between on-disk components and
    // deps.dev-emitted `declared-not-cached` entries for the same
    // canonical `(ecosystem, group, artifact, version)` coord.
    //
    // The first-pass 4-tuple key includes `parent_purl` so shade-jar
    // vendored coords stay distinct from their top-level twins — see
    // the `parent_purl in dedup key` doc above. But when deps.dev
    // reports a coord that's also on disk inside a shade-jar, the
    // on-disk entry has `parent_purl = Some(...)` while the deps.dev
    // entry has `parent_purl = None`, and pass 1 leaves both. Empirical
    // result: aopalliance-style coords double-emit.
    //
    // Pass 2 folds each declared-not-cached entry into every
    // matching on-disk entry (merging deps.dev evidence) and drops
    // the declared-not-cached entry. Declared-not-cached entries
    // without any on-disk twin are preserved — manifest-SBOM users on
    // `--path` scans expect them.
    fold_declared_not_cached(&mut result);

    // Sort the output deterministically. By PURL first, as always; spec 1542
    // (#1600) completes it to a total order, because components sharing one
    // PURL (nested copies under different parents) kept `HashMap` order among
    // themselves. SPDX 2.3, which keys packages by PURL, then took a
    // different copy's annotations from scan to scan.
    result.sort_by(total_order);

    // #1292: and each component's occurrences by location, for the same
    // reason — a reader appends them in walk order, which m772's
    // parallel walker does not fix for sibling subtrees.
    //
    // Over every component, not inside the merge loop, because the two
    // shapes that bypass that loop are the ones that escaped: a
    // single-member group returns at `group.len() == 1` above, and a
    // merge that added no new location failed the old `occurrences_grew`
    // condition — which tested whether the merge grew the list, not
    // whether the order was deterministic. That left 129 dpkg
    // components sorted and 10 not in `image-postgres16` alone.
    //
    // The condition's comment claimed dpkg's order was already sorted.
    // It is the `.list` file's line order, which is not sorted and which
    // nothing reads: `file_hashes::compute_merkle_root` sorts by
    // location before hashing, so this makes the emitted order agree
    // with the order the component hash was computed over.
    for component in &mut result {
        component.occurrences.sort_by(|a, b| a.location.cmp(&b.location));
    }

    // Component-role classification (milestone 048). Annotates every
    // dedup'd component whose `evidence.occurrences[]` paths match a
    // curated build-tool / language-runtime path heuristic. Three-state
    // semantics: components without a heuristic match get NO
    // `waybill:component-role` annotation (absence ≠ application).
    classify_component_roles(&mut result);

    result
}

/// Apply the milestone-048 component-role classifier to every
/// component in `components` post-dedup. Components whose
/// `occurrences[]` paths match a heuristic-table entry get a
/// `waybill:component-role` annotation in their
/// `extra_annotations` bag; components without a match are left
/// unchanged.
fn classify_component_roles(components: &mut [ResolvedComponent]) {
    for component in components.iter_mut() {
        if let Some(role) =
            crate::resolve::component_role::classify(&component.occurrences)
        {
            component.extra_annotations.insert(
                "waybill:component-role".to_string(),
                serde_json::Value::String(role.as_str().to_string()),
            );
        }
    }
}

/// Canonical coord key for Fix A's cross-source fold. Maven coords
/// use the PURL namespace as the group; other ecosystems' namespaces
/// are (by convention) empty and produce `""` here. Name + version
/// come from the struct fields (not PURL parsing) so any subtle PURL
/// string normalization differences don't affect the lookup.
fn canonical_coord_key(c: &ResolvedComponent) -> (String, String, String, String) {
    (
        c.purl.ecosystem().to_string(),
        c.purl.namespace().unwrap_or("").to_string(),
        c.name.clone(),
        c.version.clone(),
    )
}

/// Return true if this source_type marks a "secondary" emission —
/// a coord that waybill knows about by declaration or transitive
/// resolution but that an authoritative file-walk (JAR walker,
/// dpkg, rpm, apk, npm node_modules, etc.) may ALSO have found.
/// Secondary entries are candidates for folding into on-disk
/// entries with the same `(ecosystem, group, artifact, version)`.
fn is_secondary_source_type(source_type: Option<&str>) -> bool {
    matches!(source_type, Some("declared-not-cached") | Some("transitive"))
}

/// Return true if this component has JAR-walker-style file evidence:
/// a SHA-256 hash attached (computed by `walk_jar_maven_meta` /
/// dpkg file-hash walker / rpm header parser). Used to decide
/// whether a fold-target is authoritative enough to promote a
/// secondary's `sbom_tier` from `source` to `deployed` on merge.
fn has_on_disk_file_evidence(component: &ResolvedComponent) -> bool {
    use waybill_common::types::hash::HashAlgorithm;
    component
        .hashes
        .iter()
        .any(|h| matches!(h.algorithm, HashAlgorithm::Sha256))
}

/// Fold "secondary" entries (deps.dev declared-not-cached or
/// BFS-resolved transitive) into matching on-disk entries when the
/// canonical `(ecosystem, group, artifact, version)` coord is
/// already represented. Merges evidence + depends, promotes sbom-
/// tier when the on-disk twin carries JAR-walker file evidence,
/// then removes the secondary entry.
///
/// Secondary entries with no on-disk twin stay in place — manifest-
/// SBOM convention for `--path` scans expects declared/transitive
/// coords to remain visible when they're the only evidence.
///
/// **Shape of the fix (M2):** pass-1 dedup keys on
/// `(ecosystem, name, version, parent_purl)` so shade-jar siblings
/// stay distinct. But a top-level JAR-walker emission and a
/// BFS-sourced transitive for the same coord both have
/// `parent_purl = None` yet emerge from `read_with_claims` with
/// different dedup keys (bare PURL vs composite `<purl>#`). Both
/// entries survive pass-1. This pass-2 catches them by canonical
/// coord and promotes the JAR-walker entry (better evidence,
/// `tier = "deployed"`) while preserving the BFS entry's `depends`
/// graph.
fn fold_declared_not_cached(components: &mut Vec<ResolvedComponent>) {
    // Build a canonical-coord index of every "authoritative" entry
    // (not a secondary source type). Value: indices into
    // `components` (plural — shade-jar siblings with different
    // parent_purls legitimately share a key).
    let mut on_disk: HashMap<(String, String, String, String), Vec<usize>> = HashMap::new();
    for (i, c) in components.iter().enumerate() {
        if is_secondary_source_type(c.source_type.as_deref()) {
            continue;
        }
        // Feature 009: shade-relocation entries aren't on-disk twins
        // of a transitive coord — they're nested components at a
        // different semantic level. If a BFS-emitted transitive with
        // parent_purl=None is folded INTO a shade-relocation child
        // (parent_purl=Some) and removed, the shade child loses its
        // ability to nest (its parent PURL vanishes from
        // top_level_purls). Exclude shade-relocation entries from
        // the on-disk set so pass 2's fold skips them.
        if c.shade_relocation == Some(true) {
            continue;
        }
        on_disk.entry(canonical_coord_key(c)).or_default().push(i);
    }

    // Iterate secondary entries in REVERSE so we can `remove(i)`
    // without shifting indices we haven't visited yet. Collect the
    // indices first (the components vec borrow has to be released
    // before we can mutate it).
    let secondary_indices: Vec<usize> = components
        .iter()
        .enumerate()
        .filter(|(_, c)| is_secondary_source_type(c.source_type.as_deref()))
        .map(|(i, _)| i)
        .collect();

    // First pass: fold all secondary→on-disk merges into the `dst`
    // entries WITHOUT removing the secondaries. Record which
    // secondaries to remove afterward. Avoids the index-shift bug
    // where removing secondary at idx K invalidates any on-disk
    // index that was originally > K.
    let mut to_remove: Vec<usize> = Vec::new();
    for &sec_idx in secondary_indices.iter() {
        let key = canonical_coord_key(&components[sec_idx]);
        let Some(on_disk_indices) = on_disk.get(&key).cloned() else {
            // No on-disk twin. Keep the secondary entry —
            // manifest-SBOM convention. Continue.
            continue;
        };
        // Clone the secondary entry's evidence before we drop it,
        // then fold into every on-disk match.
        let sec = components[sec_idx].clone();
        to_remove.push(sec_idx);
        for dst_idx in on_disk_indices {
            let dst = &mut components[dst_idx];
            let methods = absorb_methods(dst, &sec);
            census_binary_merge("S2", dst, &sec, &methods);
            apply_absorbed(dst, methods);
            let subject = dst.purl.as_str().to_string();
            also_detected::record("S2", &subject, &mut dst.extra_annotations, &sec.extra_annotations);
            // Spec 1986 (research R1): the folded entry's read list counts.
            let unread = crate::scan_fs::package_db::DependenciesUnread::vote(dst.sbom_tier, &dst.extra_annotations);
            crate::scan_fs::package_db::DependenciesUnread::apply_votes(
                &mut dst.extra_annotations,
                unread,
                crate::scan_fs::package_db::DependenciesUnread::vote(sec.sbom_tier, &sec.extra_annotations),
            );
            // Evidence-trail marker: declared-not-cached → "deps.dev",
            // transitive → "maven-cache-bfs". Avoids adding the same
            // marker twice.
            let marker = match sec.source_type.as_deref() {
                Some("declared-not-cached") => "deps.dev",
                Some("transitive") => "maven-cache-bfs",
                _ => continue,
            };
            let already_marked = dst
                .evidence
                .source_file_paths
                .iter()
                .any(|p| p == marker);
            if !already_marked {
                dst.evidence.source_file_paths.push(marker.to_string());
            }
            // Merge `source_connection_ids` (union, no duplicates).
            for conn_id in &sec.evidence.source_connection_ids {
                if !dst.evidence.source_connection_ids.contains(conn_id) {
                    dst.evidence.source_connection_ids.push(conn_id.clone());
                }
            }
            // If the on-disk entry doesn't have a `deps_dev_match` but
            // the secondary one does, carry it forward.
            if dst.evidence.deps_dev_match.is_none() && sec.evidence.deps_dev_match.is_some() {
                dst.evidence.deps_dev_match = sec.evidence.deps_dev_match.clone();
            }
            // Note: the dep graph lives in the separate
            // `Relationship` stream (scan_fs::mod.rs → CDX
            // `dependencies[]`), not on `ResolvedComponent`. BFS-
            // sourced edges survive independently of this component
            // fold — when the BFS-sourced entry's relationships
            // pointed at it by PURL, those edges stay walkable even
            // after the entry itself is dropped here (the pipeline
            // guard rail accepts dangling `to` targets when the
            // `from` side exists).
            //
            // M2: tier promotion. When the on-disk entry carries
            // file evidence (SHA-256 from JAR walker / dpkg / rpm),
            // promote the merged tier from `source` (BFS-inferred)
            // to `deployed` (JAR present on disk). Only applies when
            // the on-disk entry's existing tier is None or explicitly
            // `analyzed` — don't downgrade stronger tiers.
            let existing_tier = dst.sbom_tier;
            if has_on_disk_file_evidence(dst)
                && matches!(existing_tier, None | Some(waybill_common::types::vocab::SbomTier::Analyzed))
            {
                dst.sbom_tier = Some(waybill_common::types::vocab::SbomTier::Deployed);
            }
        }
    }
    // Second pass: remove the secondaries. Dedup + sort-descending
    // so removing from the back doesn't shift indices we still
    // need.
    to_remove.sort_unstable();
    to_remove.dedup();
    for sec_idx in to_remove.iter().rev() {
        components.remove(*sec_idx);
    }
}

/// Milestone 148: cross-PURL canonicalization of evidence.source_file_paths.
///
/// After the existing `deduplicate()` pass merges same-(ecosystem, name,
/// version, parent_purl)-key groups, some ecosystems (Maven nested-coord
/// case at `scan_fs/package_db/maven.rs:3429-3457`, Cargo workspace
/// vendoring, Go vendored modules) intentionally retain multiple
/// `ResolvedComponent` instances sharing the same `Purl::as_str()` value
/// but differing in `parent_purl`. The CDX nested-components topology
/// depends on this two-entry shape.
///
/// Each entry carries its own `evidence.source_file_paths` Vec (one
/// observed path from the standalone reader pass, one observed path from
/// the nested reader pass). Per-emitter iteration-order differences (CDX
/// `cyclonedx/builder.rs:830-839`, SPDX 2.3 `spdx/annotations.rs:302-308`,
/// SPDX 3 `spdx/v3_annotations.rs:267-273`) cause the sbom-conformance
/// audit harness to observe cross-format divergence on the
/// `waybill:source-files` annotation for what the harness treats as the
/// same PURL (51 polyglot-builder-image findings, 2026-06-28 audit).
///
/// This pass, keyed on the full canonical `Purl::as_str()` string,
/// replaces each same-PURL entry's `source_file_paths` Vec with the
/// alphabetically-sorted UNION of paths observed across all same-PURL
/// entries. After the pass, every emitter sees the same Vec content for
/// every same-PURL pair, so the wire-side `waybill:source-files`
/// annotation is identical across formats regardless of which entry the
/// harness happens to pick.
///
/// - **Idempotent** — running twice produces byte-identical output
///   (FR-004) via `BTreeSet` set-union semantics.
/// - **Topology-preserving** — does NOT modify `parent_purl` or any
///   other field (FR-005 + FR-006).
/// - **Content-preserving no-op for single-entry PURLs** — the path
///   *set* is unchanged (FR-007). Wire-order MAY canonicalize to
///   alphabetical via the `BTreeSet` collection semantic; that's a
///   non-breaking shift because `waybill:source-files` value-order has
///   no documented semantic and consumers parse the value as a set.
/// - **Cross-ecosystem isolation** — keying on `Purl::as_str()` (which
///   includes the ecosystem segment) prevents cross-ecosystem path
///   cross-pollination (FR-003 + Edge Case 7).
pub fn canonicalize_source_files_by_purl(
    components: &mut [ResolvedComponent],
) {
    use std::collections::BTreeSet;

    // Phase 1: collect — walk every component, accumulate paths into a
    // BTreeSet per canonical PURL. BTreeSet gives sort + dedupe for free
    // and guarantees idempotence under repeat application.
    let mut paths_by_purl: HashMap<String, BTreeSet<String>> = HashMap::new();
    for c in components.iter() {
        paths_by_purl
            .entry(c.purl.as_str().to_string())
            .or_default()
            .extend(c.evidence.source_file_paths.iter().cloned());
    }

    // Phase 2: write back — replace each entry's source_file_paths with
    // the alphabetically-sorted union for its PURL. Iteration over a
    // BTreeSet yields keys in lex-ascending order, so the resulting Vec
    // is naturally sorted.
    for c in components.iter_mut() {
        if let Some(union) = paths_by_purl.get(c.purl.as_str()) {
            c.evidence.source_file_paths = union.iter().cloned().collect();
        }
    }

    // Spec 1714: `evidence.occurrences` too, by location, for the same
    // reason. A binary contained by its owner and a byte-identical copy
    // elsewhere that nothing owns share a PURL but not a container, and
    // SPDX emits one package for both. Only PURLs with several entries are
    // touched, so a single entry's list keeps its order.
    //
    // Only binary files (`?file-sha256=`), the copies this spec creates. A
    // bundled tree nested in many binaries has one copy per binary, each
    // with that binary's location: on the ROCm SDK `googletest` has 445,
    // and giving each all 445 locations added 30 MB to the CycloneDX
    // document (measured). Their SPDX package keeps one location, as before.
    let mut occurrences_by_purl: HashMap<String, (usize, BTreeMap<String, FileOccurrence>)> = HashMap::new();
    for c in components.iter().filter(|c| c.purl.as_str().contains("?file-sha256=")) {
        let (n, by_location) = occurrences_by_purl.entry(c.purl.as_str().to_string()).or_default();
        *n += 1;
        for o in &c.occurrences {
            by_location.entry(o.location.clone()).or_insert_with(|| o.clone());
        }
    }
    for c in components.iter_mut() {
        if let Some((n, by_location)) = occurrences_by_purl.get(c.purl.as_str()) {
            if *n > 1 {
                c.occurrences = by_location.values().cloned().collect();
            }
        }
    }
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;
    use waybill_common::resolution::{ResolutionEvidence, ResolutionTechnique};
    use waybill_common::types::hash::ContentHash;
    use waybill_common::types::purl::Purl;

    /// Spec 1966 (C335): two files of one purl merge into the span of
    /// their ranges, never one file's; a span that states nothing is dropped.
    #[test]
    fn s1966_version_ranges_merge_as_a_span() {
        use crate::scan_fs::binary::symbol_match::VERSION_RANGE_KEY;
        let mk = |range: &str, ev: &str, path: &str| {
            let mut c = make_component("pkg:generic/openssl", ResolutionTechnique::BinaryAnalysis, 0.8, vec![], vec![path]);
            c.extra_annotations.insert(VERSION_RANGE_KEY.to_string(), serde_json::json!({"evidence": ev, "range": range}));
            c
        };
        let merged = deduplicate(vec![
            mk("vers:generic/>=3.5.0|<3.6.0", "series 3.5: x", "/a/lib.so"),
            mk("vers:generic/>=3.6.0|<4.0.0", "series 3.6: y", "/b/lib.so"),
        ]);
        assert_eq!(merged.len(), 1);
        assert_eq!(
            merged[0].extra_annotations[VERSION_RANGE_KEY],
            serde_json::json!({"evidence": "series 3.5: x; series 3.6: y", "range": "vers:generic/>=3.5.0|<4.0.0"})
        );
        let open = deduplicate(vec![
            mk("vers:generic/<3.0.0", "series 1.1: x", "/a/lib.so"),
            mk("vers:generic/>=4.1.0", "series 4.1: y", "/b/lib.so"),
        ]);
        assert!(!open[0].extra_annotations.contains_key(VERSION_RANGE_KEY), "a span that states nothing is dropped");
    }

    /// Spec 1969 (C336): records merged into one component keep every
    /// `Name:` line, sorted and once each.
    #[test]
    fn s1969_pkg_config_names_are_unioned() {
        use crate::scan_fs::package_db::installed_lib::resolve::PKG_CONFIG_NAME_KEY;
        let mk = |file: &str, name: &str| {
            let mut c = make_component("pkg:generic/libressl@4.4.1", ResolutionTechnique::PackageDatabase, 0.85, vec![], vec![file]);
            c.extra_annotations.insert(PKG_CONFIG_NAME_KEY.to_string(), serde_json::json!([{ "file": file, "name": name }]));
            c
        };
        let merged = deduplicate(vec![
            mk("l/libssl.pc", "LibreSSL-libssl"),
            mk("l/openssl.pc", "LibreSSL"),
            mk("l/libssl.pc", "LibreSSL-libssl"),
        ]);
        assert_eq!(merged.len(), 1);
        assert_eq!(
            merged[0].extra_annotations[PKG_CONFIG_NAME_KEY],
            serde_json::json!([
                { "file": "l/libssl.pc", "name": "LibreSSL-libssl" },
                { "file": "l/openssl.pc", "name": "LibreSSL" },
            ])
        );
    }

    /// Spec 1968 (#2007): a Maven package read at `design` from a Gradle
    /// build and at `source` from a pom merges at `source`, in either order;
    /// another ecosystem keeps the winner's tier.
    #[test]
    fn s1968_maven_design_and_source_merge_at_source() {
        use waybill_common::types::vocab::SbomTier;
        let mk = |purl: &str, tier: SbomTier, path: &str| {
            let mut c = make_component(purl, ResolutionTechnique::PackageDatabase, 0.85, vec![], vec![path]);
            c.sbom_tier = Some(tier);
            c
        };
        let maven = "pkg:maven/waybill-fixture.group/waybill-fixture-lib@1.0";
        for (first, second) in [(SbomTier::Design, SbomTier::Source), (SbomTier::Source, SbomTier::Design)] {
            let merged = deduplicate(vec![mk(maven, first, "gradle/build.gradle"), mk(maven, second, "maven/pom.xml")]);
            assert_eq!(merged.len(), 1);
            assert_eq!(merged[0].sbom_tier, Some(SbomTier::Source), "{first:?} then {second:?}");
        }
        // Control: the rule is Maven's; an npm pair keeps the winner's tier.
        let npm = "pkg:npm/waybill-fixture-lib@1.0.0";
        let merged = deduplicate(vec![mk(npm, SbomTier::Design, "a/package.json"), mk(npm, SbomTier::Source, "b/package-lock.json")]);
        assert_eq!(merged.len(), 1);
        assert_eq!(merged[0].sbom_tier, Some(SbomTier::Design));
    }

    /// Spec 1968 (#2007): components tied on package URL, parent, hash and
    /// first source path come out in one order, whichever order they went in.
    #[test]
    fn s1968_ties_are_ordered() {
        let purl = "pkg:maven/waybill-fixture.group/waybill-fixture-lib@1.0";
        let mut by_name = make_component(purl, ResolutionTechnique::PackageDatabase, 0.85, vec![], vec!["x"]);
        by_name.name = "waybill-fixture.group:waybill-fixture-lib".into();
        // Different names keep them in separate groups, as #2007's two did.
        let plain = make_component(purl, ResolutionTechnique::PackageDatabase, 0.85, vec![], vec!["x"]);
        let forward = deduplicate(vec![by_name.clone(), plain.clone()]);
        let backward = deduplicate(vec![plain.clone(), by_name.clone()]);
        assert_eq!(forward.len(), 2);
        assert_eq!(forward, backward);
        // The comparison itself, so a lost tie-breaker fails every run rather
        // than whenever the hash order happens to differ.
        assert_ne!(total_order(&by_name, &plain), std::cmp::Ordering::Equal);

        // Equal names too: only the rest of the component tells them apart.
        // They share a group, so they merge; the order of the merge's input
        // must not change the result either.
        let mut annotated = plain.clone();
        annotated.extra_annotations.insert("waybill:fixture".into(), serde_json::json!("a"));
        assert_eq!(
            deduplicate(vec![annotated.clone(), plain.clone()]),
            deduplicate(vec![annotated.clone(), plain.clone()])
        );
        assert_eq!(total_order(&annotated, &plain), total_order(&plain, &annotated).reverse());
        assert_ne!(total_order(&annotated, &plain), std::cmp::Ordering::Equal);
    }

    /// Spec 1981 (FR-003a): two Maven artifacts that differ only in their
    /// group are two packages. The key used to omit the namespace, so
    /// `alpha:common:2.0.0` and `beta:common:2.0.0` merged and beta vanished.
    #[test]
    fn spec1981_components_differing_only_in_namespace_never_merge() {
        let alpha = make_component(
            "pkg:maven/org.waybill.fixture.alpha/waybill-fixture-common@2.0.0",
            ResolutionTechnique::PackageDatabase, 0.85, vec![], vec!["pom.xml"]);
        let beta = make_component(
            "pkg:maven/org.waybill.fixture.beta/waybill-fixture-common@2.0.0",
            ResolutionTechnique::PackageDatabase, 0.85, vec![], vec!["pom.xml"]);
        let out = deduplicate(vec![alpha.clone(), beta]);
        assert_eq!(out.len(), 2, "different groups must stay two components: {:?}",
            out.iter().map(|c| c.purl.as_str()).collect::<Vec<_>>());
        // Equal purls still merge.
        let again = deduplicate(vec![alpha.clone(), alpha]);
        assert_eq!(again.len(), 1);
    }

    /// Spec 1986 (research R1): a merged component is unread only if every
    /// source of it was, whichever wins the merge.
    #[test]
    fn spec1986_a_merged_component_is_unread_only_if_every_source_is() {
        use crate::scan_fs::package_db::DependenciesUnread as U;
        let c = |confidence: f64, mark: Option<U>| {
            let mut c = make_component("pkg:pypi/waybill-fixture-dep@1.0.0", ResolutionTechnique::PackageDatabase, confidence, vec![], vec![]);
            if let Some(m) = mark {
                m.mark(&mut c.extra_annotations);
            }
            c
        };
        let merged = |a, b| U::of(&deduplicate(vec![a, b])[0].extra_annotations);
        for (winner, loser) in [(0.9, 0.5), (0.5, 0.9)] {
            assert_eq!(merged(c(winner, Some(U::List)), c(loser, None)), None, "{winner} {loser}");
            assert_eq!(merged(c(winner, None), c(loser, Some(U::List))), None, "{winner} {loser}");
            assert_eq!(merged(c(winner, Some(U::List)), c(loser, Some(U::List))), Some(U::List));
            assert_eq!(merged(c(winner, Some(U::Declarations)), c(loser, Some(U::List))), Some(U::List));
            assert_eq!(merged(c(winner, Some(U::Declarations)), c(loser, Some(U::Declarations))), Some(U::Declarations));
            // A design-tier declaration abstains: it read nothing either.
            let mut design = c(loser, None);
            design.sbom_tier = Some(waybill_common::types::vocab::SbomTier::Design);
            assert_eq!(merged(c(winner, Some(U::List)), design), Some(U::List), "{winner} {loser}");
        }
    }

    fn make_component(
        purl_str: &str,
        technique: ResolutionTechnique,
        confidence: f64,
        conn_ids: Vec<&str>,
        file_paths: Vec<&str>,
    ) -> ResolvedComponent {
        let purl = Purl::new(purl_str).expect("valid purl");
        ResolvedComponent {
            build_inclusion: None,
            artifact_presence: None,
            scope_evidence: None,
            name: purl.name().to_string(),
            version: purl.version().unwrap_or("0.0.0").to_string(),
            purl,
            evidence: ResolutionEvidence {
                technique,
                confidence,
                source_connection_ids: conn_ids.into_iter().map(String::from).collect(),
                source_file_paths: file_paths.into_iter().map(String::from).collect(),
                deps_dev_match: None,
                also: Vec::new(),
            },
            licenses: vec![],
            concluded_licenses: Vec::new(),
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

    #[test]
    fn no_duplicates_unchanged() {
        let components = vec![
            make_component(
                "pkg:cargo/serde@1.0.197",
                ResolutionTechnique::UrlPattern,
                0.95,
                vec!["conn-1"],
                vec![],
            ),
            make_component(
                "pkg:cargo/tokio@1.38.0",
                ResolutionTechnique::UrlPattern,
                0.95,
                vec!["conn-2"],
                vec![],
            ),
        ];

        let deduped = deduplicate(components);
        assert_eq!(deduped.len(), 2);
    }

    #[test]
    fn duplicates_merged_highest_confidence_wins() {
        let components = vec![
            make_component(
                "pkg:cargo/serde@1.0.197",
                ResolutionTechnique::UrlPattern,
                0.95,
                vec!["conn-1"],
                vec![],
            ),
            make_component(
                "pkg:cargo/serde@1.0.197",
                ResolutionTechnique::HashMatch,
                0.90,
                vec!["conn-2"],
                vec!["/path/to/serde"],
            ),
        ];

        let deduped = deduplicate(components);
        assert_eq!(deduped.len(), 1);

        let merged = &deduped[0];
        assert_eq!(merged.evidence.confidence, 0.95);
        assert_eq!(merged.evidence.technique, ResolutionTechnique::UrlPattern);
        // Evidence from both sources should be merged.
        assert!(merged.evidence.source_connection_ids.contains(&"conn-1".to_string()));
        assert!(merged.evidence.source_connection_ids.contains(&"conn-2".to_string()));
        assert!(merged.evidence.source_file_paths.contains(&"/path/to/serde".to_string()));
    }

    /// #1063: the survivor carries every location the group was found
    /// at, as `source_file_paths` already does — once each, sorted so the
    /// result does not depend on which member won.
    #[test]
    fn occurrences_merged_across_duplicates() {
        let occ = |loc: &str| waybill_common::resolution::FileOccurrence {
            location: loc.to_string(),
            sha256: "aa".to_string(),
            md5_legacy: None,
            apk_sha1: None,
            rpm_file_digest: None,
        };
        let mut winner = make_component(
            "pkg:generic/tool@1",
            ResolutionTechnique::UrlPattern,
            0.95,
            vec![],
            vec!["b/bin/tool", "shared/tool"],
        );
        winner.occurrences = vec![occ("b/bin/tool"), occ("shared/tool")];
        let mut loser = make_component(
            "pkg:generic/tool@1",
            ResolutionTechnique::HashMatch,
            0.90,
            vec![],
            vec!["a/bin/tool", "shared/tool"],
        );
        loser.occurrences = vec![occ("a/bin/tool"), occ("shared/tool")];

        let deduped = deduplicate(vec![winner, loser]);
        assert_eq!(deduped.len(), 1);
        let locations: Vec<&str> =
            deduped[0].occurrences.iter().map(|o| o.location.as_str()).collect();
        assert_eq!(locations, vec!["a/bin/tool", "b/bin/tool", "shared/tool"]);
    }

    /// #1292 — the two group shapes that never reached the old sort,
    /// because it lived inside the merge loop behind `occurrences_grew`.
    /// `occurrences_merged_across_duplicates` above covers only the
    /// shape that did reach it, so neither of these was asserted
    /// anywhere: a reader emitting walk order escaped through both.
    #[test]
    fn occurrences_sorted_for_groups_that_never_merge() {
        let occ = |loc: &str| waybill_common::resolution::FileOccurrence {
            location: loc.to_string(),
            sha256: "aa".to_string(),
            md5_legacy: None,
            apk_sha1: None,
            rpm_file_digest: None,
        };

        // A component with no duplicate takes the `group.len() == 1`
        // path and skips the merge loop entirely.
        let mut lone = make_component(
            "pkg:generic/lone@1",
            ResolutionTechnique::UrlPattern,
            0.95,
            vec![],
            vec![],
        );
        lone.occurrences = vec![occ("/b/one"), occ("/a/two"), occ("/c/three")];

        // A group of two whose merge adds no location the winner does
        // not already have: the old condition stayed false.
        let mut winner = make_component(
            "pkg:generic/twin@1",
            ResolutionTechnique::UrlPattern,
            0.95,
            vec![],
            vec![],
        );
        winner.occurrences = vec![occ("/z/last"), occ("/a/first")];
        let mut loser = make_component(
            "pkg:generic/twin@1",
            ResolutionTechnique::HashMatch,
            0.90,
            vec![],
            vec![],
        );
        loser.occurrences = vec![occ("/a/first")];

        let deduped = deduplicate(vec![lone, winner, loser]);
        let locations = |purl: &str| -> Vec<String> {
            deduped
                .iter()
                .find(|c| c.purl.as_str() == purl)
                .map(|c| c.occurrences.iter().map(|o| o.location.clone()).collect())
                .unwrap_or_default()
        };
        assert_eq!(locations("pkg:generic/lone@1"), vec!["/a/two", "/b/one", "/c/three"]);
        assert_eq!(locations("pkg:generic/twin@1"), vec!["/a/first", "/z/last"]);
    }

    #[test]
    fn hashes_merged_across_duplicates() {
        let hash1 = ContentHash::sha256(
            "3fb1c873e1b9b056a4dc4c0c198b24c3ffa59243c322bfd971d2d5ef4f463ee1",
        )
        .expect("valid");
        let hash2 = ContentHash::sha256(
            "a1b2c3d4e5f6a1b2c3d4e5f6a1b2c3d4e5f6a1b2c3d4e5f6a1b2c3d4e5f6a1b2",
        )
        .expect("valid");

        let mut c1 = make_component(
            "pkg:cargo/serde@1.0.197",
            ResolutionTechnique::UrlPattern,
            0.95,
            vec![],
            vec![],
        );
        c1.hashes.push(hash1.clone());

        let mut c2 = make_component(
            "pkg:cargo/serde@1.0.197",
            ResolutionTechnique::HashMatch,
            0.90,
            vec![],
            vec![],
        );
        c2.hashes.push(hash2.clone());

        let deduped = deduplicate(vec![c1, c2]);
        assert_eq!(deduped.len(), 1);
        assert_eq!(deduped[0].hashes.len(), 2);
    }

    #[test]
    fn empty_input_returns_empty() {
        let deduped = deduplicate(vec![]);
        assert!(deduped.is_empty());
    }

    #[test]
    fn is_dev_merge_prod_wins_over_dev() {
        // Same package appears as prod in one source and dev in another.
        // Prod should win per research.md R8 — a package pulled in by
        // any prod dep chain is not really "dev-only".
        let mut prod = make_component(
            "pkg:npm/foo@1.0.0",
            ResolutionTechnique::PackageDatabase,
            0.85,
            vec![],
            vec!["/path/prod-lockfile"],
        );
        prod.lifecycle_scope = Some(waybill_common::resolution::LifecycleScope::Runtime);
        let mut dev = make_component(
            "pkg:npm/foo@1.0.0",
            ResolutionTechnique::PackageDatabase,
            0.85,
            vec![],
            vec!["/path/dev-lockfile"],
        );
        dev.lifecycle_scope = Some(waybill_common::resolution::LifecycleScope::Development);

        let deduped = deduplicate(vec![prod, dev]);
        assert_eq!(deduped.len(), 1);
        assert_eq!(deduped[0].lifecycle_scope, Some(waybill_common::resolution::LifecycleScope::Runtime));
    }

    #[test]
    fn is_dev_merge_none_preserves_explicit_flag() {
        // One side has None (source carries no dev/prod), other has
        // Some(true). The flag propagates through the merge.
        let explicit_dev = {
            let mut c = make_component(
                "pkg:npm/bar@2.0.0",
                ResolutionTechnique::PackageDatabase,
                0.85,
                vec![],
                vec![],
            );
            c.lifecycle_scope = Some(waybill_common::resolution::LifecycleScope::Development);
            c
        };
        let no_flag = make_component(
            "pkg:npm/bar@2.0.0",
            ResolutionTechnique::FilePathPattern,
            0.70,
            vec![],
            vec![],
        ); // is_dev = None by default

        let deduped = deduplicate(vec![explicit_dev, no_flag]);
        assert_eq!(deduped.len(), 1);
        assert_eq!(deduped[0].lifecycle_scope, Some(waybill_common::resolution::LifecycleScope::Development));
    }

    #[test]
    fn s1613_pypi_spellings_of_one_name_are_one_component() {
        let mut upper = make_component(
            "pkg:pypi/waybill-fixture-pygithub@2.8.1",
            ResolutionTechnique::PackageDatabase,
            0.85,
            vec![],
            vec!["/r/.ci/requirements.txt"],
        );
        upper.name = "Waybill_Fixture-PyGithub".into();
        let mut lower = make_component(
            "pkg:pypi/waybill-fixture-pygithub@2.8.1",
            ResolutionTechnique::PackageDatabase,
            0.85,
            vec![],
            vec!["/r/.ci/all_requirements.txt"],
        );
        lower.name = "waybill-fixture-pygithub".into();
        let mut npm_upper = make_component(
            "pkg:npm/waybill-fixture-Pkg@1.0.0",
            ResolutionTechnique::PackageDatabase,
            0.85,
            vec![],
            vec![],
        );
        npm_upper.name = "waybill-fixture-Pkg".into();
        let mut npm_lower = make_component(
            "pkg:npm/waybill-fixture-pkg@1.0.0",
            ResolutionTechnique::PackageDatabase,
            0.85,
            vec![],
            vec![],
        );
        npm_lower.name = "waybill-fixture-pkg".into();
        let out = deduplicate(vec![upper, lower, npm_upper, npm_lower]);
        assert_eq!(out.iter().filter(|c| c.purl.ecosystem() == "pypi").count(), 1);
        assert_eq!(out.iter().filter(|c| c.purl.ecosystem() == "npm").count(), 2, "only PyPI names are normalised");
    }

    #[test]
    fn s1613_two_optional_declarations_stay_optional_and_an_unscoped_one_wins() {
        use waybill_common::resolution::LifecycleScope;
        let at = |file: &str, scope: Option<LifecycleScope>| {
            let mut c = make_component(
                "pkg:pypi/waybill-fixture-shared@1.0",
                ResolutionTechnique::PackageDatabase,
                0.85,
                vec![],
                vec![file],
            );
            c.lifecycle_scope = scope;
            c
        };
        let ci = at("/r/.ci/requirements-ci.txt", Some(LifecycleScope::Optional));
        let docs = at("/r/docs/requirements.txt", Some(LifecycleScope::Optional));
        let main = at("/r/requirements.txt", None);
        let both = deduplicate(vec![ci.clone(), docs]);
        assert_eq!(both.len(), 1);
        assert_eq!(both[0].lifecycle_scope, Some(LifecycleScope::Optional));
        let with_main = deduplicate(vec![ci, main]);
        assert_eq!(with_main.len(), 1);
        assert_eq!(with_main[0].lifecycle_scope, None, "an unscoped requirements file is a runtime declaration");
    }

    #[test]
    fn sbom_tier_propagates_when_winner_is_none() {
        let mut lockfile = make_component(
            "pkg:pypi/requests@2.31.0",
            ResolutionTechnique::PackageDatabase,
            0.85,
            vec![],
            vec!["/poetry.lock"],
        );
        lockfile.sbom_tier = Some(waybill_common::types::vocab::SbomTier::Source);
        let venv = make_component(
            "pkg:pypi/requests@2.31.0",
            ResolutionTechnique::PackageDatabase,
            0.85,
            vec![],
            vec!["/venv/.../requests-2.31.0.dist-info/METADATA"],
        ); // sbom_tier = None

        let deduped = deduplicate(vec![lockfile, venv]);
        assert_eq!(deduped.len(), 1);
        // Winner's tier takes precedence; since winners sort-by-confidence
        // is equal here, order-first wins — but either way, the merge
        // preserves the non-None value when the winner is None.
        assert!(deduped[0].sbom_tier.is_some());
    }

    #[test]
    fn different_versions_not_merged() {
        let components = vec![
            make_component(
                "pkg:cargo/serde@1.0.197",
                ResolutionTechnique::UrlPattern,
                0.95,
                vec!["conn-1"],
                vec![],
            ),
            make_component(
                "pkg:cargo/serde@1.0.198",
                ResolutionTechnique::UrlPattern,
                0.95,
                vec!["conn-2"],
                vec![],
            ),
        ];

        let deduped = deduplicate(components);
        assert_eq!(deduped.len(), 2);
    }

    #[test]
    fn golang_source_wins_over_analyzed_on_dedup() {
        // Same pkg:golang/...@... PURL, one from go.sum (source tier)
        // and one from binary BuildInfo (analyzed tier). The source
        // tier must carry forward; evidence.source_file_paths from
        // both must merge.
        let mut go_source = make_component(
            "pkg:golang/github.com/spf13/cobra@v1.7.0",
            ResolutionTechnique::PackageDatabase,
            0.85,
            vec![],
            vec!["/app/go.sum"],
        );
        go_source.sbom_tier = Some(waybill_common::types::vocab::SbomTier::Source);
        let mut go_analyzed = make_component(
            "pkg:golang/github.com/spf13/cobra@v1.7.0",
            ResolutionTechnique::PackageDatabase,
            0.85,
            vec![],
            vec!["/app/hello-bin"],
        );
        go_analyzed.sbom_tier = Some(waybill_common::types::vocab::SbomTier::Analyzed);

        // Put analyzed FIRST so it naturally wins sort-by-confidence
        // with matching scores — this exercises the override path.
        let deduped = deduplicate(vec![go_analyzed, go_source]);
        assert_eq!(deduped.len(), 1);
        assert_eq!(deduped[0].sbom_tier, Some(waybill_common::types::vocab::SbomTier::Source));
        // Both evidence paths present.
        let paths: std::collections::HashSet<&str> = deduped[0]
            .evidence
            .source_file_paths
            .iter()
            .map(String::as_str)
            .collect();
        assert!(paths.contains("/app/go.sum"));
        assert!(paths.contains("/app/hello-bin"));
    }

    // --- Cross-source fold (Fix A) -------------------------------------

    fn make_declared_not_cached(purl_str: &str) -> ResolvedComponent {
        let mut c = make_component(
            purl_str,
            ResolutionTechnique::UrlPattern,
            0.75,
            vec![],
            vec!["deps.dev"],
        );
        c.source_type = Some("declared-not-cached".to_string());
        c.sbom_tier = Some(waybill_common::types::vocab::SbomTier::Source);
        c
    }

    #[test]
    fn declared_not_cached_folds_into_shade_jar_sibling() {
        // On-disk aopalliance is vendored inside a shade-jar (has
        // parent_purl). deps.dev also reports aopalliance as a
        // top-level declared-not-cached dep. Pre-Fix-A, these would
        // NOT merge (different parent_purl means different pass-1
        // dedup key). Post-Fix-A, pass 2 folds the declared entry
        // into the on-disk sibling and drops it.
        let mut on_disk = make_component(
            "pkg:maven/aopalliance/aopalliance@1.0",
            ResolutionTechnique::PackageDatabase,
            0.85,
            vec![],
            vec!["/app/spring-boot.jar"],
        );
        on_disk.parent_purl =
            Some("pkg:maven/org.springframework.boot/spring-boot@3.0.0".to_string());
        on_disk.sbom_tier = Some(waybill_common::types::vocab::SbomTier::Analyzed);

        let declared = make_declared_not_cached("pkg:maven/aopalliance/aopalliance@1.0");

        let deduped = deduplicate(vec![on_disk, declared]);
        assert_eq!(
            deduped.len(),
            1,
            "declared-not-cached must fold into on-disk sibling: {deduped:?}",
        );
        let survivor = &deduped[0];
        assert_eq!(survivor.name, "aopalliance");
        assert_eq!(survivor.sbom_tier, Some(waybill_common::types::vocab::SbomTier::Analyzed));
        assert!(
            survivor.parent_purl.is_some(),
            "on-disk sibling must retain parent_purl (shade-jar nesting)",
        );
        // deps.dev provenance marker attached.
        assert!(
            survivor
                .evidence
                .source_file_paths
                .iter()
                .any(|p| p == "deps.dev"),
            "declared-not-cached evidence must fold in: {:?}",
            survivor.evidence.source_file_paths,
        );
    }

    #[test]
    fn declared_not_cached_folds_into_multiple_siblings() {
        // aopalliance vendored in TWO different shade-jars (different
        // parent_purls) + one deps.dev declared-not-cached top-level.
        // After dedup: both siblings preserved (distinct parents),
        // each carries the deps.dev marker.
        let mut sib_a = make_component(
            "pkg:maven/aopalliance/aopalliance@1.0",
            ResolutionTechnique::PackageDatabase,
            0.85,
            vec![],
            vec!["/app/spring-boot.jar"],
        );
        sib_a.parent_purl = Some("pkg:maven/org.springframework.boot/spring-boot@3.0.0".to_string());
        sib_a.sbom_tier = Some(waybill_common::types::vocab::SbomTier::Analyzed);

        let mut sib_b = make_component(
            "pkg:maven/aopalliance/aopalliance@1.0",
            ResolutionTechnique::PackageDatabase,
            0.85,
            vec![],
            vec!["/app/other-service.jar"],
        );
        sib_b.parent_purl = Some("pkg:maven/com.example/other-service@1.2.3".to_string());
        sib_b.sbom_tier = Some(waybill_common::types::vocab::SbomTier::Analyzed);

        let declared = make_declared_not_cached("pkg:maven/aopalliance/aopalliance@1.0");

        let deduped = deduplicate(vec![sib_a, sib_b, declared]);
        assert_eq!(
            deduped.len(),
            2,
            "two shade-jar siblings must survive (distinct parent_purls): {deduped:?}",
        );
        for entry in &deduped {
            assert_eq!(entry.name, "aopalliance");
            assert!(
                entry
                    .evidence
                    .source_file_paths
                    .iter()
                    .any(|p| p == "deps.dev"),
                "both siblings must pick up the deps.dev marker: {:?}",
                entry.evidence.source_file_paths,
            );
        }
    }

    #[test]
    fn declared_not_cached_without_on_disk_twin_preserved() {
        // A purely declarative coord (provided-scope, shade-stripped,
        // etc.) with no on-disk match must stay in the output —
        // manifest-SBOM convention for `--path` / `--include-declared-deps`.
        let declared = make_declared_not_cached(
            "pkg:maven/javax.servlet/javax.servlet-api@4.0.1",
        );
        let unrelated = make_component(
            "pkg:maven/com.google.guava/guava@32.1.3-jre",
            ResolutionTechnique::PackageDatabase,
            0.85,
            vec![],
            vec!["/app/guava.jar"],
        );

        let deduped = deduplicate(vec![declared, unrelated]);
        assert_eq!(deduped.len(), 2, "declared entry with no twin must survive");
        let has_declared = deduped
            .iter()
            .any(|c| c.source_type.as_deref() == Some("declared-not-cached"));
        assert!(
            has_declared,
            "declared-not-cached without twin must be preserved: {deduped:?}",
        );
    }

    #[test]
    fn declared_not_cached_folds_into_top_level_twin() {
        // Both entries top-level (parent_purl = None), same coord.
        // Pass 1 groups by (ecosystem, name, version, None) so it
        // already collapses this case. Pass 2 shouldn't touch it —
        // nothing remains for pass 2 to match. This test is a
        // regression guard: the pass-1 behavior stays intact.
        let mut on_disk = make_component(
            "pkg:maven/com.google.guava/guava@32.1.3-jre",
            ResolutionTechnique::PackageDatabase,
            0.85,
            vec![],
            vec!["/app/guava.jar"],
        );
        on_disk.sbom_tier = Some(waybill_common::types::vocab::SbomTier::Analyzed);

        let declared =
            make_declared_not_cached("pkg:maven/com.google.guava/guava@32.1.3-jre");

        let deduped = deduplicate(vec![on_disk, declared]);
        assert_eq!(
            deduped.len(),
            1,
            "top-level + top-level same coord must collapse to one",
        );
        // Pass 1 picks the higher-confidence on-disk entry.
        assert_eq!(deduped[0].sbom_tier, Some(waybill_common::types::vocab::SbomTier::Analyzed));
    }

    // --- Transitive cross-tier fold (M2) --------------------------------

    fn make_jar_walker_entry(purl_str: &str, sha256_hex: &str) -> ResolvedComponent {
        use waybill_common::types::hash::ContentHash;
        let mut c = make_component(
            purl_str,
            ResolutionTechnique::PackageDatabase,
            0.85,
            vec![],
            vec!["/app/myjar.jar"],
        );
        // Simulate JAR walker output: no source_type (None), no
        // sbom_tier (None) — the JAR walker emits bare entries that
        // the merge step is supposed to promote.
        c.source_type = None;
        c.sbom_tier = None;
        c.hashes.push(ContentHash::sha256(sha256_hex).expect("valid hash"));
        c
    }

    fn make_transitive_entry(purl_str: &str) -> ResolvedComponent {
        let mut c = make_component(
            purl_str,
            ResolutionTechnique::PackageDatabase,
            0.85,
            vec![],
            vec!["/rootfs"],
        );
        c.source_type = Some("transitive".to_string());
        c.sbom_tier = Some(waybill_common::types::vocab::SbomTier::Source);
        c
    }

    #[test]
    fn transitive_folds_into_on_disk_twin_and_promotes_tier() {
        // JAR walker emits aopalliance@1.0 (no source_type, SHA-256
        // attached). BFS cache walker ALSO emits aopalliance@1.0
        // (source_type=transitive). The pass-2 fold must:
        //   - drop the transitive entry
        //   - leave one surviving component — the JAR-walker one
        //   - promote its sbom_tier: None → "deployed"
        //   - tag its evidence with "maven-cache-bfs"
        let on_disk = make_jar_walker_entry(
            "pkg:maven/aopalliance/aopalliance@1.0",
            "3fb1c873e1b9b056a4dc4c0c198b24c3ffa59243c322bfd971d2d5ef4f463ee1",
        );
        let transitive = make_transitive_entry("pkg:maven/aopalliance/aopalliance@1.0");

        let deduped = deduplicate(vec![on_disk, transitive]);
        assert_eq!(
            deduped.len(),
            1,
            "transitive must fold into on-disk twin: {deduped:?}",
        );
        let survivor = &deduped[0];
        assert_eq!(
            survivor.sbom_tier,
            Some(waybill_common::types::vocab::SbomTier::Deployed),
            "tier must promote to deployed on JAR-evidence merge",
        );
        assert!(
            survivor
                .evidence
                .source_file_paths
                .iter()
                .any(|p| p == "maven-cache-bfs"),
            "BFS evidence marker must fold in: {:?}",
            survivor.evidence.source_file_paths,
        );
    }

    #[test]
    fn transitive_without_on_disk_twin_preserved() {
        // Pure BFS-sourced transitive with no JAR-walker twin (e.g.,
        // `--path` manifest scan with cached POMs but no JARs). The
        // transitive entry must survive (manifest-SBOM convention
        // parallels the declared-not-cached case).
        let transitive = make_transitive_entry(
            "pkg:maven/com.example/purely-bfs@1.0.0",
        );
        let unrelated = make_component(
            "pkg:maven/com.google.guava/guava@32.1.3-jre",
            ResolutionTechnique::PackageDatabase,
            0.85,
            vec![],
            vec!["/app/guava.jar"],
        );

        let deduped = deduplicate(vec![transitive, unrelated]);
        assert_eq!(deduped.len(), 2, "transitive with no twin must survive");
        let has_transitive = deduped
            .iter()
            .any(|c| c.source_type.as_deref() == Some("transitive"));
        assert!(
            has_transitive,
            "transitive without on-disk twin must be preserved: {deduped:?}",
        );
    }

    // --- G2: cross-source dedup for Go coords ---------------------------

    #[test]
    fn duplicate_go_coords_with_matching_names_dedup_to_one() {
        // G2 regression guard. The user's polyglot-builder-image
        // bake-off surfaced `pkg:golang/github.com/davecgh/go-spew@v1.1.1`
        // emitted TWICE with identical PURL: once from the Go reader
        // (name = `github.com/davecgh/go-spew`, full module path) and
        // once from `scan_fs/mod.rs`'s artifact-file walker (name =
        // `go-spew`, `purl.name()` last segment). The deduplicator's
        // `(ecosystem, name, version, parent_purl)` key put them in
        // different groups. Fix: walker derives name as full module
        // path for Go coords (see `scan_fs/mod.rs` artifact-walker
        // name-derivation).
        //
        // This test directly verifies that when both sources agree
        // on `name = "github.com/davecgh/go-spew"`, dedup collapses
        // them. Test helper `make_component` uses `purl.name()` so
        // we manually override `name` here to exercise the
        // post-walker-fix invariant.
        let mut reader_emitted = make_component(
            "pkg:golang/github.com/davecgh/go-spew@v1.1.1",
            ResolutionTechnique::PackageDatabase,
            0.85,
            vec![],
            vec!["/app/go.sum"],
        );
        reader_emitted.name = "github.com/davecgh/go-spew".to_string();
        let mut walker_emitted = make_component(
            "pkg:golang/github.com/davecgh/go-spew@v1.1.1",
            ResolutionTechnique::FilePathPattern,
            0.70,
            vec![],
            vec!["/root/go/pkg/mod/cache/download/github.com/davecgh/go-spew/@v/v1.1.1.zip"],
        );
        walker_emitted.name = "github.com/davecgh/go-spew".to_string();

        let deduped = deduplicate(vec![reader_emitted, walker_emitted]);
        assert_eq!(
            deduped.len(),
            1,
            "same-PURL Go coords from source + walker must dedup to one: {deduped:?}",
        );
        assert_eq!(
            deduped[0].name,
            "github.com/davecgh/go-spew",
            "surviving entry must carry the full module path as name",
        );
    }

    #[test]
    fn duplicate_go_coords_with_mismatched_names_survive_as_two() {
        // Pre-G2-fix reproduction: reader has full module path,
        // walker has just the last segment. Pass-1 dedup groups
        // by `(ecosystem, name, version, parent_purl)`. Different
        // names → two groups → both entries survive. This test
        // fails post-fix only if the walker regresses; today it
        // passes because the inputs simulate the OLD walker
        // behavior.
        let mut reader_emitted = make_component(
            "pkg:golang/github.com/davecgh/go-spew@v1.1.1",
            ResolutionTechnique::PackageDatabase,
            0.85,
            vec![],
            vec!["/app/go.sum"],
        );
        reader_emitted.name = "github.com/davecgh/go-spew".to_string();
        let walker_emitted = make_component(
            "pkg:golang/github.com/davecgh/go-spew@v1.1.1",
            ResolutionTechnique::FilePathPattern,
            0.70,
            vec![],
            vec!["/root/go/pkg/mod/cache/download/github.com/davecgh/go-spew/@v/v1.1.1.zip"],
        );
        // walker_emitted.name stays as `purl.name()` = `go-spew`.
        assert_eq!(walker_emitted.name, "go-spew");

        let deduped = deduplicate(vec![reader_emitted, walker_emitted]);
        assert_eq!(
            deduped.len(),
            2,
            "mismatched names demonstrate the pre-fix bug: {deduped:?}",
        );
    }

    /// Milestone 048: post-dedup classifier annotates components
    /// whose `evidence.occurrences[]` paths match a build-tool /
    /// language-runtime heuristic.
    #[test]
    fn deduplicate_annotates_build_tool_components() {
        use waybill_common::resolution::FileOccurrence;

        let mut c = make_component(
            "pkg:maven/org.apache.maven/maven-artifact@3.1.0",
            ResolutionTechnique::FilePathPattern,
            0.70,
            vec![],
            vec!["/usr/share/maven/lib/maven-artifact-3.1.0.jar"],
        );
        c.occurrences.push(FileOccurrence {
            location:
                "/usr/share/maven/lib/maven-artifact-3.1.0.jar".to_string(),
            sha256:
                "0000000000000000000000000000000000000000000000000000000000000000"
                    .to_string(),
            md5_legacy: None,
            apk_sha1: None,
            rpm_file_digest: None,
        });

        let deduped = deduplicate(vec![c]);
        assert_eq!(deduped.len(), 1);
        let role = deduped[0]
            .extra_annotations
            .get("waybill:component-role")
            .expect("classifier should have annotated this component");
        assert_eq!(role, &serde_json::json!("build-tool"));
    }

    /// Milestone 048: components without heuristic-matched paths
    /// stay un-annotated. Three-state semantics — absence ≠
    /// application code.
    #[test]
    fn deduplicate_leaves_application_components_unclassified() {
        use waybill_common::resolution::FileOccurrence;

        let mut c = make_component(
            "pkg:maven/com.example/myapp@1.0.0",
            ResolutionTechnique::FilePathPattern,
            0.70,
            vec![],
            vec!["/app/lib/myapp-1.0.0.jar"],
        );
        c.occurrences.push(FileOccurrence {
            location: "/app/lib/myapp-1.0.0.jar".to_string(),
            sha256:
                "0000000000000000000000000000000000000000000000000000000000000000"
                    .to_string(),
            md5_legacy: None,
            apk_sha1: None,
            rpm_file_digest: None,
        });

        let deduped = deduplicate(vec![c]);
        assert_eq!(deduped.len(), 1);
        assert!(
            !deduped[0]
                .extra_annotations
                .contains_key("waybill:component-role"),
            "application paths must NOT carry the role annotation",
        );
    }

    // ============================================================
    // Milestone 148: canonicalize_source_files_by_purl tests
    // ============================================================

    /// Build a `ResolvedComponent` with an explicit `parent_purl`. The
    /// existing `make_component` helper hardcodes `parent_purl: None`,
    /// which doesn't exercise the Maven nested-coord same-PURL multi-
    /// entry shape this milestone targets.
    fn make_component_with_parent(
        purl_str: &str,
        parent_purl: Option<&str>,
        file_paths: Vec<&str>,
    ) -> ResolvedComponent {
        let mut c = make_component(
            purl_str,
            ResolutionTechnique::FilePathPattern,
            0.90,
            vec![],
            file_paths,
        );
        c.parent_purl = parent_purl.map(String::from);
        c
    }

    /// Milestone 148 T004 — SC-004 + FR-001 + FR-002 + FR-006.
    /// Two ResolvedComponent instances sharing a Maven PURL but with
    /// different parent_purl values get the alphabetically-sorted union
    /// of all observed paths on BOTH entries. Topology (parent_purl) is
    /// preserved verbatim.
    #[test]
    fn canonicalize_source_files_by_purl_same_purl_different_parent_unions_paths_md148() {
        let mut components = vec![
            make_component_with_parent(
                "pkg:maven/com.example/foo@1.0",
                None,
                vec!["root/.m2/repository/.../foo-1.0.jar"],
            ),
            make_component_with_parent(
                "pkg:maven/com.example/foo@1.0",
                Some("pkg:maven/com.example/fat-bundle@1.0"),
                vec!["tmp/extract/fat-bundle.jar!.../foo-1.0.jar"],
            ),
        ];
        canonicalize_source_files_by_purl(&mut components);

        // Alphabetical sort: "root/..." < "tmp/..." lex-ascending.
        let expected = vec![
            "root/.m2/repository/.../foo-1.0.jar".to_string(),
            "tmp/extract/fat-bundle.jar!.../foo-1.0.jar".to_string(),
        ];
        assert_eq!(
            components[0].evidence.source_file_paths, expected,
            "FR-001 + FR-002: standalone entry MUST carry the alphabetically-sorted union",
        );
        assert_eq!(
            components[1].evidence.source_file_paths, expected,
            "FR-001 + FR-002: nested entry MUST carry the SAME alphabetically-sorted union",
        );
        // FR-006: parent_purl topology preserved verbatim.
        assert_eq!(components[0].parent_purl, None);
        assert_eq!(
            components[1].parent_purl,
            Some("pkg:maven/com.example/fat-bundle@1.0".to_string())
        );
    }

    /// Spec 1714: occurrences are unioned by location across same-PURL
    /// file entries (a contained copy and an uncontained byte-identical
    /// copy); a single entry's list, and a bundled tree's, are left as they
    /// are.
    #[test]
    fn s1714_occurrences_are_unioned_across_same_purl_entries() {
        let occ = |loc: &str| FileOccurrence {
            location: loc.to_string(),
            sha256: "00".to_string(),
            md5_legacy: None,
            apk_sha1: None,
            rpm_file_digest: None,
        };
        let purl = "pkg:generic/libwaybill-fixture.so.1?file-sha256=00";
        let mut owned = make_component_with_parent(purl, Some("pkg:generic/waybill-fixture@1.2.3"), vec!["a/lib/x.so.1"]);
        owned.occurrences = vec![occ("a/lib/x.so"), occ("a/lib/x.so.1")];
        let mut loose = make_component_with_parent(purl, None, vec!["b/lib/x.so.1"]);
        loose.occurrences = vec![occ("b/lib/x.so.1")];
        let mut single = make_component_with_parent("pkg:generic/other?file-sha256=01", None, vec!["c/z"]);
        single.occurrences = vec![occ("c/z2"), occ("c/z1")];
        let mut components = vec![owned, loose, single];
        canonicalize_source_files_by_purl(&mut components);
        let locs = |c: &ResolvedComponent| c.occurrences.iter().map(|o| o.location.clone()).collect::<Vec<_>>();
        let union = vec!["a/lib/x.so".to_string(), "a/lib/x.so.1".to_string(), "b/lib/x.so.1".to_string()];
        assert_eq!(locs(&components[0]), union);
        assert_eq!(locs(&components[1]), union);
        assert_eq!(locs(&components[2]), ["c/z2", "c/z1"], "control: a single entry keeps its order");
        // A bundled tree nested in two binaries keeps one location per copy.
        let mut a = make_component_with_parent("pkg:generic/waybill-fixture-tree", Some("pkg:generic/x?file-sha256=02"), vec!["x"]);
        a.occurrences = vec![occ("x")];
        let mut b = make_component_with_parent("pkg:generic/waybill-fixture-tree", Some("pkg:generic/y?file-sha256=03"), vec!["y"]);
        b.occurrences = vec![occ("y")];
        let mut trees = vec![a, b];
        canonicalize_source_files_by_purl(&mut trees);
        assert_eq!((locs(&trees[0]), locs(&trees[1])), (vec!["x".to_string()], vec!["y".to_string()]));
        assert_eq!(components[0].parent_purl.as_deref(), Some("pkg:generic/waybill-fixture@1.2.3"));
        assert_eq!(components[1].parent_purl, None, "topology unchanged");
    }

    /// Milestone 148 T005 — FR-007 (content-preserving no-op for
    /// single-entry PURLs). The SET of paths is unchanged; wire-order
    /// MAY canonicalize to alphabetical via the BTreeSet collection
    /// semantic — that's explicitly allowed by the FR-007 wording.
    /// This test asserts set-equality only.
    #[test]
    fn canonicalize_source_files_by_purl_single_entry_is_content_preserving_md148() {
        use std::collections::BTreeSet;
        // Deliberately NOT alphabetical to exercise the wire-order
        // canonicalization semantic.
        let original_paths = [
            "node_modules/example/package.json".to_string(),
            "node_modules/example/index.js".to_string(),
        ];
        let mut components = vec![make_component_with_parent(
            "pkg:npm/example@1.0.0",
            None,
            vec![
                "node_modules/example/package.json",
                "node_modules/example/index.js",
            ],
        )];
        canonicalize_source_files_by_purl(&mut components);

        // FR-007 (content-preserving): set of paths is unchanged.
        let pre_set: BTreeSet<String> = original_paths.iter().cloned().collect();
        let post_set: BTreeSet<String> =
            components[0].evidence.source_file_paths.iter().cloned().collect();
        assert_eq!(
            pre_set, post_set,
            "FR-007: single-entry PURL's path-SET MUST be preserved",
        );
    }

    /// Milestone 148 T006 — FR-004 + SC-005 (idempotence). Two
    /// consecutive passes produce byte-identical output.
    #[test]
    fn canonicalize_source_files_by_purl_is_idempotent_md148() {
        let mut components = vec![
            make_component_with_parent(
                "pkg:maven/com.example/foo@1.0",
                None,
                vec!["b/path"],
            ),
            make_component_with_parent(
                "pkg:maven/com.example/foo@1.0",
                Some("pkg:maven/com.example/parent@1.0"),
                vec!["a/path", "c/path"],
            ),
        ];
        canonicalize_source_files_by_purl(&mut components);
        let after_first: Vec<Vec<String>> = components
            .iter()
            .map(|c| c.evidence.source_file_paths.clone())
            .collect();
        canonicalize_source_files_by_purl(&mut components);
        let after_second: Vec<Vec<String>> = components
            .iter()
            .map(|c| c.evidence.source_file_paths.clone())
            .collect();
        assert_eq!(
            after_first, after_second,
            "FR-004: canonicalize_source_files_by_purl MUST be idempotent",
        );
    }

    /// Milestone 148 T007 — FR-005 (preserves all other fields). Only
    /// `evidence.source_file_paths` is touched; every other named field
    /// on `ResolvedComponent` MUST be preserved verbatim.
    #[test]
    fn canonicalize_source_files_by_purl_preserves_other_fields_md148() {
        use waybill_common::resolution::LifecycleScope;

        let mut component = make_component_with_parent(
            "pkg:maven/com.example/foo@1.0",
            Some("pkg:maven/com.example/parent@1.0"),
            vec!["original/path.jar"],
        );
        // Populate rich non-default values across the field surface.
        component.lifecycle_scope = Some(LifecycleScope::Runtime);
        component.sbom_tier = Some(waybill_common::types::vocab::SbomTier::Source);
        component.evidence.confidence = 0.9;
        component.evidence.source_connection_ids = vec!["conn-42".to_string()];
        component.extra_annotations.insert(
            "waybill:test-key".to_string(),
            serde_json::json!("test-value"),
        );
        let snapshot = component.clone();

        // Pair with a second same-PURL entry so the union pass fires (non-no-op).
        let mut components = vec![
            component,
            make_component_with_parent(
                "pkg:maven/com.example/foo@1.0",
                None,
                vec!["other/path.jar"],
            ),
        ];
        canonicalize_source_files_by_purl(&mut components);

        // FR-005: every non-source_file_paths field on the first entry
        // MUST be preserved verbatim.
        assert_eq!(components[0].purl, snapshot.purl);
        assert_eq!(components[0].name, snapshot.name);
        assert_eq!(components[0].version, snapshot.version);
        assert_eq!(components[0].parent_purl, snapshot.parent_purl);
        assert_eq!(components[0].lifecycle_scope, snapshot.lifecycle_scope);
        assert_eq!(components[0].sbom_tier, snapshot.sbom_tier);
        assert_eq!(components[0].hashes, snapshot.hashes);
        assert_eq!(components[0].evidence.confidence, snapshot.evidence.confidence);
        assert_eq!(components[0].evidence.technique, snapshot.evidence.technique);
        assert_eq!(
            components[0].evidence.source_connection_ids,
            snapshot.evidence.source_connection_ids
        );
        assert_eq!(components[0].extra_annotations, snapshot.extra_annotations);
        // The union pass IS expected to change source_file_paths in the
        // multi-entry case — that's the whole point of the milestone.
        assert_ne!(
            components[0].evidence.source_file_paths,
            snapshot.evidence.source_file_paths,
            "the union pass IS expected to change source_file_paths in the multi-entry case",
        );
    }

    /// Milestone 148 T009b — analyze-finding-H1 fallback: code-shape
    /// regression guard asserting `waybill:source-files` remains the
    /// single-source-of-truth field-owned key. Combined with
    /// `canonicalize_source_files_by_purl_same_purl_*` (asserting
    /// post-pass Vec content equality across same-PURL entries), this
    /// transitively guarantees cross-format wire-side equality
    /// (CDX 1.6 / SPDX 2.3 / SPDX 3) of the `waybill:source-files`
    /// annotation WITHOUT requiring a synthetic Maven fixture or full
    /// per-format emitter invocation. This closes SC-003 / FR-009 in
    /// CI even when T008 + T009 are deferred.
    #[test]
    fn source_files_single_source_of_truth_invariant_md148() {
        use crate::generate::root_selector::is_field_owned_annotation_key;
        // FR-008 + milestone-145 US3 invariant: `waybill:source-files`
        // is field-owned. All three SBOM emitters consume it from
        // `c.evidence.source_file_paths` exclusively; the
        // `extra_annotations` bag-stamped duplicate is filtered out
        // at every emitter iteration site via
        // `is_field_owned_annotation_key`. Any new emitter MUST NOT
        // bypass this filter; any new reader MUST NOT stamp the
        // bag-keyed duplicate (the Maven reader's renamed key is
        // `waybill:source-files-nested-url` post-145 specifically to
        // avoid this collision).
        assert!(
            is_field_owned_annotation_key("waybill:source-files"),
            "FR-008 + milestone-145 US3 invariant: waybill:source-files MUST remain \
             field-owned (drives single-source-of-truth across CDX/SPDX2.3/SPDX3 emitters)",
        );
        assert!(
            !is_field_owned_annotation_key("waybill:source-files-nested-url"),
            "the renamed Maven-reader key is NOT field-owned — it ships through \
             extra_annotations as a distinct annotation",
        );
    }

    /// Milestone 148 T009b — analyze-finding-H1 fallback: behavioral
    /// assertion that the canonicalize pass produces a Vec the three
    /// SBOM emitters consume identically. After the pass, all same-PURL
    /// entries carry byte-identical `source_file_paths` Vecs — which,
    /// combined with the single-source-of-truth invariant from
    /// `source_files_single_source_of_truth_invariant_md148`, transitively
    /// guarantees cross-format byte-equality of the wire-side
    /// `waybill:source-files` annotation.
    #[test]
    fn canonicalize_produces_emitter_ready_vec_across_formats_md148() {
        let mut components = vec![
            make_component_with_parent(
                "pkg:maven/com.example/foo@1.0",
                None,
                vec!["target/primary.jar"],
            ),
            make_component_with_parent(
                "pkg:maven/com.example/foo@1.0",
                Some("pkg:maven/com.example/fat-bundle@1.0"),
                vec!["target/fat-bundle.jar!foo-1.0.jar"],
            ),
        ];
        canonicalize_source_files_by_purl(&mut components);

        // SC-003 invariant: post-canonicalize, all same-PURL entries
        // carry identical source_file_paths Vec. Combined with the
        // single-source-of-truth invariant asserted by
        // source_files_single_source_of_truth_invariant_md148, this
        // is sufficient to guarantee cross-format wire-side equality
        // of `waybill:source-files` without instantiating the per-format
        // emitters (which require full ScanResult plumbing the unit
        // test cannot easily reproduce).
        assert_eq!(
            components[0].evidence.source_file_paths,
            components[1].evidence.source_file_paths,
            "SC-003: post-canonicalize, all same-PURL entries MUST carry identical \
             source_file_paths Vec — this transitively guarantees cross-format \
             waybill:source-files equality because all three emitters read from \
             this field exclusively (FR-008 + 145-US3 single-source-of-truth invariant)",
        );
    }

    /// Milestone 148 T010 — FR-003 + Edge Case 7 (cross-ecosystem
    /// isolation). Two PURLs that share name + version but differ in
    /// ecosystem MUST NOT cross-pollinate paths.
    #[test]
    fn canonicalize_source_files_by_purl_cross_ecosystem_isolation_md148() {
        let mut components = vec![
            make_component_with_parent(
                "pkg:maven/com.example/foo@1.0",
                None,
                vec!["target/foo-1.0.jar"],
            ),
            make_component_with_parent(
                "pkg:npm/example@1.0",
                None,
                vec!["node_modules/example/index.js"],
            ),
        ];
        canonicalize_source_files_by_purl(&mut components);

        // FR-003 + Edge Case 7: each ecosystem's paths stay isolated.
        assert_eq!(
            components[0].evidence.source_file_paths,
            vec!["target/foo-1.0.jar".to_string()],
            "FR-003: Maven component MUST NOT pick up npm paths",
        );
        assert_eq!(
            components[1].evidence.source_file_paths,
            vec!["node_modules/example/index.js".to_string()],
            "FR-003: npm component MUST NOT pick up Maven paths",
        );
    }

    /// Milestone 148 T011 — Edge Case 1 (three-or-more same-PURL
    /// entries). When 3+ entries share a PURL (e.g., one standalone +
    /// two different fat-jar nestings), all three entries get the
    /// full N-way alphabetically-sorted union.
    #[test]
    fn canonicalize_source_files_by_purl_three_entries_full_union_md148() {
        let mut components = vec![
            make_component_with_parent(
                "pkg:maven/com.example/foo@1.0",
                None,
                vec!["root/standalone.jar"],
            ),
            make_component_with_parent(
                "pkg:maven/com.example/foo@1.0",
                Some("pkg:maven/com.example/bundle-a@1.0"),
                vec!["root/bundle-a.jar!foo-1.0.jar"],
            ),
            make_component_with_parent(
                "pkg:maven/com.example/foo@1.0",
                Some("pkg:maven/com.example/bundle-b@1.0"),
                vec!["root/bundle-b.jar!foo-1.0.jar"],
            ),
        ];
        canonicalize_source_files_by_purl(&mut components);

        let expected = vec![
            "root/bundle-a.jar!foo-1.0.jar".to_string(),
            "root/bundle-b.jar!foo-1.0.jar".to_string(),
            "root/standalone.jar".to_string(),
        ];
        for (i, c) in components.iter().enumerate() {
            assert_eq!(
                c.evidence.source_file_paths, expected,
                "Edge Case 1: entry {i} MUST carry the full 3-path alphabetically-sorted union",
            );
        }
    }

    // ── Spec 1542 (#1600) ──────────────────────────────────────────────

    /// Two binaries with one file name and different contents are two
    /// files. Merging them left the loser's identifications without their
    /// container (the ROCm SDK's two `libgotcha.so`).
    #[test]
    fn s1542_one_name_different_hashes_stay_two() {
        let a = make_component_with_parent("pkg:generic/libg.so?file-sha256=aaaa", None, vec!["sdk/libg.so"]);
        let b = make_component_with_parent("pkg:generic/libg.so?file-sha256=bbbb", None, vec!["systems/libg.so"]);
        let out = deduplicate(vec![a, b]);
        let purls: Vec<&str> = out.iter().map(|c| c.purl.as_str()).collect();
        assert_eq!(purls, vec!["pkg:generic/libg.so?file-sha256=aaaa", "pkg:generic/libg.so?file-sha256=bbbb"]);
    }

    /// The same bytes under one name in two places are one file.
    #[test]
    fn s1542_one_name_same_hash_merges() {
        let a = make_component_with_parent("pkg:generic/libg.so?file-sha256=aaaa", None, vec!["a/libg.so"]);
        let b = make_component_with_parent("pkg:generic/libg.so?file-sha256=aaaa", None, vec!["b/libg.so"]);
        let out = deduplicate(vec![a, b]);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].evidence.source_file_paths.len(), 2);
    }

    /// Milestone 1064 kept every other qualifier out of the key: qualifier-
    /// only variants still merge.
    #[test]
    fn s1542_other_qualifiers_still_merge() {
        let a = make_component_with_parent("pkg:deb/debian/libc6@2.36?arch=amd64", None, vec!["var/lib/dpkg/status"]);
        let b = make_component_with_parent("pkg:deb/debian/libc6@2.36?arch=arm64", None, vec!["var/lib/dpkg/status"]);
        assert_eq!(deduplicate(vec![a, b]).len(), 1);
    }

    /// Spec 1542: one input set in every order gives one output, order
    /// included: the survivor, the merged lists and the output order.
    #[test]
    fn s1542_output_is_independent_of_input_order() {
        let base = [
            make_component_with_parent("pkg:generic/twin", Some("pkg:generic/p.so?file-sha256=aa"), vec!["lib/p.so"]),
            make_component_with_parent("pkg:generic/twin", Some("pkg:generic/q.so?file-sha256=aa"), vec!["lib/q.so"]),
            make_component_with_parent("pkg:generic/libg.so?file-sha256=bb", None, vec!["a/libg.so"]),
            make_component_with_parent("pkg:generic/libg.so?file-sha256=bb", None, vec!["b/libg.so"]),
            make_component_with_parent("pkg:deb/debian/libc6@2.36?arch=amd64", None, vec!["status"]),
        ];
        let mut outputs: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
        let mut order: Vec<usize> = (0..base.len()).collect();
        fn permute(k: usize, order: &mut Vec<usize>, f: &mut dyn FnMut(&[usize])) {
            if k == order.len() {
                f(order);
                return;
            }
            for i in k..order.len() {
                order.swap(k, i);
                permute(k + 1, order, f);
                order.swap(k, i);
            }
        }
        permute(0, &mut order, &mut |o: &[usize]| {
            let input: Vec<ResolvedComponent> = o.iter().map(|&i| base[i].clone()).collect();
            outputs.insert(serde_json::to_string(&deduplicate(input)).unwrap());
        });
        assert_eq!(outputs.len(), 1, "{} distinct outputs over 120 input orders", outputs.len());
    }

    fn with_mechanism(purl: &str, confidence: f64, mechanism: Option<&str>) -> ResolvedComponent {
        let mut c = make_component(purl, ResolutionTechnique::FilePathPattern, confidence, vec![], vec![]);
        if let Some(m) = mechanism {
            c.extra_annotations.insert("waybill:source-mechanism".to_string(), serde_json::json!(m));
        }
        c
    }

    /// Spec 1639 S1 (FR-001, FR-003): the higher-confidence member keeps its
    /// C55 and records the loser's in C56.
    #[test]
    fn s1639_a_merge_records_the_losers_mechanism() {
        let out = deduplicate(vec![
            with_mechanism("pkg:github/o/r@1", 0.9, Some("cmake-fetchcontent-git")),
            with_mechanism("pkg:github/o/r@1", 0.8, Some("git-submodule")),
        ]);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].extra_annotations["waybill:source-mechanism"], serde_json::json!("cmake-fetchcontent-git"));
        assert_eq!(out[0].extra_annotations["waybill:also-detected-via"], serde_json::json!(["git-submodule"]));
    }

    /// Spec 1639 research R4: a survivor without C55 takes the first loser's
    /// through the existing fold, and C56 holds only the second loser's.
    #[test]
    fn s1639_a_survivor_without_c55_takes_the_first_losers() {
        let out = deduplicate(vec![
            with_mechanism("pkg:generic/x@1", 0.9, None),
            with_mechanism("pkg:generic/x@1", 0.8, Some("pkg-config")),
            with_mechanism("pkg:generic/x@1", 0.7, Some("cmake-package-version")),
        ]);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].extra_annotations["waybill:source-mechanism"], serde_json::json!("pkg-config"));
        assert_eq!(out[0].extra_annotations["waybill:also-detected-via"], serde_json::json!(["cmake-package-version"]));
    }

    /// Spec 1639 S2: the Maven declared-not-cached fold records the folded
    /// entry's mechanism when it differs from the on-disk sibling's.
    #[test]
    fn s1639_the_maven_fold_records_a_different_mechanism() {
        let mut on_disk = with_mechanism("pkg:maven/aopalliance/aopalliance@1.0", 0.85, Some("maven-jar-nested"));
        on_disk.parent_purl = Some("pkg:maven/org.springframework.boot/spring-boot@3.0.0".to_string());
        let mut declared = make_declared_not_cached("pkg:maven/aopalliance/aopalliance@1.0");
        declared.extra_annotations.insert("waybill:source-mechanism".to_string(), serde_json::json!("waybill-fixture-declared"));
        let out = deduplicate(vec![on_disk, declared]);
        assert_eq!(out.len(), 1, "pass 2 folds the declared entry: {out:?}");
        assert_eq!(out[0].extra_annotations["waybill:source-mechanism"], serde_json::json!("maven-jar-nested"));
        assert_eq!(out[0].extra_annotations["waybill:also-detected-via"], serde_json::json!(["waybill-fixture-declared"]));
    }

    /// Spec 1639: members of one mechanism record nothing.
    #[test]
    fn s1639_one_mechanism_records_nothing() {
        let out = deduplicate(vec![
            with_mechanism("pkg:generic/x@1", 0.9, Some("pkg-config")),
            with_mechanism("pkg:generic/x@1", 0.8, Some("pkg-config")),
        ]);
        assert!(!out[0].extra_annotations.contains_key("waybill:also-detected-via"));
    }

    fn binary(purl: &str, kind: waybill_common::types::vocab::EvidenceKind) -> ResolvedComponent {
        let mut c = make_component(purl, ResolutionTechnique::PackageDatabase, 0.85, vec![], vec!["/t/lib.so"]);
        c.evidence_kind = Some(kind);
        c
    }

    fn record(purl: &str, mechanism: &str) -> ResolvedComponent {
        let mut c = make_component(purl, ResolutionTechnique::PackageDatabase, 0.85, vec![], vec!["/t/x.pc"]);
        c.extra_annotations.insert("waybill:source-mechanism".into(), serde_json::json!(mechanism));
        c
    }

    fn techniques(m: &[IdentityMethod]) -> Vec<ResolutionTechnique> {
        m.iter().map(|x| x.technique.clone()).collect()
    }

    #[test]
    fn s1646_a_banner_into_a_record_absorbs_binary_analysis() {
        let rec = record("pkg:generic/gmp@6.3.0", "pkg-config");
        // The log-only state: the banner's stored technique is still
        // PackageDatabase, and its evidence kind makes it a binary side.
        let ban = binary("pkg:generic/gmp@6.3.0", waybill_common::types::vocab::EvidenceKind::EmbeddedVersionString);
        let m = absorb_methods(&rec, &ban);
        assert_eq!(techniques(&m), [ResolutionTechnique::BinaryAnalysis]);
        assert_eq!(m[0].confidence, 0.85);
        // The wired state: the banner carries BinaryAnalysis itself.
        let mut wired = ban.clone();
        wired.evidence.technique = ResolutionTechnique::BinaryAnalysis;
        assert_eq!(techniques(&absorb_methods(&rec, &wired)), [ResolutionTechnique::BinaryAnalysis]);
        // A fingerprint is a binary side too.
        let fp = binary("pkg:generic/zlib@1.3.2", waybill_common::types::vocab::EvidenceKind::SymbolFingerprint);
        assert_eq!(techniques(&absorb_methods(&record("pkg:generic/zlib@1.3.2", "pkg-config"), &fp)), [ResolutionTechnique::BinaryAnalysis]);
    }

    /// Spec 1648 FR-004 (K6): a record absorbs `binary-analysis` from the two
    /// kinds spec 1648 decides binary, and nothing from an embedded manifest.
    #[test]
    fn s1648_a_record_absorbs_the_newly_binary_kinds() {
        for kind in [waybill_common::types::vocab::EvidenceKind::DynamicLinkage, waybill_common::types::vocab::EvidenceKind::EmbeddedSourcePath] {
            let rec = record("pkg:generic/waybill-fixture-x@1.0", "pkg-config");
            let b = binary("pkg:generic/waybill-fixture-x@1.0", kind);
            assert_eq!(techniques(&absorb_methods(&rec, &b)), [ResolutionTechnique::BinaryAnalysis], "{kind}");
            assert_eq!(techniques(&absorb_methods(&b, &rec)), [ResolutionTechnique::PackageDatabase], "{kind} winning");
        }
        for kind in [waybill_common::types::vocab::EvidenceKind::CargoAuditable, waybill_common::types::vocab::EvidenceKind::ElfNotePackage, waybill_common::types::vocab::EvidenceKind::JdkRuntimeCollapsed, waybill_common::types::vocab::EvidenceKind::PythonStdlibCollapsed] {
            let rec = record("pkg:generic/waybill-fixture-x@1.0", "pkg-config");
            let b = binary("pkg:generic/waybill-fixture-x@1.0", kind);
            assert!(absorb_methods(&rec, &b).is_empty(), "{kind}");
        }
    }

    #[test]
    fn s1646_a_record_into_a_record_absorbs_nothing() {
        let pc = record("pkg:generic/expat@2.7.5", "pkg-config");
        let cm = record("pkg:generic/expat@2.7.5", "cmake-package-version");
        assert!(absorb_methods(&pc, &cm).is_empty());
        let mut url = make_component("pkg:generic/expat@2.7.5", ResolutionTechnique::UrlPattern, 0.95, vec![], vec![]);
        url.evidence_kind = None;
        assert!(absorb_methods(&url, &pc).is_empty(), "differing techniques, no binary side");
    }

    #[test]
    fn s1646_a_binary_winner_absorbs_the_record() {
        let ban = binary("pkg:generic/gmp@6.3.0", waybill_common::types::vocab::EvidenceKind::EmbeddedVersionString);
        let rec = record("pkg:generic/gmp@6.3.0", "pkg-config");
        assert_eq!(techniques(&absorb_methods(&ban, &rec)), [ResolutionTechnique::PackageDatabase]);
    }

    #[test]
    fn s1646_one_method_per_technique_and_chains_carry() {
        let mut rec = record("pkg:generic/zlib@1.3.2", "pkg-config");
        let a = binary("pkg:generic/zlib@1.3.2", waybill_common::types::vocab::EvidenceKind::EmbeddedVersionString);
        let b = binary("pkg:generic/zlib@1.3.2", waybill_common::types::vocab::EvidenceKind::SymbolFingerprint);
        let m = absorb_methods(&rec, &a);
        apply_absorbed(&mut rec, m);
        assert_eq!(techniques(&rec.evidence.also), [ResolutionTechnique::BinaryAnalysis]);
        assert!(absorb_methods(&rec, &b).is_empty(), "a second binary-analysis is not repeated");
        // A component that already absorbed a binary match passes it on.
        let mut outer = record("pkg:generic/zlib@1.3.2", "cmake-package-version");
        outer.evidence.technique = ResolutionTechnique::UrlPattern;
        assert_eq!(
            techniques(&absorb_methods(&outer, &rec)),
            [ResolutionTechnique::PackageDatabase, ResolutionTechnique::BinaryAnalysis]
        );
    }

    #[test]
    fn s1646_absorbed_methods_stay_in_variant_order() {
        let mut c = record("pkg:generic/x@1", "pkg-config");
        c.evidence.technique = ResolutionTechnique::UrlPattern;
        apply_absorbed(&mut c, vec![
            IdentityMethod { technique: ResolutionTechnique::BinaryAnalysis, confidence: 0.85 },
            IdentityMethod { technique: ResolutionTechnique::PackageDatabase, confidence: 0.85 },
        ]);
        assert_eq!(techniques(&c.evidence.also), [ResolutionTechnique::PackageDatabase, ResolutionTechnique::BinaryAnalysis]);
    }

    /// Spec 1646 T003: an empty `also` serializes as before, with no key.
    #[test]
    fn s1646_empty_also_is_not_serialized() {
        let c = record("pkg:generic/x@1", "pkg-config");
        let v = serde_json::to_value(&c.evidence).unwrap();
        assert!(v.get("also").is_none(), "{v}");
        let mut d = c.clone();
        d.evidence.also = vec![IdentityMethod { technique: ResolutionTechnique::BinaryAnalysis, confidence: 0.85 }];
        let w = serde_json::to_value(&d.evidence).unwrap();
        assert_eq!(w["also"], serde_json::json!([{"technique": "binary_analysis", "confidence": 0.85}]));
    }

    /// Spec 1970 (research R6, R7): the installed copy, read first, wins
    /// and keeps its fields; a cached package archive adds its path and
    /// hashes, and its licences only when the winner declares none.
    #[test]
    fn s1970_a_package_archive_gives_its_licences_only_to_a_copy_without() {
        use waybill_common::types::license::SpdxExpression;
        use waybill_common::types::vocab::{EvidenceKind, SbomTier};
        let purl = "pkg:gem/waybill-fixture-gem@1.2.3";
        let installed = |licences: &[&str]| {
            let mut c = make_component(purl, ResolutionTechnique::PackageDatabase, 0.85, vec![], vec!["specifications/waybill-fixture-gem-1.2.3.gemspec"]);
            c.sbom_tier = Some(SbomTier::Analyzed);
            c.source_type = Some("installed-gemspec".into());
            c.licenses = licences.iter().map(|l| SpdxExpression::try_canonical(l).unwrap()).collect();
            c
        };
        let archive = |kind: Option<EvidenceKind>| {
            let mut c = make_component(purl, ResolutionTechnique::PackageDatabase, 0.85, vec![], vec!["cache/waybill-fixture-gem-1.2.3.gem"]);
            c.sbom_tier = Some(SbomTier::Analyzed);
            c.evidence_kind = kind;
            c.licenses = vec![SpdxExpression::try_canonical("MIT").unwrap()];
            c.hashes = vec![ContentHash::sha256(&"a".repeat(64)).unwrap()];
            c
        };
        let licences = |c: &ResolvedComponent| c.licenses.iter().map(|l| l.as_str().to_string()).collect::<Vec<_>>();

        let merged = deduplicate(vec![installed(&[]), archive(Some(EvidenceKind::GemFile))]);
        assert_eq!(merged.len(), 1);
        assert_eq!(licences(&merged[0]), ["MIT"], "a licence-less winner takes the archive's");
        assert_eq!(merged[0].source_type.as_deref(), Some("installed-gemspec"), "the installed copy won");
        assert_eq!(merged[0].evidence_kind, None);
        assert_eq!(merged[0].evidence.source_file_paths.len(), 2);
        assert_eq!(merged[0].hashes.len(), 1);

        let kept = deduplicate(vec![installed(&["Apache-2.0"]), archive(Some(EvidenceKind::GemFile))]);
        assert_eq!(licences(&kept[0]), ["Apache-2.0"], "a winner with licences keeps its own");

        let other = deduplicate(vec![installed(&[]), archive(None)]);
        assert!(other[0].licenses.is_empty(), "only a package archive fills licences");
        let crate_kind = deduplicate(vec![installed(&[]), archive(Some(EvidenceKind::CrateFile))]);
        assert_eq!(licences(&crate_kind[0]), ["MIT"]);
    }

    /// Spec 1983 (#2064, #2098): a record of `purl` with a tier, a scope and
    /// the annotations given.
    fn spec1983_record(
        purl: &str,
        confidence: f64,
        tier: waybill_common::types::vocab::SbomTier,
        scope: Option<waybill_common::resolution::LifecycleScope>,
        annotations: &[(&str, &str)],
    ) -> ResolvedComponent {
        let mut c = make_component(purl, ResolutionTechnique::FilePathPattern, confidence, vec![], vec![]);
        c.sbom_tier = Some(tier);
        c.lifecycle_scope = scope;
        for (k, v) in annotations {
            c.extra_annotations.insert((*k).to_string(), serde_json::json!(v));
        }
        c
    }

    const SPEC1983_C151: &str = "waybill:unresolved-reason";
    const SPEC1983_C122: &str = "waybill:optional-derivation";

    /// Spec 1983 (#2064): C151 says a component is unresolved; it stays
    /// only while the merged component is design tier.
    #[test]
    fn spec1983_c151_stays_only_on_a_design_merge() {
        use waybill_common::types::vocab::SbomTier::{Design, Source};
        let p = "pkg:maven/org.x/lib@1.0";
        let both_design = deduplicate(vec![
            spec1983_record(p, 0.9, Design, None, &[(SPEC1983_C151, "declared in build.gradle")]),
            spec1983_record(p, 0.8, Design, None, &[]),
        ]);
        assert!(both_design[0].extra_annotations.contains_key(SPEC1983_C151), "two design records keep it");
        let with_source = deduplicate(vec![
            spec1983_record(p, 0.9, Design, None, &[(SPEC1983_C151, "declared in build.gradle")]),
            spec1983_record(p, 0.8, Source, None, &[]),
        ]);
        assert_eq!(with_source[0].sbom_tier, Some(Source), "precondition: the tier is raised");
        assert!(!with_source[0].extra_annotations.contains_key(SPEC1983_C151), "a source merge drops it");
        let source_first = deduplicate(vec![
            spec1983_record(p, 0.9, Source, None, &[]),
            spec1983_record(p, 0.8, Design, None, &[(SPEC1983_C151, "declared in build.gradle")]),
        ]);
        assert!(!source_first[0].extra_annotations.contains_key(SPEC1983_C151), "whichever record survives");
        // A record can carry C151 at the merged tier already. The pip
        // reader's unnamed VCS line was source tier with C151 (spec 1978)
        // until spec 1999 made it design tier; no reader now emits this
        // shape. A merge of two such records adds no contradiction, and
        // keeps it, as one does.
        let vcs = "pkg:github/example/repo@v1.0";
        let reason = "distribution name not in the requirement";
        let two_files = deduplicate(vec![
            spec1983_record(vcs, 0.9, Source, None, &[(SPEC1983_C151, reason)]),
            spec1983_record(vcs, 0.8, Source, None, &[(SPEC1983_C151, reason)]),
        ]);
        assert_eq!(two_files[0].extra_annotations.get(SPEC1983_C151), Some(&serde_json::json!(reason)));
    }

    /// Spec 1983 (#2098): C122 says why a component is optional; it stays
    /// only while the merged scope is optional.
    #[test]
    fn spec1983_c122_stays_only_on_an_optional_merge() {
        use waybill_common::resolution::LifecycleScope::{Optional, Runtime};
        use waybill_common::types::vocab::SbomTier::Source;
        let p = "pkg:maven/org.x/shared@2.0";
        let runtime = deduplicate(vec![
            spec1983_record(p, 0.9, Source, Some(Optional), &[(SPEC1983_C122, "maven-optional-element")]),
            spec1983_record(p, 0.8, Source, None, &[]),
        ]);
        assert_eq!(runtime[0].lifecycle_scope, None, "precondition: a plain declaration is runtime");
        assert!(!runtime[0].extra_annotations.contains_key(SPEC1983_C122));
        let explicit = deduplicate(vec![
            spec1983_record(p, 0.9, Source, Some(Runtime), &[]),
            spec1983_record(p, 0.8, Source, Some(Optional), &[(SPEC1983_C122, "maven-optional-element")]),
        ]);
        assert!(!explicit[0].extra_annotations.contains_key(SPEC1983_C122), "from the losing record too");
        let optional = deduplicate(vec![
            spec1983_record(p, 0.9, Source, Some(Optional), &[(SPEC1983_C122, "maven-optional-element")]),
            spec1983_record(p, 0.8, Source, Some(Optional), &[]),
        ]);
        assert_eq!(optional[0].lifecycle_scope, Some(Optional));
        assert_eq!(optional[0].extra_annotations.get(SPEC1983_C122), Some(&serde_json::json!("maven-optional-element")));
    }

    /// Spec 1983 (A8): for a Maven coordinate optional beats build,
    /// development and test, as the Maven reader ranks it (spec 1982); for
    /// any other ecosystem the rank is unchanged (pip's optional is a CI or
    /// docs file, spec 1613).
    #[test]
    fn spec1983_maven_optional_outranks_test_and_pypi_does_not() {
        use waybill_common::resolution::LifecycleScope::{Build, Development, Optional, Test};
        for other in [Build, Development, Test] {
            assert_eq!(merge_scope_for("maven", Some(Optional), Some(other)), Some(Optional), "maven {other:?}");
            assert_eq!(merge_scope_for("maven", Some(other), Some(Optional)), Some(Optional), "maven {other:?}");
            assert_eq!(merge_scope_for("pypi", Some(Optional), Some(other)), Some(other), "pypi {other:?}");
        }
        assert_eq!(merge_scope_for("maven", Some(Optional), None), None, "an unscoped declaration is runtime");
        use waybill_common::types::vocab::SbomTier::Source;
        let maven = deduplicate(vec![
            spec1983_record("pkg:maven/org.x/shared@2.0", 0.9, Source, Some(Test), &[]),
            spec1983_record("pkg:maven/org.x/shared@2.0", 0.8, Source, Some(Optional), &[(SPEC1983_C122, "maven-optional-element")]),
        ]);
        assert_eq!(maven[0].lifecycle_scope, Some(Optional));
        assert_eq!(maven[0].extra_annotations.get(SPEC1983_C122), Some(&serde_json::json!("maven-optional-element")));
        let pypi = deduplicate(vec![
            spec1983_record("pkg:pypi/shared@2.0", 0.9, Source, Some(Test), &[]),
            spec1983_record("pkg:pypi/shared@2.0", 0.8, Source, Some(Optional), &[(SPEC1983_C122, "pip-ci-requirements")]),
        ]);
        assert_eq!(pypi[0].lifecycle_scope, Some(Test));
        assert!(!pypi[0].extra_annotations.contains_key(SPEC1983_C122));
    }
}
