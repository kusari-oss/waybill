//! CycloneDX-side parity extractors (milestone 022 commit 2).
//!
//! Owns every `cdx_*` and `c*_cdx` / `d*_cdx` / `e*_cdx` / `f*_cdx` /
//! `g*_cdx` extractor function referenced by `EXTRACTORS` in
//! `super::mod`. The `cdx_property_values` helper + the `cdx_anno!`
//! macro are CDX-internal (single-format equivalent of the
//! pre-022 cross-format `component_anno_extractors!` /
//! `document_anno_extractors!` macros).
//!
//! Visibility: every fn referenced from `super::EXTRACTORS` is
//! `pub(super)`; helpers used only inside this module stay private.

use std::collections::BTreeSet;

use serde_json::Value;

use super::common::{
    canonicalize_atomic_values, walk_cdx_components,
    walk_cdx_components_and_main_module, walk_cdx_components_main_module_and_synth_subject,
};

// ============================================================
// CDX-side property-name extractor — reused by the C-section
// annotation stub generator below.
// ============================================================

/// Yield the set of property values whose `name` matches `field_name`.
/// For component-level properties (`subject_is_document = false`)
/// walks each component's `properties[]`; for document-level (`true`)
/// walks `metadata.properties[]`.
fn cdx_property_values(
    doc: &Value,
    field_name: &str,
    subject_is_document: bool,
) -> BTreeSet<String> {
    let pools: Vec<&Value> = if subject_is_document {
        doc.get("metadata")
            .and_then(|m| m.get("properties"))
            .into_iter()
            .collect()
    } else {
        // Milestone 053 FR-004 + C18 + C40: include
        // `metadata.component`'s properties[] when the metadata-
        // component is the Go main-module (per FR-001a). The main-
        // module carries C40 (`waybill:component-role`), C18
        // (`waybill:source-files`), and `waybill:sbom-tier`
        // promoted to metadata.component-level properties; without
        // walking metadata.component the parity-extractor
        // SymmetricEqual checks diverge from the SPDX side, where
        // the main-module is a regular `packages[]` entry.
        walk_cdx_components_and_main_module(doc)
            .into_iter()
            .filter_map(|c| c.get("properties"))
            .collect()
    };
    let mut out = BTreeSet::new();
    for pool in pools {
        let Some(arr) = pool.as_array() else { continue };
        for p in arr {
            if p.get("name").and_then(|v| v.as_str()) != Some(field_name) {
                continue;
            }
            let Some(value) = p.get("value") else { continue };
            // Canonicalize via the same flatten-and-decode helper as
            // the SPDX side so byte-equivalent atomic values collapse
            // identically across formats — handles JSON-encoded
            // scalars (`"true"` → `true`) and array values both
            // inline (`[a,b]`) and split-per-property.
            for v in canonicalize_atomic_values(value) {
                out.insert(v);
            }
        }
    }
    out
}

/// Single-format C-section stub generator. Component-scope:
/// `cdx_anno!(c1_cdx, "waybill:source-type", component);`
/// Document-scope:
/// `cdx_anno!(c21_cdx, "waybill:generation-context", document);`
macro_rules! cdx_anno {
    ($name:ident, $field:literal, component) => {
        pub(super) fn $name(doc: &Value) -> BTreeSet<String> {
            cdx_property_values(doc, $field, false)
        }
    };
    ($name:ident, $field:literal, document) => {
        pub(super) fn $name(doc: &Value) -> BTreeSet<String> {
            cdx_property_values(doc, $field, true)
        }
    };
}

// ============================================================
// Section A — Core identity (A1-A12)
// ============================================================

pub(super) fn cdx_purl(doc: &Value) -> BTreeSet<String> {
    // Milestone 053: include metadata.component when it's the Go
    // main-module (FR-001a). The main-module's PURL round-trips
    // identically to a regular components[] entry's, so SymmetricEqual
    // parity holds.
    walk_cdx_components_and_main_module(doc)
        .iter()
        .filter_map(|c| c.get("purl").and_then(|v| v.as_str()).map(String::from))
        .collect()
}

pub(super) fn cdx_name(doc: &Value) -> BTreeSet<String> {
    walk_cdx_components_and_main_module(doc)
        .iter()
        .filter_map(|c| c.get("name").and_then(|v| v.as_str()).map(String::from))
        .collect()
}

pub(super) fn cdx_version(doc: &Value) -> BTreeSet<String> {
    walk_cdx_components_and_main_module(doc)
        .iter()
        .filter_map(|c| c.get("version").and_then(|v| v.as_str()).map(String::from))
        // Milestone 133 US1.C: drop empty-string versions so the A3
        // SymmetricEqual check tolerates the SPDX 3 file-element
        // shape, which conditionally OMITS `software_packageVersion`
        // when the version is empty (file-tier components have no
        // version concept per FR-009). CDX emits `"version": ""`
        // verbatim for those components; without this filter the A3
        // row sees `{""}` only on the CDX side.
        .filter(|s| !s.is_empty())
        .collect()
}

pub(super) fn cdx_hashes(doc: &Value) -> BTreeSet<String> {
    walk_cdx_components(doc)
        .iter()
        .flat_map(|c| {
            c.get("hashes")
                .and_then(|v| v.as_array())
                .map(|arr| arr.as_slice())
                .unwrap_or(&[])
                .iter()
                .filter_map(|h| {
                    let alg = h.get("alg").and_then(|v| v.as_str())?;
                    let content = h.get("content").and_then(|v| v.as_str())?;
                    Some(format!("{}:{}", super::common::normalize_alg(alg), content))
                })
        })
        .collect()
}

fn cdx_external_ref_by_type(doc: &Value, ref_type: &str) -> BTreeSet<String> {
    // The promoted main module carries its component references on
    // metadata.component, where SPDX keeps them on the main module's package.
    // Milestone 073 identifiers share that array and always say where they
    // came from in `comment`; SPDX does not emit them as package references,
    // so they are not counted here.
    let subject = doc.get("metadata").and_then(|m| m.get("component"));
    walk_cdx_components_and_main_module(doc)
        .iter()
        .flat_map(|c| {
            let is_subject = subject.is_some_and(|s| std::ptr::eq(s, *c));
            c.get("externalReferences")
                .and_then(|v| v.as_array())
                .map(|arr| arr.as_slice())
                .unwrap_or(&[])
                .iter()
                .filter(move |r| !(is_subject && r.get("comment").is_some()))
                .filter(|r| r.get("type").and_then(|v| v.as_str()) == Some(ref_type))
                .filter_map(|r| r.get("url").and_then(|v| v.as_str()).map(String::from))
        })
        .collect()
}

pub(super) fn cdx_homepage(doc: &Value) -> BTreeSet<String> {
    let mut out = cdx_external_ref_by_type(doc, "website");
    out.extend(cdx_external_ref_by_type(doc, "homepage"));
    out
}
pub(super) fn cdx_vcs(doc: &Value) -> BTreeSet<String> {
    cdx_external_ref_by_type(doc, "vcs")
}
pub(super) fn cdx_distribution(doc: &Value) -> BTreeSet<String> {
    cdx_external_ref_by_type(doc, "distribution")
}
pub(super) fn cdx_issue_tracker(doc: &Value) -> BTreeSet<String> {
    cdx_external_ref_by_type(doc, "issue-tracker")
}
pub(super) fn cdx_documentation(doc: &Value) -> BTreeSet<String> {
    cdx_external_ref_by_type(doc, "documentation")
}
pub(super) fn cdx_attestation(doc: &Value) -> BTreeSet<String> {
    cdx_external_ref_by_type(doc, "attestation")
}

/// A12 — `component.cpe` plus each `syft:cpe23` property, the carrier of a
/// curated row's further vendors (#1430). Both SPDX formats carry those as
/// further CPE references, so the subset check covers them too.
pub(super) fn cdx_cpe(doc: &Value) -> BTreeSet<String> {
    walk_cdx_components_and_main_module(doc)
        .iter()
        .flat_map(|c| {
            let primary = c.get("cpe").and_then(|v| v.as_str());
            let further = c
                .get("properties")
                .and_then(|v| v.as_array())
                .into_iter()
                .flatten()
                .filter(|p| p.get("name").and_then(|v| v.as_str()) == Some("syft:cpe23"))
                .filter_map(|p| p.get("value").and_then(|v| v.as_str()));
            primary.into_iter().chain(further).map(String::from)
        })
        .collect()
}

/// Milestone 104 — per-component role from CDX `Component.type`.
/// Returns `<purl>=<role>` strings keyed by PURL so the parity
/// comparison is component-wise.
///
/// Scoped to binary-reader-emitted components only — detected via
/// presence of the `waybill:binary-class` property (set by the
/// binary reader on every emitted component, never by other
/// readers). Non-binary-reader components emit CDX `type: library`
/// by the per-ecosystem default while SPDX 2.3 / SPDX 3 omit the
/// `primaryPackagePurpose` / `software_primaryPurpose` field for
/// them. Including them would create a false-positive
/// SymmetricEqual failure since the formats genuinely diverge for
/// non-binary components by design.
pub(super) fn cdx_binary_role(doc: &Value) -> BTreeSet<String> {
    walk_cdx_components(doc)
        .iter()
        .filter_map(|c| {
            let purl = c.get("purl").and_then(|v| v.as_str())?;
            let ty = c.get("type").and_then(|v| v.as_str())?;
            // Only binary-reader-emitted components carry
            // `waybill:binary-class` — restrict the parity check to
            // them.
            let from_binary_reader = c
                .get("properties")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter().any(|p| {
                        p.get("name").and_then(|v| v.as_str())
                            == Some("waybill:binary-class")
                    })
                })
                .unwrap_or(false);
            if !from_binary_reader {
                return None;
            }
            // Spec 1683: CycloneDX has no archive type; an archive is a
            // `file` whose C10 is `archive`.
            let is_archive = c
                .get("properties")
                .and_then(|v| v.as_array())
                .is_some_and(|arr| {
                    arr.iter().any(|p| {
                        p.get("name").and_then(|v| v.as_str()) == Some("waybill:binary-class")
                            && p.get("value").and_then(|v| v.as_str()) == Some("archive")
                    })
                });
            match ty {
                "file" if is_archive => Some(format!("{purl}=archive")),
                "application" | "library" | "file" => {
                    Some(format!("{purl}={ty}"))
                }
                _ => None,
            }
        })
        .collect()
}

