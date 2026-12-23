"""Spec 1993 (T035): the decision points, one mutation each. (id, file, old, new, nextest args)."""
H = "waybill-cli/src/scan_fs/package_db/helm.rs"
G = "waybill-cli/src/scan_fs/package_db/gem.rs"
P = "waybill-cli/src/scan_fs/package_db/pip/mod.rs"
A = "waybill-cli/src/scan_fs/archive/mod.rs"
C = "waybill-cli/src/generate/cyclonedx/compositions.rs"
T = ["--bins", "--test", "component_names"]
M = [
    ("H1 templated refs stay components", H, "        if matches!(r.kind, ImageRefKind::TemplatePlaceholder) {", "        if false {", T + ["--test", "helm_reader"]),
    ("H2 a template expression is not templated", H, '    if raw.contains("{{") {\n        // Templated', '    if raw.contains("{{{") {\n        // Templated', T + ["--test", "helm_reader"]),
    ("H3 readable dependencies are dropped", H, "                Ok(dep) => read.push(dep),", "                Ok(dep) => { let _ = dep; }", T),
    ("H4 unreadable entries are not recorded", H, "    unnamed.extend(unreadable.into_iter().map(|declaration| {", "    unnamed.extend(unreadable.into_iter().take(0).map(|declaration| {", T),
    ("H5 no version keeps a range of empty", H, "                    (_, None) => (String::new(), Vec::new()),", "                    (_, None) => (String::new(), vec![String::new()]),", T),
    ("H6 a versionless lock entry overrides Chart.yaml", H, "                if let Some(v) = &locked.version {\n                    return (Some(v.clone()), ChartDepSource::ChartLock);\n                }", "                return (locked.version.clone(), ChartDepSource::ChartLock);", T),
    ("H7 a dependency has no source", H, "        let source_file = if matches!(source_kind, ChartDepSource::ChartLock) {", "        let source_file = if true { String::new() } else if matches!(source_kind, ChartDepSource::ChartLock) {", T),
    ("H8 an image carries the dependency's reason", H, "                    let reason = if image_ref.source_path == RENDERED_SOURCE_PATH { REASON_IMAGE_RENDERED } else { REASON_IMAGE };", "                    let reason = REASON_DEPENDENCY;", T),
    ("H9 helm's unread declarations degrade helm only", C, '        "helm" => ["helm", "docker", "oci"].map(str::to_string).to_vec(),', '        "helm-x" => ["helm", "docker", "oci"].map(str::to_string).to_vec(),', T),
    ("G1 the platform stays in the version", G, "    match version.split_once('-') {", "    match version.split_once('#') {", T),
    ("G2 variants are not folded", G, "                    match doc.specs.iter().position(|s| s.name == name && s.version == version && s.kind == section) {", "                    match None::<usize> {", T),
    ("G3 children attach to the last spec", G, "                if let Some(last) = current.and_then(|i| doc.specs.get_mut(i)) {", "                if let Some(last) = doc.specs.last_mut() {", T),
    ("G4 platforms written by count, not by kind", G, '    if platforms.iter().any(|p| p != "ruby") {', "    if platforms.len() > 1 {", T),
    ("P1 dots are kept", P, "        if matches!(c, '-' | '_' | '.') {", "        if matches!(c, '-' | '_') {", T),
    ("P2 separator runs are not collapsed", P, "            if !in_separator_run {\n                out.push('-');\n            }", "            out.push('-');", T),
    ("P3 the covered set keys raw names", P, "        entries.iter().map(|e| normalize_pypi_name_for_purl(&e.name)).collect();", "        entries.iter().map(|e| e.name.clone()).collect();", T),
    ("P4 a declaration is checked by its raw name", P, "            if covered_names.insert(normalize_pypi_name_for_purl(&entry.name))", "            if covered_names.insert(entry.name.clone())", T),
    ("P5 the lockfile is never named", P, "                if let Some(reason) = beside {", "                if let Some(reason) = None::<&str> {", T),
    ("A1 the member name is not registered", A, "        register_member(&dir, name);", "        let _ = name;", T),
    ("A2 a nested member is named after its own archive", A, "        let name = member_name(root).unwrap_or_else(|| MemberName::of(&candidate.rel));", "        let name = MemberName::of(&candidate.rel);", T),
    ("A3 the version splits at the first digit-led part", A, "            .map(|(i, _)| i)\n            .next_back();", "            .map(|(i, _)| i)\n            .next();", T),
    ("A4 a .gem name is split", A, '        if suffix == Some(".gem") {', '        if suffix == Some(".gemx") {', T),
    ("A5 the tarball version is not used", G, "    if version == M216_VERSION_PLACEHOLDER {", "    if false {", T),
    ("A6 a member root keeps its directory name", A, "        Some(m) => Some(m.name),", "        Some(_) => dir.file_name().and_then(|n| n.to_str()).map(str::to_string),", T),
]
