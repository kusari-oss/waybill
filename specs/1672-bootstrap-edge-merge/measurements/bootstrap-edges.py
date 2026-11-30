"""Spec 1672 FR-001 (document side): every dependency edge from a component
that is not a bootstrap boot library into one (C218 ghc-binary-*), and whether
the same source also has an edge to another compiler's copy of that library.
Reads committed CycloneDX goldens only. Run: python3 -I -B <this> <cdx.json>..."""
import json, sys

def comps(doc):
    out, stack = [], list(doc.get("components", []))
    while stack:
        c = stack.pop(); out.append(c); stack.extend(c.get("components", []))
    return out

def prop(c, name):
    for p in c.get("properties", []):
        if p.get("name") == name:
            return p.get("value")

for path in sys.argv[1:]:
    doc = json.load(open(path))
    cs = {c["bom-ref"]: c for c in comps(doc) if "bom-ref" in c}
    label = {r: prop(c, "waybill:boot-library-compiler") for r, c in cs.items()}
    boot = lambda r: (label.get(r) or "").startswith("ghc-binary-")
    rows, sources = [], set()
    for d in doc.get("dependencies", []):
        src = d["ref"]
        if src not in cs or boot(src):
            continue
        tgts = d.get("dependsOn", [])
        for t in tgts:
            if not boot(t):
                continue
            name = cs[t].get("name")
            twin = [u for u in tgts if u != t and cs.get(u, {}).get("name") == name and label.get(u)]
            rows.append((cs[src].get("purl"), cs[src].get("scope", "-"), cs[t].get("purl"), label[t],
                         ",".join(f"{cs[u].get('purl')}[{label[u]}]" for u in twin) or "NONE"))
            sources.add(src)
    print(f"== {path.split('/')[-2]}: {len(rows)} edges from {len(sources)} sources into bootstrap boot libraries; "
          f"{sum(r[4]=='NONE' for r in rows)} without a twin edge")
    for r in sorted(rows):
        print("  ", *r)
