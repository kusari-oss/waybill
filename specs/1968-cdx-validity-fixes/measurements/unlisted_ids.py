"""Spec 1968 research R6: committed CycloneDX documents holding a license.id
their declared version's list lacks.

    git ls-files '*.json' | python3 -I -B specs/1968-cdx-validity-fixes/measurements/unlisted_ids.py <spdx-1.6.schema.json> <spdx-1.7.schema.json>
"""
import collections, json, pathlib, sys

enum = {"1.6": set(json.loads(pathlib.Path(sys.argv[1]).read_text())["enum"]),
        "1.7": set(json.loads(pathlib.Path(sys.argv[2]).read_text())["enum"])}
docs, byver, hits = 0, collections.Counter(), []
for line in sys.stdin:
    try:
        d = json.loads(pathlib.Path(line.strip()).read_text())
    except Exception:
        continue
    if not isinstance(d, dict) or d.get("bomFormat") != "CycloneDX":
        continue
    docs += 1
    v = d.get("specVersion")
    byver[v] += 1
    if v not in enum:
        continue
    bad, stack = collections.Counter(), [d]
    while stack:
        x = stack.pop()
        if isinstance(x, dict):
            lic = x.get("license")
            if isinstance(lic, dict) and "id" in lic and lic["id"] not in enum[v]:
                bad[lic["id"]] += 1
            stack.extend(x.values())
        elif isinstance(x, list):
            stack.extend(x)
    if bad:
        hits.append((line.strip(), v, dict(bad)))
print(f"CycloneDX documents: {docs} {dict(byver)}")
for h in hits:
    print("  unlisted license.id:", h)
