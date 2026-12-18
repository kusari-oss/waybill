"""Spec 1978: print each package component's identity fields from a CycloneDX
document (purl, version, CPE present, supplier, registry/vcs references, and
the identity-related waybill properties). Run with `python3 -I -B`.

    show_ident.py <doc.cdx.json>
"""
import json,sys
d=json.load(open(sys.argv[1]))
mc=d["metadata"].get("component",{})
print("  subject:", mc.get("purl"), mc.get("version"))
def walk(cs):
    for c in cs:
        yield c
        yield from walk(c.get("components",[]))
keys=("waybill:requirement-ranges","waybill:source-type","waybill:unresolved-reason","waybill:component-role","waybill:direct-url-source")
for c in walk(d.get("components",[])):
    if not c.get("purl"): continue
    props={p["name"]:p["value"] for p in c.get("properties",[])}
    extra=" ".join(f"{k.split(':')[1]}={props[k][:90]}" for k in keys if k in props)
    refs=" ".join(f"{r['type']}={r['url'][:80]}" for r in c.get("externalReferences",[]) if r["type"] in ("distribution","vcs"))
    sup=(c.get("supplier") or {}).get("name","")
    print(f"  {c['purl']} | v={c.get('version')} | cpe={'yes' if c.get('cpe') else 'no'} | sup={sup} | {refs} | {extra}")
