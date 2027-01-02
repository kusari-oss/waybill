//! SPDX 2.3 document envelope + documentNamespace newtype
//! (milestone 010, T019 / T020 / T025).
//!
//! SPDX 2.3 §6.5 requires each document to declare a
//! `documentNamespace` URI that is globally unique for its content —
//! "A unique document identifier in the form of a URI that enables
//! the document to be referenced externally." We derive it
//! deterministically from scan inputs so two runs of the same scan
//! produce the same namespace (FR-020 / SC-007), and two different
//! scans produce different namespaces (so two SBOMs for two
//! different projects never collide).

use data_encoding::BASE32_NOPAD;
use sha2::{Digest, Sha256};

use super::ids::SpdxId;
use super::packages::SpdxPackage;
use super::relationships::SpdxRelationship;
use crate::generate::ScanArtifacts;

/// Length of the base32-encoded hash prefix used in the
/// documentNamespace URI. 32 chars × 5 bits = 160 bits of entropy.
/// Longer than the Package-ID prefix because the namespace is
/// document-global and participates in cross-document cross-references
/// — a collision here would silently merge two unrelated SBOMs.
const NAMESPACE_HASH_PREFIX_LEN: usize = 32;

const NAMESPACE_BASE: &str = "https://waybill.kusari.dev/spdx/";

/// SPDX 2.3 document namespace URI (research.md R8).
///
/// Scheme: `https://waybill.kusari.dev/spdx/<hash>` where `<hash>` is
/// the base32-encoded SHA-256 of:
///   * the scan target description (`ScanArtifacts::target_name`),
///   * the waybill version string,
///   * the sorted set of component PURLs in the scan result.
///
/// Storing the target name + version separately means a scan of the
/// same tree under a different target name (e.g. via CI job renames)
/// produces a distinct namespace — that's desirable: two CI-runs of
/// different names are semantically different documents even if the
/// component set is identical.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(transparent)]
pub struct SpdxDocumentNamespace(String);

impl SpdxDocumentNamespace {
    /// Derive the namespace URI from a scan.
    ///
    /// Inputs folded into the hash are appended in a stable order
    /// (target, version, then PURLs pre-sorted) so the output does
    /// not depend on component-discovery ordering.
    pub fn derive(artifacts: &ScanArtifacts<'_>, mikebom_version: &str) -> Self {
        let mut hasher = Sha256::new();
        hasher.update(b"target=");
        hasher.update(artifacts.target_name.as_bytes());
        hasher.update(b"\nmikebom=");
        hasher.update(mikebom_version.as_bytes());
        hasher.update(b"\npurls=");
        let mut purls: Vec<&str> =
            artifacts.components.iter().map(|c| c.purl.as_str()).collect();
        purls.sort_unstable();
        for p in purls {
            hasher.update(p.as_bytes());
            hasher.update(b"\n");
        }
        let digest = hasher.finalize();
        let encoded = BASE32_NOPAD.encode(&digest);
        let prefix = &encoded[..NAMESPACE_HASH_PREFIX_LEN];
        SpdxDocumentNamespace(format!("{NAMESPACE_BASE}{prefix}"))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// SPDX 2.3 annotation type enum (spec §8.6).
///
/// Waybill uses `OTHER` for its namespaced JSON-comment envelopes
/// (FR-016 fallback for `waybill:*` properties). `REVIEW` is reserved
/// for human-curated annotations and is not produced automatically.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "UPPERCASE")]
#[allow(dead_code)]
pub enum SpdxAnnotationType {
    Other,
    Review,
}

/// One SPDX 2.3 annotation. The `comment` field carries the
/// serialized `MikebomAnnotationCommentV1` JSON envelope for
/// waybill-specific data (US2). Empty in US1 — [`SpdxPackage`] and
/// [`SpdxDocument`] both default to an empty annotations list and
/// the US2 phase populates them without touching the envelope shape.
#[derive(Debug, Clone, serde::Serialize)]
#[allow(dead_code)]
pub struct SpdxAnnotation {
    pub annotator: String,
    #[serde(rename = "annotationDate")]
    pub date: String,
    #[serde(rename = "annotationType")]
    pub kind: SpdxAnnotationType,
    pub comment: String,
}

/// SPDX 2.3 external document reference. Populated by the
/// OpenVEX-sidecar co-emission path in
/// [`super::Spdx2_3JsonSerializer::serialize`] per FR-016a — the
/// entry names the sidecar's relative path and a SHA-256 of its
/// bytes so a consumer reading only the SPDX file can locate and
/// integrity-check the sidecar.
#[derive(Debug, Clone, serde::Serialize)]
pub struct SpdxExternalDocumentRef {
    #[serde(rename = "externalDocumentId")]
    pub id: String,
    #[serde(rename = "spdxDocument")]
    pub spdx_document: String,
    pub checksum: super::packages::SpdxChecksum,
}

/// SPDX 2.3 `creationInfo` object (spec §6.8 / §6.9 / §6.13).
#[derive(Debug, Clone, serde::Serialize)]
pub struct CreationInfo {
    /// RFC 3339 UTC timestamp — sourced from `OutputConfig.created`,
    /// never `Utc::now()` (determinism contract, data-model §8).
    pub created: String,
    /// `["Tool: waybill-<version>"]` at minimum. Experimental
    /// formats append a label to the tool creator string so
    /// consumers reading the document can see it's a stub (FR-019b).
    pub creators: Vec<String>,
    #[serde(rename = "licenseListVersion", skip_serializing_if = "Option::is_none")]
    pub license_list_version: Option<String>,
    /// SPDX 2.3 §6.13 free-text `comment` slot. waybill populates it
    /// with a document-level scope hint (scope mode + observed
    /// lifecycle phases + pointer to per-component
    /// `waybill:sbom-tier` annotations) so SPDX consumers reading
    /// only `creationInfo` get parity with CDX consumers reading
    /// `metadata.lifecycles[]`. Milestone 047.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub comment: Option<String>,
}

/// SPDX 2.3 top-level document (spec §6).
///
/// Field ordering follows the spec's table-of-contents order so the
/// emitted JSON matches common reader expectations. Omitted fields
/// use `serde(skip_serializing_if)` rather than `Option<Vec<_>>` to
/// keep the builder API simple.
#[derive(Debug, serde::Serialize)]
pub struct SpdxDocument {
    #[serde(rename = "spdxVersion")]
    pub spdx_version: &'static str,
    #[serde(rename = "dataLicense")]
    pub data_license: &'static str,
    #[serde(rename = "SPDXID")]
    pub spdx_id: SpdxId,
    pub name: String,
    #[serde(rename = "documentNamespace")]
    pub namespace: SpdxDocumentNamespace,
    #[serde(rename = "creationInfo")]
    pub creation_info: CreationInfo,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub packages: Vec<SpdxPackage>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub relationships: Vec<SpdxRelationship>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub annotations: Vec<SpdxAnnotation>,
    #[serde(
        rename = "externalDocumentRefs",
        skip_serializing_if = "Vec::is_empty"
    )]
    pub external_document_refs: Vec<SpdxExternalDocumentRef>,
    /// Document-level `hasExtractedLicensingInfos[]` array (SPDX 2.3
    /// §10.1) — holds one entry per distinct `LicenseRef-<hash>`
    /// referenced by any Package's `licenseDeclared` /
    /// `licenseConcluded`. Emitted by milestone 012 US3 when any
    /// CycloneDX license expression fails SPDX canonicalization
    /// (per the all-or-nothing rule, clarification Q1).
    /// `skip_serializing_if = "Vec::is_empty"` keeps existing scans
    /// byte-identical — a scan producing only canonicalizable
    /// licenses emits no `hasExtractedLicensingInfos` key at all.
    #[serde(
        rename = "hasExtractedLicensingInfos",
        skip_serializing_if = "Vec::is_empty"
    )]
    pub has_extracted_licensing_infos: Vec<SpdxExtractedLicensingInfo>,
    #[serde(rename = "documentDescribes")]
    pub document_describes: Vec<SpdxId>,
}

/// SPDX 2.3 §10 `hasExtractedLicensingInfos[]` entry. Emitted when
/// the source CycloneDX `licenses[]` carries a term that SPDX's
/// expression grammar can't canonicalize (e.g. `"GNU General Public"`
/// — common free-text strings that lack an SPDX list ID).
///
/// Milestone 012 US3: the `license_id` is a deterministic content-
/// addressed `LicenseRef-<16-char-base32-sha256-prefix>` (derived
/// via `SpdxId::for_license_ref`); `extracted_text` is the raw
/// CycloneDX entries joined by ` AND ` verbatim (lossless); `name`
/// is the fixed literal `"waybill-extracted-license"` (SPDX §10.4
/// requires `name` non-empty but the value is not consumer-
/// significant).
#[derive(Debug, Clone, serde::Serialize)]
pub struct SpdxExtractedLicensingInfo {
    #[serde(rename = "licenseId")]
    pub license_id: String,
    #[serde(rename = "extractedText")]
    pub extracted_text: String,
    pub name: String,
}

/// Milestone 153 (issue #485) — the placeholder text emitted in every
/// sweep-produced `hasExtractedLicensingInfos[]` entry's `extractedText`
/// field.
///
/// Byte-locked per milestone-153 Clarifications Q1 wire contract:
/// downstream consumers may pattern-match on this exact string to
/// distinguish waybill-placeholder entries from entries with real
/// extracted text (e.g., the milestone-012 hash-fallback path's raw
/// preserved expression). Changing this string is a downstream break.
///
/// The `<name>` token inside the string is a LITERAL — waybill does NOT
/// substitute the package name at emission time. Consumers read it as
/// "look for /usr/share/licenses/<the-package-name-in-your-context>/".
///
/// Consumers can identify placeholder entries via:
///
/// ```text
/// jq '.hasExtractedLicensingInfos[]
///     | select(.extractedText
///              | startswith("License text not extracted by waybill."))'
/// ```
// Milestone 154 (closes issue #487): promoted to `pub` so the
// SPDX 3 emitter at `v3_licenses.rs::sweep_custom_licenses` can import
// this const. Single source of truth for the cross-format placeholder
// wire contract — the SPDX 3 side's `simplelicensing_licenseText`
// field emits this same byte-string, guaranteeing consumers can
// pattern-match on identical text across both SPDX formats.
pub const PLACEHOLDER_EXTRACTED_TEXT: &str =
    "License text not extracted by waybill. Consult the original package \
     (e.g., /usr/share/licenses/<name>/ on Debian/RPM, or upstream project \
     source) for the full text.";

/// Milestone 153 — compiled regex for extracting SPDX 2.3
/// `LicenseRef-<idstring>` tokens from license-expression strings.
///
/// Pattern: `(?:^|[^:])(LicenseRef-[a-zA-Z0-9.-]+)`
///
/// - Capture group 1 is the LicenseRef- token proper (never includes the
///   preceding character).
/// - The non-capturing prefix `(?:^|[^:])` excludes matches inside
///   `DocumentRef-<doc>:LicenseRef-<id>` compound tokens per SPDX 2.3
///   §10.1 (the LicenseRef- is defined in the referenced OTHER document,
///   not this one; waybill does not emit DocumentRef- forms today but
///   defensive-code future-proofs the sweep against operator-supplied
///   data via supplement-CDX or similar).
/// - The idstring grammar `[a-zA-Z0-9.-]` matches SPDX 2.3 §10.1 (the
///   `-` is at the end of the character class so it's literal, not a
///   range).
///
/// Compiled once via `OnceLock` (standard workspace pattern).
static LICENSE_REF_REGEX: std::sync::OnceLock<regex::Regex> =
    std::sync::OnceLock::new();