fn cdx_licenses_typed(doc: &Value, ack: &str) -> BTreeSet<String> {
    walk_cdx_components(doc)
        .iter()
        .flat_map(|c| {
            c.get("licenses")
                .and_then(|v| v.as_array())
                .map(|arr| arr.as_slice())
                .unwrap_or(&[])
                .iter()
                .filter(|l| {
                    // CDX 1.6 nests acknowledgement inside the
                    // `license` object for {license: {id, name,
                    // acknowledgement}}, and at the top of the
                    // entry for {expression, acknowledgement}.
                    let nested = l
                        .get("license")
                        .and_then(|li| li.get("acknowledgement"))
                        .and_then(|v| v.as_str());
                    let top = l.get("acknowledgement").and_then(|v| v.as_str());
                    nested == Some(ack) || top == Some(ack)
                })
                .filter_map(|l| {
                    if let Some(id) = l.get("license")
                        .and_then(|li| li.get("id"))
                        .and_then(|v| v.as_str())
                    {
                        return Some(id.to_string());
                    }
                    if let Some(name) = l
                        .get("license")
                        .and_then(|li| li.get("name"))
                        .and_then(|v| v.as_str())
                    {
                        return Some(name.to_string());
                    }
                    if let Some(expr) = l.get("expression").and_then(|v| v.as_str()) {
                        return Some(expr.to_string());
                    }
                    None
                })
        })
        .collect()
}
pub(super) fn cdx_licenses_declared(doc: &Value) -> BTreeSet<String> {
    cdx_licenses_typed(doc, "declared")
}
pub(super) fn cdx_licenses_concluded(doc: &Value) -> BTreeSet<String> {
    cdx_licenses_typed(doc, "concluded")
}

/// A5 (spec 1988): each component's first author, the one SPDX 2.3's single
/// `originator` carries.
/// Spec 1989 (research R7): the first author's name, and ` <email>` when
/// it has one, so the formats must agree on the email too.
pub(super) fn cdx_first_author(doc: &Value) -> BTreeSet<String> {
    walk_cdx_components_and_main_module(doc)
        .iter()
        .filter_map(|c| {
            let first = c.get("authors")?.as_array()?.first()?;
            let name = first.get("name")?.as_str()?;
            Some(match first.get("email").and_then(Value::as_str) {
                Some(e) => format!("{name} <{e}>"),
                None => name.to_string(),
            })
        })
        .collect()
}

pub(super) fn cdx_supplier(doc: &Value) -> BTreeSet<String> {
    walk_cdx_components_and_main_module(doc)
        .iter()
        .filter_map(|c| {
            c.get("supplier")
                .and_then(|s| s.get("name"))
                .and_then(|v| v.as_str())
                .map(String::from)
        })
        .collect()
}

// ============================================================
// Section B — Graph structure (B1-B4)
// ============================================================

/// Collect (from_purl, to_purl) edges from CDX `dependencies[]`.
/// Uses `bom-ref` → `purl` lookup since dependencies are keyed
/// by bom-ref. Milestone 052/part-2: filter dev/non-dev via the
/// native CDX `scope: "excluded"` field plus the new
/// `waybill:lifecycle-scope` property (the legacy
/// `waybill:dev-dependency` annotation was removed). An edge is
/// dev when its TARGET is `scope: "excluded"` (spec 1654), as the
/// SPDX side types it.
fn cdx_dependency_edges(doc: &Value, dev_only: bool) -> BTreeSet<String> {
    // Build bom-ref → component lookup. Milestone 053: include
    // metadata.component-when-main-module so its outgoing
    // `dependencies[].ref` lookups resolve.
    //
    // Issue #236: also include `metadata.component` when it's a
    // synthetic scan-subject placeholder (no main-module tag) — the
    // primary-dep fallback at `cyclonedx/dependencies.rs:74-99`
    // synthesizes edges sourced at the placeholder's bom-ref, and
    // those edges now have a matching synth-root → top-level edge
    // in SPDX 2.3 + SPDX 3 (issue-#236 fix). Without the synth
    // subject in this lookup the CDX bucket would silently drop
    // those edges and parity tests would see a false-positive
    // SPDX-vs-CDX divergence.
    let mut comp_by_bomref: std::collections::BTreeMap<String, &Value> =
        std::collections::BTreeMap::new();
    for c in walk_cdx_components_main_module_and_synth_subject(doc) {
        if let Some(bref) = c.get("bom-ref").and_then(|v| v.as_str()) {
            comp_by_bomref.insert(bref.to_string(), c);
        }
    }
    let mut out = BTreeSet::new();
    let Some(deps) = doc.get("dependencies").and_then(|v| v.as_array()) else {
        return out;
    };
    for d in deps {
        let Some(from_ref) = d.get("ref").and_then(|v| v.as_str()) else {
            continue;
        };
        let Some(from_comp) = comp_by_bomref.get(from_ref) else {
            continue;
        };
        let from_purl = match from_comp.get("purl").and_then(|v| v.as_str()) {
            Some(p) => p.to_string(),
            None => continue,
        };
        // Milestone 052/part-2: dev classification via native CDX
        // `scope: "excluded"` (any non-runtime).
        //
        // Spec 1654 (#1695, R4a): by the TARGET's scope only, which is how
        // SPDX types an edge (`apply_lifecycle_scope_to_edges` types it from
        // the target) and what the type means: a build-only consumer of a
        // runtime library does not make that library a dev dependency.
        // Milestone 085 added the target side for Maven, where scope lives
        // on the dependency, and kept milestone 052's source side as well.
        // Measured over the 28 corpus goldens, dropping the source side
        // creates no new failure and fixes haskell-security-advisories' B1
        // and B2; on the closures the source-only edges were 1,257 to 3,192
        // per target (research R4).
        let Some(targets) = d.get("dependsOn").and_then(|v| v.as_array()) else {
            continue;
        };
        for t in targets {
            let Some(to_ref) = t.as_str() else { continue };
            let Some(to_comp) = comp_by_bomref.get(to_ref) else {
                continue;
            };
            let Some(to_purl) = to_comp.get("purl").and_then(|v| v.as_str()) else {
                continue;
            };
            let edge_is_dev = to_comp.get("scope").and_then(|v| v.as_str()) == Some("excluded");
            if dev_only != edge_is_dev {
                continue;
            }
            out.insert(format!("{from_purl}->{to_purl}"));
        }
    }
    out
}

pub(super) fn cdx_runtime_deps(doc: &Value) -> BTreeSet<String> {
    cdx_dependency_edges(doc, false)
}
pub(super) fn cdx_dev_deps(doc: &Value) -> BTreeSet<String> {
    cdx_dependency_edges(doc, true)
}

// B5 `provides` (spec 1960): CDX `dependencies[].provides`, as
// `from->to` purls.
pub(super) fn cdx_provides(doc: &Value) -> BTreeSet<String> {
    let mut purl_by_bomref: std::collections::BTreeMap<&str, &str> = std::collections::BTreeMap::new();
    for c in walk_cdx_components_main_module_and_synth_subject(doc) {
        if let (Some(bref), Some(purl)) = (c.get("bom-ref").and_then(|v| v.as_str()), c.get("purl").and_then(|v| v.as_str())) {
            purl_by_bomref.insert(bref, purl);
        }
    }
    let mut out = BTreeSet::new();
    for d in doc.get("dependencies").and_then(|v| v.as_array()).into_iter().flatten() {
        let Some(from) = d.get("ref").and_then(|v| v.as_str()).and_then(|r| purl_by_bomref.get(r)) else {
            continue;
        };
        for t in d.get("provides").and_then(|v| v.as_array()).into_iter().flatten() {
            if let Some(to) = t.as_str().and_then(|r| purl_by_bomref.get(r)) {
                out.insert(format!("{from}->{to}"));
            }
        }
    }
    out
}

// B3 nested containment: CDX nests via `component.components[]`.
// Returns set of `parent_purl->child_purl` strings walked from the
// nested structure.
pub(super) fn cdx_containment(doc: &Value) -> BTreeSet<String> {
    fn recur<'a>(parent: Option<&'a str>, node: &'a Value, out: &mut BTreeSet<String>) {
        if let Some(arr) = node.get("components").and_then(|v| v.as_array()) {
            for c in arr {
                let purl = c.get("purl").and_then(|v| v.as_str());
                if let (Some(p), Some(child)) = (parent, purl) {
                    out.insert(format!("{p}->{child}"));
                }
                recur(purl, c, out);
            }
        }
    }
    let mut out = BTreeSet::new();
    recur(None, doc, &mut out);
    out
}

// B4 root: CDX `metadata.component.purl` (singleton).
pub(super) fn cdx_root(doc: &Value) -> BTreeSet<String> {
    doc.get("metadata")
        .and_then(|m| m.get("component"))
        .and_then(|c| c.get("purl"))
        .and_then(|v| v.as_str())
        .map(|s| BTreeSet::from([s.to_string()]))
        .unwrap_or_default()
}

// ============================================================
// Section C — waybill-specific annotations (C1-C23 CDX side)
// ============================================================

cdx_anno!(c1_cdx, "waybill:source-type", component);
cdx_anno!(c2_cdx, "waybill:source-connection-ids", component);
cdx_anno!(c3_cdx, "waybill:deps-dev-match", component);
cdx_anno!(c4_cdx, "waybill:evidence-kind", component);
cdx_anno!(c5_cdx, "waybill:sbom-tier", component);
cdx_anno!(c42_cdx, "waybill:lifecycle-scope",        component);
cdx_anno!(c7_cdx, "waybill:co-owned-by", component);
cdx_anno!(c8_cdx, "waybill:shade-relocation", component);
cdx_anno!(c9_cdx, "waybill:npm-role", component);
cdx_anno!(c10_cdx, "waybill:binary-class", component);
cdx_anno!(c11_cdx, "waybill:binary-stripped", component);
cdx_anno!(c12_cdx, "waybill:linkage-kind", component);
cdx_anno!(c13_cdx, "waybill:buildinfo-status", component);
cdx_anno!(c14_cdx, "waybill:detected-go", component);
cdx_anno!(c15_cdx, "waybill:binary-packed", component);
cdx_anno!(c16_cdx, "waybill:confidence", component);
cdx_anno!(c17_cdx, "waybill:raw-version", component);
cdx_anno!(c18_cdx, "waybill:source-files", component);

// C19 cpe-candidates. Since #995 the CDX side emits the candidate
// list as JSON-array-in-string, which `canonicalize_atomic_values`
// already parses and flattens into the same atoms the SPDX arrays
// produce — so no bespoke handling is needed here.
//
// This previously split a `"cpe1 | cpe2"` pipe-string by hand. That
// stopped being correct the moment the wire shape became an array:
// `cdx_property_values` returns values ALREADY JSON-encoded, and
// stripping the outer quotes then re-encoding added a second escaping
// layer. Invisible for most CPEs, but Go vendor segments carry an
// escaped slash (`cpe:2.3:a:github.com\\/davecgh`), so every golang
// atom differed from its SPDX twin by one backslash.
cdx_anno!(c19_cdx, "waybill:cpe-candidates", component);

cdx_anno!(c20_cdx, "waybill:requirement-ranges", component);

