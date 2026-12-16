"""Spec 1963 T017: does a second census run reproduce the first?

Usage (from the repository root):
    python3 -I -B specs/1963-fingerprint-record-model/measurements/reproduce.py <run1-dir> <run2-dir>

Each directory holds a run's three artifacts as `gh run download` writes them.
Per job and root, compares the probe's documents file by file on what the
tables are built from: the record counts, candidacy, the defined-symbol list,
soname, symbol versions, build ID and strings. Fields that record the run
itself (date, probe and readers SHA-256, tool versions, `error_paths`) are
reported, not compared. Prints the rows reproduce.md quotes.
"""

import json
import pathlib
import sys

FIELDS = ("records", "candidate", "defined", "defined_from", "soname", "symbol_versions", "build_id", "strings",
          "sections", "owner", "sha256", "dyn_defined", "tab_defined", "pe_exports")


def load(d):
    out = {}
    for job in ("linux", "macos", "windows"):
        f = pathlib.Path(d) / f"census-1963-{job}" / f"{job}.json"
        if f.exists():
            out[job] = json.loads(f.read_text())
    return out


def main():
    a, b = load(sys.argv[1]), load(sys.argv[2])
    print("| job | root | files in run 1 | files in run 2 | same file set | files with identical facts | first difference |")
    print("|---|---|---|---|---|---|---|")
    total = same = 0
    for job in sorted(set(a) | set(b)):
        ra = {r: [f for f in a[job]["files"] if f["root"] == r] for r in a.get(job, {}).get("roots", {})}
        rb = {r: [f for f in b[job]["files"] if f["root"] == r] for r in b.get(job, {}).get("roots", {})}
        for root in sorted(set(ra) | set(rb)):
            fa = {f["path"]: f for f in ra.get(root, [])}
            fb = {f["path"]: f for f in rb.get(root, [])}
            both = set(fa) & set(fb)
            ident = [p for p in both if all(fa[p].get(k) == fb[p].get(k) for k in FIELDS)]
            first = ""
            for p in sorted(both - set(ident)):
                k = next(k for k in FIELDS if fa[p].get(k) != fb[p].get(k))
                first = f"`{p}`: {k}"
                break
            if not first and set(fa) != set(fb):
                diff = sorted(set(fa) ^ set(fb))
                first = f"`{diff[0]}` in one run only ({len(diff)} files)"
            total += len(both)
            same += len(ident)
            print(f"| {job} | {root} | {len(fa)} | {len(fb)} | {set(fa) == set(fb)} | {len(ident)} of {len(both)} | {first or '-'} |")
    print(f"\nfiles in both runs: {total}; identical on every compared field: {same}")
    for job in sorted(set(a) & set(b)):
        print(f"{job}: run 1 {a[job]['date']} probe {a[job]['probe_sha256'][:12]}; run 2 {b[job]['date']} probe {b[job]['probe_sha256'][:12]}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
