"""Spec 2013: the versions of public maven_install.json files (GitHub code search, first 40 results).

Usage: python3 -I maven-install-census.py <empty-dir>. Needs an authenticated `gh`. The fetched
files are third-party and stay in <empty-dir>; only the counts are committed (maven-install-census.txt).
"""
import collections, json, pathlib, subprocess, sys
out = pathlib.Path(sys.argv[1])
rows = subprocess.run(["gh", "api", "search/code?q=filename:maven_install.json&per_page=40",
                       "-q", '.items[] | "\\(.repository.full_name) \\(.path)"'],
                      capture_output=True, text=True, check=True).stdout.split("\n")
versions, depth = collections.Counter(), collections.Counter()
for i, row in enumerate(r for r in rows if r):
    repo, p = row.split(" ", 1)
    depth["root" if "/" not in p else "below the root"] += 1
    raw = subprocess.run(["gh", "api", "-H", "Accept: application/vnd.github.raw", f"repos/{repo}/contents/{p}"],
                         capture_output=True, text=True).stdout
    (out / f"f{i}.json").write_text(raw)
    try:
        d = json.loads(raw)
    except ValueError:
        versions["unparsable"] += 1
        continue
    versions[str(d.get("version") or ("1 (dependency_tree)" if "dependency_tree" in d else "?"))] += 1
print("version:", dict(sorted(versions.items())))
print("place:", dict(depth))
