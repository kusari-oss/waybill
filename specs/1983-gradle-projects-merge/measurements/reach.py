"""Spec 1983: components a CycloneDX document's subject does not reach, by
orphan reason.

    reach.py <doc.cdx.json> [list]

`-` is no `waybill:orphan-reason`. `unexplained` also excludes a component
carrying C151 (`waybill:unresolved-reason`), which the orphan classifier
counts as explained (`already_explained`, generate/orphan_reason.rs), and
`gradle` counts the unexplained ones whose source files include a Gradle file.
With `list`, prints each component with no orphan reason.
"""
import json, sys, collections
d = json.load(open(sys.argv[1]))
g = {x["ref"]: x.get("dependsOn") or [] for x in d.get("dependencies") or []}
root = d["metadata"]["component"]["bom-ref"]
seen, queue = {root}, [root]
while queue:
    for n in g.get(queue.pop(), []):
        if n not in seen:
            seen.add(n); queue.append(n)
allc = []
def walk(cs):
    for c in cs or []:
        allc.append(c); walk(c.get("components"))
walk(d.get("components"))
orph = [c for c in allc if c.get("bom-ref") not in seen]
reasons = collections.Counter(next((p["value"] for p in c.get("properties") or [] if p["name"] == "waybill:orphan-reason"), "-") for c in orph)
def prop(c, k):
    return next((p["value"] for p in c.get("properties") or [] if p["name"] == k), None)
unexplained = [c for c in orph if prop(c, "waybill:orphan-reason") is None and prop(c, "waybill:unresolved-reason") is None]
gradle = [c for c in unexplained if any(n in (prop(c, "waybill:source-files") or "") for n in ("build.gradle", "gradle.lockfile"))]
print(f"subject={d['metadata']['component'].get('purl') or root} components={len(allc)} unreachable={len(orph)} "
      f"reasons={dict(sorted(reasons.items()))} unexplained={len(unexplained)} gradle-unexplained={len(gradle)}")
if len(sys.argv) > 2:
    for c in orph:
        if not any(p["name"] == "waybill:orphan-reason" for p in c.get("properties") or []):
            files = next((p["value"] for p in c.get("properties") or [] if p["name"] == "waybill:source-files"), "")
            print("  no-reason", c.get("purl"), files[:150])
