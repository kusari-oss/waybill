"""Spec 1690 mutations. Each: back up, mutate one place, run the named
tests, record which failed, restore with cp, confirm with cmp.

Usage: python3 -I -B mutate.py <out file>
"""
import filecmp
import os
import shutil
import subprocess
import sys

R = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", "..")) + "/"
SRC = R + "waybill-cli/src/scan_fs/"
PDB = SRC + "package_db/"
CAT = SRC + "catalog/"
IT = ["--test", "catalog_facts_byte_identity"]
M = [
    ("M1 Combine returns its first argument", CAT + "dispatch.rs",
     "Rule::Combine(combine) => Some(values.fold(first, combine)),",
     "Rule::Combine(_) => Some(first),", ["catalog::dispatch"]),
    ("M2 KeepFirst returns the last value", CAT + "dispatch.rs",
     "Rule::KeepFirst => Some(first),",
     "Rule::KeepFirst => Some(values.last().unwrap_or(first)),", ["catalog::dispatch"]),
    ("M3 an output with an undeclared fact is kept", CAT + "dispatch.rs",
     "if let Some(fact) = output.facts.iter().find(|f| !declared_facts.contains(&f.id)) {",
     "if let Some(fact) = output.facts.iter().find(|f| !declared_facts.contains(&f.id) && false) {",
     ["catalog::dispatch", "catalog_tests"]),
    ("M4 the haskell cataloger does not return its fact", PDB + "haskell.rs",
     "            Some(summary) => output.with_fact(&PARSE_SUMMARY, summary),",
     "            Some(_) => output,", ["catalog_tests"] + IT),
    ("M5 read_all does not read gradle's fact into diagnostics", PDB + "mod.rs",
     "    diagnostics.gradle_scan_summary = catalog.resolve(&gradle::SCAN_SUMMARY);\n",
     "", ["catalog_tests"] + IT),
    ("M6 the pants merge ignores the channel's parts", PDB + "mod.rs",
     ".chain(shared_pilot.catalog.take_fact(&pants::RESOLVE_PART).into_iter().map(|(_, part)| part)),",
     ".chain(shared_pilot.catalog.take_fact(&pants::RESOLVE_PART).into_iter().map(|(_, part)| part).take(0)),",
     ["catalog_tests"] + IT),
    ("M7 the gradle cataloger ignores the context's options", PDB + "gradle/mod.rs",
     "finalize(extract_paths(registration), ctx.root, ctx.exclude_set, ctx.gradle, ctx.offline);",
     "finalize(extract_paths(registration), ctx.root, ctx.exclude_set, &GradleOptions::OFF, ctx.offline);",
     ["--test", "gradle_options_context"]),
    ("M8 gradle_options_from_env ignores the resolve variable", CAT + "context.rs",
     'resolve: env_flag("WAYBILL_GRADLE_RESOLVE"),', "resolve: false,",
     ["--test", "gradle_options_context"]),
    ("M9 gradle and gem swapped in BUILTIN_CATALOGERS", CAT + "builtin.rs",
     "    &gradle::GradleCataloger,\n    &gem::GemCataloger,\n",
     "    &gem::GemCataloger,\n    &gradle::GradleCataloger,\n", ["catalog_tests"]),
    ("M10 a declaration removed from DECLARED_FACTS", CAT + "facts.rs",
     '&["gradle-scan-summary", "haskell-parse-summary", "pants-resolve-part"];',
     '&["gradle-scan-summary", "haskell-parse-summary"];', ["catalog::facts", "catalog_tests"] + IT),
    ("M11 the gradle reader reads a flag-set variable", PDB + "gradle/mod.rs",
     "        gradle_resolve: options.resolve,",
     '        gradle_resolve: options.resolve || std::env::var("WAYBILL_GRADLE_RESOLVE").is_ok_and(|v| v == "2"),',
     ["--test", "cataloger_reachability"]),
    ("M12 the gradle and pants_jvm splices swapped", PDB + "mod.rs", None, None, ["catalog_tests"]),
    ("M13 the context's offline is not passed to gradle", PDB + "gradle/mod.rs",
     "ctx.root, ctx.exclude_set, ctx.gradle, ctx.offline);",
     "ctx.root, ctx.exclude_set, ctx.gradle, false);", ["--test", "gradle_options_context", "--test", "gradle_ladder"]),
]
TAKE = "out.extend(shared_pilot.catalog.take_entries(crate::scan_fs::walk_registry::ReaderId::%s));"
out = open(sys.argv[1], "w")
ONLY = sys.argv[2:]
for name, f, old, new, tests in M:
    if ONLY and name.split()[0] not in ONLY:
        continue
    bak = f + ".mutbak"
    shutil.copyfile(f, bak)
    t = open(f).read()
    if old is None:
        a, b = TAKE % "GRADLE", TAKE % "PANTS_JVM"
        assert t.count(a) == 1 and t.count(b) == 1
        t = t.replace(a, "@@A@@").replace(b, a).replace("@@A@@", b)
    else:
        assert t.count(old) == 1, (name, t.count(old))
        t = t.replace(old, new)
    open(f, "w").write(t)
    # A name filter and a `--test` selector in one command are ANDed and can
    # match nothing, so each selector runs as its own command; a mutation
    # with no test run at all is an error, not a pass.
    names = [x for x in tests if x != "--test" and (tests.index(x) == 0 or tests[tests.index(x) - 1] != "--test")]
    files = [tests[i + 1] for i, x in enumerate(tests) if x == "--test"]
    base = ["cargo", "nextest", "run", "-p", "waybill", "--no-fail-fast", "--color", "never"]
    runs = ([base + names] if names else []) + [base + ["--test", f] for f in files]
    lines = []
    r = None
    for cmd in runs:
        r = subprocess.run(cmd, cwd=R, capture_output=True, text=True)
        lines += (r.stdout + r.stderr).splitlines()
    ran = sum(int(l.split("]")[1].split()[0]) for l in lines if l.strip().startswith("Summary ["))
    assert ran > 0, f"{name}: no test ran"
    fails = sorted({l.split(") ", 1)[1].strip() for l in lines if l.strip().startswith("FAIL [") and ") " in l})
    summ = [l.strip() for l in lines if l.strip().startswith("Summary [")]
    built = not any(l.startswith("error: could not compile") for l in lines)
    out.write(f"== {name}\n   built={built} tests run={ran}; {' | '.join(summ)}\n")
    for x in fails:
        out.write(f"   FAILED: {x}\n")
    shutil.copyfile(bak, f)
    assert filecmp.cmp(bak, f, shallow=False)
    os.remove(bak)
    out.write("   reverted (cp + cmp)\n")
    out.flush()
out.write("done\n")
