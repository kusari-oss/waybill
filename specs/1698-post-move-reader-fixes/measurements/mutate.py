"""Spec 1698 mutations. Each: back up, mutate, run the named tests, record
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
S = R + "waybill-cli/src/"
NPM = S + "scan_fs/package_db/npm/mod.rs"
DISPATCH = S + "scan_fs/catalog/dispatch.rs"
SCAN = S + "cli/scan_cmd.rs"
ERL = S + "scan_fs/package_db/erlang.rs"
U = ["s1698"]
T = ["--test", "post_move_reader_fixes"]
OLD = ["--test", "cataloger_errors", "--test", "root_when_reader_lost"]
ALL = U + T

M = [
    ("M1 one v1 lockfile empties the reader's output again", NPM,
     "        skipped_v1.extend(v1_lock);",
     "        if v1_lock.is_some() {\n            entries.clear();\n        }\n        skipped_v1.extend(v1_lock);", ALL + OLD),
    ("M2 the v1 package-lock.json is read like any other", NPM,
     "            Some(_) => None,\n            None => package_lock::read_package_lock(project_root, include_dev),",
     "            Some(_) | None => package_lock::read_package_lock(project_root, include_dev),", ALL),
    ("M3 the reader names no skipped lockfile", NPM,
     "        skipped_v1.extend(v1_lock);", "        let _ = (&mut skipped_v1, v1_lock);", ALL + OLD),
    ("M4 the reader names only the first skipped lockfile", NPM,
     "        skipped_v1.extend(v1_lock);",
     "        if skipped_v1.is_empty() {\n            skipped_v1.extend(v1_lock);\n        }", ALL),
    ("M5 a lockfile with no version field is taken for v1", NPM,
     '(parsed.get("lockfileVersion").and_then(|v| v.as_u64()) == Some(1)).then_some(pkg_lock)',
     '(parsed.get("lockfileVersion").and_then(|v| v.as_u64()).unwrap_or(1) == 1).then_some(pkg_lock)', ALL),
    ("M6 the cataloger returns no known gap", NPM,
     "            output = output.with_known_gap(KnownGap::UNSUPPORTED_LOCKFILE_VERSION, path);",
     "            let _ = (KnownGap::UNSUPPORTED_LOCKFILE_VERSION, path);", ALL + OLD),
    ("M7 the cataloger logs no warning for a skipped lockfile", NPM,
     '                target: "waybill::scan_fs::package_db",\n                path = %path.display(),\n                "npm package-lock.json v1 unsupported;',
     '                target: "waybill::scan_fs::package_db_off",\n                path = %path.display(),\n                "npm package-lock.json v1 unsupported;', T),
    ("M8 the dispatcher does not record a known gap", DISPATCH,
     "                    failures.push(failure(gap.reason(), relative_file(ctx.root, &file), None));",
     "                    let _ = (gap, &file);", ALL + OLD),
    ("M9 the dispatcher records a known gap without its file", DISPATCH,
     "                    failures.push(failure(gap.reason(), relative_file(ctx.root, &file), None));",
     "                    let _ = &file;\n                    failures.push(failure(gap.reason(), None, None));", ALL),
    ("M10 the dispatcher discards an output that reports a known gap", DISPATCH,
     "                if !pushed.is_empty() {\n                    let returned",
     "                if failures.iter().any(|f| f.cataloger == id.as_str() && f.input.is_none()) {\n                    lost.insert(id);\n                    continue;\n                }\n                if !pushed.is_empty() {\n                    let returned", ALL),
    ("M11 the dispatcher marks a cataloger with a known gap as lost", DISPATCH,
     "                    failures.push(failure(gap.reason(), relative_file(ctx.root, &file), None));",
     "                    failures.push(failure(gap.reason(), relative_file(ctx.root, &file), None));\n                    lost.insert(id);", U),
    ("M12 a known gap does not give the status", SCAN,
     "        Loss::Failure | Loss::KnownGap => true,\n        Loss::InputUnavailable => false,",
     "        Loss::Failure => true,\n        Loss::KnownGap | Loss::InputUnavailable => false,", ALL),
    ("M13 a failure does not give the status", SCAN,
     "        Loss::Failure | Loss::KnownGap => true,\n        Loss::InputUnavailable => false,",
     "        Loss::KnownGap => true,\n        Loss::Failure | Loss::InputUnavailable => false,", ALL),
    ("M14 input-unavailable alone gives the status", SCAN,
     "        Loss::Failure | Loss::KnownGap => true,\n        Loss::InputUnavailable => false,",
     "        Loss::Failure | Loss::KnownGap | Loss::InputUnavailable => true,", U),
    ("M15 the status is given without the flag", SCAN,
     "    if fail_on_lost_reader && lost {", "    if lost {\n        let _ = fail_on_lost_reader;", ALL + ["--test", "polyglot_legacy_lockfile_robustness"] + OLD),
    ("M16 the flag is ignored", SCAN,
     "    let exit_status = lost_reader_status(&cataloger_failures, args.fail_on_lost_reader);",
     "    let exit_status = lost_reader_status(&cataloger_failures, false && args.fail_on_lost_reader);", T),
    ("M17 the variable is not read", SCAN,
     '    #[arg(long, env = "WAYBILL_FAIL_ON_LOST_READER", value_parser = clap::builder::BoolishValueParser::new())]',
     '    #[arg(long, value_parser = clap::builder::BoolishValueParser::new())]', T),
    ("M18 the status is 1, the status of a scan that wrote nothing", SCAN,
     "pub(crate) const EXIT_LOST_READER: u8 = 3;", "pub(crate) const EXIT_LOST_READER: u8 = 1;", ALL),
    ("M19 a split scan returns 0 whatever was lost", SCAN,
     "            return Ok(exit_status);\n        }\n        // else: zero-boundary fallback",
     "            let _ = exit_status;\n            return Ok(EXIT_OK);\n        }\n        // else: zero-boundary fallback", T),
    ("M20 the status is returned before the documents are written", SCAN,
     "    let exit_status = lost_reader_status(&cataloger_failures, args.fail_on_lost_reader);",
     "    let exit_status = lost_reader_status(&cataloger_failures, args.fail_on_lost_reader);\n    if exit_status != EXIT_OK {\n        return Ok(exit_status);\n    }", T),
    ("M21 the Erlang hint is not set", ERL,
     "    if let Some(project) = project_dir_of(app_src_path) {", "    if let Some(project) = project_dir_of(app_src_path).filter(|_| false) {", ALL),
    ("M22 the Erlang hint names the src directory", ERL,
     '    (src.file_name()? == "src").then(|| src.parent()).flatten()', '    (src.file_name()? == "src").then_some(src)', ALL),
    ("M23 the Erlang hint is set for a descriptor outside src", ERL,
     '    (src.file_name()? == "src").then(|| src.parent()).flatten()', "    src.parent()", U),
    ("M24 the Erlang hint names the scan root's parent side (two levels up)", ERL,
     '    (src.file_name()? == "src").then(|| src.parent()).flatten()',
     '    (src.file_name()? == "src").then(|| src.parent().and_then(std::path::Path::parent)).flatten()', ALL),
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
