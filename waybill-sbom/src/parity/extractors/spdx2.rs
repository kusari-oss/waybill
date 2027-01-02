//! SPDX 2.3-side parity extractors (milestone 022 commit 3).
//!
//! Mirrors `extractors/cdx.rs` but for SPDX 2.3 output shape. Owns
//! every `spdx23_*` and `c*_spdx23` / `d*_spdx23` / `e*_spdx23` /
//! `f*_spdx23` / `g*_spdx23` extractor function referenced by
//! `EXTRACTORS` in `super::mod`. Visibility: pub(super) for table
//! consumers; private for internal helpers.

use std::collections::BTreeSet;

use serde_json::Value;

use super::common::{
    extract_mikebom_annotation_values, normalize_alg, spdx_relationship_edges, spdx_relationship_edges_commented,
    walk_spdx23_packages,
};

/// Single-format SPDX 2.3 C-section stub generator. Component-scope:
/// `spdx23_anno!(c1_spdx23, "waybill:source-type", component);`
/// Document-scope:
/// `spdx23_anno!(c21_spdx23, "waybill:generation-context", document);`
macro_rules! spdx23_anno {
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

pub(super) fn spdx23_purl(doc: &Value) -> BTreeSet<String> {
    walk_spdx23_packages(doc)
        .iter()
        .flat_map(|p| {
            p.get("externalRefs")
                .and_then(|v| v.as_array())
                .map(|arr| arr.as_slice())
                .unwrap_or(&[])
                .iter()
                .filter(|r| r.get("referenceType").and_then(|v| v.as_str()) == Some("purl"))
                // #1248 added a SECOND `purl` externalRef carrying the
                // source package an OS binary package was built from.
                // Row A1 compares this against CDX `component.purl`,
                // which is single-valued, so without this filter every
                // OS package would contribute two entries here against
                // one there and A1 would fail on any image scan. SPDX 3
                // is unaffected: `spdx3_purl` reads the single-valued
                // `software_packageUrl` field, not the identifier array.
                // Keyed on the comment waybill emits rather than on
                // `arch=source`, because the comment is ours and cannot
                // appear by coincidence; a consumer telling the two
                // apart should use `arch=source`, which is what
                // purl-spec defines it for. C198 reads this entry.
                .filter(|r| {
                    r.get("comment").and_then(|v| v.as_str())
                        != Some(
                            waybill_catalog::os_source_package::SOURCE_PACKAGE_COMMENT,
                        )
                })
                .filter_map(|r| {
                    r.get("referenceLocator")
                        .and_then(|v| v.as_str())
                        .map(String::from)
                })
        })
        .collect()
}

pub(super) fn spdx23_name(doc: &Value) -> BTreeSet<String> {
    walk_spdx23_packages(doc)
        .iter()
        .filter_map(|p| p.get("name").and_then(|v| v.as_str()).map(String::from))
        .collect()
}

pub(super) fn spdx23_version(doc: &Value) -> BTreeSet<String> {
    walk_spdx23_packages(doc)
        .iter()
        .filter_map(|p| {
            p.get("versionInfo")
                .and_then(|v| v.as_str())
                .map(String::from)
        })
        // Milestone 133 US1.C: drop empty-string versions for parity
        // with SPDX 3 (which omits `software_packageVersion` when
        // empty). See parity/extractors/cdx.rs::cdx_version comment.
        //
        // Milestone 191 (#558): also drop SPDX 2.3's spec-legal
        // "NOASSERTION" / "NONE" sentinels — CDX omits the version
        // field entirely for the same absent-version case, and SPDX 3
        // omits `software_packageVersion`. Treating the SPDX 2.3
        // sentinels as "absent" for parity purposes keeps A3 in sync
        // across all three formats.
        .filter(|s| !s.is_empty() && s != "NOASSERTION" && s != "NONE")
        .collect()
}

pub(super) fn spdx23_hashes(doc: &Value) -> BTreeSet<String> {
    walk_spdx23_packages(doc)
        .iter()
        .flat_map(|p| {
            p.get("checksums")
                .and_then(|v| v.as_array())
                .map(|arr| arr.as_slice())
                .unwrap_or(&[])
                .iter()
                .filter_map(|c| {
                    let alg = c.get("algorithm").and_then(|v| v.as_str())?;
                    let val = c.get("checksumValue").and_then(|v| v.as_str())?;
                    Some(format!("{}:{}", normalize_alg(alg), val))
                })
        })
        .collect()
}

fn spdx23_external_ref_by_type(doc: &Value, ref_type: &str) -> BTreeSet<String> {
    walk_spdx23_packages(doc)
        .iter()
        .flat_map(|p| {
            p.get("externalRefs")
                .and_then(|v| v.as_array())
                .map(|arr| arr.as_slice())
                .unwrap_or(&[])
                .iter()
                .filter(|r| r.get("referenceType").and_then(|v| v.as_str()) == Some(ref_type))
                .filter_map(|r| {
                    r.get("referenceLocator")
                        .and_then(|v| v.as_str())
                        .map(String::from)
                })
        })
        .collect()
}

pub(super) fn spdx23_homepage(doc: &Value) -> BTreeSet<String> {
    let mut out = spdx23_external_ref_by_type(doc, "website");
    out.extend(spdx23_external_ref_by_type(doc, "homepage"));
    out
}
pub(super) fn spdx23_vcs(doc: &Value) -> BTreeSet<String> {
    spdx23_external_ref_by_type(doc, "vcs")
}
pub(super) fn spdx23_issue_tracker(doc: &Value) -> BTreeSet<String> {
    spdx23_external_ref_by_type(doc, "issue-tracker")
}
pub(super) fn spdx23_documentation(doc: &Value) -> BTreeSet<String> {
    spdx23_external_ref_by_type(doc, "documentation")
}
pub(super) fn spdx23_attestation(doc: &Value) -> BTreeSet<String> {
    spdx23_external_ref_by_type(doc, "attestation")
}
pub(super) fn spdx23_distribution(doc: &Value) -> BTreeSet<String> {
    let mut out = spdx23_external_ref_by_type(doc, "distribution");
    // Some downloads land in `downloadLocation` not externalRefs.
    out.extend(walk_spdx23_packages(doc).iter().filter_map(|p| {
        let dl = p.get("downloadLocation").and_then(|v| v.as_str())?;
        if dl == "NOASSERTION" || dl == "NONE" {
            None
        } else {
            Some(dl.to_string())
        }
    }));
    out
}

/// Milestone 104 — per-component role from SPDX 2.3
/// `Package.primaryPackagePurpose`. Returns `<purl>=<role>` strings
/// using the lowercase role form so the comparison with CDX (which
/// uses lowercase `application`/`library`/`file` literals) succeeds
/// byte-equally.
///
/// Scoped to binary-reader-emitted Packages only — detected via the
/// `waybill:binary-class` annotation (set by the binary reader on
/// every emitted Package, never by other readers). Mirrors the
/// scoping in `cdx_binary_role`; see that function for rationale.
pub(super) fn spdx23_binary_role(doc: &Value) -> BTreeSet<String> {
    walk_spdx23_packages(doc)
        .iter()
        .filter_map(|p| {
            let purl = p
                .get("externalRefs")
                .and_then(|v| v.as_array())?
                .iter()
                .find_map(|r| {
                    if r.get("referenceType").and_then(|v| v.as_str()) == Some("purl") {
                        r.get("referenceLocator").and_then(|v| v.as_str())
                    } else {
                        None
                    }
                })?;
            // Restrict to binary-reader Packages — those carry a
            // `waybill:binary-class` annotation in their
            // `annotations[].comment` envelope.
            let from_binary_reader = p
                .get("annotations")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter().any(|a| {
                        a.get("comment")
                            .and_then(|v| v.as_str())
                            .map(|s| s.contains("\"field\":\"waybill:binary-class\""))
                            .unwrap_or(false)
                    })
                })
                .unwrap_or(false);
            if !from_binary_reader {
                return None;
            }
            let purpose = p.get("primaryPackagePurpose").and_then(|v| v.as_str())?;
            match purpose {
                "APPLICATION" => Some(format!("{purl}=application")),
                "LIBRARY" => Some(format!("{purl}=library")),
                "FILE" => Some(format!("{purl}=file")),
                // Spec 1683: an archive.
                "ARCHIVE" => Some(format!("{purl}=archive")),
                _ => None,
            }
        })
        .collect()
}

