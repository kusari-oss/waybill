//! Milestone 191 (issue #560) — design-tier / source-tier reconciliation.
//! Milestone 199 (issue #564 + #565) — always-array shape for the
//! declaration-provenance annotations + npm-alias resolved-identity
//! accumulation via `waybill:declared-as`.
//!
//! At emission time (after `deduplicate` runs), collapse each design-tier
//! component into its matching source-tier sibling when one exists in the
//! same workspace scope. Accumulate every design-tier match's requirement
//! range + source manifest path + (optional) npm-alias `waybill:declared-as`
//! onto the surviving source-tier component. Rewrite dep-graph edges
//! pointing at the removed design-tier component so they target the
//! survivor.
//!
//! Called from both dedup sites — `scan_fs/mod.rs:807` (post-first-dedup)
//! and `cli/scan_cmd.rs:2742` (post-second-dedup).
//!
//! # m199 wire shape
//!
//! Every reconciler-survivor with at least one design-tier match carries:
//! - `waybill:requirement-ranges` — always JSON array of range strings.
//!   N-element for N-manifest cases; duplicates preserved (range/manifest
//!   count IS provenance signal per data-model E2).
//! - `waybill:source-manifests` — always JSON array of workspace-relative
//!   manifest paths, sorted lex-ascending. Ordering 1:1 with ranges (Nth
//!   range came from Nth manifest).
//! - `waybill:declared-as` (US2) — JSON array of npm alias names, sorted
//!   lex-ascending + DEDUPED (unlike ranges/manifests: alias-count is not
//!   provenance per data-model E1). Emitted only when at least one
//!   design-tier match carried the annotation.
//!
//! The m191 singular scalars `waybill:requirement-range` /
//! `waybill:source-manifest` MUST NOT appear on reconciler survivors
//! post-m199 (FR-001).
//!
//! # Design decisions
//!
//! - Match key: `(ecosystem, canonical_name, source_manifest_dir)`.
//!   Under US2, the canonical_name is the aliased_name (resolved
//!   identity) because the design-tier component's PURL is keyed on
//!   the resolved name — so match-by-resolved-identity works naturally
//!   without a separate branch (research R3).
//! - Edge rewriting: any `Relationship.from` or `.to` matching a removed
//!   design-tier PURL is rewritten to the source-tier PURL; duplicate
//!   edges are deduped post-rewrite (unchanged from m191).

use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

use waybill_common::resolution::{Relationship, ResolvedComponent};

/// Per-survivor accumulator for the always-array declaration-provenance
/// annotations. One instance per matched source-tier survivor; populated
/// during the design-component scan then finalized + stamped as
/// `extra_annotations` once the scan completes.
#[derive(Default, Debug)]
struct ReconcilerAccumulator {
    /// Raw range strings, one per matched design-tier hit. Duplicates
    /// preserved (E2 data-model — range count IS provenance signal).
    ranges: Vec<String>,
    /// Workspace-relative manifest paths, one per matched design-tier
    /// hit. Sorted lex + reordered 1:1 with ranges at finalize time.
    manifests: Vec<String>,
    /// Spec 1999 (#1551): each matched design-tier hit, its manifest (when
    /// it carries one) with its ranges, kept together so that a hit with no
    /// manifest keeps its ranges. `ranges` and `manifests` are filled from
    /// these at finalize time.
    hits: Vec<(Option<String>, Vec<String>)>,
    /// npm alias names (E1 data-model). Deduped + sorted lex at finalize
    /// time — alias-count is not provenance.
    declared_as: BTreeSet<String>,
    /// Spec 1639 S3: each matched design-tier member's C55 and C56, recorded
    /// on the survivor at flush time.
    absorbed: Vec<std::collections::BTreeMap<String, serde_json::Value>>,
}

fn finalize_accumulator(mut acc: ReconcilerAccumulator) -> ReconcilerAccumulator {
    // Sort hits by manifest lex-ascending, ranges following (FR-003). A
    // hit without a manifest keeps its ranges (spec 1999, #1551); until
    // then a zip of manifests with ranges dropped them.
    acc.hits.sort();
    for (manifest, ranges) in std::mem::take(&mut acc.hits) {
        acc.manifests.extend(manifest);
        acc.ranges.extend(ranges);
    }
    // BTreeSet<declared_as> is already sorted + deduped by construction.
    acc
}