fn license_ref_regex() -> &'static regex::Regex {
    LICENSE_REF_REGEX.get_or_init(|| {
        regex::Regex::new(r"(?:^|[^:])(LicenseRef-[a-zA-Z0-9.-]+)")
            .expect("milestone-153 LicenseRef regex must compile")
    })
}

/// Milestone 153 (closes issue #485) — sweep every emitted SPDX 2.3
/// package's license fields for inline `LicenseRef-<idstring>`
/// substrings and emit a matching top-level
/// `hasExtractedLicensingInfos[]` entry per SPDX 2.3 §10.1.
///
/// Milestone 152's `preserve_known_operands_with_license_ref` in
/// `rpm_file.rs` injects `LicenseRef-<sanitized>` INSIDE compound
/// expressions (e.g., `"GPL-2.0-only AND LicenseRef-bzip2-1.0.4"`),
/// bypassing the milestone-012 per-package hash-fallback path at
/// `packages.rs:build_packages`. Without this sweep, the resulting
/// SPDX 2.3 document is §10.1-non-conformant (dangling LicenseRef
/// references).
///
/// # Field coverage
///
/// Sweeps `SpdxPackage::license_declared` and
/// `SpdxPackage::license_concluded` (matching on the `SpdxLicenseField`
/// enum's `Expression` and `LicenseRef` variants; `NoAssertion` and
/// `None` variants contribute nothing).
///
/// **`licenseInfoFromFiles` is NOT swept**: `SpdxPackage` does not carry
/// this field because waybill emits `filesAnalyzed: false` uniformly
/// (spec §7.9.4 makes `licenseInfoFromFiles` inapplicable when files
/// aren't analyzed). If a future milestone starts emitting per-file
/// license info, this sweep MUST be extended.
///
/// # Dedup with milestone-012
///
/// Entries in `existing` (produced by `build_packages`'s hash-fallback
/// path for wholly-non-canonicalizable expressions) WIN over any
/// placeholder entry the sweep would emit for the same `licenseId`.
/// Milestone-012 entries carry the raw expression as their
/// `extractedText`; the milestone-153 sweep entries carry the
/// `PLACEHOLDER_EXTRACTED_TEXT` const. The existing entry with its
/// real text is always more useful.
///
/// # Determinism
///
/// The returned Vec is sorted by `license_id` (lex-ascending) so
/// repeated runs on equal inputs produce byte-identical output. This
/// preserves the SPDX 2.3 golden-test byte-identity contract.
fn sweep_extracted_license_refs(
    packages: &[super::packages::SpdxPackage],
    existing: Vec<SpdxExtractedLicensingInfo>,
) -> Vec<SpdxExtractedLicensingInfo> {
    use std::collections::BTreeMap;

    // Seed the dedup map with milestone-012's entries FIRST so their
    // real extracted text wins over any placeholder emission (FR-005).
    let mut by_id: BTreeMap<String, SpdxExtractedLicensingInfo> = existing
        .into_iter()
        .map(|e| (e.license_id.clone(), e))
        .collect();

    let re = license_ref_regex();

    for pkg in packages {
        for field in [&pkg.license_declared, &pkg.license_concluded] {
            // Extract the string form of the license field. NoAssertion
            // + None variants contribute no LicenseRef- substrings.
            let expr = match field {
                super::packages::SpdxLicenseField::Expression(s)
                | super::packages::SpdxLicenseField::LicenseRef(s) => s.as_str(),
                super::packages::SpdxLicenseField::NoAssertion
                | super::packages::SpdxLicenseField::None => continue,
            };
            for cap in re.captures_iter(expr) {
                // Capture group 1 is the LicenseRef- token proper
                // (DocumentRef-prefixed matches are excluded by the
                // non-capturing prefix in the pattern).
                if let Some(m) = cap.get(1) {
                    let license_id = m.as_str().to_string();
                    if !by_id.contains_key(&license_id) {
                        let name = license_id
                            .strip_prefix("LicenseRef-")
                            .unwrap_or(&license_id)
                            .to_string();
                        by_id.insert(
                            license_id.clone(),
                            SpdxExtractedLicensingInfo {
                                license_id,
                                extracted_text: PLACEHOLDER_EXTRACTED_TEXT
                                    .to_string(),
                                name,
                            },
                        );
                    }
                }
            }
        }
    }

    by_id.into_values().collect()
}

