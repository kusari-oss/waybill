"""Spec 2015: the versions and shapes of public deno.lock files (GitHub code search, first 40 results).

Usage: python3 -I deno-lock-census.py <empty-dir>. Needs an authenticated `gh`. The fetched files are
third-party and stay in <empty-dir>; only the counts are committed (deno-lock-census.txt).
"""
import collections, json, pathlib, subprocess, sys, time, urllib.parse
out = pathlib.Path(sys.argv[1])
rows = subprocess.run(["gh", "api", "search/code?q=filename:deno.lock&per_page=40", "-q", '.items[] | "\\(.repository.full_name) \\(.path)"'],
                      capture_output=True, text=True, check=True).stdout.split("\n")
v, place, hosts, deps = collections.Counter(), collections.Counter(), collections.Counter(), collections.Counter()
remote_files = members = 0
for i, row in enumerate(r for r in rows if r):
    repo, p = row.split(" ", 1)
    place["root" if "/" not in p else "below the root"] += 1
    raw = subprocess.run(["gh", "api", "-H", "Accept: application/vnd.github.raw", f"repos/{repo}/contents/{p}"], capture_output=True, text=True).stdout
    (out / f"f{i}.json").write_text(raw)
    time.sleep(1)
    try:
        d = json.loads(raw)
    except ValueError:
        v["unparsable"] += 1
        continue
    v[str(d.get("version", "?"))] += 1
    if d.get("remote"):
        remote_files += 1
    for u in d.get("remote") or {}:
        hosts[urllib.parse.urlparse(u).netloc] += 1
    if (d.get("workspace") or {}).get("members"):
        members += 1
    npm = d.get("npm") or (d.get("packages") or {}).get("npm") or {}
    for e in npm.values():
        ds = e.get("dependencies") if isinstance(e, dict) else None
        if isinstance(ds, dict):
            deps["map (version 3)"] += 1
        for dd in ds if isinstance(ds, list) else []:
            deps["versioned" if "@" in dd.lstrip("@") else "bare"] += 1
print("version:", dict(sorted(v.items())))
print("place:", dict(place))
print("with remote:", remote_files, "remote URLs:", sum(hosts.values()), "hosts:", hosts.most_common(10))
print("with workspace.members:", members)
print("npm dependency forms:", dict(deps))
