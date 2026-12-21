use serde_json::json;

use waybill_common::resolution::{FileOccurrence, ResolutionEvidence, ResolutionTechnique};

/// Confidence in an identifier derived by the milestone-1366 closure
/// ecosystem identity pass.
///
/// Measured context for the number: on the pinned closure, confirmation
/// accepts 75 of 75 candidates and declines none, so it establishes existence
/// rather than identity. 0.8 says "concluded, on evidence that bounds this
/// short of proof"; 1.0 would say something the measurement does not support.
const DERIVED_IDENTITY_CONFIDENCE: f64 = 0.8;

/// A PURL derived by the milestone-1366 closure ecosystem identity pass.
///
/// Which evidence supported the derivation (C207) is not carried here: it is
/// a `waybill:closure-ecosystem-identity` component property, because
/// CycloneDX 1.6 closes `evidence.identity[].methods[]` to `technique`,
/// `confidence` and `value` (#1442).
#[derive(Debug, Clone, Copy)]
pub struct DerivedIdentity<'a> {
    /// The PURL the pass concluded, e.g. `pkg:pypi/urllib3@2.6.3`.
    pub concluded_value: &'a str,
}

/// Map a `ResolutionEvidence` (plus optional per-file occurrences) to a
/// CycloneDX 1.6 `evidence` object.
///
/// Technique mapping (right-hand side uses CycloneDX 1.6 technique
/// identifiers):
/// - UrlPattern        -> "instrumentation"
/// - HashMatch         -> "hash-comparison"
/// - PackageDatabase   -> "manifest-analysis"  (reads the package db manifest)
/// - FilePathPattern   -> "filename"
/// - HostnameHeuristic -> "other"
///
/// Per-file occurrences (deep-hashed dpkg components) are emitted under
/// `evidence.occurrences[]`. Each occurrence records its location, the
/// SHA-256 we computed at scan time, and — when dpkg's `.md5sums`
/// recorded one — the MD5 it shipped with, packed into
/// `additionalContext` for cross-reference.
///
/// CDX 1.6 notes:
/// - `evidence.identity` is emitted as an ARRAY of identity objects
///   (bom-1.6.schema.json:2091-2107). The single-object form from 1.5
///   is deprecated.
/// - `evidence.identity[].tools` used to carry source connection IDs
///   and deps.dev markers, but CDX 1.6 requires those entries to be
///   bom-refs of items declared elsewhere in the BOM. Neither waybill
///   payload fits that — both are now emitted as component properties
///   via [`evidence_to_properties`] instead.
///
/// Spec 1639 (#1558, #1442): no reader's source mechanism is written into a
/// method object. CycloneDX 1.6 closes `methods[]` items to `technique`,
/// `confidence` and `value`; milestone 105's `waybill-source-mechanism` key
/// was outside the schema. C55 and C56 are component properties.
/// The CycloneDX 1.6 technique for a waybill technique.
fn cdx_technique(t: &ResolutionTechnique) -> &'static str {
    match t {
        ResolutionTechnique::UrlPattern => "instrumentation",
        ResolutionTechnique::HashMatch => "hash-comparison",
        ResolutionTechnique::PackageDatabase => "manifest-analysis",
        ResolutionTechnique::LocalCacheHit => "filename",
        ResolutionTechnique::FilePathPattern => "filename",
        ResolutionTechnique::HostnameHeuristic => "other",
        ResolutionTechnique::BinaryAnalysis => "binary-analysis",
    }
}