/// Assemble the SPDX 2.3 document envelope from a scan.
///
/// (T025) Picks a deterministic root: the selector's main module or
/// override when there is one, else the top-level component named after
/// the scan target, else a synthetic `SPDXRef-DocumentRoot-…` Package,
/// so consumers always have exactly one described root (spec edge case
/// "Multiple roots / no root"). Since spec 1654 a lone top-level
/// component no longer becomes the root by itself, matching CycloneDX
/// and SPDX 3.
///
/// The synthetic-root path is exercised by the pip + gem + deb +
/// apk fixtures which each have multiple independent components but
/// no single scan-target coord.
///
/// Milestone 077 — when `artifacts.root_override.is_active()`, the
/// override flow:
///   1. Filters manifest-derived main-module components OUT of the
///      `packages[]` array (clean replacement per Q2 clarification).
///   2. Synthesizes a root Package using the override values for
///      name + version + PURL + CPE (instead of the auto-derived
///      basename + `0.0.0` defaults).
pub fn build_document(
    artifacts: &ScanArtifacts<'_>,
    cfg: &crate::generate::OutputConfig,
) -> SpdxDocument {
    let namespace = SpdxDocumentNamespace::derive(artifacts, cfg.mikebom_version);

    // Single annotator + date pair used across every annotation
    // emitted from this scan: Package-level (from `build_packages`)
    // and Document-level (from `annotate_document`). Both mirror
    // the first `CreationInfo.creators` entry + `created` value so
    // a consumer can see that annotations were produced in the
    // same run as the document.
    let annotator = format!("Tool: waybill-{}", cfg.mikebom_version);
    let date = cfg
        .created
        .to_rfc3339_opts(chrono::SecondsFormat::Secs, true);

    // Milestone 077 — when override is active, build a filtered
    // ScanArtifacts view that drops manifest-derived main-modules
    // BEFORE per-package emission. The downstream root-selection
    // logic then falls through to the synthesize_root path with
    // the operator-supplied identity (clean replacement).
    // Spec 1541: `for_document` applies the main-module drop itself.
    let unfiltered_components = artifacts.components;
    let override_active = artifacts.root_override.is_active();
    // Issue #229: capture the dropped main-module PURLs so the
    // relationship builder can alias them to the synthesized root's
    // SPDXID — otherwise dep edges sourced at those PURLs vanish
    // (their PURL is no longer in the components view, so the
    // resolver silently drops them) and the new root ends up
    // orphaned from the dependency graph.
    // Milestone 149 (issue #151) — drop logic consolidated into
    // `apply_main_module_drop_or_demote` in `root_selector.rs`; runs
    // identically across all three emitters (CDX, SPDX 2.3 here,
    // SPDX 3). When the new `preserve_manifest_main_module` flag is
    // set, the helper takes the demote-as-library branch; the demoted
    // entry's PURL is among the main modules the root reaches (spec 1972,
    // `DocumentGraph::root_main_modules`).
    let drop_result = crate::generate::root_selector::apply_main_module_drop_or_demote(
        artifacts.components,
        &artifacts.root_override,
    );
    let subject_alias: Option<String> = drop_result.subject_alias;
    let filtered_components_owned: Option<Vec<waybill_common::resolution::ResolvedComponent>> =
        if override_active {
            tracing::info!(
                target: "waybill::generate::spdx::document",
                name = artifacts.root_override.name.as_deref().unwrap_or(artifacts.target_name),
                version = artifacts.root_override.version.as_deref().unwrap_or("0.0.0"),
                "root component override active (SPDX 2.3): name='{}', version='{}'",
                artifacts.root_override.name.as_deref().unwrap_or(artifacts.target_name),
                artifacts.root_override.version.as_deref().unwrap_or("0.0.0"),
            );
            Some(drop_result.effective_components)
        } else {
            None
        };

    // The package builder needs a borrow of ScanArtifacts pointing
    // at the filtered components when override is active. We construct
    // a local view that mirrors the input but with components swapped.
    let view_artifacts: ScanArtifacts<'_> = if let Some(ref filtered) = filtered_components_owned {
        artifacts.with_components(filtered.as_slice())
    } else {
        artifacts.clone()
    };
    let artifacts: &ScanArtifacts<'_> = &view_artifacts;

    let (packages, has_extracted_licensing_infos) =
        super::packages::build_packages(artifacts, &annotator, &date);

    // Milestone 153 (closes issue #485): sweep the assembled packages
    // for inline `LicenseRef-*` substrings (from milestone-152's escape-
    // hatch path in `rpm_file.rs`) and merge with the milestone-012 hash-
    // fallback entries returned above. Existing entries with real
    // extracted text win over the sweep's placeholder entries.
    // Spec 1713 (FR-005): licence texts read from licence files are real
    // extracted text, seeded first so milestone 012's entries still win and
    // the sweep writes no placeholder for them.
    let mut seeded: Vec<SpdxExtractedLicensingInfo> =
        waybill_scan::scan_fs::package_db::licence_files::texts(artifacts.components)
            .into_iter()
            .map(|(license_id, extracted_text)| SpdxExtractedLicensingInfo {
                name: license_id.strip_prefix("LicenseRef-").unwrap_or(&license_id).to_string(),
                license_id,
                extracted_text,
            })
            .collect();
    // Spec 1977: the repository subject's licence text. Its package is
    // synthesized after this sweep, so the sweep would not find it.
    if let Some((license_id, extracted_text)) =
        waybill_scan::scan_fs::repository::subject_of(artifacts.document_facts).and_then(|r| r.licence_text.clone())
    {
        if !seeded.iter().any(|e| e.license_id == license_id) {
            seeded.push(SpdxExtractedLicensingInfo {
                name: license_id.strip_prefix("LicenseRef-").unwrap_or(&license_id).to_string(),
                license_id,
                extracted_text,
            });
        }
    }
    seeded.extend(has_extracted_licensing_infos);
    let has_extracted_licensing_infos = sweep_extracted_license_refs(&packages, seeded);

    // Root selection: deterministic single-root algorithm.
    //   0. Milestone 053 FR-008 + US3: if exactly one top-level
    //      component carries `waybill:component-role: main-module`,
    //      use it as the document root (the Go workspace's main-
    //      module is the BOM subject by design). Multiple main-
    //      modules (go.work monorepo) → synthesize a super-root that
    //      DESCRIBES each one (case 3 fall-through with synthesis).
    //   Otherwise synthesize a root package and prepend it (spec 2001:
    //   no component is taken for the root by its name, and since spec
    //   1654 none for being the only top-level one).

    // Milestone 127 — delegate BOM-subject selection to the central
    // `generate::root_selector::select_root` ladder. The selector
    // handles override > count==1 fast path > FR-002 repo-root >
    // FR-003 ecosystem-priority > FR-004 LCP > Maven coord >
    // synthetic placeholder, all in one call. When the result names
    // a `MainModule` (the count==1 fast path OR a count>1 tiebreaker
    // picked one), emit a single `documentDescribes` ID for it. When
    // the result names an `OperatorOverride`, synthesize a root using
    // the milestone-077 override values. Otherwise (Maven coord OR
    // synthetic placeholder), synthesize the placeholder.
    let selection = crate::generate::root_selector::select_root(
        artifacts.components,
        &artifacts.root_override,
        artifacts.document_facts.get(&waybill_scan::scan_fs::package_db::maven::SCAN_TARGET_COORD_DOC),
        artifacts.target_name,
        "0.0.0",
        artifacts.scan_target_kind,
        waybill_scan::scan_fs::repository::subject_of(artifacts.document_facts),
    );
    // Spec 1972 (#1980): the JAR subject's package, when the selector chose
    // one: an existing component with its package URL, else synthesized.
    let coordinate_subject: Option<(SpdxId, Option<SpdxPackage>)> = match (
        &selection.subject,
        artifacts.document_facts.get(&waybill_scan::scan_fs::package_db::maven::SCAN_TARGET_COORD_DOC),
    ) {
        (crate::generate::root_selector::ResolvedRootSubject::MavenCoord, Some(coord)) => {
            let purl = coord.purl();
            match artifacts.components.iter().find(|c| c.purl.as_str() == purl) {
                Some(c) => Some((SpdxId::for_purl(&c.purl), None)),
                None => coordinate_root(coord).map(|(id, root)| (id, Some(root))),
            }
        }
        _ => None,
    };
    let (root_ids, synthetic_root) = match &selection.subject {
        crate::generate::root_selector::ResolvedRootSubject::OperatorOverride => {
            let (id, root) = synthesize_root_with_override(
                artifacts.target_name,
                &namespace,
                // #1626: resolved, so `--root-purl` names the root too.
                artifacts.root_override.resolved_name(),
                artifacts.root_override.resolved_version(),
                &artifacts.root_override,
            );
            (vec![id], Some(root))
        }
        crate::generate::root_selector::ResolvedRootSubject::MainModule(idx) => {
            let purl = &artifacts.components[*idx].purl;
            (vec![SpdxId::for_purl(purl)], None)
        }
        // Spec 1972 (#1980): a JAR subject is its own package, named by its
        // package URL as in CycloneDX, not the placeholder.
        crate::generate::root_selector::ResolvedRootSubject::MavenCoord
            if coordinate_subject.is_some() =>
        {
            match coordinate_subject {
                Some((id, root)) => (vec![id], root),
                None => (Vec::new(), None),
            }
        }
        // Spec 1977 (#2053): the repository at its commit, synthesized in
        // the placeholder's place.
        crate::generate::root_selector::ResolvedRootSubject::Repository(r) => {
            let (id, mut root) = synthesize_repository_root(r, &namespace);
            // C263: the licence file the declared licence came from.
            if let Some(path) = &r.licence_file {
                root.annotations.push(super::annotations::build_annotation(
                    &annotator,
                    &date,
                    waybill_scan::scan_fs::package_db::licence_files::ANN_LICENCE_FILES,
                    serde_json::json!([path]),
                ));
            }
            (vec![id], Some(root))
        }
        // Spec 2001 (#1634, #1507): the selector's placeholder, as CycloneDX
        // describes it. Spec 1654 removed a `1 =>` arm that made a lone
        // component the root; a component that merely shares the target's
        // name (a `find_package(ZLIB)` requirement in a directory named
        // `zlib`) was still taken for it, here and in SPDX 3.
        _ => {
            let (id, root) = synthesize_root(artifacts.target_name, &namespace);
            (vec![id], Some(root))
        }
    };

    // Spec 1491 (FR-001, FR-007) — a synthetic subject's `--root-cpe`
    // values, as SECURITY/cpe23Type references with the operator comment.
    // A scanned subject carries them on its component instead.
    let synthetic_root = synthetic_root.map(|mut root| {
        for cpe in &artifacts.root_override.cpes {
            root.external_refs.push(super::packages::SpdxExternalRef {
                category: super::packages::SpdxExternalRefCategory::Security,
                ref_type: "cpe23Type".to_string(),
                locator: cpe.as_str().to_string(),
                comment: Some(crate::generate::cpe_source::ROOT_CPE_COMMENT.to_string()),
            });
        }
        root
    });

    // Prepend the synthetic-root package (if any) so it precedes
    // every component-derived package in the output.
    let mut packages = packages;
    let synthetic_root_added = synthetic_root.is_some();
    if let Some(root_pkg) = synthetic_root {
        packages.insert(0, root_pkg);
    }
    // Spec 2010 (#2073): a clean checkout's commit is the subject's download
    // location when the repository is not the subject, as it is when it is.
    if let Some(location) = waybill_scan::scan_fs::repository::checkout_location_of(artifacts.document_facts) {
        for p in packages.iter_mut().filter(|p| root_ids.contains(&p.spdx_id) && p.download_location == "NOASSERTION") {
            p.download_location = location.to_string();
        }
    }

    // Issue #229: when override is active, alias every dropped
    // main-module PURL to the synthesized root's SPDXID so dep
    // edges originally sourced at those PURLs are rewritten to
    // source from the new root. In the non-override path the alias
    // list is empty and behavior is unchanged.
    // Milestone 860 (#863): NO aliases. This list used to map every
    // retained main-module PURL onto the synthesized root's SPDXID so
    // `build_relationships` would rewrite their edges to source from the
    // root. FR-007 keeps those edges on the modules, and the root is
    // anchored to the modules instead (appended below).
    //
    // Leaving the aliases in place is what made SPDX 2.3 disagree with
    // CDX: the CDX root pointed at the retained module while the SPDX
    // 2.3 root pointed at the module's dependencies. Caught by
    // `root_override_preserves_root_outgoing_edges_in_all_formats`,
    // which is an FR-009 parity guard and not a superseded pin.
    //
    // #1626: the one exception is the module FR-011 dropped because the
    // override names its coordinate. It IS the root, so its edges are the
    // root's.
    let purl_aliases: Vec<(String, SpdxId)> = match (&subject_alias, root_ids.first()) {
        (Some(purl), Some(root_id)) => vec![(purl.clone(), root_id.clone())],
        _ => Vec::new(),
    };
    let _ = &override_active;
    let mut relationships =
        super::relationships::build_relationships(artifacts, &root_ids, &purl_aliases);

    // Milestone 860 (#863) FR-008 — anchor the emitted root to every
    // retained main module, mirroring the CDX side so both formats
    // describe the same graph.
    let m158_target_ref: String = match &selection.subject {
        crate::generate::root_selector::ResolvedRootSubject::MainModule(idx) => artifacts
            .components
            .get(*idx)
            .map(|c| c.purl.as_str().to_string())
            .unwrap_or_default(),
        crate::generate::root_selector::ResolvedRootSubject::MavenCoord => artifacts
            .document_facts
            .get(&waybill_scan::scan_fs::package_db::maven::SCAN_TARGET_COORD_DOC)
            .map(|c| c.purl())
            .unwrap_or_default(),
        crate::generate::root_selector::ResolvedRootSubject::SyntheticPlaceholder { name, version } => {
            format!("pkg:generic/{name}@{version}")
        }
        crate::generate::root_selector::ResolvedRootSubject::OperatorOverride => {
            artifacts.target_name.to_string()
        }
        crate::generate::root_selector::ResolvedRootSubject::Repository(r) => r.purl.as_str().to_string(),
    };
    // Milestone 194 US4 — apply the m192 pre-rewrite ONLY for the
    // classifier input (mirroring CDX's separation: emit uses
    // `effective_relationships`; classifier uses the pre-rewritten
    // set). Without this isolation, downstream SPDX 2.3 emit
    // machinery double-rewrites via the existing dropped-mainmod
    // alias in `spdx/relationships.rs` and produces empty
    // `.dependsOn` on the synthesized root.
    // Spec 1981 (FR-014): declarations readers saw and could not read.
    let unread_declarations = waybill_scan::scan_fs::package_db::identity_records::unread_declaration_counts(
        artifacts.document_facts.get(&waybill_scan::scan_fs::package_db::identity_records::UNNAMED_DECLARATIONS_DOC),
    );
    let m1273_unread: Vec<(&str, usize)> = artifacts
        .document_facts
        .get(&waybill_scan::scan_fs::package_db::haskell::PARSE_SUMMARY_DOC)
        .map(|s| vec![("haskell", s.hpack_unread)])
        .unwrap_or_default();
    // Spec 1994 (#1339): manifests a reader read only partly.
    let partial_manifests: Vec<(&str, usize)> = artifacts
        .document_facts
        .get(&waybill_scan::scan_fs::package_db::haskell::PARSE_SUMMARY_DOC)
        .map(|s| vec![("haskell", s.hpack_partial)])
        .unwrap_or_default();
    // Spec 1722: the root's anchors, from the document facts and the
    // supplement, once for both their readers.
    let root_anchors = crate::supplement::root_anchors(artifacts.document_facts);
    let m158_graph = crate::generate::graph_completeness::for_document(
        unfiltered_components,
        artifacts.relationships,
        &crate::generate::graph_completeness::DocumentSubject {
            root_override: &artifacts.root_override,
            scan_target_coord: artifacts.document_facts.get(&waybill_scan::scan_fs::package_db::maven::SCAN_TARGET_COORD_DOC),
            target_name: artifacts.target_name,
            target_kind: artifacts.scan_target_kind,
            root_anchors: &root_anchors,
            repository: waybill_scan::scan_fs::repository::subject_of(artifacts.document_facts),
        },
        &m1273_unread,
        &partial_manifests,
        &unread_declarations,
        // Spec 2004 (#2077): inputs no reader reads.
        &waybill_scan::scan_fs::passed_over::kinds(artifacts.document_facts.get(&waybill_scan::scan_fs::passed_over::INPUTS_WITHOUT_READER_DOC)),
        artifacts.project_discovery_dropped,
        // Spec 1656 (#1720): the predicate the root claim uses.
        Some(&artifacts.closure_read_gaps()),
        artifacts.cataloger_failures,
    );
    // Spec 1972: the root reaches the shared set of main modules (every
    // format builds the same edges from its own root reference), replacing
    // this builder's own root -> retained and root -> loser pushes, and the
    // graph-tops only when the scan decides so.
    let m194_classifier_relationships: Vec<waybill_common::resolution::Relationship> =
        crate::generate::graph_completeness::anchor_resolve_components(
            &crate::generate::graph_completeness::anchor_retained_mainmod_edges(
                artifacts.relationships,
                &m158_graph.root_main_modules,
                subject_alias.as_deref(),
                &m158_target_ref,
            ),
            artifacts.components,
            &m158_target_ref,
        );
    let m158_attach = m158_graph.attaches_graph_tops;
    // Spec 1972: the root's edge to each main module is a plain
    // DEPENDS_ON, as SPDX 3's `dependsOn` and CycloneDX's `dependsOn` are,
    // whatever the main module's scope. Emitted before the loop below,
    // which would otherwise type it by the target's scope
    // (`TEST_DEPENDENCY_OF` for a test-scoped module) and part from SPDX 3.
    if let Some(root_id) = root_ids.first() {
        for purl in &m158_graph.root_main_modules {
            let Ok(parsed) = waybill_common::types::purl::Purl::new(purl) else {
                continue;
            };
            let target = super::ids::SpdxId::for_purl(&parsed);
            if target != *root_id {
                relationships.push(super::relationships::SpdxRelationship {
                    source: root_id.clone(),
                    target,
                    kind: super::relationships::SpdxRelationshipType::DependsOn,
                    comment: None,
                });
            }
        }
    }
    let m158_graph_completeness = m158_graph.completeness;

    // Spec 1537 (#1566), research R2: the root's direct targets come from
    // the one rule every format and the completeness classifier share
    // (`generate::root_edges`), over the same pre-passed relationships the
    // classifier just graded. It replaces this module's #236 fallback, which
    // fired only for a synthetic root and counted every outgoing edge
    // (including anchors) toward its gate, and its #1009 anchor loop, which
    // ran before that gate. Each target the root does not already reach
    // gets an edge, spelled by `synthesized_root_edge` so the target's
    // lifecycle scope is kept (#1000).
    if let Some(root_id) = root_ids.first() {
        let anchors = root_anchors.clone();
        let targets = crate::generate::root_edges::root_targets(
            artifacts.components,
            &m194_classifier_relationships,
            &m158_target_ref,
            &anchors,
            m158_attach,
        );
        let reached: std::collections::HashSet<SpdxId> = relationships
            .iter()
            .filter_map(|r| {
                if r.source == *root_id
                    && r.kind == super::relationships::SpdxRelationshipType::DependsOn
                {
                    Some(r.target.clone())
                } else if r.target == *root_id && r.kind.is_reversed_dependency() {
                    Some(r.source.clone())
                } else {
                    None
                }
            })
            .collect();
        for c in artifacts.components {
            if !targets.contains(c.purl.as_str()) {
                continue;
            }
            let target_id = SpdxId::for_purl(&c.purl);
            if target_id == *root_id || reached.contains(&target_id) {
                continue;
            }
            let (source, target, kind) = super::relationships::synthesized_root_edge(
                artifacts.spdx2_relationship_compat,
                root_id,
                &target_id,
                waybill_scan::scan_fs::synthesized_edge_scope(c),
            );
            relationships.push(super::relationships::SpdxRelationship {
                source,
                target,
                kind,
                comment: None,
            });
        }
    }


    // Two creator entries: a `Tool:` identifying waybill (used
    // throughout the document as the `annotator` field on every
    // annotation we emit), plus an `Organization:` identifying the
    // waybill project as the SBOM's sbomqs-facing author.
    // sbomqs's `sbom_authors` feature checks for a non-Tool creator
    // — giving it an Organization entry mirrors what CDX emits in
    // `metadata.supplier` + `metadata.authors` and closes the
    // cross-format sbomqs Provenance gap.
    //
    // Milestone 073 — per Q2 clarification, redundant
    // `Tool: waybill-<version> source: <full-identifier>` text lines
    // are appended for each built-in identifier. This is the
    // free-form fallback for SPDX 2.3 consumers that don't decode
    // the typed `Package.externalRefs[PERSISTENT-ID]` rows on the
    // main-module Package. Order: auto-detected first, then manual
    // in supply order (per FR-009 / VR-008). Built-in identifiers
    // only — user-defined identifiers ride the document-level
    // `waybill:identifiers` annotation per Constitution
    // Principle V.
    let mut creators = vec![
        annotator.clone(),
        "Organization: waybill contributors".to_string(),
    ];
    for id in artifacts.identifiers {
        if id.is_builtin() {
            creators.push(format!(
                "{annotator} source: {wire}",
                annotator = annotator,
                wire = id.as_wire()
            ));
        }
    }
    // Milestone 080 — append user-supplied `--creator <Type: Name>`
    // entries verbatim per the SPDX 2.3 routing matrix (research §2).
    // Insertion order is file-then-flag (already enforced upstream by
    // `merge_file_and_flags`).
    for creator in &artifacts.user_metadata.creators {
        // Spec 1989 (#1922, research R6): SPDX 2.3's `Type: name (email)`.
        // The creator form has no slot for a URL, so an organisation's URL
        // is left out.
        let c = creator.contact();
        creators.push(match c.email {
            Some(e) => format!("{} {} ({e})", creator.kind.spdx_prefix(), c.name),
            None => format!("{} {}", creator.kind.spdx_prefix(), c.name),
        });
    }
    let creation_info = CreationInfo {
        created: date.clone(),
        creators,
        license_list_version: None,
        // Milestone 080 — user-supplied `--metadata-comment` wins as
        // the slot's primary value. The pre-080 scope-hint comment is
        // appended as a 2nd line so SPDX 2.3 readers retain the
        // milestone-047 scope diagnostic when an operator supplies a
        // comment. When no user comment is supplied, the scope-hint
        // value is the slot's value (alpha.20 byte-identity).
        comment: Some(match artifacts.user_metadata.metadata_comment.as_deref() {
            Some(user_text) => {
                format!("{}\n\n{}", user_text, build_scope_comment(artifacts))
            }
            None => build_scope_comment(artifacts),
        }),
    };

    // Document-level waybill annotations (Sections C21–C23 + E1).
    let mut annotations =
        super::annotations::annotate_document(&annotator, &date, artifacts, &m158_graph_completeness);
    // Milestone 080 — append user-supplied `--annotator` /
    // `--annotation-comment` pairs per the SPDX 2.3 routing matrix
    // (contracts/user-sbom-metadata.md). Each pair → SpdxAnnotation
    // with shape `{annotator: "<Type>: <Name>", annotationDate, type:
    // OTHER, comment}`.
    for ann in &artifacts.user_metadata.annotations {
        annotations.push(SpdxAnnotation {
            annotator: format!(
                "{} {}",
                ann.annotator.kind.spdx_prefix(),
                ann.annotator.name
            ),
            date: date.clone(),
            kind: SpdxAnnotationType::Other,
            comment: ann.comment.clone(),
        });
    }

    // Spec 1961: a package per cryptographic asset, and its providers'
    // `provides` edges (with --cbom).
    let (mut packages, mut relationships) = (packages, relationships);
    super::crypto::extend(&mut packages, &mut relationships, artifacts.crypto_assets, &annotator, &date);

    let mut document = SpdxDocument {
        spdx_version: "SPDX-2.3",
        data_license: "CC0-1.0",
        spdx_id: SpdxId::document(),
        name: String::new(),
        namespace,
        creation_info,
        packages,
        relationships,
        annotations,
        external_document_refs: Vec::new(),
        has_extracted_licensing_infos,
        document_describes: root_ids,
    };
    // Basename/0.0.0 synthesis is not evidence of a source identity.
    let placeholder_root = synthetic_root_added
        && (artifacts.root_override.resolved_name().is_none()
            || artifacts.root_override.resolved_version().is_none());
    document.name = super::document_name::derive(&document, artifacts, placeholder_root);
    document
}

