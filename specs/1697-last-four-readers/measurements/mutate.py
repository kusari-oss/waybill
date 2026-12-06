"""Spec 1697 mutations. Each: back up, mutate, run the named tests, record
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
S = R + "waybill-cli/src/scan_fs/"
CAT = S + "catalog/"
PDB = S + "package_db/"
U = ["scan_fs::catalog::", "catalog_tests"]
T = ["--test", "last_four_readers"]
H = ["--test", "helm_reader"]
ALL = U + T
OUT = "crate::scan_fs::catalog::CatalogOutput"
TAKE = "    out.extend(shared_pilot.catalog.take_entries(crate::scan_fs::walk_registry::ReaderId::{}));\n"

M = [
    ("M1 the Yocto manifest cataloger returns no entries", PDB + "yocto/manifest.rs",
     f"Ok({OUT}::from_entries(read(ctx.root)))", f"{{ let _ = read(ctx.root); Ok({OUT}::default()) }}", ALL),
    ("M2 the pants cataloger returns no entries", PDB + "pants/mod.rs",
     f"        let output = {OUT}::from_entries(entries);", f"        let _ = entries;\n        let output = {OUT}::default();", ALL),
    ("M3 the pants cataloger returns no summary part", PDB + "pants/mod.rs",
     "            Some(part) => output.with_fact(&RESOLVE_PART, part),", "            Some(_) => output,", ALL),
    ("M4 the pants cataloger is listed after the other producer of the summary", CAT + "builtin.rs",
     "    &pants::PantsCataloger,\n    &pants_jvm::PantsJvmCataloger,", "    &pants_jvm::PantsJvmCataloger,\n    &pants::PantsCataloger,", ALL),
    ("M5 the Helm cataloger returns no entries", PDB + "helm.rs",
     f"Ok({OUT}::from_entries(entries).with_fact(&EXTRACTION_MODE, mode))",
     f"{{ let _ = entries; Ok({OUT}::default().with_fact(&EXTRACTION_MODE, mode)) }}", ALL),
    ("M6 the Helm cataloger returns no extraction mode", PDB + "helm.rs",
     f"Ok({OUT}::from_entries(entries).with_fact(&EXTRACTION_MODE, mode))",
     f"{{ let _ = mode; Ok({OUT}::from_entries(entries)) }}", ALL),
    ("M7 read_all does not copy the extraction mode", PDB + "mod.rs",
     "    diagnostics.helm_extraction_mode = shared_pilot.catalog.resolve(&helm::EXTRACTION_MODE);",
     "    let _ = shared_pilot.catalog.resolve(&helm::EXTRACTION_MODE);", ALL),
    ("M8 rendering is never on", CAT + "context.rs",
     "        render: if render { HelmRenderMode::OptIn } else { HelmRenderMode::Off },",
     "        render: if render && false { HelmRenderMode::OptIn } else { HelmRenderMode::Off },", ALL + H),
    ("M9 rendering is always on", CAT + "context.rs",
     "        render: if render { HelmRenderMode::OptIn } else { HelmRenderMode::Off },",
     "        render: if render || true { HelmRenderMode::OptIn } else { HelmRenderMode::Off },", ALL + H),
    ("M10 the timeout variable is not read", CAT + "context.rs",
     ".map(|n| std::time::Duration::from_secs(n.clamp(MIN_SECS, MAX_SECS)))", ".map(|_| DEFAULT_RENDER_TIMEOUT)", U + H),
    ("M11 the timeout is not clamped", CAT + "context.rs",
     ".map(|n| std::time::Duration::from_secs(n.clamp(MIN_SECS, MAX_SECS)))",
     ".map(|n| { let _ = (MIN_SECS, MAX_SECS); std::time::Duration::from_secs(n) })", U),
    ("M12 the reader ignores the timeout it is given", PDB + "helm.rs",
     "            let timeout = options.timeout;", "            let timeout = DEFAULT_RENDER_TIMEOUT;", U + H),
    ("M13 the reader ignores the render setting it is given", PDB + "helm.rs",
     "    let (image_refs, extraction_mode) = match options.render {",
     "    let (image_refs, extraction_mode) = match HelmRenderMode::Off {", ALL + H),
    ("M14 a chart that cannot be read is swallowed", PDB + "helm.rs",
     "                Err(crate::scan_fs::catalog::CatalogError::recoverable(\n                    crate::scan_fs::catalog::Reason::UnreadableInput,\n                    format!(\"the Helm chart could not be read: {e}\"),\n                )\n                .at(path))",
     f"                {{ let _ = path; Ok({OUT}::default()) }}", ALL),
    ("M15 the record names no file", PDB + "helm.rs",
     "                .at(path))", "                .at({ let _ = &path; std::path::PathBuf::new() }))", ALL),
    ("M16 a failed render is returned as an error", PDB + "helm.rs",
     "                    (\n                        extract_image_refs_unrendered(rootfs),\n                        HelmExtractionMode::Unrendered,\n                    )",
     "                    return Err(HelmParseError::ChartYamlRead { path: rootfs.join(\"Chart.yaml\").to_string_lossy().into_owned(), source: std::io::Error::other(\"mutation\") })", ALL + H),
    ("M17 the flag does not warn", R + "waybill-cli/src/cli/scan_cmd.rs",
     "    if include_legacy_rpmdb {\n        tracing::warn!(", "    if include_legacy_rpmdb && false {\n        tracing::warn!(", T),
    ("M18 the Yocto manifest entries are not taken at their place", PDB + "mod.rs",
     TAKE.format("YOCTO_MANIFEST"), "", ALL),
    ("M19 the pants entries are not taken at their place", PDB + "mod.rs",
     "    let pants_components = shared_pilot.catalog.take_entries(crate::scan_fs::walk_registry::ReaderId::PANTS);",
     "    let pants_components: Vec<PackageDbEntry> = Vec::new();", ALL),
    ("M20 the Helm entries are not taken at their place", PDB + "mod.rs",
     TAKE.format("HELM"), "", ALL),
    ("M21 the Helm cataloger covers charts only", PDB + "helm.rs",
     '        &["helm", "docker", "oci"]', '        &["helm"]', ALL + ["catalog::builtin"]),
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
