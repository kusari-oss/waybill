//! SPDX 3.0.1-side parity extractors (milestone 022 commit 4).
//!
//! Mirrors `extractors/cdx.rs` and `extractors/spdx2.rs` but for
//! SPDX 3.0.1 graph shape (`@graph[]` of typed elements, IRI-keyed
//! relationships). Owns every `spdx3_*` and `c*_spdx3` /
//! `d*_spdx3` / `e*_spdx3` / `f*_spdx3` / `g*_spdx3` extractor
//! function referenced by `EXTRACTORS` in `super::mod`.

use std::collections::BTreeSet;

use serde_json::Value;

use super::common::{
    extract_mikebom_annotation_values, normalize_alg, spdx_relationship_edges, spdx_relationship_edges_commented,
    walk_spdx3_packages,
};

/// Single-format SPDX 3 C-section stub generator.
macro_rules! spdx3_anno {
    ($name:ident, $field:literal, component) => {
        pub(super) fn $name(doc: &Value) -> BTreeSet<String> {
            extract_mikebom_annotation_values(doc, $field, false)
        }
    };
    ($name:ident, $field:literal, document) => {
        pub(super) fn $name(doc: &Value) -> BTreeSet<String> {
            extract_mikebom_annotation_values(doc, $field, true)
        }
    };
}

// ============================================================
// Section A — Core identity (A1-A12)
// ============================================================

pub(super) fn spdx3_purl(doc: &Value) -> BTreeSet<String> {
    walk_spdx3_packages(doc)
        .iter()
        .filter_map(|p| {
            p.get("software_packageUrl")
                .and_then(|v| v.as_str())
                .map(String::from)
        })
        .collect()
}

pub(super) fn spdx3_name(doc: &Value) -> BTreeSet<String> {
    walk_spdx3_packages(doc)
        .iter()
        .filter_map(|p| p.get("name").and_then(|v| v.as_str()).map(String::from))
        .collect()
}

pub(super) fn spdx3_version(doc: &Value) -> BTreeSet<String> {
    walk_spdx3_packages(doc)
        .iter()
        .filter_map(|p| {
            p.get("software_packageVersion")
                .and_then(|v| v.as_str())
                .map(String::from)
        })
        .collect()
}

pub(super) fn spdx3_hashes(doc: &Value) -> BTreeSet<String> {
    walk_spdx3_packages(doc)
        .iter()
        .flat_map(|p| {
            p.get("verifiedUsing")
                .and_then(|v| v.as_array())
                .map(|arr| arr.as_slice())
                .unwrap_or(&[])
                .iter()
                .filter_map(|h| {
                    let alg = h.get("algorithm").and_then(|v| v.as_str())?;
                    let val = h.get("hashValue").and_then(|v| v.as_str())?;
                    Some(format!("{}:{}", normalize_alg(alg), val))
                })
        })
        .collect()
}

pub(super) fn spdx3_homepage(doc: &Value) -> BTreeSet<String> {
    walk_spdx3_packages(doc)
        .iter()
        .filter_map(|p| {
            p.get("software_homePage")
                .and_then(|v| v.as_str())
                .map(String::from)
        })
        .collect()
}
pub(super) fn spdx3_vcs(doc: &Value) -> BTreeSet<String> {
    walk_spdx3_packages(doc)
        .iter()
        .filter_map(|p| {
            p.get("software_sourceInfo")
                .and_then(|v| v.as_str())
                .map(String::from)
        })
        .collect()
}
pub(super) fn spdx3_distribution(doc: &Value) -> BTreeSet<String> {
    walk_spdx3_packages(doc)
        .iter()
        .filter_map(|p| {
            p.get("software_downloadLocation")
                .and_then(|v| v.as_str())
                .map(String::from)
        })
        .collect()
}

/// A14–A16: locators of a package's `externalRef[]` entries of one
/// `externalRefType`. `locator` is array-typed in SPDX 3.
fn spdx3_external_ref_by_type(doc: &Value, ref_type: &str) -> BTreeSet<String> {
    walk_spdx3_packages(doc)
        .iter()
        .flat_map(|p| {
            p.get("externalRef")
                .and_then(|v| v.as_array())
                .map(|arr| arr.as_slice())
                .unwrap_or(&[])
                .iter()
                .filter(|r| r.get("externalRefType").and_then(|v| v.as_str()) == Some(ref_type))
                .flat_map(|r| {
                    r.get("locator")
                        .and_then(|v| v.as_array())
                        .map(|arr| arr.as_slice())
                        .unwrap_or(&[])
                        .iter()
                        .filter_map(|l| l.as_str().map(String::from))
                })
        })
        .collect()
}
pub(super) fn spdx3_issue_tracker(doc: &Value) -> BTreeSet<String> {
    spdx3_external_ref_by_type(doc, "issueTracker")
}
pub(super) fn spdx3_documentation(doc: &Value) -> BTreeSet<String> {
    spdx3_external_ref_by_type(doc, "documentation")
}
pub(super) fn spdx3_attestation(doc: &Value) -> BTreeSet<String> {
    spdx3_external_ref_by_type(doc, "buildMeta")
}

/// Milestone 104 — per-component role from SPDX 3
/// `software_Package.software_primaryPurpose`. Returns
/// `<purl>=<role>` strings. The SPDX 3 values are already lowercase
/// (`application`/`library`/`file`) so the cross-format byte
/// comparison with CDX succeeds directly.
///
/// Scoped to binary-reader-emitted Packages only — detected via the
/// `waybill:binary-class` Annotation element pointing at the
/// package's IRI. Mirrors the scoping in `cdx_binary_role`; see
/// that function for rationale.
pub(super) fn spdx3_binary_role(doc: &Value) -> BTreeSet<String> {
    let Some(graph) = doc.get("@graph").and_then(|v| v.as_array()) else {
        return BTreeSet::new();
    };
    // Build the set of package IRIs that have a `waybill:binary-class`
    // Annotation pointing at them (`subject` field).
    let binary_reader_iris: std::collections::BTreeSet<&str> = graph
        .iter()
        .filter(|el| el.get("type").and_then(|v| v.as_str()) == Some("Annotation"))
        .filter(|el| {
            el.get("statement")
                .and_then(|v| v.as_str())
                .map(|s| s.contains("\"field\":\"waybill:binary-class\""))
                .unwrap_or(false)
        })
        .filter_map(|el| el.get("subject").and_then(|v| v.as_str()))
        .collect();
    walk_spdx3_packages(doc)
        .iter()
        .filter_map(|p| {
            let iri = p.get("spdxId").and_then(|v| v.as_str())?;
            if !binary_reader_iris.contains(iri) {
                return None;
            }
            let purl = p
                .get("software_packageUrl")
                .and_then(|v| v.as_str())?;
            let mut purpose = p.get("software_primaryPurpose").and_then(|v| v.as_str())?;
            // Spec 1533 (research R8): a test-scoped binary's role moves to
            // `software_additionalPurpose`.
            if purpose == "test" {
                purpose = p
                    .get("software_additionalPurpose")
                    .and_then(|v| v.as_array())
                    .and_then(|a| a.first())
                    .and_then(|v| v.as_str())?;
            }
            match purpose {
                // Spec 1683: `archive`.
                "application" | "library" | "file" | "archive" => {
                    Some(format!("{purl}={purpose}"))
                }
                _ => None,
            }
        })
        .collect()
}

pub(super) fn spdx3_cpe(doc: &Value) -> BTreeSet<String> {
    walk_spdx3_packages(doc)
        .iter()
        .flat_map(|p| {
            p.get("externalIdentifier")
                .and_then(|v| v.as_array())
                .map(|arr| arr.as_slice())
                .unwrap_or(&[])
                .iter()
                .filter(|e| {
                    e.get("externalIdentifierType").and_then(|v| v.as_str()) == Some("cpe23")
                })
                .filter_map(|e| {
                    e.get("identifier")
                        .and_then(|v| v.as_str())
                        .map(String::from)
                })
        })
        .collect()
}