/// Reconcile design-tier components into matching source-tier siblings.
///
/// Returns the new component list (with reconciled design-tier entries
/// removed) and mutates `relationships` in place to rewrite any edges
/// that pointed at removed design-tier PURLs.
pub fn reconcile_design_source_tiers(
    components: Vec<ResolvedComponent>,
    relationships: &mut Vec<Relationship>,
) -> Vec<ResolvedComponent> {
    // Fast path: if there are no design-tier components, return early
    // (byte-identity guarantee for pre-m191 shapes with no design tier).
    let has_design = components
        .iter()
        .any(|c| c.sbom_tier == Some(waybill_common::types::vocab::SbomTier::Design));
    if !has_design {
        return components;
    }

    // Split into (source_or_other, design) partitions by index so we can
    // mutate the source components in place and then filter out design
    // entries at the end.
    //
    // Ecosystem + canonical name + source-manifest directory jointly
    // identify a scope-matched pair. `source_manifest_dir` is derived
    // from the design-tier component's `waybill:source-manifest`
    // annotation (typically `package.json` or `packages/foo/package.json`
    // — we take the parent directory).
    let source_index: HashMap<MatchKey, Vec<usize>> = build_source_index(&components);
    // Spec 1981 (#2069): a Pants resolve's lockfile does not sit beside the
    // `requirements.txt` that feeds it, so a requirement also matches the
    // locked package a resolve depends on directly, when exactly one does.
    let pants = pants_direct_requirements(&components, relationships);
    // Spec 1981 (FR-010): a reconciled pypi component cites both files.
    let mut pypi_files: Vec<(usize, Vec<String>)> = Vec::new();

    let mut design_indices_to_remove: Vec<usize> = Vec::new();
    let mut purl_rewrite: HashMap<String, String> = HashMap::new();
    // Milestone 199: per-survivor accumulator instead of first-wins
    // scalar transfer. Every matched design-tier contributes ITS range +
    // manifest + (optional) alias name; finalize_accumulator sorts +
    // dedups at flush time.
    let mut accumulators: HashMap<usize, ReconcilerAccumulator> = HashMap::new();

    for (design_idx, design) in components.iter().enumerate() {
        if design.sbom_tier != Some(waybill_common::types::vocab::SbomTier::Design) {
            continue;
        }
        if is_versionless_github_fetch(design) {
            continue;
        }
        let Some(key) = match_key_for(design) else {
            continue;
        };
        let matches: Vec<usize> = match source_index.get(&key) {
            Some(m) => m.clone(),
            None if key.ecosystem == "pypi" => {
                if pants.ambiguous.contains(&key.name) {
                    tracing::info!(
                        target: "waybill::resolve::reconciler",
                        name = %key.name,
                        "reconcile: a requirement direct in more than one Pants resolve is not reconciled (spec 1981)"
                    );
                    continue;
                }
                match pants.direct.get(&key.name) {
                    Some(m) => m.clone(),
                    None => continue,
                }
            }
            None => continue, // standalone design-tier — no source match; leave as-is.
        };
        // Extract the design-tier's manifest path once — used for accumulator entries.
        // Milestone 199: scalar OR array values are treated equivalently.
        let design_manifest = design
            .extra_annotations
            .get("waybill:source-manifests")
            .and_then(|v| match v {
                serde_json::Value::String(s) => Some(s.clone()),
                serde_json::Value::Array(a) => a
                    .first()
                    .and_then(|el| el.as_str())
                    .map(|s| s.to_string()),
                _ => None,
            });
        // Extract US2 declared-as (may be array from design-tier stamp
        // site or scalar for defensive-forward-compat).
        let design_declared_as: Vec<String> = design
            .extra_annotations
            .get("waybill:declared-as")
            .map(|v| match v {
                serde_json::Value::String(s) => vec![s.clone()],
                serde_json::Value::Array(a) => a
                    .iter()
                    .filter_map(|el| el.as_str().map(|s| s.to_string()))
                    .collect(),
                _ => Vec::new(),
            })
            .unwrap_or_default();
        // Reconcile: accumulate onto every matching source + record PURL rewrite.
        for &src_idx in &matches {
            if design.purl.ecosystem() == "pypi" {
                pypi_files.push((src_idx, design.evidence.source_file_paths.clone()));
            }
            let src = &components[src_idx];
            purl_rewrite.insert(
                design.purl.as_str().to_string(),
                src.purl.as_str().to_string(),
            );
            let acc = accumulators.entry(src_idx).or_default();
            // Push every requirement range from the design-tier's vec
            // (typically 1-element per design-tier; N-element only in
            // the exotic case where a reader itself aggregated ranges).
            acc.hits.push((design_manifest.clone(), design.requirement_ranges.clone()));
            for alias in &design_declared_as {
                acc.declared_as.insert(alias.clone());
            }
            acc.absorbed.push(waybill_catalog::also_detected::marks(&design.extra_annotations));
            tracing::debug!(
                target: "waybill::resolve::reconciler",
                design_purl = %design.purl.as_str(),
                source_purl = %src.purl.as_str(),
                "reconcile_design_source_tiers: matched design → source",
            );
        }
        design_indices_to_remove.push(design_idx);
    }

    // Flush accumulators onto survivors. Also strip any m191 singular
    // scalars that may have been written by earlier passes — post-m199
    // reconciler survivors MUST NOT carry `waybill:requirement-range` or
    // `waybill:source-manifest` (FR-001).
    let mut components = components;
    for (src_idx, files) in pypi_files {
        let paths = &mut components[src_idx].evidence.source_file_paths;
        for f in files {
            if !paths.contains(&f) {
                paths.push(f);
            }
        }
    }
    for (src_idx, acc) in accumulators {
        let acc = finalize_accumulator(acc);
        // Ranges and manifests are guaranteed non-empty (a survivor gets
        // an accumulator only when at least one design-tier match wrote
        // to it).
        if !acc.ranges.is_empty() {
            components[src_idx].extra_annotations.insert(
                "waybill:requirement-ranges".to_string(),
                serde_json::json!(acc.ranges),
            );
        }
        if !acc.manifests.is_empty() {
            components[src_idx].extra_annotations.insert(
                "waybill:source-manifests".to_string(),
                serde_json::json!(acc.manifests),
            );
        }
        if !acc.declared_as.is_empty() {
            let sorted: Vec<String> = acc.declared_as.into_iter().collect();
            components[src_idx]
                .extra_annotations
                .insert("waybill:declared-as".to_string(), serde_json::json!(sorted));
        }
        // Also clear the ResolvedComponent's requirement_ranges field
        // to avoid double-emission by the CDX/SPDX emitters (which read
        // the struct field). The extra_annotations bag is the m199
        // source-of-truth for reconciler survivors.
        components[src_idx].requirement_ranges.clear();
        // Spec 1639 S3. A survivor with no C55 records nothing (research R5).
        let subject = components[src_idx].purl.as_str().to_string();
        for absorbed in &acc.absorbed {
            waybill_catalog::also_detected::record("S3", &subject, &mut components[src_idx].extra_annotations, absorbed);
        }
    }

    // Rewrite edges pointing at removed design PURLs, then dedup.
    let reconciled_count = design_indices_to_remove.len();
    let mut standalone_count = 0usize;
    if !purl_rewrite.is_empty() {
        for rel in relationships.iter_mut() {
            if let Some(new_from) = purl_rewrite.get(&rel.from) {
                rel.from = new_from.clone();
            }
            if let Some(new_to) = purl_rewrite.get(&rel.to) {
                rel.to = new_to.clone();
            }
        }
        // Post-rewrite dedup of (from, to, relationship_type) triples.
        let mut seen: HashSet<(String, String, String)> = HashSet::new();
        relationships.retain(|r| {
            let key = (
                r.from.clone(),
                r.to.clone(),
                format!("{:?}", r.relationship_type),
            );
            seen.insert(key)
        });
    }

    // Remove reconciled design-tier components + count remaining
    // standalone design-tier for the summary log.
    let mut remove_set: HashSet<usize> = design_indices_to_remove.into_iter().collect();
    let filtered: Vec<ResolvedComponent> = components
        .into_iter()
        .enumerate()
        .filter_map(|(i, c)| {
            if remove_set.remove(&i) {
                None
            } else {
                if c.sbom_tier == Some(waybill_common::types::vocab::SbomTier::Design) {
                    standalone_count += 1;
                }
                Some(c)
            }
        })
        .collect();

    tracing::info!(
        target: "waybill::resolve::reconciler",
        reconciled = reconciled_count,
        standalone = standalone_count,
        "reconcile_design_source_tiers: reconciled N design-tier components into source-tier siblings; K standalone design-tier components emitted"
    );

    filtered
}