pub(super) fn spdx23_cpe(doc: &Value) -> BTreeSet<String> {
    walk_spdx23_packages(doc)
        .iter()
        .flat_map(|p| {
            p.get("externalRefs")
                .and_then(|v| v.as_array())
                .map(|arr| arr.as_slice())
                .unwrap_or(&[])
                .iter()
                .filter(|r| {
                    matches!(
                        r.get("referenceType").and_then(|v| v.as_str()),
                        Some("cpe23Type") | Some("cpe22Type")
                    )
                })
                .filter_map(|r| {
                    r.get("referenceLocator")
                        .and_then(|v| v.as_str())
                        .map(String::from)
                })
        })
        .collect()
}

// Licenses (A7 declared, A8 concluded). For LicenseRef-<hash>,
// return the underlying extractedText so cross-format comparison
// sees the same raw expression in CDX (which also surfaces it as a
// free-text expression). Lookup is global via the document's
// hasExtractedLicensingInfos[].
fn spdx23_licenses_field(doc: &Value, field: &str) -> BTreeSet<String> {
    walk_spdx23_packages(doc)
        .iter()
        .filter_map(|p| {
            let v = p.get(field).and_then(|v| v.as_str())?;
            if v == "NOASSERTION" || v == "NONE" {
                return None;
            }
            if v.starts_with("LicenseRef-") {
                if let Some(extracted) = doc
                    .get("hasExtractedLicensingInfos")
                    .and_then(|x| x.as_array())
                    .and_then(|arr| {
                        arr.iter().find(|e| {
                            e.get("licenseId").and_then(|x| x.as_str()) == Some(v)
                        })
                    })
                    .and_then(|e| e.get("extractedText"))
                    .and_then(|x| x.as_str())
                {
                    return Some(extracted.to_string());
                }
            }
            Some(v.to_string())
        })
        .collect()
}
pub(super) fn spdx23_licenses_declared(doc: &Value) -> BTreeSet<String> {
    spdx23_licenses_field(doc, "licenseDeclared")
}
pub(super) fn spdx23_licenses_concluded(doc: &Value) -> BTreeSet<String> {
    spdx23_licenses_field(doc, "licenseConcluded")
}

/// A5 (spec 1988): each package's `originator` person, its email removed.
pub(super) fn spdx23_first_author(doc: &Value) -> BTreeSet<String> {
    walk_spdx23_packages(doc)
        .iter()
        .filter_map(|p| {
            let person = p.get("originator")?.as_str()?.strip_prefix("Person: ")?;
            // Spec 1989 (research R7): `Person: name (email)` gives
            // `name <email>`, as the other formats' extractors do.
            Some(match person.strip_suffix(')').and_then(|s| s.rsplit_once(" (")) {
                Some((name, email)) => format!("{name} <{email}>"),
                None => person.to_string(),
            })
        })
        .collect()
}

pub(super) fn spdx23_supplier(doc: &Value) -> BTreeSet<String> {
    walk_spdx23_packages(doc)
        .iter()
        .filter_map(|p| {
            let v = p.get("supplier").and_then(|v| v.as_str())?;
            if v == "NOASSERTION" {
                return None;
            }
            v.strip_prefix("Organization: ")
                .or_else(|| v.strip_prefix("Person: "))
                .map(String::from)
        })
        .collect()
}

// ============================================================
// Section B — Graph structure (B1-B4)
// ============================================================

pub(super) fn spdx23_runtime_deps(doc: &Value) -> BTreeSet<String> {
    spdx_relationship_edges(doc, "DEPENDS_ON", "")
}
pub(super) fn spdx23_dev_deps(doc: &Value) -> BTreeSet<String> {
    // Per milestone-011 B2 + milestone-012 mapping, SPDX 2.3 emits
    // DEV_DEPENDENCY_OF (target-source swap). Reverse the pair to
    // align with CDX direction.
    //
    // Milestone 085: also include TEST_DEPENDENCY_OF and
    // BUILD_DEPENDENCY_OF — milestone-052/part-2 added them as
    // typed variants alongside DEV. For B2 (any non-runtime
    // dep edge), all three count. Pre-085 this extractor under-
    // counted maven test deps because junit→demo-app emits as
    // TEST_DEPENDENCY_OF, not DEV_DEPENDENCY_OF.
    let mut out = BTreeSet::new();
    // Spec 2002 (#1854): an optional dependency is not runtime either;
    // CycloneDX counts it here by its target's `scope: excluded`.
    for rel_type in &["DEV_DEPENDENCY_OF", "BUILD_DEPENDENCY_OF", "TEST_DEPENDENCY_OF", "OPTIONAL_DEPENDENCY_OF"] {
        let raw = spdx_relationship_edges(doc, rel_type, "");
        for s in raw {
            let parts: Vec<&str> = s.splitn(2, "->").collect();
            if parts.len() == 2 {
                out.insert(format!("{}->{}", parts[1], parts[0]));
            }
        }
    }
    out
}

/// B5 `provides` (spec 1960): `OTHER` with comment `provides`.
pub(super) fn spdx23_provides(doc: &Value) -> BTreeSet<String> {
    spdx_relationship_edges_commented(doc, "OTHER", "", Some("provides"))
}

pub(super) fn spdx23_containment(doc: &Value) -> BTreeSet<String> {
    spdx_relationship_edges(doc, "CONTAINS", "")
}

pub(super) fn spdx23_root(doc: &Value) -> BTreeSet<String> {
    let Some(describes) = doc.get("documentDescribes").and_then(|v| v.as_array()) else {
        return BTreeSet::new();
    };
    let mut purl_by_spdxid: std::collections::BTreeMap<String, String> =
        std::collections::BTreeMap::new();
    for p in doc
        .get("packages")
        .and_then(|v| v.as_array())
        .into_iter()
        .flatten()
    {
        let id = match p.get("SPDXID").and_then(|v| v.as_str()) {
            Some(s) => s,
            None => continue,
        };
        let purl = p
            .get("externalRefs")
            .and_then(|v| v.as_array())
            .and_then(|arr| {
                arr.iter().find_map(|r| {
                    if r.get("referenceType").and_then(|v| v.as_str()) == Some("purl") {
                        r.get("referenceLocator")
                            .and_then(|v| v.as_str())
                            .map(String::from)
                    } else {
                        None
                    }
                })
            });
        if let Some(purl) = purl {
            purl_by_spdxid.insert(id.to_string(), purl);
        }
    }
    describes
        .iter()
        .filter_map(|v| v.as_str())
        .filter_map(|id| purl_by_spdxid.get(id).cloned())
        .collect()
}