pub fn build_evidence(
    evidence: &ResolutionEvidence,
    occurrences: &[FileOccurrence],
    derived_identity: Option<DerivedIdentity<'_>>,
) -> serde_json::Value {
    let technique = cdx_technique(&evidence.technique);

    let mut methods: Vec<serde_json::Value> = vec![json!({
        "technique": technique,
        "confidence": evidence.confidence,
    })];
    // Spec 1646 (#1665): methods absorbed by a merge with a binary match.
    for m in &evidence.also {
        methods.push(json!({
            "technique": cdx_technique(&m.technique),
            "confidence": m.confidence,
        }));
    }

    // Milestone 1366 (#1365) — the derived identifier, natively.
    //
    // `component.evidence.identity[]` is CycloneDX 1.6's own construct for
    // "an identifier was CONCLUDED, by this technique, with this confidence",
    // which is precisely what the nix closure's ecosystem identity pass does,
    // so Constitution Principle V puts the conclusion here.
    //
    // Note this reaches the OPPOSITE conclusion to C201's audit, which
    // rejected the same construct — correctly, because C201 records why an
    // identity was *rejected* and `identity[]` has no slot for that. Here a
    // value was concluded.
    //
    // #1442: the C207 evidence tag is NOT written into the method object. The
    // schema closes it to `technique`, `confidence` and `value`, and `value`
    // means the observed contents of the evidence, not waybill's closed-enum
    // name for its kind. C207 is the `waybill:closure-ecosystem-identity`
    // component property, the same row both SPDX formats carry.
    let identity_obj = match derived_identity {
        None => json!({
            "field": "purl",
            "confidence": evidence.confidence,
            "methods": methods,
        }),
        Some(d) => {
            methods.push(json!({
                "technique": "manifest-analysis",
                "confidence": DERIVED_IDENTITY_CONFIDENCE,
            }));
            json!({
                "field": "purl",
                // Deliberate and documented, not tuned. It states what the
                // check establishes and no more: a published package exists
                // at this name and version. That is necessary and NOT
                // sufficient to prove this derivation is that package, and
                // 1.0 would assert the sufficiency the spec explicitly
                // declines to claim.
                "confidence": DERIVED_IDENTITY_CONFIDENCE,
                "concludedValue": d.concluded_value,
                "methods": methods,
            })
        }
    };

    let mut out = json!({
        "identity": [identity_obj]
    });

    if !occurrences.is_empty() {
        let occ_entries: Vec<serde_json::Value> = occurrences
            .iter()
            .map(|o| {
                let mut ctx = serde_json::Map::new();
                ctx.insert("sha256".to_string(), json!(o.sha256));
                if let Some(ref md5) = o.md5_legacy {
                    ctx.insert("md5".to_string(), json!(md5));
                }
                // Milestone 040 US2: apk-provided per-file SHA-1
                // cross-ref (`Z:` line in the package's stanza).
                // Surfaced for deb-/apk-/rpm-uniform consumers; deb
                // and rpm occurrences leave this field None.
                if let Some(ref sha1) = o.apk_sha1 {
                    ctx.insert("sha1".to_string(), json!(sha1));
                }
                // Milestone 041: rpm-provided per-file digest
                // from the package's FILEDIGESTS tag,
                // algorithm-prefixed (e.g. "sha256:abc...",
                // "md5:def..."). Carried alongside waybill's own
                // `sha256` so consumers can correlate observed
                // bytes against the upstream-claimed digest.
                if let Some(ref rpm_fd) = o.rpm_file_digest {
                    ctx.insert("rpm_filedigest".to_string(), json!(rpm_fd));
                }
                json!({
                    "location": crate::scan_fs::sbom_path::normalize_sbom_path_str(&o.location),
                    "additionalContext": serde_json::to_string(&ctx)
                        .unwrap_or_default(),
                })
            })
            .collect();
        out["occurrences"] = json!(occ_entries);
    }

    out
}

/// Milestone 1377 (FR-008) — the `evidence.identity[]` entry recording where
/// a closure component's CPE came from, per `contracts/wire.md` §3.
///
/// CycloneDX 1.6's own construct for "this identifier was concluded, by this
/// technique, with this confidence" (Principle V). The two confidences are
/// ordinal, declared over curated, and deliberate rather than calibrated, as
/// with milestone 1366's 0.8.
pub fn cpe_identity(
    cpe: &str,
    source: crate::scan_fs::package_db::nix::closure::identifiers::CpeSource,
) -> serde_json::Value {
    let (technique, value, confidence) = source.cdx_method();
    json!({
        "field": "cpe",
        "concludedValue": cpe,
        "confidence": confidence,
        "methods": [ { "technique": technique, "confidence": confidence, "value": value } ],
    })
}

/// Append [`cpe_identity`] to an `evidence` object's `identity[]`, creating
/// either if absent. A no-op for a component with no recorded CPE source.
pub fn append_cpe_identity(
    evidence: &mut serde_json::Value,
    component: &waybill_common::resolution::ResolvedComponent,
) {
    let Some(source) = crate::scan_fs::package_db::nix::closure::identifiers::cpe_source(component)
    else {
        return;
    };
    let Some(cpe) = component.cpes.first() else { return };
    if !evidence.is_object() {
        *evidence = json!({});
    }
    let entry = cpe_identity(cpe.as_str(), source);
    match evidence.get_mut("identity").and_then(|v| v.as_array_mut()) {
        Some(arr) => arr.push(entry),
        None => evidence["identity"] = json!([entry]),
    }
}

