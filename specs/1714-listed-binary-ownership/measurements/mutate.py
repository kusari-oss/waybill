"""Spec 1714 T028: mutations, each applied alone and run against the named test.

Run from the repository root:
    python3 -I -B specs/1714-listed-binary-ownership/measurements/mutate.py [ids…]
Each file is backed up with a copy, restored with a copy (never git), and
compared byte for byte. A mutation is killed when its test fails.
"""
import filecmp, os, re, shutil, subprocess, sys

C = "waybill-cli/src/scan_fs/package_db/installed_lib/contain.rs"
V = "waybill-cli/src/scan_fs/package_db/installed_lib/vendored.rs"
R = "waybill-cli/src/scan_fs/package_db/installed_lib/resolve.rs"
K = "waybill-cli/src/scan_fs/package_db/installed_lib/pkgconfig.rs"
E = "waybill-cli/src/scan_fs/binary/embedded_paths.rs"
O = "waybill-cli/src/generate/orphan_reason.rs"
J = "waybill-cli/src/scan_fs/package_db/therock/join.rs"
M = "waybill-cli/src/scan_fs/mod.rs"
P = "waybill-cli/src/resolve/scope_propagation.rs"

# (id, what, [(file, old, new), …], test name filter)
MUTATIONS = [
    ("a", "containment skips submodule listers", [(C,
     "    for e in entries {\n        let Some(items) = e.extra_annotations.get(EMBEDDED_PATH_BINARIES)",
     "    for e in entries {\n        if e.extra_annotations.contains_key(\"waybill:therock-submodule\") {\n            continue;\n        }\n        let Some(items) = e.extra_annotations.get(EMBEDDED_PATH_BINARIES)")],
     "s1714_us1_a_submodule_contains_its_binary"),
    ("b", "a second lister gets no copy", [(C,
     "        for other in owners {", "        for other in owners.take(0) {")],
     "s1714_us1_two_listers_one_copy_each"),
    ("c", "the already-contained check removed", [(C,
     "        if e.parent_purl.is_some() {\n            cov.already_contained += 1;\n            continue;\n        }\n", "")],
     "an_already_contained_binary_is_left_and_a_bundled_item_contains"),
    ("d", "contained-in-orphan decided after the binary-derived fallback", [(O,
     "                } else if c.parent_purl.is_some()\n                    && !((c.sbom_tier",
     "                } else if false && c.parent_purl.is_some()\n                    && !((c.sbom_tier")],
     "s1714_a_component_in_an_orphan_container_is_contained_in_orphan"),
    ("e", "pcfiledir left undefined", [(K,
     '        vars.insert("pcfiledir".to_string(), dir.to_string());', "        let _ = dir;")],
     "s1714_us2_link_names_attribute_their_files"),
    ("f", "Libs.private read", [(K,
     '                "Libs" => libs = link_names(&value),', '                "Libs" | "Libs.private" => libs.extend(link_names(&value)),')],
     "s1714_libs_private_is_not_read"),
    ("g", "the -l match restricted to shared libraries", [(R,
     "    for b in binaries.iter().filter(|b| b.binary_class.is_some()) {\n        for candidate in std::iter::once(&b.source_path).chain(&b.extra_source_paths) {\n            let Some(rel) = location::relative_to_root(&lexical(",
     "    for b in binaries.iter().filter(|b| b.binary_class.is_some() && b.binary_role == Some(BinaryRole::SharedLibrary)) {\n        for candidate in std::iter::once(&b.source_path).chain(&b.extra_source_paths) {\n            let Some(rel) = location::relative_to_root(&lexical(")],
     "s1714_l_names_a_file_whatever_its_role"),
    ("h", "-L outside the root accepted", [(R,
     "            if let Some(rel) = location::relative_to_root(&lexical(d), scan_root) {",
     "            if let Some(rel) = location::relative_to_root(&lexical(d), scan_root)\n                .or_else(|| lexical(d).strip_prefix(\"/\").ok().map(Path::to_path_buf))\n            {")],
     "s1714_a_directory_outside_the_root_attributes_nothing"),
    ("i", "sole_tree accepts a path outside the tree", [(E,
     "                    None => unchained = true,", "                    None => {}")],
     "s1714_no_sole_tree"),
    ("j", "header paths count toward sole_tree", [(E,
     "            if kind == Kind::Compiled {\n                sysdeps_dirs.extend",
     "            if kind == Kind::Compiled || kind == Kind::Header {\n                sysdeps_dirs.extend")],
     "s1714_headers_and_toolchain_paths_are_ignored"),
    ("k", "the project match skipped (any record)", [(V,
     "{ None } else { records.get(project) };", "{ None } else { records.values().next() };")],
     "no_record_marks_the_build"),
    ("l", "the vendoring project matched by substring", [(V,
     "{ None } else { records.get(project) };",
     "{ None } else { records.iter().find(|(k, _)| project.contains(k.as_str())).map(|(_, v)| v) };")],
     "a_record_named_by_a_substring_does_not_match"),
    ("m", "sysdeps_dir accepts two directories", [(E,
     "    if sysdeps_dirs.len() == 1 {", "    if !sysdeps_dirs.is_empty() {")],
     "s1714_sysdeps_dir"),
    ("n", "sysdeps_dir consulted before the table", [(J,
     "        let name: String = match SYSDEPS_NAMES.iter().find(|(x, _)| *x == stem) {\n"
     "            Some(&(_, name)) => name.to_string(),\n"
     "            None => match findings.get(&e.source_path).and_then(|f| f.sysdeps_dir.clone()) {\n"
     "                Some(dir) => dir,\n"
     "                None => continue,\n"
     "            },\n"
     "        };",
     "        let name: String = match findings.get(&e.source_path).and_then(|f| f.sysdeps_dir.clone()) {\n"
     "            Some(dir) => dir,\n"
     "            None => match SYSDEPS_NAMES.iter().find(|(x, _)| *x == stem) {\n"
     "                Some(&(_, name)) => name.to_string(),\n"
     "                None => continue,\n"
     "            },\n"
     "        };")],
     "s1714_sysdeps_names_table_first_then_build_directory"),
    ("p", "a listed or attributed binary given its project as a further owner", [(V,
     "        if e.parent_purl.is_some() || is_listed || owners.contains_key(&key) {\n            cov.already_owned += 1;\n            continue;\n        }\n", "")],
     "an_owned_build_is_left"),
    ("q", "unrecorded-vendoring-project given to a build that has a container", [
     (O, "                } else if c.parent_purl.is_some()\n                    && !((c.sbom_tier",
         "                } else if c.parent_purl.is_some()\n                    && !c.extra_annotations.contains_key(crate::scan_fs::package_db::installed_lib::vendored::VENDORING_PROJECT_KEY)\n                    && !((c.sbom_tier"),
     (O, "                } else if c.parent_purl.is_none()\n                    && c.extra_annotations\n",
         "                } else if c.extra_annotations\n")],
     "s1714_an_uncontained_vendored_tree_build_is_unrecorded_vendoring_project"),
    ("r", "a record-attributed file keeps spec 1705's dependsOn edge", [(M,
     "            if let Some(c) = coverage.as_mut() {\n                c.file_package_containment = file_containment;\n            }",
     "            if let Some(c) = coverage.as_mut() {\n                c.file_package_containment = file_containment;\n            }\n"
     "            for ((purl, sp), os) in &file_owners {\n"
     "                if let Some(e) = db_entries.iter_mut().find(|e| e.purl.as_str() == purl && &e.source_path == sp) {\n"
     "                    e.depends.extend(os.iter().cloned());\n"
     "                }\n"
     "            }")],
     "s1714_us1_owners_contain_their_binaries"),
    ("s", "shipped_packages ignores containment", [(P,
     "        .chain(containers)\n", "        .chain(containers.take(0))\n")],
     "s1713_a_package_with_a_shipped_file_is_not_development"),
    ("t", "records disagreeing on version contain the file anyway", [(R,
     "        if versions.len() > 1 || (versionless_only && owners.len() > 1) {",
     "        if versionless_only && owners.len() > 1 {")],
     "s1714_us1_owners_contain_their_binaries"),
    ("u", ".C not a compiled suffix", [(E,
     '"hip", "cu", "C", "cp", "CPP"]', '"hip", "cu", "cp", "CPP"]')],
     "s1714_cxx_suffixes_are_compiled"),
    ("v", "a Libs: line naming two in-tree libraries attributes both", [(R,
     "        if per_name.len() > 1 {\n            cov.several_libraries += 1;\n            continue;\n        }\n        let Some((_, files)) = per_name.into_iter().next() else { continue };",
     "        let files: BTreeSet<(&str, &str)> = per_name.into_values().flatten().collect();\n        if files.is_empty() {\n            continue;\n        }")],
     "s1714_a_line_naming_two_libraries_attributes_nothing"),
    ("w", "-l overrides an attribution by record name", [(R,
     "            if already.contains(source) {\n                cov.already_attributed += 1;\n                continue;\n            }\n", "")],
     "s1714_l_never_overrides_a_record_name"),
    # T025's three fixes.
    ("x", "programs qualify as vendored-tree builds", [(V,
     "        if !matches!(e.binary_role, Some(BinaryRole::SharedLibrary | BinaryRole::StaticLibrary)) {",
     "        if false && !matches!(e.binary_role, Some(BinaryRole::SharedLibrary | BinaryRole::StaticLibrary)) {")],
     "only_libraries_qualify"),
    ("y", "a bundled C227 item skipped again", [(C,
     "        for item in items {\n            if let Some(path) = item.get(\"path\").and_then(|p| p.as_str()) {",
     "        for item in items {\n            if item.get(\"bundled\").and_then(|b| b.as_bool()) == Some(true) {\n                continue;\n            }\n            if let Some(path) = item.get(\"path\").and_then(|p| p.as_str()) {")],
     "an_already_contained_binary_is_left_and_a_bundled_item_contains"),
    ("z", "the occurrence union applied to every PURL", [("waybill-cli/src/resolve/deduplicator.rs",
     '    for c in components.iter().filter(|c| c.purl.as_str().contains("?file-sha256=")) {',
     "    for c in components.iter() {")],
     "s1714_occurrences_are_unioned_across_same_purl_entries"),
]


