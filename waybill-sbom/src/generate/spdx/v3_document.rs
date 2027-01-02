//! SPDX 3.0.1 JSON-LD document builder (milestone 011).
//!
//! Top-level entry point — composes Packages, Relationships,
//! LicenseExpressions, Agents, Annotations, and the SpdxDocument
//! root element into one `@graph`. Per `data-model.md` §"Element
//! catalog" + §"Deterministic ordering rules".
//!
//! See `specs/011-spdx-3-full-support/data-model.md` for the
//! authoritative element catalog.

use data_encoding::BASE32_NOPAD;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use waybill_common::resolution::ResolvedComponent;

use crate::generate::spdx::v3_id_type_map::map_scheme_to_vocab;
use crate::generate::{OutputConfig, ScanArtifacts};

const SPDX_3_CONTEXT: &str = "https://spdx.org/rdf/3.0.1/spdx-context.jsonld";
const IRI_BASE: &str = "https://waybill.kusari.dev/spdx3/";
const CREATION_INFO_ID: &str = "_:creation-info";

/// Build a complete SPDX 3.0.1 JSON-LD document from a scan.
///
/// `@graph` ordering (data-model.md §"Deterministic ordering rules"):
/// 1. CreationInfo (single)
/// 2. Tool
/// 3. SpdxDocument (+ optional `externalRef` to the OpenVEX sidecar)
/// 4. software_Package elements (sorted by spdxId)
/// 5. Organization / Person elements (sorted by spdxId)
/// 6. simplelicensing_LicenseExpression elements (sorted by spdxId)
/// 7. Relationship elements (sorted by spdxId)
/// 8. Annotation elements (sorted by spdxId)
///
/// `openvex_locator`: relative path the OpenVEX sidecar will land
/// at on disk, when the scan produced at least one advisory. When
/// `None`, no ExternalRef is injected. The sidecar itself is built
/// + emitted by the serializer wrapper in `mod.rs`, not here.
pub fn build_document(
    scan: &ScanArtifacts<'_>,
    cfg: &OutputConfig,
    openvex_locator: Option<&str>,
) -> anyhow::Result<Value> {
    // Milestone 077 — when override is active, build a filtered view
    // of `scan` that drops manifest-derived main-module components
    // BEFORE per-package emission (clean replacement per Q2 / FR-008).
    // The downstream pick_root_iri then synthesizes a root from the
    // override values verbatim.
    // Spec 1541: `for_document` applies the main-module drop itself.
    let unfiltered_components = scan.components;
    let override_active = scan.root_override.is_active();
    // Issue #229: capture the dropped main-module PURLs so the
    // post-`pick_root_iri` alias step (below) can map them to the
    // synthesized root IRI in `package_iri_by_purl`. Without this
    // dependency edges sourced at those PURLs silently disappear in
    // `build_dependency_relationships`, leaving the new root with
    // zero outgoing edges (parity break vs CycloneDX).
    // Milestone 149 (issue #151) — drop logic consolidated into
    // `apply_main_module_drop_or_demote` in `root_selector.rs`; runs
    // identically across all three emitters (CDX, SPDX 2.3, SPDX 3
    // here). When the new `preserve_manifest_main_module` flag is set,
    // the helper takes the demote-as-library branch; the demoted entry's
    // PURL is among the main modules the root reaches (spec 1972), so the
    // `package_iri_by_purl` aliasing below fires per US1 clarification
    // Option A (recorded 2026-06-29).
    let drop_result = crate::generate::root_selector::apply_main_module_drop_or_demote(
        scan.components,
        &scan.root_override,
    );
    let subject_alias: Option<String> = drop_result.subject_alias;
    let filtered_components_owned: Option<Vec<ResolvedComponent>> =
        if override_active {
            tracing::info!(
                target: "waybill::generate::spdx::v3_document",
                name = scan.root_override.name.as_deref().unwrap_or(scan.target_name),
                version = scan.root_override.version.as_deref().unwrap_or("0.0.0"),
                "root component override active (SPDX 3): name='{}', version='{}'",
                scan.root_override.name.as_deref().unwrap_or(scan.target_name),
                scan.root_override.version.as_deref().unwrap_or("0.0.0"),
            );
            Some(drop_result.effective_components)
        } else {
            None
        };
    let view_scan_storage: ScanArtifacts<'_>;
    let scan: &ScanArtifacts<'_> = if let Some(ref filtered) = filtered_components_owned {
        view_scan_storage = scan.with_components(filtered.as_slice());
        &view_scan_storage
    } else {
        scan
    };

    let fingerprint = scan_fingerprint(scan, cfg);
    let doc_iri = format!("{IRI_BASE}doc-{fingerprint}");
    let tool_iri = format!("{doc_iri}/tool/waybill");
    // Milestone 078 — Organization Agent for `CreationInfo.createdBy`.
    // SPDX 3 SHACL constraint: `Core/createdBy` requires the IRI to
    // resolve to an `Agent` subclass (Person / Organization /
    // SoftwareAgent). Pre-fix waybill emission pointed at a `Tool`
    // (separate class hierarchy), tripping the SHACL validator and
    // the Java SPDX library's range check ("Incompatible type for
    // property Core/createdBy: class core.Agent"). Per spec
    // clarification 2026-05-06, route `createdBy` to an
    // `Organization` whose name matches the CDX
    // `metadata.tools[0].publisher` value, and move the existing
    // Tool reference to the new `createdUsing` field. Determinism
    // contract per research §6: IRI is `{doc_iri}/agent/waybill-
    // contributors` (path-style, mirroring the Tool IRI scheme).
    let org_iri = format!("{doc_iri}/agent/waybill-contributors");
    // Milestone 078 — `simplelicensing_LicenseExpression` element
    // for `SpdxDocument.dataLicense`. SPDX 3 SHACL constraint:
    // `Core/dataLicense` requires the IRI to resolve to a
    // `SimpleLicensing/AnyLicenseInfo` subclass; pre-fix waybill
    // emitted a bare URI string. The IRI value is unchanged
    // (`https://spdx.org/licenses/CC0-1.0`) — what changes is the
    // graph now contains a typed element at that IRI. Reuses the
    // existing per-component license-element pattern from
    // `v3_licenses.rs` (concrete subclass `simplelicensing_License
    // Expression` with required field `simplelicensing_license
    // Expression`; T001(c) confirmed against the SPDX 3 JSON-LD
    // schema's `simplelicensing_AnyLicenseInfo_derived` enumeration).
    let data_license_iri = "https://spdx.org/licenses/CC0-1.0";
    let created = cfg
        .created
        .to_rfc3339_opts(chrono::SecondsFormat::Secs, true);

    let mut graph: Vec<Value> = Vec::new();

    // Milestone 080 — synthesize Agent / Tool elements for user-
    // supplied `--creator <Type: Name>` flags. IRIs follow the
    // milestone-078 path-style scheme: `<doc_iri>/<kind>/<slug>-
    // <hash16>`. The hash is BASE32(SHA-256(`<kind>:<name>`))[..16]
    // so two operators supplying the same `name` produce a single
    // collision-free IRI; reuses the `hash_prefix` helper at
    // line ~664 for consistency with the synthesized-component path.
    use crate::binding::user_metadata::CreatorKind;
    let mut user_tool_iris: Vec<String> = Vec::new();
    let mut user_agent_iris: Vec<String> = Vec::new();
    let mut user_creator_elements: Vec<Value> = Vec::new();
    for creator in &scan.user_metadata.creators {
        let (kind_segment, type_str) = match creator.kind {
            CreatorKind::Tool => ("tool", "Tool"),
            CreatorKind::Organization => ("org", "Organization"),
            CreatorKind::Person => ("person", "Person"),
        };
        let slug = url_friendly(&creator.name);
        let hash_input = format!(
            "{}:{}",
            kind_segment, creator.name
        );
        let hash = hash_prefix(hash_input.as_bytes(), 16);
        let iri = format!("{doc_iri}/{kind_segment}/{slug}-{hash}");
        // Spec 1989 (#1922, research R6): the name without its contact, and
        // the email and URL as external identifiers. The IRI above is still
        // computed from the name as written.
        let contact = creator.contact();
        let mut element = json!({
            "type": type_str,
            "spdxId": iri.clone(),
            "creationInfo": CREATION_INFO_ID,
            "name": contact.name,
        });
        let ids: Vec<Value> = [("email", contact.email), ("urlScheme", contact.url)]
            .into_iter()
            .filter_map(|(kind, v)| {
                v.map(|v| json!({"type": "ExternalIdentifier", "externalIdentifierType": kind, "identifier": v}))
            })
            .collect();
        if !ids.is_empty() {
            element["externalIdentifier"] = json!(ids);
        }
        user_creator_elements.push(element);
        match creator.kind {
            CreatorKind::Tool => user_tool_iris.push(iri),
            CreatorKind::Organization | CreatorKind::Person => {
                user_agent_iris.push(iri);
            }
        }
    }

    // 1a. Organization Agent — must be present in `@graph` BEFORE
    //     the CreationInfo references it. Determinism: same scan
    //     inputs → byte-identical Organization element across
    //     re-runs (research §6).
    graph.push(json!({
        "type": "Organization",
        "spdxId": org_iri,
        "creationInfo": CREATION_INFO_ID,
        "name": "waybill contributors",
    }));

    // 1b. CreationInfo. `createdBy` references the waybill
    //     contributors Organization IRI (Agent subclass — satisfies
    //     SHACL); the existing Tool reference lives in `createdUsing`.
    //     Milestone 080 — append user-supplied Tool / Organization /
    //     Person element IRIs to the appropriate slot.
    let mut created_by_arr: Vec<Value> = vec![Value::String(org_iri.clone())];
    for iri in &user_agent_iris {
        created_by_arr.push(Value::String(iri.clone()));
    }
    let mut created_using_arr: Vec<Value> = vec![Value::String(tool_iri.clone())];
    for iri in &user_tool_iris {
        created_using_arr.push(Value::String(iri.clone()));
    }
    graph.push(json!({
        "type": "CreationInfo",
        "@id": CREATION_INFO_ID,
        "specVersion": "3.0.1",
        "created": created,
        "createdBy": created_by_arr,
        "createdUsing": created_using_arr,
    }));

    // 2. Tool. Identity unchanged from pre-fix emission — only the
    //    referencing slot on CreationInfo moved.
    graph.push(json!({
        "type": "Tool",
        "spdxId": tool_iri,
        "creationInfo": CREATION_INFO_ID,
        "name": format!("waybill-{}", cfg.mikebom_version),
    }));

    // 2b. Milestone 078 — `simplelicensing_LicenseExpression`
    //     element for the document-level `dataLicense` slot.
    //     Emitted once per document; the IRI is the SPDX-listed-
    //     license URL so downstream tools that already understand
    //     SPDX-listed-license IRIs recognize it.
    graph.push(json!({
        "type": "simplelicensing_LicenseExpression",
        "spdxId": data_license_iri,
        "creationInfo": CREATION_INFO_ID,
        "simplelicensing_licenseExpression": "CC0-1.0",
    }));

    // 2c. Milestone 080 — user-supplied creator elements (Tool /
    //     Organization / Person) referenced from CreationInfo.
    //     Insertion order = file-creators-then-flag-creators per
    //     research §6 (the upstream `merge_file_and_flags` enforces
    //     this; we iterate verbatim).
    for elem in user_creator_elements.iter().cloned() {
        graph.push(elem);
    }

    // Two-pass Package build: (a) precompute the PURL → IRI
    // lookup, (b) build agents against the lookup, (c) build
    // Packages with agent attachments inlined.
    let mut package_iri_by_purl =
        super::v3_packages::build_iri_lookup(scan.components, &doc_iri);

    let agent_build = super::v3_agents::build_agents(
        scan.components,
        &package_iri_by_purl,
        &doc_iri,
        CREATION_INFO_ID,
    );

    // Milestone 076 — track per-component identifier matches so
    // unmatched selectors warn after build_packages completes
    // (FR-010 / VR-076-004).
    let mut match_counts: std::collections::BTreeMap<usize, usize> =
        std::collections::BTreeMap::new();
    for i in 0..scan.component_identifiers.len() {
        match_counts.insert(i, 0);
    }
    let (mut packages, _) = super::v3_packages::build_packages(
        scan.components,
        &doc_iri,
        CREATION_INFO_ID,
        &agent_build.attachments,
        scan.component_identifiers,
        &mut match_counts,
        scan.include_hashes,
    );
    for (idx, count) in &match_counts {
        if *count == 0 {
            let flag = &scan.component_identifiers[*idx];
            tracing::warn!(
                target: "waybill::generate::spdx::v3_document",
                selector = %flag.selector_purl,
                scheme = flag.scheme.as_str(),
                value = flag.value.as_str(),
                "--component-id selector `{}` matched zero components; \
                 identifier `{}:{}` not attached",
                flag.selector_purl,
                flag.scheme.as_str(),
                flag.value.as_str(),
            );
        }
    }

    // Spec 2017 (#1907, D6): under the profile, the TR's properties as
    // `software_additionalPurpose`, on each element that is the component
    // itself: a package with no distribution file, or a file-tier
    // `software_File`. Appended, so a test-scoped package's first additional
    // purpose stays its role (A13). A package with a distribution file has
    // them on that file, below.
    let bsi_records = if scan.profile == Some(crate::generate::bsi::Profile::BsiTr03183) {
        crate::generate::bsi::binaries_with_records(scan.components)
    } else {
        Default::default()
    };
    if scan.profile == Some(crate::generate::bsi::Profile::BsiTr03183) {
        let index: std::collections::HashMap<String, usize> = packages
            .iter()
            .enumerate()
            .filter_map(|(i, p)| Some((p.get("spdxId")?.as_str()?.to_string(), i)))
            .collect();
        for c in scan.components {
            let Some(props) = crate::generate::bsi::properties(c, &bsi_records) else { continue };
            if crate::generate::bsi::deployable(c).is_some_and(|d| d.kind == crate::generate::bsi::DeployableKind::Package) {
                continue;
            }
            let Some(&i) = package_iri_by_purl.get(c.purl.as_str()).and_then(|iri| index.get(iri)) else { continue };
            let element = &mut packages[i];
            let mut purposes: Vec<Value> = element.get("software_additionalPurpose").and_then(|v| v.as_array()).cloned().unwrap_or_default();
            for p in props.spdx3_purposes() {
                if !purposes.contains(&json!(p)) {
                    purposes.push(json!(p));
                }
            }
            element["software_additionalPurpose"] = json!(purposes);
            if element.get("comment").is_none() {
                element["comment"] = json!(crate::generate::bsi::SPDX3_PURPOSE_COMMENT);
            }
        }
    }

    // Choose root element. If no Package matches the scan target
    // and the scan is non-empty, fall back to the first Package.
    // Empty-scan case: synthesize a root Package so the document
    // is still structurally valid (matches SPDX 2.3 path's
    // synthesize-root behavior for sbomqs parity).
    let (root_iris, synthetic_root_added) = pick_root_iri(
        scan,
        &doc_iri,
        &package_iri_by_purl,
        &mut packages,
        scan.components,
    );
    // Spec 2010 (#2073): a clean checkout's commit is the subject's download
    // location when the repository is not the subject, as in SPDX 2.3.
    if let Some(location) = waybill_scan::scan_fs::repository::checkout_location_of(scan.document_facts) {
        for p in packages.iter_mut() {
            let is_root = p["spdxId"].as_str().is_some_and(|id| root_iris.iter().any(|r| r == id));
            if is_root && p.get("software_downloadLocation").is_none() {
                p["software_downloadLocation"] = serde_json::json!(location);
            }
        }
    }

    // Issue #229: when --root-name produced a synthesized root, alias
    // every dropped main-module PURL → synthesized root IRI so dep
    // edges originally sourced at those PURLs get rewritten to source
    // from the new root in build_dependency_relationships. Mirrors the
    // SPDX 2.3 alias path in `relationships.rs`.
    // Milestone 860 (#863): the alias is GONE.
    //
    // It existed (issue #229) so that dependency edges sourced at a
    // dropped main module would be rewritten to source from the
    // synthesized root. FR-007 stops moving those edges — retained
    // modules keep them — so aliasing their PURLs onto the root IRI now
    // does nothing but misroute their annotations.
    //
    // Removing it also closes the subject-routing divergence milestone
    // 149 recorded in catalog row C102 and deferred to "a future
    // milestone": the demote annotation was riding the alias and being
    // emitted with `subject = synth_root_iri`, so all N modules'
    // annotations collapsed onto one subject. On maven-guice that showed
    // as 16 annotations in CDX and SPDX 2.3 but 1 in SPDX 3.

    // 3. SpdxDocument (placed in the graph before the per-element
    // sections so a JSON-walker reading top-down hits the document
    // shape early). When the scan produced OpenVEX advisories, an
    // ExternalRef pointing at the sidecar is attached here —
    // clarification Q1 / FR-014: SPDX 3 cross-references the
    // OpenVEX sidecar via an `externalRef` on the document element,
    // using the VEX-precise enum value `vulnerabilityExploitability
    // Assessment` (the most specific match in SPDX 3.0.1's
    // `prop_ExternalRef_externalRefType` enum for an OpenVEX
    // payload).
    // Document-level scope hint (milestone 047) — same prose the
    // SPDX 2.3 path emits in `creationInfo.comment`. Per the
    // SPDX 3.0.1 model docs, Element-level `comment` is "comments
    // by the creator of the Element about the Element"; on the
    // SpdxDocument that's exactly the document-level scope note.
    // The shared `spdx-context.jsonld` already maps the
    // unprefixed `comment` key, so no @context change needed.
    let scope_comment = super::document::build_scope_comment(scan);
    let placeholder_root = synthetic_root_added
        && (scan.root_override.resolved_name().is_none()
            || scan.root_override.resolved_version().is_none());
    let document_name_owned = super::document_name::derive_v3(
        &root_iris,
        &packages,
        scan,
        placeholder_root,
    );
    let document_name: &str = document_name_owned.as_str();
    let mut spdx_document = json!({
        "type": "SpdxDocument",
        "spdxId": doc_iri,
        "creationInfo": CREATION_INFO_ID,
        "name": document_name,
        "dataLicense": "https://spdx.org/licenses/CC0-1.0",
        "rootElement": root_iris.clone(),
        "comment": scope_comment,
    });
    // Milestone 081 — SPDX 3 native `software_Sbom.software_sbomType[]`
    // emission per Constitution Principle V (standards-native first).
    // Aggregates from the same per-component `waybill:sbom-tier`
    // values that drive CDX `metadata.lifecycles[]`, via the new
    // `aggregate_spdx3_sbom_types` helper. When the operator passes
    // `--sbom-type <type>`, the aggregator returns a single-element
    // Vec with the asserted value (overriding per-component
    // aggregation per research §4); per-component
    // `waybill:sbom-tier` annotations preserve auto-detected values.
    // Empty result (no components carry tiers, or tiers don't map to
    // known IRIs) → no `software_Sbom` element is added (matches the
    // milestone-047 `metadata_omits_lifecycles_when_no_tiers_present`
    // pattern at `cyclonedx/metadata.rs`).
    //
    // Implementation note: the SPDX 3 schema places `software_sbomType`
    // exclusively on the `software_Sbom` class (a sibling of
    // `SpdxDocument` — both descend from `ElementCollection` via
    // different inheritance paths). The schema's
    // `unevaluatedProperties: false` constraint on @graph items
    // rejects `software_sbomType` on a `SpdxDocument`-typed element
    // AND rejects `dataLicense`/`import`/`namespaceMap` on a
    // `software_Sbom`-typed element. waybill emits BOTH elements:
    // the existing `SpdxDocument` retains `dataLicense` (milestone
    // 078) + `import` (milestone 072 binding) + `namespaceMap`; the
    // new `software_Sbom` element carries `software_sbomType[]` and
    // mirrors `rootElement` so consumers can find the SBOM type via
    // either entry point. Both elements live in the same @graph
    // and share the same `creationInfo`.
    let sbom_type_values =
        crate::generate::lifecycle_phases::aggregate_spdx3_sbom_types(
            scan.components,
            scan.sbom_type_override,
        );
    let software_sbom_element: Option<Value> = if sbom_type_values.is_empty() {
        None
    } else {
        let sbom_iri = format!("{doc_iri}/sbom");
        Some(json!({
            "type": "software_Sbom",
            "spdxId": sbom_iri,
            "creationInfo": CREATION_INFO_ID,
            "name": document_name,
            "rootElement": root_iris.clone(),
            "software_sbomType": sbom_type_values,
        }))
    };
    if let Some(locator) = openvex_locator {
        spdx_document["externalRef"] = json!([
            {
                "type": "ExternalRef",
                "externalRefType": "vulnerabilityExploitabilityAssessment",
                "contentType": crate::generate::openvex::CONTENT_TYPE,
                "locator": [locator],
                "comment": "OpenVEX 0.2.0 sidecar produced by waybill",
            }
        ]);
    }
    // Milestone 073 — identifiers ride
    // `Element.externalIdentifier[]` natively per
    // `contracts/identifiers-annotation.md` C-1 SPDX 3 (the
    // open-typed multi-identifier model handles BOTH built-in and
    // user-defined schemes uniformly — no separate annotation
    // envelope needed on the SPDX 3 side). Order: auto-detected
    // first, then manual in supply order (per FR-009 / VR-008).
    if !scan.identifiers.is_empty() {
        // Milestone 079 — the emitted `externalIdentifierType` value
        // MUST come from the SPDX 3 controlled vocabulary
        // (`Core/externalIdentifierType` SHACL enum). The mapping
        // helper takes the internal waybill scheme + identifier value
        // and returns the conformant vocab string + an optional
        // `comment` carrying the original scheme name (formatted as
        // `"original-scheme: <name>"`) when the mapping would
        // otherwise lose information. Pre-079 code wrote the
        // `source_label` / "manual identifier flag" string into
        // `comment`; per the milestone-079 wire-format contract that
        // slot now carries the original-scheme info-preservation
        // string. (The pre-079 source_label is still observable on
        // CDX 1.6 + SPDX 2.3 emission paths — those use independent
        // vocabularies and aren't touched by this milestone.)
        let mut id_entries: Vec<Value> = scan
            .identifiers
            .iter()
            .map(|id| {
                let mapping = map_scheme_to_vocab(&id.scheme, id.value.as_str());
                let mut entry = serde_json::Map::new();
                entry.insert("type".to_string(), json!("ExternalIdentifier"));
                entry.insert(
                    "externalIdentifierType".to_string(),
                    json!(mapping.vocab_type.as_str()),
                );
                entry.insert("identifier".to_string(), json!(id.value.as_str()));
                if let Some(comment) = mapping.comment {
                    entry.insert("comment".to_string(), json!(comment));
                }
                Value::Object(entry)
            })
            .collect();
        // Determinism (research §4 / VR-079-006): sort by
        // `(externalIdentifierType, identifier, comment)` so multi-
        // source dedup is correct when two identifiers map to the
        // same vocab+identifier but differ only in original-scheme.
        id_entries.sort_by(|a, b| {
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
        id_entries.dedup_by(|a, b| {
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
        spdx_document["externalIdentifier"] = json!(id_entries);
    }

    // Milestone 072 / T014 — when --bind-to-source was used, attach
    // the standards-native `import[]` ExternalMap pointing at the
    // source-tier SBOM. The `Relationship[descendantOf]` graph element
    // is appended into `all_relationships` further below (so it
    // sorts with the other relationship records).
    let descendant_of_rel: Option<Value> = if let Some(source_id) =
        scan.source_document_binding
    {
        let source_iri = source_id
            .iri
            .clone()
            .unwrap_or_else(|| format!("urn:sha256:{}", source_id.sha256));
        spdx_document["import"] = json!([
            {
                "type": "ExternalMap",
                "externalSpdxId": source_iri.clone(),
                "verifiedUsing": [
                    {
                        "type": "Hash",
                        "algorithm": "sha256",
                        "hashValue": source_id.sha256.clone(),
                    }
                ],
            }
        ]);
        let rel_iri = format!("{}/relationship/descendant-of-source", doc_iri);
        Some(json!({
            "type": "Relationship",
            "spdxId": rel_iri,
            "creationInfo": CREATION_INFO_ID,
            "from": doc_iri.clone(),
            "to": [source_iri],
            // `built_from` until #1147: not an SPDX 3 relationship type.
            "relationshipType": "descendantOf",
            "comment": "milestone-072 cross-tier binding: this build/deployment was produced from the source-tier SBOM referenced by the import[] ExternalMap above",
        }))
    } else {
        None
    };
    graph.push(spdx_document);

    // 3b. Milestone 081 — emit the `software_Sbom` element when the
    //     scan produced at least one mappable lifecycle tier. Lives
    //     immediately after the SpdxDocument so a JSON-walker
    //     reading top-down hits both document-class entry points
    //     before per-package data. Sort: not part of the canonical
    //     element catalog (this is a single optional element); its
    //     position is fixed at "after SpdxDocument, before
    //     packages" for byte-identity goldens determinism.
    if let Some(sbom_el) = software_sbom_element {
        graph.push(sbom_el);
    }

    // 4 (cont). Append the Package elements.
    for pkg in packages {
        graph.push(pkg);
    }

    // 5. Organization / Person Agent elements. (Supplier/originator
    //    attachments are already inlined on Packages above; no
    //    Relationship edges needed — SPDX 3 puts these as
    //    Artifact_props fields.)
    for agent in agent_build.elements {
        graph.push(agent);
    }

    // 6. simplelicensing_LicenseExpression elements + their
    //    Relationships.
    let (mut license_elements, mut license_relationships) =
        super::v3_licenses::build_license_elements_and_relationships(
            scan.components,
            &package_iri_by_purl,
            &doc_iri,
            CREATION_INFO_ID,
        );
    // Spec 1977 (#2050): the repository subject's declared licence. It is
    // synthesized, not a component, so the builder above never sees it.
    let repository_subject = waybill_scan::scan_fs::repository::subject_of(scan.document_facts).filter(|_| synthetic_root_added);
    if let (Some(repo), Some(root_iri)) = (repository_subject, root_iris.first()) {
        if let Some((element, rel)) =
            super::v3_licenses::declared_for(root_iri, &repo.licences, &license_elements, &doc_iri, CREATION_INFO_ID)
        {
            license_elements.extend(element);
            license_relationships.push(rel);
            license_elements.sort_by(|a, b| a["spdxId"].as_str().cmp(&b["spdxId"].as_str()));
            license_relationships.sort_by(|a, b| a["spdxId"].as_str().cmp(&b["spdxId"].as_str()));
        }
    }

    // Milestone 154 (closes issue #487): sweep the emitted
    // simplelicensing_LicenseExpression elements for inline LicenseRef-*
    // substrings and emit matching expandedlicensing_CustomLicense elements
    // per SPDX 3.0.1 § licensing_CustomLicense. Paired follow-up to
    // milestone 153's SPDX 2.3 hasExtractedLicensingInfos[] sweep —
    // preserves cross-format symmetry (same LicenseRef set defined in
    // both formats with byte-identical placeholder text).
    let custom_license_elements = super::v3_licenses::sweep_custom_licenses_with_texts(
        &license_elements,
        &doc_iri,
        CREATION_INFO_ID,
        // Spec 1713 (FR-005): the texts read from licence files; spec 1977
        // adds the repository subject's.
        &{
            let mut texts = waybill_scan::scan_fs::package_db::licence_files::texts(scan.components);
            if let Some((id, text)) = repository_subject.and_then(|r| r.licence_text.clone()) {
                texts.entry(id).or_insert(text);
            }
            texts
        },
    );

    for elem in license_elements {
        graph.push(elem);
    }
    for elem in custom_license_elements {
        graph.push(elem);
    }

    // Milestone 158 US1 — compute selection + workspace-peer edges
    // ONCE per SPDX 3 build. Reused for (a) augmenting the dependency-
    // relationships input, (b) computing graph-completeness on the
    // augmented graph.
    let m158_selection = crate::generate::root_selector::select_root(
        scan.components,
        &scan.root_override,
        scan.document_facts.get(&waybill_scan::scan_fs::package_db::maven::SCAN_TARGET_COORD_DOC),
        scan.target_name,
        "0.0.0",
        scan.scan_target_kind,
        waybill_scan::scan_fs::repository::subject_of(scan.document_facts),
    );
    // Milestone 194 US4 — compute target_ref eagerly so we can pre-
    // rewrite dropped-mainmod edges (via `anchor_retained_mainmod_edges`)
    // BEFORE the classifier runs, mirroring the CDX path (#570) and
    // the SPDX 2.3 path. Fixes the format-parity gap where SPDX 3
    // over-fires `partial: orphaned-components-detected: N` on
    // operator-override scans that CDX classifies `complete`.
    let m158_target_ref: String = match &m158_selection.subject {
        crate::generate::root_selector::ResolvedRootSubject::MainModule(idx) => scan
            .components
            .get(*idx)
            .map(|c| c.purl.as_str().to_string())
            .unwrap_or_default(),
        crate::generate::root_selector::ResolvedRootSubject::MavenCoord => scan
            .document_facts
            .get(&waybill_scan::scan_fs::package_db::maven::SCAN_TARGET_COORD_DOC)
            .map(|c| c.purl())
            .unwrap_or_default(),
        crate::generate::root_selector::ResolvedRootSubject::SyntheticPlaceholder { name, version } => {
            format!("pkg:generic/{name}@{version}")
        }
        crate::generate::root_selector::ResolvedRootSubject::OperatorOverride => {
            scan.target_name.to_string()
        }
        crate::generate::root_selector::ResolvedRootSubject::Repository(r) => r.purl.as_str().to_string(),
    };
    // Milestone 866 — map the root's own identity onto the synthesized
    // root IRI. `build_dependency_relationships` resolves endpoints
    // through `package_iri_by_purl`, and the root's ref (`go-cobra`,
    // an operator-supplied name, not a PURL) has no entry — so the
    // `root -> <retained main module>` edges m860 anchors were being
    // silently dropped, leaving the root with no outgoing edge.
    //
    // This is deliberately narrower than the issue-#229 alias m860
    // removed: that one mapped every dropped main-module PURL onto the
    // root IRI, which collapsed all N modules' annotations onto one
    // subject. This maps only the root's own ref, so module identities
    // and their annotations are untouched.
    if synthetic_root_added && !m158_target_ref.is_empty() {
        if let Some(root_iri) = root_iris.first() {
            package_iri_by_purl
                .entry(m158_target_ref.clone())
                .or_insert_with(|| root_iri.clone());
        }
    }

    // Milestone 866 — the emit path gets the anchored set too, which is
    // what CDX has always done (`builder.rs`, via
    // `effective_relationships`). It used to be classifier-only here,
    // because before m860 this helper REWROTE edges off the dropped main
    // module and running it twice emptied the synthesized root's
    // `dependsOn`. Post-m860 it only ADDS `root -> <retained main
    // module>` edges and dedupes against what is already there, so that
    // hazard is gone and withholding it only cost SPDX 3 the root edge.
    //
    // Without it the synthesized root has no outgoing edge at all, which
    // then opened the issue-#236 fallback below and let it attach every
    // component nothing depends on — including components the same
    // document reports as unreachable orphans.
    // Spec 1981 (FR-014): declarations readers saw and could not read.
    let unread_declarations = waybill_scan::scan_fs::package_db::identity_records::unread_declaration_counts(
        scan.document_facts.get(&waybill_scan::scan_fs::package_db::identity_records::UNNAMED_DECLARATIONS_DOC),
    );
    let m1273_unread: Vec<(&str, usize)> = scan
        .document_facts
        .get(&waybill_scan::scan_fs::package_db::haskell::PARSE_SUMMARY_DOC)
        .map(|s| vec![("haskell", s.hpack_unread)])
        .unwrap_or_default();
    // Spec 1994 (#1339): manifests a reader read only partly.
    let partial_manifests: Vec<(&str, usize)> = scan
        .document_facts
        .get(&waybill_scan::scan_fs::package_db::haskell::PARSE_SUMMARY_DOC)
        .map(|s| vec![("haskell", s.hpack_partial)])
        .unwrap_or_default();
    // Spec 1722: the root's anchors, from the document facts and the
    // supplement, once for both their readers.
    let root_anchors = crate::supplement::root_anchors(scan.document_facts);
    let m158_graph = crate::generate::graph_completeness::for_document(
        unfiltered_components,
        scan.relationships,
        &crate::generate::graph_completeness::DocumentSubject {
            root_override: &scan.root_override,
            scan_target_coord: scan.document_facts.get(&waybill_scan::scan_fs::package_db::maven::SCAN_TARGET_COORD_DOC),
            target_name: scan.target_name,
            target_kind: scan.scan_target_kind,
            root_anchors: &root_anchors,
            repository: waybill_scan::scan_fs::repository::subject_of(scan.document_facts),
        },
        &m1273_unread,
        &partial_manifests,
        &unread_declarations,
        // Spec 2004 (#2077): inputs no reader reads.
        &waybill_scan::scan_fs::passed_over::kinds(scan.document_facts.get(&waybill_scan::scan_fs::passed_over::INPUTS_WITHOUT_READER_DOC)),
        scan.project_discovery_dropped,
        // Spec 1656 (#1720): the predicate the root claim uses.
        Some(&scan.closure_read_gaps()),
        scan.cataloger_failures,
    );
    // Spec 1972: the root reaches the shared set of main modules, built from
    // this format's root reference, and the graph-tops only when the scan
    // decides so.
    let m158_augmented_relationships: Vec<waybill_common::resolution::Relationship> =
        crate::generate::graph_completeness::anchor_resolve_components(
            &crate::generate::graph_completeness::anchor_retained_mainmod_edges(
                scan.relationships,
                &m158_graph.root_main_modules,
                subject_alias.as_deref(),
                &m158_target_ref,
            ),
            scan.components,
            &m158_target_ref,
        );
    let m158_attach = m158_graph.attaches_graph_tops;
    let m158_graph_completeness = m158_graph.completeness;
    // Spec 1677 (FR-010): a projection of the coverage decision CycloneDX
    // `compositions` is emitted from, so SPDX 3's claims cover every ecosystem
    // CycloneDX covers. Over `scan.components`, as before, so a dropped main
    // module's PURL keeps its claim for the root-alias lookup.
    let m1069_claims = crate::generate::cyclonedx::compositions::coverage(
        scan.components,
        scan.inventory_evidence,
        Some(&m158_graph_completeness),
        scan.integrity,
        // Milestone 1278 (#1348) / 1378 (#1396): the same root-claim input
        // CycloneDX applies; `m1280_t056` caught the formats diverging on it.
        scan.closure_read_partial(),
        scan.archives_not_opened.is_some(),
        crate::generate::cyclonedx::compositions::root_loss(scan.cataloger_failures),
    )
    .dependency_claims();

    // 7. Relationship elements — dependency edges, containment edges,
    //    license/agent edges, document-describes edge. Combined into
    //    one bucket so they sort together by spdxId.
    let mut all_relationships: Vec<Value> = Vec::new();
    all_relationships.extend(super::v3_relationships::build_dependency_relationships(
        &m158_augmented_relationships,
        &package_iri_by_purl,
        &doc_iri,
        CREATION_INFO_ID,
    ));
    // Milestone 1277 (#1342) — the SPDX 3 native carrier for build tooling.
    all_relationships.extend(super::v3_relationships::build_tool_relationships(
        scan.components,
        &package_iri_by_purl,
        &root_iris,
        &doc_iri,
        CREATION_INFO_ID,
    ));
    all_relationships.extend(super::v3_relationships::build_containment_relationships(
        scan.components,
        &package_iri_by_purl,
        &doc_iri,
        CREATION_INFO_ID,
    ));

    // Spec 1537 (#1566), research R2: the root's direct targets come from
    // the one rule every format and the completeness classifier share
    // (`generate::root_edges`), over the same augmented relationships the
    // classifier graded. It replaces this module's #236 fallback (which
    // fired only for a synthetic root, #866/#1108/#1438) and its #1009
    // anchor block. Anchors used to be added AFTER the gate here and BEFORE
    // it in CycloneDX and SPDX 2.3, which is why only SPDX 3 attached
    // #1566's requirements. Each target the root does not already reach
    // gets a `dependsOn`, carrying the target's lifecycle scope (#1000).
    if let Some(root_iri) = root_iris.first() {
        let anchors = root_anchors.clone();
        let targets = crate::generate::root_edges::root_targets(
            scan.components,
            &m158_augmented_relationships,
            &m158_target_ref,
            &anchors,
            m158_attach,
        );
        let reached: std::collections::HashSet<String> = all_relationships
            .iter()
            .filter(|r| {
                r["relationshipType"].as_str() == Some("dependsOn")
                    && r["from"].as_str() == Some(root_iri.as_str())
            })
            .flat_map(|r| match &r["to"] {
                serde_json::Value::Array(a) => a
                    .iter()
                    .filter_map(|v| v.as_str().map(str::to_string))
                    .collect::<Vec<_>>(),
                serde_json::Value::String(t) => vec![t.clone()],
                _ => Vec::new(),
            })
            .collect();
        let mut missing: Vec<(&str, Option<waybill_common::resolution::LifecycleScope>)> = scan
            .components
            .iter()
            .filter(|c| targets.contains(c.purl.as_str()))
            .filter_map(|c| {
                package_iri_by_purl
                    .get(c.purl.as_str())
                    .map(|iri| (iri.as_str(), waybill_scan::scan_fs::synthesized_edge_scope(c)))
            })
            .filter(|(iri, _)| *iri != root_iri.as_str() && !reached.contains(*iri))
            .collect();
        missing.sort_by(|a, b| a.0.cmp(b.0));
        missing.dedup_by(|a, b| a.0 == b.0);
        for (to_iri, scope) in missing {
            let mut element = super::v3_relationships::build_relationship(
                root_iri.as_str(),
                "dependsOn",
                to_iri,
                &doc_iri,
                CREATION_INFO_ID,
            );
            super::v3_relationships::apply_lifecycle_scope(&mut element, scope);
            all_relationships.push(element);
        }
    }


    all_relationships.extend(license_relationships);
    if !synthetic_root_added {
        let describes_rels = super::v3_relationships::build_describes_relationships(
            &doc_iri,
            &root_iris,
            CREATION_INFO_ID,
        );
        all_relationships.extend(describes_rels);
    }
    // Milestone 072 / T014 — append the cross-tier binding's
    // `descendantOf` Relationship into the sortable bucket so it
    // sorts with peers.
    if let Some(rel) = descendant_of_rel {
        all_relationships.push(rel);
    }
    // Milestone 1069 (#878): every producer has pushed. Group dependency
    // relationships per component and kind, and qualify them.
    let mut all_relationships = super::v3_relationships::group_dependency_relationships(
        all_relationships,
        &m1069_claims,
        root_iris.first().map(String::as_str),
        &package_iri_by_purl,
        &doc_iri,
        CREATION_INFO_ID,
    );
    // Spec 1712 (#1906, FR-007): under `--profile bsi-tr-03183`, each package
    // whose deployable file waybill hashed is distributed as one
    // `software_File` (the TR's §8.2 mapping). A file-tier component is
    // already a `software_File` and gets none (research R3).
    if scan.profile == Some(crate::generate::bsi::Profile::BsiTr03183) {
        let mut placed: std::collections::BTreeSet<&str> = std::collections::BTreeSet::new();
        for c in scan.components {
            let Some(d) = crate::generate::bsi::deployable(c) else { continue };
            if d.kind != crate::generate::bsi::DeployableKind::Package {
                continue;
            }
            let Some(pkg_iri) = package_iri_by_purl.get(c.purl.as_str()) else { continue };
            if !placed.insert(pkg_iri.as_str()) {
                continue;
            }
            let file_iri = format!("{doc_iri}/dist-{}", hash_prefix(format!("{pkg_iri}|{}", d.path).as_bytes(), 16));
            let mut file = json!({
                "type": "software_File",
                "spdxId": file_iri,
                "creationInfo": CREATION_INFO_ID,
                "name": d.filename,
            });
            // Spec 2017 (#1907, D6): the TR's properties on the distribution file.
            if let Some(props) = crate::generate::bsi::properties(c, &bsi_records) {
                file["software_additionalPurpose"] = json!(props.spdx3_purposes());
                file["comment"] = json!(crate::generate::bsi::SPDX3_PURPOSE_COMMENT);
            }
            if scan.include_hashes {
                let hashes: Vec<Value> = c
                    .hashes
                    .iter()
                    .filter_map(|h| {
                        let alg = match h.algorithm {
                            waybill_common::types::hash::HashAlgorithm::Sha256 => "sha256",
                            waybill_common::types::hash::HashAlgorithm::Sha512 => "sha512",
                            waybill_common::types::hash::HashAlgorithm::Sha1
                            | waybill_common::types::hash::HashAlgorithm::Md5 => return None,
                        };
                        Some(json!({ "type": "Hash", "algorithm": alg, "hashValue": h.value.as_str() }))
                    })
                    .collect();
                if !hashes.is_empty() {
                    file["verifiedUsing"] = json!(hashes);
                }
            }
            graph.push(file);
            let mut rel = super::v3_relationships::build_relationship(
                pkg_iri,
                "hasDistributionArtifact",
                &file_iri,
                &doc_iri,
                CREATION_INFO_ID,
            );
            rel["completeness"] = json!("complete");
            all_relationships.push(rel);
        }
    }
    // Spec 1961: a package per cryptographic asset, its providers'
    // `provides` edges and its annotations (with --cbom).
    let mut crypto_annotations: Vec<Value> = Vec::new();
    super::crypto::extend_v3(
        scan.crypto_assets,
        &package_iri_by_purl,
        &doc_iri,
        CREATION_INFO_ID,
        &mut graph,
        &mut all_relationships,
        &mut crypto_annotations,
    );
    all_relationships.sort_by(|a, b| {
        let key = |v: &Value| v["spdxId"].as_str().unwrap_or("").to_string();
        key(a).cmp(&key(b))
    });
    for rel in all_relationships {
        graph.push(rel);
    }

    // 8. Annotation elements — component-level (C1–C20 + D1/D2)
    //    + document-level (C21–C23 + E1).
    let mut annotations: Vec<Value> =
        super::v3_annotations::build_component_annotations(
            scan.components,
            &package_iri_by_purl,
            &doc_iri,
            CREATION_INFO_ID,
            scan.include_dev,
            scan.include_source_files,
            &scan.scan_roots,
            scan.compiler_pipeline,
            scan.cross_ecosystem_edges_report,
        );
    annotations.extend(super::v3_annotations::build_document_annotations(
        scan,
        &doc_iri,
        CREATION_INFO_ID,
        &m158_graph_completeness,
    ));
    // Milestone 119 phase-2 — supplement-declared services need C40
    // saas-service + C65 source-tier=declared annotations on the
    // service Package elements `v3_packages::build_packages` already
    // emitted.
    annotations.extend(super::v3_annotations::build_supplement_service_annotations(
        &doc_iri,
        CREATION_INFO_ID,
    ));
    annotations.extend(crypto_annotations);
    // Spec 1977: C263 on the repository subject, naming its licence file.
    if let (Some(path), Some(root_iri)) = (repository_subject.and_then(|r| r.licence_file.as_ref()), root_iris.first()) {
        annotations.push(super::v3_annotations::build_annotation(
            root_iri,
            &doc_iri,
            CREATION_INFO_ID,
            waybill_scan::scan_fs::package_db::licence_files::ANN_LICENCE_FILES,
            json!([path]),
        ));
    }
    // Milestone 080 — user-supplied --metadata-comment + --annotator/
    // --annotation-comment pairs land as Annotation elements pointed
    // at the SpdxDocument. Each annotator references the corresponding
    // user-creator element (added above) when one matches by
    // (kind, name); otherwise waybill synthesizes a fresh agent IRI on
    // the fly so the SHACL contract `Annotation.subject = Element` is
    // satisfied.
    if scan.user_metadata.metadata_comment.is_some()
        || !scan.user_metadata.annotations.is_empty()
    {
        // (a) --metadata-comment → one Annotation referencing the
        //     SpdxDocument as subject. annotationType: "other".
        if let Some(comment) = &scan.user_metadata.metadata_comment {
            let hash = hash_prefix(
                format!("metadata-comment:{}", comment).as_bytes(),
                16,
            );
            let anno_iri = format!("{doc_iri}/annotation/metadata-comment-{hash}");
            annotations.push(json!({
                "type": "Annotation",
                "spdxId": anno_iri,
                "creationInfo": CREATION_INFO_ID,
                "subject": doc_iri.clone(),
                "annotationType": "other",
                "statement": comment,
            }));
        }
        // (b) --annotator + --annotation-comment pairs.
        for (i, ann) in scan.user_metadata.annotations.iter().enumerate() {
            let hash = hash_prefix(
                format!("anno:{}:{}:{}", i, ann.annotator.name, ann.comment)
                    .as_bytes(),
                16,
            );
            let slug = url_friendly(&ann.annotator.name);
            let anno_iri = format!("{doc_iri}/annotation/{slug}-{hash}");
            annotations.push(json!({
                "type": "Annotation",
                "spdxId": anno_iri,
                "creationInfo": CREATION_INFO_ID,
                "subject": doc_iri.clone(),
                "annotationType": "other",
                "statement": ann.comment,
            }));
        }
    }
    // Milestone 166 (T004, implements m166 FR-001–FR-006): dedup by
    // spdxId at merge point. BTreeMap iteration is naturally lex-sorted
    // (research §R3), replacing the prior explicit sort_by step. Returns
    // (deduped_vec, dropped_count) — dropped feeds the FR-007 log below.
    let (annotations, spdx3_annotation_duplicates_dropped) =
        super::v3_annotations::dedup_annotations_by_spdx_id(annotations);
    for anno in annotations {
        graph.push(anno);
    }

    // Milestone 166 (T005, FR-007): unconditional info-level tracing
    // log with the dedup counter. Zero on healthy scans; non-zero
    // surfaces redundant emitter code paths for future investigation.
    // Grep-friendly per m157-onwards observability convention.
    tracing::info!(
        target: "waybill::generate::spdx::v3_document",
        graph_element_count = graph.len(),
        spdx3_annotation_duplicates_dropped =
            spdx3_annotation_duplicates_dropped,
        "spdx3 document emitted"
    );

    Ok(json!({
        "@context": SPDX_3_CONTEXT,
        "@graph": graph,
    }))
}

/// Pick the root Package IRI. Preference order:
/// 0. **Milestone 077** — when `scan.root_override.is_active()`,
///    ALWAYS synthesize a root using the override values. The
///    manifest-derived main-modules have already been filtered out
///    of the components slice by the time this runs (clean replacement
///    per Q2 clarification).
/// 1. A Package whose name matches `scan.target_name`.
/// 2. The first Package in the (already sorted) packages list.
/// 3. Synthesize a root Package and prepend it — used for the
///    empty-scan case + the scan-target-isn't-a-package case
///    (e.g., scanning a directory whose name doesn't match any
///    discovered component).
///
/// Returns `(root_iri, synthetic_root_added)`.
fn pick_root_iri(
    scan: &ScanArtifacts<'_>,
    doc_iri: &str,
    package_iri_by_purl: &std::collections::BTreeMap<String, String>,
    packages: &mut Vec<Value>,
    components: &[ResolvedComponent],
) -> (Vec<String>, bool) {
    // Milestone 077 — override path takes precedence over every
    // auto-derivation step. The synthesized root carries the operator-
    // supplied identity AND its PURL uses RFC 3986 percent-encoding
    // (research §1) so npm-scoped names round-trip correctly.
    if scan.root_override.is_active() {
        // #1626: resolved, so `--root-purl` names the root too.
        let name = scan.root_override.resolved_name().unwrap_or(scan.target_name);
        let version = scan.root_override.resolved_version().unwrap_or("0.0.0");
        // Milestone N+1: `build_subject_purl` returns `None` when
        // `--no-root-purl` is in effect; otherwise builds
        // `pkg:<type>/<name>@<version>` with the type from
        // `--root-purl-type` (default `generic`).
        let synth_purl_opt = scan.root_override.build_subject_purl(name, version);
        // IRI: hash the PURL when present, else hash `name@version` so
        // the synthesized IRI stays stable across runs in the omit case.
        let iri_seed = synth_purl_opt
            .clone()
            .unwrap_or_else(|| format!("{name}@{version}"));
        let synth_iri = format!(
            "{doc_iri}/pkg-root-{}",
            hash_prefix(iri_seed.as_bytes(), 16)
        );
        // #1402 — an override names the subject; it does not invent a CPE.
        // The PURL, when present, is the only identifier.
        let mut ext_ids: Vec<serde_json::Value> = Vec::with_capacity(1);
        if let Some(ref synth_purl) = synth_purl_opt {
            ext_ids.push(json!({
                "type": "ExternalIdentifier",
                "externalIdentifierType": "packageUrl",
                "identifier": synth_purl,
            }));
        }
        let mut synth_pkg = json!({
            "type": "software_Package",
            "spdxId": synth_iri,
            "creationInfo": CREATION_INFO_ID,
            "name": name,
            "software_packageVersion": version,
            "externalIdentifier": ext_ids,
        });
        // Add software_packageUrl only when the PURL is present. Without
        // it (`--no-root-purl`) the root has no identifier at all since
        // #1402, so the empty `externalIdentifier` list is omitted rather
        // than emitted as `[]`.
        if let Some(obj) = synth_pkg.as_object_mut() {
            match synth_purl_opt {
                Some(synth_purl) => {
                    obj.insert(
                        "software_packageUrl".to_string(),
                        serde_json::Value::String(synth_purl),
                    );
                }
                None => {
                    obj.remove("externalIdentifier");
                }
            }
        }
        add_root_cpes(&mut synth_pkg, &scan.root_override.cpes);
        packages.insert(0, synth_pkg);
        return (vec![synth_iri], true);
    }

    // Milestone 127 — delegate root-element selection to the central
    // `generate::root_selector::select_root` ladder. The selector
    // handles count==1 fast path > FR-002 repo-root > FR-003
    // ecosystem-priority > FR-004 LCP > Maven coord > synthetic
    // placeholder. When the result names a `MainModule`, return its
    // IRI as the sole rootElement. Otherwise fall through to the
    // existing target-name match + synthesis branches below (which
    // handle the no-main-modules case and provide the
    // sbomqs-compatible synthesized root).
    let selection = crate::generate::root_selector::select_root(
        components,
        &scan.root_override,
        scan.document_facts.get(&waybill_scan::scan_fs::package_db::maven::SCAN_TARGET_COORD_DOC),
        scan.target_name,
        "0.0.0",
        scan.scan_target_kind,
        waybill_scan::scan_fs::repository::subject_of(scan.document_facts),
    );
    if let crate::generate::root_selector::ResolvedRootSubject::MainModule(idx) =
        &selection.subject
    {
        let comp = &components[*idx];
        if let Some(iri) = package_iri_by_purl.get(comp.purl.as_str()) {
            return (vec![iri.clone()], false);
        }
    }

    // Spec 1972 (#1980): a JAR subject is its own package, named by its
    // package URL as in CycloneDX, not the placeholder.
    if let crate::generate::root_selector::ResolvedRootSubject::MavenCoord = &selection.subject {
        if let Some(coord) = scan.document_facts.get(&waybill_scan::scan_fs::package_db::maven::SCAN_TARGET_COORD_DOC) {
            let purl = coord.purl();
            if let Some(iri) = package_iri_by_purl.get(purl.as_str()) {
                return (vec![iri.clone()], false);
            }
            let iri = format!("{doc_iri}/pkg-{}", hash_prefix(purl.as_bytes(), 16));
            packages.insert(
                0,
                json!({
                    "type": "software_Package",
                    "spdxId": iri,
                    "creationInfo": CREATION_INFO_ID,
                    "name": coord.artifact,
                    "software_packageVersion": coord.version,
                    "software_packageUrl": purl,
                    "externalIdentifier": [
                        {
                            "type": "ExternalIdentifier",
                            "externalIdentifierType": "packageUrl",
                            "identifier": purl,
                        },
                    ],
                }),
            );
            return (vec![iri], true);
        }
    }

    // Spec 1977 (#2053): the repository at its commit, synthesized in the
    // placeholder's place, before a component that happens to share the
    // directory's name can be taken for the root.
    if let Some(repo) = selection.subject.repository() {
        let purl = repo.purl.as_str().to_string();
        let iri = format!("{doc_iri}/pkg-root-{}", hash_prefix(purl.as_bytes(), 16));
        let mut pkg = json!({
            "type": "software_Package",
            "spdxId": iri,
            "creationInfo": CREATION_INFO_ID,
            "name": repo.name,
            "software_packageVersion": repo.version,
            "software_packageUrl": purl,
            "externalIdentifier": [
                {
                    "type": "ExternalIdentifier",
                    "externalIdentifierType": "packageUrl",
                    "identifier": purl,
                },
            ],
        });
        if let Some(location) = &repo.download_location {
            pkg["software_downloadLocation"] = json!(location);
        }
        packages.insert(0, pkg);
        return (vec![iri], true);
    }

    // Spec 2001 (#1634, #1507): no component is taken for the root because
    // it shares the target's name; the placeholder is synthesized, as in
    // CycloneDX and SPDX 2.3.

    // Synthesize a root Package. Mirrors the SPDX 2.3 emitter's
    // synthesize_root behavior — preserves sbomqs scoring parity
    // (a document with no rootElement scores worse).
    //
    // Issue #236: PURL and CPE have different escape rules, so they
    // are sanitized separately. The PURL uses
    // `encode_purl_segment` (the same helper CDX uses for its
    // `metadata.component.purl`), which preserves colon literals
    // (so `postgres:16` → `postgres:16`, matching CDX). Pre-fix
    // this path used `url_friendly` for both, producing
    // `postgres-16` for the SPDX 3 PURL — yet a third per-format
    // root-identity variant alongside CDX's `postgres:16` and the
    // SPDX 2.3 path's `postgres_16` (also fixed in this milestone).
    // #1402 — no CPE: a `waybill`-vendor CPE named waybill as the vendor
    // of software it did not make.
    let synth_purl = format!(
        "pkg:generic/{}@0.0.0",
        waybill_common::types::purl::encode_purl_segment(scan.target_name),
    );
    let synth_iri = format!(
        "{doc_iri}/pkg-root-{}",
        hash_prefix(synth_purl.as_bytes(), 16)
    );
    let mut synth_pkg = json!({
        "type": "software_Package",
        "spdxId": synth_iri,
        "creationInfo": CREATION_INFO_ID,
        "name": scan.target_name,
        "software_packageVersion": "0.0.0",
        "software_packageUrl": synth_purl,
        "externalIdentifier": [
            {
                "type": "ExternalIdentifier",
                "externalIdentifierType": "packageUrl",
                "identifier": synth_purl,
            },
        ],
    });
    add_root_cpes(&mut synth_pkg, &scan.root_override.cpes);
    packages.insert(0, synth_pkg);
    (vec![synth_iri], true)
}

/// Replace characters that aren't legal in a PURL name with `-`.
fn url_friendly(s: &str) -> String {
    s.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '.' || c == '_' {
                c
            } else {
                '-'
            }
        })
        .collect()
}

fn hash_prefix(input: &[u8], chars: usize) -> String {
    let digest = Sha256::digest(input);
    let encoded = BASE32_NOPAD.encode(&digest);
    encoded[..chars].to_string()
}

/// Stable scan fingerprint — same inputs the SPDX 2.3
/// `documentNamespace` and the milestone-010 stub use, so re-runs
/// produce the same document IRI (FR-015 / SC-006).
fn scan_fingerprint(scan: &ScanArtifacts<'_>, cfg: &OutputConfig) -> String {
    let mut hasher = Sha256::new();
    hasher.update(b"spdx3\n");
    hasher.update(b"target=");
    hasher.update(scan.target_name.as_bytes());
    hasher.update(b"\nmikebom=");
    hasher.update(cfg.mikebom_version.as_bytes());
    hasher.update(b"\npurls=");
    let mut purls: Vec<&str> =
        scan.components.iter().map(|c| c.purl.as_str()).collect();
    purls.sort_unstable();
    for p in purls {
        hasher.update(p.as_bytes());
        hasher.update(b"\n");
    }
    let digest = hasher.finalize();
    BASE32_NOPAD.encode(&digest)[..24].to_string()
}

/// Spec 1491 (FR-001, FR-007) — a synthetic subject's `--root-cpe` values,
/// as `cpe23` identifiers with the operator comment, after the PURL. A
/// scanned subject carries them on its component instead.
fn add_root_cpes(pkg: &mut serde_json::Value, cpes: &[waybill_common::types::cpe::Cpe]) {
    if cpes.is_empty() {
        return;
    }
    let Some(obj) = pkg.as_object_mut() else { return };
    let ids = obj
        .entry("externalIdentifier")
        .or_insert_with(|| serde_json::Value::Array(Vec::new()));
    if let Some(arr) = ids.as_array_mut() {
        for cpe in cpes {
            arr.push(json!({
                "type": "ExternalIdentifier",
                "externalIdentifierType": "cpe23",
                "identifier": cpe.as_str(),
                "comment": crate::generate::cpe_source::ROOT_CPE_COMMENT,
            }));
        }
    }
}
