"""Spec 1713 T026: mutations, each applied alone and run against the named test.

Run from the repository root: python3 -I -B specs/1713-installed-tree-licences/measurements/mutate.py [ids…]
Each file is backed up with a copy, restored with a copy (never git), and
compared byte for byte. A mutation is killed when its test fails.
"""
import filecmp, os, shutil, subprocess, sys

A = "waybill-cli/src/scan_fs/package_db/licence_files/attach.rs"
M = "waybill-cli/src/scan_fs/package_db/licence_files/mod.rs"
T = "waybill-cli/src/scan_fs/package_db/licence_files/text.rs"
B = "waybill-cli/src/scan_fs/package_db/brew_licence.rs"
MUTATIONS = [
    ("a", "fuzzy name matching (strip - and _)", A,
     "e.name.eq_ignore_ascii_case(&name)", 'e.name.replace([\'-\', \'_\'], "").eq_ignore_ascii_case(&name.replace([\'-\', \'_\'], ""))',
     "none_several_case_prefix_and_already"),
    ("b", "the <P> condition removed", A,
     "    if prefix.is_empty() {\n        return true;\n    }", "    if true {\n        return true;\n    }",
     "s1713_us1_a_prefix_and_letter_case"),
    ("c", "several components: attach anyway", A,
     "            _ => Some(Unattached::SeveralComponents),", "            _ => None,",
     "none_several_case_prefix_and_already"),
    ("d", "an existing licence overwritten", A,
     "            (1, 0 | 1) if candidates.iter().any(|&i| !entries[i].licenses.is_empty()) => Some(Unattached::AlreadyLicensed),\n", "",
     "s1713_us1_existing_licences_and_os_claims_are_left_alone"),
    ("e", "the OS-claim filter removed", M,
     "        if crate::scan_fs::binary::is_path_claimed(", "        if false && crate::scan_fs::binary::is_path_claimed(",
     "s1713_us1_existing_licences_and_os_claims_are_left_alone"),
    ("f", "DEP-5 replaced by the free-form heuristics", "waybill-cli/src/scan_fs/package_db/copyright.rs",
     "    if !is_dep5(text) {\n        return None;\n    }", "    if !is_dep5(text) {\n        return Some(extract_licenses(text));\n    }",
     "s1713_dep5_licenses_agrees_with_read_copyright_and_skips_freeform"),
    ("g", "an invalid header accepted as an id", T,
     "        if let Ok(expr) = SpdxExpression::try_canonical(raw) {", "        if let Ok(expr) = SpdxExpression::new(raw) {",
     "s1713_us1_stated_licences_become_spdx_ids"),
    ("h", "SPDX 2.3 keeps the placeholder", "waybill-cli/src/generate/spdx/document.rs",
     "crate::scan_fs::package_db::licence_files::texts(artifacts.components)", "std::collections::BTreeMap::<String, String>::new()",
     "s1713_us1_text_licences_carry_their_text_and_file_in_every_format"),
    ("i", "SPDX 3 keeps the placeholder", "waybill-cli/src/generate/spdx/v3_document.rs",
     "&crate::scan_fs::package_db::licence_files::texts(scan.components),", "&std::collections::BTreeMap::new(),",
     "s1713_us1_text_licences_carry_their_text_and_file_in_every_format"),
    ("j", "a concluded licence set", "waybill-cli/src/scan_fs/mod.rs",
     "                licenses,\n                concluded_licenses: concluded_licenses_for_os,",
     "                concluded_licenses: { let _ = &concluded_licenses_for_os; licenses.clone() },\n                licenses,",
     "s1713_us1_concluded_only_by_the_operator"),
    ("k", "Homebrew any_of read as AND", B,
     '        Expr::Any(v) => v.iter().map(operand).collect::<Vec<_>>().join(" OR "),',
     '        Expr::Any(v) => v.iter().map(operand).collect::<Vec<_>>().join(" AND "),',
     "every_contract_form"),
    ("l", "an unsupported form accepted", B,
     "            _ => Err(UnreadFormula::UnsupportedForm),\n        }\n    }\n\n    fn list_form",
     "            _ => Ok(Expr::Id(\"MIT\".into())),\n        }\n    }\n\n    fn list_form",
     "forms_not_read"),
    ("m", "the root rung accepts a nested manifest", "waybill-cli/src/scan_fs/package_db/therock/mod.rs",
     "    if rel != ROOT_MANIFEST {\n        return;\n    }\n", "",
     "s1713_us3_operator_root_and_nested_manifest"),
    ("n", "C264 written when empty", A,
     "        if self.is_empty() {\n            return None;\n        }\n        let mut unattributed", "        let mut unattributed",
     "s1713_no_inputs"),
    ("o", "the claim check without symlink resolution", M,
     "        if crate::scan_fs::binary::is_path_claimed(\n            path,\n            &os_claims.paths,\n            #[cfg(unix)]\n            &os_claims.inodes,\n        ) {",
     "        if os_claims.paths.contains(path.as_path()) {",
     "s1713_us1_existing_licences_and_os_claims_are_left_alone"),
    ("p", "a license inside a do block read", B,
     "            if depth == 1 {", "            if depth >= 1 {",
     "forms_not_read"),
    ("q", "shipped packages not exempt from scope propagation", "waybill-cli/src/resolve/scope_propagation.rs",
     "    let shipped = shipped_packages(components, relationships);", "    let shipped: HashSet<String> = HashSet::new();",
     "s1713_a_package_with_a_shipped_file_is_not_development"),
]

def run(name):
    p = subprocess.run(["cargo", "nextest", "run", "-p", "waybill", "--color", "never", "--no-fail-fast", "-E", f"test(/{name}/)"],
                       capture_output=True, text=True)
    out = p.stdout + p.stderr
    summary = [l.strip() for l in out.splitlines() if "Summary [" in l]
    return p.returncode, summary[-1] if summary else "(no summary: " + " ".join(l for l in out.splitlines() if l.startswith("error"))[:300] + ")"

only = set(sys.argv[1:])
for mid, what, path, old, new, test in MUTATIONS:
    if only and mid not in only:
        continue
    src = open(path).read()
    assert src.count(old) == 1, (mid, "anchor count", src.count(old))
    backup = path + ".mutate-bak"
    shutil.copyfile(path, backup)
    open(path, "w").write(src.replace(old, new))
    try:
        code, summary = run(test)
    finally:
        shutil.copyfile(backup, path)
    assert filecmp.cmp(backup, path, shallow=False), (mid, "restore failed")
    os.remove(backup)
    print(f"({mid}) {what}: {'KILLED' if code != 0 else 'SURVIVED'} by {test} | {summary}", flush=True)
