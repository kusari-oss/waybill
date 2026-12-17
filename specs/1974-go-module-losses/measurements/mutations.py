#!/usr/bin/env python3
"""Spec 1974 (T017), copied from spec 1973's runner: each decision point, broken one at a time, must fail a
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
    ("m01", "waybill-cli/src/scan_fs/walk_registry/mod.rs",
     "        self.include.is_match(basename) && !self.exclude.as_ref().is_some_and(|e| e.is_match(basename))",
     "        self.include.is_match(basename)",
     "test(descend_into_exclusion)"),
    ("m02", "waybill-cli/src/scan_fs/package_db/golang/legacy.rs",
     "        include: globset_from_patterns(&[\".*\"])?,",
     "        include: globset_from_patterns(&[\".never-a-directory\"])?,",
     "test(us1_) | test(walker_reads_underscore)"),
    ("m03", "waybill-cli/src/scan_fs/package_db/golang/legacy.rs",
     "        if *name == \"testdata\" || is_module_cache_dir(name) || is_hidden_dir_not_read(name) {",
     "        if *name == \"testdata\" || name.starts_with('_') || is_module_cache_dir(name) || is_hidden_dir_not_read(name) {",
     "test(us1_) | test(walker_reads_underscore) | test(hidden_and_cache)"),
    ("m04", "waybill-cli/src/scan_fs/package_db/golang/legacy.rs",
     "        if *name == \"testdata\" || is_module_cache_dir(name) || is_hidden_dir_not_read(name) {",
     "        if *name == \"testdata\" || is_hidden_dir_not_read(name) {",
     "test(us1_) | test(walker_reads_underscore) | test(hidden_and_cache)"),
    ("m05", "waybill-cli/src/scan_fs/package_db/golang/legacy.rs",
     "        if *name == \"testdata\" || is_module_cache_dir(name) || is_hidden_dir_not_read(name) {",
     "        if is_module_cache_dir(name) || is_hidden_dir_not_read(name) {",
     "test(us1_) | test(walker_reads_underscore) | test(hidden_and_cache)"),
    ("m06", "waybill-cli/src/scan_fs/ci_scope.rs",
     "    (go && hidden).then_some(Place::Hidden)",
     "    let _ = (go, hidden);\n    None",
     "test(us1_) | test(/ci_scope::/)"),
    ("m07", "waybill-cli/src/scan_fs/package_db/golang/legacy.rs",
     "        let mut entries = if go_sum_path.symlink_metadata().is_err() {",
     "        let mut entries = if false {",
     "test(us2_)"),
    ("m08", "waybill-cli/src/scan_fs/package_db/golang/legacy.rs",
     "            let members = enclosing_workspace_members(project_root, rootfs);",
     "            let members: HashSet<String> = HashSet::new();",
     "test(us2_) | test(baselines) | test(s1974_a_workspace_member)"),
    ("m09", "waybill-cli/src/scan_fs/package_db/golang/legacy.rs",
     "        && !required.contains(&(entry.name.clone(), entry.version.clone()))",
     "        && !required.contains(&(String::new(), String::new()))",
     "test(us3_) | test(s1974_a_required_incompatible)"),
    ("m10", "waybill-cli/src/scan_fs/package_db/golang/legacy.rs",
     "    p == \".\" || p == \"..\" || p.starts_with(\"./\")",
     "    p.starts_with(\"./\")",
     "test(s1974_local_replacement) | test(s1974_requirements_without)"),
    ("m11", "waybill-cli/src/scan_fs/package_db/golang/legacy.rs",
     "            if should_skip_package_dir(&path) {",
     "            if should_skip_descent(&path) {",
     "test(s1974_a_module_s_imports)"),
    ("m12", "waybill-cli/src/scan_fs/package_db/golang/legacy.rs",
     "    if is_hidden_dir_not_read(name) || is_module_cache_dir(name) {",
     "    if name.starts_with('.') || name.starts_with('_') || is_hidden_dir_not_read(name) || is_module_cache_dir(name) {",
     "test(walker_reads_underscore)"),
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
            ["cargo", "nextest", "run", "-p", "waybill", "--lib", "--bins", "--test", "go_module_losses",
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