/// Build the document-level scope-hint string for SPDX 2.3
/// `creationInfo.comment` and SPDX 3 `SpdxDocument.comment`
/// (milestone 047). Names the scope mode (artifact vs manifest),
/// the observed CDX-style lifecycle phases (sorted
/// lexicographically via the `lifecycle_phases::aggregate_phases`
/// helper), and a pointer to the per-component
/// `waybill:sbom-tier` annotation for finer-grained scope detail.
///
/// Always returns a string. When no component carries a tier
/// (atypical), the phases-list line degrades to "no lifecycle
/// phases observed" rather than omitting the whole comment, so
/// downstream consumers can rely on the field being present.
pub(super) fn build_scope_comment(scan: &ScanArtifacts<'_>) -> String {
    use crate::generate::ScopeMode;

    let mode = match scan.scope_mode {
        ScopeMode::Artifact => "artifact (on-disk components only)",
        ScopeMode::Manifest => "manifest (declared transitives included)",
    };
    // Milestone 081: thread the operator-asserted `--sbom-type`
    // override through to the comment aggregator so SPDX 2.3 +
    // SPDX 3 `comment` strings reflect the override single-element
    // when the flag is set, identical to CDX `metadata.lifecycles[]`.
    let phases = crate::generate::lifecycle_phases::aggregate_phases(
        scan.components,
        scan.sbom_type_override,
    );
    let phases_text = if phases.is_empty() {
        "no lifecycle phases observed".to_string()
    } else {
        phases.join(", ")
    };
    format!(
        "Scope: {mode}. Observed lifecycle phases: {phases_text}. \
         Per-component scope detail in waybill:sbom-tier annotations."
    )
}

/// Spec 1977: the repository subject's package. Its SPDXID is the synthetic
/// root's (`synthesize_root`), so every reference to the root is where it
/// was; its identity, download location and declared licence are the
/// repository's. No supplier: waybill did not supply the repository.
fn synthesize_repository_root(
    repo: &waybill_scan::scan_fs::repository::RepositorySubject,
    namespace: &SpdxDocumentNamespace,
) -> (SpdxId, SpdxPackage) {
    use super::packages::{SpdxExternalRef, SpdxExternalRefCategory};
    let (id, mut root) = synthesize_root(&repo.name, namespace);
    root.version_info = repo.version.clone();
    root.download_location = repo.download_location.clone().unwrap_or_else(|| "NOASSERTION".to_string());
    root.supplier = None;
    root.external_refs = vec![SpdxExternalRef {
        category: SpdxExternalRefCategory::PackageManager,
        ref_type: "purl".to_string(),
        locator: repo.purl.as_str().to_string(),
        comment: None,
    }];
    if !repo.licences.is_empty() {
        let (declared, _) = super::packages::reduce_license_vec(&repo.licences);
        root.license_declared = declared;
    }
    (id, root)
}

/// Deterministically derive a synthetic-root SPDXID and a
/// placeholder Package for it. Used when the scan has no natural
/// single root (multi-project trees, image scans, empty scans).
fn synthesize_root(
    target_name: &str,
    namespace: &SpdxDocumentNamespace,
) -> (SpdxId, SpdxPackage) {
    use super::packages::{
        SpdxExternalRef, SpdxExternalRefCategory, SpdxLicenseField,
    };

    // Stable SPDXID for the synthetic root: hash the namespace URI
    // (already scan-derived + waybill-version-stamped) plus a fixed
    // salt so it cannot collide with a PURL-derived package ID.
    let mut hasher = Sha256::new();
    hasher.update(b"synthetic-root\n");
    hasher.update(namespace.as_str().as_bytes());
    let digest = hasher.finalize();
    let encoded = BASE32_NOPAD.encode(&digest);
    let id = SpdxId::synthetic_root(&encoded[..16]);

    // Synthesize a PURL for the synthetic root, `pkg:generic/<target>@0.0.0`,
    // the same shape CDX uses for the scan-subject `metadata.component`.
    // Issue #236: it uses `encode_purl_segment` (as CDX does), which keeps
    // colon literals (`postgres:16`), so the root's identity agrees across
    // formats. No CPE: see #1402 below.
    let version = "0.0.0";
    let purl_name = waybill_common::types::purl::encode_purl_segment(target_name);
    let synth_purl = format!("pkg:generic/{purl_name}@{version}");
    // #1402 — no CPE: a `waybill`-vendor CPE named waybill as the vendor of
    // software it did not make. The PURL is the subject's identifier.

    let root = SpdxPackage {
        spdx_id: id.clone(),
        name: target_name.to_string(),
        version_info: version.to_string(),
        download_location: "NOASSERTION".to_string(),
        supplier: Some("Organization: waybill contributors".to_string()),
        originator: None,
        files_analyzed: false,
        checksums: Vec::new(),
        license_declared: SpdxLicenseField::NoAssertion,
        license_concluded: SpdxLicenseField::NoAssertion,
        copyright_text: None,
        external_refs: vec![
            SpdxExternalRef {
                category: SpdxExternalRefCategory::PackageManager,
                ref_type: "purl".to_string(),
                locator: synth_purl,
                comment: None,
            },
        ],
        annotations: Vec::new(),
        primary_package_purpose: None,
    };
    (id, root)
}