def run(name):
    p = subprocess.run(["cargo", "nextest", "run", "-p", "waybill", "--color", "never", "--no-fail-fast", "-E", f"test(/{name}/)"],
                       capture_output=True, text=True)
    out = p.stdout + p.stderr
    summary = [l.strip() for l in out.splitlines() if "Summary [" in l]
    m = re.search(r"(\d+) tests? run", summary[-1]) if summary else None
    ran = int(m.group(1)) if m else 0
    text = summary[-1] if summary else "(no summary: " + " ".join(l for l in out.splitlines() if l.startswith("error"))[:300] + ")"
    return p.returncode, ran, text


only = set(sys.argv[1:])
if "--controls" in only:
    # Each filter unmutated: it must run at least one test, and pass.
    for test in sorted({t for _, _, _, t in MUTATIONS}):
        code, ran, summary = run(test)
        print(f"control {test}: {'PASS' if code == 0 and ran > 0 else 'BAD'} | {summary}", flush=True)
    sys.exit(0)
for mid, what, edits, test in MUTATIONS:
    if only and mid not in only:
        continue
    files = sorted({f for f, _, _ in edits})
    backups = {f: f + ".mutate-bak" for f in files}
    for f in files:
        shutil.copyfile(f, backups[f])
    try:
        for f, old, new in edits:
            src = open(f).read()
            assert src.count(old) == 1, (mid, f, "anchor count", src.count(old))
            open(f, "w").write(src.replace(old, new))
        code, ran, summary = run(test)
    finally:
        for f in files:
            shutil.copyfile(backups[f], f)
    for f in files:
        assert filecmp.cmp(backups[f], f, shallow=False), (mid, f, "restore failed")
        os.remove(backups[f])
    verdict = "NO TEST RAN" if ran == 0 else "KILLED" if code != 0 else "SURVIVED"
    print(f"({mid}) {what}: {verdict} by {test} | {summary}", flush=True)
