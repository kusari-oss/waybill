"""Spec 2018's mutations: (id, file, old, new, nextest args). Each `old`
occurs exactly once in its file (scripts/verify/mutate.py checks). Decision points only."""
CM = "waybill-cli/src/generate/cyclonedx/mod.rs"
CB = "waybill-cli/src/generate/cyclonedx/builder.rs"
CV = "waybill-cli/src/generate/cyclonedx/vex.rs"
OV = "waybill-cli/src/generate/openvex/mod.rs"
SC = "waybill-cli/src/cli/scan_cmd.rs"
ED = "waybill-cli/src/edit/cdx.rs"
PX = "waybill-cli/src/parity/extractors/cdx.rs"
L2 = "waybill-cli/tests/corpus_harness_195/layer2_golden.rs"
A = ["--lib", "--bins", "--test", "it", "-E",
     "test(/cyclonedx|openvex|scan_cmd::tests|edit::|parity|nix_closure_backport_vex|closure_vex_subject|closure_runtime_scope|nixpkgs_declarations|masking|layer2/)"]
M = [
    ("D1 the key comes back", CB, '            "dependencies": deps\n', '            "dependencies": deps,\n            "vulnerabilities": []\n', A),
    ("D2a CycloneDX returns no sidecar", CM, "        out.extend(sidecar);", "        let _ = sidecar;", A),
    ("D2b a CycloneDX-only run gets no sidecar path", SC, '    &["spdx-2.3-json", "spdx-3-json", "spdx-3-json-experimental", "cyclonedx-json"];', '    &["spdx-2.3-json", "spdx-3-json", "spdx-3-json-experimental"];', A),
    ("D2c a .cdx name is kept", OV, '        .or_else(|| stem.strip_suffix(".cdx"))\n', "", A),
    ("D3a no reference", CM, "        if let Some(ref artifact) = sidecar {", "        if let Some(ref artifact) = sidecar.as_ref().filter(|_| false) {", A),
    ("D3b the reference ignores the override", OV, '    let Some(sidecar) = overrides.get("openvex") else {', '    let Some(sidecar) = overrides.get("openvex").filter(|_| false) else {', A),
    ("D3c the hash is of nothing", CV, "    let hex: String = Sha256::digest(sidecar).iter()", "    let hex: String = Sha256::digest(&sidecar[..0]).iter()", A),
    ("D5a edit keeps the reference", ED, "            !vex\n", "            true\n", A),
    ("D5b edit drops every reference", ED, "        refs.retain(|r| {\n            let vex =", "        refs.retain(|r| {\n            let _ = r; false\n        });\n        refs.retain(|r| {\n            let vex =", A),
    ("D6 F1 ignores the reference", PX, "    if references || carries {", "    if (references && false) || carries {", A),
    ("D7a the sidecar's id is kept", L2, '    if map.contains_key("@id") {', "    if false {", A),
    ("D7b the CycloneDX reference hash is compared", L2, '                    if r.get("type").and_then(|t| t.as_str()) == Some("exploitability-statement") {', '                    if r.get("type").and_then(|t| t.as_str()) == Some("never") {', A),
]
