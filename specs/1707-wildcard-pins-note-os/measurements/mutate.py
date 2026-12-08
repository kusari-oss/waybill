import pathlib, shutil, subprocess, sys, filecmp
ROOT = pathlib.Path("/Users/mlieberman/Projects/mikebom")
BK = pathlib.Path(sys.argv[1])
RQ = "waybill-cli/src/scan_fs/package_db/pip/requirements_txt.rs"
PM = "waybill-cli/src/scan_fs/package_db/pip/mod.rs"
EN = "waybill-cli/src/scan_fs/binary/entry.rs"
# (name, [(file, old, new), ...]): every edit of one mutation is applied together.
M = [
 ("M1 the * check removed", [(RQ, "if version.starts_with('=') || version.contains('*') {", "if version.starts_with('=') {")]),
 ("M2 the = check removed (=== becomes a pin)", [(RQ, "if version.starts_with('=') || version.contains('*') {", "if version.contains('*') {")]),
 ("M3 the shared rule undone, #1767's filter back at the pyproject caller only",
  [(RQ, "if version.starts_with('=') || version.contains('*') {", "if false {"),
   (PM, "let pinned = requirements_txt::pinned_version_from(&constraint).filter(|v| !v.is_empty());",
        "let pinned = requirements_txt::pinned_version_from(&constraint).filter(|v| !v.is_empty() && !v.contains('*') && !v.starts_with('='));")]),
 ("M4 os ignored", [(EN, "let note_os = present(note.os.as_deref()).or(present(note.distro.as_deref())).map(str::to_lowercase);",
                         "let note_os = present(note.distro.as_deref()).map(str::to_lowercase);")]),
 ("M5 distro read before os", [(EN, "let note_os = present(note.os.as_deref()).or(present(note.distro.as_deref())).map(str::to_lowercase);",
                                    "let note_os = present(note.distro.as_deref()).or(present(note.os.as_deref())).map(str::to_lowercase);")]),
 ("M6 osVersion ignored", [(EN, "note_os_version.or_else(|| {", "None.or_else(|| {")]),
 ("M7 the ID match skipped (the scan's version always paired)", [(EN, ".map(normalise).filter(|id| id == vendor).and(os_release_version_id)", ".map(normalise).and(os_release_version_id)")]),
 ("M8 the scan's ID not normalised before the comparison", [(EN, "os_release_id.as_deref().map(normalise).filter(|id| id == vendor)", "os_release_id.as_deref().map(str::to_string).filter(|id| id == vendor)")]),
 ("M9 the old qualifier rule (always the scan's version)", [(EN, "let version = if from_note {", "let version = if false {")]),
]
FILTER = "binary(wildcard_pins_note_os) | test(/s1707|note_package|requirements_txt|pinned|pyproject/) | binary(binary_kind_technique) | binary(python_owned_binaries)"
results = []
for name, edits in M:
    files = sorted({f for f, _, _ in edits})
    for f in files:
        shutil.copy(ROOT / f, BK / (pathlib.Path(f).name + ".orig"))
    ok = True
    for f, old, new in edits:
        text = (ROOT / f).read_text()
        if text.count(old) != 1:
            results.append((name, f"NOT APPLIED ({f}: found {text.count(old)})")); ok = False; break
        (ROOT / f).write_text(text.replace(old, new))
    try:
        if ok:
            out = subprocess.run(["cargo", "nextest", "run", "-p", "waybill", "--color", "never", "--no-fail-fast", "-E", FILTER],
                                 cwd=ROOT, capture_output=True, text=True, timeout=1800)
            log = out.stdout + out.stderr
            if "error[E" in log or "could not compile" in log:
                verdict = "DID NOT COMPILE"
            else:
                fails = sorted({l.split()[-1] for l in log.splitlines() if l.strip().startswith("FAIL [")})
                summary = [l.strip() for l in log.splitlines() if l.strip().startswith("Summary [")]
                verdict = ("KILLED by " + ", ".join(fails)) if fails else "SURVIVED " + (summary[-1] if summary else "")
            results.append((name, verdict))
            print(name, "->", verdict, flush=True)
    finally:
        for f in files:
            bk = BK / (pathlib.Path(f).name + ".orig")
            shutil.copy(bk, ROOT / f)
            assert filecmp.cmp(bk, ROOT / f, shallow=False), f"restore failed: {f}"
print("\nRESULTS")
for n, v in results:
    print(f"- {n}: {v}")
