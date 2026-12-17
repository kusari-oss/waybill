#!/usr/bin/env python3
"""Spec 1973 (T021): each decision point, broken one at a time, must fail a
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
    ("m01", "waybill-cli/src/scan_fs/declared_attach.rs",
     "        for d in dir.ancestors() {",
     "        for d in std::iter::once(dir) {",
     "test(a_project_above_the_flake) | test(us1_a_project_above)"),
    ("m02", "waybill-cli/src/scan_fs/declared_attach.rs",
     "            let projects = of_rank(|r| r < RANK_SUBMODULE);",
     "            let projects: Vec<&Purl> = of_rank(|r| r < RANK_SUBMODULE).into_iter().take(1).collect();",
     "test(us1_every_project) | test(/nix::/)"),
    ("m03", "waybill-cli/src/scan_fs/declared_attach.rs",
     "if projects.is_empty() { of_rank(|r| r == RANK_SUBMODULE) } else { projects }",
     "if projects.is_empty() { Vec::new() } else { projects }",
     "test(us1_a_submodule)"),
    ("m04", "waybill-cli/src/scan_fs/package_db/nix/mod.rs",
     "            FlakeOwners::Subject => anchors.push(input.purl.clone()),",
     "            FlakeOwners::Subject => {}",
     "test(us1_a_flake_with_no_project) | test(a_project_below_the_flake)"),
    ("m05", "waybill-cli/src/scan_fs/declared_attach.rs",
     "    if !archived {",
     "    if false && !archived {",
     "test(s1973_) | test(us1_a_crate) | test(us4_)"),
    ("m06", "waybill-cli/src/scan_fs/declared_attach.rs",
     "    let archived = paths.first().is_some_and(|p| p.contains(\"!/\"));",
     "    let archived = false;",
     "test(s1973_an_archive) | test(cargo_hint)"),
    ("m07", "waybill-cli/src/scan_fs/declared_attach.rs",
     "        .find(|p| roots.iter().any(|r| relative(p, r, r).is_some_and(|rel| r.join(rel).is_dir())))",
     "        .find(|_p| false)",
     "test(s1973_a_recorded_directory)"),
    ("m08", "waybill-cli/src/scan_fs/declared_attach.rs",
     "    crate::scan_fs::package_db::pip::requirements_txt::is_requirements_file(path, None)",
     "    path.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with(\"requirements\") && n.ends_with(\".txt\"))",
     "test(s1973_every_requirements) | test(us3_)"),
    ("m09", "waybill-cli/src/scan_fs/package_db/nix/mod.rs",
     "                    .map(|t| t.purl.as_str().to_string())",
     "                    .map(|t| t.name)",
     "test(each_node_names) | test(us2_)"),
    ("m10", "waybill-cli/src/scan_fs/component_passes.rs",
     "    non_runtime.extend(flakes);",
     "    let _ = flakes;",
     "binary(file_owners) | test(/component_passes::/)"),
    ("m11", "waybill-cli/src/scan_fs/component_passes.rs",
     "    Step::Pass(&CMAKE_MARK_VENDORED),\n    Step::Pass(&NIX_FLAKE_INPUTS),",
     "    Step::Pass(&NIX_FLAKE_INPUTS),\n    Step::Pass(&CMAKE_MARK_VENDORED),",
     "binary(file_owners) | test(/component_passes::/)"),
]

SUMMARY = re.compile(r"^ +Summary \[.*\] (\d+) tests? run: (\d+) passed(?:, (\d+) failed)?", re.M)


def run(log, mid, path, old, new, filt):
    src = open(path).read()
    if src.count(old) != 1:
        return f"{mid} SKIP old text found {src.count(old)} times"
    backup = path + ".mutation-backup"
    shutil.copyfile(path, backup)
    try:
        open(path, "w").write(src.replace(old, new))
        r = subprocess.run(
            ["cargo", "nextest", "run", "-p", "waybill", "--lib", "--bins", "--test", "file_owners",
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
        for mid, path, old, new, filt in M:
            res = run(log, mid, path, old, new, filt)
            print(res, flush=True)
            time.sleep(1)


if __name__ == "__main__":
    main(sys.argv[1])