// C21-C23 (document-level).
cdx_anno!(c21_cdx, "waybill:generation-context", document);
cdx_anno!(c22_cdx, "waybill:os-release-missing-fields", document);
// C23 actually expands into 4 sub-fields (ring-buffer-overflows,
// events-dropped, uprobe-attach-failures, kprobe-attach-failures);
// the parity test treats it as one row per the catalog. Use the
// ring-buffer-overflows scalar as the canary; the other three
// share the same emit path.
/// #993 (C23): every `waybill:trace-integrity-*` subkey, not just
/// `ring-buffer-overflows`. The row's label claims the wildcard; before
/// this the extractor read one of four subkeys, and the one it read
/// happened to be the one that already agreed across formats — so the
/// count-vs-list divergence on the two attach-failure subkeys was
/// structurally invisible to `holistic_parity`.
///
/// Values are prefixed with their subkey so a divergence is
/// attributable, and so equal values under different subkeys do not
/// collapse into one set entry.
pub(super) const TRACE_INTEGRITY_SUBKEYS: [&str; 4] = [
    "waybill:trace-integrity-ring-buffer-overflows",
    "waybill:trace-integrity-events-dropped",
    "waybill:trace-integrity-uprobe-attach-failures",
    "waybill:trace-integrity-kprobe-attach-failures",
];

pub(super) fn c23_cdx(doc: &Value) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for key in TRACE_INTEGRITY_SUBKEYS {
        for value in cdx_property_values(doc, key, true) {
            out.insert(format!("{key}={value}"));
        }
    }
    out
}

// C24-C26 (milestone 023 — ELF identity, surfaced via the
// extra_annotations bag in entry.rs::make_file_level_component).
cdx_anno!(c24_cdx, "waybill:elf-build-id", component);
cdx_anno!(c25_cdx, "waybill:elf-runpath", component);
cdx_anno!(c26_cdx, "waybill:elf-debuglink", component);

// C27-C29 (milestone 025 — Go VCS metadata, surfaced via the
// extra_annotations bag in go_binary.rs::build_vcs_annotations on
// the main-module Go entry only).
cdx_anno!(c27_cdx, "waybill:go-vcs-revision", component);
cdx_anno!(c28_cdx, "waybill:go-vcs-time", component);
cdx_anno!(c29_cdx, "waybill:go-vcs-modified", component);

// C30-C32 (milestone 024 — Mach-O binary identity, surfaced via the
// extra_annotations bag in binary/entry.rs::build_macho_identity_annotations
// on the file-level Mach-O component).
cdx_anno!(c30_cdx, "waybill:macho-uuid", component);
cdx_anno!(c31_cdx, "waybill:macho-rpath", component);
cdx_anno!(c32_cdx, "waybill:macho-min-os", component);

// C33-C35 (milestone 028 — PE binary identity, surfaced via the
// extra_annotations bag in binary/entry.rs::build_pe_identity_annotations
// on the file-level PE component).
cdx_anno!(c33_cdx, "waybill:pe-pdb-id", component);
cdx_anno!(c34_cdx, "waybill:pe-machine", component);
cdx_anno!(c35_cdx, "waybill:pe-subsystem", component);

// C36 (milestone 029 — cargo-auditable cross-link, surfaced via the
// extra_annotations bag in binary/entry.rs::build_cargo_auditable_cross_link
// on the file-level Rust binary component).
cdx_anno!(c36_cdx, "waybill:detected-cargo-auditable", component);

// C37-C39 (milestone 030 — Mach-O codesign metadata, surfaced via
// the extra_annotations bag in binary/entry.rs::build_macho_identity_annotations
// on the file-level Mach-O component).
cdx_anno!(c37_cdx, "waybill:macho-codesign-identifier", component);
cdx_anno!(c38_cdx, "waybill:macho-codesign-flags",      component);
cdx_anno!(c39_cdx, "waybill:macho-codesign-team-id",    component);

// C40 — component-role classifier (milestone 048). Filesystem-
// position-classified role: `build-tool`, `language-runtime`, or
// (when no heuristic matches) absent.
cdx_anno!(c40_cdx, "waybill:component-role",            component);

// C41 — not-linked classifier (milestone 050). Set on Go source-tier
// components when a Go binary is also present in the rootfs AND the
// binary's BuildInfo does NOT confirm the component as linked.
cdx_anno!(c41_cdx, "waybill:not-linked",                 component);

// C44 removed in milestone 170 — the duplicate-key emission was retired;
// `waybill:graph-completeness` is now C104's sole property (universal
// reachability), and the Go-specific transitive-edge signal lives at
// C110 `waybill:go-transitive-coverage`.

// C45 — per-component orphan-reason (milestone 061, closes #119).
cdx_anno!(c45_cdx, "waybill:orphan-reason",              component);

// C46 — per-component cross-tier source-document binding (milestone 072
// PR-A T008). Emitted on every non-source-tier component (i.e.,
// `waybill:sbom-tier: build` or `deployed`) that binds back to a
// source-tier SBOM. Carrier shape per
// `contracts/source-document-binding-annotation.md` C-3 CDX 1.6.
cdx_anno!(c46_cdx, "waybill:source-document-binding",   component);

// C47 — document-level user-defined source identifiers (milestone 073).
// CDX carrier: `metadata.properties[]` entry whose `value` is a
// JSON-encoded sorted-by-(scheme,value) array of {scheme, value,
// source_label?} objects. Built-in identifiers do NOT appear here —
// they ride standards-native carriers (CDX `externalReferences[]` with
// per-scheme `type`). SPDX 2.3 carries the same payload via the
// document-level annotation envelope. SPDX 3 carries every identifier
// (built-in + user-defined) natively via `Element.externalIdentifier[]`,
// so on the SPDX 3 side the annotation is intentionally absent and the
// extractor reaches into the native carrier instead — see
// c47_spdx3 below.
cdx_anno!(c47_cdx, "waybill:identifiers",               document);

// C48 — per-component go-resolver-step provenance discriminator
// (milestone 091, closes #174). Tags Go transitive components reached
// via step 5 (go.sum flat fallback) so consumers can distinguish the
// lower-fidelity discovery path from steps 1–3.
cdx_anno!(c48_cdx, "waybill:resolver-step",             component);

// C49-C52 — milestone-098 build-tier provenance signals
// (compiler/linker stamps). All four properties are emitted as
// `component.properties[].value` entries on file-level binary
// components. Symmetric-equal directionality, mixed array/scalar
// order-sensitivity per the catalog rows in mod.rs.
cdx_anno!(c49_cdx, "waybill:elf-compiler-stamps",       component);
cdx_anno!(c50_cdx, "waybill:macho-build-version",       component);
cdx_anno!(c51_cdx, "waybill:macho-build-tools",         component);
cdx_anno!(c52_cdx, "waybill:pe-linker-version",         component);

// Milestone 103 — Bazel WORKSPACE / CMake source-tree readers.
// `waybill:download-url`: declared upstream archive URL from Bazel
// `http_archive.urls[0]` or CMake `FetchContent_Declare(URL ...)` /
// `ExternalProject_Add(URL ...)`. `waybill:bazel-archive-name`:
// original `http_archive.name = "..."` label when sanitization
// re-maps it. Both emit as `component.properties[].value` entries.
cdx_anno!(c53_cdx, "waybill:download-url",              component);
cdx_anno!(c54_cdx, "waybill:bazel-archive-name",        component);
// C55 — closed-enum source-mechanism identifying which C/C++
// reader emitted the component (cmake-fetchcontent-git /
// cmake-fetchcontent-url / cmake-externalproject / cmake-vendored /
// bazel-http-archive / vcpkg-manifest / conan-recipe / + milestone-105
// additions: cpm-cmake / zephyr-west / idf-component /
// idf-component-local / vcpkg-classic / git-submodule).
cdx_anno!(c55_cdx, "waybill:source-mechanism",          component);

// C56 — `waybill:also-detected-via` (spec 1639, #1558). The other
// readers' source mechanisms on a merged component: a sorted JSON array,
// carried as a component property (CDX) and an annotation (SPDX), the same
// shape C233 uses. Milestone 105's `methods[]` carrier was outside the
// CycloneDX 1.6 schema (#1442) and is gone (spec 1639 research R1, R8).
cdx_anno!(c56_cdx, "waybill:also-detected-via",         component);

// C57 — `waybill:build-reference` (FR-008a). Closed enum
// `declared-and-used` / `declared-only` attached to git-submodule
// components. Lets vuln scanners filter un-referenced submodules
// with a single query. Simple property — uses the standard macro.
cdx_anno!(c57_cdx, "waybill:build-reference",           component);

// C58 — `waybill:fingerprint-corpus-sha` (milestone 108 FR-005).
// 12-hex SHA prefix OR literal `bundled` sentinel attached to
// components identified via the symbol-fingerprint matcher.
// Emitted only when the operator opted in via `--fingerprints-corpus`
// (preserves SC-003 byte-identity for non-opt-in scans). Simple
// property — uses the standard macro.
cdx_anno!(c58_cdx, "waybill:fingerprint-corpus-sha",    component);

// C59 — `waybill:fingerprint-confidence` (milestone 110 FR-017).
// Numeric fused-confidence value formatted as "X.XX" attached to
// fingerprint-derived components. Co-gated with C58 on the
// `--fingerprints-corpus` opt-in. Distinct from the C16
// `waybill:confidence` enum-string carrier (value="heuristic") so
// no value-space collision. Simple property — uses the standard macro.
cdx_anno!(c59_cdx, "waybill:fingerprint-confidence",    component);

// C60 — `waybill:build-inclusion` (milestone 112). Open-enum
// `unknown` / `not-needed` build-participation marker on Go
// components discovered via the lower-fidelity fallback paths
// (C48 go-sum-fallback / C45 flat-attached-fallback) or proven
// not-needed by `go mod why -m`. Simple property — the native CDX
// `scope: "excluded"` companion (not-needed only) rides the native
// field and is NOT part of this row's parity payload.
cdx_anno!(c60_cdx, "waybill:build-inclusion",           component);

// C61 — `waybill:build-inclusion-derivation` (milestone 112).
// Provenance discriminator naming the evidence source for a C60
// `not-needed` verdict (value this milestone: `go-mod-why`). NOT
// emitted alongside `unknown`. Simple property — standard macro.
cdx_anno!(c61_cdx, "waybill:build-inclusion-derivation", component);

// C62 — `waybill:lifecycle-scope-derivation` (test-closure
// propagation fix + milestone 112). Open-enum `test-only-closure` /
// `go-mod-why` on graph-derived test-scoped components; absent on
// direct-import-walk test tags. Simple property — standard macro.
cdx_anno!(c62_cdx, "waybill:lifecycle-scope-derivation", component);

// C63 — `waybill:exclude-path` (milestone 113 FR-014 / SC-007).
// Envelope-level transparency annotation listing every user-supplied
// directory-exclusion entry that was in effect for the scan. Emitted
// only when at least one entry was supplied; absent (+ byte-identical
// pre-feature output) when no exclusions in effect.
cdx_anno!(c63_cdx, "waybill:exclude-path",              document);

