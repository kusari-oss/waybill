#[allow(unused_imports)]
use std::path::PathBuf;
#[allow(unused_imports)]
use crate::corpus_harness_195::harness::{AssertionFailure, EmittedSboms, FailureFormat, update_goldens_gate};
#[allow(unused_imports)]
use crate::corpus_harness_195::js_filter;
use crate::corpus_harness_195::layer2_golden::*;
use serde_json::json;

/// The sidecar's hash is masked; a package checksum is not.
#[test]
fn external_document_ref_checksums_are_masked_and_package_checksums_are_not() {
    let doc = json!({
        "externalDocumentRefs": [{
            "externalDocumentId": "DocumentRef-OpenVEX",
            "checksum": {"algorithm": "SHA256", "checksumValue": "dd6f3de3"},
            "spdxDocument": "waybill.openvex.json"
        }],
        "packages": [{
            "SPDXID": "SPDXRef-Package-x",
            "checksums": [{"algorithm": "SHA256", "checksumValue": "abc123"}]
        }]
    });
    let m = mask_nondeterministic(&doc);
    assert_eq!(m["externalDocumentRefs"][0]["checksum"]["checksumValue"], "<masked>");
    assert_eq!(m["externalDocumentRefs"][0]["spdxDocument"], "waybill.openvex.json");
    assert_eq!(m["packages"][0]["checksums"][0]["checksumValue"], "abc123");
}

/// Spec 2018: CycloneDX's reference to the sidecar has its hash masked; a
/// component's hash, and another reference's, are not.
#[test]
fn the_cyclonedx_sidecar_reference_hash_is_masked_and_others_are_not() {
    let doc = json!({
        "externalReferences": [
            {"type": "exploitability-statement", "url": "waybill.openvex.json",
             "hashes": [{"alg": "SHA-256", "content": "dd6f3de3"}]},
            {"type": "bom", "url": "urn:sha256:ab", "hashes": [{"alg": "SHA-256", "content": "ab"}]}
        ],
        "components": [{"bom-ref": "x", "hashes": [{"alg": "SHA-256", "content": "abc123"}]}]
    });
    let m = mask_nondeterministic(&doc);
    assert_eq!(m["externalReferences"][0]["hashes"][0]["content"], "<masked>");
    assert_eq!(m["externalReferences"][0]["url"], "waybill.openvex.json");
    assert_eq!(m["externalReferences"][1]["hashes"][0]["content"], "ab");
    assert_eq!(m["components"][0]["hashes"][0]["content"], "abc123");
}

/// Spec 2018: the sidecar golden masks its id, author, tooling and timestamp,
/// and keeps its statements, products included.
#[test]
fn the_sidecar_masks_its_volatile_fields_and_keeps_its_statements() {
    let doc = json!({
        "@context": "https://openvex.dev/ns/v0.2.0",
        "@id": "https://waybill.kusari.dev/openvex/ABC",
        "author": "waybill-0.23.0",
        "tooling": "waybill-0.23.0",
        "timestamp": "2026-12-26T00:00:00Z",
        "version": 1,
        "statements": [{"vulnerability": {"name": "CVE-2099-0001"},
                        "products": [{"@id": "pkg:generic/waybill-fixture-zip@6.0"}], "status": "fixed"}]
    });
    let mut m = mask_nondeterministic(&doc);
    mask_openvex(&mut m);
    assert_eq!(m["@id"], "<masked>");
    assert_eq!(m["author"], "waybill-<masked>");
    assert_eq!(m["tooling"], "waybill-<masked>");
    assert_ne!(m["timestamp"], "2026-12-26T00:00:00Z");
    assert_eq!(m["version"], 1);
    assert_eq!(m["statements"], doc["statements"]);
}

