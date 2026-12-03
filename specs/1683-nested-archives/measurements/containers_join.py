"""Join the container census with a waybill CycloneDX document (spec 1683, FR-001b).

Usage: python3 -I -B containers_join.py <containers.json> <scan.cdx.json>

For every top-level record (depth 1), reports whether the document names the
file at all (a component whose `waybill:source-files` or
`evidence.occurrences[].location` is the archive's path), and how many
components name a file in the archive's own directory. Components are counted
recursively: CycloneDX components nest.

A measuring script over two outputs, not a model of a reader.
"""

import json
import os
import sys

census = json.load(open(sys.argv[1]))
doc = json.load(open(sys.argv[2]))


def walk(cs):
    for c in cs or []:
        yield c
        yield from walk(c.get("components"))


paths = {}
for c in walk(doc.get("components")):
    ps = set()
    for p in c.get("properties") or []:
        if p.get("name") == "waybill:source-files":
            v = p.get("value") or ""
            try:
                vals = json.loads(v)
                vals = vals if isinstance(vals, list) else [str(vals)]
            except ValueError:
                vals = [s for s in v.split(",") if s]
            ps.update(vals)
    for o in (c.get("evidence") or {}).get("occurrences") or []:
        if o.get("location"):
            ps.add(o["location"])
    for p in ps:
        paths.setdefault(p.lstrip("/"), []).append(c.get("bom-ref") or c.get("purl"))

top = [r for r in census["records"] if r["depth"] == 1]
named = 0
print("| archive | format | compression | named in document | components in its directory |")
print("|---|---|---|---|---|")
for r in sorted(top, key=lambda r: r["path"]):
    hit = r["path"] in paths
    named += hit
    d = os.path.dirname(r["path"])
    beside = sum(1 for p in paths if os.path.dirname(p) == d)
    print(f"| `{r['path'][:120]}` | {r['format']} | {r['compression'] or ''} | {'yes' if hit else 'no'} | {beside} |")
print()
print(f"top-level records: {len(top)}; named in document: {named}; "
      f"components in document: {sum(1 for _ in walk(doc.get('components')))}")