// C64 — `waybill:produces-binaries` (milestone 116 FR-001 / FR-005..010).
// Per-main-module-component annotation listing the canonical (lowercase,
// extensionless, sorted+deduped) binary names the source's ecosystem
// manifest declares. Read by the cross-tier `--bind-to-source` flow to
// auto-alias `pkg:generic/<name>` image components to the source-tier
// ecosystem PURL. Library-only components MUST NOT carry this property.
cdx_anno!(c64_cdx, "waybill:produces-binaries",         component);

// C65 — `waybill:source-tier = "declared"` (milestone 119 FR-011 / SC-004).
// Per-component value-extension on the existing source-tier key for
// supplement-introduced solo entries (collisions keep the scanner's
// pre-existing tier). The existing C5 extractor reads the same key, so
// this extractor is a value-agnostic duplicate registered under the
// C65 row_id so the catalog-coverage test recognizes the value-set
// extension as separately documented.
cdx_anno!(c65_cdx, "waybill:source-tier",               component);

// C66 — `waybill:supplement-cdx` (milestone 119 FR-012 / SC-004).
// Envelope-level provenance recording the operator-supplied supplement
// file's verbatim path + sha256. Emitted only when --supplement-cdx
// was in effect; absent (+ byte-identical pre-feature output) when no
// supplement was supplied.
cdx_anno!(c66_cdx, "waybill:supplement-cdx",            document);

// C67 — `waybill:assertion-conflict` (milestone 119 FR-008 / FR-009 / SC-003).
// Per-component conflict-record annotation. Repeatable conflicts on
// one component accumulate into a JSON-encoded array under the same
// property key. Emitted only on components where supplement-declared
// values contradicted scanner-discovered values; absent on all other
// components.
cdx_anno!(c67_cdx, "waybill:assertion-conflict",        component);

// C68 — `waybill:kmp-source-set` (milestone 122 FR-006).
// Per-component Kotlin Multiplatform source-set provenance. JSON-
// encoded array of source-set names (lex-sorted, deduped). Emitted
// only on components discovered from a `kotlin { sourceSets { ... } }`
// block in `build.gradle.kts`; absent on non-KMP components.
cdx_anno!(c68_cdx, "waybill:kmp-source-set",            component);

// Milestone 127: C69 `waybill:root-selection-heuristic` — envelope-level
// signal naming the heuristic + confidence that elected the BOM subject.
// Emitted ONLY when the new ladder fired AND the auto-pick fell through
// past at least one detected main-module. Pattern parallels C63
// (exclude-path) and C66 (supplement-cdx).
cdx_anno!(c69_cdx, "waybill:root-selection-heuristic",  document);

// Milestone 128: C70..C86 — Yocto/OpenEmbedded source-tier
// annotation family (recipe enrichment per FR-001..FR-019 + FR-002a).
// All per-component-scope per data-model.md + contracts/annotation-schema.md.
cdx_anno!(c70_cdx, "waybill:srcrev",                    component);
cdx_anno!(c71_cdx, "waybill:src-uri",                   component);
cdx_anno!(c72_cdx, "waybill:srcrev-by-machine",         component);
cdx_anno!(c73_cdx, "waybill:yocto-layer",               component);
cdx_anno!(c74_cdx, "waybill:yocto-layer-version",       component);
cdx_anno!(c75_cdx, "waybill:yocto-layer-series",        component);
cdx_anno!(c76_cdx, "waybill:bbappend-applied",          component);
cdx_anno!(c77_cdx, "waybill:depends-unresolved",        component);
cdx_anno!(c78_cdx, "waybill:rdepends-unresolved",       component);
cdx_anno!(c79_cdx, "waybill:yocto-unexpanded-vars",     component);
cdx_anno!(c80_cdx, "waybill:yocto-license-closed",      component);
cdx_anno!(c81_cdx, "waybill:yocto-description",         component);
cdx_anno!(c82_cdx, "waybill:src-uri-local-only",        component);
cdx_anno!(c83_cdx, "waybill:yocto-class-extend",        component);
cdx_anno!(c84_cdx, "waybill:yocto-overrides-merged",    component);
cdx_anno!(c85_cdx, "waybill:yocto-recipe-name",         component);
cdx_anno!(c86_cdx, "waybill:yocto-recipe-version",      component);
cdx_anno!(c87_cdx, "waybill:assembly-version-informational-stripped", component);
cdx_anno!(c88_cdx, "waybill:layer-digest", component);
cdx_anno!(c91_cdx, "waybill:component-tier", component);
cdx_anno!(c92_cdx, "waybill:file-paths", component);
cdx_anno!(c93_cdx, "waybill:file-inventory-skipped-oversize", document);
cdx_anno!(c94_cdx, "waybill:file-inventory-skipped-special-files", document);
cdx_anno!(c168_cdx, "waybill:file-inventory-skipped-build-dirs", document);
cdx_anno!(c95_cdx, "waybill:file-inventory-unreadable", document);
cdx_anno!(c96_cdx, "waybill:file-paths-truncated", component);
cdx_anno!(c97_cdx, "waybill:file-inventory-mode", document);
cdx_anno!(c98_cdx, "waybill:license-concluded-source", component);
// Milestone 134 (closes #125):
//   C99  — `waybill:duplicate-purl-divergent` per-component property
//          on the deduped root component for every detected divergent
//          collision. Stamped via the cargo reader's `extra_annotations`
//          bag and emitted via the standard per-component property
//          carrier in CDX, the standard `extra_annotations` envelope
//          in SPDX 2.3/3, and propagated to `metadata.component` for
//          single-crate workspaces that promote the main-module to BOM
//          subject.
//   C100 — `waybill:purl-collisions-detected` document-scope summary
//          (CDX `metadata.properties[]`, SPDX 2.3 top-level
//          `annotations[]`, SPDX 3 `SpdxDocument` element-level
//          annotation). Carries the full `CollisionsSummary` envelope
//          aggregating every divergent collision in the scan.
cdx_anno!(c99_cdx, "waybill:duplicate-purl-divergent", component);
cdx_anno!(c100_cdx, "waybill:purl-collisions-detected", document);
// Milestone 147: npm peerDependencies emit DEPENDS_ON edges; the
// peer-edge-targets annotation lists their PURLs so consumers can
// filter install-vs-functional. Per-component property.
cdx_anno!(c101_cdx, "waybill:peer-edge-targets", component);
// Milestone 149 (closes #151): preserves manifest-derived main-module
// as a library entry when --root-name override fires + the new
// --preserve-manifest-main-module flag is set. Per-component property.
cdx_anno!(c102_cdx, "waybill:demoted-from-main-module", component);

// Milestone 155: preserves original casing of a find_package() name
// after PURL-lowercase normalization. Per-component property, emitted
// only when original casing differs from lowercased.
cdx_anno!(c103_cdx, "waybill:cmake-find-package-name", component);

// Milestone 158 (closes #492): C104/C105 — document-scope graph-
// completeness signal + reason. See contracts/annotation-schema.md.
cdx_anno!(c104_cdx, "waybill:graph-completeness",        document);
cdx_anno!(c105_cdx, "waybill:graph-completeness-reason", document);

// Milestone 159 (closes #493): C106/C107 — per-component alias-provenance
// annotations. Raw-string local-name value per FR-006/Q1.
cdx_anno!(c106_cdx, "waybill:pnpm-alias",                component);
cdx_anno!(c107_cdx, "waybill:yarn-alias",                component);

// Milestone 160 (closes #494): C108/C109 per-component + C110/C111
// document-scope Go-transitive coverage annotations. See
// contracts/annotations.md for the per-format wire shapes and vocab.
cdx_anno!(c108_cdx, "waybill:go-transitive-source",             component);
cdx_anno!(c109_cdx, "waybill:go-transitive-unresolved-reason",  component);
cdx_anno!(c110_cdx, "waybill:go-transitive-coverage",           document);
cdx_anno!(c111_cdx, "waybill:go-transitive-coverage-reason",    document);

// Milestone 161 (closes #495): C112 document-scope Go-workspace-mode
// detection annotation.
cdx_anno!(c112_cdx, "waybill:go-workspace-mode",                document);

// Milestone 204 (closes #554): C123 document-scope helm image-
// extraction-completeness annotation. `"partial"` for m188 unrendered
// extraction; `"full"` for m203 `--helm-render` success.
cdx_anno!(c123_cdx, "waybill:image-extraction-completeness",    document);

// Milestone 206 (closes #440): C124 document-scope image-source
// annotation. Wire value: closed enum `"podman"` in MVP (docker + remote
// emit nothing per FR-005 byte-identity guardrail).
cdx_anno!(c124_cdx, "waybill:image-source",                     document);

// Milestone 210: per-component compiler-pipeline attribution — C130
// carries the merged `read_set` payload for traced components;
// C131 carries the closed-enum source label (`traced` | `unknown`).
// See contracts/annotations.md A-1 / A-2.
cdx_anno!(c130_cdx, "waybill:source-read-set",                  component);
cdx_anno!(c131_cdx, "waybill:read-set-source",                  component);

// Milestone 210: document-scope compiler-pipeline transparency
// (C132 completeness + C133 secrets-filtered count) + per-component
// C134 attach-late marker. See contracts/annotations.md A-3 / A-4 / A-5.
cdx_anno!(c132_cdx, "waybill:compiler-pipeline-completeness",   document);
cdx_anno!(c133_cdx, "waybill:secrets-read-filtered",            document);
cdx_anno!(c134_cdx, "waybill:trace-attach-late",                component);
cdx_anno!(c135_cdx, "waybill:package-shape",                    component);
cdx_anno!(c136_cdx, "waybill:go-toolchain-detected",            document);
// Milestone 218 (waybill#633): cross-ecosystem edge annotations.
cdx_anno!(c137_cdx, "waybill:cross-ecosystem-inference",             component);
cdx_anno!(c138_cdx, "waybill:cross-ecosystem-inference-ambiguous",   component);
cdx_anno!(c139_cdx, "waybill:cross-ecosystem-inference-unresolved",  document);
// Milestone 220: C140 doc-scope project-discovery-mode annotation.
cdx_anno!(c140_cdx, "waybill:project-discovery-mode",                document);
// Milestone 221 US3 (feature 221-cisa-2026-elements-audit / FR-012):
// C141 doc-scope CISA 2026 lifecycle-vocabulary alias.
cdx_anno!(c141_cdx, "waybill:cisa-2026-lifecycle",                   document);
// Milestone 221 US4 (FR-013): C142 doc-scope SBOM document version.
// Extracted from CDX's `metadata.properties[]` for parity — the
// native carrier is `metadata.version` (integer at document root),
// but the annotation is the parity twin of the SPDX 2.3/3
// waybill:sbom-version emissions.
cdx_anno!(c142_cdx, "waybill:sbom-version",                          document);
// Milestone 223 US1 (feature 223-pants-pex-reader): per-component
// pants-resolve name (e.g., "default", "mypy", "pytest") extracted
// from the Pex lockfile that produced the component.
cdx_anno!(c143_cdx, "waybill:pants-resolve",                         component);
// Milestone 223 US1 (Q2 A): per-component source URL for non-PyPI
// Pex-lockfile entries (git / direct URL / local file). Composes
// with C1 waybill:source-type to fully describe non-PyPI provenance.
cdx_anno!(c144_cdx, "waybill:source-url",                            component);
// Milestone 225 US1 (feature 225-pants-shell-reader): per-component
// pants target address (e.g., "scripts:deploy") extracted from the
// BUILD file whose `shell_source` / `shell_sources` / `shunit2_test` /
// `shunit2_tests` target owns the emitted shell-script file.
cdx_anno!(c145_cdx, "waybill:pants-target",                          component);

