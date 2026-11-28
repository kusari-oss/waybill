"""mutate.py: apply each mutation to scan_fs/mod.rs, run the spec 1669 tests, revert.

Run from the repo root with `python3 -I -B`. Reverts with copyfile then
os.utime(src) to now (so cargo rebuilds), and checks the revert with cmp.
"""
import os, shutil, subprocess, sys, filecmp
SRC = "waybill-cli/src/scan_fs/mod.rs"
BAK = SRC + ".1669bak"
MUT = {
    "control": None,
    "M1 hackage is Fold": ('"hackage" | "maven" | "golang" | "npm" => CaseRule::Exact', '"maven" | "golang" | "npm" => CaseRule::Exact'),
    "M2 cargo (decided Fold) is Exact": ('"hackage" | "maven" | "golang" | "npm" => CaseRule::Exact', '"hackage" | "maven" | "golang" | "npm" | "cargo" => CaseRule::Exact'),
    "M3 no folded fallback": ("let folded = folded_dep_name(dep_ecosystem, dep_name);", "let folded: Option<String> = None;"),
    "M4 flat exact before scoped folded": (
        "scoped_name_to_purl\n                        .get(&(dep_ecosystem.to_string(), scope.clone(), normalized.clone()))\n                        .or_else(|| {",
        "scoped_name_to_purl\n                        .get(&(dep_ecosystem.to_string(), scope.clone(), normalized.clone()))\n                        .or_else(|| name_to_purl.get(&key))\n                        .or_else(|| {"),
}
FILTER = "binary(case_sensitive_edges) | test(spec1669)"
shutil.copyfile(SRC, BAK)
rows = []
try:
    for name, m in MUT.items():
        if m:
            s = open(BAK).read()
            assert s.count(m[0]) == 1, name
            open(SRC, "w").write(s.replace(m[0], m[1]))
        r = subprocess.run(["cargo", "nextest", "run", "-p", "waybill", "--no-fail-fast", "--color", "never", "-E", FILTER],
                           capture_output=True, text=True)
        out = r.stdout + r.stderr
        summary = [l.strip() for l in out.splitlines() if l.strip().startswith("Summary")]
        failed = sorted({l.split()[-1] for l in out.splitlines() if l.strip().startswith("FAIL [")})
        rows.append((name, r.returncode, summary[-1] if summary else "NO SUMMARY: " + out[-500:], failed))
        shutil.copyfile(BAK, SRC); os.utime(SRC)
        assert filecmp.cmp(BAK, SRC, shallow=False)
finally:
    shutil.copyfile(BAK, SRC); os.utime(SRC); os.remove(BAK)
for n, rc, s, f in rows:
    print(f"| {n} | {rc} | {s} | {', '.join(f) or '-'} |")
