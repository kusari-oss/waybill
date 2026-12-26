"""Spec 2017's mutations: (id, file, old, new, nextest args). Each `old`
occurs exactly once in its file (scripts/verify/mutate.py checks). Decision points only."""
B = "waybill-cli/src/generate/bsi.rs"
S = "waybill-cli/src/cli/scan_cmd.rs"
F = "waybill-cli/src/scan_fs/file_tier/mod.rs"
D3 = "waybill-cli/src/generate/spdx/v3_document.rs"
P3 = "waybill-cli/src/generate/spdx/v3_packages.rs"
C = "waybill-cli/src/generate/cyclonedx/builder.rs"
A = ["--lib", "--bins", "--test", "it", "-E",
     "test(/bsi/) | test(/^installed_tree_licences::/) | test(/annotation_key/) | test(/extractors/)"]
M = [
    ("V1 a version is overwritten", B, "    if !c.version.is_empty() {\n        return None;\n    }\n    let d = deployable(c)?;", "    let d = deployable(c)?;", A),
    ("V2 an archive member takes a time", B, '    if d.path.contains("!/") {\n        return None;\n    }', "", A),
    ("V3 the time is not applied", S, "            crate::generate::bsi::apply_derived_versions(&mut components, &[canonical]);", "            let _ = canonical;", A),
    ("V4 a derived version is not marked", B,
     "            c.extra_annotations.insert(VERSION_DERIVATION_KEY.to_string(), serde_json::Value::String(VERSION_FROM_FILE_MTIME.to_string()));", "", A),
    ("V5 SPDX 3 files carry a version", P3, "        if !c.version.is_empty() && !is_file_tier {", "        if !c.version.is_empty() {", A),
    ("P1 logical components get properties", B, '    if matches!(role, Some("main-module" | "workspace-root")) {', "    if false {", A),
    ("P2 archives are binaries", B, "    if matches!(c.binary_role, Some(BinaryRole::Archive | BinaryRole::StaticLibrary))", "    if false && matches!(c.binary_role, Some(BinaryRole::Archive | BinaryRole::StaticLibrary))", A),
    ("P3 every binary is structured", B, "structured: with_records.contains(c.purl.as_str()) });", "structured: true });", A),
    ("P4 a nested record is not one", B, "            out.insert(parent.clone());", "            let _ = parent;", A),
    ("P5 a Go module is not a record", B, "                    out.insert((*binary).to_string());", "                    let _ = binary;", A),
    ("P6 a script is not executable", B, "        let executable = c.extra_annotations.contains_key(INTERPRETED_KEY) || by_name;", "        let executable = by_name && false;", A),
    ("P7 the #! flag is not set", F, "        if matches!(self.shape, ContentShape::ExecScript) {", "        if false {", A),
    ("P8 unstructured is container", B, '        out.push(if self.structured { "container" } else { "firmware" });', '        out.push("container");', A),
    ("W1 CycloneDX writes no properties", C,
     "                if let Some(p) = crate::generate::bsi::properties(component, &with_records) {\n                    for (name, value) in p.cyclonedx() {",
     "                if let Some(p) = crate::generate::bsi::properties(component, &with_records).filter(|_| false) {\n                    for (name, value) in p.cyclonedx() {", A),
    ("W2 SPDX 3 puts purposes on a distributed package too", D3,
     "            if crate::generate::bsi::deployable(c).is_some_and(|d| d.kind == crate::generate::bsi::DeployableKind::Package) {",
     "            if false {", A),
    ("W3 the distribution file has no purposes", D3,
     "            if let Some(props) = crate::generate::bsi::properties(c, &bsi_records) {\n                file[",
     "            if let Some(props) = crate::generate::bsi::properties(c, &bsi_records).filter(|_| false) {\n                file[", A),
]