// Milestone 235 US4 (feature 235-gradle-transitive-ladder): C146
// document-scope Gradle resolution tier.
cdx_anno!(c146_cdx, "waybill:gradle-resolution-tier",                document);

// Milestone 235 US4 (feature 235-gradle-transitive-ladder): C147
// document-scope Gradle fallback-reason (sorted `<tier>:<reason>` list).
cdx_anno!(c147_cdx, "waybill:gradle-fallback-reason",                document);

// Milestone 235 US4 follow-on (feature 235-gradle-transitive-ladder):
// C148 per-component Gradle subproject-tier (which ladder tier
// produced this specific component). Complementary to C146 doc-scope.
cdx_anno!(c148_cdx, "waybill:gradle-subproject-tier",                component);

// Milestone 235 US4 follow-on: C149 per-component cache-freshness on
// US2 cache-tier components. Value: `fresh` when newest resolved cache
// entry > build.gradle(.kts) mtime; `stale` otherwise (or on missing
// mtimes — conservative default).
cdx_anno!(c149_cdx, "waybill:cache-freshness",                       component);

// Milestone 235 US4 follow-on: C150 per-component Gradle platform-import
// BOM coord list. Emitted on every US3 static-parser component when
// the enclosing project's build.gradle declares one or more
// `platform(...)` / `enforcedPlatform(...)` BOM imports.
cdx_anno!(c150_cdx, "waybill:gradle-platform-import",                component);

// Milestone 236: C151 per-component unresolved-reason. Emitted on
// every component that carries `waybill:sbom-tier: "design"` — names
// the reader-specific resolution boundary. Universalized across all
// design-tier-emitting readers (extends the NuGet-only precedent
// from PR #656). Display-only string per Q1 clarification.
cdx_anno!(c151_cdx, "waybill:unresolved-reason",                     component);

// Milestone 663: C152 per-component resolver-tier annotation. Names
// which resolver tier produced this component's identity. Closed
// enum: url_pattern / local_cache_hit / hash_match / package_database
// / file_path_pattern / hostname_heuristic (matches
// `ResolutionTechnique` variants). MVP scope: cache-probe-emitted
// components only; universal emission across all resolvers is
// planned as a follow-on.
cdx_anno!(c152_cdx, "waybill:resolver-tier",                         component);

// Milestone 665 (feature 665-no-binary-scan-flag): C153 document-scope
// `--no-binary-scan=<MODE>` suppression annotation. Emitted iff the
// operator opted out of a binary-content reader via the CLI flag or the
// `WAYBILL_NO_BINARY_SCAN` env-var equivalent. Value: closed-enum string
// naming the mode (v1: `go`). Absent on the default (unset) path per
// FR-003 byte-identity. See `contracts/cli-flag.md` C2 + C5.
cdx_anno!(c153_cdx, "waybill:binary-scan-suppressed",                document);

// Milestone 670 T012 PR-3: C154 per-component PEP 508 direct-URL source
// metadata annotation. JSON-stringified object with `{url, kind,
// resolved_rev}` shape matching pip's PEP 610 `direct_url.json`.
// Emitted on requirements-line entries recognized as `pkg @ URL` shape
// OR bare-URL entries (`git+.../@rev`).
cdx_anno!(c154_cdx, "waybill:direct-url-source",                     component);

// Milestone 670 T013 PR-3: C155 per-component FR-005a lifecycle-scope
// classification for requirements*.txt files. Closed enum value: `dev`
// / `test` / `docs` / `ci`. Emitted iff the source file classified as
// Optional-scope; absent on Main-scope files (bare requirements.txt at
// project-standard locations).
cdx_anno!(c155_cdx, "waybill:python-req-file-scope",                 component);

// Milestone 671 T010/T011: C156 doc-scope file-inventory-source-shapes
// activation annotation. JSON-stringified object with
// `{mode: "source-tree", restriction: <sorted-lex-array-or-null>}` shape
// per data-model.md §"C156". Emitted iff `--file-inventory=source-tree`
// is active. Absent on the default (`orphan`) path per FR-007
// byte-identity.
cdx_anno!(c156_cdx, "waybill:file-inventory-source-shapes-active",    document);

// Milestone 674 (feature 674-uv-lock-reader): C157 per-component
// python-lockfile-format annotation identifying the source-format
// for downstream consumers. v1 value: "uv".
cdx_anno!(c157_cdx, "waybill:python-lockfile-format",                 component);
cdx_anno!(c158_cdx, "waybill:enrichment-degraded",                  document);
cdx_anno!(c159_cdx, "waybill:unresolved-declared-dep-count",         document);
cdx_anno!(c160_cdx, "waybill:component-kind",                        component);
cdx_anno!(c164_cdx, "waybill:pants-resolve-namespace",                        component);
cdx_anno!(c165_cdx, "waybill:nix-nar-hash",     component);
cdx_anno!(c166_cdx, "waybill:nix-original-ref", component);
cdx_anno!(c167_cdx, "waybill:nix-original-pin-state", component);
cdx_anno!(c169_cdx, "waybill:nixpkgs-resolved-via", component);
cdx_anno!(c170_cdx, "waybill:haskell-version-unresolved-reason", component);
cdx_anno!(c171_cdx, "waybill:nixpkgs-candidate-compilers", component);
cdx_anno!(c172_cdx, "waybill:nixpkgs-version-disagreement", component);
cdx_anno!(c173_cdx, "waybill:nixpkgs-haskell-degraded", document);
cdx_anno!(c174_cdx, "waybill:nixpkgs-haskell-resolution", document);
cdx_anno!(c175_cdx, "waybill:nixpkgs-component-origin", component);
cdx_anno!(c176_cdx, "waybill:nixpkgs-haskell-closure", document);
cdx_anno!(c178_cdx, "waybill:nix-eval-tier", document);
cdx_anno!(c179_cdx, "waybill:nix-eval-system", document);
cdx_anno!(c180_cdx, "waybill:nix-eval-degraded", document);
cdx_anno!(c177_cdx, "waybill:nix-eval-superseded-version", component);
cdx_anno!(c181_cdx, "waybill:nix-eval-origin", component);
cdx_anno!(c182_cdx, "waybill:closure-role", component);
// C206 (m1282) — which of four kinds a `pname`-less closure member is.
cdx_anno!(c206_cdx, "waybill:closure-member-role", component);

// C207 (m1366, #1365) — the derived-identity disclosure. A component property
// since #1442: m1366 wrote it as an extension key on
// `evidence.identity[].methods[]`, which CycloneDX 1.6 closes to `technique`,
// `confidence` and `value`, so every confirmed component made the document
// schema-invalid. The derived PURL itself is still `identity[].concludedValue`.
cdx_anno!(c207_cdx, "waybill:closure-ecosystem-identity", component);

cdx_anno!(
    c208_cdx,
    "waybill:closure-ecosystem-identity-outcome",
    document
);
cdx_anno!(c209_cdx, "waybill:cpe-coverage", document);
cdx_anno!(c210_cdx, "waybill:closure-graph-admission", document);
cdx_anno!(c211_cdx, "waybill:closure-admission", component);
cdx_anno!(c212_cdx, "waybill:cpe-provenance", component);
// Milestone 1378 (#1396): C213–C215 — closure binary contents.
cdx_anno!(c213_cdx, "waybill:nix-closure-contents", document);
cdx_anno!(c214_cdx, "waybill:closure-contents", component);
cdx_anno!(c215_cdx, "waybill:closure-binary-identity", component);
// Milestone 1423 (#1423): C216 — how the closure scope marks were decided.
cdx_anno!(c216_cdx, "waybill:closure-scope-method", document);
// Milestone 1283 (#1283): C217 — the Nix evaluation policy.
cdx_anno!(c217_cdx, "waybill:nix-evaluation-policy", document);
// Milestone 966 (#966): C218 — the compiler release a boot library's version
// came from; C219 — which GHCs the closure named and whether the table has each.
cdx_anno!(c218_cdx, "waybill:boot-library-compiler", component);
cdx_anno!(c219_cdx, "waybill:ghc-boot-libraries", document);
cdx_anno!(c183_cdx, "waybill:patch-evidence-grade", document);
cdx_anno!(c184_cdx, "waybill:nix-closure", document);
// Milestone 1278 (#1348): C204 -- what the closure reader did not consult.
cdx_anno!(c204_cdx, "waybill:nix-closure-read", document);
cdx_anno!(c205_cdx, "waybill:closure-unclassified-refs", component);
cdx_anno!(c190_cdx, "waybill:nix-closure-degraded", document);
cdx_anno!(c186_cdx, "waybill:nixpkgs-declaration", component);
cdx_anno!(c187_cdx, "waybill:nixpkgs-accepted-insecure", document);
cdx_anno!(c188_cdx, "waybill:nixpkgs-security", document);
cdx_anno!(c189_cdx, "waybill:nixpkgs-declaration-grade", document);
cdx_anno!(c191_cdx, "waybill:deps-dev-outcome", component);
cdx_anno!(c192_cdx, "waybill:deps-dev-outcomes", document);
cdx_anno!(c193_cdx, "waybill:vex-claims-omitted", document);
cdx_anno!(c220_cdx, "waybill:vex-claims-unscoped", document);
// Milestone 1046 (#1046): C221 — a merged twin built outside its declared range.
cdx_anno!(c221_cdx, "waybill:requirement-unsatisfied", component);
// Spec 1530 (#1515): C222 — git-submodule coverage, document scope.
cdx_anno!(c222_cdx, "waybill:git-submodule-coverage", document);
// #1524: C223 — binaries a directory scan skipped as test inputs.
cdx_anno!(c223_cdx, "waybill:binary-scan-skipped-test-inputs", document);
// Spec 1531 (#1531): C224 — private-only pkg-config requirements; C225 —
// installed-library coverage, document scope.
cdx_anno!(c224_cdx, "waybill:pkg-config-private-requires", component);
cdx_anno!(c225_cdx, "waybill:installed-library-coverage", document);
// Spec 1533 (#1564): C226 — test-scope coverage, document scope.
cdx_anno!(c226_cdx, "waybill:test-scope-coverage", document);
// Spec 1534 (#1532): C227 — evidence files attributed through embedded paths.
cdx_anno!(c227_cdx, "waybill:embedded-path-binaries", component);
// Spec 1534 (#1532): C228 — bundled trees named by embedded paths, document scope.
cdx_anno!(c228_cdx, "waybill:bundled-source-trees", document);
// Spec 1535 (#1565): C229 — declared CMake downloads, document scope.
cdx_anno!(c229_cdx, "waybill:declared-downloads", document);
// Spec 1536 (#1567): C230 — binaries a Python package owns, document scope.
cdx_anno!(c230_cdx, "waybill:python-owned-binaries", document);
// Spec 1538 (#1516, #1519).
cdx_anno!(c231_cdx, "waybill:cmake-fetch-coverage", document);
cdx_anno!(c232_cdx, "waybill:cmake-fetch-conditions", component);
cdx_anno!(c233_cdx, "waybill:superseded-declarations", component);
cdx_anno!(c234_cdx, "waybill:cmake-fetch-wrapper", component);
// Spec 1543 (#1602): C235 — the conditions a vendored library is linked under.
cdx_anno!(c235_cdx, "waybill:cmake-link-conditions", component);
// Spec 1614 (#1591, #1605): C236 — the conditions a package search is made under;
// C237 — package-search accounting.
cdx_anno!(c236_cdx, "waybill:cmake-find-conditions", component);
cdx_anno!(c237_cdx, "waybill:cmake-find-coverage", document);
// Spec 1618 (#1616): C238 — an in-tree CMake project's unresolved VERSION
// expression; C239 — not reached from the root build; C240 — vendored;
// C241 — the vendored signals that hold.
cdx_anno!(c238_cdx, "waybill:declared-version-expression", component);
cdx_anno!(c239_cdx, "waybill:cmake-build-reach", component);
cdx_anno!(c240_cdx, "waybill:vendored", component);
cdx_anno!(c241_cdx, "waybill:vendored-signals", component);

