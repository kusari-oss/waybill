"""Spec 1694 mutations. Each: back up, mutate one place, run the named
tests, record which failed, restore with cp, confirm with cmp.

Usage: python3 -I -B mutate.py <out file> [M<n> ...]

Unit-test name filters run against the binary's own tests (`--bins`) and
each integration test file runs as its own command (a name filter and a
`--test` selector in one command are ANDed and can match nothing). A
mutation for which no test ran, or which does not compile, is an error.
"""
import filecmp
import os
import shutil
import subprocess
import sys

R = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", "..")) + "/"
S = R + "waybill-cli/src/"
PDB = S + "scan_fs/package_db/mod.rs"
BASE = ["--test", "five_readers"]
GO = BASE + ["--test", "scan_go"]
TAKE = "out.extend(shared_pilot.catalog.take_entries(crate::scan_fs::walk_registry::ReaderId::%s));"
DROP = "let _ = shared_pilot.catalog.take_entries(crate::scan_fs::walk_registry::ReaderId::%s);"
M = [
    ("M1 yocto's entries are not taken", PDB, TAKE % "YOCTO_LAYERS", DROP % "YOCTO_LAYERS", BASE),
    ("M2 pants_go's entries are not taken", PDB, TAKE % "PANTS_GO", DROP % "PANTS_GO", BASE),
    ("M3 golang's entries are not taken", PDB,
     "let golang_entries = shared_pilot.catalog.take_entries(crate::scan_fs::walk_registry::ReaderId::GOLANG);",
     "let golang_entries: Vec<PackageDbEntry> = Vec::new();\n    " + DROP % "GOLANG", BASE),
    ("M4 rpm_file's entries are not taken", PDB, TAKE % "RPM_FILE", DROP % "RPM_FILE", BASE),
    ("M5 ipk_file's entries are not taken", PDB, TAKE % "IPK_FILE", DROP % "IPK_FILE", BASE),
    ("M6 golang's signals are replaced by the default", PDB,
     "let go_signals = shared_pilot.catalog.resolve(&golang::SIGNALS).unwrap_or_default();",
     "let go_signals = golang::GoScanSignals::default();\n    let _ = shared_pilot.catalog.resolve(&golang::SIGNALS);", GO),
    ("M7 signals: graph completeness dropped", PDB,
     "diagnostics.go_graph_completeness = go_signals.graph_completeness;",
     "diagnostics.go_graph_completeness = Default::default();", GO),
    ("M8 signals: graph-completeness reasons dropped", PDB,
     "if !go_signals.graph_completeness_reasons.is_empty() {",
     "if false && !go_signals.graph_completeness_reasons.is_empty() {", GO),
    ("M9 signals: transitive coverage dropped", PDB,
     "diagnostics.go_transitive_coverage = go_signals.go_transitive_coverage;",
     "diagnostics.go_transitive_coverage = Default::default();", GO),
    ("M10 signals: fallback count zeroed", PDB,
     "diagnostics.gosum_fallback_count = Some(go_signals.gosum_fallback_count);",
     "diagnostics.gosum_fallback_count = Some(0);", GO),
    ("M11 signals: cache warming dropped", PDB,
     "diagnostics.go_cache_warming = go_signals.cache_warming.clone();",
     "diagnostics.go_cache_warming = None;", GO + ["--test", "warm_go_cache"]),
    ("M12 signals: workspace mode dropped", PDB,
     "diagnostics.go_workspace_mode = go_signals.workspace_mode;",
     "diagnostics.go_workspace_mode = Default::default();", GO + ["--test", "go_workspace_edges"]),
    ("M13 signals: toolchain roots dropped", PDB,
     "if !go_signals.toolchain_roots_detected.is_empty() {",
     "if false && !go_signals.toolchain_roots_detected.is_empty() {", GO + ["--test", "goroot_skip"]),
    ("M14 signals: production imports emptied", PDB,
     "        &go_signals.production_imports,\n",
     "        &Default::default(),\n", GO),
    ("M15 signals: test-only imports emptied", PDB,
     "        &go_signals.test_only_imports,\n",
     "        &Default::default(),\n", GO),
    ("M16 signals: main modules not used by the filter", PDB,
     "    apply_go_main_module_filter(&mut out, &main_modules);",
     "    let _ = &main_modules;\n    apply_go_main_module_filter(&mut out, &go_binary_main_modules.iter().cloned().collect::<std::collections::HashSet<String>>());", GO),
    ("M17 the Pants Go BUILD paths are not taken", PDB,
     "let pants_go_build_files = shared_pilot.catalog.resolve(&pants_go::BUILD_FILES).unwrap_or_default();",
     "let pants_go_build_files: Vec<std::path::PathBuf> = Vec::new();\n    let _ = shared_pilot.catalog.resolve(&pants_go::BUILD_FILES);",
     BASE + ["--test", "pants_go_reader"]),
    ("M18 the rpm size cap does not reach the reader", S + "scan_fs/catalog/context.rs",
     "            .filter(|&v: &u64| v > 0)\n            .unwrap_or(rpm_file::DEFAULT_RPM_FILE_BYTES),",
     "            .filter(|&v: &u64| v > u64::MAX - 1)\n            .unwrap_or(rpm_file::DEFAULT_RPM_FILE_BYTES),",
     BASE + ["the_rpm_configuration_keeps"]),
    ("M19 the rpm distribution override does not reach the reader", S + "scan_fs/catalog/context.rs",
     'distro_override: std::env::var("WAYBILL_RPM_DISTRO").ok().filter(|s| !s.is_empty()),',
     'distro_override: std::env::var("WAYBILL_RPM_DISTRO").ok().filter(|s| s.is_empty() && !s.is_empty()),',
     BASE + ["the_rpm_configuration_keeps"]),
    ("M20 the distribution version does not reach the reader", PDB,
     "CatalogContext { distro_version: distro_version.as_deref(), ..*ctx };",
     "CatalogContext { distro_version: None, ..*ctx };", BASE),
    ("M21 the rpm reader ignores the context's configuration", S + "scan_fs/package_db/rpm_file.rs",
     "registration(ctx.root, ctx.distro_version, ctx.rpm)",
     "registration(ctx.root, ctx.distro_version, &RpmReaderConfig { cap_bytes: DEFAULT_RPM_FILE_BYTES, distro_override: None })",
     BASE),
    ("M22 the dispatcher does not prepend walked entries", S + "scan_fs/catalog/dispatch.rs",
     "                if !pushed.is_empty() {",
     "                if false && !pushed.is_empty() {",
     ["pushed_entries_lead", "entries_pushed_during_the_walk"] + BASE),
    ("M23 a failed cataloger's walked entries stay in the map", S + "scan_fs/catalog/dispatch.rs",
     "        let pushed = walked.remove(&id).unwrap_or_default();",
     "        let pushed = if result.is_ok() { walked.remove(&id).unwrap_or_default() } else { Vec::new() };",
     ["a_failed_cataloger_keeps_no_pushed"]),
    ("M24 the Go reader ignores the context's options", S + "scan_fs/package_db/golang/legacy.rs",
     "read_with_options(ctx.root, ctx.exclude_set, listed, ctx.go);",
     "read_with_options(ctx.root, ctx.exclude_set, listed, &GoOptions { no_proxy_fetch: false, warm_cache_mode: crate::scan_fs::package_db::golang::warm_cache::CacheWarmingMode::Off, warm_cache_concurrency: 4 });",
     ["--test", "warm_go_cache", "--test", "go_proxy_fetch_bounds"]),
    ("M25 the Go options read nothing from the environment", S + "scan_fs/catalog/context.rs",
     'no_proxy_fetch: std::env::var("WAYBILL_NO_GO_PROXY_FETCH").map(|v| !v.is_empty() && v != "0").unwrap_or(false),',
     'no_proxy_fetch: false,',
     ["the_go_options_keep"]),
    ("M26 yocto is given an empty list instead of none", S + "scan_fs/package_db/yocto/mod.rs",
     "let listed = |paths: Vec<PathBuf>| (!paths.is_empty()).then_some(paths);",
     "let listed = |paths: Vec<PathBuf>| Some(paths);",
     BASE + ["--test", "scan_yocto_recipe", "--test", "yocto_recipe_enrich_us4_bbappend"]),
    ("M27 pants_go returns no BUILD paths", S + "scan_fs/package_db/pants_go/mod.rs",
     "            .with_fact(&BUILD_FILES, build_files))",
     "            .with_fact(&BUILD_FILES, { let _ = build_files; Vec::new() }))",
     BASE + ["--test", "pants_go_reader"]),
]
out = open(sys.argv[1], "a")
ONLY = sys.argv[2:]
for name, f, old, new, tests in M:
    if ONLY and name.split()[0] not in ONLY:
        continue
    bak = f + ".mutbak"
    shutil.copyfile(f, bak)
    t = open(f).read()
    assert t.count(old) == 1, (name, t.count(old))
    open(f, "w").write(t.replace(old, new))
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