/// Spec 1985 (C345, research R6): a version that a parent or BOM outside the
/// scanned tree decided (the host's repository, or deps.dev) is named in
/// CycloneDX's own `evidence.identity[]`: field `version`, method
/// `manifest-analysis`, the source as the method's value. The
/// `waybill:management-source` property carries the same record, and a
/// scope's source, in every format; CycloneDX has no native carrier for that.
pub fn append_management_source(
    evidence: &mut serde_json::Value,
    component: &waybill_common::resolution::ResolvedComponent,
) {
    let Some(raw) = component.extra_annotations.get("waybill:management-source") else {
        return;
    };
    let records: serde_json::Value = match raw {
        serde_json::Value::String(s) => serde_json::from_str(s).unwrap_or(serde_json::Value::Null),
        other => other.clone(),
    };
    // Spec 1986 (research R7): C345 is an array of records, one per source;
    // the version's is the one whose `decided` holds `version`.
    let decides_version = |r: &serde_json::Value| r["decided"].as_array().is_some_and(|d| d.iter().any(|x| x == "version"));
    let Some(record) = records.as_array().and_then(|a| a.iter().find(|r| decides_version(r))) else {
        return;
    };
    let decided_version = decides_version(record);
    let (Some(source), Some(from)) = (record["source"].as_str(), record["from"].as_str()) else {
        return;
    };
    if !decided_version || component.version.is_empty() {
        return;
    }
    if !evidence.is_object() {
        *evidence = json!({});
    }
    let entry = json!({
        "field": "version",
        "concludedValue": component.version,
        "methods": [{"technique": "manifest-analysis", "confidence": 1.0, "value": format!("{source} {from}")}],
    });
    match evidence.get_mut("identity").and_then(|v| v.as_array_mut()) {
        Some(arr) => arr.push(entry),
        None => evidence["identity"] = json!([entry]),
    }
}

/// Spec 1962 (C333, research R10): a component a local source's entry
/// identified lists that source's `data` tool component in its identity
/// evidence. CycloneDX 1.6's `evidence.identity[].tools` holds bom-refs of
/// the tools that determined the identity, which is what the source did.
pub fn append_identity_source(
    evidence: &mut serde_json::Value,
    component: &waybill_common::resolution::ResolvedComponent,
) {
    let Some(source) = component
        .extra_annotations
        .get(crate::scan_fs::binary::identity::record::SOURCE_KEY)
        .and_then(|v| v.as_str())
    else {
        return;
    };
    let tool = json!(crate::scan_fs::binary::identity::record::source_bom_ref(source));
    if let Some(first) = evidence.get_mut("identity").and_then(|v| v.as_array_mut()).and_then(|a| a.first_mut()) {
        match first.get_mut("tools").and_then(|t| t.as_array_mut()) {
            Some(tools) => tools.push(tool),
            None => first["tools"] = json!([tool]),
        }
    }
}

/// Spec 1966 (#1999 slice 3, contract `output.md`): a component the symbols
/// a file defines identified states, natively, what they concluded and on
/// what evidence. The purl identity entry concludes the component's purl
/// (`concludedValue`), and its `binary-analysis` method's `value` (#1442: the
/// observed evidence) names the library, the set and the counts. A banner
/// shares the technique, so its one method gains the value (one method per
/// technique, spec 1646). A no-op without the internal annotation.
/// Spec 1969 (C336): the pkg-config `Name:` lines that decided a component's
/// identity, as the `value` of its `manifest-analysis` identity method:
/// `Name: <name> (<file>)`, joined with `; `, in the annotation's sorted
/// order. Nothing when the component has none, or no such method.
pub fn append_pkg_config_name(evidence: &mut serde_json::Value, component: &waybill_common::resolution::ResolvedComponent) {
    use crate::scan_fs::package_db::installed_lib::resolve::PKG_CONFIG_NAME_KEY;
    let Some(items) = component.extra_annotations.get(PKG_CONFIG_NAME_KEY).and_then(|v| v.as_array()) else {
        return;
    };
    let text = items
        .iter()
        .filter_map(|i| Some(format!("Name: {} ({})", i.get("name")?.as_str()?, i.get("file")?.as_str()?)))
        .collect::<Vec<_>>()
        .join("; ");
    if text.is_empty() {
        return;
    }
    let method = evidence
        .get_mut("identity")
        .and_then(|v| v.as_array_mut())
        .and_then(|a| a.iter_mut().find(|e| e["field"] == "purl"))
        .and_then(|e| e.get_mut("methods"))
        .and_then(|m| m.as_array_mut())
        .and_then(|ms| ms.iter_mut().find(|m| m["technique"] == "manifest-analysis"));
    if let Some(m) = method {
        m["value"] = json!(text);
    }
}