// C242 — `waybill:fingerprint-also-matched` (spec 1639 FR-007): the other
// libraries whose symbol fingerprints matched the same binary, a sorted array.
cdx_anno!(c242_cdx, "waybill:fingerprint-also-matched", component);
// Spec 1651: C243 — a relabelled component's tier before `sbom edit --retier`.
cdx_anno!(c243_cdx, "waybill:retiered-from", component);
// Spec 1652: C244 — what `--project-discovery` dropped.
cdx_anno!(c244_cdx, "waybill:project-discovery-dropped", document);
cdx_anno!(c245_cdx, "waybill:cmake-build-settlement", component);
cdx_anno!(c246_cdx, "waybill:cmake-build-tree-coverage", document);
// Spec 1653: C247 — where a boot library's dependency edges came from.
cdx_anno!(c247_cdx, "waybill:boot-library-dependencies", component);
// Spec 1664: C248 — a Haskell package Nix admitted as a project member.
cdx_anno!(c248_cdx, "waybill:membership-source", component);
cdx_anno!(c249_cdx, "waybill:compiler-advisory-identity", document);
// Spec 1682: C250 — a component that is GPU device code; C251 — device
// code a host binary embeds.
cdx_anno!(c250_cdx, "waybill:device-code", component);
cdx_anno!(c251_cdx, "waybill:embedded-device-code", component);
// Spec 1683 (#1530): archives not descended into, with their reasons.
cdx_anno!(c252_cdx, "waybill:archives-not-opened", document);
// Spec 1685 (#1527): C253 — a record renamed after the library its file is.
cdx_anno!(c253_cdx, "waybill:record-declared-name", component);
// Spec 1687 (#1819): C254 — a bundled tree's directory, when an alias renamed it.
cdx_anno!(c254_cdx, "waybill:bundled-tree-directory", component);
// Spec 1705 (#1541, #1820): C257, C258, C259.
cdx_anno!(c257_cdx, "waybill:therock-submodule", component);
cdx_anno!(c258_cdx, "waybill:therock-release", component);
cdx_anno!(c259_cdx, "waybill:bundled-candidate", component);
cdx_anno!(c260_cdx, "waybill:soname-resolution", component);
cdx_anno!(c261_cdx, "waybill:cmake-version-included-by", component);
cdx_anno!(c255_cdx, "waybill:cataloger-failures", document);
cdx_anno!(c256_cdx, "waybill:catalogers-selected", document);
cdx_anno!(c262_cdx, "waybill:profile", document);

/// Spec 1713: C263's paths. CycloneDX carries them natively, as the `url`
/// of each declared licence read from a licence file (percent-encoded by
/// `generate::bsi::iri_path`), so they are decoded and compared with the
/// SPDX formats' `waybill:licence-files` annotation values.
pub(super) fn c263_cdx(doc: &Value) -> BTreeSet<String> {
    fn decode(s: &str) -> String {
        let b = s.as_bytes();
        let mut out = Vec::with_capacity(b.len());
        let mut i = 0;
        while i < b.len() {
            if b[i] == b'%' && i + 2 < b.len() {
                let hex = |c: u8| (c as char).to_digit(16);
                if let (Some(h), Some(l)) = (hex(b[i + 1]), hex(b[i + 2])) {
                    out.push((h * 16 + l) as u8);
                    i += 3;
                    continue;
                }
            }
            out.push(b[i]);
            i += 1;
        }
        String::from_utf8_lossy(&out).into_owned()
    }
    walk_cdx_components_and_main_module(doc)
        .iter()
        .flat_map(|c| c.get("licenses").and_then(|l| l.as_array()).into_iter().flatten())
        .filter_map(|l| l.get("license"))
        .filter(|l| l.get("acknowledgement").and_then(|a| a.as_str()) == Some("declared"))
        .filter_map(|l| l.get("url").and_then(|u| u.as_str()))
        .map(|u| serde_json::to_string(&Value::String(decode(u))).unwrap_or_default())
        .collect()
}
cdx_anno!(c264_cdx, "waybill:licence-coverage", document);
cdx_anno!(c265_cdx, "waybill:arch-source", component);
cdx_anno!(c266_cdx, "waybill:assembly-cultures", component);
cdx_anno!(c267_cdx, "waybill:assembly-version-file", component);
cdx_anno!(c268_cdx, "waybill:assembly-version-informational", component);
cdx_anno!(c269_cdx, "waybill:assembly-version-runtime", component);
cdx_anno!(c270_cdx, "waybill:cabal-build-tool-executable", component);
cdx_anno!(c271_cdx, "waybill:cargo-auditable-kind", component);
cdx_anno!(c272_cdx, "waybill:cargo-auditable-source", component);
cdx_anno!(c273_cdx, "waybill:cargo-vcs-source-url", component);
cdx_anno!(c274_cdx, "waybill:composer-type", component);
cdx_anno!(c275_cdx, "waybill:copyright", component);
cdx_anno!(c276_cdx, "waybill:declared-as", component);
cdx_anno!(c277_cdx, "waybill:declared-hashes", component);
cdx_anno!(c278_cdx, "waybill:declared-version", component);
cdx_anno!(c279_cdx, "waybill:description", component);
cdx_anno!(c280_cdx, "waybill:dotnet-runtime-target", component);
cdx_anno!(c281_cdx, "waybill:elixir-extraction-mode", component);
cdx_anno!(c282_cdx, "waybill:erlang-app-dep-kind", component);
/// C283 `waybill:fingerprint-symbols-matched`: since spec 1966 (FR-005) not a
/// CycloneDX property. The counts are in the purl identity entry's
/// `binary-analysis` method value, `defines M of the T symbols in …`; read
/// back as `M/T`, the SPDX annotations' value.
pub(super) fn c283_cdx(doc: &Value) -> BTreeSet<String> {
    walk_cdx_components_and_main_module(doc)
        .iter()
        .flat_map(|c| c.pointer("/evidence/identity").and_then(|i| i.as_array()).into_iter().flatten())
        .filter(|i| i.get("field").and_then(|f| f.as_str()) == Some("purl"))
        .flat_map(|i| i.get("methods").and_then(|m| m.as_array()).into_iter().flatten())
        .filter(|m| m.get("technique").and_then(|t| t.as_str()) == Some("binary-analysis"))
        .filter_map(|m| m.get("value")?.as_str())
        .filter_map(|v| {
            let rest = v.strip_prefix("defines ")?;
            let (matched, rest) = rest.split_once(" of the ")?;
            let (total, _) = rest.split_once(" symbols in the ")?;
            Some(format!("{matched}/{total}"))
        })
        .map(|v| serde_json::to_string(&Value::String(v)).unwrap_or_default())
        .collect()
}
cdx_anno!(c284_cdx, "waybill:ghc-stdlib", component);
cdx_anno!(c285_cdx, "waybill:gradle-configurations", component);
cdx_anno!(c286_cdx, "waybill:helm-lock-authoritative", component);
cdx_anno!(c287_cdx, "waybill:image-name", component);
cdx_anno!(c288_cdx, "waybill:image-presence", component);
cdx_anno!(c289_cdx, "waybill:image-ref-raw", component);
cdx_anno!(c290_cdx, "waybill:image-ref-unresolved", component);
cdx_anno!(c291_cdx, "waybill:in-umbrella", component);
cdx_anno!(c292_cdx, "waybill:ipk-file-list", component);
cdx_anno!(c293_cdx, "waybill:layer-name", component);
cdx_anno!(c294_cdx, "waybill:license-source", component);
cdx_anno!(c295_cdx, "waybill:license-text-sha256", component);
cdx_anno!(c296_cdx, "waybill:lockfile-orphan", component);
cdx_anno!(c297_cdx, "waybill:opkg-status-fallback", component);
cdx_anno!(c298_cdx, "waybill:otp-stdlib", component);
cdx_anno!(c299_cdx, "waybill:path", component);
cdx_anno!(c300_cdx, "waybill:pypi-source-url", component);
cdx_anno!(c301_cdx, "waybill:requires-python", component);
cdx_anno!(c302_cdx, "waybill:resolve-classification-source", component);
cdx_anno!(c303_cdx, "waybill:scala-version-source", component);
cdx_anno!(c304_cdx, "waybill:scanner-discovered-copyright", component);
cdx_anno!(c305_cdx, "waybill:scanner-discovered-description", component);
cdx_anno!(c306_cdx, "waybill:scanner-discovered-licenses", component);
cdx_anno!(c307_cdx, "waybill:scanner-discovered-name", component);
cdx_anno!(c308_cdx, "waybill:scanner-discovered-supplier", component);
cdx_anno!(c309_cdx, "waybill:sdk-name", component);
cdx_anno!(c310_cdx, "waybill:service-endpoints", component);
cdx_anno!(c311_cdx, "waybill:source-file", component);
cdx_anno!(c312_cdx, "waybill:source-files-nested-url", component);
cdx_anno!(c313_cdx, "waybill:source-manifests", component);
cdx_anno!(c314_cdx, "waybill:source-revision", component);
cdx_anno!(c315_cdx, "waybill:stackage-resolver", component);
cdx_anno!(c316_cdx, "waybill:subspec", component);
cdx_anno!(c317_cdx, "waybill:supplement-licenses", component);
cdx_anno!(c318_cdx, "waybill:synthesized-from", component);
cdx_anno!(c319_cdx, "waybill:umbrella-root", component);
cdx_anno!(c320_cdx, "waybill:vcs-declared-ref", component);
cdx_anno!(c321_cdx, "waybill:vcs-ref", component);
cdx_anno!(c322_cdx, "waybill:version-constraint", component);
cdx_anno!(c323_cdx, "waybill:version-status", component);
cdx_anno!(c324_cdx, "waybill:yocto-layer-version-missing", component);
cdx_anno!(c325_cdx, "waybill:imported-by", component);
cdx_anno!(c326_cdx, "waybill:imported-documents", document);
// Spec 1975 (#2035): what a recorded writer changed under the scan root.
cdx_anno!(c337_cdx, "waybill:scan-root-writes", document);
cdx_anno!(c338_cdx, "waybill:cargo-build-configurations", document);
cdx_anno!(c339_cdx, "waybill:source-checkout", document);
cdx_anno!(c340_cdx, "waybill:host-cache-facts", component);
cdx_anno!(c341_cdx, "waybill:unnamed-declarations", document);
cdx_anno!(c342_cdx, "waybill:template-manifests", document);
cdx_anno!(c343_cdx, "waybill:licence-disagreement", component);
cdx_anno!(c344_cdx, "waybill:vcpkg-port-version", component);
cdx_anno!(c345_cdx, "waybill:management-source", component);
cdx_anno!(c346_cdx, "waybill:gem-platforms", component);
cdx_anno!(c327_cdx, "waybill:imported-relationships", document);
cdx_anno!(c328_cdx, "waybill:imported-relationships-dropped", document);
cdx_anno!(c331_cdx, "waybill:crypto-coverage", document);
// Spec 1962: C332, the identity data the scan used.
cdx_anno!(c332_cdx, "waybill:identity-corpus", document);

