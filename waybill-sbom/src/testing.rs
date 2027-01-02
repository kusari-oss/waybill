//! Test builders shared with other crates' tests (spec 2025 phase 4h),
//! behind the `testing` feature.

use waybill_common::resolution::{ResolutionEvidence, ResolutionTechnique, ResolvedComponent};
use waybill_common::types::purl::Purl;

/// A component with `purl_str`'s name and version and every other field
/// empty; moved from `enrich::depsdev_source`'s tests.
pub fn make_component(purl_str: &str) -> ResolvedComponent {
    let purl = Purl::new(purl_str).expect("valid purl");
    ResolvedComponent {
        build_inclusion: None,
        artifact_presence: None,
        scope_evidence: None,
        name: purl.name().to_string(),
        version: purl.version().unwrap_or("0.0.0").to_string(),
        purl,
        evidence: ResolutionEvidence {
            technique: ResolutionTechnique::UrlPattern,
            confidence: 0.9,
            source_connection_ids: vec![],
            source_file_paths: vec![],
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