// SPDX 3 walks simplelicensing_LicenseExpression elements + their
// hasDeclared/hasConcludedLicense Relationships.
fn spdx3_license_expressions_by_relationship(
    doc: &Value,
    rel_type: &str,
) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let Some(graph) = doc.get("@graph").and_then(|v| v.as_array()) else {
        return out;
    };
    let mut expr_by_iri = std::collections::BTreeMap::new();
    for el in graph {
        if el.get("type").and_then(|v| v.as_str())
            == Some("simplelicensing_LicenseExpression")
        {
            if let (Some(id), Some(expr)) = (
                el.get("spdxId").and_then(|v| v.as_str()),
                el.get("simplelicensing_licenseExpression")
                    .and_then(|v| v.as_str()),
            ) {
                expr_by_iri.insert(id.to_string(), expr.to_string());
            }
        }
    }
    for el in graph {
        if el.get("type").and_then(|v| v.as_str()) != Some("Relationship") {
            continue;
        }
        if el.get("relationshipType").and_then(|v| v.as_str()) != Some(rel_type) {
            continue;
        }
        let Some(targets) = el.get("to").and_then(|v| v.as_array()) else {
            continue;
        };
        for t in targets {
            if let Some(iri) = t.as_str() {
                if let Some(expr) = expr_by_iri.get(iri) {
                    out.insert(expr.clone());
                }
            }
        }
    }
    out
}
pub(super) fn spdx3_licenses_declared(doc: &Value) -> BTreeSet<String> {
    spdx3_license_expressions_by_relationship(doc, "hasDeclaredLicense")
}
pub(super) fn spdx3_licenses_concluded(doc: &Value) -> BTreeSet<String> {
    spdx3_license_expressions_by_relationship(doc, "hasConcludedLicense")
}

/// A5 (spec 1988): each package's first `originatedBy` `Person`.
pub(super) fn spdx3_first_author(doc: &Value) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let Some(graph) = doc.get("@graph").and_then(|v| v.as_array()) else {
        return out;
    };
    // Spec 1989 (research R7): a `Person`'s name, and ` <email>` from its
    // `email` external identifier.
    let person_by_iri: std::collections::BTreeMap<&str, String> = graph
        .iter()
        .filter(|el| el.get("type").and_then(|v| v.as_str()) == Some("Person"))
        .filter_map(|el| {
            let name = el.get("name")?.as_str()?;
            let email = el
                .get("externalIdentifier")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .find(|x| x.get("externalIdentifierType").and_then(Value::as_str) == Some("email"))
                .and_then(|x| x.get("identifier")?.as_str());
            let shown = match email {
                Some(e) => format!("{name} <{e}>"),
                None => name.to_string(),
            };
            Some((el.get("spdxId")?.as_str()?, shown))
        })
        .collect();
    for p in walk_spdx3_packages(doc) {
        let first = p.get("originatedBy").and_then(|v| v.as_array()).and_then(|a| a.first()).and_then(|v| v.as_str());
        if let Some(name) = first.and_then(|iri| person_by_iri.get(iri)) {
            out.insert(name.clone());
        }
    }
    out
}

pub(super) fn spdx3_supplier(doc: &Value) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let Some(graph) = doc.get("@graph").and_then(|v| v.as_array()) else {
        return out;
    };
    let mut name_by_iri = std::collections::BTreeMap::new();
    for el in graph {
        if matches!(
            el.get("type").and_then(|v| v.as_str()),
            Some("Organization") | Some("Person")
        ) {
            if let (Some(id), Some(name)) = (
                el.get("spdxId").and_then(|v| v.as_str()),
                el.get("name").and_then(|v| v.as_str()),
            ) {
                name_by_iri.insert(id.to_string(), name.to_string());
            }
        }
    }
    for p in walk_spdx3_packages(doc) {
        if let Some(iri) = p.get("suppliedBy").and_then(|v| v.as_str()) {
            if let Some(name) = name_by_iri.get(iri) {
                out.insert(name.clone());
            }
        }
    }
    out
}

// ============================================================
// Section B — Graph structure (B1-B4)
// ============================================================

/// Spec 2002 (#1854): the IRIs of packages annotated
/// `waybill:lifecycle-scope: optional` (the annotation envelope's `field`).
fn optional_iris(graph: &[Value]) -> std::collections::BTreeSet<String> {
    graph
        .iter()
        .filter(|el| el.get("type").and_then(|v| v.as_str()) == Some("Annotation"))
        .filter_map(|el| {
            let statement: Value = serde_json::from_str(el.get("statement")?.as_str()?).ok()?;
            (statement.get("field")?.as_str()? == "waybill:lifecycle-scope" && statement.get("value")?.as_str()? == "optional")
                .then(|| el.get("subject")?.as_str().map(str::to_string))
                .flatten()
        })
        .collect()
}

pub(super) fn spdx3_runtime_deps(doc: &Value) -> BTreeSet<String> {
    // Milestone 085: SPDX 3 puts lifecycle classification on the
    // Relationship itself via the `scope` parameter (per milestone
    // 052/part-2 — `dev` / `build` / `test` / `runtime`). The
    // generic `spdx_relationship_edges` walker can't see that
    // because B2 (dev) is signaled by a separate annotation
    // mechanism in this extractor file. For the runtime bucket,
    // include only relationships whose scope is absent or runtime;
    // exclude any with scope=dev/build/test so SPDX 3 matches CDX's
    // post-085 per-edge classifier (which excludes edges where the
    // target carries `scope: "excluded"`) and SPDX 2.3's typed
    // relationshipType filter (which excludes DEV/BUILD/TEST_*_OF
    // by counting only DEPENDS_ON).
    let Some(graph) = doc.get("@graph").and_then(|v| v.as_array()) else {
        return BTreeSet::new();
    };
    let mut purl_by_iri: std::collections::BTreeMap<String, String> =
        std::collections::BTreeMap::new();
    for el in graph {
        if matches!(el.get("type").and_then(|v| v.as_str()), Some("software_Package") | Some("dataset_DatasetPackage")) {
            if let (Some(iri), Some(purl)) = (
                el.get("spdxId").and_then(|v| v.as_str()),
                el.get("software_packageUrl").and_then(|v| v.as_str()),
            ) {
                purl_by_iri.insert(iri.to_string(), purl.to_string());
            }
        }
    }
    let optional = optional_iris(graph);
    let mut out = BTreeSet::new();
    for el in graph {
        let el_type = el.get("type").and_then(|v| v.as_str());
        if !matches!(el_type, Some("Relationship") | Some("LifecycleScopedRelationship")) {
            continue;
        }
        if el.get("relationshipType").and_then(|v| v.as_str()) != Some("dependsOn") {
            continue;
        }
        let scope = el.get("scope").and_then(|v| v.as_str());
        if matches!(scope, Some("development") | Some("build") | Some("test")) {
            continue;
        }

        let Some(from_iri) = el.get("from").and_then(|v| v.as_str()) else {
            continue;
        };
        let Some(to_arr) = el.get("to").and_then(|v| v.as_array()) else {
            continue;
        };
        let Some(from_purl) = purl_by_iri.get(from_iri) else {
            continue;
        };
        for t in to_arr {
            if let Some(t_iri) = t.as_str() {
                if optional.contains(t_iri) {
                    continue;
                }
                if let Some(to_purl) = purl_by_iri.get(t_iri) {
                    out.insert(format!("{from_purl}->{to_purl}"));
                }
            }
        }
    }
    out
}