/// Spec 1972 (#1980): the package for a JAR subject, with the identity
/// CycloneDX gives it: SPDXID from its package URL, its artifact as name,
/// its version. `None` only if the package URL does not parse.
fn coordinate_root(coord: &waybill_scan::scan_fs::package_db::maven::ScanTargetCoord) -> Option<(SpdxId, SpdxPackage)> {
    use super::packages::{SpdxExternalRef, SpdxExternalRefCategory, SpdxLicenseField};
    let purl = waybill_common::types::purl::Purl::new(&coord.purl()).ok()?;
    let id = SpdxId::for_purl(&purl);
    let root = SpdxPackage {
        spdx_id: id.clone(),
        name: coord.artifact.clone(),
        version_info: coord.version.clone(),
        download_location: "NOASSERTION".to_string(),
        supplier: None,
        originator: None,
        files_analyzed: false,
        checksums: Vec::new(),
        license_declared: SpdxLicenseField::NoAssertion,
        license_concluded: SpdxLicenseField::NoAssertion,
        copyright_text: None,
        external_refs: vec![SpdxExternalRef {
            category: SpdxExternalRefCategory::PackageManager,
            ref_type: "purl".to_string(),
            locator: purl.as_str().to_string(),
            comment: None,
        }],
        annotations: Vec::new(),
        primary_package_purpose: None,
    };
    Some((id, root))
}

