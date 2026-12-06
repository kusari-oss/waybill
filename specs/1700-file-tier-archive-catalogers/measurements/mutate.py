"""Spec 1700 mutations. Each: back up, mutate, run the named tests, record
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
FT = S + "file_tier/mod.rs"
OUTER = S + "mod.rs"
DISPATCH = S + "catalog/dispatch.rs"
INPUTS = S + "catalog/inputs.rs"
BUILTIN = S + "catalog/builtin.rs"
CMD = R + "waybill-cli/src/cli/scan_cmd.rs"
U = ["s1700"]
T = ["--test", "file_tier_archive_catalogers"]
REACH = ["--test", "cataloger_reachability"]
ALL = U + T

M = [
    # Phase and dispatch
    ("M1 the phase check is removed", INPUTS,
     "catalogers.iter().partition(|c| c.phase() == phase);", "catalogers.iter().partition(|_| true);", ALL),
    ("M2 run_resolved returns nothing", DISPATCH,
     "    outputs.add_failures(failures);\n    Ok(outputs)\n}",
     "    outputs.add_failures(failures);\n    let _ = outputs;\n    Ok(CatalogOutputs::default())\n}", ALL),
    ("M3 the resolved list is empty", BUILTIN,
     "pub(crate) const RESOLVED_CATALOGERS: &[&dyn Cataloger] = &[&crate::scan_fs::file_tier::FileTierCataloger];",
     "pub(crate) const RESOLVED_CATALOGERS: &[&dyn Cataloger] = &[];", ALL),
    ("M4 the file tier is listed in the scan's tree list", BUILTIN,
     "    all.push(&crate::scan_fs::binary::BinaryTierCataloger);",
     "    all.push(&crate::scan_fs::binary::BinaryTierCataloger);\n    all.push(&crate::scan_fs::file_tier::FileTierCataloger);", ALL),
    # File tier output
    ("M5 the file tier returns no components", FT,
     "            .with_components(components, Vec::new())", "            .with_components({ let _: Vec<waybill_common::resolution::ResolvedComponent> = components; Vec::new() }, Vec::new())", ALL),
    ("M6 the file tier returns no counters", FT,
     "            .with_fact(&WALKER_STATS, stats))", "            .with_fact(&WALKER_STATS, { let _ = stats; walker::WalkerStats::default() }))", ALL),
    ("M7 the scan site does not take the counters", CMD,
     "        if let Some(stats) = outputs.resolve(&scan_fs::file_tier::WALKER_STATS) {\n            file_inventory_stats = Some(stats);\n        }",
     "        let _ = outputs.resolve(&scan_fs::file_tier::WALKER_STATS);", T),
    ("M8 the scan site's resolved set is empty", CMD,
     "            let resolved = scan_fs::catalog::ResolvedSet {\n                components: &components,",
     "            let resolved = scan_fs::catalog::ResolvedSet {\n                components: &[],", T),
    # File tier inputs
    ("M9 a member's scan keeps the scan's exclusions", OUTER,
     "        ScanRequest { root: dir, scan_target_name: None, exclude_set: &NO_EXCLUSIONS, ..*self }",
     "        ScanRequest { root: dir, scan_target_name: None, ..*self }", ALL),
    ("M10 the accounted paths are ignored", FT,
     "            _ => dedupe::DedupeIndex::build(ctx.resolved.components)\n                .with_claimed_paths(ctx.resolved.accounted),",
     "            _ => dedupe::DedupeIndex::build(ctx.resolved.components),", ALL),
    ("M11 full mode de-duplicates", FT,
     "            FileInventoryMode::Full => dedupe::DedupeIndex::default(),\n",
     "", ALL),
    ("M12 the source-shape restriction is ignored", FT,
     "            FileInventoryMode::SourceTree { restriction } => Some(restriction.as_ref()),",
     "            FileInventoryMode::SourceTree { restriction: _ } => Some(None),", ALL),
    ("M13 skip_build_dirs is inverted", FT,
     "        Ok(FileTierOptions { mode, size_limit_bytes, skip_build_dirs: !image_scan })",
     "        Ok(FileTierOptions { mode, size_limit_bytes, skip_build_dirs: image_scan })", ALL),
    ("M14 the root-excluded check is removed", FT,
     "        if root_excluded {\n            tracing::info!(",
     "        if root_excluded && false {\n            tracing::info!(", ALL),
    # Descent
    ("M15 a member's scan skips the resolved phase", OUTER,
     "    result.components.extend(rest.components);\n    result.relationships.extend(rest.relationships);\n    Ok(result)",
     "    let _ = rest;\n    Ok(result)", ALL),
    ("M16 a member's scan keeps the scan-target name", OUTER,
     "        ScanRequest { root: dir, scan_target_name: None, exclude_set: &NO_EXCLUSIONS, ..*self }",
     "        ScanRequest { root: dir, exclude_set: &NO_EXCLUSIONS, ..*self }", ALL),
    ("M17 the scan does not descend", OUTER,
     "    archive::descend(&mut result, request.root, &request.archive_budget, &rescan);",
     "    let _ = &rescan;", ALL),
    # Failures and status
    ("M18 the exit status is decided before the resolved phase", CMD,
     [("    crate::generate::root_selector::mark_uncontained(&mut components, &cataloger_failures, &root_path, scan_mode);\n",
       "    crate::generate::root_selector::mark_uncontained(&mut components, &cataloger_failures, &root_path, scan_mode);\n    let exit_status = lost_reader_status(&cataloger_failures, args.fail_on_lost_reader);\n"),
      ("    let exit_status = lost_reader_status(&cataloger_failures, args.fail_on_lost_reader);\n\n    // Spec 1533",
       "\n    // Spec 1533")], REACH + T),
    ("M19 the scan site drops the resolved phase's failures", CMD,
     "        cataloger_failures.extend(outputs.take_failures());\n        let rest = outputs.finish();",
     "        let _ = outputs.take_failures();\n        let rest = outputs.finish();", REACH + T),
    ("M20 a member's scan drops the resolved phase's failures", OUTER,
     "    result.cataloger_failures.extend(outputs.take_failures());",
     "    let _ = outputs.take_failures();", REACH + T),
    ("M21 run_resolved keeps a main module", DISPATCH,
     "        let main_module = output.components.iter().any(crate::generate::root_selector::is_main_module);",
     "        let main_module = false && output.components.iter().any(crate::generate::root_selector::is_main_module);", U),
    ("M22 run_resolved keeps package entries", DISPATCH,
     "        let entries = !output.entries.is_empty();", "        let entries = false && !output.entries.is_empty();", U),
    ("M23 the scan command calls the walker directly again", CMD,
     "    let mut file_inventory_stats: Option<scan_fs::file_tier::walker::WalkerStats> = None;\n",
     "    let mut file_inventory_stats: Option<scan_fs::file_tier::walker::WalkerStats> = None;\n    if false {\n        let _ = scan_fs::file_tier::walker::walk_file_tier(&root_path, todo!());\n    }\n", REACH),
]
out = open(sys.argv[1], "a")
ONLY = sys.argv[2:]
for name, f, old, new, *rest in M:
    tests = rest[0] if rest else new
    if ONLY and name.split()[0] not in ONLY:
        continue
    edits = old if isinstance(old, list) else [(old, new)]
    bak = f + ".mutbak"
    shutil.copyfile(f, bak)
    t = open(f).read()
    for a, b in edits:
        assert t.count(a) == 1, (name, a[:60], t.count(a))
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