// SPDX 3 lacks `devDependencyOf`; per milestone-052/part-2 the
// dev-vs-runtime distinction lives on the `Relationship` itself
// via the `scope` parameter (`dev` / `build` / `test`).
//
// Milestone 085: walk `dependsOn` Relationships and include only
// those whose `scope` is dev/build/test. Mirrors B1 (which
// excludes the same scopes) and matches SPDX 2.3's typed
// DEV/BUILD/TEST_DEPENDENCY_OF representation. The previous
// implementation read a deprecated `waybill:dev-dependency`
// annotation on the source Package; that annotation was removed
// when 052/part-2 promoted the native scope encoding.
pub(super) fn spdx3_dev_deps(doc: &Value) -> BTreeSet<String> {
    let Some(graph) = doc.get("@graph").and_then(|v| v.as_array()) else {
        return BTreeSet::new();
    };
    let mut purl_by_iri: std::collections::BTreeMap<String, String> =
        std::collections::BTreeMap::new();
    for el in graph {
        if matches!(el.get("type").and_then(|v| v.as_str()), Some("software_Package") | Some("dataset_DatasetPackage")) {
            if let (Some(iri), Some(purl)) = (
                el.get("spdxId").and_then(|v| v.as_str()),
                el.get("software_packageUrl").and_then(|v| v.as_str()),
            ) {
                purl_by_iri.insert(iri.to_string(), purl.to_string());
            }
        }
    }
    let optional = optional_iris(graph);
    let mut out = BTreeSet::new();
    for el in graph {
        let el_type = el.get("type").and_then(|v| v.as_str());
        if !matches!(el_type, Some("Relationship") | Some("LifecycleScopedRelationship")) {
            continue;
        }
        if el.get("relationshipType").and_then(|v| v.as_str()) != Some("dependsOn") {
            continue;
        }
        let scope = el.get("scope").and_then(|v| v.as_str());
        // Spec 2002 (#1854): SPDX 3 has no optional scope. Each target of a
        // runtime-typed edge that is annotated `waybill:lifecycle-scope:
        // optional` is B2 here and not B1 (`optional_iris`).
        let dev_scoped = matches!(scope, Some("development") | Some("build") | Some("test"));
        let Some(from_iri) = el.get("from").and_then(|v| v.as_str()) else {
            continue;
        };
        let Some(to_arr) = el.get("to").and_then(|v| v.as_array()) else {
            continue;
        };
        let Some(from_purl) = purl_by_iri.get(from_iri) else {
            continue;
        };
        for t in to_arr {
            if let Some(t_iri) = t.as_str() {
                if !dev_scoped && !optional.contains(t_iri) {
                    continue;
                }
                if let Some(to_purl) = purl_by_iri.get(t_iri) {
                    out.insert(format!("{from_purl}->{to_purl}"));
                }
            }
        }
    }
    out
}

pub(super) fn spdx3_containment(doc: &Value) -> BTreeSet<String> {
    spdx_relationship_edges(doc, "", "contains")
}

/// B5 `provides` (spec 1960): `other` with comment `provides`.
pub(super) fn spdx3_provides(doc: &Value) -> BTreeSet<String> {
    spdx_relationship_edges_commented(doc, "", "other", Some("provides"))
}

pub(super) fn spdx3_root(doc: &Value) -> BTreeSet<String> {
    let Some(graph) = doc.get("@graph").and_then(|v| v.as_array()) else {
        return BTreeSet::new();
    };
    let mut purl_by_iri: std::collections::BTreeMap<String, String> =
        std::collections::BTreeMap::new();
    for el in graph {
        if matches!(el.get("type").and_then(|v| v.as_str()), Some("software_Package") | Some("dataset_DatasetPackage")) {
            if let (Some(iri), Some(purl)) = (
                el.get("spdxId").and_then(|v| v.as_str()),
                el.get("software_packageUrl").and_then(|v| v.as_str()),
            ) {
                purl_by_iri.insert(iri.to_string(), purl.to_string());
            }
        }
    }
    let mut out = BTreeSet::new();
    for el in graph {
        if el.get("type").and_then(|v| v.as_str()) != Some("SpdxDocument") {
            continue;
        }
        let Some(roots) = el.get("rootElement").and_then(|v| v.as_array()) else {
            continue;
        };
        for r in roots {
            if let Some(iri) = r.as_str() {
                if let Some(purl) = purl_by_iri.get(iri) {
                    out.insert(purl.clone());
                }
            }
        }
    }
    out
}

// ============================================================
// Section C — annotation stubs (C1-C23 SPDX 3 side)
// ============================================================

spdx3_anno!(c1_spdx3, "waybill:source-type", component);
spdx3_anno!(c2_spdx3, "waybill:source-connection-ids", component);
spdx3_anno!(c3_spdx3, "waybill:deps-dev-match", component);
spdx3_anno!(c4_spdx3, "waybill:evidence-kind", component);
spdx3_anno!(c5_spdx3, "waybill:sbom-tier", component);
spdx3_anno!(c7_spdx3, "waybill:co-owned-by", component);
spdx3_anno!(c8_spdx3, "waybill:shade-relocation", component);
spdx3_anno!(c9_spdx3, "waybill:npm-role", component);
spdx3_anno!(c10_spdx3, "waybill:binary-class", component);
spdx3_anno!(c11_spdx3, "waybill:binary-stripped", component);
spdx3_anno!(c12_spdx3, "waybill:linkage-kind", component);
spdx3_anno!(c13_spdx3, "waybill:buildinfo-status", component);
spdx3_anno!(c14_spdx3, "waybill:detected-go", component);
spdx3_anno!(c15_spdx3, "waybill:binary-packed", component);
spdx3_anno!(c16_spdx3, "waybill:confidence", component);
spdx3_anno!(c17_spdx3, "waybill:raw-version", component);
spdx3_anno!(c18_spdx3, "waybill:source-files", component);
spdx3_anno!(c19_spdx3, "waybill:cpe-candidates", component);
spdx3_anno!(c20_spdx3, "waybill:requirement-ranges", component);
spdx3_anno!(c21_spdx3, "waybill:generation-context", document);
spdx3_anno!(c22_spdx3, "waybill:os-release-missing-fields", document);
/// #993 (C23): all four subkeys — see `cdx::TRACE_INTEGRITY_SUBKEYS`.
pub(super) fn c23_spdx3(doc: &Value) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for key in super::cdx::TRACE_INTEGRITY_SUBKEYS {
        for value in extract_mikebom_annotation_values(doc, key, true) {
            out.insert(format!("{key}={value}"));
        }
    }
    out
}

// C24-C26 (milestone 023 — ELF identity, surfaced via the
// extra_annotations bag in entry.rs::make_file_level_component).
spdx3_anno!(c24_spdx3, "waybill:elf-build-id", component);
spdx3_anno!(c25_spdx3, "waybill:elf-runpath", component);
spdx3_anno!(c26_spdx3, "waybill:elf-debuglink", component);

// C27-C29 (milestone 025 — Go VCS metadata).
spdx3_anno!(c27_spdx3, "waybill:go-vcs-revision", component);
spdx3_anno!(c28_spdx3, "waybill:go-vcs-time", component);
spdx3_anno!(c29_spdx3, "waybill:go-vcs-modified", component);

// C30-C32 (milestone 024 — Mach-O binary identity).
spdx3_anno!(c30_spdx3, "waybill:macho-uuid", component);
spdx3_anno!(c31_spdx3, "waybill:macho-rpath", component);
spdx3_anno!(c32_spdx3, "waybill:macho-min-os", component);

// C33-C35 (milestone 028 — PE binary identity).
spdx3_anno!(c33_spdx3, "waybill:pe-pdb-id", component);
spdx3_anno!(c34_spdx3, "waybill:pe-machine", component);
spdx3_anno!(c35_spdx3, "waybill:pe-subsystem", component);

// C36 (milestone 029 — cargo-auditable cross-link).
spdx3_anno!(c36_spdx3, "waybill:detected-cargo-auditable", component);

// C37-C39 (milestone 030 — Mach-O codesign metadata).
spdx3_anno!(c37_spdx3, "waybill:macho-codesign-identifier", component);
spdx3_anno!(c38_spdx3, "waybill:macho-codesign-flags",      component);
spdx3_anno!(c39_spdx3, "waybill:macho-codesign-team-id",    component);

// C40 (milestone 048 — component-role classifier).
spdx3_anno!(c40_spdx3, "waybill:component-role",            component);

// C41 (milestone 050 — not-linked classifier).
spdx3_anno!(c41_spdx3, "waybill:not-linked",                component);

// C44 removed in milestone 170 — see cdx.rs for context.

// C45 — per-component orphan-reason (milestone 061).
spdx3_anno!(c45_spdx3, "waybill:orphan-reason",             component);

// C46 — per-component cross-tier source-document binding (milestone 072
// PR-A T008). Carrier shape per
// `contracts/source-document-binding-annotation.md` C-3 SPDX 3.
spdx3_anno!(c46_spdx3, "waybill:source-document-binding",  component);

// C48 — per-component go-resolver-step provenance (milestone 091).
spdx3_anno!(c48_spdx3, "waybill:resolver-step",            component);