// ============================================================
// Section C — annotation stubs (C1-C23 SPDX 2.3 side)
// ============================================================

spdx23_anno!(c1_spdx23, "waybill:source-type", component);
spdx23_anno!(c2_spdx23, "waybill:source-connection-ids", component);
spdx23_anno!(c3_spdx23, "waybill:deps-dev-match", component);
spdx23_anno!(c4_spdx23, "waybill:evidence-kind", component);
spdx23_anno!(c5_spdx23, "waybill:sbom-tier", component);
spdx23_anno!(c7_spdx23, "waybill:co-owned-by", component);
spdx23_anno!(c8_spdx23, "waybill:shade-relocation", component);
spdx23_anno!(c9_spdx23, "waybill:npm-role", component);
spdx23_anno!(c10_spdx23, "waybill:binary-class", component);
spdx23_anno!(c11_spdx23, "waybill:binary-stripped", component);
spdx23_anno!(c12_spdx23, "waybill:linkage-kind", component);
spdx23_anno!(c13_spdx23, "waybill:buildinfo-status", component);
spdx23_anno!(c14_spdx23, "waybill:detected-go", component);
spdx23_anno!(c15_spdx23, "waybill:binary-packed", component);
spdx23_anno!(c16_spdx23, "waybill:confidence", component);
spdx23_anno!(c17_spdx23, "waybill:raw-version", component);
spdx23_anno!(c18_spdx23, "waybill:source-files", component);
spdx23_anno!(c19_spdx23, "waybill:cpe-candidates", component);
spdx23_anno!(c20_spdx23, "waybill:requirement-ranges", component);
spdx23_anno!(c21_spdx23, "waybill:generation-context", document);
spdx23_anno!(c22_spdx23, "waybill:os-release-missing-fields", document);
// C23 actually expands into 4 sub-fields; canary is ring-buffer-overflows.
/// #993 (C23): all four subkeys — see `cdx::TRACE_INTEGRITY_SUBKEYS`.
pub(super) fn c23_spdx23(doc: &Value) -> BTreeSet<String> {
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
spdx23_anno!(c24_spdx23, "waybill:elf-build-id", component);
spdx23_anno!(c25_spdx23, "waybill:elf-runpath", component);
spdx23_anno!(c26_spdx23, "waybill:elf-debuglink", component);

// C27-C29 (milestone 025 — Go VCS metadata).
spdx23_anno!(c27_spdx23, "waybill:go-vcs-revision", component);
spdx23_anno!(c28_spdx23, "waybill:go-vcs-time", component);
spdx23_anno!(c29_spdx23, "waybill:go-vcs-modified", component);

// C30-C32 (milestone 024 — Mach-O binary identity).
spdx23_anno!(c30_spdx23, "waybill:macho-uuid", component);
spdx23_anno!(c31_spdx23, "waybill:macho-rpath", component);
spdx23_anno!(c32_spdx23, "waybill:macho-min-os", component);

// C33-C35 (milestone 028 — PE binary identity).
spdx23_anno!(c33_spdx23, "waybill:pe-pdb-id", component);
spdx23_anno!(c34_spdx23, "waybill:pe-machine", component);
spdx23_anno!(c35_spdx23, "waybill:pe-subsystem", component);

// C36 (milestone 029 — cargo-auditable cross-link).
spdx23_anno!(c36_spdx23, "waybill:detected-cargo-auditable", component);

// C37-C39 (milestone 030 — Mach-O codesign metadata).
spdx23_anno!(c37_spdx23, "waybill:macho-codesign-identifier", component);
spdx23_anno!(c38_spdx23, "waybill:macho-codesign-flags",      component);
spdx23_anno!(c39_spdx23, "waybill:macho-codesign-team-id",    component);

// C40 (milestone 048 — component-role classifier).
spdx23_anno!(c40_spdx23, "waybill:component-role",            component);

// C41 (milestone 050 — not-linked classifier).
spdx23_anno!(c41_spdx23, "waybill:not-linked",                component);

// C44 removed in milestone 170 — see cdx.rs for context.

// C45 — per-component orphan-reason (milestone 061).
spdx23_anno!(c45_spdx23, "waybill:orphan-reason",             component);

// C46 — per-component cross-tier source-document binding (milestone 072
// PR-A T008). Carrier shape per
// `contracts/source-document-binding-annotation.md` C-3 SPDX 2.3.
spdx23_anno!(c46_spdx23, "waybill:source-document-binding",  component);

// C47 — document-level user-defined identifiers (milestone 073).
// SPDX 2.3 carrier: document-level `annotations[]` entry wrapped in the
// `MikebomAnnotationCommentV1` envelope. Built-in identifiers ride the
// dual-carrier standards-native path (main-module `Package.externalRefs[
// PERSISTENT-ID]` + `creationInfo.creators` redundant text). The C47
// row therefore carries ONLY user-defined-namespace identifiers on the
// SPDX 2.3 side.
spdx23_anno!(c47_spdx23, "waybill:identifiers",              document);

// C48 — per-component go-resolver-step provenance (milestone 091).
spdx23_anno!(c48_spdx23, "waybill:resolver-step",            component);

// C49-C52 — milestone-098 build-tier provenance signals
// (compiler/linker stamps). Emitted as `Package.annotations[].comment`
// entries with the `waybill:<key>=<value>` prefix convention.
spdx23_anno!(c49_spdx23, "waybill:elf-compiler-stamps",      component);
spdx23_anno!(c50_spdx23, "waybill:macho-build-version",      component);
spdx23_anno!(c51_spdx23, "waybill:macho-build-tools",        component);
spdx23_anno!(c52_spdx23, "waybill:pe-linker-version",        component);

// Milestone 103 — Bazel WORKSPACE / CMake source-tree readers.
// Both emit as `Package.annotations[].comment` entries.
spdx23_anno!(c53_spdx23, "waybill:download-url",             component);
spdx23_anno!(c54_spdx23, "waybill:bazel-archive-name",       component);
// C55 — closed-enum source-mechanism. See cdx.rs for the docs.
spdx23_anno!(c55_spdx23, "waybill:source-mechanism",         component);
// C56 — `waybill:also-detected-via` (spec 1639, #1558). The other
// readers' source mechanisms on a merged component: a sorted JSON array,
// carried as a component property (CDX) and an annotation (SPDX), the same
// shape C233 uses. Milestone 105's `methods[]` carrier was outside the
// CycloneDX 1.6 schema (#1442) and is gone (spec 1639 research R1, R8).
spdx23_anno!(c56_spdx23, "waybill:also-detected-via",   component);

// C57 — `waybill:build-reference` (FR-008a). Closed enum
// `declared-and-used` / `declared-only` — simple property.
spdx23_anno!(c57_spdx23, "waybill:build-reference",          component);

// C58 — `waybill:fingerprint-corpus-sha` (milestone 108 FR-005).
// 12-hex SHA prefix OR literal `bundled` sentinel — simple property.
spdx23_anno!(c58_spdx23, "waybill:fingerprint-corpus-sha",   component);

// C59 — `waybill:fingerprint-confidence` (milestone 110 FR-017).
// Numeric "X.XX" fused-confidence string — simple property.
// Co-gated with C58; preserves SC-003 byte-identity for non-opt-in.
spdx23_anno!(c59_spdx23, "waybill:fingerprint-confidence",   component);

// C60 — `waybill:build-inclusion` (milestone 112). Open-enum
// `unknown` / `not-needed` — parity bridge (SPDX 2.3 has no native
// excluded-scope field). Simple property.
spdx23_anno!(c60_spdx23, "waybill:build-inclusion",          component);

// C61 — `waybill:build-inclusion-derivation` (milestone 112).
// Provenance discriminator for C60 `not-needed`. Simple property.
spdx23_anno!(c61_spdx23, "waybill:build-inclusion-derivation", component);

// C62 — `waybill:lifecycle-scope-derivation` (test-closure fix +
// milestone 112). `test-only-closure` / `go-mod-why`. Simple property.
spdx23_anno!(c62_spdx23, "waybill:lifecycle-scope-derivation", component);

// C63 — `waybill:exclude-path` (milestone 113 FR-014 / SC-007).
// Envelope-level transparency annotation. Document-scope, mirrors
// CDX `metadata.properties[].waybill:exclude-path`.
spdx23_anno!(c63_spdx23, "waybill:exclude-path",             document);

// C64 — `waybill:produces-binaries` (milestone 116). Per-Package
// annotation listing produced binary names. Component-scope, mirrors
// CDX `properties[].waybill:produces-binaries`.
spdx23_anno!(c64_spdx23, "waybill:produces-binaries",        component);

// C65 — `waybill:source-tier = "declared"` (milestone 119).
// Per-Package envelope; value-set extension on the existing key.
spdx23_anno!(c65_spdx23, "waybill:source-tier",              component);

// C66 — `waybill:supplement-cdx` (milestone 119). Document-scope
// provenance for `--supplement-cdx`; envelope shape mirrors C63.
spdx23_anno!(c66_spdx23, "waybill:supplement-cdx",           document);

// Milestone 127: C69 — envelope-level mirror of CDX C69. Same emission
// gating as the CDX side.
spdx23_anno!(c69_spdx23, "waybill:root-selection-heuristic", document);

// Milestone 128: C70..C86 — Yocto annotation family.
spdx23_anno!(c70_spdx23, "waybill:srcrev",                    component);
spdx23_anno!(c71_spdx23, "waybill:src-uri",                   component);
spdx23_anno!(c72_spdx23, "waybill:srcrev-by-machine",         component);
spdx23_anno!(c73_spdx23, "waybill:yocto-layer",               component);
spdx23_anno!(c74_spdx23, "waybill:yocto-layer-version",       component);
spdx23_anno!(c75_spdx23, "waybill:yocto-layer-series",        component);
spdx23_anno!(c76_spdx23, "waybill:bbappend-applied",          component);
spdx23_anno!(c77_spdx23, "waybill:depends-unresolved",        component);
spdx23_anno!(c78_spdx23, "waybill:rdepends-unresolved",       component);
spdx23_anno!(c79_spdx23, "waybill:yocto-unexpanded-vars",     component);
spdx23_anno!(c80_spdx23, "waybill:yocto-license-closed",      component);
spdx23_anno!(c81_spdx23, "waybill:yocto-description",         component);
spdx23_anno!(c82_spdx23, "waybill:src-uri-local-only",        component);
spdx23_anno!(c83_spdx23, "waybill:yocto-class-extend",        component);
spdx23_anno!(c84_spdx23, "waybill:yocto-overrides-merged",    component);
spdx23_anno!(c85_spdx23, "waybill:yocto-recipe-name",         component);
spdx23_anno!(c86_spdx23, "waybill:yocto-recipe-version",      component);
spdx23_anno!(c87_spdx23, "waybill:assembly-version-informational-stripped", component);
spdx23_anno!(c88_spdx23, "waybill:layer-digest", component);
spdx23_anno!(c91_spdx23, "waybill:component-tier", component);
spdx23_anno!(c92_spdx23, "waybill:file-paths", component);
spdx23_anno!(c93_spdx23, "waybill:file-inventory-skipped-oversize", document);
spdx23_anno!(c94_spdx23, "waybill:file-inventory-skipped-special-files", document);
spdx23_anno!(c168_spdx23, "waybill:file-inventory-skipped-build-dirs", document);
spdx23_anno!(c95_spdx23, "waybill:file-inventory-unreadable", document);
spdx23_anno!(c96_spdx23, "waybill:file-paths-truncated", component);
spdx23_anno!(c97_spdx23, "waybill:file-inventory-mode", document);
spdx23_anno!(c98_spdx23, "waybill:license-concluded-source", component);
// Milestone 134 (closes #125): divergent-PURL detection — see cdx.rs
// for the C99/C100 design notes.
spdx23_anno!(c99_spdx23, "waybill:duplicate-purl-divergent", component);
spdx23_anno!(c100_spdx23, "waybill:purl-collisions-detected", document);
// Milestone 147: npm peerDependencies emit DEPENDS_ON edges; the
// peer-edge-targets annotation lists their PURLs so consumers can
// filter install-vs-functional. Per-Package envelope annotation.
spdx23_anno!(c101_spdx23, "waybill:peer-edge-targets", component);
// Milestone 149 (closes #151): preserves manifest-derived main-module
// as a library entry when --root-name override fires + the new
// --preserve-manifest-main-module flag is set. Per-Package envelope
// annotation.
spdx23_anno!(c102_spdx23, "waybill:demoted-from-main-module", component);

// C103 — `waybill:cmake-find-package-name` (milestone 155). Per-Package
// envelope. Preserves original casing of a find_package() name after
// PURL-lowercase normalization.
spdx23_anno!(c103_spdx23, "waybill:cmake-find-package-name", component);

// Milestone 158 (closes #492): C104/C105 — document-scope graph-
// completeness signal + reason. See contracts/annotation-schema.md.
spdx23_anno!(c104_spdx23, "waybill:graph-completeness",        document);
spdx23_anno!(c105_spdx23, "waybill:graph-completeness-reason", document);

// Milestone 159 (closes #493): C106/C107 — per-component alias-provenance
// annotations.
spdx23_anno!(c106_spdx23, "waybill:pnpm-alias",                component);
spdx23_anno!(c107_spdx23, "waybill:yarn-alias",                component);

// Milestone 160 (closes #494): C108/C109 per-component + C110/C111
// document-scope Go-transitive coverage annotations.
spdx23_anno!(c108_spdx23, "waybill:go-transitive-source",             component);
spdx23_anno!(c109_spdx23, "waybill:go-transitive-unresolved-reason",  component);
spdx23_anno!(c110_spdx23, "waybill:go-transitive-coverage",           document);
spdx23_anno!(c111_spdx23, "waybill:go-transitive-coverage-reason",    document);

// Milestone 161 (closes #495): C112 document-scope Go-workspace-mode
// detection annotation.
spdx23_anno!(c112_spdx23, "waybill:go-workspace-mode",                document);

// Milestone 204 (closes #554): C123 document-scope helm image-
// extraction-completeness annotation.
spdx23_anno!(c123_spdx23, "waybill:image-extraction-completeness",    document);

// Milestone 206 (closes #440): C124 doc-scope image-source annotation.
spdx23_anno!(c124_spdx23, "waybill:image-source",                     document);

// Milestone 210: per-component compiler-pipeline attribution — C130
// carries the merged `read_set` payload for traced components;
// C131 carries the closed-enum source label (`traced` | `unknown`).
// See contracts/annotations.md A-1 / A-2.
spdx23_anno!(c130_spdx23, "waybill:source-read-set",                  component);
spdx23_anno!(c131_spdx23, "waybill:read-set-source",                  component);

// Milestone 210: document-scope compiler-pipeline transparency
// (C132 completeness + C133 secrets-filtered count) + per-component
// C134 attach-late marker. See contracts/annotations.md A-3 / A-4 / A-5.
spdx23_anno!(c132_spdx23, "waybill:compiler-pipeline-completeness",   document);
spdx23_anno!(c133_spdx23, "waybill:secrets-read-filtered",            document);
spdx23_anno!(c134_spdx23, "waybill:trace-attach-late",                component);
spdx23_anno!(c135_spdx23, "waybill:package-shape",                    component);
spdx23_anno!(c136_spdx23, "waybill:go-toolchain-detected",            document);
// Milestone 218 (waybill#633): cross-ecosystem edge annotations.
spdx23_anno!(c137_spdx23, "waybill:cross-ecosystem-inference",             component);
spdx23_anno!(c138_spdx23, "waybill:cross-ecosystem-inference-ambiguous",   component);
spdx23_anno!(c139_spdx23, "waybill:cross-ecosystem-inference-unresolved",  document);
// Milestone 220: C140 doc-scope project-discovery-mode annotation.
spdx23_anno!(c140_spdx23, "waybill:project-discovery-mode",                document);
// Milestone 221 US3 (FR-010 + FR-012): C141 doc-scope CISA 2026 lifecycle alias.
spdx23_anno!(c141_spdx23, "waybill:cisa-2026-lifecycle",                   document);
// Milestone 221 US4 (FR-013): C142 doc-scope SBOM document version.
spdx23_anno!(c142_spdx23, "waybill:sbom-version",                          document);
// Milestone 223 US1: per-component pants-resolve name.
spdx23_anno!(c143_spdx23, "waybill:pants-resolve",                         component);
// Milestone 223 US1 (Q2 A): per-component source-URL for non-PyPI Pex entries.
spdx23_anno!(c144_spdx23, "waybill:source-url",                            component);
// Milestone 225 US1: per-component pants target address (BUILD-file-tier).
spdx23_anno!(c145_spdx23, "waybill:pants-target",                          component);
// Milestone 235 US4: C146 doc-scope Gradle resolution tier.
spdx23_anno!(c146_spdx23, "waybill:gradle-resolution-tier",                document);
// Milestone 235 US4: C147 doc-scope Gradle fallback-reason.
spdx23_anno!(c147_spdx23, "waybill:gradle-fallback-reason",                document);
// Milestone 235 US4 follow-on: C148 per-component Gradle subproject-tier.
spdx23_anno!(c148_spdx23, "waybill:gradle-subproject-tier",                component);
// Milestone 235 US4 follow-on: C149 per-component cache-freshness.
spdx23_anno!(c149_spdx23, "waybill:cache-freshness",                       component);
// Milestone 235 US4 follow-on: C150 per-component Gradle platform-import.
spdx23_anno!(c150_spdx23, "waybill:gradle-platform-import",                component);
// Milestone 236: C151 per-component unresolved-reason (all design-tier readers).
spdx23_anno!(c151_spdx23, "waybill:unresolved-reason",                     component);
// Milestone 663: C152 per-component resolver-tier annotation.
spdx23_anno!(c152_spdx23, "waybill:resolver-tier",                         component);
// Milestone 665: C153 document-scope binary-scan-suppressed annotation.
spdx23_anno!(c153_spdx23, "waybill:binary-scan-suppressed",                document);
// Milestone 670 T012 PR-3: C154 per-component PEP 508 direct-URL source metadata.
spdx23_anno!(c154_spdx23, "waybill:direct-url-source",                     component);
// Milestone 670 T013 PR-3: C155 per-component requirements-file scope classification.
spdx23_anno!(c155_spdx23, "waybill:python-req-file-scope",                 component);
// Milestone 671 T010/T011: C156 doc-scope file-inventory-source-shapes-active annotation.
spdx23_anno!(c156_spdx23, "waybill:file-inventory-source-shapes-active",   document);
// Milestone 674: C157 per-component python-lockfile-format annotation.
spdx23_anno!(c157_spdx23, "waybill:python-lockfile-format",                component);
spdx23_anno!(c158_spdx23, "waybill:enrichment-degraded",                  document);
spdx23_anno!(c159_spdx23, "waybill:unresolved-declared-dep-count",         document);
spdx23_anno!(c160_spdx23, "waybill:component-kind",                        component);
spdx23_anno!(c164_spdx23, "waybill:pants-resolve-namespace",                        component);

spdx23_anno!(c165_spdx23, "waybill:nix-nar-hash",     component);
spdx23_anno!(c166_spdx23, "waybill:nix-original-ref", component);spdx23_anno!(c161_spdx23, "waybill:resolve-ownership",                     document);
spdx23_anno!(c167_spdx23, "waybill:nix-original-pin-state", component);
spdx23_anno!(c169_spdx23, "waybill:nixpkgs-resolved-via", component);
spdx23_anno!(c170_spdx23, "waybill:haskell-version-unresolved-reason", component);
spdx23_anno!(c171_spdx23, "waybill:nixpkgs-candidate-compilers", component);
spdx23_anno!(c172_spdx23, "waybill:nixpkgs-version-disagreement", component);
spdx23_anno!(c173_spdx23, "waybill:nixpkgs-haskell-degraded", document);
spdx23_anno!(c174_spdx23, "waybill:nixpkgs-haskell-resolution", document);
spdx23_anno!(c175_spdx23, "waybill:nixpkgs-component-origin", component);
spdx23_anno!(c176_spdx23, "waybill:nixpkgs-haskell-closure", document);
spdx23_anno!(c178_spdx23, "waybill:nix-eval-tier", document);
spdx23_anno!(c179_spdx23, "waybill:nix-eval-system", document);
spdx23_anno!(c180_spdx23, "waybill:nix-eval-degraded", document);
spdx23_anno!(c177_spdx23, "waybill:nix-eval-superseded-version", component);
spdx23_anno!(c181_spdx23, "waybill:nix-eval-origin", component);
spdx23_anno!(c182_spdx23, "waybill:closure-role", component);
// C206 (m1282) — which of four kinds a `pname`-less closure member is.
spdx23_anno!(c206_spdx23, "waybill:closure-member-role", component);
spdx23_anno!(c207_spdx23, "waybill:closure-ecosystem-identity", component);
spdx23_anno!(
    c208_spdx23,
    "waybill:closure-ecosystem-identity-outcome",
    document
);
spdx23_anno!(c209_spdx23, "waybill:cpe-coverage", document);
spdx23_anno!(c210_spdx23, "waybill:closure-graph-admission", document);
spdx23_anno!(c211_spdx23, "waybill:closure-admission", component);
spdx23_anno!(c212_spdx23, "waybill:cpe-provenance", component);
// Milestone 1378 (#1396): C213–C215 — closure binary contents.
spdx23_anno!(c213_spdx23, "waybill:nix-closure-contents", document);
spdx23_anno!(c214_spdx23, "waybill:closure-contents", component);
spdx23_anno!(c215_spdx23, "waybill:closure-binary-identity", component);
// Milestone 1423 (#1423): C216 — how the closure scope marks were decided.
spdx23_anno!(c216_spdx23, "waybill:closure-scope-method", document);
// Milestone 1283 (#1283): C217 — the Nix evaluation policy.
spdx23_anno!(c217_spdx23, "waybill:nix-evaluation-policy", document);
// Milestone 966 (#966): C218 — the compiler release a boot library's version
// came from; C219 — which GHCs the closure named and whether the table has each.
spdx23_anno!(c218_spdx23, "waybill:boot-library-compiler", component);
spdx23_anno!(c219_spdx23, "waybill:ghc-boot-libraries", document);
spdx23_anno!(c183_spdx23, "waybill:patch-evidence-grade", document);
spdx23_anno!(c184_spdx23, "waybill:nix-closure", document);
// Milestone 1278 (#1348): C204 -- what the closure reader did not consult.
spdx23_anno!(c204_spdx23, "waybill:nix-closure-read", document);
spdx23_anno!(c205_spdx23, "waybill:closure-unclassified-refs", component);
spdx23_anno!(c190_spdx23, "waybill:nix-closure-degraded", document);
spdx23_anno!(c185_spdx23, "waybill:closure-patches", component);
spdx23_anno!(c186_spdx23, "waybill:nixpkgs-declaration", component);
spdx23_anno!(c187_spdx23, "waybill:nixpkgs-accepted-insecure", document);
spdx23_anno!(c188_spdx23, "waybill:nixpkgs-security", document);
spdx23_anno!(c189_spdx23, "waybill:nixpkgs-declaration-grade", document);
spdx23_anno!(c191_spdx23, "waybill:deps-dev-outcome", component);
spdx23_anno!(c192_spdx23, "waybill:deps-dev-outcomes", document);
spdx23_anno!(c193_spdx23, "waybill:vex-claims-omitted", document);
spdx23_anno!(c220_spdx23, "waybill:vex-claims-unscoped", document);
spdx23_anno!(c221_spdx23, "waybill:requirement-unsatisfied", component);
// Spec 1530 (#1515): C222.
spdx23_anno!(c222_spdx23, "waybill:git-submodule-coverage", document);
// #1524: C223.
spdx23_anno!(c223_spdx23, "waybill:binary-scan-skipped-test-inputs", document);
// Spec 1531 (#1531): C224, C225.
spdx23_anno!(c224_spdx23, "waybill:pkg-config-private-requires", component);
spdx23_anno!(c225_spdx23, "waybill:installed-library-coverage", document);
// Spec 1533 (#1564): C226.
spdx23_anno!(c226_spdx23, "waybill:test-scope-coverage", document);
// Spec 1534 (#1532): C227.
spdx23_anno!(c227_spdx23, "waybill:embedded-path-binaries", component);
spdx23_anno!(c228_spdx23, "waybill:bundled-source-trees", document);
spdx23_anno!(c229_spdx23, "waybill:declared-downloads", document);
spdx23_anno!(c230_spdx23, "waybill:python-owned-binaries", document);
// Spec 1538 (#1516, #1519).
spdx23_anno!(c231_spdx23, "waybill:cmake-fetch-coverage", document);
spdx23_anno!(c232_spdx23, "waybill:cmake-fetch-conditions", component);
spdx23_anno!(c233_spdx23, "waybill:superseded-declarations", component);
spdx23_anno!(c234_spdx23, "waybill:cmake-fetch-wrapper", component);
spdx23_anno!(c235_spdx23, "waybill:cmake-link-conditions", component);
spdx23_anno!(c236_spdx23, "waybill:cmake-find-conditions", component);
spdx23_anno!(c237_spdx23, "waybill:cmake-find-coverage", document);
// Spec 1618 (#1616): C238–C241, in-tree CMake projects.
spdx23_anno!(c238_spdx23, "waybill:declared-version-expression", component);
spdx23_anno!(c239_spdx23, "waybill:cmake-build-reach", component);
spdx23_anno!(c240_spdx23, "waybill:vendored", component);
spdx23_anno!(c241_spdx23, "waybill:vendored-signals", component);

// C242 — `waybill:fingerprint-also-matched` (spec 1639 FR-007): the other
// libraries whose symbol fingerprints matched the same binary, a sorted array.
spdx23_anno!(c242_spdx23, "waybill:fingerprint-also-matched", component);
// Spec 1651: C243 — a relabelled component's tier before `sbom edit --retier`.
spdx23_anno!(c243_spdx23, "waybill:retiered-from", component);
// Spec 1652: C244 — what `--project-discovery` dropped.
spdx23_anno!(c244_spdx23, "waybill:project-discovery-dropped", document);
spdx23_anno!(c245_spdx23, "waybill:cmake-build-settlement", component);
spdx23_anno!(c246_spdx23, "waybill:cmake-build-tree-coverage", document);
// Spec 1653: C247 — where a boot library's dependency edges came from.
spdx23_anno!(c247_spdx23, "waybill:boot-library-dependencies", component);
// Spec 1664: C248 — a Haskell package Nix admitted as a project member.
spdx23_anno!(c248_spdx23, "waybill:membership-source", component);
spdx23_anno!(c249_spdx23, "waybill:compiler-advisory-identity", document);
// Spec 1682: C250, C251.
spdx23_anno!(c250_spdx23, "waybill:device-code", component);
spdx23_anno!(c251_spdx23, "waybill:embedded-device-code", component);
// Spec 1683 (#1530): archives not descended into, with their reasons.
spdx23_anno!(c252_spdx23, "waybill:archives-not-opened", document);
// Spec 1685 (#1527): C253.
spdx23_anno!(c253_spdx23, "waybill:record-declared-name", component);
// Spec 1687 (#1819): C254.
spdx23_anno!(c254_spdx23, "waybill:bundled-tree-directory", component);
// Spec 1705 (#1541, #1820): C257, C258, C259.
spdx23_anno!(c257_spdx23, "waybill:therock-submodule", component);
spdx23_anno!(c258_spdx23, "waybill:therock-release", component);
spdx23_anno!(c259_spdx23, "waybill:bundled-candidate", component);
spdx23_anno!(c260_spdx23, "waybill:soname-resolution", component);
spdx23_anno!(c261_spdx23, "waybill:cmake-version-included-by", component);
spdx23_anno!(c255_spdx23, "waybill:cataloger-failures", document);
spdx23_anno!(c256_spdx23, "waybill:catalogers-selected", document);
spdx23_anno!(c262_spdx23, "waybill:profile", document);
spdx23_anno!(c263_spdx23, "waybill:licence-files", component);
spdx23_anno!(c264_spdx23, "waybill:licence-coverage", document);
spdx23_anno!(c265_spdx23, "waybill:arch-source", component);
spdx23_anno!(c266_spdx23, "waybill:assembly-cultures", component);
spdx23_anno!(c267_spdx23, "waybill:assembly-version-file", component);
spdx23_anno!(c268_spdx23, "waybill:assembly-version-informational", component);
spdx23_anno!(c269_spdx23, "waybill:assembly-version-runtime", component);
spdx23_anno!(c270_spdx23, "waybill:cabal-build-tool-executable", component);
spdx23_anno!(c271_spdx23, "waybill:cargo-auditable-kind", component);
spdx23_anno!(c272_spdx23, "waybill:cargo-auditable-source", component);
spdx23_anno!(c273_spdx23, "waybill:cargo-vcs-source-url", component);
spdx23_anno!(c274_spdx23, "waybill:composer-type", component);
spdx23_anno!(c275_spdx23, "waybill:copyright", component);
spdx23_anno!(c276_spdx23, "waybill:declared-as", component);
spdx23_anno!(c277_spdx23, "waybill:declared-hashes", component);
spdx23_anno!(c278_spdx23, "waybill:declared-version", component);
spdx23_anno!(c279_spdx23, "waybill:description", component);
spdx23_anno!(c280_spdx23, "waybill:dotnet-runtime-target", component);
spdx23_anno!(c281_spdx23, "waybill:elixir-extraction-mode", component);
spdx23_anno!(c282_spdx23, "waybill:erlang-app-dep-kind", component);
spdx23_anno!(c283_spdx23, "waybill:fingerprint-symbols-matched", component);
spdx23_anno!(c284_spdx23, "waybill:ghc-stdlib", component);
spdx23_anno!(c285_spdx23, "waybill:gradle-configurations", component);
spdx23_anno!(c286_spdx23, "waybill:helm-lock-authoritative", component);
spdx23_anno!(c287_spdx23, "waybill:image-name", component);
spdx23_anno!(c288_spdx23, "waybill:image-presence", component);
spdx23_anno!(c289_spdx23, "waybill:image-ref-raw", component);
spdx23_anno!(c290_spdx23, "waybill:image-ref-unresolved", component);
spdx23_anno!(c291_spdx23, "waybill:in-umbrella", component);
spdx23_anno!(c292_spdx23, "waybill:ipk-file-list", component);
spdx23_anno!(c293_spdx23, "waybill:layer-name", component);
spdx23_anno!(c294_spdx23, "waybill:license-source", component);
spdx23_anno!(c295_spdx23, "waybill:license-text-sha256", component);
spdx23_anno!(c296_spdx23, "waybill:lockfile-orphan", component);
spdx23_anno!(c297_spdx23, "waybill:opkg-status-fallback", component);
spdx23_anno!(c298_spdx23, "waybill:otp-stdlib", component);
spdx23_anno!(c299_spdx23, "waybill:path", component);
spdx23_anno!(c300_spdx23, "waybill:pypi-source-url", component);
spdx23_anno!(c301_spdx23, "waybill:requires-python", component);
spdx23_anno!(c302_spdx23, "waybill:resolve-classification-source", component);
spdx23_anno!(c303_spdx23, "waybill:scala-version-source", component);
spdx23_anno!(c304_spdx23, "waybill:scanner-discovered-copyright", component);
spdx23_anno!(c305_spdx23, "waybill:scanner-discovered-description", component);
spdx23_anno!(c306_spdx23, "waybill:scanner-discovered-licenses", component);
spdx23_anno!(c307_spdx23, "waybill:scanner-discovered-name", component);
spdx23_anno!(c308_spdx23, "waybill:scanner-discovered-supplier", component);
spdx23_anno!(c309_spdx23, "waybill:sdk-name", component);
spdx23_anno!(c310_spdx23, "waybill:service-endpoints", component);
spdx23_anno!(c311_spdx23, "waybill:source-file", component);
spdx23_anno!(c312_spdx23, "waybill:source-files-nested-url", component);
spdx23_anno!(c313_spdx23, "waybill:source-manifests", component);
spdx23_anno!(c314_spdx23, "waybill:source-revision", component);
spdx23_anno!(c315_spdx23, "waybill:stackage-resolver", component);
spdx23_anno!(c316_spdx23, "waybill:subspec", component);
spdx23_anno!(c317_spdx23, "waybill:supplement-licenses", component);
spdx23_anno!(c318_spdx23, "waybill:synthesized-from", component);
spdx23_anno!(c319_spdx23, "waybill:umbrella-root", component);
spdx23_anno!(c320_spdx23, "waybill:vcs-declared-ref", component);
spdx23_anno!(c321_spdx23, "waybill:vcs-ref", component);
spdx23_anno!(c322_spdx23, "waybill:version-constraint", component);
spdx23_anno!(c323_spdx23, "waybill:version-status", component);
spdx23_anno!(c324_spdx23, "waybill:yocto-layer-version-missing", component);
spdx23_anno!(c325_spdx23, "waybill:imported-by", component);
spdx23_anno!(c326_spdx23, "waybill:imported-documents", document);
spdx23_anno!(c337_spdx23, "waybill:scan-root-writes", document);
spdx23_anno!(c338_spdx23, "waybill:cargo-build-configurations", document);
spdx23_anno!(c339_spdx23, "waybill:source-checkout", document);
spdx23_anno!(c340_spdx23, "waybill:host-cache-facts", component);
spdx23_anno!(c341_spdx23, "waybill:unnamed-declarations", document);
spdx23_anno!(c342_spdx23, "waybill:template-manifests", document);
spdx23_anno!(c343_spdx23, "waybill:licence-disagreement", component);
spdx23_anno!(c344_spdx23, "waybill:vcpkg-port-version", component);
spdx23_anno!(c345_spdx23, "waybill:management-source", component);
spdx23_anno!(c346_spdx23, "waybill:gem-platforms", component);
spdx23_anno!(c327_spdx23, "waybill:imported-relationships", document);
spdx23_anno!(c328_spdx23, "waybill:imported-relationships-dropped", document);
spdx23_anno!(c331_spdx23, "waybill:crypto-coverage", document);
spdx23_anno!(c332_spdx23, "waybill:identity-corpus", document);
spdx23_anno!(c333_spdx23, "waybill:identity-source", component);
spdx23_anno!(c335_spdx23, "waybill:version-range", component);
spdx23_anno!(c336_spdx23, "waybill:pkg-config-name", component);
spdx23_anno!(c42_spdx23, "waybill:lifecycle-scope", component);
spdx23_anno!(c194_spdx23_raw, "waybill:derivation", document);
spdx23_anno!(c195_spdx23, "waybill:go-mod-why", document);
spdx23_anno!(c196_spdx23, "waybill:go-mod-why-reason", document);
// Milestone 1156: C197 per-component version-absence marker.
spdx23_anno!(c197_spdx23, "waybill:version-absence", component);

/// C198 — the source package, read back out of the native second
/// `externalRefs[PACKAGE-MANAGER/purl]` row rather than an
/// annotation, because SPDX 2.3 carries it there (#1248). Normalises
/// to the same PURL string the CycloneDX property holds, which is why
/// the row stays `SymmetricEqual` across a wire shape that differs
/// per format.
pub(super) fn c198_spdx23(doc: &Value) -> BTreeSet<String> {
    walk_spdx23_packages(doc)
        .iter()
        .flat_map(|p| {
            p.get("externalRefs")
                .and_then(|v| v.as_array())
                .map(|arr| arr.as_slice())
                .unwrap_or(&[])
                .iter()
                .filter(|r| {
                    r.get("comment").and_then(|v| v.as_str())
                        == Some(
                            waybill_catalog::os_source_package::SOURCE_PACKAGE_COMMENT,
                        )
                })
                .filter_map(|r| r.get("referenceLocator"))
                // Through the same canonicaliser the CycloneDX and
                // annotation-based extractors use. Returning the raw
                // string here made the CDX side read `"\"pkg:...\""`
                // (the canonical form of a JSON string) against this
                // side's bare `pkg:...`, so the row failed on the
                // first document that carried any data -- and would
                // have passed forever on the shared fixtures, which
                // carry none.
                .flat_map(super::common::canonicalize_atomic_values)
        })
        .collect()
}

/// C194 — compared by projection only (milestone 1071).
pub(super) fn c194_spdx23(doc: &Value) -> BTreeSet<String> {
    super::common::derivation_projections(c194_spdx23_raw(doc))
}
spdx23_anno!(c163_spdx23, "waybill:document-resolve",                     document);
spdx23_anno!(c162_spdx23, "waybill:cabal-entries-skipped",                 document);
// Milestone 1273 (#1278): C200 doc-scope hpack read outcome.
spdx23_anno!(c200_spdx23, "waybill:hpack-read-outcome",                 document);

// C201 — milestone 1275: what the closure-identity pass concluded.
spdx23_anno!(c201_spdx23, "waybill:closure-identity", component);

// C202 — milestone 1276: the scope-exemption record.
spdx23_anno!(c202_spdx23, "waybill:scope-exemptions", document);

// C203 — milestone 1277: which analysis concluded the component is not
// in the artifact. Per-component, unlike C202.
spdx23_anno!(c203_spdx23, "waybill:scope-classification-source", component);

// Milestone 162 (closes #496): C113/C114 per-component Ruby built-in
// gem synthetic-component annotations.
spdx23_anno!(c113_spdx23, "waybill:synthetic-built-in",               component);
spdx23_anno!(c114_spdx23, "waybill:built-in-requirement",             component);

// Milestone 163 (closes #498): C115 per-component npm workspace-peer
// unresolved-declared-dep annotation.
spdx23_anno!(c115_spdx23, "waybill:unresolved-declared-dep",          component);
// Milestone 169 (closes #500 Q2): C116 per-source-component
// `waybill:dep-alternative-alternates` annotation for Debian/opkg alt-lists.
spdx23_anno!(c116_spdx23, "waybill:dep-alternative-alternates",       component);
// Milestone 172: C117 document-scope
// `waybill:go-transitive-fallback-count` annotation. Companion to C110.
spdx23_anno!(c117_spdx23, "waybill:go-transitive-fallback-count",     document);
// Milestone 173: C118 + C119 document-scope Go cache-warming
// annotations.
spdx23_anno!(c118_spdx23, "waybill:go-cache-warming-mode",            document);
spdx23_anno!(c119_spdx23, "waybill:go-cache-warming-failed",          document);
// Milestone 176: C120 per-component workspace-member annotation.
spdx23_anno!(c120_spdx23, "waybill:workspace-member",                 component);
// Milestone 176: C121 document-scope workspaces-detected aggregate.
spdx23_anno!(c121_spdx23, "waybill:workspaces-detected",              document);
// Milestone 179: C122 per-component optional-dep derivation source.
spdx23_anno!(c122_spdx23, "waybill:optional-derivation",              component);
spdx23_anno!(c199_spdx23, "waybill:cargo-activation-evidence",        component);

// C67 — `waybill:assertion-conflict` (milestone 119). Per-Package
// envelope carrying the JSON-encoded array of conflict records.
spdx23_anno!(c67_spdx23, "waybill:assertion-conflict",       component);

// C68 — `waybill:kmp-source-set` (milestone 122). Per-Package envelope
// carrying the JSON-encoded array of Kotlin Multiplatform source-set
// names that declared the dep.
spdx23_anno!(c68_spdx23, "waybill:kmp-source-set",           component);

// ============================================================
// Sections D-G — custom SPDX 2.3 extractors
// ============================================================

pub(super) fn d1_spdx23(doc: &Value) -> BTreeSet<String> {
    extract_mikebom_annotation_values(doc, "evidence.identity", false)
}
pub(super) fn d2_spdx23(doc: &Value) -> BTreeSet<String> {
    extract_mikebom_annotation_values(doc, "evidence.occurrences", false)
}

pub(super) fn e1_spdx23(doc: &Value) -> BTreeSet<String> {
    extract_mikebom_annotation_values(doc, "compositions", true)
}

// F1 VEX: SPDX 2.3 emits the cross-ref when advisories exist; the
// "present"/"absent" boolean is checkable via DocumentRef-OpenVEX
// in externalDocumentRefs.
pub(super) fn f1_spdx23(doc: &Value) -> BTreeSet<String> {
    let has_ref = doc
        .get("externalDocumentRefs")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter().any(|r| {
                r.get("externalDocumentId").and_then(|v| v.as_str())
                    == Some("DocumentRef-OpenVEX")
            })
        })
        .unwrap_or(false);
    if has_ref {
        BTreeSet::from([super::VEX_PRESENT.to_string()])
    } else {
        BTreeSet::new()
    }
}