/// Spec 1638 FR-014 (research R5): a CMake fetch named after its GitHub
/// repository with its reference unresolved is never absorbed into a
/// versioned sibling, which would claim it fetches that commit. Before spec
/// 1638 no CMake design-tier fetch was `pkg:github`, so this changes nothing
/// else.
fn is_versionless_github_fetch(c: &ResolvedComponent) -> bool {
    c.purl.ecosystem() == "github"
        && matches!(
            waybill_common::types::vocab::source_mechanism(&c.extra_annotations),
            Some(waybill_common::types::vocab::SourceMechanism::CmakeFetchcontentGit | waybill_common::types::vocab::SourceMechanism::CmakeFetchcontentUrl | waybill_common::types::vocab::SourceMechanism::CmakeExternalproject)
        )
}

/// Composite match key: ecosystem + canonical name + source-manifest
/// directory. Two components with the same key are considered a
/// reconciliation candidate pair.
#[derive(Clone, Debug, Hash, PartialEq, Eq)]
struct MatchKey {
    ecosystem: String,
    // Spec 1981 (FR-003a): a Maven name is the artifactId; the group is the
    // purl namespace, and two groups' artifacts are different packages.
    namespace: Option<String>,
    name: String,
    manifest_dir: PathBuf,
}

fn build_source_index(components: &[ResolvedComponent]) -> HashMap<MatchKey, Vec<usize>> {
    let mut idx: HashMap<MatchKey, Vec<usize>> = HashMap::new();
    for (i, c) in components.iter().enumerate() {
        // "source" or "analyzed" both count as concrete-tier survivors
        // (both carry a resolved version and can absorb design-tier metadata).
        let is_source_tier = matches!(
            c.sbom_tier,
            Some(waybill_common::types::vocab::SbomTier::Source) | Some(waybill_common::types::vocab::SbomTier::Analyzed) | None
        );
        if !is_source_tier {
            continue;
        }
        if let Some(key) = match_key_for(c) {
            idx.entry(key).or_default().push(i);
        }
    }
    idx
}

