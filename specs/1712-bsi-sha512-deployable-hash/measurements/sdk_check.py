"""Spec 1712 T022: the SDK after-run, against predictions.md.

Usage: python3 -I -B sdk_check.py <sdk root> <base dir> <branch dir> <profile dir>
Each dir holds waybill.{cdx,spdx,spdx3}.json from one scan of the SDK.
"""
import copy, hashlib, json, os, sys, urllib.parse

sdk, base, branch, profile = sys.argv[1:5]
src = open(os.path.join(os.path.dirname(__file__), "check_sha512_churn.py")).read().split("base, tsv, files =")[0]
ns = {}; exec(src, ns); strip = ns["strip"]
FMTS = ("cdx", "spdx", "spdx3")
import re
VARYING = [(re.compile(r'"(serialNumber|timestamp|created|annotationDate|documentNamespace)": "[^"]*"'), r'"\1": "<masked>"'),
           (re.compile(r'doc-[A-Z2-7]{16,32}'), 'doc-<masked>'),
           (re.compile(r'urn:uuid:[0-9a-f-]{36}'), 'urn:uuid:<masked>')]
def load(d, f):
    t = open(f"{d}/waybill.{f}.json").read()
    for rx, rep in VARYING:
        t = rx.sub(rep, t)
    return json.loads(t)

def cdx_components(doc):
    out = []
    def walk(cs):
        for c in cs or []:
            out.append(c); walk(c.get("components"))
    walk(doc.get("components"))
    if doc.get("metadata", {}).get("component"):
        out.append(doc["metadata"]["component"])
    return out

def is_file(c):
    return "file-sha256=" in (c.get("purl") or "") or any(
        p["name"] == "waybill:component-tier" and p["value"] == "file" for p in c.get("properties", []))

def alg(c, a):
    return [h["content"] for h in c.get("hashes", []) if h["alg"] == a]

print("## Sizes (bytes)")
for f in FMTS:
    s = [os.path.getsize(f"{d}/waybill.{f}.json") for d in (base, branch, profile)]
    print(f"{f}: base {s[0]:,}  branch {s[1]:,} ({(s[1]-s[0])/s[0]:+.2%})  profile {s[2]:,} ({(s[2]-s[1])/s[1]:+.2%} over branch, {(s[2]-s[0])/s[0]:+.2%} over base)")

print("\n## Branch vs base: SHA-512 only")
for f in FMTS:
    a, b = load(base, f), load(branch, f)
    na, nb = strip(a), strip(b)
    print(f"{f}: SHA-512 gained {nb - na}, rest {'equal' if a == b else 'DIFFERS'}")

bc = cdx_components(load(branch, "cdx"))
files = [c for c in bc if is_file(c)]
with512 = [c for c in bc if alg(c, "SHA-512")]
print(f"\ncdx file components {len(files)}, with exactly one SHA-512 {sum(len(alg(c,'SHA-512')) == 1 for c in files)}, "
      f"non-file components with a SHA-512 {sum(1 for c in with512 if not is_file(c))}")

print("\n## Profile")
pc = load(profile, "cdx")
comps = cdx_components(pc)
refs = fnames = agree = 0
checked = mismatched = members = 0
for c in comps:
    dist = [r for r in c.get("externalReferences", []) if r["type"] == "distribution" and r.get("hashes")]
    fn = [p for p in c.get("properties", []) if p["name"] == "bsi:component:filename"]
    refs += len(dist); fnames += len(fn)
    for r in dist:
        h = [x["content"] for x in r["hashes"] if x["alg"] == "SHA-512"]
        agree += h == alg(c, "SHA-512")
        path = urllib.parse.unquote(r["url"])
        if "!/" in path:
            members += 1; continue
        with open(os.path.join(sdk, path), "rb") as fh:
            h256, h512 = hashlib.sha256(), hashlib.sha512()
            for chunk in iter(lambda: fh.read(1 << 20), b""):
                h256.update(chunk); h512.update(chunk)
        checked += 1
        mismatched += not (h512.hexdigest() == h[0] and alg(c, "SHA-256") == [h256.hexdigest()])
print(f"cdx distribution refs with a SHA-512 {refs}, filename properties {fnames}, ref SHA-512 == component SHA-512 {agree}")
print(f"files re-hashed from the SDK via the ref url {checked}, SHA-256 or SHA-512 differing {mismatched}, archive members skipped {members}")

g = load(profile, "spdx3")["@graph"]
by_id = {e.get("spdxId"): e for e in g}
rels = [e for e in g if e.get("relationshipType") == "hasDistributionArtifact"]
ok = 0
for r in rels:
    pkg, f = by_id[r["from"]], by_id[r["to"][0]]
    v = lambda e: sorted((h["algorithm"], h["hashValue"]) for h in e.get("verifiedUsing", []))
    ok += r.get("completeness") == "complete" and f["type"] == "software_File" and v(pkg) == v(f)
tier = [e for e in g if e.get("type") == "software_File" and e["spdxId"] not in {r["to"][0] for r in rels}]
print(f"spdx3 hasDistributionArtifact {len(rels)}, distribution files {len({r['to'][0] for r in rels})}, file hashes == package hashes {ok}")
print(f"spdx3 other software_File (file tier) {len(tier)}, with one SHA-512 {sum(sum(h['algorithm']=='sha512' for h in e.get('verifiedUsing',[]))==1 for e in tier)}")

c262 = []
c262.append([p["value"] for p in pc["metadata"].get("properties", []) if p["name"] == "waybill:profile"])
c262.append([json.loads(a["comment"])["value"] for a in load(profile, "spdx").get("annotations", []) if "waybill:profile" in a.get("comment", "")])
c262.append([json.loads(e["statement"])["value"] for e in g if e.get("type") == "Annotation" and "waybill:profile" in e.get("statement", "")])
print(f"C262 per format {c262}")

def unplace_cdx(d):
    d = copy.deepcopy(d)
    for c in cdx_components(d):
        if "externalReferences" in c:
            c["externalReferences"] = [r for r in c["externalReferences"] if not (r["type"] == "distribution" and r.get("hashes"))]
            if not c["externalReferences"]: del c["externalReferences"]
        if "properties" in c:
            c["properties"] = [p for p in c["properties"] if p["name"] != "bsi:component:filename"]
    d["metadata"]["properties"] = [p for p in d["metadata"].get("properties", []) if p["name"] != "waybill:profile"]
    return d
def unplace_spdx(d):
    d = copy.deepcopy(d); d["annotations"] = [a for a in d.get("annotations", []) if "waybill:profile" not in a.get("comment", "")]; return d
def unplace_spdx3(d):
    d = copy.deepcopy(d); dist = {e["to"][0] for e in d["@graph"] if e.get("relationshipType") == "hasDistributionArtifact"}
    d["@graph"] = [e for e in d["@graph"] if e.get("relationshipType") != "hasDistributionArtifact" and e.get("spdxId") not in dist
                   and not (e.get("type") == "Annotation" and "waybill:profile" in e.get("statement", ""))]
    return d
mask = lambda d: {k: v for k, v in d.items() if k not in ("serialNumber",)}
for f, fn in zip(FMTS, (unplace_cdx, unplace_spdx, unplace_spdx3)):
    a, b = fn(load(profile, f)), load(branch, f)
    print(f"profile minus placement == branch ({f}): {a == b}")
