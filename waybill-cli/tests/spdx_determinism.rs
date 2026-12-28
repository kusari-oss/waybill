//! SPDX 2.3 determinism regression (milestone 010 T016).
//!
//! FR-020 / SC-007 — two runs of the same scan must produce
//! byte-identical SPDX output after the canonical normalization
//! (`creationInfo.created` mask, `annotations[].annotationDate` mask,
//! `packages[].checksums[]` strip, workspace-path placeholder) is
//! applied. Every remaining field — `documentNamespace`, SPDXIDs,
//! package / relationship ordering — must match exactly.
//!
//! Both checks are run by `sbom_type_signaling::the_shared_scans_pass_every_check`
//! on two plain SPDX 2.3 scans of the cargo fixture, each in its own fake
//! `$HOME`.

pub(crate) fn document_namespace_is_stable_across_runs(a: &serde_json::Value, b: &serde_json::Value) {
    // Narrower assertion: the SHA-256-derived `documentNamespace`
    // must match byte-for-byte between runs. This is the single
    // most-important determinism signal — if it drifts, every SBOM
    // consumer indexing by namespace is broken.
    assert_eq!(a["documentNamespace"], b["documentNamespace"]);
}

pub(crate) fn spdxids_are_stable_across_runs(a: &serde_json::Value, b: &serde_json::Value) {
    // Related determinism signal: the SPDXID set must match exactly.
    // Any drift here would break cross-run relationship references.
    let ids_a: Vec<&str> = a["packages"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|p| p["SPDXID"].as_str())
        .collect();
    let ids_b: Vec<&str> = b["packages"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|p| p["SPDXID"].as_str())
        .collect();
    assert_eq!(ids_a, ids_b);
}
