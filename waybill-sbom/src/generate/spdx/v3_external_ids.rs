//! SPDX 3.0.1 `ExternalIdentifier` value-object builder (milestone 011).
//!
//! Per `data-model.md` Element Catalog §`ExternalIdentifier`:
//! every emitted `software_Package` carries an `externalIdentifier`
//! list with exactly one PURL entry (`externalIdentifierType:
//! "purl"`) plus zero-or-more CPE 2.3 entries
//! (`externalIdentifierType: "cpe23"`) — one per fully-resolved
//! candidate. Unresolved CPE candidates land in an `Annotation`
//! per the C19 split (research.md §R3 / §R5).
//!
//! `ExternalIdentifier` is value-typed (no `spdxId`); the JSON
//! shape is `{type, externalIdentifierType, identifier}`.

use waybill_scan::cpe::is_fully_resolved_cpe23;
use serde_json::{json, Value};

use waybill_common::resolution::ResolvedComponent;

/// Build the `externalIdentifier[]` list for one component.
///
/// Always includes a `purl` entry. Includes one `cpe23` entry per
/// fully-resolved CPE in `component.cpes`. Sorted by
/// `(externalIdentifierType, identifier, comment)` for determinism
/// per milestone-079 research §4 + VR-079-006. The third sort
/// component matters when callers append entries that carry
/// `comment` strings (e.g., the milestone-079 `--component-id`
/// path). For the entries this function emits today (packageUrl /
/// cpe23 — both vocab values, no comment), the third component is
/// always the empty string and the sort behavior is identical to
/// pre-079.
pub fn build_external_identifiers_for(component: &ResolvedComponent) -> Vec<Value> {
    let mut entries: Vec<Value> = Vec::new();

    // PURL — the installed package's own, always present. A second
    // `packageUrl` entry follows for OS packages that record a source
    // package (#1248). SPDX 3 vocabulary names the
    // PURL externalIdentifierType `"packageUrl"` (per
    // `prop_ExternalIdentifier_externalIdentifierType` enum in the
    // bundled schema); "purl" is not a valid value.
    entries.push(json!({
        "type": "ExternalIdentifier",
        "externalIdentifierType": "packageUrl",
        "identifier": component.purl.as_str(),
    }));

    // #1248 — the source package this binary package was built
    // from, as a second `packageUrl` entry. SPDX 3 places no
    // cardinality limit on `externalIdentifier[]` (unlike the
    // single-valued `software_packageUrl` field, which keeps the
    // installed PURL). The two are told apart by the `arch=source`
    // qualifier purl-spec defines for the purpose, and by the
    // comment, which also keeps them deterministically ordered under
    // the `(type, identifier, comment)` sort below.
    if let Some(source_purl) = component
        .extra_annotations
        .get(waybill_catalog::os_source_package::ANN_SOURCE_PACKAGE)
        .and_then(|v| v.as_str())
    {
        entries.push(json!({
            "type": "ExternalIdentifier",
            "externalIdentifierType": "packageUrl",
            "identifier": source_purl,
            "comment": waybill_catalog::os_source_package::SOURCE_PACKAGE_COMMENT,
        }));
    }

    // CPE 2.3 — one entry per fully-resolved candidate. A "fully
    // resolved" CPE 2.3 vector has no wildcards (`*` or `-`) in
    // any of the 11 required attribute slots: cpe:2.3:part:vendor:
    // product:version:update:edition:language:sw_edition:target_sw:
    // target_hw:other. waybill's `cpes` array contains the
    // synthesized candidate set; entries that pass the
    // resolution check land here, the rest go to the C19
    // Annotation (build_component_annotations in US2).
    // Milestone 1377 (FR-008) — on a closure component, the comment says
    // where the CPE came from. One source covers all of a component's CPEs:
    // a declared CPE is its only one, and curated candidates all come from
    // the table.
    let source = crate::generate::cpe_source::cpe_source(component);
    for cpe in &component.cpes {
        if is_fully_resolved_cpe23(cpe.as_str()) {
            let mut entry = json!({
                "type": "ExternalIdentifier",
                "externalIdentifierType": "cpe23",
                "identifier": cpe,
            });
            if let Some(s) = source {
                entry["comment"] = json!(s.comment());
            }
            entries.push(entry);
        }
    }

    // Deterministic order: by (type, identifier, comment) per
    // milestone-079 research §4 + VR-079-006. The `comment` slot is
    // populated by the milestone-079 mapping at appended call sites
    // (`v3_packages.rs::build_packages` + `v3_document.rs`); locally
    // emitted PURL/CPE entries don't carry a comment, so they sort
    // by `unwrap_or("")` exactly as pre-079.
    entries.sort_by(|a, b| {
        let key = |v: &Value| -> (String, String, String) {
            (
                v["externalIdentifierType"].as_str().unwrap_or("").to_string(),
                v["identifier"].as_str().unwrap_or("").to_string(),
                v.get("comment").and_then(|s| s.as_str()).unwrap_or("").to_string(),
            )
        };
        key(a).cmp(&key(b))
    });

    entries
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;

    /// Milestone 1377 T024 — the `cpe23` identifier carries the provenance
    /// comment on a closure component, and none otherwise.
    #[test]
    fn m1377_the_cpe23_identifier_comment_states_its_source() {
        use waybill_scan::scan_fs::package_db::nix::closure::identifiers as ids;
        let mut c = crate::generate::graph_completeness::test_support::mk_component(
            "pkg:generic/bash@5.3p9",
        );
        c.cpes = vec![waybill_common::types::cpe::Cpe::parse("cpe:2.3:a:gnu:bash:5.3:9:*:*:*:*:*:*").unwrap()];
        let cpe_comments = |c: &ResolvedComponent| -> Vec<Option<String>> {
            build_external_identifiers_for(c)
                .into_iter()
                .filter(|e| e["externalIdentifierType"] == "cpe23")
                .map(|e| e.get("comment").and_then(|v| v.as_str()).map(str::to_string))
                .collect()
        };
        assert_eq!(cpe_comments(&c), vec![None]);
        c.extra_annotations.insert(
            ids::ANN_DECLARED_CPE.to_string(),
            ids::provenance(ids::JoinBasis::NameVersion, Some("cpe:2.3:a:gnu:bash:5.3p9:*:*:*:*:*:*:*")),
        );
        assert_eq!(
            cpe_comments(&c),
            vec![Some("CPE declared by nixpkgs meta.identifiers.cpe".to_string())]
        );
    }
}
