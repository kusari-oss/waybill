"""Spec 1702 mutations. Each: back up, mutate, run the named tests, record
which failed, restore with cp, confirm with cmp.

Usage: python3 -I -B mutate.py <out file> [M<n> ...]

Unit-test name filters run against the binary's own tests (`--bins`) and
each integration test file runs as its own command. A mutation for which no
test ran, or which does not compile, is an error. An edit is `(old, new)` or
a list of them, all in one file.
"""
import filecmp
import os
import shutil
import subprocess
import sys

R = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", "..")) + "/"
RA = R + "waybill-cli/src/scan_fs/root_access.rs"
CMD = R + "waybill-cli/src/cli/scan_cmd.rs"
REP = R + "waybill-cli/src/cli/report_cmd.rs"
U = ["s1702"]
T = ["--test", "unreadable_scan_root"]
ALL = U + T

M = [
    ("M1 the check always passes", RA,
     "    let fail = |operation, source| RootAccessError { path: path.to_path_buf(), operation, source };",
     "    if true {\n        return Ok(());\n    }\n    let fail = |operation, source| RootAccessError { path: path.to_path_buf(), operation, source };", ALL),
    ("M2 the entry is not examined", RA,
     "        Some(Ok(entry)) => match std::fs::symlink_metadata(entry.path()) {",
     "        Some(Ok(entry)) => match Ok::<_, std::io::Error>(entry.path()) {", ALL),
    ("M3 an empty directory is refused", RA,
     "        None => Ok(()),",
     "        None => Err(fail(Operation::List, std::io::Error::other(\"empty\"))),", ALL),
    ("M4 the scan command does not call it", CMD,
     "            if let Err(e) = scan_fs::root_access::ensure_readable_dir(&path) {",
     "            if let Err(e) = Ok::<(), String>(()) {", T),
    ("M5 repo report does not call it", REP,
     "    crate::scan_fs::root_access::ensure_readable_dir(&root)",
     "    Ok::<(), std::io::Error>(())", T),
    ("M6 the helm chart is not checked", CMD,
     "        if let Err(e) = scan_fs::root_access::ensure_readable_dir(helm_chart_path) {",
     "        if let Err(e) = Ok::<(), String>(()) {", T),
    ("M7 the build tree is not checked", CMD,
     "        match crate::scan_fs::root_access::ensure_readable_dir(&p) {",
     "        match Ok::<(), String>(()) {", T),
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
    if not built:
        out.write(f"== {name}\n   DOES NOT COMPILE\n   reverted (cp + cmp)\n")
        out.flush()
        continue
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