/// Spec 1989 (G5, research R7): the operator's creators from
/// `creationInfo.creators`, `Person: name (email)` as `Person:name <email>`.
/// waybill's own (`Tool:`, `Organization: waybill contributors`) are not.
pub(super) fn g5_spdx23(doc: &Value) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let creators = doc.get("creationInfo").and_then(|c| c.get("creators")).and_then(Value::as_array);
    for c in creators.into_iter().flatten().filter_map(Value::as_str) {
        let Some((kind, rest)) = c.split_once(": ") else { continue };
        if !matches!(kind, "Person" | "Organization") || (kind == "Organization" && rest == "waybill contributors") {
            continue;
        }
        out.insert(match rest.strip_suffix(')').and_then(|r| r.rsplit_once(" (")) {
            Some((name, email)) => format!("{kind}:{name} <{email}>"),
            None => format!("{kind}:{rest}"),
        });
    }
    out
}

pub(super) fn g1_spdx23(doc: &Value) -> BTreeSet<String> {
    doc.get("creationInfo")
        .and_then(|c| c.get("creators"))
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str())
                .filter(|s| s.starts_with("Tool: "))
                .map(|s| s.trim_start_matches("Tool: ").split('-').next().unwrap_or("").to_string())
                .collect()
        })
        .unwrap_or_default()
}

// Spec 1994 (#1978): C347, the opkg reader's scan ambiguity.
spdx23_anno!(c347_spdx23, "waybill:scan-ambiguity", document);
// Spec 2004 (#2077).
spdx23_anno!(c348_spdx23, "waybill:inputs-without-reader", document);
// Spec 2006 (#2157).
spdx23_anno!(c349_spdx23, "waybill:marker-excluded-deps", component);
spdx23_anno!(c350_spdx23, "waybill:version-derivation", component);
