#!/usr/bin/env python3
"""Spec 1972 (T037): each decision point, broken one at a time, must fail a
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
    ("m01", "waybill-cli/src/scan_fs/package_db/maven.rs",
     "if meta.is_primary && scan_mode == crate::scan_fs::ScanMode::Path {",
     "if meta.is_primary {",
     "test(s1972_scan_target_rules_by_scan_mode) | test(us1_an_image_keeps)"),
    ("m02", "waybill-cli/src/scan_fs/package_db/maven.rs",
     ".map(|t| meta.coord.artifact_id.eq_ignore_ascii_case(t))",
     ".map(|_t| false)",
     "test(s1972_scan_target_rules_by_scan_mode) | test(us1_a_target_name_match)"),
    ("m03", "waybill-cli/src/scan_fs/package_db/maven.rs",
     "    project == root\n        || matches!(",
     "    true || project == root\n        || matches!(",
     "test(root_target_output) | test(s1972_scan_target_rules_by_scan_mode) | test(us1_a_nested)"),
    ("m04", "waybill-cli/src/scan_fs/package_db/maven.rs",
     '"a second scan-target match stays a component"\n                    );',
     '"a second scan-target match stays a component"\n                    );\n                    continue;',
     "test(s1972_scan_target_rules_by_scan_mode) | test(us1_a_target_name_match)"),
    ("m05", "waybill-cli/src/generate/graph_completeness/document.rs",
     "                coord.purl()\n            }\n            _ => format!",
     "                format!(\"{name}@{version}\")\n            }\n            _ => format!",
     "test(us2_)"),
    ("m06", "waybill-cli/src/generate/cyclonedx/metadata.rs",
     '"bom-ref": if (main_module.is_some() || coord_subject) && !override_active {',
     '"bom-ref": if main_module.is_some() && !override_active {',
     "test(us2_)"),
    ("m07", "waybill-cli/src/generate/spdx/document.rs",
     "            if coordinate_subject.is_some() =>",
     "            if false =>",
     "test(us2_one_subject)"),
    ("m08", "waybill-cli/src/generate/spdx/v3_document.rs",
     "    if let crate::generate::root_selector::ResolvedRootSubject::MavenCoord = &selection.subject {",
     "    if let (false, crate::generate::root_selector::ResolvedRootSubject::MavenCoord) = (true, &selection.subject) {",
     "test(us2_one_subject)"),
    ("m09", "waybill-cli/src/generate/root_edges.rs",
     "    kind == ScanTargetKind::ExplicitImage\n        ||",
     "    false\n        ||",
     "test(the_gate_is_decided_by_the_scan)"),
    ("m10", "waybill-cli/src/generate/root_edges.rs",
     "        || !components.iter().any(crate::generate::root_selector::is_main_module)",
     "        || false",
     "test(the_gate_is_decided) | test(us3_without_a_project)"),
    ("m11", "waybill-cli/src/generate/graph_completeness/mod.rs",
     "    if override_active {\n        return retained.to_vec();\n    }",
     "    if override_active {\n        return Vec::new();\n    }",
     "test(us3_naming_the_root_changes_nothing) | test(m860)"),
    ("m12", "waybill-cli/src/generate/graph_completeness/mod.rs",
     "        .filter(|p| Some(p.as_str()) != subject_main_module)\n        .filter(|p| seen.insert(p.clone()))",
     "        .filter(|p| Some(p.as_str()) != subject_main_module)\n        .filter(|p| seen.insert(p.clone()))\n        .filter(|_| false)",
     "test(us3_naming_the_root_changes_nothing)"),
    ("m13", "waybill-cli/src/generate/root_edges.rs",
     "                .filter(|c| attach || is_installed_package(c))",
     "                .filter(|_c| attach)",
     "test(installed_packages_are_reached)"),
    ("m14", "waybill-cli/src/generate/orphan_reason.rs",
     "            c.extra_annotations.remove(ANNOTATION_KEY);\n            continue;",
     "            continue;",
     "test(s1972_a_reachable_component_loses)"),
    ("m15", "waybill-cli/src/generate/orphan_reason.rs",
     '            ("golang", _) if indirect_require => OrphanReasonCode::UnresolvedIndirectRequire,\n',
     "",
     "test(s1972_an_indirect_requirement) | test(us4_an_indirect_requirement)"),
    ("m16", "waybill-cli/src/generate/orphan_reason.rs",
     "                        || marked(crate::scan_fs::package_db::nix::LOCK_REFERENCED_KEY)",
     "",
     "test(s1972_a_referenced_flake_node) | test(us4_a_referenced_flake_input)"),
    ("m17", "waybill-cli/src/generate/orphan_reason.rs",
     "                } else if pants_key(c).iter().any(|k| reached_resolves.contains(k)) {",
     "                } else if false {",
     "test(s1972_a_pants_lock_entry)"),
    ("m18", "waybill-cli/src/generate/orphan_reason.rs",
     "                    && !ecosystems_with_reachable.contains(&ecosystem)\n                {\n                    // Spec 1972: an entry of a lockfile no project",
     "                    && false\n                {\n                    // Spec 1972: an entry of a lockfile no project",
     "test(s1972_a_stray_lockfile_entry) | test(us3_a_stray_component)"),
    ("m19", "waybill-cli/src/scan_fs/package_db/golang/legacy.rs",
     "        mark_indirect_requires(&mut entries, doc);",
     "",
     "test(us4_an_indirect_requirement)"),
    ("m20", "waybill-cli/src/scan_fs/package_db/nix/mod.rs",
     "        if referenced.contains(node_key) {",
     "        if false && referenced.contains(node_key) {",
     "test(referenced_nodes_carry_the_lock_marker) | test(us4_a_referenced_flake_input)"),
    ("m21", "waybill-cli/src/scan_fs/package_db/erlang.rs",
     "                if app_atoms.contains(&d) && !lockfile_names.contains(&d) {",
     "                if false && app_atoms.contains(&d) && !lockfile_names.contains(&d) {",
     "test(s1972_otp_placeholders)"),
    ("m22", "waybill-cli/src/scan_fs/package_db/pip/mod.rs",
     "            depends.extend(table.keys().filter(|k| !k.eq_ignore_ascii_case(\"python\")).cloned());",
     "            let _ = table;",
     "test(s1972_poetry_legacy)"),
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
            ["cargo", "nextest", "run", "-p", "waybill", "--lib", "--bins", "--test", "subject_and_reach",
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