// C49-C52 — milestone-098 build-tier provenance signals
// (compiler/linker stamps). Emitted as `Annotation` elements with
// `statement = "waybill:<key>=<value>"` per SPDX 3 conventions.
spdx3_anno!(c49_spdx3, "waybill:elf-compiler-stamps",      component);
spdx3_anno!(c50_spdx3, "waybill:macho-build-version",      component);
spdx3_anno!(c51_spdx3, "waybill:macho-build-tools",        component);
spdx3_anno!(c52_spdx3, "waybill:pe-linker-version",        component);

// Milestone 103 — Bazel WORKSPACE / CMake source-tree readers.
// Both emit as `Annotation` elements with the
// `waybill:<key>=<value>` statement prefix.
spdx3_anno!(c53_spdx3, "waybill:download-url",             component);
spdx3_anno!(c54_spdx3, "waybill:bazel-archive-name",       component);
// C55 — closed-enum source-mechanism. See cdx.rs for the docs.
spdx3_anno!(c55_spdx3, "waybill:source-mechanism",         component);
// C56 — `waybill:also-detected-via` (spec 1639, #1558). The other
// readers' source mechanisms on a merged component: a sorted JSON array,
// carried as a component property (CDX) and an annotation (SPDX), the same
// shape C233 uses. Milestone 105's `methods[]` carrier was outside the
// CycloneDX 1.6 schema (#1442) and is gone (spec 1639 research R1, R8).
spdx3_anno!(c56_spdx3, "waybill:also-detected-via",     component);

// C57 — `waybill:build-reference` (FR-008a). Closed enum.
spdx3_anno!(c57_spdx3, "waybill:build-reference",          component);

// C58 — `waybill:fingerprint-corpus-sha` (milestone 108 FR-005).
// 12-hex SHA prefix OR literal `bundled` sentinel.
spdx3_anno!(c58_spdx3, "waybill:fingerprint-corpus-sha",   component);

// C59 — `waybill:fingerprint-confidence` (milestone 110 FR-017).
// Numeric "X.XX" fused-confidence string.
spdx3_anno!(c59_spdx3, "waybill:fingerprint-confidence",   component);

// C60 — `waybill:build-inclusion` (milestone 112). Open-enum
// `unknown` / `not-needed` — parity bridge (`LifecycleScopeType`
// has no excluded/unknown value).
spdx3_anno!(c60_spdx3, "waybill:build-inclusion",          component);

// C61 — `waybill:build-inclusion-derivation` (milestone 112).
// Provenance discriminator for C60 `not-needed`.
spdx3_anno!(c61_spdx3, "waybill:build-inclusion-derivation", component);

// C62 — `waybill:lifecycle-scope-derivation` (test-closure fix +
// milestone 112). Unlike C42 (scope itself rides the native
// `LifecycleScopeType`), the derivation has no native carrier, so
// the annotation IS emitted on SPDX 3.
spdx3_anno!(c62_spdx3, "waybill:lifecycle-scope-derivation", component);

// C63 — `waybill:exclude-path` (milestone 113 FR-014 / SC-007).
// Envelope-level transparency annotation. Document-scope, mirrors
// CDX `metadata.properties[].waybill:exclude-path`.
spdx3_anno!(c63_spdx3, "waybill:exclude-path",             document);

// C64 — `waybill:produces-binaries` (milestone 116). Per-Package
// graph-element annotation listing produced binary names.
spdx3_anno!(c64_spdx3, "waybill:produces-binaries",        component);

// C65 — `waybill:source-tier = "declared"` (milestone 119).
// Per-component graph-element annotation; value-set extension on
// the existing source-tier key.
spdx3_anno!(c65_spdx3, "waybill:source-tier",              component);

// C66 — `waybill:supplement-cdx` (milestone 119). Document-scope
// provenance for `--supplement-cdx`; envelope shape mirrors C63.
spdx3_anno!(c66_spdx3, "waybill:supplement-cdx",           document);

// Milestone 127: C69 — envelope-level mirror of CDX C69. Same emission
// gating as the CDX side.
spdx3_anno!(c69_spdx3, "waybill:root-selection-heuristic", document);

// Milestone 128: C70..C86 — Yocto annotation family.
spdx3_anno!(c70_spdx3, "waybill:srcrev",                    component);
spdx3_anno!(c71_spdx3, "waybill:src-uri",                   component);
spdx3_anno!(c72_spdx3, "waybill:srcrev-by-machine",         component);
spdx3_anno!(c73_spdx3, "waybill:yocto-layer",               component);
spdx3_anno!(c74_spdx3, "waybill:yocto-layer-version",       component);
spdx3_anno!(c75_spdx3, "waybill:yocto-layer-series",        component);
spdx3_anno!(c76_spdx3, "waybill:bbappend-applied",          component);
spdx3_anno!(c77_spdx3, "waybill:depends-unresolved",        component);
spdx3_anno!(c78_spdx3, "waybill:rdepends-unresolved",       component);
spdx3_anno!(c79_spdx3, "waybill:yocto-unexpanded-vars",     component);
spdx3_anno!(c80_spdx3, "waybill:yocto-license-closed",      component);
spdx3_anno!(c81_spdx3, "waybill:yocto-description",         component);
spdx3_anno!(c82_spdx3, "waybill:src-uri-local-only",        component);
spdx3_anno!(c83_spdx3, "waybill:yocto-class-extend",        component);
spdx3_anno!(c84_spdx3, "waybill:yocto-overrides-merged",    component);
spdx3_anno!(c85_spdx3, "waybill:yocto-recipe-name",         component);
spdx3_anno!(c86_spdx3, "waybill:yocto-recipe-version",      component);
spdx3_anno!(c87_spdx3, "waybill:assembly-version-informational-stripped", component);
spdx3_anno!(c88_spdx3, "waybill:layer-digest", component);
spdx3_anno!(c91_spdx3, "waybill:component-tier", component);
spdx3_anno!(c92_spdx3, "waybill:file-paths", component);
spdx3_anno!(c93_spdx3, "waybill:file-inventory-skipped-oversize", document);
spdx3_anno!(c94_spdx3, "waybill:file-inventory-skipped-special-files", document);
spdx3_anno!(c168_spdx3, "waybill:file-inventory-skipped-build-dirs", document);
spdx3_anno!(c95_spdx3, "waybill:file-inventory-unreadable", document);
spdx3_anno!(c96_spdx3, "waybill:file-paths-truncated", component);
spdx3_anno!(c97_spdx3, "waybill:file-inventory-mode", document);
spdx3_anno!(c98_spdx3, "waybill:license-concluded-source", component);
// Milestone 134 (closes #125): divergent-PURL detection — see cdx.rs
// for the C99/C100 design notes.
spdx3_anno!(c99_spdx3, "waybill:duplicate-purl-divergent", component);
spdx3_anno!(c100_spdx3, "waybill:purl-collisions-detected", document);
// Milestone 147: npm peerDependencies emit DEPENDS_ON edges; the
// peer-edge-targets annotation lists their PURLs so consumers can
// filter install-vs-functional. Per-component graph-element annotation.
spdx3_anno!(c101_spdx3, "waybill:peer-edge-targets", component);
// Milestone 149 (closes #151): preserves manifest-derived main-module
// as a library entry when --root-name override fires + the new
// --preserve-manifest-main-module flag is set. Per-component
// graph-element annotation.
spdx3_anno!(c102_spdx3, "waybill:demoted-from-main-module", component);

// C103 — `waybill:cmake-find-package-name` (milestone 155). Per-component
// graph-element annotation.
spdx3_anno!(c103_spdx3, "waybill:cmake-find-package-name", component);

// Milestone 158 (closes #492): C104/C105 — document-scope graph-
// completeness signal + reason. See contracts/annotation-schema.md.
spdx3_anno!(c104_spdx3, "waybill:graph-completeness",        document);
spdx3_anno!(c105_spdx3, "waybill:graph-completeness-reason", document);

// Milestone 159 (closes #493): C106/C107 — per-component alias-provenance
// annotations.
spdx3_anno!(c106_spdx3, "waybill:pnpm-alias",                component);
spdx3_anno!(c107_spdx3, "waybill:yarn-alias",                component);

