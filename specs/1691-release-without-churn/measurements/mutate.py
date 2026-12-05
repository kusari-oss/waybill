"""Spec 1691 mutations. Each: back up, mutate one place, run the named
tests, record which failed, restore with cp, confirm with cmp.

Usage: python3 -I -B mutate.py <out file> [M<n> ...]

Each selector runs as its own command (a name filter and a `--test`
selector in one command are ANDed and can match nothing), and a mutation
for which no test ran is an error, not a pass.
"""
import filecmp
import os
import shutil
import subprocess
import sys

R = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", "..")) + "/"
C = R + "waybill-cli/"
PH = ["--test", "version_placeholder"]
DEV = ["--test", "version_development"]
M = [
    ("M1 the gate honours the switch in a release build", C + "src/version.rs",
     "    if debug_build && switch_set {", "    if switch_set {", ["only_a_debug_build"]),
    ("M2 stated() ignores the switch", C + "src/version.rs",
     "choose(cfg!(debug_assertions), std::env::var_os(PLACEHOLDER_SWITCH).is_some())",
     "choose(cfg!(debug_assertions), false)", PH + ["--test", "cdx_regression"]),
    ("M3 the CycloneDX metadata builder reads VERSION again", C + "src/generate/cyclonedx/metadata.rs",
     "    let version = crate::version::stated();", "    let version = crate::version::VERSION;",
     PH + ["--test", "cdx_regression"]),
    ("M4 sbom edit reads CARGO_PKG_VERSION again", C + "src/edit/derivation.rs",
     'json!(format!("waybill {}", crate::version::stated()))',
     'json!(format!("waybill {}", env!("CARGO_PKG_VERSION")))', PH),
    ("M5 -dev is appended to the released version", C + "build_version.rs",
     'Ok(format!("{major}.{minor}.{}-dev", patch + 1))', 'Ok(format!("{major}.{minor}.{}-dev", patch))', DEV),
    ("M6 a clean exact tag is ignored", C + "build_version.rs",
     "    if git.clean {", "    if false {", DEV),
    ("M7 one golden harness loses the placeholder", C + "tests/spdx_regression.rs",
     "    apply_placeholder_version(&mut cmd);\n", "    let _ = apply_placeholder_version;\n",
     ["--test", "spdx_regression"]),
    ("M8 the changelog check accepts a heading twice", C + "tests/release_gates.rs",
     "filter(|(_, n)| *n > 1)", "filter(|(_, n)| *n > 2)", ["--test", "release_gates"]),
    ("M9 a stable tag that disagrees with the manifest is accepted", C + "build_version.rs",
     "    if let Some(stable) = versions.iter().find(|v| !v.contains('-')) {\n        return Err(format!(",
     "    if let Some(stable) = versions.iter().find(|v| !v.contains('-')) {\n        return Ok(Some(stable.to_string()));\n        #[allow(unreachable_code)]\n        return Err(format!(",
     DEV),
    ("M10 a dirty tree still takes the tag", C + "build_version.rs",
     "    if git.clean {", "    if true {", DEV),
    ("M11 the report reads CARGO_PKG_VERSION again", C + "src/report/mod.rs",
     "        tool_version: crate::version::stated().to_string(),",
     '        tool_version: env!("CARGO_PKG_VERSION").to_string(),', PH),
    ("M12 the SPDX emitters' version reads VERSION again", C + "src/cli/scan_cmd.rs",
     "        mikebom_version: crate::version::stated(),", "        mikebom_version: crate::version::VERSION,",
     PH + ["--test", "spdx3_regression"]),
    ("M13 the fixture sweep does not look for the tool's version", C + "tests/version_placeholder.rs",
     'if text.contains(&format!("waybill-{version}")) || text.contains(&format!("waybill {version}")) {',
     "if false {", PH),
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
    runs = ([base + names] if names else []) + [base + ["--test", x] for x in files]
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
    out.write(f"== {name}\n   tests run={ran}; {' | '.join(summ)}\n")
    for x in fails:
        out.write(f"   FAILED: {x}\n")
    if not fails:
        out.write("   SURVIVED\n")
    out.write("   reverted (cp + cmp)\n")
    out.flush()
out.write("done\n")
