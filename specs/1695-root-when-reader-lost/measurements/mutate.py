"""Spec 1695 mutations. Each: back up, mutate one place, run the named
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
RS = S + "generate/root_selector.rs"
UNIT = ["s1695"]
TREES = ["--test", "root_when_reader_lost"]
BOTH = UNIT + TREES
M = [
    ("M1 every project contains every loss", RS,
     "    dir.is_empty() || target == dir || target.strip_prefix(dir).is_some_and(|rest| rest.starts_with('/'))",
     "    true || dir == target", BOTH + ["--test", "cataloger_errors"]),
    ("M2 no project contains any loss", RS,
     "    dir.is_empty() || target == dir || target.strip_prefix(dir).is_some_and(|rest| rest.starts_with('/'))",
     "    false && dir == target", BOTH),
    ("M3 a directory contains any path it is a text prefix of", RS,
     "target.strip_prefix(dir).is_some_and(|rest| rest.starts_with('/'))",
     "target.strip_prefix(dir).is_some()", UNIT),
    ("M4 a failure is located at the file it names", RS,
     "        Loss::Failure => Some(None),",
     "        Loss::Failure => Some(failure.file.as_deref().map(|f| f.rsplit_once('/').map_or(String::new(), |(d, _)| d.to_string()))),",
     UNIT),
    ("M5 a known gap with no file is located at the scan root", RS,
     "                None => String::new(),\n            }\n        })),",
     "                None => String::new(),\n            }\n        }).or(Some(String::new()))),", UNIT),
    ("M6 a cataloger that ran without an input counts as a loss", RS,
     "        Loss::InputUnavailable => None,",
     "        Loss::InputUnavailable => Some(None),", UNIT),
    ("M7 a project with no derivable directory contains everything", RS,
     "                (None, _) => true,",
     "                (None, _) => false,", UNIT),
    ("M8 the cargo hint is ignored", RS,
     "if let Some(hint) = c.extra_annotations.get(MANIFEST_DIR_KEY).and_then(|v| v.as_str()) {",
     "if let Some(hint) = c.extra_annotations.get(MANIFEST_DIR_KEY).and_then(|v| v.as_str()).filter(|_| false) {",
     BOTH),
    ("M9 the cargo hint is used for a crate inside an archive", RS,
     '    if !source.contains("!/") {',
     '    if true || !source.contains("!/") {', UNIT),
    ("M10 a loss inside an archive is located inside the archive", RS,
     '            let outer = file.split("!/").next().unwrap_or(file);',
     '            let outer = file;', UNIT),
    ("M11 a marked choice is not withdrawn", RS,
     "    if lost_catalogers.is_empty() {\n        return inferred;\n    }",
     "    if true || lost_catalogers.is_empty() {\n        return inferred;\n    }",
     BOTH + ["--test", "cataloger_errors"]),
    ("M12 the withdrawal does not name the lost catalogers", RS,
     "    let losers: Vec<Purl> = main_modules.iter().map(|&i| components[i].purl.clone()).collect();\n    if scan_target_coord.is_some() {",
     "    let losers: Vec<Purl> = main_modules.iter().map(|&i| components[i].purl.clone()).collect();\n    let lost_catalogers: Vec<String> = Vec::new();\n    if scan_target_coord.is_some() {",
     BOTH),
    ("M13 the record does not carry the field", RS,
     "        if !self.lost_catalogers.is_empty() {",
     "        if false && !self.lost_catalogers.is_empty() {", BOTH),
    ("M14 the withdrawal lists no project as not chosen", RS,
     "    let losers: Vec<Purl> = main_modules.iter().map(|&i| components[i].purl.clone()).collect();\n    if scan_target_coord.is_some() {",
     "    let losers: Vec<Purl> = Vec::new();\n    if scan_target_coord.is_some() {", BOTH),
    ("M15 the scan command does not run the pass", S + "cli/scan_cmd.rs",
     "    crate::generate::root_selector::mark_uncontained(&mut components, &cataloger_failures, &root_path, scan_mode);",
     "    let _ = (&cataloger_failures, &root_path, scan_mode);", TREES + ["--test", "cataloger_errors"]),
    ("M16 the CycloneDX builder drops a lone project that was refused", S + "generate/cyclonedx/builder.rs",
     "                && !crate::generate::root_selector::is_uncontained(c)",
     "                && true", TREES),
    ("M17 a split document's subproject keeps the mark", S + "generate/split.rs",
     "        rc.extra_annotations.remove(crate::generate::root_selector::UNCONTAINED_LOSSES_KEY);",
     "        let _ = &mut rc;", TREES + ["--test", "cataloger_errors"]),
    ("M18 the mark is emitted", RS,
     "            | UNCONTAINED_LOSSES_KEY\n            | MANIFEST_DIR_KEY",
     "            | MANIFEST_DIR_KEY", BOTH),
    ("M19 the cargo hint is emitted", RS,
     "            | UNCONTAINED_LOSSES_KEY\n            | MANIFEST_DIR_KEY",
     "            | UNCONTAINED_LOSSES_KEY", BOTH + ["--test", "five_readers"]),
    ("M20 every component is marked, not only main modules", RS,
     "        if unseen.is_empty() || !is_main_module(c) {",
     "        if unseen.is_empty() {", UNIT),
    ("M21 a mark from an earlier run is kept", RS,
     "        c.extra_annotations.remove(UNCONTAINED_LOSSES_KEY);\n        if unseen.is_empty()",
     "        if unseen.is_empty()", UNIT),
    ("M22 a failure refuses a project at the scan root too", RS,
     "                (Some(dir), None) => !dir.is_empty(),",
     "                (Some(_), None) => true,", UNIT),
    ("M23 the cargo reader records no directory", S + "scan_fs/package_db/cargo.rs",
     'serde_json::Value::String(format!("path+file://{}", manifest_dir.display())),',
     'serde_json::Value::String(String::new()),', BOTH),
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