// Milestone 160 (closes #494): C108/C109 per-component + C110/C111
// document-scope Go-transitive coverage annotations.
spdx3_anno!(c108_spdx3, "waybill:go-transitive-source",             component);
spdx3_anno!(c109_spdx3, "waybill:go-transitive-unresolved-reason",  component);
spdx3_anno!(c110_spdx3, "waybill:go-transitive-coverage",           document);
spdx3_anno!(c111_spdx3, "waybill:go-transitive-coverage-reason",    document);

// Milestone 161 (closes #495): C112 document-scope Go-workspace-mode
// detection annotation.
spdx3_anno!(c112_spdx3, "waybill:go-workspace-mode",                document);

// Milestone 204 (closes #554): C123 document-scope helm image-
// extraction-completeness annotation.
spdx3_anno!(c123_spdx3, "waybill:image-extraction-completeness",    document);

// Milestone 206 (closes #440): C124 doc-scope image-source annotation.
spdx3_anno!(c124_spdx3, "waybill:image-source",                     document);

// Milestone 210: per-component compiler-pipeline attribution — C130
// carries the merged `read_set` payload for traced components;
// C131 carries the closed-enum source label (`traced` | `unknown`).
// See contracts/annotations.md A-1 / A-2.
spdx3_anno!(c130_spdx3, "waybill:source-read-set",                  component);
spdx3_anno!(c131_spdx3, "waybill:read-set-source",                  component);

// Milestone 210: document-scope compiler-pipeline transparency
// (C132 completeness + C133 secrets-filtered count) + per-component
// C134 attach-late marker. See contracts/annotations.md A-3 / A-4 / A-5.
spdx3_anno!(c132_spdx3, "waybill:compiler-pipeline-completeness",   document);
spdx3_anno!(c133_spdx3, "waybill:secrets-read-filtered",            document);
spdx3_anno!(c134_spdx3, "waybill:trace-attach-late",                component);
spdx3_anno!(c135_spdx3, "waybill:package-shape",                    component);
spdx3_anno!(c136_spdx3, "waybill:go-toolchain-detected",            document);
// Milestone 218 (waybill#633): cross-ecosystem edge annotations.
spdx3_anno!(c137_spdx3, "waybill:cross-ecosystem-inference",             component);
spdx3_anno!(c138_spdx3, "waybill:cross-ecosystem-inference-ambiguous",   component);
spdx3_anno!(c139_spdx3, "waybill:cross-ecosystem-inference-unresolved",  document);
// Milestone 220: C140 doc-scope project-discovery-mode annotation.
spdx3_anno!(c140_spdx3, "waybill:project-discovery-mode",                document);
// Milestone 221 US3 (FR-011 + FR-012): C141 doc-scope CISA 2026 lifecycle alias.
spdx3_anno!(c141_spdx3, "waybill:cisa-2026-lifecycle",                   document);
// Milestone 221 US4 (FR-013): C142 doc-scope SBOM document version.
spdx3_anno!(c142_spdx3, "waybill:sbom-version",                          document);
// Milestone 223 US1: per-component pants-resolve name.
spdx3_anno!(c143_spdx3, "waybill:pants-resolve",                         component);
// Milestone 223 US1 (Q2 A): per-component source-URL for non-PyPI Pex entries.
spdx3_anno!(c144_spdx3, "waybill:source-url",                            component);
// Milestone 225 US1: per-component pants target address (BUILD-file-tier).
spdx3_anno!(c145_spdx3, "waybill:pants-target",                          component);
// Milestone 235 US4: C146 doc-scope Gradle resolution tier.
spdx3_anno!(c146_spdx3, "waybill:gradle-resolution-tier",                document);
// Milestone 235 US4: C147 doc-scope Gradle fallback-reason.
spdx3_anno!(c147_spdx3, "waybill:gradle-fallback-reason",                document);
// Milestone 235 US4 follow-on: C148 per-component Gradle subproject-tier.
spdx3_anno!(c148_spdx3, "waybill:gradle-subproject-tier",                component);
// Milestone 235 US4 follow-on: C149 per-component cache-freshness.
spdx3_anno!(c149_spdx3, "waybill:cache-freshness",                       component);
// Milestone 235 US4 follow-on: C150 per-component Gradle platform-import.
spdx3_anno!(c150_spdx3, "waybill:gradle-platform-import",                component);
// Milestone 236: C151 per-component unresolved-reason (all design-tier readers).
spdx3_anno!(c151_spdx3, "waybill:unresolved-reason",                     component);
// Milestone 663: C152 per-component resolver-tier annotation.
spdx3_anno!(c152_spdx3, "waybill:resolver-tier",                         component);
// Milestone 665: C153 document-scope binary-scan-suppressed annotation.
spdx3_anno!(c153_spdx3, "waybill:binary-scan-suppressed",                document);
// Milestone 670 T012 PR-3: C154 per-component PEP 508 direct-URL source metadata.
spdx3_anno!(c154_spdx3, "waybill:direct-url-source",                     component);
// Milestone 670 T013 PR-3: C155 per-component requirements-file scope classification.
spdx3_anno!(c155_spdx3, "waybill:python-req-file-scope",                 component);
// Milestone 671 T010/T011: C156 doc-scope file-inventory-source-shapes-active annotation.
spdx3_anno!(c156_spdx3, "waybill:file-inventory-source-shapes-active",   document);
// Milestone 674: C157 per-component python-lockfile-format annotation.
spdx3_anno!(c157_spdx3, "waybill:python-lockfile-format",                component);
spdx3_anno!(c158_spdx3, "waybill:enrichment-degraded",                  document);
spdx3_anno!(c159_spdx3, "waybill:unresolved-declared-dep-count",         document);
spdx3_anno!(c160_spdx3, "waybill:component-kind",                        component);
spdx3_anno!(c164_spdx3, "waybill:pants-resolve-namespace",                        component);

