//! Unit-level sanity tests for the transitive-parity audit harness.
//!
//! Cargo's integration-test sharing pattern: `tests/transitive_parity_common/mod.rs`
//! is the shared module; each integration-test target that wants its
//! types declares `mod transitive_parity_common;`. This file runs the
//! parsing + normalization + diff sanity checks without touching real
//! fixtures or external tools.

use crate::transitive_parity_common;

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::transitive_parity_common::*;
    use serde_json::json;

    #[test]
    fn extract_edges_finds_depends_on() {
        let doc = json!({
            "packages": [
                {
                    "SPDXID": "SPDXRef-A",
                    "externalRefs": [{
                        "referenceType": "purl",
                        "referenceLocator": "pkg:cargo/serde@1.0.0"
                    }]
                },
                {
                    "SPDXID": "SPDXRef-B",
                    "externalRefs": [{
                        "referenceType": "purl",
                        "referenceLocator": "pkg:cargo/serde_derive@1.0.0"
                    }]
                }
            ],
            "relationships": [
                {
                    "spdxElementId": "SPDXRef-A",
                    "relatedSpdxElement": "SPDXRef-B",
                    "relationshipType": "DEPENDS_ON"
                }
            ]
        });
        let edges = extract_edges_spdx_2_3(&doc);
        assert_eq!(edges.len(), 1);
        assert_eq!(edges[0].from, "pkg:cargo/serde@1.0.0");
        assert_eq!(edges[0].to, "pkg:cargo/serde_derive@1.0.0");
    }

    #[test]
    fn extract_edges_skips_non_depends_on() {
        let doc = json!({
            "packages": [{
                "SPDXID": "SPDXRef-A",
                "externalRefs": [{
                    "referenceType": "purl",
                    "referenceLocator": "pkg:cargo/foo@1.0"
                }]
            }],
            "relationships": [
                {
                    "spdxElementId": "SPDXRef-DOCUMENT",
                    "relatedSpdxElement": "SPDXRef-A",
                    "relationshipType": "DESCRIBES"
                }
            ]
        });
        assert_eq!(extract_edges_spdx_2_3(&doc).len(), 0);
    }

    #[test]
    fn normalize_purl_lowercases_type_and_strips_qualifiers() {
        assert_eq!(
            normalize_purl("pkg:Cargo/serde@1.0.0"),
            "pkg:cargo/serde@1.0.0"
        );
        assert_eq!(
            normalize_purl("pkg:maven/com.google.guava/guava@32.1.3-jre?repository_url=https://repo.maven.apache.org"),
            "pkg:maven/com.google.guava/guava@32.1.3-jre"
        );
        assert_eq!(
            normalize_purl("pkg:cargo/foo@1.0"),
            "pkg:cargo/foo@1.0"
        );
    }

}
