"""Spec 1959 T017 (SC-006): mutations of the new logic only.

Parsing and resolving (pin, canonical path, directory, pin comparison), the
context, the runner (stdin, the limit, the deadline, the output deadline,
the exit status, stderr), provenance (C326's plugin field, the WARN line),
and the wiring (--no-package-db, ids unique across files and plugins, C256
after the runs, the dump directory's timing). Spec 1958's runner, subset
selected at build time.

    python3 -I -B specs/1959-run-cataloger-plugin/measurements/mutate.py [ids...]
"""
import filecmp
import os
import re
import shutil
import subprocess
import sys
import tempfile

PLG = "waybill-cli/src/scan_fs/catalog/plugin.rs"
IMP = "waybill-cli/src/scan_fs/catalog/import.rs"
CMD = "waybill-cli/src/cli/scan_cmd.rs"

MUTATIONS = [
    ("p1", "a malformed pin is accepted", [(PLG, "            Some((path, hex)) if !path.is_empty() && hex.len() == 64 && hex.chars().all(|c| c.is_ascii_hexdigit()) => {", "            Some((path, hex)) if !path.is_empty() => {")]),
    ("p2", "the pin keeps its case", [(PLG, "pin: Some(hex.to_ascii_lowercase())", "pin: Some(hex.to_string())")]),
    ("r1", "the named path runs, not the canonical one", [(PLG, "    let output = run_program(&resolved.program, root, context.as_bytes(), budget, SIZE_LIMIT)", "    let output = run_program(Path::new(&plugin.named), root, context.as_bytes(), budget, SIZE_LIMIT)")]),
    ("r2", "a directory is not refused as one", [(PLG, "    if program.is_dir() {", "    if false {")]),
    ("r3", "the pin is not compared", [(PLG, "        if *pin != sha256 {", "        if false {")]),
    ("c1", "offline is not passed on", [(PLG, "        offline,\n    };", "        offline: false,\n    };")]),
    ("c2", "the root is not passed on", [(PLG, "        root: root.to_string_lossy(),", "        root: std::borrow::Cow::Borrowed(\"\"),")]),
    ("c3", "an image scan says path", [(PLG, "            ScanMode::Image => \"image\",", "            ScanMode::Image => \"path\",")]),
    ("x1", "stdin is not written", [(PLG, "            let _ = pipe.write_all(&bytes);", "            let _ = (&pipe, &bytes);")]),
    ("x2", "the limit is not checked while running", [(PLG, "                if buf.len() as u64 > limit {\n                    stop(&mut child);", "                if false {\n                    stop(&mut child);")]),
    ("x3", "the limit is not checked after exit", [(PLG, "    if output.len() as u64 > limit {\n        return Err(RunError::OverLimit);", "    if false {\n        return Err(RunError::OverLimit);")]),
    ("x4", "no deadline while running", [(PLG, "            Ok(None) if Instant::now() >= deadline => {", "            Ok(None) if false => {")]),
    ("x5", "no deadline on the output", [(PLG, "        None => match rx.recv_timeout(deadline.saturating_duration_since(Instant::now())) {", "        None => match rx.recv().map_err(|_| mpsc::RecvTimeoutError::Disconnected) {")]),
    ("x6", "a non-zero exit is accepted", [(PLG, "    if !status.success() {\n        return Err(RunError::Exit(status));", "    if false {\n        return Err(RunError::Exit(status));")]),
    ("x7", "stderr is not passed through", [(PLG, "        .stderr(Stdio::inherit())", "        .stderr(Stdio::null())")]),
    ("e1", "no plugin digest in C326", [(PLG, "    doc.plugin = Some(resolved.sha256);", "    let _ = resolved.sha256;")]),
    ("e2", "the WARN line is not shown", [(PLG, "    tracing::warn!(\n        \"running plugin", "    tracing::debug!(\n        \"running plugin")]),
    ("i1", "C326 drops the plugin field", [(IMP, "            map.insert(\"plugin\".to_string(), serde_json::json!({\"sha256\": plugin}));", "            let _ = (map, plugin);")]),
    ("i2", "ids not checked across documents", [(IMP, "        if let Some(first) = docs[..i].iter().find(|d| d.id == doc.id) {", "        if let Some(first) = docs[..i].iter().find(|_| false) {")]),
    ("s1", "a plugin with --no-package-db is not refused", [(CMD, "    if !args.plugin.is_empty() && args.no_package_db {", "    if false {")]),
    ("s2", "ids not checked after the runs", [(CMD, "    scan_fs::catalog::import::check_unique(&imports)?;\n    // C256", "    // C256")]),
    ("s3", "C256 recorded without the plugins", [(CMD, "    let catalogers_selected = selection.with_imports(imports.iter().map(|d| d.id)).record();", "    let catalogers_selected = selection.record();")]),
    ("s4", "the dump directory is created before the scan", [(CMD, "            // Spec 1959 (research R1): the directory is created when the\n            // first document is written, so a scan that fails leaves none.\n            Some(", "            let _ = std::fs::create_dir_all(dir);\n            Some(")]),
    ("s5", "the dump directory is never created", [(CMD, "    std::fs::create_dir_all(dir).with_context(|| format!(\"--dump-catalogers: creating {}\", dir.display()))?;\n    for cataloger", "    for cataloger")]),
    ("s6", "plugins are not run", [(CMD, "    for plugin in &plugins {\n        imports.push(", "    for plugin in plugins.iter().filter(|_| false) {\n        imports.push(")]),
]

