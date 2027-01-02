//! SPDX 3.0.1 `software_Package` element builder (milestone 011).
//!
//! Per `data-model.md` Element Catalog §`software_Package`:
//! emits one Package per discovered component with `name`,
//! `software_packageVersion`, `software_packageUrl`,
//! `verifiedUsing[]` (Hash value-objects), `software_homePage`,
//! `software_sourceInfo`, `software_downloadLocation`, and the
//! Package's `externalIdentifier[]` (PURL + any fully-resolved
//! CPE 2.3 vectors).
//!
//! Output is deterministically ordered by `spdxId`. The IRI for
//! each Package is `<doc IRI>/pkg-<base32(SHA256(<purl>))[..16]>`,
//! identical to the milestone-010 stub's derivation.

use std::collections::BTreeMap;

use data_encoding::BASE32_NOPAD;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use waybill_common::resolution::ResolvedComponent;

use super::v3_agents::PackageAgentAttachments;
use super::v3_external_ids::build_external_identifiers_for;
use super::v3_id_type_map::map_scheme_to_vocab;

/// Build the PURL → Package-IRI lookup table. Used as a first
/// pass by `v3_document::build_document` so Agent and License
/// builders can reference Package IRIs before Packages are
/// composed.
pub fn build_iri_lookup(
    components: &[ResolvedComponent],
    doc_iri: &str,
) -> BTreeMap<String, String> {
    let mut lookup: BTreeMap<String, String> = BTreeMap::new();
    for c in components {
        let purl_str = c.purl.as_str();
        let pkg_iri = format!("{doc_iri}/pkg-{}", hash_prefix(purl_str.as_bytes(), 16));
        lookup.insert(purl_str.to_string(), pkg_iri);
    }
    lookup
}