/// Spec 1981: source-tier pypi components that some Pants resolve anchor
/// depends on directly, by normalised name. `direct` holds the names exactly
/// one resolve depends on; `ambiguous` those two or more do, which are never
/// reconciled: which resolve a `requirements.txt` feeds is not read.
struct PantsDirect {
    direct: HashMap<String, Vec<usize>>,
    ambiguous: std::collections::HashSet<String>,
}

fn pants_direct_requirements(components: &[ResolvedComponent], relationships: &[Relationship]) -> PantsDirect {
    let anchors: std::collections::HashSet<&str> = components
        .iter()
        .filter(|c| waybill_catalog::pants_resolve::anchor_namespace(&c.purl).is_some())
        .map(|c| c.purl.as_str())
        .collect();
    let mut by_name: HashMap<String, (std::collections::BTreeSet<&str>, Vec<usize>)> = HashMap::new();
    if !anchors.is_empty() {
        let pypi_source: HashMap<&str, usize> = components
            .iter()
            .enumerate()
            .filter(|(_, c)| {
                c.purl.ecosystem() == "pypi" && c.sbom_tier != Some(waybill_common::types::vocab::SbomTier::Design)
            })
            .map(|(i, c)| (c.purl.as_str(), i))
            .collect();
        for r in relationships.iter().filter(|r| anchors.contains(r.from.as_str())) {
            if let Some(&i) = pypi_source.get(r.to.as_str()) {
                let name = waybill_python::pip::normalize_pypi_name_for_purl(&components[i].name);
                let slot = by_name.entry(name).or_default();
                slot.0.insert(r.from.as_str());
                if !slot.1.contains(&i) {
                    slot.1.push(i);
                }
            }
        }
    }
    let mut out = PantsDirect { direct: HashMap::new(), ambiguous: Default::default() };
    for (name, (from, idx)) in by_name {
        if from.len() == 1 {
            out.direct.insert(name, idx);
        } else {
            out.ambiguous.insert(name);
        }
    }
    out
}

