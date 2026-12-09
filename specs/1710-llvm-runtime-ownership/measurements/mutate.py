"""Spec 1710 T018: each mutation must make a test fail (killed).

Run from the repository root: python3 -I -B specs/1710-llvm-runtime-ownership/measurements/mutate.py
Each file is copied aside, mutated by an exact replacement (which must occur
once), tested, then restored with a copy and checked byte-identical.
"""
import filecmp
import pathlib
import shutil
import subprocess
import sys

I = "waybill-cli/src/scan_fs/package_db/installed_lib/"
B = "waybill-cli/src/scan_fs/binary/"
MUTATIONS = [
    ("configs not read", I + "targets.rs",
     "    (!base.is_empty() && !base.ends_with('-')).then_some(base)\n}\n\n/// What one exported-targets file says.",
     "    let _ = base;\n    None\n}\n\n/// What one exported-targets file says."),
    ("variable fixed to _IMPORT_PREFIX", I + "targets.rs",
     "    let chosen = derived.iter().find(|(v, _)| v == IMPORT_PREFIX).or_else(|| derived.first());",
     "    let chosen = derived.iter().find(|(v, _)| v == IMPORT_PREFIX);"),
    ("a foreign-variable location resolved", I + "resolve.rs",
     "    let rest = loc.strip_prefix(&format!(\"${{{var}}}/\"))?;",
     "    let _ = var;\n    let rest = loc.split_once(\"}/\").map(|(_, r)| r)?;"),
    ("no versionless package made", I + "resolve.rs",
     "                (None, NoRecord::Versionless) => found.push(path),",
     "                (None, NoRecord::Versionless) => {}"),
    ("a version taken from the neighbouring record", I + "resolve.rs",
     "            let purl_str = format!(\"pkg:generic/{}\", encode_purl_segment(&v.name));",
     "            let purl_str = format!(\"pkg:generic/{}@23.0.0git\", encode_purl_segment(&v.name));"),
    ("versionless owner beats versioned", I + "resolve.rs",
     "        let owners = if versioned.is_empty() { all } else { versioned };",
     "        let _ = versioned;\n        let owners = all;"),
    ("two versionless owners give an edge", I + "resolve.rs",
     "        if versions.len() > 1 || (versionless_only && owners.len() > 1) {",
     "        let _ = versionless_only;\n        if versions.len() > 1 {"),
    ("static libraries' regions not read", B + "mod.rs",
     "            (Ok(_), Some(l)) => Some(embedded_paths::extract_with(&static_lib::string_region(p), l)),",
     "            (Ok(_), Some(_l)) => None,"),
    ("debug sections read", B + "static_lib.rs",
     "            if !(name.starts_with(\".rodata\") || name.starts_with(\".data.rel.ro\")) {",
     "            if !(name.starts_with(\".rodata\") || name.starts_with(\".data.rel.ro\") || name.starts_with(\".debug\")) {"),
    ("bundled trees not emitted for static libraries", B + "mod.rs",
     "entry::bundled_tree_to_entry(name, dirs, path, &parent_bom_ref) {",
     "entry::bundled_tree_to_entry(name, dirs, path, &parent_bom_ref).filter(|_| false) {"),
]
FILTER = "binary(llvm_runtime_ownership) | test(/s1710_/) | test(/static_lib::/) | test(classify_name_selects_kind_and_stem) | test(us2_nothing_is_attributed_without_certainty)"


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