/// Spec 1962: C332 and the `data` tool components are dropped in all three
/// formats, and nothing else with them.
#[test]
fn identity_corpus_records_are_dropped() {
    let env = |field: &str| json!({"schema": "waybill-annotation/v1", "field": field, "value": {"commit": "a"}}).to_string();
    let cdx = json!({"metadata": {
        "tools": {"components": [
            {"type": "application", "name": "waybill", "version": "1.0.0"},
            {"type": "data", "name": "waybill-fingerprints", "version": "a"}
        ]},
        "properties": [
            {"name": "waybill:identity-corpus", "value": "{}"},
            {"name": "waybill:generation-context", "value": "filesystem-scan"}
        ]
    }});
    let m = mask_nondeterministic(&cdx);
    assert_eq!(m["metadata"]["tools"]["components"].as_array().unwrap().len(), 1);
    assert_eq!(m["metadata"]["tools"]["components"][0]["name"], "waybill");
    assert_eq!(m["metadata"]["properties"], json!([{"name": "waybill:generation-context", "value": "filesystem-scan"}]));

    let spdx23 = json!({"annotations": [
        {"comment": env("waybill:identity-corpus")},
        {"comment": env("waybill:graph-completeness")}
    ]});
    assert_eq!(mask_nondeterministic(&spdx23)["annotations"].as_array().unwrap().len(), 1);
    let spdx3 = json!({"@graph": [
        {"type": "Annotation", "statement": env("waybill:identity-corpus")},
        {"type": "Annotation", "statement": env("waybill:graph-completeness")},
        {"type": "software_Package", "name": "waybill-fixture"}
    ]});
    assert_eq!(mask_nondeterministic(&spdx3)["@graph"].as_array().unwrap().len(), 2);
}

/// #1067: outside regen mode a missing golden fails, and nothing is
/// written. It used to be written from whatever machine ran the test,
/// and the test passed.
#[test]
fn a_missing_golden_fails_and_is_not_written_outside_regen_mode() {
    if update_goldens_gate() {
        return; // regen mode is the one place a missing golden is written
    }
    let target = "no-such-target-1067";
    let tmp = tempfile::tempdir().unwrap();
    let sboms = EmittedSboms {
        openvex: None,
        cdx: json!({}),
        spdx_2_3: json!({}),
        spdx_3: json!({}),
        paths: crate::corpus_harness_195::harness::EmittedPaths {
            openvex: None,
            cdx: tmp.path().join("cdx.json"),
            spdx_2_3: tmp.path().join("spdx23.json"),
            spdx_3: tmp.path().join("spdx3.json"),
        },
    };
    let result = compare_golden(target, FailureFormat::Cdx, &sboms);
    // Clean up before asserting, so a regression cannot leave a stray
    // target directory in the committed fixture tree.
    let dir = fixtures_root().join(target);
    let written = dir.exists();
    std::fs::remove_dir_all(&dir).ok();
    assert!(!written, "no golden may be written outside regen mode");
    let err = result.expect_err("a missing golden must not compare as a pass");
    assert_eq!(err.check_name, "layer2-golden-missing");
}

/// The defect: masking keyed on `spdxId`, so every other IRI-bearing
/// field kept the real document hash and the stored golden referenced
/// identifiers absent from its own document.
#[test]
fn every_iri_bearing_field_is_masked_not_just_spdx_id() {
    let doc = json!({
        "@graph": [
            { "type": "software_Package", "spdxId": "https://w.dev/spdx3/doc-ABC/pkg-1" },
            { "type": "Relationship",
              "spdxId": "https://w.dev/spdx3/doc-ABC/rel-1",
              "from": "https://w.dev/spdx3/doc-ABC/pkg-1",
              "to": ["https://w.dev/spdx3/doc-ABC/pkg-2"] },
            { "type": "Annotation",
              "spdxId": "https://w.dev/spdx3/doc-ABC/anno-1",
              "subject": "https://w.dev/spdx3/doc-ABC/pkg-1" },
            { "type": "SpdxDocument",
              "spdxId": "https://w.dev/spdx3/doc-ABC",
              "rootElement": ["https://w.dev/spdx3/doc-ABC/pkg-1"] }
        ]
    });
    let masked = mask_nondeterministic(&doc);
    let text = serde_json::to_string(&masked).unwrap();
    assert!(
        !text.contains("doc-ABC"),
        "no field may retain the real document id; got {text}",
    );
    assert!(text.contains("doc-<masked>"), "the shape must be preserved");
}