/// Build the `software_Package` elements for a scan plus the
/// PURL → IRI lookup needed by relationship/license/agent
/// builders. Returns `(packages, package_iri_by_purl)` with
/// packages already sorted by `spdxId` for determinism.
///
/// `agent_attachments` (per-package `suppliedBy`/`originatedBy`)
/// comes from `v3_agents::build_agents` and is inlined onto each
/// Package — SPDX 3 puts these as direct Artifact_props fields,
/// not Relationship edges.
pub fn build_packages(
    components: &[ResolvedComponent],
    doc_iri: &str,
    creation_info_id: &str,
    agent_attachments: &BTreeMap<String, PackageAgentAttachments>,
    component_identifiers: &[crate::binding::identifiers::component_id::ComponentIdentifierFlag],
    match_counts: &mut BTreeMap<usize, usize>,
    // #1002: honour `--no-hashes`. CycloneDX gates its `hashes[]` on
    // this and SPDX 2.3 gates its `checksums[]`; SPDX 3 did not receive
    // the flag at all and emitted `verifiedUsing[]` unconditionally, so
    // a scan run with hashes suppressed still leaked them on this one
    // path.
    include_hashes: bool,
) -> (Vec<Value>, BTreeMap<String, String>) {
    let mut package_iri_by_purl: BTreeMap<String, String> = BTreeMap::new();
    let mut packages: Vec<Value> = Vec::with_capacity(components.len());

    // Spec 1536 (V4): one element per PURL, as in SPDX 2.3: a library two
    // packages vendor is one element each owner `contains`.
    let mut seen: std::collections::HashSet<&str> = std::collections::HashSet::new();
    for c in components {
        let purl_str = c.purl.as_str();
        if !seen.insert(purl_str) {
            continue;
        }
        let pkg_iri = format!("{doc_iri}/pkg-{}", hash_prefix(purl_str.as_bytes(), 16));
        package_iri_by_purl.insert(purl_str.to_string(), pkg_iri.clone());

        // Milestone 133 US1.C: file-tier components emit as a
        // distinct element type per research §"SPDX 3 element type
        // for file-tier components" (FR-001). Detect the
        // `waybill:component-tier = "file"` annotation and emit
        // `software_File` instead of the regular package element
        // type; suppress `software_packageUrl` per FR-009.
        let is_file_tier = c
            .extra_annotations
            .get(waybill_scan::scan_fs::file_tier::COMPONENT_TIER_KEY)
            .and_then(|v| v.as_str())
            == Some(waybill_scan::scan_fs::file_tier::COMPONENT_TIER_FILE_VALUE);

        let mut pkg = serde_json::Map::new();
        // Spec 1535 (#1565): a declared dataset is the Dataset profile's
        // `dataset_DatasetPackage`, a `software_Package` subclass.
        let is_dataset = crate::generate::cyclonedx::builder::is_dataset(c);
        let element_type = if is_file_tier {
            "software_File"
        } else if is_dataset {
            "dataset_DatasetPackage"
        } else {
            "software_Package"
        };
        pkg.insert("type".to_string(), json!(element_type));
        pkg.insert("spdxId".to_string(), json!(pkg_iri));
        pkg.insert("creationInfo".to_string(), json!(creation_info_id));
        pkg.insert("name".to_string(), json!(c.name));
        // A `software_File` has no version property; a file-tier component's
        // version (spec 2017's profile-derived one) is not written here.
        if !c.version.is_empty() && !is_file_tier {
            pkg.insert("software_packageVersion".to_string(), json!(c.version));
        }
        if !is_file_tier {
            pkg.insert("software_packageUrl".to_string(), json!(purl_str));
        }

        // Milestone 053 FR-001a (SPDX 3.0.1): components carrying
        // `waybill:component-role: main-module` (catalog row C40) are
        // the workspace's main-module — set the native SPDX 3.0.1
        // `software_primaryPurpose: "application"` field per the
        // schema's `prop_software_SoftwareArtifact_software_primaryPurpose`
        // definition.
        //
        // Milestone 104 — binary-reader-discovered components also
        // populate `software_primaryPurpose` from their `BinaryRole`
        // classification. Mapping per
        // `specs/104-binary-role-classification/contracts/binary-role-cross-format-mapping.md`:
        // Application→"application", SharedLibrary→"library",
        // Object→"file", Other→omitted.
        let primary_purpose = match c.binary_role {
            Some(waybill_common::resolution::BinaryRole::Application) => Some("application"),
            Some(waybill_common::resolution::BinaryRole::SharedLibrary)
            | Some(waybill_common::resolution::BinaryRole::StaticLibrary) => Some("library"),
            Some(waybill_common::resolution::BinaryRole::Object) => Some("file"),
            Some(waybill_common::resolution::BinaryRole::Archive) => Some("archive"),
            Some(waybill_common::resolution::BinaryRole::Other) => None,
            None => {
                if c.extra_annotations
                    .get("waybill:component-role")
                    .and_then(|v| v.as_str())
                    == Some("main-module")
                {
                    Some("application")
                } else {
                    None
                }
            }
        };
        // Spec 1533 FR-002 (research R8): test payload in an installed tree is
        // `test` first; the role it would otherwise carry is kept as an
        // additional purpose, so nothing milestone 104 emitted is lost.
        if is_dataset {
            // FR-006 (research R6): nothing in a download declaration says
            // what kind of data it is.
            pkg.insert("software_primaryPurpose".to_string(), json!("data"));
            pkg.insert("dataset_datasetType".to_string(), json!(["noAssertion"]));
        } else if waybill_scan::scan_fs::test_scope::scoped_by_this_feature(c) {
            pkg.insert("software_primaryPurpose".to_string(), json!("test"));
            if let Some(p) = primary_purpose {
                pkg.insert("software_additionalPurpose".to_string(), json!([p]));
            }
        } else if let Some(p) = primary_purpose {
            pkg.insert("software_primaryPurpose".to_string(), json!(p));
        }

        // verifiedUsing[] — Hash value-objects, one per integrity
        // checksum waybill computed. SPDX 3's algorithm enum uses
        // lowercase-with-no-hyphen form (`sha256`, `sha1`, `md5`).
        // See `prop_Hash_algorithm` in the bundled schema.
        if include_hashes && !c.hashes.is_empty() {
            let mut hashes: Vec<Value> = c
                .hashes
                .iter()
                .map(|h| {
                    json!({
                        "type": "Hash",
                        "algorithm": spdx3_algorithm_name(h.algorithm),
                        "hashValue": h.value.as_str(),
                    })
                })
                .collect();
            // Deterministic ordering inside the array per
            // data-model.md §"Deterministic ordering rules".
            hashes.sort_by(|a, b| {
                let key = |v: &Value| -> (String, String) {
                    (
                        v["algorithm"].as_str().unwrap_or("").to_string(),
                        v["hashValue"].as_str().unwrap_or("").to_string(),
                    )
                };
                key(a).cmp(&key(b))
            });
            pkg.insert("verifiedUsing".to_string(), json!(hashes));
        }

        // software_homePage / software_sourceInfo / software_downloadLocation
        // — populated from the first matching CycloneDX
        // externalReferences entry per A9/A10/A11. The kinds with no
        // scalar slot go to the package's externalRef[] per A14/A15/A16
        // (#799), in the order `normalize_external_references` left them.
        let mut ext_refs: Vec<serde_json::Value> = Vec::new();
        for r in &c.external_references {
            match r.ref_type.as_str() {
                "homepage" | "website" => {
                    pkg.entry("software_homePage")
                        .or_insert_with(|| json!(r.url));
                }
                "vcs" => {
                    pkg.entry("software_sourceInfo")
                        .or_insert_with(|| json!(r.url));
                }
                "distribution" => {
                    pkg.entry("software_downloadLocation")
                        .or_insert_with(|| json!(r.url));
                }
                kind => {
                    if let Some(ref_type) = spdx3_external_ref_type(kind) {
                        ext_refs.push(json!({
                            "type": "ExternalRef",
                            "externalRefType": ref_type,
                            "locator": [r.url],
                        }));
                    }
                }
            }
        }
        if !ext_refs.is_empty() {
            pkg.insert("externalRef".to_string(), json!(ext_refs));
        }

        // externalIdentifier[] — the installed PURL, the source
        // package's PURL when the OS metadata recorded one (#1248),
        // plus any fully-resolved CPE vectors. Delegated to
        // v3_external_ids::build_external_identifiers_for so the
        // shape is owned by one module.
        let mut ext_ids = build_external_identifiers_for(c);
        // Milestone 133 US1.C: filter out the `packageUrl` entries
        // for file-tier components per FR-009. This now also covers
        // the #1248 source-package entry, correctly: a file-tier
        // component is never an OS package, so it never carries one,
        // and if one ever appeared it would be as bogus as the
        // placeholder PURL this drops. CPE entries (and any
        // operator-supplied identifiers) stay; only the placeholder
        // PURL is suppressed.
        if is_file_tier {
            ext_ids.retain(|v| {
                v.get("externalIdentifierType").and_then(|s| s.as_str())
                    != Some("packageUrl")
            });
        }
        // Milestone 076 — append per-component user-defined
        // identifiers after the pre-existing PURL/CPE entries.
        // Milestone 079 — every appended entry's
        // `externalIdentifierType` MUST come from the SPDX 3
        // controlled vocabulary; vocab-named user schemes (e.g.,
        // `cve`) pass through verbatim, non-vocab user schemes
        // (e.g., `jira`) map to `other` with the original scheme
        // preserved on the `comment` field per FR-003.
        for (idx, flag) in component_identifiers.iter().enumerate() {
            if flag.selector_purl == c.purl.as_str() {
                *match_counts.entry(idx).or_insert(0) += 1;
                let mapping = map_scheme_to_vocab(&flag.scheme, flag.value.as_str());
                let mut entry = serde_json::Map::new();
                entry.insert("type".to_string(), json!("ExternalIdentifier"));
                entry.insert(
                    "externalIdentifierType".to_string(),
                    json!(mapping.vocab_type.as_str()),
                );
                entry.insert("identifier".to_string(), json!(flag.value.as_str()));
                if let Some(comment) = mapping.comment {
                    entry.insert("comment".to_string(), json!(comment));
                }
                ext_ids.push(Value::Object(entry));
            }
        }
        // Milestone 079 / VR-079-006 — sort by
        // `(externalIdentifierType, identifier, comment)` to keep
        // determinism + dedup correct when two identifiers map to
        // the same vocab+identifier but differ only in
        // original-scheme provenance.
        ext_ids.sort_by(|a, b| {
            let key = |v: &Value| -> (String, String, String) {
                (
                    v.get("externalIdentifierType")
                        .and_then(|s| s.as_str())
                        .unwrap_or("")
                        .to_string(),
                    v.get("identifier")
                        .and_then(|s| s.as_str())
                        .unwrap_or("")
                        .to_string(),
                    v.get("comment")
                        .and_then(|s| s.as_str())
                        .unwrap_or("")
                        .to_string(),
                )
            };
            key(a).cmp(&key(b))
        });
        ext_ids.dedup_by(|a, b| {
            let key = |v: &Value| -> (String, String, String) {
                (
                    v.get("externalIdentifierType")
                        .and_then(|s| s.as_str())
                        .unwrap_or("")
                        .to_string(),
                    v.get("identifier")
                        .and_then(|s| s.as_str())
                        .unwrap_or("")
                        .to_string(),
                    v.get("comment")
                        .and_then(|s| s.as_str())
                        .unwrap_or("")
                        .to_string(),
                )
            };
            key(a) == key(b)
        });
        if !ext_ids.is_empty() {
            pkg.insert("externalIdentifier".to_string(), json!(ext_ids));
        }

        // suppliedBy / originatedBy — per-Package Agent attachments.
        // SPDX 3 puts these as Artifact_props properties, not
        // Relationship edges (unlike SPDX 2.3).
        if let Some(attach) = agent_attachments.get(&pkg_iri) {
            if let Some(iri) = &attach.supplied_by {
                pkg.insert("suppliedBy".to_string(), json!(iri));
            }
            if !attach.originated_by.is_empty() {
                pkg.insert("originatedBy".to_string(), json!(attach.originated_by));
            }
        }

        packages.push(Value::Object(pkg));
    }

    // Milestone 119 phase-2 — append supplement-declared services as
    // SPDX 3 `software_Package` elements tagged via the existing C40
    // waybill annotation pattern per research Decision 4. The
    // standalone SPDX 3.0.1 stable schema doesn't carry a Service
    // element type usable across consumer tooling; the C40 fallback
    // pattern preserves consumer interoperability with the SPDX 2.3
    // projection. The supplement bom-ref / name seeds the IRI hash;
    // the resulting IRI is stable across runs.
    if let Some(services) = crate::supplement::current_services() {
        for svc in &services {
            packages.push(supplement_service_to_v3_package(svc, doc_iri, creation_info_id));
        }
    }

    // Deterministic ordering by spdxId (data-model.md §"Deterministic
    // ordering rules").
    packages.sort_by(|a, b| {
        let key = |v: &Value| v["spdxId"].as_str().unwrap_or("").to_string();
        key(a).cmp(&key(b))
    });

    (packages, package_iri_by_purl)
}

