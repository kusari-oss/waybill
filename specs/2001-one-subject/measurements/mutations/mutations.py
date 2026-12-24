"""Spec 2001's mutations: (id, file, old, new, nextest args). Each `old`
occurs exactly once in its file (run.py checks)."""
D2 = "waybill-cli/src/generate/spdx/document.rs"
D3 = "waybill-cli/src/generate/spdx/v3_document.rs"
SC = "waybill-cli/src/cli/scan_cmd.rs"
CP = "waybill-cli/src/cli/command_passes.rs"
DN = "waybill-cli/src/generate/spdx/document_name.rs"
A = ["-E", "test(/^one_subject::/) | test(/spdx::/) | test(/scan_cmd::/) | test(/command_passes::/) | test(/^repository_document::/) | test(/^root_and_subject::/)"]
M = [
    ("P1 SPDX 2.3 takes a target-named component again", D2,
     "        _ => {\n            let (id, root) = synthesize_root(artifacts.target_name, &namespace);",
     "        _ if artifacts.components.iter().any(|c| c.name == artifacts.target_name && c.parent_purl.is_none()) => {\n            let c = artifacts.components.iter().find(|c| c.name == artifacts.target_name && c.parent_purl.is_none()).unwrap();\n            (vec![SpdxId::for_purl(&c.purl)], None)\n        }\n        _ => {\n            let (id, root) = synthesize_root(artifacts.target_name, &namespace);", A),
    ("P2 SPDX 3 takes a target-named component again", D3,
     "    // Spec 2001 (#1634, #1507): no component is taken for the root because",
     "    if let Some(c) = components.iter().find(|c| c.name == scan.target_name) {\n        if let Some(iri) = package_iri_by_purl.get(c.purl.as_str()) {\n            return (vec![iri.clone()], false);\n        }\n    }\n    // Spec 2001 (#1634, #1507): no component is taken for the root because", A),
    ("W1 the placeholder warning is not deferred", SC,
     "if deferred != (stage == RootWarningStage::AfterRepository)", "if stage == RootWarningStage::AfterRepository", A),
    ("W2 a repository subject warns", SC,
     "    if deferred != (stage == RootWarningStage::AfterRepository)\n        || matches!(selection.subject, crate::generate::root_selector::ResolvedRootSubject::Repository(_))\n    {",
     "    if deferred != (stage == RootWarningStage::AfterRepository) {", A),
    ("W3 the deferred warning pass does not run", CP,
     "    Step::Pass(&REPOSITORY_ROOT_WARNING),\n", "", A),
    ("N1 the checkout commit is not used", DN,
     "if same && !repo.version.is_empty() {", "if false && same && !repo.version.is_empty() {", A),
    ("I1 an image reference is ignored", SC,
     "        .or(reference)\n        .map(str::to_string)", "        .or(None)\n        .map(str::to_string)", A),
]
