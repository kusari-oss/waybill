#!/usr/bin/env python3
"""Spec 1975 (T021), copied from spec 1974's runner (from spec 1973's): each decision point, broken one at a time, must fail a
test. Run from the repository root with `python3 -I -B`; it edits one file,
runs the named tests, then restores the file byte for byte (plain copy, the
mtime touched so cargo rebuilds).

    mutations.py <log>
"""
import os
import re
import shutil
import subprocess
import sys
import time

M = [
    ("m01", "waybill-cli/src/scan_fs/package_db/golang/scratch.rs",
     "            Mode::Workspace(go_work) => {\n                cmd.env(\"GOWORK\", go_work);\n            }",
     "            Mode::Workspace(go_work) => {\n                let _ = go_work;\n            }",
     "binary(read_only_scan) | test(/golang::scratch::/)"),
    ("m02", "waybill-cli/src/scan_fs/package_db/golang/scratch.rs",
     "                args.insert(at, format!(\"-modfile={}\", mod_file.display()));",
     "                let _ = (at, mod_file);",
     "binary(read_only_scan) | test(/golang::scratch::/)"),
    ("m03", "waybill-cli/src/scan_fs/package_db/golang/scratch.rs",
     "    match cwd.ancestors().map(|d| d.join(\"go.work\")).find(|p| p.is_file()) {",
     "    match std::iter::once(cwd).map(|d| d.join(\"go.work\")).find(|p| p.is_file()) {",
     "binary(read_only_scan) | test(/golang::scratch::/)"),
    ("m04", "waybill-cli/src/scan_fs/package_db/golang/scratch.rs",
     "            } else if block == Block::Use {\n                rewrite_use_entry(code, base)",
     "            } else if block == Block::Use {\n                code.to_string()",
     "binary(read_only_scan) | test(/golang::scratch::/)"),
    ("m05", "waybill-cli/src/scan_fs/package_db/golang/scratch.rs",
     "            } else {\n                rewrite_replace_entry(code, base)\n            }",
     "            } else {\n                code.to_string()\n            }",
     "test(/golang::scratch::/)"),
    ("m06", "waybill-cli/src/scan_fs/package_db/golang/scratch.rs",
     "        Some(v) if v.eq_ignore_ascii_case(\"off\") => return WorkFile::Off,\n",
     "",
     "binary(read_only_scan) | test(/golang::scratch::/)"),
    ("m07", "waybill-cli/src/scan_fs/package_db/golang/scratch.rs",
     "        add_goflag(cmd, \"-buildvcs=false\");\n",
     "",
     "binary(read_only_scan) | test(/golang::scratch::/)"),
    ("m08", "waybill-cli/src/scan_fs/package_db/golang/mod_why.rs",
     "            Err(SkipReason::ScratchUnavailable)\n        }\n    }\n}",
     "            let _ = SkipReason::ScratchUnavailable;\n            Ok(())\n        }\n    }\n}",
     "binary(read_only_scan)"),
    ("m09", "waybill-cli/src/scan_fs/package_db/cargo.rs",
     "            .args([\"metadata\", \"--format-version\", \"1\", \"--offline\", \"--locked\"])",
     "            .args([\"metadata\", \"--format-version\", \"1\", \"--offline\"])",
     "binary(read_only_scan) | test(s1975_a_locked)"),
    ("m10", "waybill-cli/src/scan_fs/package_db/cargo.rs",
     "    stderr.contains(\"--locked was passed\")",
     "    stderr.contains(\"waybill-never-matches\")",
     "binary(read_only_scan) | test(s1975_a_locked)"),
    ("m11", "waybill-cli/src/scan_fs/root_writes.rs",
     "    before\n        .diff(&ScanRootFingerprint::take(root))",
     "    let _ = (before, root);\n    Vec::<RootChange>::new()",
     "binary(read_only_scan)"),
    ("m12", "waybill-cli/src/scan_fs/root_writes.rs",
     "        .filter(|c| !allowed.iter().any(|a| a.path == c.path))\n",
     "",
     "binary(read_only_scan)"),
    ("m13", "waybill-cli/src/cli/scan_cmd.rs",
     "    if !recorded_writes.is_empty() {\n        tracing::info!(",
     "    if false && !recorded_writes.is_empty() {\n        tracing::info!(",
     "binary(read_only_scan)"),
    ("m14", "waybill-cli/src/scan_fs/package_db/nix/closure/mod.rs",
     "        ifd.policy().setting(),\n        NO_WRITE_LOCK_FILE,\n        flakeref,\n    ]\n}\n\n/// Spec 1975",
     "        ifd.policy().setting(),\n        flakeref,\n    ]\n}\n\n/// Spec 1975",
     "binary(nix_closure_cataloger) | binary(command_passes)"),
    ("m15", "waybill-cli/src/scan_fs/package_db/gradle/subprocess.rs",
     "            cmd.arg(\"--project-cache-dir\").arg(project_cache.path());",
     "            let _ = &project_cache;",
     "binary(gradle_options_context)"),
]

# Spec 1974: nextest may print "(N slow)" or "(N leaky)" after "passed"; spec
# 1973's pattern then read no failures.
SUMMARY = re.compile(r"^ +Summary \[.*\] (\d+) tests? run: (\d+) passed(?: \([^)]*\))*(?:, (\d+) failed)?", re.M)


def run(log, mid, path, old, new, filt):
    src = open(path).read()
    if src.count(old) != 1:
        return f"{mid} SKIP old text found {src.count(old)} times"
    backup = path + ".mutation-backup"
    shutil.copyfile(path, backup)
    try:
        open(path, "w").write(src.replace(old, new))
        r = subprocess.run(
            ["cargo", "nextest", "run", "-p", "waybill", "--lib", "--bins", "--test", "read_only_scan", "--test", "nix_closure_cataloger", "--test", "command_passes", "--test", "gradle_options_context",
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


def main(log_path):
    with open(log_path, "w") as log:
        only = set(sys.argv[2:])
        for mid, path, old, new, filt in M:
            if only and mid not in only:
                continue
            res = run(log, mid, path, old, new, filt)
            print(res, flush=True)
            time.sleep(1)


if __name__ == "__main__":
    main(sys.argv[1])
