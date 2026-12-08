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
M = [
 ("M1 edge for files whose packages disagree", R, "        if versions.len() > 1 {\n            out.ambiguous += 1;\n            continue;\n        }", "        if versions.len() > 1 {\n            out.ambiguous += 1;\n        }"),
 ("M2 the file->package edge omitted", R, "        entries[i].depends.extend(targets);", "        let _ = (i, targets);"),
 ("M3 the binary->file edge removed", B, "                if out[i].purl.as_str() != target && !out[i].depends.contains(&target) {\n                    out[i].depends.push(target.clone());", "                if out[i].purl.as_str() != target && !out[i].depends.contains(&target) && false {\n                    out[i].depends.push(target.clone());"),
 ("M4 the release used as TheRock's version", T, "    entries.push(entry(id.purl, id.name, manifest.the_rock_commit.clone(), path, submodule_purls, ann));", "    entries.push(entry(id.purl, id.name, manifest.rocm_package_version.clone().unwrap_or_default(), path, submodule_purls, ann));"),
 ("M5 a monorepo merged into one of its records", J, "        if records.len() == 1 && unowned.is_empty() {", "        if !records.is_empty() {"),
 ("M6 two components for a merged project", J, "            remove.insert(si);\n", "            let _ = si;\n"),
 ("M7 attribution ignoring submodule paths", E, "    best.map(|(_, s)| s)\n}", "    best.map(|(_, s)| s).filter(|_| false)\n}"),
 ("M8 a bundled tree joined on its name", R, "        match recs.iter().find(|r| entries[**r].extra_source_paths.contains(&e.source_path)) {", "        match recs.iter().next() {"),
 ("M9 inheritance by any copy, not every copy", S, "            let Some(Some(scope)) = (set.len() == 1).then(|| set.iter().next().copied().flatten()) else { continue };", "            let Some(scope) = set.iter().copied().flatten().next() else { continue };"),
 ("M10 the inherited pass before the test-scope pass", C, "        let coverage = scan_fs::test_scope::apply(&mut components, &test_scope_inputs, &roots);\n        // Spec 1705 (#1893): after every pass that scopes a container, so a\n        // component compiled into a test binary is test too.\n        crate::resolve::scope_propagation::inherit_nested_scope(&mut components);\n", "        crate::resolve::scope_propagation::inherit_nested_scope(&mut components);\n        let coverage = scan_fs::test_scope::apply(&mut components, &test_scope_inputs, &roots);\n"),
 ("M11 an upstream name for a library a record lists", J, "            || std::iter::once(&e.source_path).chain(&e.extra_source_paths).any(|p| listed.contains(p))\n", "            || false\n"),
 ("M12 the upstream name with a version", J, "                    String::new(),\n                    Path::new(&e.source_path),", "                    \"1.0\".to_string(),\n                    Path::new(&e.source_path),"),
 ("M13 a lookalike path matching a submodule", E, "        let Some(k) = (0..=dirs.len() - segs.len()).find(|&k| dirs[k..k + segs.len()] == segs[..]) else {", "        let Some(k) = (0..=dirs.len() - segs.len()).find(|&k| dirs[k..k + segs.len()] == segs[..] || dirs[k].ends_with(segs[0])) else {"),
 ("M14 the release as a version, in the submodule pin", T, "        entries.push(entry(id.purl, id.name, s.pin_sha.clone(), path, Vec::new(), ann));", "        entries.push(entry(id.purl, id.name, manifest.rocm_version.clone().unwrap_or_default(), path, Vec::new(), ann));"),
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
                              "-E", "binary(rocm_versions_graph) | test(s1705)"],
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