spdx3_anno!(c165_spdx3, "waybill:nix-nar-hash",     component);
spdx3_anno!(c166_spdx3, "waybill:nix-original-ref", component);spdx3_anno!(c161_spdx3, "waybill:resolve-ownership",                     document);
spdx3_anno!(c167_spdx3, "waybill:nix-original-pin-state", component);
spdx3_anno!(c169_spdx3, "waybill:nixpkgs-resolved-via", component);
spdx3_anno!(c170_spdx3, "waybill:haskell-version-unresolved-reason", component);
spdx3_anno!(c171_spdx3, "waybill:nixpkgs-candidate-compilers", component);
spdx3_anno!(c172_spdx3, "waybill:nixpkgs-version-disagreement", component);
spdx3_anno!(c173_spdx3, "waybill:nixpkgs-haskell-degraded", document);
spdx3_anno!(c174_spdx3, "waybill:nixpkgs-haskell-resolution", document);
spdx3_anno!(c175_spdx3, "waybill:nixpkgs-component-origin", component);
spdx3_anno!(c176_spdx3, "waybill:nixpkgs-haskell-closure", document);
spdx3_anno!(c178_spdx3, "waybill:nix-eval-tier", document);
spdx3_anno!(c179_spdx3, "waybill:nix-eval-system", document);
spdx3_anno!(c180_spdx3, "waybill:nix-eval-degraded", document);
spdx3_anno!(c177_spdx3, "waybill:nix-eval-superseded-version", component);
spdx3_anno!(c181_spdx3, "waybill:nix-eval-origin", component);
spdx3_anno!(c182_spdx3, "waybill:closure-role", component);
// C206 (m1282) — which of four kinds a `pname`-less closure member is.
spdx3_anno!(c206_spdx3, "waybill:closure-member-role", component);
spdx3_anno!(c207_spdx3, "waybill:closure-ecosystem-identity", component);
spdx3_anno!(
    c208_spdx3,
    "waybill:closure-ecosystem-identity-outcome",
    document
);
spdx3_anno!(c209_spdx3, "waybill:cpe-coverage", document);
spdx3_anno!(c210_spdx3, "waybill:closure-graph-admission", document);
spdx3_anno!(c211_spdx3, "waybill:closure-admission", component);
spdx3_anno!(c212_spdx3, "waybill:cpe-provenance", component);
// Milestone 1378 (#1396): C213–C215 — closure binary contents.
spdx3_anno!(c213_spdx3, "waybill:nix-closure-contents", document);
spdx3_anno!(c214_spdx3, "waybill:closure-contents", component);
spdx3_anno!(c215_spdx3, "waybill:closure-binary-identity", component);
// Milestone 1423 (#1423): C216 — how the closure scope marks were decided.
spdx3_anno!(c216_spdx3, "waybill:closure-scope-method", document);
// Milestone 1283 (#1283): C217 — the Nix evaluation policy.
spdx3_anno!(c217_spdx3, "waybill:nix-evaluation-policy", document);
// Milestone 966 (#966): C218 — the compiler release a boot library's version
// came from; C219 — which GHCs the closure named and whether the table has each.
spdx3_anno!(c218_spdx3, "waybill:boot-library-compiler", component);
spdx3_anno!(c219_spdx3, "waybill:ghc-boot-libraries", document);
spdx3_anno!(c183_spdx3, "waybill:patch-evidence-grade", document);
spdx3_anno!(c184_spdx3, "waybill:nix-closure", document);
// Milestone 1278 (#1348): C204 -- what the closure reader did not consult.
spdx3_anno!(c204_spdx3, "waybill:nix-closure-read", document);
spdx3_anno!(c205_spdx3, "waybill:closure-unclassified-refs", component);
spdx3_anno!(c190_spdx3, "waybill:nix-closure-degraded", document);
spdx3_anno!(c185_spdx3, "waybill:closure-patches", component);
spdx3_anno!(c186_spdx3, "waybill:nixpkgs-declaration", component);
spdx3_anno!(c187_spdx3, "waybill:nixpkgs-accepted-insecure", document);
spdx3_anno!(c188_spdx3, "waybill:nixpkgs-security", document);
spdx3_anno!(c189_spdx3, "waybill:nixpkgs-declaration-grade", document);
spdx3_anno!(c191_spdx3, "waybill:deps-dev-outcome", component);
spdx3_anno!(c192_spdx3, "waybill:deps-dev-outcomes", document);
spdx3_anno!(c193_spdx3, "waybill:vex-claims-omitted", document);
spdx3_anno!(c220_spdx3, "waybill:vex-claims-unscoped", document);
spdx3_anno!(c221_spdx3, "waybill:requirement-unsatisfied", component);
// Spec 1530 (#1515): C222.
spdx3_anno!(c222_spdx3, "waybill:git-submodule-coverage", document);
// #1524: C223.
spdx3_anno!(c223_spdx3, "waybill:binary-scan-skipped-test-inputs", document);
// Spec 1531 (#1531): C224, C225.
spdx3_anno!(c224_spdx3, "waybill:pkg-config-private-requires", component);
spdx3_anno!(c225_spdx3, "waybill:installed-library-coverage", document);
// Spec 1533 (#1564): C226.
spdx3_anno!(c226_spdx3, "waybill:test-scope-coverage", document);
// Spec 1534 (#1532): C227.
spdx3_anno!(c227_spdx3, "waybill:embedded-path-binaries", component);
spdx3_anno!(c228_spdx3, "waybill:bundled-source-trees", document);
spdx3_anno!(c229_spdx3, "waybill:declared-downloads", document);
spdx3_anno!(c230_spdx3, "waybill:python-owned-binaries", document);
// Spec 1538 (#1516, #1519).
spdx3_anno!(c231_spdx3, "waybill:cmake-fetch-coverage", document);
spdx3_anno!(c232_spdx3, "waybill:cmake-fetch-conditions", component);
spdx3_anno!(c233_spdx3, "waybill:superseded-declarations", component);
spdx3_anno!(c234_spdx3, "waybill:cmake-fetch-wrapper", component);
spdx3_anno!(c235_spdx3, "waybill:cmake-link-conditions", component);
spdx3_anno!(c236_spdx3, "waybill:cmake-find-conditions", component);
spdx3_anno!(c237_spdx3, "waybill:cmake-find-coverage", document);
// Spec 1618 (#1616): C238–C241, in-tree CMake projects.
spdx3_anno!(c238_spdx3, "waybill:declared-version-expression", component);
spdx3_anno!(c239_spdx3, "waybill:cmake-build-reach", component);
spdx3_anno!(c240_spdx3, "waybill:vendored", component);
spdx3_anno!(c241_spdx3, "waybill:vendored-signals", component);

