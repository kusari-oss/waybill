//! Issue #919 (m922) — the per-component Pants language namespace on the wire
//! (catalogue row C164).
//!
//! The split needs this to group correctly, but emitting it also lets a
//! consumer that partitions components by resolve *itself* tell a Python
//! `default` from a JVM `default` — which it could not do from an emitted
//! document before, because membership carries bare names.

use std::collections::{BTreeMap, BTreeSet};

const NS: &str = "waybill:pants-resolve-namespace";
const MEMBERSHIP: &str = "waybill:pants-resolve";

/// purl -> (namespace, membership) from CycloneDX.
fn cdx_pairs(doc: &serde_json::Value) -> BTreeMap<String, (String, Vec<String>)> {
    let mut out = BTreeMap::new();
    for c in doc["components"].as_array().into_iter().flatten() {
        let props: BTreeMap<&str, &str> = c["properties"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|p| Some((p["name"].as_str()?, p["value"].as_str()?)))
            .collect();
        let (Some(ns), Some(m)) = (props.get(NS), props.get(MEMBERSHIP)) else {
            continue;
        };
        let names: Vec<String> = serde_json::from_str(m).expect("membership array");
        out.insert(
            c["purl"].as_str().unwrap_or_default().to_string(),
            (ns.to_string(), names),
        );
    }
    out
}

/// SC-006. **The US2 headline**: one unsplit document, partitioned by
/// (namespace, resolve), separates the two namespaces. Before this, both rows
/// read `["default"]` with nothing beside them and the partition was one group.
pub(crate) fn an_unsplit_document_partitions_into_two_namespaces(doc: &serde_json::Value) {
    let pairs = cdx_pairs(doc);

    let mut groups: BTreeSet<(String, String)> = BTreeSet::new();
    for (ns, names) in pairs.values() {
        for n in names {
            groups.insert((ns.clone(), n.clone()));
        }
    }

    assert!(
        groups.contains(&("python".into(), "default".into())),
        "no python:default group in {groups:?}"
    );
    assert!(
        groups.contains(&("jvm".into(), "default".into())),
        "no jvm:default group in {groups:?}"
    );

    // The bare name alone would collapse these into one group — the defect.
    let bare: BTreeSet<&String> = groups.iter().map(|(_, n)| n).collect();
    assert!(
        bare.len() < groups.len(),
        "the fixture no longer exercises a collision: {groups:?}"
    );
}

/// C-2, against the case research R2 measured. A **Python** resolve routinely
/// contains `pkg:generic/*` members, so if the namespace were inferred from
/// ecosystem those would be unclassifiable. They must read `python`.
pub(crate) fn generic_purl_members_of_a_python_resolve_read_python(doc: &serde_json::Value) {
    let pairs = cdx_pairs(doc);

    let generics: Vec<(&String, &(String, Vec<String>))> = pairs
        .iter()
        .filter(|(purl, _)| purl.starts_with("pkg:generic/"))
        .collect();
    assert!(
        !generics.is_empty(),
        "no pkg:generic/* component carried membership — this asserted nothing. \
         R2 measured them present in Python resolves; if that changed, the test \
         needs a different fixture, not deletion"
    );
    for (purl, (ns, _)) in generics {
        assert_eq!(
            ns, "python",
            "{purl} reads {ns:?}; a generic PURL carries no ecosystem signal, so \
             this means the namespace is being inferred rather than recorded"
        );
    }
}