SUBSET_ARGS = ['--lib', '--bins', '--test', 'plugin_runs', '--test', 'imported_documents', '--test', 'example_plugin', '--test', 'plugin_docs_warning', '--test', 'cataloger_documents', '--test', 'cdx_regression', '--test', 'spdx_regression', '--test', 'spdx3_regression']


def run_suite(full=False):
    cmd = ["cargo", "nextest", "run", "--workspace", "--no-fail-fast", "--color", "never"]
    if not full:
        cmd += SUBSET_ARGS
    p = subprocess.run(cmd, capture_output=True, text=True)
    out = p.stdout + p.stderr
    failed = sorted(set(re.findall(r"^\s+(?:FAIL|SIGABRT|SIGSEGV) \[[^\]]+\] \([^)]*\) (\S+ \S+)\s*$", out, re.M)))
    summary = [l.strip() for l in out.splitlines() if l.strip().startswith("Summary [")]
    # Any parenthesised note after "passed": nextest writes "(N slow)",
    # "(N leaky)" or both; the first runner read only "slow", so a summary
    # with a leaky test parsed as no failure (found at spec 1959 T017).
    counts = re.findall(r"tests? run: (\d+) passed(?: \([^)]*\))?, (\d+) failed", out)
    compiled = "error[" not in out and "could not compile" not in out
    return compiled, failed, (summary[-1] if summary else ""), (int(counts[-1][1]) if counts else 0)


def main():
    wanted = set(sys.argv[1:])
    backup_dir = tempfile.mkdtemp(prefix="s1959-mutate-")
    print("subset:", " ".join(SUBSET_ARGS), flush=True)
    rows = []
    for mid, what, edits in MUTATIONS:
        if wanted and mid not in wanted:
            continue
        files = sorted({f for f, _, _ in edits})
        sources = {f: open(f).read() for f in files}
        if any(sources[f].count(old) != 1 for f, old, _ in edits):
            print(f"({mid}) {what}: ANCHOR NOT UNIQUE", flush=True)
            rows.append((mid, "ANCHOR NOT UNIQUE"))
            continue
        backups = {}
        for f in files:
            backups[f] = os.path.join(backup_dir, f.replace("/", "_"))
            shutil.copyfile(f, backups[f])
        mutated = dict(sources)
        for f, old, new in edits:
            mutated[f] = mutated[f].replace(old, new)
        for f in files:
            open(f, "w").write(mutated[f])
        try:
            compiled, failed, summary, n_failed = run_suite()
            if n_failed == 0 and compiled:
                print(f"({mid}) survived the subset; running the whole workspace", flush=True)
                compiled, failed, summary, n_failed = run_suite(full=True)
        finally:
            for f in files:
                shutil.copyfile(backups[f], f)
                assert filecmp.cmp(backups[f], f, shallow=False), f"{f} not restored"
        verdict = "killed" if n_failed > 0 else ("killed (did not compile)" if not compiled else "SURVIVED")
        rows.append((mid, verdict))
        print(f"({mid}) {what}: {verdict}; {summary}", flush=True)
        for t in failed[:15]:
            print("     ", t, flush=True)
    compiled, failed, summary, n_failed = run_suite()
    print(f"restored tree: {summary} (failed {n_failed})")
    survivors = [r for r in rows if not r[1].startswith("killed")]
    print(f"{len(rows) - len(survivors)} of {len(rows)} mutations killed")
    return 1 if survivors or n_failed else 0


if __name__ == "__main__":
    sys.exit(main())
