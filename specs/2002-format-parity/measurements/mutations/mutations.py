"""Spec 2002's mutations: (id, file, old, new, nextest args). Each `old`
occurs exactly once in its file (run.py checks)."""
C = "waybill-cli/src/parity/extractors/common.rs"
S2 = "waybill-cli/src/parity/extractors/spdx2.rs"
S3 = "waybill-cli/src/parity/extractors/spdx3.rs"
V3 = "waybill-cli/src/generate/spdx/v3_annotations.rs"
P3 = "waybill-cli/src/generate/spdx/v3_packages.rs"
A = ["-E", "test(/^format_parity::/) | test(/^declared_url_credentials::/) | test(/^pre_join_passes::/) | test(/parity::/) | test(/^holistic_parity::/)"]
M = [
    ("W1 the SPDX 3 walker skips datasets", C,
     ' || t == Some("dataset_DatasetPackage")', "", A),
    ("O1 SPDX 2.3 B2 skips optional edges", S2,
     '"TEST_DEPENDENCY_OF", "OPTIONAL_DEPENDENCY_OF"]', '"TEST_DEPENDENCY_OF"]', A),
    ("O2 SPDX 3 B1 keeps optional targets", S3,
     "                if optional.contains(t_iri) {\n                    continue;\n                }\n", "", A),
    ("O3 SPDX 3 B2 skips optional targets", S3,
     "if !dev_scoped && !optional.contains(t_iri) {", "if !dev_scoped {", A),
    ("O4 the optional annotation is not recognised", S3,
     'statement.get("value")?.as_str()? == "optional"', 'statement.get("value")?.as_str()? == "optional-x"', A),
    ("E1 SPDX 3 writes no service endpoints", V3,
     "svc.endpoints.as_ref().filter(|e| !e.is_empty())", "svc.endpoints.as_ref().filter(|_| false)", A),
    ("E2 SPDX 3 repeats its native description as waybill:description", V3,
     "json!(endpoints)));\n        }\n",
     "json!(endpoints)));\n        }\n        if let Some(desc) = &svc.description {\n            out.push(build_annotation(&pkg_iri, doc_iri, creation_info_id, \"waybill:description\", json!(desc)));\n        }\n", A),
    ("E3 SPDX 3's service package has no native description", P3,
     'pkg.insert("description".to_string(), json!(desc));', "let _ = desc;", A),
]