// C242 — `waybill:fingerprint-also-matched` (spec 1639 FR-007): the other
// libraries whose symbol fingerprints matched the same binary, a sorted array.
spdx3_anno!(c242_spdx3, "waybill:fingerprint-also-matched", component);
// Spec 1651: C243 — a relabelled component's tier before `sbom edit --retier`.
spdx3_anno!(c243_spdx3, "waybill:retiered-from", component);
// Spec 1652: C244 — what `--project-discovery` dropped.
spdx3_anno!(c244_spdx3, "waybill:project-discovery-dropped", document);
spdx3_anno!(c245_spdx3, "waybill:cmake-build-settlement", component);
spdx3_anno!(c246_spdx3, "waybill:cmake-build-tree-coverage", document);
// Spec 1653: C247 — where a boot library's dependency edges came from.
spdx3_anno!(c247_spdx3, "waybill:boot-library-dependencies", component);
// Spec 1664: C248 — a Haskell package Nix admitted as a project member.
spdx3_anno!(c248_spdx3, "waybill:membership-source", component);
spdx3_anno!(c249_spdx3, "waybill:compiler-advisory-identity", document);
// Spec 1682: C250, C251.
spdx3_anno!(c250_spdx3, "waybill:device-code", component);
spdx3_anno!(c251_spdx3, "waybill:embedded-device-code", component);
// Spec 1683 (#1530): archives not descended into, with their reasons.
spdx3_anno!(c252_spdx3, "waybill:archives-not-opened", document);
// Spec 1685 (#1527): C253.
spdx3_anno!(c253_spdx3, "waybill:record-declared-name", component);
// Spec 1687 (#1819): C254.
spdx3_anno!(c254_spdx3, "waybill:bundled-tree-directory", component);
// Spec 1705 (#1541, #1820): C257, C258, C259.
spdx3_anno!(c257_spdx3, "waybill:therock-submodule", component);
spdx3_anno!(c258_spdx3, "waybill:therock-release", component);
spdx3_anno!(c259_spdx3, "waybill:bundled-candidate", component);
spdx3_anno!(c260_spdx3, "waybill:soname-resolution", component);
spdx3_anno!(c261_spdx3, "waybill:cmake-version-included-by", component);
spdx3_anno!(c255_spdx3, "waybill:cataloger-failures", document);
spdx3_anno!(c256_spdx3, "waybill:catalogers-selected", document);
spdx3_anno!(c262_spdx3, "waybill:profile", document);
spdx3_anno!(c263_spdx3, "waybill:licence-files", component);
spdx3_anno!(c264_spdx3, "waybill:licence-coverage", document);
spdx3_anno!(c265_spdx3, "waybill:arch-source", component);
spdx3_anno!(c266_spdx3, "waybill:assembly-cultures", component);
spdx3_anno!(c267_spdx3, "waybill:assembly-version-file", component);
spdx3_anno!(c268_spdx3, "waybill:assembly-version-informational", component);
spdx3_anno!(c269_spdx3, "waybill:assembly-version-runtime", component);
spdx3_anno!(c270_spdx3, "waybill:cabal-build-tool-executable", component);
spdx3_anno!(c271_spdx3, "waybill:cargo-auditable-kind", component);
spdx3_anno!(c272_spdx3, "waybill:cargo-auditable-source", component);
spdx3_anno!(c273_spdx3, "waybill:cargo-vcs-source-url", component);
spdx3_anno!(c274_spdx3, "waybill:composer-type", component);
spdx3_anno!(c275_spdx3, "waybill:copyright", component);
spdx3_anno!(c276_spdx3, "waybill:declared-as", component);
spdx3_anno!(c277_spdx3, "waybill:declared-hashes", component);
spdx3_anno!(c278_spdx3, "waybill:declared-version", component);
spdx3_anno!(c279_spdx3, "waybill:description", component);
spdx3_anno!(c280_spdx3, "waybill:dotnet-runtime-target", component);
spdx3_anno!(c281_spdx3, "waybill:elixir-extraction-mode", component);
spdx3_anno!(c282_spdx3, "waybill:erlang-app-dep-kind", component);
spdx3_anno!(c283_spdx3, "waybill:fingerprint-symbols-matched", component);
spdx3_anno!(c284_spdx3, "waybill:ghc-stdlib", component);
spdx3_anno!(c285_spdx3, "waybill:gradle-configurations", component);
spdx3_anno!(c286_spdx3, "waybill:helm-lock-authoritative", component);
spdx3_anno!(c287_spdx3, "waybill:image-name", component);
spdx3_anno!(c288_spdx3, "waybill:image-presence", component);
spdx3_anno!(c289_spdx3, "waybill:image-ref-raw", component);
spdx3_anno!(c290_spdx3, "waybill:image-ref-unresolved", component);
spdx3_anno!(c291_spdx3, "waybill:in-umbrella", component);
spdx3_anno!(c292_spdx3, "waybill:ipk-file-list", component);
spdx3_anno!(c293_spdx3, "waybill:layer-name", component);
spdx3_anno!(c294_spdx3, "waybill:license-source", component);
spdx3_anno!(c295_spdx3, "waybill:license-text-sha256", component);
spdx3_anno!(c296_spdx3, "waybill:lockfile-orphan", component);
spdx3_anno!(c297_spdx3, "waybill:opkg-status-fallback", component);
spdx3_anno!(c298_spdx3, "waybill:otp-stdlib", component);
spdx3_anno!(c299_spdx3, "waybill:path", component);
spdx3_anno!(c300_spdx3, "waybill:pypi-source-url", component);
spdx3_anno!(c301_spdx3, "waybill:requires-python", component);
spdx3_anno!(c302_spdx3, "waybill:resolve-classification-source", component);
spdx3_anno!(c303_spdx3, "waybill:scala-version-source", component);
spdx3_anno!(c304_spdx3, "waybill:scanner-discovered-copyright", component);
spdx3_anno!(c305_spdx3, "waybill:scanner-discovered-description", component);
spdx3_anno!(c306_spdx3, "waybill:scanner-discovered-licenses", component);
spdx3_anno!(c307_spdx3, "waybill:scanner-discovered-name", component);
spdx3_anno!(c308_spdx3, "waybill:scanner-discovered-supplier", component);
spdx3_anno!(c309_spdx3, "waybill:sdk-name", component);
spdx3_anno!(c310_spdx3, "waybill:service-endpoints", component);
spdx3_anno!(c311_spdx3, "waybill:source-file", component);
spdx3_anno!(c312_spdx3, "waybill:source-files-nested-url", component);
spdx3_anno!(c313_spdx3, "waybill:source-manifests", component);
spdx3_anno!(c314_spdx3, "waybill:source-revision", component);
spdx3_anno!(c315_spdx3, "waybill:stackage-resolver", component);
spdx3_anno!(c316_spdx3, "waybill:subspec", component);
spdx3_anno!(c317_spdx3, "waybill:supplement-licenses", component);
spdx3_anno!(c318_spdx3, "waybill:synthesized-from", component);
spdx3_anno!(c319_spdx3, "waybill:umbrella-root", component);
spdx3_anno!(c320_spdx3, "waybill:vcs-declared-ref", component);
spdx3_anno!(c321_spdx3, "waybill:vcs-ref", component);
spdx3_anno!(c322_spdx3, "waybill:version-constraint", component);
spdx3_anno!(c323_spdx3, "waybill:version-status", component);
spdx3_anno!(c324_spdx3, "waybill:yocto-layer-version-missing", component);
spdx3_anno!(c325_spdx3, "waybill:imported-by", component);
spdx3_anno!(c326_spdx3, "waybill:imported-documents", document);
spdx3_anno!(c337_spdx3, "waybill:scan-root-writes", document);
spdx3_anno!(c338_spdx3, "waybill:cargo-build-configurations", document);
spdx3_anno!(c339_spdx3, "waybill:source-checkout", document);
spdx3_anno!(c340_spdx3, "waybill:host-cache-facts", component);
spdx3_anno!(c341_spdx3, "waybill:unnamed-declarations", document);
spdx3_anno!(c342_spdx3, "waybill:template-manifests", document);
spdx3_anno!(c343_spdx3, "waybill:licence-disagreement", component);
spdx3_anno!(c344_spdx3, "waybill:vcpkg-port-version", component);
spdx3_anno!(c345_spdx3, "waybill:management-source", component);
spdx3_anno!(c346_spdx3, "waybill:gem-platforms", component);
spdx3_anno!(c327_spdx3, "waybill:imported-relationships", document);
spdx3_anno!(c328_spdx3, "waybill:imported-relationships-dropped", document);
spdx3_anno!(c331_spdx3, "waybill:crypto-coverage", document);
spdx3_anno!(c332_spdx3, "waybill:identity-corpus", document);
spdx3_anno!(c333_spdx3, "waybill:identity-source", component);
spdx3_anno!(c335_spdx3, "waybill:version-range", component);
spdx3_anno!(c336_spdx3, "waybill:pkg-config-name", component);
spdx3_anno!(c42_spdx3, "waybill:lifecycle-scope", component);
spdx3_anno!(c194_spdx3_raw, "waybill:derivation", document);
spdx3_anno!(c195_spdx3, "waybill:go-mod-why", document);
spdx3_anno!(c196_spdx3, "waybill:go-mod-why-reason", document);
// Milestone 1156: C197 per-component version-absence marker.
spdx3_anno!(c197_spdx3, "waybill:version-absence", component);

/// C198 — the source package, read back out of the native second
/// `externalIdentifier[packageUrl]` entry (#1248). Mirror of
/// `c198_spdx23`; both normalise to the string the CycloneDX property
/// holds.
pub(super) fn c198_spdx3(doc: &Value) -> BTreeSet<String> {
    walk_spdx3_packages(doc)
        .iter()
        .flat_map(|p| {
            p.get("externalIdentifier")
                .and_then(|v| v.as_array())
                .map(|arr| arr.as_slice())
                .unwrap_or(&[])
                .iter()
                .filter(|e| {
                    e.get("comment").and_then(|v| v.as_str())
                        == Some(
                            waybill_catalog::os_source_package::SOURCE_PACKAGE_COMMENT,
                        )
                })
                .filter_map(|e| e.get("identifier"))
                // See the note in `c198_spdx23`: canonicalised so all
                // three formats produce byte-identical strings.
                .flat_map(super::common::canonicalize_atomic_values)
        })
        .collect()
}

/// C194 — compared by projection only (milestone 1071).
pub(super) fn c194_spdx3(doc: &Value) -> BTreeSet<String> {
    super::common::derivation_projections(c194_spdx3_raw(doc))
}
spdx3_anno!(c163_spdx3, "waybill:document-resolve",                     document);
spdx3_anno!(c162_spdx3, "waybill:cabal-entries-skipped",                 document);
// Milestone 1273 (#1278): C200 doc-scope hpack read outcome.
spdx3_anno!(c200_spdx3, "waybill:hpack-read-outcome",                 document);

// C201 — milestone 1275: what the closure-identity pass concluded.
spdx3_anno!(c201_spdx3, "waybill:closure-identity", component);

// C202 — milestone 1276: the scope-exemption record.
spdx3_anno!(c202_spdx3, "waybill:scope-exemptions", document);

// C203 — milestone 1277: which analysis concluded the component is not
// in the artifact. Per-component, unlike C202.
spdx3_anno!(c203_spdx3, "waybill:scope-classification-source", component);

// Milestone 162 (closes #496): C113/C114 per-component Ruby built-in
// gem synthetic-component annotations.
spdx3_anno!(c113_spdx3, "waybill:synthetic-built-in",               component);
spdx3_anno!(c114_spdx3, "waybill:built-in-requirement",             component);

