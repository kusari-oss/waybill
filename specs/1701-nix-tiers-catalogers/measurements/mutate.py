"""Spec 1701 mutations. Each: back up, mutate, run the named tests, record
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
S = R + "waybill-cli/src/scan_fs/"
CL = S + "package_db/nix/closure/mod.rs"
OUTER = S + "mod.rs"
BUILTIN = S + "catalog/builtin.rs"
CMD = R + "waybill-cli/src/cli/scan_cmd.rs"
U = ["s1701"]
T = ["--test", "nix_closure_cataloger"]
REACH = ["--test", "cataloger_reachability"]
LIC = ["--test", "closure_licenses"]
SUBJ = ["--test", "closure_subject"]
IFD = ["--test", "nix_allow_ifd"]
ALL = U + T

M = [
    ("M1 the cataloger returns no fact", CL,
     "        Ok(crate::scan_fs::catalog::CatalogOutput::default().with_fact(&READ, read))",
     "        let _ = read;\n        Ok(crate::scan_fs::catalog::CatalogOutput::default())", ALL),
    ("M2 the cataloger reads the closure when it was not requested", CL,
     "        let read = read(ctx.nix_closure);",
     "        let forced = ClosureOptions { requested: true, ..ctx.nix_closure.clone() };\n        let read = read(&forced);", ALL),
    ("M3 an archive member's scan keeps the closure options", OUTER,
     "            nix_closure: package_db::nix::closure::ClosureOptions::off(),\n            ..*self",
     "            ..*self", ALL),
    ("M4 the scan-wide list is empty", BUILTIN,
     "pub(crate) const SCAN_WIDE_CATALOGERS: &[&dyn Cataloger] = &[&crate::scan_fs::package_db::nix::closure::ClosureCataloger];",
     "pub(crate) const SCAN_WIDE_CATALOGERS: &[&dyn Cataloger] = &[];", ALL),
    ("M5 the closure read is also in the scan's tree list", BUILTIN,
     "    all.push(&crate::scan_fs::binary::BinaryTierCataloger);",
     "    all.push(&crate::scan_fs::binary::BinaryTierCataloger);\n    all.push(&crate::scan_fs::package_db::nix::closure::ClosureCataloger);", ALL),
    ("M6 scan_path does not take the fact", OUTER,
     "        let read = outputs.resolve(&package_db::nix::closure::READ);",
     "        let _ = outputs.resolve(&package_db::nix::closure::READ);\n        let read = None;", ALL),
    ("M7 the scan command passes options that are not requested", CMD,
     "        nix_closure: &closure_options,",
     "        nix_closure: { let _ = &closure_options; scan_fs::package_db::nix::closure::ClosureOptions::off() },", T),
    ("M8 offline is ignored", CMD,
     "        args.nix_closure,\n        offline,\n        &root_path,",
     "        args.nix_closure,\n        false,\n        &root_path,", T),
    ("M9 the IFD policy is inverted for the closure", CMD,
     "        args.nix_closure_timeout_secs,\n        ifd_policy,\n    );",
     "        args.nix_closure_timeout_secs,\n        if args.nix_allow_ifd { scan_fs::package_db::nix::eval::preflight::IfdPolicy::Refuse } else { scan_fs::package_db::nix::eval::preflight::IfdPolicy::Allow },\n    );", T + IFD),
    ("M10 the attribute is ignored", CMD,
     "        args.nix_closure_attr.clone(),\n        args.nix_closure_timeout_secs,",
     "        None,\n        args.nix_closure_timeout_secs,", T + SUBJ),
    ("M11 the licences step is skipped", CL,
     "                        Some(rev) => attach_licenses(&mut c, &rev, &sys, cfg.budget, &pre.ifd),",
     "                        Some(_rev) => {}", T + LIC),
    ("M12 the policy is not returned", CL,
     "                out.policy = Some(match &pre {",
     "                let _unused = Some(match &pre {", T),
    ("M13 the closure is handed the canonical root", CMD,
     "        offline,\n        &root_path,\n        args.nix_closure_attr.clone(),",
     "        offline,\n        &std::fs::canonicalize(&root_path).unwrap_or_else(|_| root_path.clone()),\n        args.nix_closure_attr.clone(),", T),
    ("M14 the scan-wide run happens only when the package readers run", OUTER,
     "        let mut outputs = catalog::dispatch::run_unwalked(catalog::builtin::SCAN_WIDE_CATALOGERS, &ctx)",
     "        let mut outputs = catalog::dispatch::run_unwalked(if read_package_db { catalog::builtin::SCAN_WIDE_CATALOGERS } else { &[] }, &ctx)", T),
    ("M15 the IFD verdict is not returned", CL,
     "                    out.ifd = Some(pre.ifd);",
     "                    let _ = pre.ifd;", T + IFD),
    ("M16 the host system is not returned", CL,
     "            out.system = system.as_ref().ok().map(|s| s.as_str().to_string());",
     "            let _ = system.as_ref().ok();", T),
    ("M17 the scan command calls closure::resolve directly again", CMD,
     "    } = closure_read.unwrap_or_default();\n",
     "    } = closure_read.unwrap_or_default();\n    if false {\n        let _ = scan_fs::package_db::nix::closure::resolve(todo!(), todo!(), todo!(), todo!());\n    }\n", REACH),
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