/// Milestone 077 — synthesize a root Package using operator-supplied
/// override values for name and/or version. Mirrors `synthesize_root`
/// but uses the new RFC 3986 percent-encoder for the PURL `name`
/// segment so npm-scoped names like `@acme/widget-svc` round-trip
/// correctly through the PURL field.
fn synthesize_root_with_override(
    target_name: &str,
    namespace: &SpdxDocumentNamespace,
    override_name: Option<&str>,
    override_version: Option<&str>,
    root_override: &crate::generate::RootComponentOverride,
) -> (SpdxId, super::packages::SpdxPackage) {
    use super::packages::{
        SpdxExternalRef, SpdxExternalRefCategory, SpdxLicenseField, SpdxPackage,
    };

    let name = override_name.unwrap_or(target_name);
    let version = override_version.unwrap_or("0.0.0");

    // Stable SPDXID — hash the namespace URI + the override values so
    // re-runs with the same override produce the same SPDXID
    // (determinism per FR-010 / VR-077-004). Distinct from the
    // non-override `synthesize_root` SPDXID prefix because the input
    // bytes differ.
    let mut hasher = Sha256::new();
    hasher.update(b"synthetic-root-077\n");
    hasher.update(namespace.as_str().as_bytes());
    hasher.update(b"\nname=");
    hasher.update(name.as_bytes());
    hasher.update(b"\nversion=");
    hasher.update(version.as_bytes());
    let digest = hasher.finalize();
    let encoded = BASE32_NOPAD.encode(&digest);
    let id = SpdxId::synthetic_root(&encoded[..16]);

    // PURL — uses `build_subject_purl` so `--root-purl-type` selects
    // the type segment and `--no-root-purl` returns `None`, in which
    // case we DO NOT emit the `purl` externalRef.
    let purl_opt = root_override.build_subject_purl(name, version);

    // #1402 — an override names the subject; it does not invent a CPE.
    let mut external_refs: Vec<SpdxExternalRef> = Vec::with_capacity(1);
    if let Some(synth_purl) = purl_opt {
        external_refs.push(SpdxExternalRef {
            category: SpdxExternalRefCategory::PackageManager,
            ref_type: "purl".to_string(),
            locator: synth_purl,
            comment: None,
        });
    }
    let root = SpdxPackage {
        spdx_id: id.clone(),
        name: name.to_string(),
        version_info: version.to_string(),
        download_location: "NOASSERTION".to_string(),
        supplier: Some("Organization: waybill contributors".to_string()),
        originator: None,
        files_analyzed: false,
        checksums: Vec::new(),
        license_declared: SpdxLicenseField::NoAssertion,
        license_concluded: SpdxLicenseField::NoAssertion,
        copyright_text: None,
        external_refs,
        annotations: Vec::new(),
        primary_package_purpose: None,
    };
    (id, root)
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;
    use waybill_common::attestation::integrity::TraceIntegrity;
    use waybill_common::attestation::metadata::GenerationContext;
    use waybill_common::resolution::{
        ResolutionEvidence, ResolutionTechnique, ResolvedComponent,
    };
    use waybill_common::types::purl::Purl;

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

    /// Issue #964 regression guard.
    ///
    /// The two view swaps in this file, and `narrow` in `generate/mod.rs`,
    /// hand-copied all 45 `ScanArtifacts` fields. A field added to the struct
    /// compiled fine and was silently dropped, so the same defect was found three
    /// times years apart: `file_inventory_mode` (m671 T010), `file_inventory_stats`
    /// (#934), and all three inventory fields on the SPDX 3 path (#947). The m671
    /// fix even left a comment stating the principle directly above a line that
    /// violated it.
    ///
    /// They now use `..self.clone()`, which carries a new field by construction.
    /// This test cannot prove the *next* field is carried — no test can assert a
    /// property of code not yet written. What it catches is a regression to
    /// hand-copying, by pinning the fields history actually lost.
    #[test]
    fn m964_view_swap_preserves_document_scope_inventory_metadata() {
        let components: Vec<ResolvedComponent> = Vec::new();
        let relationships: Vec<waybill_common::resolution::Relationship> = Vec::new();
        let integrity = TraceIntegrity::default();
        // `file_inventory_stats` is a borrowed `&WalkerStats`, so it needs an
        // owned value outliving the view. Distinctive counts so a dropped field
        // cannot coincidentally match a default.
        let stats = waybill_scan::scan_fs::file_tier::walker::WalkerStats {
            oversize_skipped: 7,
            special_skipped: 11,
            ..Default::default()
        };
        let mut full = mk_artifacts("fixture", &components, &relationships, &integrity);
        full.file_inventory_mode = Some("source-tree");
        full.file_inventory_stats = Some(&stats);

        let narrowed = full.with_components(&components);

        assert_eq!(
            narrowed.file_inventory_mode,
            Some("source-tree"),
            "dropped by the view swap until m671 T010"
        );
        let narrowed_stats = narrowed
            .file_inventory_stats
            .expect("file_inventory_stats was dropped by the view swap (#934's defect)");
        assert_eq!(narrowed_stats.oversize_skipped, 7);
        assert_eq!(narrowed_stats.special_skipped, 11);
        assert_eq!(narrowed.target_name, "fixture", "ordinary fields must survive too");
        assert_eq!(
            narrowed.components.len(),
            components.len(),
            "components is the one field the swap is allowed to change"
        );
    }

    fn mk_artifacts<'a>(
        target_name: &'a str,
        components: &'a [ResolvedComponent],
        relationships: &'a [waybill_common::resolution::Relationship],
        integrity: &'a TraceIntegrity,
    ) -> ScanArtifacts<'a> {
        ScanArtifacts {
            crypto_assets: &[],
            document_facts: &waybill_scan::scan_fs::catalog::facts::NO_DOCUMENT_FACTS,
            target_name,
            components,
            relationships,
            integrity,
            inventory_evidence: &[],
            unresolved_declared_dep_count: 0,
            cross_ecosystem_edges_report: None,
            nix_closure_summary: None,
            nixpkgs_security_summary: None,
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
            resolve_identity: None,
        }
    }

    #[test]
    fn namespace_is_deterministic_for_identical_inputs() {
        let components = vec![mk_component("pkg:cargo/a@1", "a", "1")];
        let integ = empty_integrity();
        let a = SpdxDocumentNamespace::derive(
            &mk_artifacts("demo", &components, &[], &integ),
            "0.1.0",
        );
        let b = SpdxDocumentNamespace::derive(
            &mk_artifacts("demo", &components, &[], &integ),
            "0.1.0",
        );
        assert_eq!(a, b);
    }

    #[test]
    fn namespace_differs_for_different_components() {
        let integ = empty_integrity();
        let c1 = vec![mk_component("pkg:cargo/a@1", "a", "1")];
        let c2 = vec![mk_component("pkg:cargo/b@1", "b", "1")];
        let a = SpdxDocumentNamespace::derive(
            &mk_artifacts("demo", &c1, &[], &integ),
            "0.1.0",
        );
        let b = SpdxDocumentNamespace::derive(
            &mk_artifacts("demo", &c2, &[], &integ),
            "0.1.0",
        );
        assert_ne!(a, b);
    }

    #[test]
    fn namespace_differs_for_different_target_name() {
        let integ = empty_integrity();
        let c = vec![mk_component("pkg:cargo/a@1", "a", "1")];
        let a = SpdxDocumentNamespace::derive(
            &mk_artifacts("project-a", &c, &[], &integ),
            "0.1.0",
        );
        let b = SpdxDocumentNamespace::derive(
            &mk_artifacts("project-b", &c, &[], &integ),
            "0.1.0",
        );
        assert_ne!(a, b);
    }

    #[test]
    fn namespace_differs_for_different_mikebom_version() {
        let integ = empty_integrity();
        let c = vec![mk_component("pkg:cargo/a@1", "a", "1")];
        let a = SpdxDocumentNamespace::derive(
            &mk_artifacts("demo", &c, &[], &integ),
            "0.1.0",
        );
        let b = SpdxDocumentNamespace::derive(
            &mk_artifacts("demo", &c, &[], &integ),
            "0.2.0",
        );
        assert_ne!(a, b);
    }

    #[test]
    fn namespace_starts_with_mikebom_base_uri() {
        let integ = empty_integrity();
        let c = vec![mk_component("pkg:cargo/a@1", "a", "1")];
        let ns = SpdxDocumentNamespace::derive(
            &mk_artifacts("demo", &c, &[], &integ),
            "0.1.0",
        );
        assert!(
            ns.as_str().starts_with(NAMESPACE_BASE),
            "namespace {} should start with {NAMESPACE_BASE}",
            ns.as_str()
        );
    }

    /// Test helper: build a component with a specific `sbom_tier`
    /// for the `build_scope_comment` tests below.
    fn mk_component_with_tier(
        purl: &str,
        tier: Option<&str>,
    ) -> ResolvedComponent {
        let mut c = mk_component(purl, "x", "1");
        c.sbom_tier = tier.map(|s| s.parse().unwrap());
        c
    }

    #[test]
    fn build_scope_comment_emits_artifact_mode_with_phases() {
        let integ = empty_integrity();
        let comps = vec![
            mk_component_with_tier("pkg:cargo/a@1", Some("build")),
            mk_component_with_tier("pkg:cargo/b@1", Some("deployed")),
            mk_component_with_tier("pkg:cargo/c@1", Some("analyzed")),
        ];
        let mut arts = mk_artifacts("demo", &comps, &[], &integ);
        arts.scope_mode = crate::generate::ScopeMode::Artifact;
        let comment = build_scope_comment(&arts);
        assert!(
            comment.starts_with("Scope: artifact"),
            "expected artifact-mode prefix; got: {comment}"
        );
        // Phase order is lexicographic via BTreeSet:
        //   build → "build", deployed → "operations", analyzed → "post-build"
        assert!(
            comment.contains("build, operations, post-build"),
            "expected sorted phase list; got: {comment}"
        );
        assert!(
            comment.contains("waybill:sbom-tier"),
            "expected pointer to per-component annotation; got: {comment}"
        );
    }

    #[test]
    fn build_scope_comment_emits_manifest_mode() {
        let integ = empty_integrity();
        let comps = vec![mk_component_with_tier("pkg:cargo/a@1", Some("source"))];
        let mut arts = mk_artifacts("demo", &comps, &[], &integ);
        arts.scope_mode = crate::generate::ScopeMode::Manifest;
        let comment = build_scope_comment(&arts);
        assert!(
            comment.starts_with("Scope: manifest"),
            "expected manifest-mode prefix; got: {comment}"
        );
    }

    #[test]
    fn build_scope_comment_handles_empty_phases() {
        let integ = empty_integrity();
        let comps = vec![
            mk_component_with_tier("pkg:cargo/a@1", None),
            // Spec 1954: `image` is a real tier with no lifecycle phase.
            mk_component_with_tier("pkg:cargo/b@1", Some("image")),
        ];
        let arts = mk_artifacts("demo", &comps, &[], &integ);
        let comment = build_scope_comment(&arts);
        assert!(
            comment.contains("no lifecycle phases observed"),
            "expected empty-phases degradation; got: {comment}"
        );
    }

    // -----------------------------------------------------------
    // Issue #236 — synthesized-root behavior
    // -----------------------------------------------------------

    fn build_doc_value(arts: &ScanArtifacts<'_>) -> serde_json::Value {
        let cfg = crate::generate::OutputConfig {
            mikebom_version: "0.0.0-test",
            created: chrono::DateTime::parse_from_rfc3339("2026-05-24T00:00:00Z")
                .unwrap()
                .with_timezone(&chrono::Utc),
            overrides: Default::default(),
        };
        let doc = build_document(arts, &cfg);
        serde_json::to_value(&doc).expect("SpdxDocument serializes to JSON")
    }

    #[test]
    fn document_name_follows_described_roots_without_mutating_model() {
        use super::super::document_name::derive;
        use super::super::relationships::SpdxRelationshipType;
        let integrity = empty_integrity();
        let components = vec![
            mk_component("pkg:npm/dependency@9", "dependency", "9"),
            mk_component("pkg:npm/z-root@2", "z-root", "2"),
            mk_component("pkg:npm/a-root@1", "a-root", "1"),
        ];
        let arts = mk_artifacts("tmp.checkout", &components, &[], &integrity);
        let cfg = crate::generate::OutputConfig {
            mikebom_version: "test",
            created: chrono::Utc::now(),
            overrides: Default::default(),
        };
        let mut doc = build_document(&arts, &cfg);
        doc.packages.retain(|p| {
            !p.spdx_id.as_str().starts_with("SPDXRef-DocumentRoot-")
        });
        let z_root = SpdxId::for_purl(&components[1].purl);
        let a_root = SpdxId::for_purl(&components[2].purl);
        doc.document_describes = vec![z_root.clone()];
        doc.relationships = vec![
            SpdxRelationship {
                source: doc.spdx_id.clone(),
                target: a_root.clone(),
                kind: SpdxRelationshipType::Describes,
                comment: None,
            },
            SpdxRelationship {
                source: a_root,
                target: SpdxId::for_purl(&components[0].purl),
                kind: SpdxRelationshipType::Describes,
                comment: None,
            },
        ];
        let before = serde_json::to_value(&doc).unwrap();
        assert_eq!(derive(&doc, &arts, false), "a-root 1, z-root 2");
        assert_eq!(serde_json::to_value(&doc).unwrap(), before);
        doc.packages.reverse();
        doc.relationships.reverse();
        doc.document_describes.push(z_root);
        assert_eq!(derive(&doc, &arts, false), "a-root 1, z-root 2");
        doc.document_describes.clear();
        assert_eq!(derive(&doc, &arts, false), "a-root 1");
    }

    #[test]
    fn document_name_falls_back_for_incomplete_root_metadata_and_dangling_ids() {
        use super::super::document_name::derive;
        use crate::binding::identifiers::Identifier;
        let integrity = empty_integrity();
        let components = vec![mk_component("pkg:npm/root@1", "root", "1")];
        let ids = vec![
            Identifier::parse("git:https://github.com/acme/project.git#refs/tags/v1").unwrap(),
        ];
        let mut arts = mk_artifacts("tmp.checkout", &components, &[], &integrity);
        arts.identifiers = &ids;
        let cfg = crate::generate::OutputConfig {
            mikebom_version: "test",
            created: chrono::Utc::now(),
            overrides: Default::default(),
        };
        let mut doc = build_document(&arts, &cfg);
        for (name, version) in [
            ("", "1"),
            ("  ", "1"),
            ("NOASSERTION", "1"),
            ("root", ""),
            ("root", "  "),
            ("root", "NOASSERTION"),
            ("tmp.checkout", "1"),
            ("root", "tmp.version"),
        ] {
            doc.packages[0].name = name.into();
            doc.packages[0].version_info = version.into();
            assert_eq!(derive(&doc, &arts, false), "acme/project refs/tags/v1");
        }
        doc.packages.clear();
        assert_eq!(derive(&doc, &arts, false), "acme/project refs/tags/v1");
        doc.document_describes.clear();
        doc.relationships.clear();
        assert_eq!(derive(&doc, &arts, false), "acme/project refs/tags/v1");
    }

    #[test]
    fn spdx3_document_name_uses_root_iris_with_shared_fallback_and_ordering() {
        use super::super::document_name::derive_v3;
        use crate::binding::identifiers::Identifier;
        use serde_json::json;
        let integrity = empty_integrity();
        let ids = vec![Identifier::parse("git:https://github.com/acme/project.git#v1").unwrap()];
        let mut arts = mk_artifacts("tmp.checkout", &[], &[], &integrity);
        arts.identifiers = &ids;
        let mut packages = vec![
            json!({"type": "software_Package", "spdxId": "dep", "name": "dependency",
                   "software_packageVersion": "9"}),
            json!({"type": "software_Package", "spdxId": "z", "name": "z-root",
                   "software_packageVersion": "2"}),
            json!({"type": "software_Package", "spdxId": "a", "name": "a-root",
                   "software_packageVersion": "1"}),
        ];
        let mut roots = vec!["z".into(), "a".into(), "z".into()];
        let before = packages.clone();
        assert_eq!(derive_v3(&roots, &packages, &arts, false), "a-root 1, z-root 2");
        assert_eq!(packages, before);
        packages.reverse();
        roots.reverse();
        assert_eq!(derive_v3(&roots, &packages, &arts, false), "a-root 1, z-root 2");
        for invalid in [json!(null), json!(""), json!(" "), json!("NOASSERTION")] {
            packages[0]["software_packageVersion"] = invalid;
            assert_eq!(derive_v3(&roots, &packages, &arts, false), "acme/project v1");
        }
        assert_eq!(derive_v3(&[], &packages, &arts, false), "acme/project v1");
        assert_eq!(derive_v3(&["missing".into()], &packages, &arts, false), "acme/project v1");
        arts.generation_context = GenerationContext::ContainerImageScan;
        arts.root_override.name = Some("image-root".into());
        assert_eq!(derive_v3(&roots, &packages, &arts, false), "image-root");
        arts.user_metadata.scan_target_name = Some("Explicit document".into());
        assert_eq!(derive_v3(&roots, &packages, &arts, false), "Explicit document");
    }

    #[test]
    fn synthesized_root_purl_preserves_colon_like_cdx() {
        // Issue #236 secondary observation: pre-fix the SPDX
        // synthesized-root PURL collapsed `:` to `_` via
        // sanitize_for_coord, producing `pkg:generic/postgres_16@0.0.0`
        // while CDX emitted `pkg:generic/postgres:16@0.0.0` for the
        // same image. Post-fix the SPDX PURL uses encode_purl_segment
        // (the same helper CDX uses) so colon is preserved literal.
        //
        // Two components (a lone one takes the same path since spec 1654).
        let integ = empty_integrity();
        let comps = vec![
            mk_component("pkg:apk/alpine/busybox@1.36", "busybox", "1.36"),
            mk_component("pkg:apk/alpine/musl@1.2", "musl", "1.2"),
        ];
        let arts = mk_artifacts("postgres:16", &comps, &[], &integ);
        let doc = build_doc_value(&arts);
        let packages = doc["packages"].as_array().expect("packages[]");
        let synth = packages
            .iter()
            .find(|p| {
                p["SPDXID"]
                    .as_str()
                    .map(|s| s.starts_with("SPDXRef-DocumentRoot-"))
                    .unwrap_or(false)
            })
            .expect("synthetic root present");
        let purl = synth["externalRefs"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["referenceType"].as_str() == Some("purl"))
            .and_then(|r| r["referenceLocator"].as_str())
            .expect("purl externalRef");
        assert_eq!(
            purl, "pkg:generic/postgres:16@0.0.0",
            "synthesized-root PURL must match CDX shape (colon preserved literal)"
        );
    }

    /// Spec 1654 (#1695, R8): a lone top-level component that is neither a
    /// main module nor named after the target gets a synthetic root, as in
    /// CycloneDX (`metadata.component`) and SPDX 3. Describing the component
    /// itself dropped the root -> component edge from SPDX 2.3 only, which
    /// every single-binary scan reported as a B1 parity gap.
    #[test]
    fn s1654_lone_component_gets_a_synthetic_root_like_cdx_and_spdx3() {
        let integ = empty_integrity();
        let comps = vec![mk_component(
            "pkg:generic/waybill-fixture-bin?file-sha256=00",
            "waybill-fixture-bin",
            "",
        )];
        let arts = mk_artifacts("waybill-fixture-root", &comps, &[], &integ);
        let doc = build_doc_value(&arts);
        let rels = doc["relationships"].as_array().expect("relationships[]");
        let described: Vec<&str> = rels
            .iter()
            .filter(|r| r["relationshipType"].as_str() == Some("DESCRIBES"))
            .filter_map(|r| r["relatedSpdxElement"].as_str())
            .collect();
        assert_eq!(described.len(), 1, "{described:?}");
        assert!(described[0].starts_with("SPDXRef-DocumentRoot-"), "{described:?}");
        let edges: Vec<&str> = rels
            .iter()
            .filter(|r| {
                r["spdxElementId"].as_str() == Some(described[0])
                    && r["relationshipType"].as_str() == Some("DEPENDS_ON")
            })
            .filter_map(|r| r["relatedSpdxElement"].as_str())
            .collect();
        assert_eq!(edges.len(), 1, "the root must depend on the lone component: {rels:#?}");
    }

    /// Spec 2001 (#1634, #1507): a lone component named after the target is
    /// not the root either. CycloneDX never took one (`cyclonedx/metadata.rs`
    /// synthesizes the placeholder; spec 1654's research R8 said otherwise),
    /// and SPDX 3's target-name match is gone, so all three formats describe
    /// the placeholder, which depends on the component.
    #[test]
    fn s2001_a_component_named_after_the_target_is_not_the_root() {
        let integ = empty_integrity();
        let comps = vec![mk_component("pkg:generic/waybill-fixture-root@1.0", "waybill-fixture-root", "1.0")];
        let arts = mk_artifacts("waybill-fixture-root", &comps, &[], &integ);
        let doc = build_doc_value(&arts);
        let rels = doc["relationships"].as_array().unwrap();
        let described: Vec<&str> = rels
            .iter()
            .filter(|r| r["relationshipType"].as_str() == Some("DESCRIBES"))
            .filter_map(|r| r["relatedSpdxElement"].as_str())
            .collect();
        assert_eq!(described.len(), 1, "{described:?}");
        assert!(described[0].starts_with("SPDXRef-DocumentRoot-"), "{described:?}");
        let edges = rels
            .iter()
            .filter(|r| r["spdxElementId"].as_str() == Some(described[0]) && r["relationshipType"].as_str() == Some("DEPENDS_ON"))
            .count();
        assert_eq!(edges, 1, "the root must depend on the component: {rels:#?}");
    }

    #[test]
    fn synthesized_root_has_outgoing_depends_on_to_graph_roots() {
        // Issue #236 primary bug: pre-fix the synthesized root had
        // only the incoming `DESCRIBES` edge — every top-level
        // component was an orphan graph-top with no incoming
        // `DEPENDS_ON`. Post-fix the synthesized root has outgoing
        // `DEPENDS_ON` to every component that nothing else depends
        // on (CDX's primary-dependency fallback mirrored into SPDX
        // 2.3).
        let integ = empty_integrity();
        // Three top-level components (image-scan-shape: no main
        // module, no name match, no inter-component edges).
        let comps = vec![
            mk_component("pkg:apk/alpine/busybox@1.36", "busybox", "1.36"),
            mk_component("pkg:apk/alpine/musl@1.2", "musl", "1.2"),
            mk_component("pkg:apk/alpine/ssl-client@3.18", "ssl-client", "3.18"),
        ];
        let arts = mk_artifacts("alpine:3", &comps, &[], &integ);
        let doc = build_doc_value(&arts);
        let rels = doc["relationships"].as_array().expect("relationships[]");
        let root_id = rels
            .iter()
            .find(|r| r["relationshipType"].as_str() == Some("DESCRIBES"))
            .and_then(|r| r["relatedSpdxElement"].as_str())
            .expect("DESCRIBES edge present");
        let outgoing: Vec<&str> = rels
            .iter()
            .filter(|r| {
                r["spdxElementId"].as_str() == Some(root_id)
                    && r["relationshipType"].as_str() == Some("DEPENDS_ON")
            })
            .filter_map(|r| r["relatedSpdxElement"].as_str())
            .collect();
        assert_eq!(
            outgoing.len(),
            3,
            "expected 3 outgoing DEPENDS_ON edges to the 3 graph-root components, got {outgoing:#?}"
        );
    }

    /// Build a main-module-tagged ResolvedComponent (carries the
    /// `waybill:component-role = "main-module"` annotation that the
    /// emitter drops under `--root-name`). Used by the alpha.35
    /// fallback-gating regression tests below.
    fn mk_main_module(purl: &str, name: &str, version: &str) -> ResolvedComponent {
        let mut c = mk_component(purl, name, version);
        c.extra_annotations.insert(
            "waybill:component-role".to_string(),
            serde_json::Value::String("main-module".to_string()),
        );
        c
    }

    /// Build a ScanArtifacts under `--root-name <name> --root-version
    /// <version>`. Mirrors the production CLI path that sets
    /// `root_override` from the override flags.
    fn mk_artifacts_with_override<'a>(
        target_name: &'a str,
        components: &'a [ResolvedComponent],
        relationships: &'a [waybill_common::resolution::Relationship],
        integrity: &'a TraceIntegrity,
        root_name: &str,
        root_version: &str,
    ) -> ScanArtifacts<'a> {
        let mut arts = mk_artifacts(target_name, components, relationships, integrity);
        arts.root_override = crate::generate::RootComponentOverride {
            name: Some(root_name.to_string()),
            version: Some(root_version.to_string()),
        ..Default::default()
    };
        arts
    }

    #[test]
    fn spdx3_synth_root_does_not_attach_stranded_components() {
        // Milestone 866. The SPDX 3 mirror of the two tests below,
        // which did not exist — and that is why SPDX 3 carried an
        // ungated copy of the issue-#236 fallback long after SPDX 2.3
        // and CDX had been gated.
        //
        // The divergence was invisible until the Go edge fix landed.
        // While the fabricated `main-module -> <every go.sum module>`
        // edges existed, a stranded module sat in `depended_on` and was
        // filtered out. Removing them promoted it to a graph root, and
        // the ungated fallback asserted it as a DIRECT dependency of the
        // root — in SPDX 3 only, while the very same document reported
        // it as an unreachable orphan.
        //
        // Shape mirrors the test below: 1 main module, 1 dep it points
        // at, 1 stranded component nothing references.
        let integ = empty_integrity();
        let main_module = mk_main_module(
            "pkg:golang/github.com/example/waybill-fixture-app@v1.2.3",
            "waybill-fixture-app",
            "v1.2.3",
        );
        let direct_dep = mk_component(
            "pkg:golang/github.com/example/waybill-fixture-dep@v1.0.0",
            "waybill-fixture-dep",
            "v1.0.0",
        );
        let stranded = mk_component(
            "pkg:golang/github.com/example/waybill-fixture-stranded@v0.4.0",
            "waybill-fixture-stranded",
            "v0.4.0",
        );
        let comps = vec![main_module.clone(), direct_dep.clone(), stranded.clone()];
        let rels = vec![waybill_common::resolution::Relationship {
            from: main_module.purl.as_str().to_string(),
            to: direct_dep.purl.as_str().to_string(),
            relationship_type: waybill_common::resolution::RelationshipType::DependsOn,
            provenance: waybill_common::resolution::EnrichmentProvenance {
                source: "test".to_string(),
                data_type: "runtime".to_string(),
            },
        }];
        let arts = mk_artifacts_with_override(
            "fixture-root",
            &comps,
            &rels,
            &integ,
            "fixture-root",
            "9.9.9",
        );
        let cfg = crate::generate::OutputConfig {
            mikebom_version: "0.0.0-test",
            created: chrono::DateTime::parse_from_rfc3339("2026-05-24T00:00:00Z")
                .unwrap()
                .with_timezone(&chrono::Utc),
            overrides: Default::default(),
        };
        let doc = super::super::v3_document::build_document(&arts, &cfg, None)
            .expect("SPDX 3 document builds");
        let graph = doc["@graph"].as_array().expect("@graph");

        let iri_of = |name: &str| -> String {
            graph
                .iter()
                .find(|e| {
                    e["type"].as_str() == Some("software_Package")
                        && e["name"].as_str() == Some(name)
                })
                .and_then(|e| e["spdxId"].as_str())
                .unwrap_or_else(|| panic!("no Package named {name}"))
                .to_string()
        };
        let root_iri = iri_of("fixture-root");
        let stranded_iri = iri_of("waybill-fixture-stranded");

        let root_targets: Vec<&str> = graph
            .iter()
            .filter(|e| {
                e["type"].as_str() == Some("Relationship")
                    && e["from"].as_str() == Some(root_iri.as_str())
                    && e["relationshipType"].as_str() == Some("dependsOn")
            })
            .filter_map(|e| e["to"][0].as_str())
            .collect();

        assert!(
            !root_targets.contains(&stranded_iri.as_str()),
            "the stranded component must not be asserted as a direct \
             dependency of the synthesized root. Got: {root_targets:?}"
        );
        assert_eq!(
            root_targets.len(),
            1,
            "synth root should have exactly one outgoing dependsOn (the \
             retained main module). Got: {root_targets:?}"
        );
    }

    #[test]
    fn synth_root_fallback_skipped_when_alias_rewrite_already_populated_edges() {
        // Regression for the alpha.35 cross-format divergence
        // surfaced after #229 + #236 both shipped. When `--root-name`
        // is active, the milestone-#229 alias rewrite at
        // `document.rs:458-465` maps the dropped main-module's
        // PURL → synth-root SPDXID, so relations originally sourced
        // at the manifest main module become outgoing edges from
        // synth-root. The #236 graph-root fallback (lines 483+)
        // must NOT fire on top of that — otherwise it over-attaches
        // graph-root components (e.g., Go `// indirect` entries the
        // milestone-091 go.sum fallback couldn't inter-link) as
        // direct deps of the override root, diverging from CDX
        // which gates its primary-dep fallback on
        // `target_has_no_edges` symmetrically.
        //
        // Shape: 1 main module (dropped under override) + 1 direct
        // dep the main module points at + 1 orphan indirect (no
        // parent_purl, not in any relationship's `to`). After the
        // fix, synth-root has exactly 1 outgoing DEPENDS_ON (to
        // the direct dep — the aliased relationship). Without the
        // gate, synth-root would also pick up the orphan indirect.
        let integ = empty_integrity();
        let main_module = mk_main_module(
            "pkg:golang/github.com/guacsec/guac@v0.0.0-20260101-abcdef",
            "guac",
            "v0.0.0-20260101-abcdef",
        );
        let direct_dep = mk_component(
            "pkg:golang/github.com/spf13/cobra@v1.10.2",
            "cobra",
            "v1.10.2",
        );
        let orphan_indirect = mk_component(
            "pkg:golang/github.com/golang-jwt/jwt/v4@v4.5.2",
            "jwt",
            "v4.5.2",
        );
        let comps = vec![main_module.clone(), direct_dep.clone(), orphan_indirect];
        let rels = vec![waybill_common::resolution::Relationship {
            from: main_module.purl.as_str().to_string(),
            to: direct_dep.purl.as_str().to_string(),
            relationship_type: waybill_common::resolution::RelationshipType::DependsOn,
            provenance: waybill_common::resolution::EnrichmentProvenance {
                source: "test".to_string(),
                data_type: "runtime".to_string(),
            },
        }];
        let arts = mk_artifacts_with_override(
            "guac",
            &comps,
            &rels,
            &integ,
            "guac",
            "v0.0.0-20260101-abcdef",
        );
        let doc = build_doc_value(&arts);
        let rels = doc["relationships"].as_array().expect("relationships[]");
        let root_id = rels
            .iter()
            .find(|r| r["relationshipType"].as_str() == Some("DESCRIBES"))
            .and_then(|r| r["relatedSpdxElement"].as_str())
            .expect("DESCRIBES edge present");
        let outgoing_targets: Vec<&str> = rels
            .iter()
            .filter(|r| {
                r["spdxElementId"].as_str() == Some(root_id)
                    && r["relationshipType"].as_str() == Some("DEPENDS_ON")
            })
            .filter_map(|r| r["relatedSpdxElement"].as_str())
            .collect();
        assert_eq!(
            outgoing_targets.len(),
            1,
            "synth root should have exactly 1 outgoing DEPENDS_ON \
             (aliased from main-module → cobra); the orphan jwt indirect \
             must NOT be attached. Got: {outgoing_targets:?}"
        );
    }

    #[test]
    fn synth_root_fallback_skipped_when_orphan_components_exist_under_root_name() {
        // Bug-B mirror of the test above: orphan npm packages from
        // a secondary `node_modules/` tree (parent_purl unset by
        // the npm reader because the in-tree link wasn't resolved)
        // must NOT get attached to the synth root under `--root-name`
        // either. Same gate-behavior assertion as above; different
        // PURL ecosystem to lock in the cross-ecosystem coverage.
        let integ = empty_integrity();
        let main_module = mk_main_module(
            "pkg:npm/repro-root@0.0.0",
            "repro-root",
            "0.0.0",
        );
        let direct_dep = mk_component("pkg:npm/axios@1.16.1", "axios", "1.16.1");
        let orphan_a = mk_component("pkg:npm/pg@8.17.2", "pg", "8.17.2");
        let orphan_b = mk_component(
            "pkg:npm/pg-connection-string@2.13.0",
            "pg-connection-string",
            "2.13.0",
        );
        let comps = vec![main_module.clone(), direct_dep.clone(), orphan_a, orphan_b];
        let rels = vec![waybill_common::resolution::Relationship {
            from: main_module.purl.as_str().to_string(),
            to: direct_dep.purl.as_str().to_string(),
            relationship_type: waybill_common::resolution::RelationshipType::DependsOn,
            provenance: waybill_common::resolution::EnrichmentProvenance {
                source: "test".to_string(),
                data_type: "runtime".to_string(),
            },
        }];
        let arts = mk_artifacts_with_override(
            "repro",
            &comps,
            &rels,
            &integ,
            "repro",
            "0.0.0",
        );
        let doc = build_doc_value(&arts);
        let rels = doc["relationships"].as_array().expect("relationships[]");
        let root_id = rels
            .iter()
            .find(|r| r["relationshipType"].as_str() == Some("DESCRIBES"))
            .and_then(|r| r["relatedSpdxElement"].as_str())
            .expect("DESCRIBES edge present");
        let outgoing_targets: Vec<&str> = rels
            .iter()
            .filter(|r| {
                r["spdxElementId"].as_str() == Some(root_id)
                    && r["relationshipType"].as_str() == Some("DEPENDS_ON")
            })
            .filter_map(|r| r["relatedSpdxElement"].as_str())
            .collect();
        assert_eq!(
            outgoing_targets.len(),
            1,
            "synth root should have exactly 1 outgoing DEPENDS_ON \
             (aliased main-module → axios); orphan pg + pg-connection-string \
             must NOT be attached to root. Got: {outgoing_targets:?}"
        );
    }

    #[test]
    fn synthesized_root_excludes_already_depended_on_components_from_fallback() {
        // Mirrors CDX's "components nothing else depends on"
        // filter. Given a transitive relationship `A → B`, the
        // synthesized root should only get an edge to A (the graph
        // root), NOT to B (which is already pointed at by A).
        let integ = empty_integrity();
        let comps = vec![
            mk_component("pkg:apk/alpine/a@1", "a", "1"),
            mk_component("pkg:apk/alpine/b@1", "b", "1"),
        ];
        let rels = vec![waybill_common::resolution::Relationship {
            from: "pkg:apk/alpine/a@1".to_string(),
            to: "pkg:apk/alpine/b@1".to_string(),
            relationship_type: waybill_common::resolution::RelationshipType::DependsOn,
            provenance: waybill_common::resolution::EnrichmentProvenance {
                source: "test".to_string(),
                data_type: "runtime".to_string(),
            },
        }];
        let arts = mk_artifacts("alpine:3", &comps, &rels, &integ);
        let doc = build_doc_value(&arts);
        let rels = doc["relationships"].as_array().expect("relationships[]");
        let root_id = rels
            .iter()
            .find(|r| r["relationshipType"].as_str() == Some("DESCRIBES"))
            .and_then(|r| r["relatedSpdxElement"].as_str())
            .expect("DESCRIBES edge present");
        let outgoing_count = rels
            .iter()
            .filter(|r| {
                r["spdxElementId"].as_str() == Some(root_id)
                    && r["relationshipType"].as_str() == Some("DEPENDS_ON")
            })
            .count();
        assert_eq!(
            outgoing_count, 1,
            "synthetic root should get exactly 1 outgoing edge (to graph-root A); B is already depended on by A"
        );
    }

    // ------------------------------------------------------------------
    // Milestone 153 / Issue #485: hasExtractedLicensingInfos sweep tests
    // ------------------------------------------------------------------
    //
    // Tests for `sweep_extracted_license_refs` + `PLACEHOLDER_EXTRACTED_TEXT`.
    // The sweep closes SPDX 2.3 §10.1 conformance by defining every
    // inline `LicenseRef-*` referenced in any package's license field.
    //
    // Test naming convention matches milestone-152's rpm_file.rs tests.
    // See `specs/153-spdx-license-refs-conformance/` for the spec/plan/
    // tasks.

    /// Helper: construct a minimal `SpdxPackage` with the given license-
    /// declared string wrapped in `SpdxLicenseField::Expression`.
    fn mk_pkg_with_declared(expr: &str) -> super::super::packages::SpdxPackage {
        let mut p = mk_pkg("test");
        p.license_declared =
            super::super::packages::SpdxLicenseField::Expression(expr.to_string());
        p
    }

    /// Helper: minimal `SpdxPackage` with all-NoAssertion licenses.
    /// Constructor field order matches `packages.rs:177` struct
    /// definition; only the license fields are load-bearing for the
    /// milestone-153 sweep tests.
    fn mk_pkg(name: &str) -> super::super::packages::SpdxPackage {
        use super::super::packages::{SpdxLicenseField, SpdxPackage};
        SpdxPackage {
            spdx_id: super::super::ids::SpdxId::document(),
            name: name.to_string(),
            version_info: String::new(),
            download_location: "NOASSERTION".to_string(),
            supplier: None,
            originator: None,
            files_analyzed: false,
            checksums: Vec::new(),
            license_declared: SpdxLicenseField::NoAssertion,
            license_concluded: SpdxLicenseField::NoAssertion,
            copyright_text: None,
            external_refs: Vec::new(),
            annotations: Vec::new(),
            primary_package_purpose: None,
        }
    }

    #[test]
    fn sweep_single_package_single_licenseref() {
        // US1 A2 (liblzma5 case): a single-operand LicenseRef- becomes
        // one entry with name = idstring, extractedText = placeholder.
        let pkg = mk_pkg_with_declared("LicenseRef-PD");
        let entries = sweep_extracted_license_refs(&[pkg], Vec::new());
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].license_id, "LicenseRef-PD");
        assert_eq!(entries[0].name, "PD");
        assert_eq!(entries[0].extracted_text, PLACEHOLDER_EXTRACTED_TEXT);
    }

    #[test]
    fn sweep_single_package_compound_licenseref() {
        // US1 A1 (busybox case): a compound expression yields ONE entry
        // for the LicenseRef- (the GPL-2.0-only portion is a bare SPDX
        // id, not a LicenseRef-, so it's not extracted).
        let pkg = mk_pkg_with_declared("GPL-2.0-only AND LicenseRef-bzip2-1.0.4");
        let entries = sweep_extracted_license_refs(&[pkg], Vec::new());
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].license_id, "LicenseRef-bzip2-1.0.4");
        assert_eq!(entries[0].name, "bzip2-1.0.4");
    }

    #[test]
    fn sweep_dedup_across_multiple_packages() {
        // US1 A3: 4 busybox-family packages all reference the same
        // LicenseRef-bzip2-1.0.4 → exactly ONE entry.
        let pkgs: Vec<_> = ["busybox", "busybox-hwclock", "busybox-syslog", "busybox-udhcpc"]
            .iter()
            .map(|_| mk_pkg_with_declared("GPL-2.0-only AND LicenseRef-bzip2-1.0.4"))
            .collect();
        let entries = sweep_extracted_license_refs(&pkgs, Vec::new());
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].license_id, "LicenseRef-bzip2-1.0.4");
    }

    #[test]
    fn sweep_covers_license_concluded_field() {
        // US1 A5 (cross-field): LicenseRef in licenseConcluded (not
        // licenseDeclared) still yields an entry.
        let mut pkg = mk_pkg("cross-field-test");
        pkg.license_concluded =
            super::super::packages::SpdxLicenseField::Expression(
                "LicenseRef-only-in-concluded".to_string(),
            );
        let entries = sweep_extracted_license_refs(&[pkg], Vec::new());
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].license_id, "LicenseRef-only-in-concluded");
    }

    #[test]
    fn sweep_licenseref_variant_dedups_with_milestone_012() {
        // T012 (repurposed from `sweep_covers_licenseInfoFromFiles_field`
        // per implementation discovery: SpdxPackage does not carry
        // licenseInfoFromFiles because waybill emits filesAnalyzed:
        // false uniformly). This test instead covers the milestone-012
        // hash-fallback SpdxLicenseField::LicenseRef(...) variant: a
        // wholly-non-canonicalizable expression stored as a
        // LicenseRef-<hash> reference in the field, matched by the
        // existing hasExtractedLicensingInfos entry in `existing` →
        // sweep must NOT emit a duplicate placeholder entry.
        let mut pkg = mk_pkg("m012-hash-fallback");
        pkg.license_declared =
            super::super::packages::SpdxLicenseField::LicenseRef(
                "LicenseRef-hash-fallback-abc123".to_string(),
            );
        let existing = vec![SpdxExtractedLicensingInfo {
            license_id: "LicenseRef-hash-fallback-abc123".to_string(),
            extracted_text: "REAL EXTRACTED TEXT FROM M012".to_string(),
            name: "waybill-extracted-license".to_string(),
        }];
        let entries = sweep_extracted_license_refs(&[pkg], existing);
        assert_eq!(entries.len(), 1, "must not duplicate the m012 entry");
        // Milestone-012 entry wins — real text preserved, not overwritten
        // with placeholder.
        assert_eq!(
            entries[0].extracted_text,
            "REAL EXTRACTED TEXT FROM M012"
        );
    }

    #[test]
    fn sweep_dedup_with_milestone_012_entry() {
        // US1 A6 + FR-005: existing entry with real text wins over
        // placeholder for the same licenseId. Different from the test
        // above: this variant tests the case where the SpdxPackage's
        // license field is an Expression containing a LicenseRef
        // (milestone-152's inline injection path) AND the milestone-012
        // path already emitted an entry for the same id.
        let pkg = mk_pkg_with_declared("GPL-2.0-only AND LicenseRef-shared");
        let existing = vec![SpdxExtractedLicensingInfo {
            license_id: "LicenseRef-shared".to_string(),
            extracted_text: "REAL EXTRACTED TEXT".to_string(),
            name: "shared-license-actual-name".to_string(),
        }];
        let entries = sweep_extracted_license_refs(&[pkg], existing);
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].extracted_text, "REAL EXTRACTED TEXT");
        assert_eq!(entries[0].name, "shared-license-actual-name");
    }

    #[test]
    fn sweep_ignores_document_ref_prefixed() {
        // Edge Case per spec: `DocumentRef-<doc>:LicenseRef-<id>` compound
        // refers to a LicenseRef defined in ANOTHER document. waybill's
        // sweep MUST NOT emit an entry for it (that would be technically
        // incorrect — the entry belongs in the OTHER document).
        let pkg = mk_pkg_with_declared("MIT AND DocumentRef-external:LicenseRef-foo");
        let entries = sweep_extracted_license_refs(&[pkg], Vec::new());
        assert_eq!(
            entries.len(),
            0,
            "DocumentRef-prefixed LicenseRef must not be swept"
        );
    }

    #[test]
    fn sweep_covers_nested_compound_structure() {
        // Edge Case per spec: nested parens + mixed operators. Both
        // LicenseRefs must be extracted regardless of surroundings.
        let pkg = mk_pkg_with_declared(
            "MIT AND LicenseRef-foo OR (LicenseRef-bar AND Apache-2.0)",
        );
        let entries = sweep_extracted_license_refs(&[pkg], Vec::new());
        assert_eq!(entries.len(), 2);
        // Sorted lex by license_id per determinism guarantee.
        assert_eq!(entries[0].license_id, "LicenseRef-bar");
        assert_eq!(entries[1].license_id, "LicenseRef-foo");
    }

    #[test]
    fn sweep_no_licenserefs_returns_empty_vec() {
        // US2 A2 + FR-006: no LicenseRef-* anywhere → returned Vec is
        // empty. Combined with the SpdxDocument's serde
        // `skip_serializing_if = "Vec::is_empty"`, this guarantees the
        // `hasExtractedLicensingInfos` JSON key is ABSENT from happy-
        // path output — byte-identity preserved for cargo/npm/go/pip
        // scans that never trigger milestone-152's fallback.
        let pkgs = vec![
            mk_pkg_with_declared("MIT"),
            mk_pkg_with_declared("Apache-2.0 AND GPL-2.0-only"),
        ];
        let entries = sweep_extracted_license_refs(&pkgs, Vec::new());
        assert!(entries.is_empty(), "no LicenseRefs → empty Vec");
    }

    #[test]
    fn placeholder_text_matches_wire_contract() {
        // Milestone-153 Clarifications Q1 wire contract: the placeholder
        // string is byte-locked. Any accidental future edit to the const
        // trips this test. Downstream consumers may pattern-match on
        // this exact string (see the const's doc comment for a jq
        // recipe).
        let expected = "License text not extracted by waybill. Consult the \
             original package (e.g., /usr/share/licenses/<name>/ on \
             Debian/RPM, or upstream project source) for the full text.";
        assert_eq!(PLACEHOLDER_EXTRACTED_TEXT, expected);
    }
}
