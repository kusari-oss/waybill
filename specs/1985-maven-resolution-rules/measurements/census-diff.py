"""Spec 1985 (T003): compare two census runs (census.sh) tree by tree: Maven
components, Maven edges, pkg:generic JAR components, and C151 texts.
Usage: census-diff.py BASE_DIR HEAD_DIR"""
import json, sys, pathlib, re
def facts(path):
    d = json.load(open(path))
    comps = []
    def walk(cs):
        for c in cs or []:
            comps.append(c); walk(c.get("components"))
    walk(d.get("components")); comps.append(d.get("metadata", {}).get("component") or {})
    ref = {c.get("bom-ref"): (c.get("purl") or "").split("?")[0] for c in comps}
    maven = {ref[c.get("bom-ref")] for c in comps if (c.get("purl") or "").startswith("pkg:maven/")}
    jars = {ref[c.get("bom-ref")] for c in comps if re.match(r"pkg:generic/.*\.(jar|war|ear)$", ref.get(c.get("bom-ref"), ""))}
    edges = {(ref.get(x["ref"], x["ref"]), ref.get(t, t)) for x in d.get("dependencies") or [] for t in x.get("dependsOn") or []}
    medges = {e for e in edges if e[0].startswith("pkg:maven/") or e[1].startswith("pkg:maven/")}
    c151 = {(ref[c.get("bom-ref")], p["value"]) for c in comps for p in c.get("properties") or [] if p["name"] == "waybill:unresolved-reason" and (c.get("purl") or "").startswith("pkg:maven/")}
    return {"maven": maven, "jars": jars, "edges": medges, "c151": c151}
base, head = pathlib.Path(sys.argv[1]), pathlib.Path(sys.argv[2])
changed = 0
for b in sorted(base.glob("*.cdx.json")):
    h = head / b.name
    if not h.exists():
        print(f"{b.name}: MISSING in head"); changed += 1; continue
    fb, fh = facts(b), facts(h)
    diffs = {k: (sorted(fb[k] - fh[k]), sorted(fh[k] - fb[k])) for k in fb if fb[k] != fh[k]}
    if diffs:
        changed += 1; print(f"== {b.name}")
        for k, (gone, new) in diffs.items():
            print(f"   {k}: -{len(gone)} +{len(new)}")
            for x in gone[:6]: print(f"     - {x}")
            for x in new[:6]: print(f"     + {x}")
print(f"{changed} of {len(list(base.glob('*.cdx.json')))} trees differ")
