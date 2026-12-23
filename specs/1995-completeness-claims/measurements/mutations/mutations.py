"""Spec 1995 (T023): the decision points, one mutation each. (id, file, old, new, nextest args)."""
G = "waybill-cli/src/generate/graph_completeness/mod.rs"
D = "waybill-cli/src/generate/graph_completeness/document.rs"
C = "waybill-cli/src/scan_fs/cmake_fetch_attach.rs"
V = "waybill-common/src/types/vocab.rs"
T = ["--bins", "--test", "completeness_claims"]
M = [
    ("U1 gem is not counted", G, 'const UNRESOLVED_COUNTED: &[&str] = &["gem", "npm"];', 'const UNRESOLVED_COUNTED: &[&str] = &["npm"];', T + ["--test", "cdx_regression"]),
    ("U2 pypi is counted", G, 'const UNRESOLVED_COUNTED: &[&str] = &["gem", "npm"];', 'const UNRESOLVED_COUNTED: &[&str] = &["gem", "npm", "pypi"];', T),
    ("F1 unattached files are not applied", D, "                            super::unattached_file_components(", "                            0 * super::unattached_file_components(", T),
    ("F2 the root's targets are ignored", G, "!touched.contains(c.purl.as_str()) && !root.contains(c.purl.as_str())", "!touched.contains(c.purl.as_str())", T),
    ("F3 nested files are counted", G, "        .filter(is_file)\n        .filter(|c| c.parent_purl.is_none())\n", "        .filter(is_file)\n", T),
    ("F4 unattached files lower unknown", G, "    result.reason_codes.push(ReasonCode::FileComponentsUnattached { count });\n    if result.value == GraphCompletenessValue::Complete {", "    result.reason_codes.push(ReasonCode::FileComponentsUnattached { count });\n    if true {", T),
    ("F5 a relationship's target is not an edge", G, "        touched.insert(r.to.as_str());\n", "", T),
    ("V1 vcpkg is not a native declaration", C, '        SourceMechanism::VcpkgManifest => Some("vcpkg-manifest-declaration"),\n', "", T),
    ("V2 Conan is not a native declaration", C, '        SourceMechanism::ConanRecipe => Some("conan-recipe-declaration"),\n', "", T),
    ("R1 pip is its own ecosystem", V, '        "pip" => "pypi",\n', "", ["--test", "corpus_harness_self_tests", "--test", "completeness_claims"]),
]
