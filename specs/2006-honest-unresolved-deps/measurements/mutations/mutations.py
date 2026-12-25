"""Spec 2006's mutations: (id, file, old, new, nextest args). Each `old`
occurs exactly once in its file (run.py checks). Decision points only."""
L = "waybill-cli/src/scan_fs/mod.rs"
P = "waybill-cli/src/scan_fs/package_db/"
G = "waybill-cli/src/generate/graph_completeness/mod.rs"
A = ["--lib", "--bins", "--test", "it", "-E",
     "test(/^honest_unresolved_deps::/) | test(/dependency_hints/) | test(/pip::extras/) | test(/s2006/) | test(/s1704_dedup_without_the_opkg_reader/)"]
M = [
    ("L1 the provides index is not consulted", L, "} else if let Some(provided_by) = providers(dep_name) {", "} else if let Some(provided_by) = providers(dep_name).filter(|_| false) {", A),
    ("L2 only the first provider gets an edge", L, "for to in provided_by.iter().filter(|to| **to != purl_str) {", "for to in provided_by.iter().filter(|to| **to != purl_str).take(1) {", A),
    ("L3 a member's resolving does not satisfy its group", L, "let mut satisfied = group.iter().any(|m| declared(m) && !unresolved_here.contains(m));", "let mut satisfied = group.is_empty();", A),
    ("L4 an opkg group's later members are not looked up", L, "for member in group.iter().filter(|m| !declared(m)) {", "for member in group.iter().filter(|_| false) {", A),
    ("L5 a group's members stay in C115", L, "                        unresolved_here.remove(i);", "                        let _ = i;", A),
    ("L6 an unsatisfied group is not named", L, "                    unresolved_here.push(group.join(\" | \"));", "                    let _ = &group;", A),
    ("L7 an unsatisfied group is written as a list", L, "group.join(\" | \")", "group.join(\", \")", A),
    ("L8 a repeated provider edge is kept", L, "if relationships[i].provenance.data_type == PROVIDES_EDGE && !seen.insert(", "if false && !seen.insert(", A),
    ("L9 a marker-gated miss stays in C115", L, "match package_db::dependency_hints::marker_gated(&entry.extra_annotations, name) {", "match { let _ = name; None::<&str> } {", A),
    ("E1 an extra counts as an environment marker", P + "pip/extras.rs", "r#\"extra\\s*==\\s*[\"'][^\"']+[\"']|\\band\\b|\\bor\\b|[()\\s]\"#", "r#\"\\band\\b|\\bor\\b|[()\\s]\"#", A),
    ("E2 no marker is an environment marker", P + "pip/extras.rs", "req.split_once(';').is_some_and(|(_, marker)|", "req.is_empty() && req.split_once(';').is_some_and(|(_, marker)|", A),
    ("C1 pypi is not counted", G, '&["deb", "gem", "npm", "opkg", "pypi"]', '&["deb", "gem", "npm", "opkg"]', A),
    ("C2 deb is not counted", G, '&["deb", "gem", "npm", "opkg", "pypi"]', '&["gem", "npm", "opkg", "pypi"]', A),
    ("C3 opkg is not counted", G, '&["deb", "gem", "npm", "opkg", "pypi"]', '&["deb", "gem", "npm", "pypi"]', A),
    ("R1 dpkg records no Provides", P + "dpkg.rs", '    super::dependency_hints::set_provides(&mut extra_annotations, get("provides"));', "    let _ = ();", A),
    ("R2 dpkg records no groups", P + "dpkg.rs", "    if !groups.is_empty() {", "    if false && !groups.is_empty() {", A),
    ("R3 opkg records no Provides", P + "opkg.rs", '    super::dependency_hints::set_provides(&mut extra_annotations, stanza.get("provides"));', "    let _ = ();", A),
    ("R4 the pex lock records no marker-gated requirement", P + "pants/lockfile.rs", "    super::super::dependency_hints::set_marker_gated(&mut extra_annotations, kept);", "    let _ = kept;", A),
    ("R5 dist-info records no marker-gated requirement", P + "pip/dist_info.rs", "        crate::scan_fs::package_db::dependency_hints::set_marker_gated(&mut extra_annotations, kept);", "        let _ = kept;", A),
    ("H1 a Provides name keeps its architecture", P + "dependency_hints.rs", "    name.split_once(':').map_or(name, |(before, _)| before.trim())", "    name", A),
]