fn supplement_service_to_v3_package(
    svc: &crate::supplement::SupplementService,
    doc_iri: &str,
    creation_info_id: &str,
) -> Value {
    let id_seed = svc.bom_ref.as_deref().unwrap_or(svc.name.as_str());
    let pkg_iri = format!("{doc_iri}/pkg-{}", hash_prefix(id_seed.as_bytes(), 16));
    let mut pkg = serde_json::Map::new();
    pkg.insert("type".to_string(), json!("software_Package"));
    pkg.insert("spdxId".to_string(), json!(pkg_iri));
    pkg.insert("creationInfo".to_string(), json!(creation_info_id));
    pkg.insert("name".to_string(), json!(svc.name));
    if let Some(desc) = &svc.description {
        pkg.insert("description".to_string(), json!(desc));
    }
    // Endpoints surface on `software_homePage` when there's exactly
    // one; otherwise they ride a waybill-namespaced extension below.
    // The SPDX 3.0.1 stable schema has no native `endpoints[]` slot.
    if let Some(endpoints) = &svc.endpoints {
        if endpoints.len() == 1 {
            pkg.insert("software_homePage".to_string(), json!(endpoints[0]));
        }
    }
    Value::Object(pkg)
}

/// Return the IRI for a supplement-declared service package. Used by
/// `v3_document::build_document` to construct Annotation elements
/// targeting the service after `build_packages` has already emitted
/// the Package itself.
pub fn supplement_service_iri(svc: &crate::supplement::SupplementService, doc_iri: &str) -> String {
    let id_seed = svc.bom_ref.as_deref().unwrap_or(svc.name.as_str());
    format!("{doc_iri}/pkg-{}", hash_prefix(id_seed.as_bytes(), 16))
}

