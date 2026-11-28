"""summarize.py <label> <outdir-with-3-docs>: one TSV block of components and edges per format."""
import json, sys, os
label, d = sys.argv[1], sys.argv[2]
def cdx():
    doc = json.load(open(os.path.join(d, "w.cdx.json")))
    comps = {}
    def walk(cs):
        for c in cs:
            comps[c["bom-ref"]] = c.get("purl", c["bom-ref"]); walk(c.get("components", []))
    walk(doc.get("components", []))
    m = doc["metadata"].get("component")
    if m: comps[m["bom-ref"]] = m.get("purl", m["bom-ref"])
    edges = sorted((comps.get(x["ref"], x["ref"]), comps.get(t, t)) for x in doc.get("dependencies", []) for t in x.get("dependsOn", []))
    return sorted(comps.values()), edges
def spdx23():
    doc = json.load(open(os.path.join(d, "w.spdx.json")))
    p = {}
    for k in doc["packages"]:
        refs = [r["referenceLocator"] for r in k.get("externalRefs", []) if r.get("referenceType") == "purl"]
        p[k["SPDXID"]] = refs[0] if refs else k["name"]
    e = sorted((p.get(r["spdxElementId"]), p.get(r["relatedSpdxElement"])) for r in doc["relationships"] if r["relationshipType"] == "DEPENDS_ON")
    return sorted(p.values()), e
def spdx3():
    doc = json.load(open(os.path.join(d, "w.spdx3.json")))
    g = doc.get("@graph", doc.get("graph", []))
    p = {x["spdxId"]: x.get("software_packageUrl", x.get("name")) for x in g if x.get("type") == "software_Package"}
    e = sorted((p.get(x["from"]), p.get(t)) for x in g if x.get("type") == "Relationship" and x.get("relationshipType") == "dependsOn" for t in x.get("to", []))
    return sorted(p.values()), e
for fmt, f in (("cdx", cdx), ("spdx23", spdx23), ("spdx3", spdx3)):
    comps, edges = f()
    for c in comps: print(f"{label}\t{fmt}\tcomponent\t{c}")
    for a, b in edges: print(f"{label}\t{fmt}\tedge\t{a} -> {b}")
