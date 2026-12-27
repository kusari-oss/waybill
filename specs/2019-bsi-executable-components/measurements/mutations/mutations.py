"""Spec 2019's mutations: (id, file, old, new, nextest args). Each `old`
occurs exactly once in its file (scripts/verify/mutate.py checks). Decision points only."""
O = "waybill-cli/src/scan_fs/package_db/owned_files.rs"
P = "waybill-cli/src/cli/command_passes.rs"
A = ["--lib", "--bins", "--test", "it", "-E", "test(/bsi_owned_files::|owned_files::tests|command_passes::tests/)"]
M = [
    ("G1 runs without the profile", P, "        if s.profile != Some(crate::generate::bsi::Profile::BsiTr03183) {", "        if false {", A),
    ("G2 runs on a non-installed tree", P, "        if !matches!(s.test_scope_inputs.installed_tree, InstalledTree::Image | InstalledTree::Recognised) {", "        if false {", A),
    ("G3 runs after the file tier", P, "    Step::Pass(&BSI_OWNED_FILES),\n    Step::Pass(&RESOLVED_PHASE),", "    Step::Pass(&RESOLVED_PHASE),\n    Step::Pass(&BSI_OWNED_FILES),", A),
    ("C1 no magic", O, '    if head.starts_with(b"\\x7fELF") || head.starts_with(b"MZ") || MACH_O.iter().any(|m| head.starts_with(m)) {', "    if false {", A),
    ("C2 no #!", O, '    if head.starts_with(b"#!") {', "    if false {", A),
    ("C3 no extension", O, "    INTERPRETED_EXTENSIONS.contains(&ext).then_some(Executable::Extension)", "    let _ = ext;\n    None", A),
    ("L1 no multiarch list", O, '        candidates.push(root.join(dir).join(format!("{name}:{a}.list")));', "        let _ = a;", A),
    ("L2 alpm unread", O, '            "alpm" => alpm.get(name).cloned().unwrap_or_default(),', '            "alpm" => { let _ = &alpm; Vec::new() }', A),
    ("L3 opkg unread", O, '                .map(|d| dpkg_list(root, d, name, c.purl.qualifier("arch").as_deref()))', '                .map(|_| Vec::new())', A),
    ("L4 pip unread", O, "                let Some(dist_info) = dist_info_of(root, c) else { continue };", "                let Some(dist_info) = dist_info_of(root, c).filter(|_| false) else { continue };", A),
    ("S1 symlinks followed", O, "            let Ok(meta) = std::fs::symlink_metadata(&abs) else {", "            let Ok(meta) = std::fs::metadata(&abs) else {", A),
    ("D1 a copy is dropped", O, "        paths.push(rel.to_string());\n        paths.sort();", "        let _ = rel;", A),
    ("D2 an existing component is duplicated", O, "            if have_hashes.contains(&digests.sha256) {", "            if false {", A),
    ("X2 a symlinked directory is followed out", O, "            if !std::fs::canonicalize(&abs).is_ok_and(|c| c.starts_with(&canonical_root)) {", "            if false {", A),
    ("N1 not nested", O, "        parent_purl: Some(owner.as_str().to_string()),", "        parent_purl: { let _ = owner; None },", A),
]