/// Deterministic base32 prefix of SHA-256(input). Used for IRI path
/// segments. Identical to the helper in v3_stub.rs.
fn hash_prefix(input: &[u8], chars: usize) -> String {
    let digest = Sha256::digest(input);
    let encoded = BASE32_NOPAD.encode(&digest);
    encoded[..chars].to_string()
}

/// Convert a waybill `HashAlgorithm` to the SPDX 3 `Hash.algorithm`
/// enum value (lowercase, no hyphens) per `prop_Hash_algorithm` in
/// the bundled schema.
fn spdx3_algorithm_name(algo: waybill_common::types::hash::HashAlgorithm) -> &'static str {
    use waybill_common::types::hash::HashAlgorithm;
    match algo {
        HashAlgorithm::Sha1 => "sha1",
        HashAlgorithm::Sha256 => "sha256",
        HashAlgorithm::Sha512 => "sha512",
        HashAlgorithm::Md5 => "md5",
    }
}

/// SPDX 3.0.1 `externalRefType` for a reference kind that has no scalar
/// slot on `software_Package` (#799, catalog rows A14–A16).
///
/// `attestation` is `buildMeta`, not `secureSoftwareAttestation`. The
/// references waybill derives under that kind are deps.dev `ATTESTATION`
/// links, and those resolve to SLSA provenance (measured on npm packages,
/// 2026-10-05: predicate `https://slsa.dev/provenance/v1`). SPDX defines
/// `buildMeta` as build metadata for a published package, and
/// `secureSoftwareAttestation` as an SSDF development-practices attestation
/// form, which a provenance statement is not.
fn spdx3_external_ref_type(kind: &str) -> Option<&'static str> {
    match kind {
        "issue-tracker" => Some("issueTracker"),
        "documentation" => Some("documentation"),
        "attestation" => Some("buildMeta"),
        _ => None,
    }
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;
    use crate::generate::openvex::tests::mk_component;
    use waybill_common::resolution::{BinaryRole, LifecycleScope};

    fn purposes(c: ResolvedComponent) -> (Option<Value>, Option<Value>) {
        let (pkgs, _) = build_packages(&[c], "https://x/doc", "_:ci", &BTreeMap::new(), &[], &mut BTreeMap::new(), true);
        (pkgs[0].get("software_primaryPurpose").cloned(), pkgs[0].get("software_additionalPurpose").cloned())
    }

    /// Spec 1533 FR-002 (research R8): `test` first, the role kept.
    #[test]
    fn a_test_scoped_binary_keeps_its_role_as_an_additional_purpose() {
        let mut c = mk_component("pkg:generic/t?file-sha256=1");
        c.binary_role = Some(BinaryRole::Application);
        assert_eq!(purposes(c.clone()), (Some(json!("application")), None));
        c.lifecycle_scope = Some(LifecycleScope::Test);
        // Test-scoped by a reader, not by spec 1533: unchanged.
        assert_eq!(purposes(c.clone()), (Some(json!("application")), None));
        c.extra_annotations.insert("waybill:lifecycle-scope-derivation".into(), json!("ctest-declaration"));
        assert_eq!(purposes(c.clone()), (Some(json!("test")), Some(json!(["application"]))));
        c.binary_role = None;
        assert_eq!(purposes(c), (Some(json!("test")), None));
    }
}