// Spec 1966: C335, a versionless symbol identification's version range.
cdx_anno!(c335_cdx, "waybill:version-range", component);

/// Spec 1969 (C336): CycloneDX carries the `Name:` lines natively, as the
/// `manifest-analysis` identity method's `value` (`Name: <name> (<file>)`,
/// joined with `; `). Read back into the SPDX annotation's array, compared
/// element by element as the annotation's values are.
pub(super) fn c336_cdx(doc: &Value) -> BTreeSet<String> {
    walk_cdx_components_and_main_module(doc)
        .iter()
        .flat_map(|c| c.pointer("/evidence/identity").and_then(|i| i.as_array()).into_iter().flatten())
        .filter(|i| i.get("field").and_then(|f| f.as_str()) == Some("purl"))
        .flat_map(|i| i.get("methods").and_then(|m| m.as_array()).into_iter().flatten())
        .filter(|m| m.get("technique").and_then(|t| t.as_str()) == Some("manifest-analysis"))
        .filter_map(|m| m.get("value")?.as_str())
        .flat_map(|v| {
            let items: Vec<Value> = v
                .split("; ")
                .filter_map(|entry| {
                    let (name, file) = entry.strip_prefix("Name: ")?.rsplit_once(" (")?;
                    Some(serde_json::json!({ "file": file.strip_suffix(')')?, "name": name }))
                })
                .collect();
            super::common::canonicalize_atomic_values(&Value::Array(items))
        })
        .collect()
}

/// Spec 1962: C333's sources. CycloneDX carries them natively: each
/// component's `evidence.identity[].tools` refers to a `data` component in
/// `metadata.tools.components`, whose version is the source
/// (`local:<12-hex>`). Compared with the SPDX formats' annotation values.
pub(super) fn c333_cdx(doc: &Value) -> BTreeSet<String> {
    let tools: std::collections::BTreeMap<&str, &str> = doc
        .pointer("/metadata/tools/components")
        .and_then(|t| t.as_array())
        .into_iter()
        .flatten()
        .filter_map(|t| Some((t.get("bom-ref")?.as_str()?, t.get("version")?.as_str()?)))
        .collect();
    walk_cdx_components_and_main_module(doc)
        .iter()
        .flat_map(|c| c.pointer("/evidence/identity").and_then(|i| i.as_array()).into_iter().flatten())
        .flat_map(|i| i.get("tools").and_then(|t| t.as_array()).into_iter().flatten())
        .filter_map(|r| tools.get(r.as_str()?))
        .map(|v| serde_json::to_string(&Value::String((*v).to_string())).unwrap_or_default())
        .collect()
}
cdx_anno!(c194_cdx_raw, "waybill:derivation", document);
cdx_anno!(c195_cdx, "waybill:go-mod-why", document);
cdx_anno!(c196_cdx, "waybill:go-mod-why-reason", document);
// Milestone 1156 (#1216 population 1): C197 per-component version-absence
// marker. Emitted only on Pants resolve anchors.
cdx_anno!(c197_cdx, "waybill:version-absence", component);
// #1248: C198 source package. CycloneDX has no second-identifier slot
// (`component.purl` is single-valued and the externalReference types
// are all URL-shaped), so unlike both SPDX versions it keeps the
// property. The capability asymmetry runs the opposite way to C185's.
cdx_anno!(c198_cdx, "waybill:source-package", component);
cdx_anno!(c199_cdx, "waybill:cargo-activation-evidence", component);

/// C194 — compared by projection only (milestone 1071).
pub(super) fn c194_cdx(doc: &Value) -> BTreeSet<String> {
    super::common::derivation_projections(c194_cdx_raw(doc))
}

/// C185 — the patches a closure member applies.
///
/// The one row in the catalogue whose CycloneDX side is a **native field**
/// rather than a property: CDX has `pedigree.patches[]` and both SPDX
/// versions have no equivalent, so they carry the annotation instead. The
/// extractor reads the native array back into the same string the SPDX side
/// stores, which is why the row can still be `SymmetricEqual`.
///
/// This is compensation for a real capability difference between the
/// formats, not for an accidental difference in how waybill spells one
/// thing. Both sides are rendered from a single stored value at emission —
/// see `cyclonedx::pedigree::from_annotation`.
pub(super) fn c185_cdx(doc: &Value) -> BTreeSet<String> {
    walk_cdx_components_and_main_module(doc)
        .iter()
        .filter_map(|c| c.get("pedigree").and_then(|p| p.get("patches")))
        .filter_map(|patches| patches.as_array())
        .flatten()
        // One entry per patch, not one per component: the SPDX side stores
        // the array in an annotation and `decode_envelope` unpacks arrays
        // element-wise, so returning the whole array as a single string
        // here would disagree in cardinality on any document that actually
        // carries patches. The fixture-driven gate would not have caught
        // that — it holds no closure data, so both sides read empty and
        // compare equal.
        .map(|patch| patch.to_string())
        .collect()
}
cdx_anno!(c161_cdx, "waybill:resolve-ownership",                     document);
cdx_anno!(c163_cdx, "waybill:document-resolve",                     document);
cdx_anno!(c162_cdx, "waybill:cabal-entries-skipped",                 document);
// Milestone 1273 (#1278): C200 doc-scope hpack read outcome.
cdx_anno!(c200_cdx, "waybill:hpack-read-outcome",                 document);

// C201 — milestone 1275: what the closure-identity pass concluded.
cdx_anno!(c201_cdx, "waybill:closure-identity", component);

// C202 — milestone 1276: the scope-exemption record.
cdx_anno!(c202_cdx, "waybill:scope-exemptions", document);

// C203 — milestone 1277: which analysis concluded the component is not
// in the artifact. Per-component, unlike C202.
cdx_anno!(c203_cdx, "waybill:scope-classification-source", component);

// Milestone 162 (closes #496): C113/C114 per-component Ruby built-in
// gem synthetic-component annotations.
cdx_anno!(c113_cdx, "waybill:synthetic-built-in",               component);
cdx_anno!(c114_cdx, "waybill:built-in-requirement",             component);

// Milestone 163 (closes #498): C115 per-component npm workspace-peer
// unresolved-declared-dep annotation. When a workspace-peer
// `package.json` declares a dep that couldn't be cross-resolved against
// the union of Tier A lockfile entries in the scan, the peer's main-
// module component carries a `waybill:unresolved-declared-dep`
// annotation naming the dep (bare string when 1; JSON array when ≥2).
// Preserves the "declared but unresolvable" auditor signal per
// Constitution Principle X while eliminating phantom empty-version
// PURLs from consumer graph-traversal paths (Principle IX).
cdx_anno!(c115_cdx, "waybill:unresolved-declared-dep",          component);
// Milestone 169 (closes #500 Q2): C116 per-source-component
// `waybill:dep-alternative-alternates` annotation records
// second-and-later alternates in a Debian/opkg `Depends: pkg-a | pkg-b`
// alt-list. The reader picks the first alternative as the edge; the
// annotation preserves the fallback set. JSON-object value keyed by
// first-alt name. See `control_file::parse_depends_field_with_alternatives`.
cdx_anno!(c116_cdx, "waybill:dep-alternative-alternates",       component);
// Milestone 172: C117 document-scope
// `waybill:go-transitive-fallback-count` annotation. Non-negative
// integer count of Go modules whose FINAL resolution step was m091
// step-5 (go.sum flat fallback). Companion to C108 (per-component)
// and C110 (doc-scope coverage verdict). Emitted with value "0" on
// healthy Go scans per Q1 clarification; absent when no Go scan
// happened.
cdx_anno!(c117_cdx, "waybill:go-transitive-fallback-count",     document);
// Milestone 173: C118 + C119 document-scope Go cache-warming
// annotations. C118 unconditional per Go-present scan; C119
// conditional on at least one workspace failure.
cdx_anno!(c118_cdx, "waybill:go-cache-warming-mode",            document);
cdx_anno!(c119_cdx, "waybill:go-cache-warming-failed",          document);
// Milestone 176: C120 per-component workspace-member annotation.
// Emitted for every component whose evidence.source_file_paths
// yields a derivable workspace root via
// scan_fs::workspace_root::derive_workspace_root (FR-001). Absent
// for file-tier / unattributed components (FR-002).
cdx_anno!(c120_cdx, "waybill:workspace-member",                 component);
// Milestone 176: C121 document-scope workspaces-detected
// aggregate. Value equals the union of every C120 value across
// components, alphabetically sorted (FR-003 + FR-012). Absent
// when zero workspaces are detected.
cdx_anno!(c121_cdx, "waybill:workspaces-detected",              document);

