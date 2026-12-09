import json, sys, collections
doc = json.load(open(sys.argv[1]))
def walk(cs):
    for c in cs or []:
        yield c
        yield from walk(c.get("components"))
comps = list(walk(doc.get("components")))
mc = doc.get("metadata", {}).get("component")
if mc: comps.append(mc)
def prop(c, k):
    for p in c.get("properties", []) or []:
        if p.get("name") == k: return p.get("value")
fs = [c for c in comps if "?file-sha256=" in (c.get("purl") or "")]
nohash = [c for c in fs if not c.get("hashes")]
withhash = [c for c in fs if c.get("hashes")]
print("components", len(comps), "file-sha256", len(fs), "no-hash", len(nohash), "with-hash", len(withhash))
print("no-hash by C10:", dict(collections.Counter(prop(c, "waybill:binary-class") for c in nohash)))
print("with-hash by C10:", dict(collections.Counter(prop(c, "waybill:binary-class") for c in withhash)))
mism = [c for c in withhash if not any(h.get("content") == c["purl"].split("?file-sha256=")[1].split("&")[0] for h in c["hashes"])]
print("with-hash whose hash != purl sha:", len(mism))
nohash_sha = {c["purl"].split("?file-sha256=")[1].split("&")[0] for c in nohash}
tier = [c for c in comps if prop(c, "waybill:component-tier") == "file"]
hit = [c for c in tier if any(h.get("content") in nohash_sha for h in c.get("hashes", []))]
print("file-tier components", len(tier), "whose hash equals a hashless binary's:", len(hit))
for c in hit[:10]: print("  ", c.get("name"), prop(c, "waybill:file-paths"))
print("distinct shas among hashless:", len(nohash_sha))
