"""Spec 1709 T018: each mutation must make a test fail (killed).

Run from the repository root: python3 -I -B specs/1709-shipped-binaries-complete/measurements/mutate.py
Each file is copied aside, mutated by an exact replacement (which must occur
once), tested, then restored with a copy and checked byte-identical.
"""
import filecmp
import pathlib
import shutil
import subprocess
import sys

B = "waybill-cli/src/scan_fs/binary/"
MUTATIONS = [
    ("archives dropped again", B + "discover.rs",
     "Probe::StaticLibrary } else { Probe::Neither }", "Probe::Neither } else { Probe::Neither }"),
    ("archives recognised by name", B + "static_lib.rs",
     "pub(crate) fn is_static_library(path: &Path, head: &[u8]) -> bool {\n",
     "pub(crate) fn is_static_library(path: &Path, head: &[u8]) -> bool {\n    let _ = head;\n    #[allow(clippy::needless_return)]\n    return path.extension().is_some_and(|e| e == \"a\");\n    #[allow(unreachable_code)]\n"),
    ("a listed archive's edge removed", "waybill-cli/src/scan_fs/package_db/installed_lib/resolve.rs",
     "if e.parent_purl.is_some() || !e.purl.as_str().contains(\"?file-sha256=\") {",
     "if e.parent_purl.is_some() || !e.purl.as_str().contains(\"?file-sha256=\") || e.binary_class.as_deref() == Some(\"ar\") {"),
    ("copies not folded", B + "mod.rs",
     "        let Some(&i) = path.parent().and_then(|d| self.0.get(&(d.to_path_buf(), sha256.to_string()))) else {",
     "        let Some(&i) = path.parent().and_then(|d| self.0.get(&(d.to_path_buf(), sha256.to_string()))).filter(|_| false) else {"),
    # Both keys drop the directory: `fold` and `remember` must agree, or
    # nothing folds (the first form of this mutation changed `remember` only).
    ("copies folded across directories", B + "mod.rs",
     [("        let Some(&i) = path.parent().and_then(|d| self.0.get(&(d.to_path_buf(), sha256.to_string()))) else {",
       "        let Some(&i) = path.parent().and_then(|_| self.0.get(&(std::path::PathBuf::new(), sha256.to_string()))) else {"),
      ("            self.0.entry((d.to_path_buf(), sha256.to_string())).or_insert(index);",
       "            let _ = d;\n            self.0.entry((std::path::PathBuf::new(), sha256.to_string())).or_insert(index);")], None),
    ("soname route skipped", B + "linkage.rs",
     "            (Some(one), 1) =>", "            (Some(one), 0) =>"),
    ("ambiguity counts files, not contents", B + "linkage.rs",
     ".or_default().entry(sha256.to_string()).or_default().insert(path.to_path_buf());",
     ".or_default().entry(path.to_string_lossy().into_owned()).or_default().insert(path.to_path_buf());"),
    ("ambiguous annotation removed", B + "linkage.rs",
     "            r.ambiguous = Some(candidates);", "            let _ = (r, candidates);"),
    ("a RUNPATH outside the root followed", B + "linkage.rs",
     "        if !dir.is_absolute() || !dir.starts_with(root) {", "        if !dir.is_absolute() {"),
]
FILTER = "binary(shipped_binaries_complete) | test(/s1709_/) | test(/static_lib::/)"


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
