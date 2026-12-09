import json, sys
def walk(cs):
    for c in cs or []:
        yield c; yield from walk(c.get("components"))
def count(doc):
    if not isinstance(doc, dict): return None, None
    if doc.get("bomFormat") == "CycloneDX":
        cs = list(walk(doc.get("components")))
        mc = doc.get("metadata", {}).get("component")
        if mc: cs.append(mc)
        fs = [c for c in cs if "?file-sha256=" in (c.get("purl") or "")]
        return "cdx", sum(1 for c in fs if not c.get("hashes"))
    if "spdxVersion" in doc:
        n = 0
        for p in doc.get("packages", []):
            refs = [r.get("referenceLocator","") for r in p.get("externalRefs", []) if r.get("referenceType") == "purl"]
            if any("?file-sha256=" in r for r in refs) and not p.get("checksums"): n += 1
        return "spdx23", n
    if "@graph" in doc:
        n = 0
        for e in doc["@graph"]:
            if e.get("type") == "software_Package" and "?file-sha256=" in (e.get("software_packageUrl") or "") and not e.get("verifiedUsing"): n += 1
        return "spdx3", n
    return None, None
tot = 0; files = 0
for f in open(sys.argv[1]).read().split():
    try: doc = json.load(open(f))
    except Exception as ex: print("UNPARSED", f, type(ex).__name__); continue
    k, n = count(doc)
    if k is None: print("OTHER", f); continue
    if n: print(n, k, f); tot += n; files += 1
print("TOTAL", tot, "in", files, "files")