// Milestone 163 (closes #498): C115 per-component npm workspace-peer
// unresolved-declared-dep annotation.
spdx3_anno!(c115_spdx3, "waybill:unresolved-declared-dep",          component);
// Milestone 169 (closes #500 Q2): C116 per-source-component
// `waybill:dep-alternative-alternates` annotation for Debian/opkg alt-lists.
spdx3_anno!(c116_spdx3, "waybill:dep-alternative-alternates",       component);
// Milestone 172: C117 document-scope
// `waybill:go-transitive-fallback-count` annotation. Companion to C110.
spdx3_anno!(c117_spdx3, "waybill:go-transitive-fallback-count",     document);
// Milestone 173: C118 + C119 document-scope Go cache-warming
// annotations.
spdx3_anno!(c118_spdx3, "waybill:go-cache-warming-mode",            document);
spdx3_anno!(c119_spdx3, "waybill:go-cache-warming-failed",          document);
// Milestone 176: C120 per-component workspace-member annotation.
spdx3_anno!(c120_spdx3, "waybill:workspace-member",                 component);
// Milestone 176: C121 document-scope workspaces-detected aggregate.
spdx3_anno!(c121_spdx3, "waybill:workspaces-detected",              document);
// Milestone 179: C122 per-component optional-dep derivation source.
spdx3_anno!(c122_spdx3, "waybill:optional-derivation",              component);
spdx3_anno!(c199_spdx3, "waybill:cargo-activation-evidence",        component);

// C67 — `waybill:assertion-conflict` (milestone 119). Per-component
// graph-element annotation carrying the JSON-encoded array of
// conflict records.
spdx3_anno!(c67_spdx3, "waybill:assertion-conflict",       component);

// C68 — `waybill:kmp-source-set` (milestone 122). Per-component
// graph-element annotation carrying the JSON-encoded array of Kotlin
// Multiplatform source-set names that declared the dep.
spdx3_anno!(c68_spdx3, "waybill:kmp-source-set",           component);

// C47 — document-level user-defined identifiers (milestone 073).
// Per `contracts/identifiers-annotation.md` C-1 SPDX 3 and C-2
// SPDX 3: user-defined identifiers ride `Element.externalIdentifier[]`
// natively on the SpdxDocument element rather than a separate
// `waybill:identifiers` annotation. The C47 row must therefore
// reach into the native carrier and emit the same canonical
// `{scheme, value}` payload that the CDX/SPDX 2.3 sides produce from
// their respective annotation envelopes — filtering OUT the built-in
// schemes (which the CDX/SPDX 2.3 sides exclude from the C47 carrier
// entirely; built-ins ride standards-native carriers per C46-style
// pattern).
//
// Milestone 079 — waybill's internal scheme names (`image`, `repo`,
// `git`, `subject`, `attestation`) no longer appear in the
// `externalIdentifierType` field; that field now carries the SPDX 3
// controlled-vocab value (`other` for non-vocab built-ins) with the
// original scheme preserved on the `comment` field as
// `original-scheme: <name>`. The C47 extractor reconstructs the
// original waybill scheme via the comment-prefix recovery and
// continues to filter out built-ins so the cross-format C47 set
// matches CDX / SPDX 2.3.
pub(super) fn c47_spdx3(doc: &Value) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let Some(graph) = doc.get("@graph").and_then(|v| v.as_array()) else {
        return out;
    };
    for el in graph {
        if el.get("type").and_then(|v| v.as_str()) != Some("SpdxDocument") {
            continue;
        }
        let Some(idents) = el.get("externalIdentifier").and_then(|v| v.as_array()) else {
            continue;
        };
        for ident in idents {
            // Per milestone 079: recover the original waybill scheme
            // from the `comment` field's `original-scheme: ` prefix
            // when present, else fall through to the vocab value
            // (operator-named-vocab case, e.g., `cve` passthrough).
            let vocab_type = ident
                .get("externalIdentifierType")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let recovered_scheme: String = ident
                .get("comment")
                .and_then(|v| v.as_str())
                .and_then(|c| c.strip_prefix("original-scheme: "))
                .map(|s| s.to_string())
                .unwrap_or_else(|| vocab_type.to_string());
            // Filter to user-defined namespace only (matches the CDX
            // / SPDX 2.3 C47-annotation contents). Includes
            // `subject` per milestone 076.
            if matches!(
                recovered_scheme.as_str(),
                "repo" | "git" | "image" | "attestation" | "subject"
            ) {
                continue;
            }
            let value = ident.get("identifier").and_then(|v| v.as_str()).unwrap_or("");
            // Canonical payload shape: {"scheme":<name>,"value":<value>}.
            // Match the CDX/SPDX 2.3 annotation envelope payload shape
            // (no source_label — manual flags don't have one and
            // user-defined entries today never have an auto-detected
            // label).
            let canonical =
                serde_json::json!({"scheme": recovered_scheme, "value": value});
            // Use compact ordered form — same canonicalization the
            // CDX/SPDX 2.3 annotation extractors produce via
            // canonicalize_atomic_values.
            if let Ok(s) = serde_json::to_string(&canonical) {
                out.insert(s);
            }
        }
    }
    out
}

// ============================================================
// Sections D-G — custom SPDX 3 extractors
// ============================================================

pub(super) fn d1_spdx3(doc: &Value) -> BTreeSet<String> {
    extract_mikebom_annotation_values(doc, "evidence.identity", false)
}
pub(super) fn d2_spdx3(doc: &Value) -> BTreeSet<String> {
    extract_mikebom_annotation_values(doc, "evidence.occurrences", false)
}

pub(super) fn e1_spdx3(doc: &Value) -> BTreeSet<String> {
    extract_mikebom_annotation_values(doc, "compositions", true)
}

// F1 VEX: SPDX 3 emits an externalRef on SpdxDocument with type
// `vulnerabilityExploitabilityAssessment`.
pub(super) fn f1_spdx3(doc: &Value) -> BTreeSet<String> {
    let Some(graph) = doc.get("@graph").and_then(|v| v.as_array()) else {
        return BTreeSet::new();
    };
    let has_ref = graph
        .iter()
        .filter(|el| el.get("type").and_then(|v| v.as_str()) == Some("SpdxDocument"))
        .any(|el| {
            el.get("externalRef")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter().any(|r| {
                        r.get("externalRefType").and_then(|v| v.as_str())
                            == Some("vulnerabilityExploitabilityAssessment")
                    })
                })
                .unwrap_or(false)
        });
    if has_ref {
        BTreeSet::from([super::VEX_PRESENT.to_string()])
    } else {
        BTreeSet::new()
    }
}

/// Spec 1989 (G5, research R7): the operator's creators, the `Person` and
/// `Organization` agents `CreationInfo.createdBy` names, `Type:name
/// <email>` from their `email` identifier. waybill's own `waybill
/// contributors` is not one.
pub(super) fn g5_spdx3(doc: &Value) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let Some(graph) = doc.get("@graph").and_then(Value::as_array) else { return out };
    let created_by: BTreeSet<&str> = graph
        .iter()
        .filter(|e| e.get("type").and_then(Value::as_str) == Some("CreationInfo"))
        .flat_map(|e| e.get("createdBy").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str))
        .collect();
    for e in graph {
        let (Some(id), Some(kind), Some(name)) = (
            e.get("spdxId").and_then(Value::as_str),
            e.get("type").and_then(Value::as_str),
            e.get("name").and_then(Value::as_str),
        ) else {
            continue;
        };
        if !created_by.contains(id) || !matches!(kind, "Person" | "Organization") || name == "waybill contributors" {
            continue;
        }
        let email = e
            .get("externalIdentifier")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .find(|x| x.get("externalIdentifierType").and_then(Value::as_str) == Some("email"))
            .and_then(|x| x.get("identifier")?.as_str());
        out.insert(match email {
            Some(m) => format!("{kind}:{name} <{m}>"),
            None => format!("{kind}:{name}"),
        });
    }
    out
}

pub(super) fn g1_spdx3(doc: &Value) -> BTreeSet<String> {
    let Some(graph) = doc.get("@graph").and_then(|v| v.as_array()) else {
        return BTreeSet::new();
    };
    graph
        .iter()
        .filter(|el| el.get("type").and_then(|v| v.as_str()) == Some("Tool"))
        .filter_map(|el| el.get("name").and_then(|v| v.as_str()))
        .map(|s| s.split('-').next().unwrap_or("").to_string())
        .collect()
}

// Spec 1994 (#1978): C347, the opkg reader's scan ambiguity.
spdx3_anno!(c347_spdx3, "waybill:scan-ambiguity", document);
// Spec 2004 (#2077).
spdx3_anno!(c348_spdx3, "waybill:inputs-without-reader", document);
// Spec 2006 (#2157).
spdx3_anno!(c349_spdx3, "waybill:marker-excluded-deps", component);
spdx3_anno!(c350_spdx3, "waybill:version-derivation", component);
