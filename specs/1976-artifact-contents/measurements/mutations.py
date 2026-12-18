#!/usr/bin/env python3
"""Spec 1976 (T028): each decision point, broken one at a time, must fail a
test. Run from the repository root with `python3 -I -B`; it edits one file,
runs the named tests, then restores the file byte for byte (plain copy, the
mtime touched so cargo rebuilds).

    mutations.py <log> [ids...]
"""
import os
import re
import shutil
import subprocess
import sys
import time

S = "waybill-cli/src/scan_fs/package_db/cargo/sections.rs"
C = "waybill-cli/src/resolve/cargo_scope.rs"
F = "waybill-cli/src/scan_fs/package_db/cargo/configured.rs"
MOD = "waybill-cli/src/scan_fs/mod.rs"
SPLIT = "waybill-cli/src/generate/split.rs"
PASSES = "waybill-cli/src/scan_fs/component_passes.rs"
SUITE = "test(us1_) | test(us2_) | test(us3_) | test(us4_) | test(cargo_scope) | test(cargo::sections) | test(configured)"

M = [
    ("m01", S, "            out.insert(dep.clone(), DEV);", "            let _ = DEV;", "test(us1_a_dev) | test(us1_a_workspace) | test(a_dependency_takes)"),
    ("m02", S, "            out.insert(dep.clone(), BUILD);\n        } else if", "            out.insert(dep.clone(), DEV);\n        } else if", "test(a_dependency_takes) | test(us3_a_configuration)"),
    ("m03", MOD, "                Some(package_db::cargo::sections::DEV) => RelationshipType::DevDependsOn,",
     "                Some(package_db::cargo::sections::DEV) => RelationshipType::DependsOn,", "test(us1_)"),
    ("m04", C, "        return Some(Kind::ProcMacro);", "        return Some(Kind::Normal);", "test(a_proc_macro) | test(us1_a_proc_macro)"),
    ("m05", C, "            if let (Some(ctx), Some(lock)) = (context, e.lockfile.as_deref()) {\n                if ctx != lock {\n                    continue;\n                }\n            }",
     "            let _ = (context, e.lockfile.as_deref());", "test(the_lockfile_context) | test(us2_)"),
    ("m06", C, "            let next_context = if g.main_modules.contains(e.to) { None } else { e.lockfile.as_deref().or(context) };",
     "            let next_context = e.lockfile.as_deref().or(context);", "test(the_lockfile_context) | test(us2_)"),
    ("m07", C, "            if let (Some(ctx), Some(lock)) = (context, lockfile) {\n                if ctx != lock {\n                    continue;\n                }\n            }",
     "            let _ = (context, lockfile);", "test(us2_)"),
    ("m08", C, "        runtime.extend(c.image.iter().map(String::as_str));", "        let _ = &c.image;", "test(a_configured_root) | test(us3_a_configuration)"),
    ("m09", C, "            c.build_inclusion = Some(BuildInclusion::NotNeeded);", "            let _ = BuildInclusion::NotNeeded;", "test(us3_)"),
    ("m10", C, "    let (build_roots, roots): (Vec<String>, Vec<String>) = members.into_iter().partition(|m| is_proc_macro(m));",
     "    let (build_roots, roots): (Vec<String>, Vec<String>) = (Vec::new(), members);", "test(us1_a_proc_macro)"),
    ("m11", SPLIT, "    crate::resolve::cargo_scope::apply_split_document(&root.purl_string, &mut components, &relationships, configured);",
     "    let _ = configured;", "test(us1_) | test(us3_)"),
    ("m12", MOD, "        if cargo_configured.contains(rel.to.as_str()) {\n            continue;\n        }", "", "test(us3_) | test(us4_) | test(s1976_a_crate_a_cargo)"),
    ("m13", F, '        if stderr.contains("is not installed") {', '        if stderr.contains("is not installed-x") {', "test(cargo_s_errors) | test(us4_a_toolchain)"),
    ("m14", F, '        } else if stderr.contains("--offline was specified") || stderr.contains("failed to download") {',
     '        } else if stderr.contains("x--offline was specified") {', "test(cargo_s_errors) | test(us4_an_incomplete)"),
    ("m15", F, "            Ok(Err(e)) if e.kind() == std::io::ErrorKind::NotFound => return Err(NotAppliedReason::CargoNotFound),",
     "            Ok(Err(e)) if e.kind() == std::io::ErrorKind::NotFound => return Err(NotAppliedReason::CargoFailed),", "test(us4_cargo_absent)"),
    ("m16", PASSES, "    Step::Pass(&CARGO_SCOPES),\n    Step::Pass(&LIFECYCLE_SCOPE_EDGES),", "    Step::Pass(&LIFECYCLE_SCOPE_EDGES),\n    Step::Pass(&CARGO_SCOPES),", "test(us1_a_proc_macro) | test(s1717_the_built_in)"),
    ("m17", F, "                if v == \"all\" {", "                if v == \"all-x\" {", "test(every_refusal)"),
    ("m18", C, "        let without = walk(&g, &all_seeds, &build_seeds, &[]);", "        let without = walk(&g, &unconfigured_seeds, &build_seeds, &applied);", "test(a_configured_root) | test(us3_)"),
]

SUMMARY = re.compile(r"^ +Summary \[.*\] (\d+) tests? run: (\d+) passed(?: \(\d+ (?:slow|leaky)\))*(?:, (\d+) failed)?", re.M)


def run(log, mid, path, old, new, filt):
    src = open(path).read()
    if src.count(old) != 1:
        return f"{mid} SKIP old text found {src.count(old)} times"
    backup = path + ".mutation-backup"
    shutil.copyfile(path, backup)
    try:
        open(path, "w").write(src.replace(old, new))
        r = subprocess.run(
            ["cargo", "nextest", "run", "-p", "waybill", "--bins", "--test", "artifact_contents",
             "--no-fail-fast", "--color", "never", "-E", filt],
            capture_output=True, text=True,
        )
        out = r.stdout + r.stderr
        log.write(f"===== {mid} {path}\n{out[-3000:]}\n")
        if "error[E" in out or "could not compile" in out:
            return f"{mid} COMPILE-ERROR"
        m = SUMMARY.search(out)
        if not m:
            return f"{mid} NO-SUMMARY"
        ran, failed = int(m.group(1)), int(m.group(3) or 0)
        if ran == 0:
            return f"{mid} RAN-NOTHING"
        return f"{mid} {'KILLED' if failed else 'SURVIVED'} ({failed} of {ran} failed)"
    finally:
        shutil.copyfile(backup, path)
        os.remove(backup)
        os.utime(path, None)


def main(log_path, only):
    with open(log_path, "w") as log:
        for mid, path, old, new, filt in M:
            if only and mid not in only:
                continue
            print(run(log, mid, path, old, new, filt), flush=True)
            time.sleep(1)


if __name__ == "__main__":
    main(sys.argv[1], set(sys.argv[2:]))