/// #918 — the SPDX 2.3 DocumentRoot id must be masked. It was not, for
/// one commit, because the mask lived inside a guard that only matched
/// SPDX 3 document IRIs. Without this test that is invisible until a
/// release rotates the id and the lane goes red again.
#[test]
fn spdx23_document_root_id_is_masked() {
    let mut v = serde_json::json!({
        "SPDXID": "SPDXRef-DocumentRoot-2Z6INX5CK3NXX4LN",
        "documentDescribes": ["SPDXRef-DocumentRoot-2Z6INX5CK3NXX4LN"],
    });
    walk_mask(&mut v);
    assert_eq!(v["SPDXID"], "SPDXRef-DocumentRoot-<masked>");
    assert_eq!(v["documentDescribes"][0], "SPDXRef-DocumentRoot-<masked>");
}

/// A package SPDXID must NOT be masked — only the DocumentRoot one is
/// content-addressed over the tool version. Masking package ids would
/// leave a gate that cannot see a component identity change.
#[test]
fn package_spdx_ids_are_left_alone() {
    let mut v = serde_json::json!({ "SPDXID": "SPDXRef-Package-ABCDEFGH12345678" });
    walk_mask(&mut v);
    assert_eq!(v["SPDXID"], "SPDXRef-Package-ABCDEFGH12345678");
}

/// The property the goldens were violating: after masking, every
/// relationship endpoint must still resolve to an element of the
/// same document. Without this, no structural check on a stored
/// golden means anything.
#[test]
fn masked_document_stays_internally_coherent() {
    let doc = json!({
        "@graph": [
            { "type": "software_Package", "spdxId": "https://w.dev/spdx3/doc-XYZ/pkg-1" },
            { "type": "software_Package", "spdxId": "https://w.dev/spdx3/doc-XYZ/pkg-2" },
            { "type": "Relationship",
              "spdxId": "https://w.dev/spdx3/doc-XYZ/rel-1",
              "from": "https://w.dev/spdx3/doc-XYZ/pkg-1",
              "to": ["https://w.dev/spdx3/doc-XYZ/pkg-2"] }
        ]
    });
    let masked = mask_nondeterministic(&doc);
    let graph = masked["@graph"].as_array().unwrap();
    let ids: std::collections::BTreeSet<&str> = graph
        .iter()
        .filter_map(|e| e["spdxId"].as_str())
        .collect();
    for e in graph.iter().filter(|e| e["type"] == "Relationship") {
        let from = e["from"].as_str().unwrap();
        assert!(ids.contains(from), "dangling `from` after masking: {from}");
        for t in e["to"].as_array().unwrap() {
            let t = t.as_str().unwrap();
            assert!(ids.contains(t), "dangling `to` after masking: {t}");
        }
    }
}

/// The helper masked only the first occurrence, which silently left
/// later ones intact inside JSON-in-string values.
#[test]
fn every_occurrence_in_one_string_is_masked() {
    let s = "a https://w.dev/spdx3/doc-AAA/pkg-1 b https://w.dev/spdx3/doc-AAA/pkg-2 c";
    let out = mask_doc_prefix(s);
    assert!(!out.contains("doc-AAA"), "got {out}");
    assert_eq!(out.matches("doc-<masked>").count(), 2);
}

/// A bare document IRI with no trailing segment must still mask.
#[test]
fn trailing_document_iri_is_masked() {
    assert_eq!(
        mask_doc_prefix("https://w.dev/spdx3/doc-ZZZ"),
        "https://w.dev/spdx3/doc-<masked>",
    );
}

/// A real filesystem path containing `doc-` must survive intact.
/// The first version of this fix matched a bare `/doc-` and rewrote
/// `/usr/share/doc-base/...` inside the image-postgres16 golden,
/// corrupting real data. The regeneration diff caught it: CDX and
/// SPDX 2.3 moved when a masking-only change should have touched
/// SPDX 3 alone.
#[test]
fn real_paths_containing_doc_are_not_masked() {
    for p in [
        "/usr/share/doc-base/findutils.findutils",
        "/usr/share/doc-base/base-passwd.users-and-groups",
        "/etc/doc-something",
    ] {
        assert_eq!(mask_doc_prefix(p), p, "must not rewrite the real path {p}");
    }
}

/// Strings with no document IRI must pass through untouched — the
/// leaf rule runs on every string in the document.
#[test]
fn unrelated_strings_are_untouched() {
    for s in ["pkg:cargo/serde@1.0.0", "MIT", "", "no slashes here"] {
        assert_eq!(mask_doc_prefix(s), s, "must not alter {s:?}");
    }
}
