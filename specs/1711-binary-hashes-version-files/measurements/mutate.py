"""Spec 1711 T025: each mutation must make a test fail (killed).

Run from the repository root: python3 -I -B specs/1711-binary-hashes-version-files/measurements/mutate.py
Each file is copied aside, mutated by an exact replacement (which must occur
once), tested, then restored with a copy and checked byte-identical.
"""
import filecmp
import pathlib
import shutil
import subprocess
import sys

E = "waybill-cli/src/scan_fs/binary/entry.rs"
L = "waybill-cli/src/scan_fs/package_db/installed_lib/"
I17 = "waybill-cli/tests/corpus_harness_195/invariants/checks/file_hash_present.rs"
MUTATIONS = [
    ("(a) file-level builder drops the hash", E,
     "        hashes: vec![hash],\n        extra_annotations: device_code_annotations(",
     "        hashes: { let _ = hash; Vec::new() },\n        extra_annotations: device_code_annotations("),
    ("(b) device-code builder drops the hash", E,
     "        hashes: vec![hash],\n        extra_annotations,\n        binary_role: Some(waybill_common::resolution::BinaryRole::Object),",
     "        hashes: { let _ = hash; Vec::new() },\n        extra_annotations,\n        binary_role: Some(waybill_common::resolution::BinaryRole::Object),"),
    ("(c) the hash pushed twice", E,
     "        hashes: vec![hash],\n        extra_annotations: device_code_annotations(",
     "        hashes: vec![hash.clone(), hash],\n        extra_annotations: device_code_annotations("),
    ("(d) Config-version.cmake not recognised", L + "mod.rs",
     '"Config-version.cmake", "-config-version.cmake"', '"ConfigVersion.cmake", "-config-version.cmake"'),
    ("(e) -configVersion.cmake not recognised", L + "mod.rs",
     '"-configVersion.cmake"];', '"-config-version.cmake"];'),
    ("(f) suffixes matched case-insensitively", L + "mod.rs",
     "        if let Some(stem) = file_name.strip_suffix(suffix) {",
     "        if let Some(stem) = file_name.to_ascii_lowercase().ends_with(&suffix.to_ascii_lowercase()).then(|| &file_name[..file_name.len() - suffix.len()]) {"),
    ("(g) -version precedence inverted", L + "mod.rs",
     [('let Some(config) = name.strip_suffix("Version.cmake")', 'let Some(config) = name.strip_suffix("-version.cmake")'),
      ('all.contains(&path.with_file_name(format!("{config}-version.cmake")))', 'all.contains(&path.with_file_name(format!("{config}Version.cmake")))')], None),
    ("(h) an include through any variable", L + "targets.rs",
     '    let f = arg.strip_prefix("${CMAKE_CURRENT_LIST_DIR}/")?;',
     "    let f = arg.rsplit_once('/').map(|(_, f)| f).unwrap_or(arg);"),
    ("(i) an included file of any name", L + "targets.rs",
     '    let stem = f.strip_suffix("-version.cmake").or_else(|| f.strip_suffix("Version.cmake"))?;',
     '    let stem = f.strip_suffix(".cmake")?;'),
    ("(j) includes inside blocks read", L + "targets.rs",
     '            "include" if depth == 0 && a.len() == 1 => {',
     '            "include" if a.len() == 1 => {'),
    ("(k) the old file-name guard restored", L + "resolve.rs",
     "        let no_record = if version_dirs.contains(&dir) {",
     '        let no_record = if std::fs::read_dir(&dir).into_iter().flatten().flatten().any(|e| e.file_name().to_str().is_some_and(|n| n.to_ascii_lowercase().ends_with("version.cmake"))) {'),
    ("(l) C261 not emitted", L + "resolve.rs",
     "        extra_annotations.insert(CMAKE_VERSION_INCLUDED_BY.to_string(), serde_json::json!(rel));",
     "        let _ = (rel, CMAKE_VERSION_INCLUDED_BY);"),
    ("(m) I17 accepts any single hash", I17,
     "            [one] if one == want => continue,",
     "            [_] => continue,"),
]
FILTER = "binary(binary_hashes_version_files) | binary(llvm_runtime_ownership) | test(/installed_lib::/) | test(/file_hash_present/) | binary(corpus_harness_self_tests)"


def run_tests() -> tuple[bool, str]:
    p = subprocess.run(
        ["cargo", "nextest", "run", "-p", "waybill", "--no-fail-fast", "--color", "never", "-E", FILTER],
        capture_output=True, text=True,
    )
    out = p.stdout + p.stderr
    summary = [l.strip() for l in out.splitlines() if "Summary [" in l or l.startswith("error[")]
    failed = sorted({l.split()[-1] for l in out.splitlines() if l.strip().startswith("FAIL [")})
    return p.returncode == 0, "; ".join(summary[-1:] + failed)


def main() -> int:
    only = sys.argv[1:]
    if only:
        MUTATIONS[:] = [m for m in MUTATIONS if m[0] in only]
    ok, s = run_tests()
    print(f"control (unmutated): {'pass' if ok else 'FAIL'} {s}", flush=True)
    if not ok:
        return 1
    survived = 0
    for name, path, old, new in MUTATIONS:
        f = pathlib.Path(path)
        saved = f.with_suffix(f.suffix + ".mutate-orig")
        shutil.copyfile(f, saved)
        try:
            text = f.read_text()
            pairs = old if isinstance(old, list) else [(old, new)]
            for a, b in pairs:
                assert text.count(a) == 1, (name, a[:60], text.count(a))
                text = text.replace(a, b)
            f.write_text(text)
            ok, s = run_tests()
        finally:
            shutil.copyfile(saved, f)
            assert filecmp.cmp(saved, f, shallow=False), f"{path} not restored"
            saved.unlink()
        survived += ok
        print(f"{'SURVIVED' if ok else 'killed'}: {name}: {s}", flush=True)
    print(f"{len(MUTATIONS) - survived} of {len(MUTATIONS)} killed")
    return 0


if __name__ == "__main__":
    sys.exit(main())
