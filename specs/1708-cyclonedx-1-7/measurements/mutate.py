import pathlib, shutil, subprocess, sys, filecmp
ROOT = pathlib.Path("/Users/mlieberman/Projects/mikebom")
BK = pathlib.Path(sys.argv[1])
B = "waybill-cli/src/generate/cyclonedx/builder.rs"
SC = "waybill-cli/src/cli/scan_cmd.rs"
GM = "waybill-cli/src/generate/mod.rs"
GE = "waybill-cli/src/cli/generate.rs"
RN = "waybill-cli/src/cli/run.rs"
SP = "waybill-cli/src/supplement/parser.rs"
ED = "waybill-cli/src/edit/mod.rs"
VS = "waybill-cli/tests/common/cdx_schema.rs"
V16 = "crate::generate::cyclonedx::CycloneDxVersion::V1_6"
M = [
 ("M1 the builder ignores the version", [(B, '"specVersion": self.config.version.as_str(),', '"specVersion": "1.6",')]),
 ("M2 sbom scan does not pass the flag on", [(SC, "        cyclonedx_version: args.cyclonedx_version,\n", "        cyclonedx_version: " + V16 + ",\n")]),
 ("M3 narrow() drops the version (split documents fall back to 1.6)", [(GM, "            ..self.clone()", "            cyclonedx_version: Default::default(),\n            ..self.clone()")]),
 ("M4 sbom generate ignores the flag", [(GE, "        version: args.cyclonedx_version,", "        version: " + V16 + ",")]),
 ("M5 trace run does not pass the flag on", [(RN, "        cyclonedx_version: args.cyclonedx_version,", "        cyclonedx_version: " + V16 + ",")]),
 ("M6 the environment variable removed", [(SC, '        env = "WAYBILL_CYCLONEDX_VERSION",\n', "")]),
 ("M7 the supplement parser refuses 1.7", [(SP, 'if !matches!(spec_version, "1.4" | "1.5" | "1.6" | "1.7") {', 'if !matches!(spec_version, "1.4" | "1.5" | "1.6") {')]),
 ("M8 sbom edit refuses 1.7", [(ED, '            Some("1.7") => Ok(Format::CycloneDx17),\n', "")]),
 ("M9 CycloneDx17 labelled cyclonedx-1.6", [(ED, 'Self::CycloneDx17 => "cyclonedx-1.7",', 'Self::CycloneDx17 => "cyclonedx-1.6",')]),
 ("M10 the 1.7 validator loses cryptography-defs", [(VS, 'if s.ends_with("cryptography-defs.schema.json") {', 'if false {')]),
]
FILTER = "binary(cyclonedx_1_7) | test(/s1708|accepts_cdx|wrong_spec_version|detect/) | binary(cdx_regression)"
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