// C122 — `waybill:optional-derivation` (milestone 179). Records
// which ecosystem-reader mechanism populated the
// `LifecycleScope::Optional` classification (`cargo-optional-true`,
// `npm-optional-dependencies`, `pip-optional-dependencies`,
// `maven-optional-element`, `gradle-compile-only`,
// `erlang-optional-applications`). KEEP-BOTH polarity per m178:
// the native SPDX 2.3 `OPTIONAL_DEPENDENCY_OF` relationship type is
// the primary signal; this annotation carries derivation source
// that the standard doesn't natively express (Principle V carve-out).
cdx_anno!(c122_cdx, "waybill:optional-derivation",              component);

// ============================================================
// Section D — Evidence (D1, D2 — CDX-native shape)
// ============================================================

// CDX shape is different (native evidence model under
// `component.evidence`) — use a custom CDX extractor that
// serializes the array verbatim.
pub(super) fn d1_cdx(doc: &Value) -> BTreeSet<String> {
    // Spec 1992: main-module-inclusive, as D2 is (milestone 133): the SPDX
    // side counts the subject's Package, which CycloneDX keeps in
    // `metadata.component`. A document whose subject alone carries
    // identity evidence read as a gap.
    walk_cdx_components_and_main_module(doc)
        .iter()
        .filter_map(|c| {
            let id = c.get("evidence")?.get("identity")?;
            // Match the SPDX-side serialized shape: an array of
            // {technique, confidence}. CDX has the array under
            // evidence.identity.
            serde_json::to_string(id).ok()
        })
        .collect()
}
// Walk every CDX `evidence.occurrences[]` element and normalize it to
// the same flat-key shape the SPDX 2.3/3 D2 extractors produce so the
// `Directionality::SymmetricEqual` assertion at row D2 holds across
// formats. The CDX-spec occurrence shape is
// `{location, additionalContext: '{"sha256":"...","md5":"...",...}'}`
// (additionalContext is a JSON-encoded string carrying scanner-specific
// fields); the SPDX-annotation shape is the flat
// `{location, sha256, md5?, ...}`. We lift the additionalContext keys
// to the top level, drop any non-canonical CDX wrapping, and re-
// stringify each occurrence individually — yielding ONE entry per
// occurrence, identical to the SPDX side. Milestone 133 US2.3.
pub(super) fn d2_cdx(doc: &Value) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    // Use the main-module-inclusive walker so the CDX
    // `metadata.component` (which carries main-module-tagged components
    // in CDX) is compared against the SPDX 2.3/3 main-module Package
    // (which lives in the regular `packages[]` array). Without this,
    // the language-ecosystem main-module's go.mod / Cargo.lock /
    // pom.xml occurrence is asymmetrically present on the SPDX side
    // only. Milestone 133 US2.3.
    for component in walk_cdx_components_and_main_module(doc) {
        // Spec 1961: a cryptographic asset's occurrences are C329's.
        if component.get("type").and_then(|t| t.as_str()) == Some("cryptographic-asset") {
            continue;
        }
        let Some(occurrences) = component
            .get("evidence")
            .and_then(|e| e.get("occurrences"))
            .and_then(|v| v.as_array())
        else {
            continue;
        };
        for occ in occurrences {
            let Some(obj) = occ.as_object() else {
                continue;
            };
            let mut normalized = serde_json::Map::new();
            if let Some(loc) = obj.get("location") {
                normalized.insert("location".to_string(), loc.clone());
            }
            // additionalContext is a JSON-encoded string per CDX 1.6.
            // Decode and merge its keys into the flat shape.
            if let Some(ctx_str) = obj.get("additionalContext").and_then(|v| v.as_str()) {
                if let Ok(serde_json::Value::Object(ctx)) = serde_json::from_str(ctx_str) {
                    for (k, v) in ctx {
                        normalized.insert(k, v);
                    }
                }
            }
            // Sort keys deterministically by re-emitting through a
            // BTreeMap (serde_json::Map preserves insertion order).
            let sorted: std::collections::BTreeMap<String, Value> = normalized.into_iter().collect();
            if let Ok(s) = serde_json::to_string(&sorted) {
                out.insert(s);
            }
        }
    }
    out
}

// ============================================================
// Section E — Compositions (E1)
// ============================================================

// E1 compositions — document-level. CDX has /compositions[] with
// every aggregate (`complete`, `incomplete_first_party_only`,
// etc.); SPDX 2.3 + 3 emit a `compositions` annotation only when
// at least one *complete* ecosystem claim is present (the SPDX
// annotation collapses to `{complete_ecosystems: [...]}`, which
// is empty for incomplete-only scans). For PresenceOnly parity,
// the CDX side reports presence only when CDX has at least one
// `aggregate == "complete"` entry — matching the SPDX semantics
// and avoiding false-positive failures on incomplete-only
// fixtures (e.g., rpm/bdb-only).
pub(super) fn e1_cdx(doc: &Value) -> BTreeSet<String> {
    let Some(comps) = doc.get("compositions").and_then(|v| v.as_array()) else {
        return BTreeSet::new();
    };
    let any_complete = comps
        .iter()
        .any(|c| c.get("aggregate").and_then(|v| v.as_str()) == Some("complete"));
    if any_complete {
        serde_json::to_string(comps).into_iter().collect()
    } else {
        BTreeSet::new()
    }
}

// ============================================================
// Section F — VEX (F1)
// ============================================================

/// Presence, as a parity extractor sees one document and the statements live
/// in the sidecar. Since spec 2018 (#1921) `sbom scan` writes them only there,
/// and the document references it with an `exploitability-statement`
/// external reference, under the condition SPDX writes its own reference. A
/// non-empty `vulnerabilities[]` (a document `sbom enrich` wrote, or one from
/// before spec 2018) also counts.
pub(super) fn f1_cdx(doc: &Value) -> BTreeSet<String> {
    let references = doc
        .get("externalReferences")
        .and_then(|v| v.as_array())
        .is_some_and(|arr| {
            arr.iter().any(|r| {
                r.get("type").and_then(|v| v.as_str())
                    == Some("exploitability-statement")
            })
        });
    let carries = doc
        .get("vulnerabilities")
        .and_then(|v| v.as_array())
        .is_some_and(|arr| !arr.is_empty());
    if references || carries {
        BTreeSet::from([super::VEX_PRESENT.to_string()])
    } else {
        BTreeSet::new()
    }
}

// ============================================================
// Section G — Document envelope (G1 tool name)
// ============================================================

/// The tools that wrote the document. A `data` component names data a tool
/// used (spec 1962's identity corpus, C332), which the SPDX formats'
/// creators do not list.
pub(super) fn g1_cdx(doc: &Value) -> BTreeSet<String> {
    doc.get("metadata")
        .and_then(|m| m.get("tools"))
        .and_then(|t| t.get("components"))
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter(|c| c.get("type").and_then(|t| t.as_str()) != Some("data"))
                .filter_map(|c| c.get("name").and_then(|v| v.as_str()).map(String::from))
                .collect()
        })
        .unwrap_or_default()
}

/// Spec 1989 (G5, research R7): the operator's `Person` and `Organization`
/// creators, `Type:name <email>`. waybill's own author entry (`waybill`) is
/// not one. A URL is not compared: SPDX 2.3 has no slot for it.
pub(super) fn g5_cdx(doc: &Value) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let Some(md) = doc.get("metadata") else { return out };
    for a in md.get("authors").and_then(Value::as_array).into_iter().flatten() {
        let Some(name) = a.get("name").and_then(Value::as_str) else { continue };
        if name != "waybill" {
            out.insert(g5_shown("Person", name, a.get("email").and_then(Value::as_str)));
        }
    }
    let org = |e: &Value| -> Option<String> {
        let name = e.get("name")?.as_str()?;
        let email = e.get("contact").and_then(Value::as_array).and_then(|c| c.first()).and_then(|c| c.get("email")?.as_str());
        Some(g5_shown("Organization", name, email))
    };
    out.extend(md.get("manufacturer").and_then(org));
    for a in doc.get("annotations").and_then(Value::as_array).into_iter().flatten() {
        if a.get("text").and_then(Value::as_str) == Some("creator") {
            out.extend(a.get("annotator").and_then(|x| x.get("organization")).and_then(org));
        }
    }
    out
}

fn g5_shown(kind: &str, name: &str, email: Option<&str>) -> String {
    match email {
        Some(e) => format!("{kind}:{name} <{e}>"),
        None => format!("{kind}:{name}"),
    }
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;
    use serde_json::json;

    fn doc(from_scope: Option<&str>, to_scope: Option<&str>) -> Value {
        let mut a = json!({"bom-ref": "a", "purl": "pkg:generic/waybill-fixture-a@1"});
        let mut b = json!({"bom-ref": "b", "purl": "pkg:generic/waybill-fixture-b@1"});
        if let Some(s) = from_scope {
            a["scope"] = json!(s);
        }
        if let Some(s) = to_scope {
            b["scope"] = json!(s);
        }
        json!({
            "components": [a, b],
            "dependencies": [{"ref": "a", "dependsOn": ["b"]}, {"ref": "b", "dependsOn": []}],
        })
    }

    const EDGE: &str = "pkg:generic/waybill-fixture-a@1->pkg:generic/waybill-fixture-b@1";

    /// Spec 1654 (#1695, R4a): an edge is typed by its target, as SPDX types
    /// it. A build-only consumer of a runtime library is not a dev edge.
    #[test]
    fn s1654_excluded_source_runtime_target_is_runtime() {
        let d = doc(Some("excluded"), None);
        assert!(cdx_runtime_deps(&d).contains(EDGE), "{:?}", cdx_runtime_deps(&d));
        assert!(cdx_dev_deps(&d).is_empty(), "{:?}", cdx_dev_deps(&d));
    }

    #[test]
    fn s1654_edge_into_excluded_target_is_dev() {
        let d = doc(None, Some("excluded"));
        assert!(cdx_dev_deps(&d).contains(EDGE), "{:?}", cdx_dev_deps(&d));
        assert!(cdx_runtime_deps(&d).is_empty(), "{:?}", cdx_runtime_deps(&d));
    }

    #[test]
    fn s1654_plain_edge_is_runtime() {
        let d = doc(None, None);
        assert!(cdx_runtime_deps(&d).contains(EDGE));
        assert!(cdx_dev_deps(&d).is_empty());
    }
}

// Spec 1994 (#1978): C347, the opkg reader's scan ambiguity.
cdx_anno!(c347_cdx, "waybill:scan-ambiguity", document);
// Spec 2004 (#2077).
cdx_anno!(c348_cdx, "waybill:inputs-without-reader", document);
// Spec 2006 (#2157).
cdx_anno!(c349_cdx, "waybill:marker-excluded-deps", component);
cdx_anno!(c350_cdx, "waybill:version-derivation", component);