fn match_key_for(c: &ResolvedComponent) -> Option<MatchKey> {
    let ecosystem = c.purl.ecosystem().to_string();
    // Spec 1981: a PyPI name is matched normalised, as its purl is built.
    let name = if ecosystem == "pypi" {
        waybill_python::pip::normalize_pypi_name_for_purl(&c.name)
    } else {
        c.name.clone()
    };
    // Extract manifest directory from `waybill:source-manifest`
    // annotation. Value may be a scalar string (single-manifest case)
    // or an array (post-reconciliation case — take the first entry for
    // matching). If the annotation is absent, fall back to the
    // component's evidence.source_file_paths[0] directory.
    let manifest_dir = source_manifest_dir(c)?;
    Some(MatchKey {
        ecosystem,
        namespace: c.purl.namespace().map(str::to_string),
        name,
        manifest_dir,
    })
}

fn source_manifest_dir(c: &ResolvedComponent) -> Option<PathBuf> {
    // Milestone 199: prefer plural `waybill:source-manifests` (post-m199
    // shape). Fall back to singular `waybill:source-manifest` for legacy
    // readers that still stamp the scalar form. Both accept string OR
    // array values (defense-in-depth).
    let extract = |key: &str| -> Option<String> {
        c.extra_annotations.get(key).and_then(|v| match v {
            serde_json::Value::String(s) => Some(s.clone()),
            serde_json::Value::Array(a) => a
                .first()
                .and_then(|v| v.as_str())
                .map(|s| s.to_string()),
            _ => None,
        })
    };
    let raw = extract("waybill:source-manifests")
        .or_else(|| {
            // Fallback: pick first source-file-path.
            c.evidence.source_file_paths.first().cloned()
        })?;
    let path = Path::new(&raw);
    // Manifest path → parent directory; if the value already IS a
    // directory (rare), keep it as-is.
    path.parent()
        .map(|p| p.to_path_buf())
        .or_else(|| Some(path.to_path_buf()))
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;
    use waybill_common::resolution::{
        EnrichmentProvenance, LifecycleScope, RelationshipType, ResolutionEvidence,
        ResolutionTechnique,
    };
    use waybill_common::types::purl::Purl;
    use std::collections::BTreeMap;

    fn mk_component(
        name: &str,
        version: &str,
        purl: &str,
        sbom_tier: Option<&str>,
        manifest: Option<&str>,
        range: Option<&str>,
    ) -> ResolvedComponent {
        let mut extra = BTreeMap::new();
        if let Some(m) = manifest {
            extra.insert(
                "waybill:source-manifests".to_string(),
                serde_json::json!([m]),
            );
        }
        ResolvedComponent {
            purl: Purl::new(purl).unwrap(),
            name: name.to_string(),
            version: version.to_string(),
            supplier: None,
            licenses: Vec::new(),
            concluded_licenses: Vec::new(),
            cpes: Vec::new(),
            advisories: Vec::new(),
            evidence: ResolutionEvidence {
                technique: ResolutionTechnique::PackageDatabase,
                confidence: 0.85,
                deps_dev_match: None,
                source_connection_ids: Vec::new(),
                source_file_paths: manifest.map(|m| vec![m.to_string()]).unwrap_or_default(),
                also: Vec::new(),
            },
            hashes: Vec::new(),
            occurrences: Vec::new(),
            lifecycle_scope: Some(LifecycleScope::Runtime),
            build_inclusion: None,
            artifact_presence: None,
            scope_evidence: None,
            requirement_ranges: range.map(|r| vec![r.to_string()]).unwrap_or_default(),
            source_type: None,
            sbom_tier: sbom_tier.map(|t| t.parse().unwrap()),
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
            extra_annotations: extra,
            binary_role: None,
        }
    }

    /// Spec 1638 FR-014: a versionless GitHub CMake fetch survives beside a
    /// versioned one of the same name and directory; a generic CMake fetch
    /// still reconciles as before.
    #[test]
    fn a_versionless_github_cmake_fetch_is_never_absorbed() {
        let fetch = |purl: &str, version: &str, tier: &str| {
            let mut c = mk_component("waybill-fixture-dep", version, purl, Some(tier), Some("CMakeLists.txt"), None);
            waybill_common::types::vocab::set_source_mechanism(&mut c.extra_annotations, waybill_common::types::vocab::SourceMechanism::CmakeFetchcontentGit);
            c
        };
        let mut rels = Vec::new();
        let out = reconcile_design_source_tiers(
            vec![
                fetch("pkg:github/waybill-org/waybill-fixture-dep@v1", "v1", "source"),
                fetch("pkg:github/waybill-org/waybill-fixture-dep", "", "design"),
            ],
            &mut rels,
        );
        assert_eq!(out.len(), 2, "both survive");
        let out = reconcile_design_source_tiers(
            vec![
                fetch("pkg:generic/waybill-fixture-dep@v1", "v1", "source"),
                fetch("pkg:generic/waybill-fixture-dep", "", "design"),
            ],
            &mut rels,
        );
        assert_eq!(out.len(), 1, "a generic design-tier fetch still reconciles");
    }

    #[test]
    fn no_design_tier_is_identity() {
        let components = vec![mk_component(
            "foo",
            "1.0.0",
            "pkg:npm/foo@1.0.0",
            Some("source"),
            Some("package.json"),
            None,
        )];
        let mut rels = Vec::new();
        let out = reconcile_design_source_tiers(components.clone(), &mut rels);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].purl.as_str(), "pkg:npm/foo@1.0.0");
    }

    #[test]
    /// Spec 1981 (FR-003a): a design-tier declaration is never absorbed into
    /// a source-tier package of another namespace with the same name.
    fn spec1981_reconcile_respects_namespace() {
        let components = vec![
            mk_component("x", "", "pkg:maven/org.waybill.fixture.a/x", Some("design"), Some("pom.xml"), Some("1.x")),
            mk_component("x", "1.0", "pkg:maven/org.waybill.fixture.b/x@1.0", Some("source"), Some("pom.xml"), None),
        ];
        let mut rels = Vec::new();
        let out = reconcile_design_source_tiers(components, &mut rels);
        assert_eq!(out.len(), 2, "different namespaces must not reconcile: {:?}",
            out.iter().map(|c| c.purl.as_str()).collect::<Vec<_>>());
    }

    #[test]
    fn matching_design_and_source_reconcile_into_source() {
        let components = vec![
            mk_component(
                "commander",
                "",
                "pkg:npm/commander",
                Some("design"),
                Some("package.json"),
                Some("^11.1.0"),
            ),
            mk_component(
                "commander",
                "11.1.0",
                "pkg:npm/commander@11.1.0",
                Some("source"),
                Some("package.json"),
                None,
            ),
        ];
        let mut rels = Vec::new();
        let out = reconcile_design_source_tiers(components, &mut rels);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].purl.as_str(), "pkg:npm/commander@11.1.0");
        assert_eq!(out[0].sbom_tier, Some(waybill_common::types::vocab::SbomTier::Source));
        // Milestone 199 — always-array shape (FR-001).
        let ranges = out[0]
            .extra_annotations
            .get("waybill:requirement-ranges")
            .expect("requirement-ranges must transfer to survivor as array");
        assert_eq!(
            ranges,
            &serde_json::json!(["^11.1.0"]),
            "requirement-ranges must be 1-element array in single-manifest case"
        );
        let manifests = out[0]
            .extra_annotations
            .get("waybill:source-manifests")
            .expect("source-manifests must transfer to survivor as array");
        assert_eq!(
            manifests,
            &serde_json::json!(["package.json"]),
            "source-manifests must be 1-element array in single-manifest case"
        );
    }

    /// Spec 1999 (#1551): a design-tier hit with no `waybill:source-manifests`
    /// keeps its range; one with a manifest beside it keeps both, as before.
    #[test]
    fn s1999_a_hit_without_a_manifest_keeps_its_range() {
        let unlisted = |c: ResolvedComponent| {
            let mut c = c;
            c.extra_annotations.remove("waybill:source-manifests");
            c
        };
        let out = reconcile_design_source_tiers(
            vec![
                unlisted(mk_component("waybill-fixture-pad", "", "pkg:pypi/waybill-fixture-pad", Some("design"), Some("requirements.txt"), Some(">=1.0"))),
                unlisted(mk_component("waybill-fixture-pad", "1.2.0", "pkg:pypi/waybill-fixture-pad@1.2.0", Some("source"), Some("requirements.txt"), None)),
            ],
            &mut Vec::new(),
        );
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].extra_annotations.get("waybill:requirement-ranges"), Some(&serde_json::json!([">=1.0"])));
        assert_eq!(out[0].extra_annotations.get("waybill:source-manifests"), None);

        let out = reconcile_design_source_tiers(
            vec![
                unlisted(mk_component("commander", "", "pkg:npm/commander", Some("design"), Some("package.json"), Some("^11.0.0"))),
                mk_component("commander", "", "pkg:npm/commander", Some("design"), Some("package.json"), Some("^11.1.0")),
                mk_component("commander", "11.1.0", "pkg:npm/commander@11.1.0", Some("source"), Some("package.json"), None),
            ],
            &mut Vec::new(),
        );
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].extra_annotations.get("waybill:requirement-ranges"), Some(&serde_json::json!(["^11.0.0", "^11.1.0"])));
        assert_eq!(out[0].extra_annotations.get("waybill:source-manifests"), Some(&serde_json::json!(["package.json"])));

        // Hits are sorted (milestone 199 FR-003), whatever order they came in.
        let out = reconcile_design_source_tiers(
            vec![
                mk_component("commander", "", "pkg:npm/commander", Some("design"), Some("package.json"), Some("^11.1.0")),
                mk_component("commander", "", "pkg:npm/commander", Some("design"), Some("package.json"), Some("^11.0.0")),
                mk_component("commander", "11.1.0", "pkg:npm/commander@11.1.0", Some("source"), Some("package.json"), None),
            ],
            &mut Vec::new(),
        );
        assert_eq!(out[0].extra_annotations.get("waybill:requirement-ranges"), Some(&serde_json::json!(["^11.0.0", "^11.1.0"])));
    }

    #[test]
    fn standalone_design_tier_is_preserved() {
        let components = vec![mk_component(
            "no-match",
            "",
            "pkg:npm/no-match",
            Some("design"),
            Some("package.json"),
            Some("^1.0.0"),
        )];
        let mut rels = Vec::new();
        let out = reconcile_design_source_tiers(components, &mut rels);
        assert_eq!(out.len(), 1, "standalone design-tier must be preserved");
        assert_eq!(out[0].sbom_tier, Some(waybill_common::types::vocab::SbomTier::Design));
        assert_eq!(out[0].purl.as_str(), "pkg:npm/no-match");
    }

    #[test]
    fn edge_from_design_rewrites_to_source() {
        let components = vec![
            mk_component(
                "commander",
                "",
                "pkg:npm/commander",
                Some("design"),
                Some("package.json"),
                Some("^11.1.0"),
            ),
            mk_component(
                "commander",
                "11.1.0",
                "pkg:npm/commander@11.1.0",
                Some("source"),
                Some("package.json"),
                None,
            ),
            mk_component(
                "parent",
                "1.0.0",
                "pkg:npm/parent@1.0.0",
                Some("source"),
                Some("package.json"),
                None,
            ),
        ];
        let mut rels = vec![Relationship {
            from: "pkg:npm/parent@1.0.0".to_string(),
            to: "pkg:npm/commander".to_string(),
            relationship_type: RelationshipType::DependsOn,
            provenance: EnrichmentProvenance {
                source: "package_lock.json".to_string(),
                data_type: "dependency-edge".to_string(),
            },
        }];
        let out = reconcile_design_source_tiers(components, &mut rels);
        assert_eq!(out.len(), 2, "commander design collapses into source");
        assert_eq!(rels.len(), 1, "one edge remains");
        assert_eq!(
            rels[0].to, "pkg:npm/commander@11.1.0",
            "edge target rewritten from design PURL to source PURL"
        );
    }

    #[test]
    fn duplicate_edge_after_rewrite_is_deduped() {
        // Sibling `parent` had TWO edges pre-m191: one pointing at
        // design commander, one pointing at source commander. Post-
        // m191 both would target the source PURL; dedup collapses
        // them into one edge.
        let components = vec![
            mk_component(
                "commander",
                "",
                "pkg:npm/commander",
                Some("design"),
                Some("package.json"),
                Some("^11.1.0"),
            ),
            mk_component(
                "commander",
                "11.1.0",
                "pkg:npm/commander@11.1.0",
                Some("source"),
                Some("package.json"),
                None,
            ),
            mk_component(
                "parent",
                "1.0.0",
                "pkg:npm/parent@1.0.0",
                Some("source"),
                Some("package.json"),
                None,
            ),
        ];
        let mut rels = vec![
            Relationship {
                from: "pkg:npm/parent@1.0.0".to_string(),
                to: "pkg:npm/commander".to_string(),
                relationship_type: RelationshipType::DependsOn,
                provenance: EnrichmentProvenance {
                source: "package_lock.json".to_string(),
                data_type: "dependency-edge".to_string(),
            },
            },
            Relationship {
                from: "pkg:npm/parent@1.0.0".to_string(),
                to: "pkg:npm/commander@11.1.0".to_string(),
                relationship_type: RelationshipType::DependsOn,
                provenance: EnrichmentProvenance {
                source: "package_lock.json".to_string(),
                data_type: "dependency-edge".to_string(),
            },
            },
        ];
        let out = reconcile_design_source_tiers(components, &mut rels);
        assert_eq!(out.len(), 2);
        assert_eq!(rels.len(), 1, "duplicate edges deduped after rewrite");
    }

    #[test]
    fn different_manifest_dirs_do_not_reconcile() {
        // Same name + ecosystem BUT in different manifest directories
        // (independent projects, not workspace peers). Must NOT
        // reconcile across scopes.
        let components = vec![
            mk_component(
                "commander",
                "",
                "pkg:npm/commander",
                Some("design"),
                Some("project-a/package.json"),
                Some("^11.1.0"),
            ),
            mk_component(
                "commander",
                "11.1.0",
                "pkg:npm/commander@11.1.0",
                Some("source"),
                Some("project-b/package.json"),
                None,
            ),
        ];
        let mut rels = Vec::new();
        let out = reconcile_design_source_tiers(components, &mut rels);
        assert_eq!(
            out.len(),
            2,
            "cross-directory pairs must NOT reconcile in MVP scope"
        );
    }

    fn with_c55(mut c: ResolvedComponent, mechanism: &str) -> ResolvedComponent {
        c.extra_annotations.insert("waybill:source-mechanism".to_string(), serde_json::json!(mechanism));
        c
    }

    /// Spec 1639 A-8 (S3, research R5): a design-tier member with C55
    /// reconciled into a source-tier survivor with none records no C56,
    /// because there is nothing for it to be "also" to.
    #[test]
    fn s1639_a_survivor_without_c55_records_nothing() {
        let components = vec![
            with_c55(mk_component("waybill-fixture-x", "", "pkg:pypi/waybill-fixture-x", Some("design"), Some("requirements.txt"), Some(">=1")), "pip-requirements-txt"),
            mk_component("waybill-fixture-x", "1.0", "pkg:pypi/waybill-fixture-x@1.0", Some("source"), Some("requirements.txt"), None),
        ];
        let out = reconcile_design_source_tiers(components, &mut Vec::new());
        assert_eq!(out.len(), 1);
        assert!(!out[0].extra_annotations.contains_key("waybill:also-detected-via"), "{:?}", out[0].extra_annotations);
        assert!(!out[0].extra_annotations.contains_key("waybill:source-mechanism"), "C55 is not changed (FR-003)");
    }

    /// Spec 1639 S3: a survivor with a different C55 records the design-tier
    /// member's.
    #[test]
    fn s1639_a_survivor_with_another_c55_records_the_design_members() {
        let components = vec![
            with_c55(mk_component("waybill-fixture-x", "", "pkg:pypi/waybill-fixture-x", Some("design"), Some("requirements.txt"), Some(">=1")), "pip-requirements-txt"),
            with_c55(mk_component("waybill-fixture-x", "1.0", "pkg:pypi/waybill-fixture-x@1.0", Some("source"), Some("requirements.txt"), None), "waybill-fixture-lock"),
        ];
        let out = reconcile_design_source_tiers(components, &mut Vec::new());
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].extra_annotations["waybill:also-detected-via"], serde_json::json!(["pip-requirements-txt"]));
    }
}