pub fn append_symbol_evidence(
    evidence: &mut serde_json::Value,
    component: &waybill_common::resolution::ResolvedComponent,
) {
    use crate::scan_fs::binary::symbol_match::{SymbolEvidence, SYMBOL_EVIDENCE_KEY};
    let Some(ev) = component
        .extra_annotations
        .get(SYMBOL_EVIDENCE_KEY)
        .and_then(|v| serde_json::from_value::<SymbolEvidence>(v.clone()).ok())
    else {
        return;
    };
    let Some(entry) = evidence
        .get_mut("identity")
        .and_then(|v| v.as_array_mut())
        .and_then(|a| a.iter_mut().find(|e| e["field"] == "purl"))
    else {
        return;
    };
    entry["concludedValue"] = json!(component.purl.as_str());
    let Some(methods) = entry.get_mut("methods").and_then(|m| m.as_array_mut()) else { return };
    match methods.iter_mut().find(|m| m["technique"] == "binary-analysis") {
        Some(m) => m["value"] = json!(ev.text()),
        None => methods.push(json!({
            "technique": "binary-analysis",
            "confidence": crate::scan_fs::SYMBOL_EVIDENCE_CONFIDENCE,
            "value": ev.text(),
        })),
    }
}

/// Serialize `source_connection_ids` and `deps_dev_match` as CDX
/// component properties. These used to live under
/// `evidence.identity.tools` — per CDX 1.6 those entries must be
/// bom-refs to items declared elsewhere in the BOM, but connection IDs
/// (TLS session tokens from the build trace) and deps.dev markers are
/// neither. Properties are the idiomatic home for scanner-specific
/// provenance data.
pub fn evidence_to_properties(
    evidence: &ResolutionEvidence,
) -> Vec<serde_json::Value> {
    let mut out = Vec::new();
    if !evidence.source_connection_ids.is_empty() {
        out.push(json!({
            "name": "waybill:source-connection-ids",
            "value": evidence.source_connection_ids.join(","),
        }));
    }
    if let Some(ref m) = evidence.deps_dev_match {
        out.push(json!({
            "name": "waybill:deps-dev-match",
            "value": format!("{}:{}@{}", m.system, m.name, m.version),
        }));
    }
    out
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;
    use waybill_common::resolution::DepsDevMatch;

    fn make_evidence(technique: ResolutionTechnique, confidence: f64) -> ResolutionEvidence {
        ResolutionEvidence {
            technique,
            confidence,
            source_connection_ids: vec![],
            source_file_paths: vec![],
            deps_dev_match: None,
            also: Vec::new(),
        }
    }

    /// Milestone 1377 T023 — the declared and curated entries, per
    /// `contracts/wire.md` §3.
    #[test]
    fn m1377_cpe_identity_for_a_declared_and_a_curated_cpe() {
        use crate::scan_fs::package_db::nix::closure::identifiers::CpeSource;
        let bash = "cpe:2.3:a:gnu:bash:5.3:9:*:*:*:*:*:*";
        assert_eq!(
            cpe_identity(bash, CpeSource::NixpkgsDeclared),
            json!({
                "field": "cpe", "concludedValue": bash, "confidence": 0.9,
                "methods": [{ "technique": "manifest-analysis", "confidence": 0.9,
                              "value": "nixpkgs meta.identifiers.cpe" }]
            })
        );
        let zlib = "cpe:2.3:a:zlib:zlib:1.3.2:*:*:*:*:*:*:*";
        assert_eq!(
            cpe_identity(zlib, CpeSource::Curated),
            json!({
                "field": "cpe", "concludedValue": zlib, "confidence": 0.7,
                "methods": [{ "technique": "other", "confidence": 0.7,
                              "value": "waybill curated CPE table" }]
            })
        );
    }

    /// Spec 1966 (contract `output.md`): the conclusion and the value, per
    /// component kind; nothing without the internal annotation.
    #[test]
    fn s1966_append_symbol_evidence_by_component_kind() {
        use crate::scan_fs::binary::symbol_match::SYMBOL_EVIDENCE_KEY;
        let ann = json!({"library": "zlib", "file": "libz", "matched": 8, "total": 10});
        let text = "defines 8 of the 10 symbols in the libz set of pkg:generic/zlib";
        let mk = |purl: &str, with: bool| {
            let mut c = crate::generate::graph_completeness::test_support::mk_component(purl);
            if with {
                c.extra_annotations.insert(SYMBOL_EVIDENCE_KEY.to_string(), ann.clone());
            }
            c
        };

        // Symbols only: one binary-analysis method at 0.8.
        let base = || build_evidence(&make_evidence(ResolutionTechnique::BinaryAnalysis, 0.8), &[], None);
        let mut ev = base();
        append_symbol_evidence(&mut ev, &mk("pkg:generic/zlib", true));
        assert_eq!(ev["identity"][0]["concludedValue"], "pkg:generic/zlib");
        assert_eq!(ev["identity"][0]["methods"][0]["value"], text);
        assert_eq!(ev["identity"][0]["methods"].as_array().unwrap().len(), 1);

        // Joined to a record: the binary method beside manifest-analysis.
        let mut joined = make_evidence(ResolutionTechnique::PackageDatabase, 0.85);
        joined.also = vec![waybill_common::resolution::IdentityMethod {
            technique: ResolutionTechnique::BinaryAnalysis,
            confidence: 0.8,
        }];
        let mut ev = build_evidence(&joined, &[], None);
        append_symbol_evidence(&mut ev, &mk("pkg:generic/zlib@1.3", true));
        assert_eq!(ev["identity"][0]["concludedValue"], "pkg:generic/zlib@1.3");
        assert_eq!(ev["identity"][0]["methods"][0]["technique"], "manifest-analysis");
        assert!(ev["identity"][0]["methods"][0].get("value").is_none());
        assert_eq!(ev["identity"][0]["methods"][1]["value"], text);

        // No binary method at all: one is added at the symbols' confidence.
        let mut ev = build_evidence(&make_evidence(ResolutionTechnique::PackageDatabase, 0.85), &[], None);
        append_symbol_evidence(&mut ev, &mk("pkg:generic/zlib@1.3", true));
        assert_eq!(ev["identity"][0]["methods"][1]["technique"], "binary-analysis");
        assert_eq!(ev["identity"][0]["methods"][1]["confidence"], 0.8);

        // Without the annotation: untouched.
        let mut untouched = base();
        append_symbol_evidence(&mut untouched, &mk("pkg:generic/zlib", false));
        assert_eq!(untouched, base());
    }

    /// Milestone 1377 T023 — appended after the PURL entry; nothing added to
    /// a component with no recorded source (every non-closure component).
    #[test]
    fn m1377_append_cpe_identity_only_when_a_source_is_recorded() {
        use crate::scan_fs::package_db::nix::closure::identifiers as ids;
        let base = || build_evidence(&make_evidence(ResolutionTechnique::UrlPattern, 0.95), &[], None);
        let mut c = crate::generate::graph_completeness::test_support::mk_component("pkg:generic/zlib@1.3.2");
        c.cpes = vec![waybill_common::types::cpe::Cpe::parse("cpe:2.3:a:zlib:zlib:1.3.2:*:*:*:*:*:*:*").unwrap()];

        let mut untouched = base();
        append_cpe_identity(&mut untouched, &c);
        assert_eq!(untouched, base(), "no recorded source, no entry");

        c.extra_annotations.insert(ids::ANN_CURATED_CPE.to_string(), json!(true));
        let mut ev = base();
        append_cpe_identity(&mut ev, &c);
        let identity = ev["identity"].as_array().unwrap();
        assert_eq!(identity.len(), 2);
        assert_eq!(identity[0]["field"], "purl");
        assert_eq!(identity[1]["field"], "cpe");
        assert_eq!(identity[1]["methods"][0]["technique"], "other");
    }

    #[test]
    fn url_pattern_maps_to_instrumentation() {
        let ev = make_evidence(ResolutionTechnique::UrlPattern, 0.95);
        let result = build_evidence(&ev, &[], None);
        assert_eq!(
            result["identity"][0]["methods"][0]["technique"],
            "instrumentation"
        );
    }

    #[test]
    fn hash_match_maps_to_hash_comparison() {
        let ev = make_evidence(ResolutionTechnique::HashMatch, 0.99);
        let result = build_evidence(&ev, &[], None);
        assert_eq!(
            result["identity"][0]["methods"][0]["technique"],
            "hash-comparison"
        );
    }

    #[test]
    fn file_path_maps_to_filename() {
        let ev = make_evidence(ResolutionTechnique::FilePathPattern, 0.7);
        let result = build_evidence(&ev, &[], None);
        assert_eq!(
            result["identity"][0]["methods"][0]["technique"],
            "filename"
        );
    }

    #[test]
    fn hostname_maps_to_other() {
        let ev = make_evidence(ResolutionTechnique::HostnameHeuristic, 0.5);
        let result = build_evidence(&ev, &[], None);
        assert_eq!(result["identity"][0]["methods"][0]["technique"], "other");
    }

    #[test]
    fn package_database_maps_to_manifest_analysis() {
        let ev = make_evidence(ResolutionTechnique::PackageDatabase, 0.85);
        let result = build_evidence(&ev, &[], None);
        assert_eq!(
            result["identity"][0]["methods"][0]["technique"],
            "manifest-analysis"
        );
    }

    #[test]
    fn confidence_is_preserved() {
        let ev = make_evidence(ResolutionTechnique::UrlPattern, 0.87);
        let result = build_evidence(&ev, &[], None);
        assert_eq!(result["identity"][0]["confidence"], 0.87);
        assert_eq!(result["identity"][0]["methods"][0]["confidence"], 0.87);
    }

    #[test]
    fn identity_is_emitted_as_array_not_object() {
        // CDX 1.6 requires evidence.identity to be an array.
        let ev = make_evidence(ResolutionTechnique::UrlPattern, 0.9);
        let result = build_evidence(&ev, &[], None);
        assert!(
            result["identity"].is_array(),
            "evidence.identity must be an array per CDX 1.6"
        );
        assert_eq!(result["identity"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn tools_field_is_never_emitted() {
        // Regression guard for the sbomqs parse failure: the CDX Go
        // library rejects our old `{"ref": "..."}` object shape.
        // Ensure the field simply isn't present, regardless of what's
        // on the evidence.
        let ev_with_everything = ResolutionEvidence {
            technique: ResolutionTechnique::UrlPattern,
            confidence: 0.9,
            source_connection_ids: vec!["conn-1".to_string(), "conn-2".to_string()],
            source_file_paths: vec![],
            deps_dev_match: Some(DepsDevMatch {
                system: "npm".to_string(),
                name: "express".to_string(),
                version: "4.19.2".to_string(),
            }),
            also: Vec::new(),
        };
        let result = build_evidence(&ev_with_everything, &[], None);
        assert!(
            result["identity"][0].get("tools").is_none(),
            "evidence.identity[].tools must not be emitted: got {:?}",
            result["identity"][0].get("tools")
        );
    }

    #[test]
    fn evidence_to_properties_emits_connection_ids() {
        let ev = ResolutionEvidence {
            technique: ResolutionTechnique::UrlPattern,
            confidence: 0.9,
            source_connection_ids: vec!["conn-1".to_string(), "conn-2".to_string()],
            source_file_paths: vec![],
            deps_dev_match: None,
            also: Vec::new(),
        };
        let props = evidence_to_properties(&ev);
        assert_eq!(props.len(), 1);
        assert_eq!(props[0]["name"], "waybill:source-connection-ids");
        assert_eq!(props[0]["value"], "conn-1,conn-2");
    }

    #[test]
    fn evidence_to_properties_emits_deps_dev_match() {
        let ev = ResolutionEvidence {
            technique: ResolutionTechnique::HashMatch,
            confidence: 0.9,
            source_connection_ids: vec![],
            source_file_paths: vec![],
            deps_dev_match: Some(DepsDevMatch {
                system: "npm".to_string(),
                name: "express".to_string(),
                version: "4.19.2".to_string(),
            }),
            also: Vec::new(),
        };
        let props = evidence_to_properties(&ev);
        assert_eq!(props.len(), 1);
        assert_eq!(props[0]["name"], "waybill:deps-dev-match");
        assert_eq!(props[0]["value"], "npm:express@4.19.2");
    }

    #[test]
    fn evidence_to_properties_returns_empty_when_no_provenance() {
        let ev = make_evidence(ResolutionTechnique::FilePathPattern, 0.7);
        let props = evidence_to_properties(&ev);
        assert!(props.is_empty());
    }

    #[test]
    fn evidence_to_properties_emits_both_when_both_present() {
        let ev = ResolutionEvidence {
            technique: ResolutionTechnique::UrlPattern,
            confidence: 0.95,
            source_connection_ids: vec!["conn-7".to_string()],
            source_file_paths: vec![],
            deps_dev_match: Some(DepsDevMatch {
                system: "maven".to_string(),
                name: "com.google.guava:guava".to_string(),
                version: "32.1.3-jre".to_string(),
            }),
            also: Vec::new(),
        };
        let props = evidence_to_properties(&ev);
        assert_eq!(props.len(), 2);
        assert_eq!(props[0]["name"], "waybill:source-connection-ids");
        assert_eq!(props[1]["name"], "waybill:deps-dev-match");
    }

    #[test]
    fn occurrences_are_emitted_when_present() {
        let ev = make_evidence(ResolutionTechnique::PackageDatabase, 0.85);
        let occs = vec![
            FileOccurrence {
                location: "/usr/bin/jq".to_string(),
                sha256: "a".repeat(64),
                md5_legacy: Some("b".repeat(32)),
                apk_sha1: None,
                rpm_file_digest: None,
            },
            FileOccurrence {
                location: "/usr/share/doc/jq/copyright".to_string(),
                sha256: "c".repeat(64),
                md5_legacy: None,
                apk_sha1: None,
                rpm_file_digest: None,
            },
        ];
        let result = build_evidence(&ev, &occs, None);
        let out_occs = result["occurrences"]
            .as_array()
            .expect("occurrences array");
        assert_eq!(out_occs.len(), 2);
        assert_eq!(out_occs[0]["location"], "/usr/bin/jq");
        let ctx0: serde_json::Value =
            serde_json::from_str(out_occs[0]["additionalContext"].as_str().unwrap())
                .expect("ctx parses");
        assert_eq!(ctx0["sha256"], "a".repeat(64));
        assert_eq!(ctx0["md5"], "b".repeat(32));

        let ctx1: serde_json::Value =
            serde_json::from_str(out_occs[1]["additionalContext"].as_str().unwrap())
                .expect("ctx parses");
        assert!(ctx1.get("md5").is_none());
    }

    #[test]
    fn occurrences_omitted_when_empty() {
        let ev = make_evidence(ResolutionTechnique::PackageDatabase, 0.85);
        let result = build_evidence(&ev, &[], None);
        assert!(result.get("occurrences").is_none());
    }

    /// Spec 1639 (#1442): a method object carries exactly the schema's keys.
    #[test]
    fn a_method_object_has_only_the_schema_keys() {
        let ev = make_evidence(ResolutionTechnique::PackageDatabase, 0.95);
        let result = build_evidence(&ev, &[], None);
        for m in result["identity"][0]["methods"].as_array().unwrap() {
            let keys: Vec<&String> = m.as_object().unwrap().keys().collect();
            assert!(keys.iter().all(|k| matches!(k.as_str(), "technique" | "confidence" | "value")), "{m}");
        }
    }


    /// Spec 1646 (#1665): absorbed methods follow the primary one.
    #[test]
    fn s1646_methods_list_the_absorbed_technique() {
        use waybill_common::resolution::IdentityMethod;
        let mut ev = make_evidence(ResolutionTechnique::PackageDatabase, 0.85);
        let one = build_evidence(&ev, &[], None);
        assert_eq!(one["identity"][0]["methods"], serde_json::json!([{"technique": "manifest-analysis", "confidence": 0.85}]));
        ev.also = vec![IdentityMethod { technique: ResolutionTechnique::BinaryAnalysis, confidence: 0.85 }];
        let two = build_evidence(&ev, &[], None);
        assert_eq!(
            two["identity"][0]["methods"],
            serde_json::json!([
                {"technique": "manifest-analysis", "confidence": 0.85},
                {"technique": "binary-analysis", "confidence": 0.85}
            ])
        );
        let bin = build_evidence(&make_evidence(ResolutionTechnique::BinaryAnalysis, 0.85), &[], None);
        assert_eq!(bin["identity"][0]["methods"][0]["technique"], "binary-analysis");
    }
}
