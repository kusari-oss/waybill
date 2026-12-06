"""Spec 1699 mutations. Each: back up, mutate, run the named tests, record
which failed, restore with cp, confirm with cmp.

Usage: python3 -I -B mutate.py <out file> [M<n> ...]

Unit-test name filters run against the binary's own tests (`--bins`) and
each integration test file runs as its own command (a name filter and a
`--test` selector in one command are ANDed and can match nothing). A
mutation for which no test ran, or which does not compile, is an error.
An edit is `(old, new)` or a list of them, all in one file.
"""
import filecmp
import os
import shutil
import subprocess
import sys

R = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", "..")) + "/"
S = R + "waybill-cli/src/scan_fs/"
BIN = S + "binary/mod.rs"
PDB = S + "package_db/mod.rs"
OUTER = S + "mod.rs"
DISPATCH = S + "catalog/dispatch.rs"
CONTEXT = S + "catalog/context.rs"
BUILTIN = S + "catalog/builtin.rs"
U = ["s1699"]
T = ["--test", "binary_tier_cataloger"]
MORE = ["--test", "python_owned_binaries", "--test", "binary_test_inputs", "--test", "os_readers_on_trait"]
REACH = ["--test", "cataloger_reachability"]
# The tests of the specs whose values the tier computes: embedded source
# paths and bundled trees (1534, 1687), installed-tree test scope (1533),
# the per-prefix test-input rule (1541).
EMB = ["--test", "installed_lib_embedded_paths", "--test", "nested_vendored_trees"]
SCOPE = ["--test", "installed_test_scope", "--test", "binary_test_inputs", "--test", "orphan_explanations"]
ALL = U + T
FACTS = """            .with_fact(&OWNED, owned_binaries)
            .with_fact(&ARCHIVES, archives)
            .with_fact(&EMBEDDED_FINDINGS, findings)
            .with_fact(&TEST_INPUTS, TestInputsOutcome { skipped, installed_tree }))"""

