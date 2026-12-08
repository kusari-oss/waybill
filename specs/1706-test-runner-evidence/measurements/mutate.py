"""Spec 1705 mutations. Each: one textual change, build, run the spec's tests.
A mutation that does not compile counts as a failed mutation, not a kill."""
import pathlib, shutil, subprocess, sys, filecmp
ROOT = pathlib.Path("/Users/mlieberman/Projects/mikebom")
BK = pathlib.Path(sys.argv[1])
R = "waybill-cli/src/scan_fs/package_db/installed_lib/resolve.rs"
J = "waybill-cli/src/scan_fs/package_db/therock/join.rs"
T = "waybill-cli/src/scan_fs/package_db/therock/mod.rs"
E = "waybill-cli/src/scan_fs/binary/embedded_paths.rs"
B = "waybill-cli/src/scan_fs/binary/mod.rs"
S = "waybill-cli/src/resolve/scope_propagation.rs"
C = "waybill-cli/src/cli/scan_cmd.rs"
TS = "waybill-cli/src/scan_fs/test_scope.rs"
TR = "waybill-cli/src/scan_fs/binary/test_runner.rs"
SC = "waybill-cli/src/scan_fs/binary/scan.rs"
M = [
 ("M1 the rule applied to a library", TS, "                if c.binary_role != Some(waybill_common::resolution::BinaryRole::Application) {", "                if false {"),
 ("M2 a runner rule outranks a declaration", TS, "        let rule = match rule {\n            Some(r) => {", "        let rule = match rule.filter(|_| frameworks.is_empty()) {\n            Some(r) => {"),
 ("M3 the benchmark derivation swapped with the test one", TS, "Some(crate::scan_fs::binary::test_runner::FrameworkKind::Benchmark) => Some(TestRule::BenchmarkRunner),", "Some(crate::scan_fs::binary::test_runner::FrameworkKind::Benchmark) => Some(TestRule::TestRunner),"),
 ("M4 the Catch2 row removed", TR, "        runners: &[\"_ZN5Catch7Session3run\"],\n        strings: &[b\"Catch2 v\"],", "        runners: &[],\n        strings: &[],"),
 ("M5 framework strings ignored", TR, "            if f.strings.iter().any(|s| memchr::memmem::find(strings, s).is_some()) {", "            if false && f.strings.iter().any(|s| memchr::memmem::find(strings, s).is_some()) {"),
 ("M6 an init function counted as a runner", TR, "runners: &[\"g_test_run\"]", "runners: &[\"g_test_run\", \"g_test_init\"]"),
 ("M7 gated on a recognised installed tree", TS, "            None if !frameworks.is_empty() && matches!(kind, Kind::BinaryFile) => {", "            None if !frameworks.is_empty() && matches!(kind, Kind::BinaryFile) && inputs.installed_tree.path_rules() => {"),
 ("M8 C226 scoped counts not incremented", TS, "                    count(|r| r.scoped += 1);", "                    count(|_| ());"),
 ("M9 .symtab not walked", SC, "        if symtab {\n            for s in file.symbols()", "        if false && symtab {\n            for s in file.symbols()"),
 ("M10 imported runners ignored", SC, "                if s.is_undefined() { imported.push(name.to_string()) } else { defined.push(name.to_string()) }", "                if s.is_undefined() { } else { defined.push(name.to_string()) }"),
 ("M11 googletest's own-main string ignored", TR, "        main_strings: &[b\"Running main() from \"],", "        main_strings: &[],"),
 ("M12 C226 new keys listed without evidence", TS, "        let rules: Vec<TestRule> = if runner_seen {", "        let rules: Vec<TestRule> = if true {"),
]
results = []
for name, f, old, new in M:
    src = ROOT / f
    bk = BK / (pathlib.Path(f).name + ".orig")
    shutil.copy(src, bk)
    text = src.read_text()
    if text.count(old) != 1:
        results.append((name, f"NOT APPLIED (found {text.count(old)})"))
        continue
    src.write_text(text.replace(old, new))
    try:
        out = subprocess.run(["cargo", "nextest", "run", "-p", "waybill", "--color", "never", "--no-fail-fast",
                              "-E", "binary(test_runner_evidence) | test(s1706) | binary(installed_test_scope)"],
                             cwd=ROOT, capture_output=True, text=True, timeout=1800)
        log = out.stdout + out.stderr
        if "error[E" in log or "could not compile" in log:
            verdict = "DID NOT COMPILE"
        else:
            fails = sorted({l.split()[-1] for l in log.splitlines() if l.strip().startswith("FAIL [")})
            summary = [l.strip() for l in log.splitlines() if l.strip().startswith("Summary [")]
            verdict = ("KILLED by " + ", ".join(fails)) if fails else "SURVIVED " + (summary[-1] if summary else "")
    finally:
        shutil.copy(bk, src)
        assert filecmp.cmp(bk, src, shallow=False), f"restore failed: {f}"
    results.append((name, verdict))
    print(name, "->", verdict, flush=True)
print("\nRESULTS")
for n, v in results:
    print(f"- {n}: {v}")