M = [
    ("M1 the cataloger returns no entries", BIN,
     "        Ok(crate::scan_fs::catalog::CatalogOutput::from_entries(entries)\n            .with_fact(&OWNED, owned_binaries)",
     "        let _ = entries;\n        Ok(crate::scan_fs::catalog::CatalogOutput::default()\n            .with_fact(&OWNED, owned_binaries)", ALL),
    ("M2 the owned binaries are returned empty", BIN,
     "            .with_fact(&OWNED, owned_binaries)", "            .with_fact(&OWNED, { let _ = owned_binaries; Vec::new() })", ALL + MORE),
    ("M3 the archives are returned empty", BIN,
     "            .with_fact(&ARCHIVES, archives)", "            .with_fact(&ARCHIVES, { let _ = archives; Default::default() })", ALL),
    ("M4 the embedded-path findings are returned empty", BIN,
     "            .with_fact(&EMBEDDED_FINDINGS, findings)", "            .with_fact(&EMBEDDED_FINDINGS, { let _ = findings; Default::default() })",
     ALL + EMB),
    ("M5 the skipped test inputs are returned empty", BIN,
     "            .with_fact(&TEST_INPUTS, TestInputsOutcome { skipped, installed_tree }))",
     "            .with_fact(&TEST_INPUTS, TestInputsOutcome { skipped: { let _ = skipped; Vec::new() }, installed_tree }))", ALL + MORE),
    ("M6 read_all leaves the tier's entries among the readers' entries", PDB,
     "        entries: shared_pilot.catalog.take_entries(crate::scan_fs::walk_registry::ReaderId::BINARY_TIER),",
     "        entries: Vec::new(),", ALL),
    ("M7 scan_path does not append the tier's entries", OUTER,
     "        db_entries.extend(binary_tier.entries);", "        let _ = binary_tier.entries;", ALL),
    ("M8 scan_path drops the owned binaries", OUTER,
     "        let owned_binaries = binary_tier.owned;", "        let owned_binaries: Vec<binary::owned::OwnedBinary> = { let _ = binary_tier.owned; Vec::new() };", ALL + MORE),
    ("M9 scan_path drops the archives", OUTER,
     "        archives = binary_tier.archives;", "        let _ = binary_tier.archives;", ALL),
    ("M10 scan_path drops the embedded-path findings", OUTER,
     "        let embedded_findings = binary_tier.embedded_findings;",
     "        let embedded_findings: std::collections::BTreeMap<String, binary::embedded_paths::EmbeddedPathFinding> = { let _ = binary_tier.embedded_findings; Default::default() };",
     ALL + EMB),
    ("M11 scan_path drops the skipped test inputs", OUTER,
     "            binary_test_inputs_skipped = outcome.skipped;", "            let _ = outcome.skipped;", ALL + MORE),
    ("M12 the tier is handed no OS claims", DISPATCH,
     "if cataloger.reads_claims() { (&claims.all, &claims.os) }", "if cataloger.reads_claims() { (&claims.all, PathClaims::none()) }", ALL + MORE),
    ("M13 the tier is handed no claims", BIN,
     "            &ctx.claims.paths,\n            #[cfg(unix)]\n            &ctx.claims.inodes,",
     "            &Default::default(),\n            #[cfg(unix)]\n            &Default::default(),", ALL + MORE),
    ("M14 the tier ignores claims by file identity", BIN,
     "            #[cfg(unix)]\n            &ctx.claims.inodes,", "            #[cfg(unix)]\n            &Default::default(),", ALL),
    ("M15 the tier does not read the RECORD owners", BIN,
     "            Input::Present(owners) => owners,", "            Input::Present(_) => &no_owners,", ALL + MORE),
    ("M16 the tier does not read the installed-library records", BIN,
     "            Input::Present(records) => records,", "            Input::Present(_) => &no_records,", ALL + MORE + EMB + SCOPE),
    ("M17 a tree with OS claims is not an installed system", BIN,
     "    if !os_claims.paths.is_empty() || resolve::has_installed_record(records, root, os_claims) {",
     "    if resolve::has_installed_record(records, root, os_claims) {", ALL + MORE + SCOPE),
    ("M18 test inputs are skipped although an OS package database claims files", BIN,
     "            && ctx.os_claims.paths.is_empty()\n            && !ctx.include_test_binaries;",
     "            && !ctx.include_test_binaries;", ALL + MORE + SCOPE),
    ("M19 the installed prefixes are empty", BIN,
     "        let installed_prefixes = installed_lib::resolve::installed_prefixes(records, ctx.root, &os);",
     "        let installed_prefixes: Vec<std::path::PathBuf> = { let _ = &os; Vec::new() };", ALL + MORE + SCOPE),
    ("M20 the embedded-path names are empty", BIN,
     "        let embedded_names = installed_lib::resolve::versioned_names(records, ctx.root, &os);",
     "        let embedded_names: std::collections::BTreeSet<String> = Default::default();", ALL + EMB),
    ("M21 --include-test-binaries is ignored", BIN,
     "            && !ctx.include_test_binaries;", "            && true;", ALL + MORE),
    ("M22 --include-test-binaries is always on", CONTEXT,
     'std::env::var("WAYBILL_INCLUDE_TEST_BINARIES").map(|v| v == "1" || v.eq_ignore_ascii_case("true")).unwrap_or(false)',
     'std::env::var("WAYBILL_INCLUDE_TEST_BINARIES").map(|v| v == "1" || v.eq_ignore_ascii_case("true")).unwrap_or(true)', ALL + MORE),
    ("M23 the binary tier is in the default list", BUILTIN,
     "pub(crate) const BUILTIN_CATALOGERS: &[&dyn Cataloger] = &[",
     "pub(crate) const BUILTIN_CATALOGERS: &[&dyn Cataloger] = &[\n    &crate::scan_fs::binary::BinaryTierCataloger,", U + T),
    ("M24 the scan's list does not hold the binary tier", BUILTIN,
     "    all.push(&crate::scan_fs::binary::BinaryTierCataloger);", "    let _ = &crate::scan_fs::binary::BinaryTierCataloger;", ALL),
    ("M25 the tier is registered under --no-binary-scan=all", PDB,
     "    let skip_binary_tier = matches!(no_binary_scan, Some(crate::cli::scan_cmd::BinaryScanMode::All));",
     "    let skip_binary_tier = false && matches!(no_binary_scan, Some(crate::cli::scan_cmd::BinaryScanMode::All));", ALL),
    ("M26 the tier is not registered under --no-binary-scan=go either", PDB,
     "    let skip_binary_tier = matches!(no_binary_scan, Some(crate::cli::scan_cmd::BinaryScanMode::All));",
     "    let skip_binary_tier = no_binary_scan.is_some();", ALL + MORE),
    ("M27 the tier does not declare that it reads claims", BIN,
     "    fn reads_claims(&self) -> bool {\n        true\n    }\n\n    fn inputs(&self) -> &'static [crate::scan_fs::catalog::inputs::InputDecl] {\n        use crate::scan_fs::catalog::inputs::InputDecl;",
     "    fn reads_claims(&self) -> bool {\n        false\n    }\n\n    fn inputs(&self) -> &'static [crate::scan_fs::catalog::inputs::InputDecl] {\n        use crate::scan_fs::catalog::inputs::InputDecl;", ALL + MORE),
    ("M28 scan_path calls the binary tier directly again", OUTER,
     "        let binary_tier = scan_result.binary_tier;",
     "        let binary_tier = scan_result.binary_tier;\n        if false {\n            let _ = binary::read(root, &Default::default(), #[cfg(unix)] &Default::default(), &Default::default(), exclude_set, no_binary_scan, None, None);\n        }", REACH),
]
out = open(sys.argv[1], "a")
ONLY = sys.argv[2:]
for name, f, old, new, tests in M:
    if ONLY and name.split()[0] not in ONLY:
        continue
    edits = old if isinstance(old, list) else [(old, new)]
    bak = f + ".mutbak"
    shutil.copyfile(f, bak)
    t = open(f).read()
    for a, b in edits:
        assert t.count(a) == 1, (name, a[:50], t.count(a))
        t = t.replace(a, b)
    open(f, "w").write(t)
    names = [x for i, x in enumerate(tests) if x != "--test" and (i == 0 or tests[i - 1] != "--test")]
    files = [tests[i + 1] for i, x in enumerate(tests) if x == "--test"]
    base = ["cargo", "nextest", "run", "-p", "waybill", "--no-fail-fast", "--color", "never"]
    runs = [base + ["--bins", n] for n in names] + [base + ["--test", x] for x in files]
    lines = []
    for cmd in runs:
        r = subprocess.run(cmd, cwd=R, capture_output=True, text=True)
        lines += (r.stdout + r.stderr).splitlines()
    built = not any(l.startswith("error: could not compile") for l in lines)
    ran = sum(int(l.split("]")[1].split()[0]) for l in lines if l.strip().startswith("Summary ["))
    fails = sorted({l.split(") ", 1)[1].strip() for l in lines if l.strip().startswith("FAIL [") and ") " in l})
    summ = [l.strip() for l in lines if l.strip().startswith("Summary [")]
    shutil.copyfile(bak, f)
    assert filecmp.cmp(bak, f, shallow=False)
    os.remove(bak)
    assert built, f"{name}: the mutation does not compile"
    assert ran > 0, f"{name}: no test ran"
    assert len(summ) == len(runs), f"{name}: {len(runs)} commands, {len(summ)} summaries"
    out.write(f"== {name}\n   tests run={ran}; {' | '.join(summ)}\n")
    for x in fails:
        out.write(f"   FAILED: {x}\n")
    if not fails:
        out.write("   SURVIVED\n")
    out.write("   reverted (cp + cmp)\n")
    out.flush()
out.write("done\n")
