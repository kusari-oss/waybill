"""Spec 1711 T008: every changed baseline differs from the base only by
SHA-256 entries added to components whose PURL carries `file-sha256`, each
equal to that digest, and by exactly the predicted number of them.

Usage: python3 -I -B check_baseline_churn.py <base-rev> <predicted.tsv> <file>...
Prints one line per file: OK/FAIL, gained-per-format, predicted.
"""
import json, subprocess, sys

def walk(cs):
    for c in cs or []:
        yield c
        yield from walk(c.get("components"))

def digest(purl):
    if purl and "?file-sha256=" in purl:
        return purl.split("?file-sha256=")[1].split("&")[0]

def strip(doc):
    """Removes each file-sha256 component's own SHA-256 entries; returns the count removed."""
    n = 0
    if not isinstance(doc, dict):
        return 0, None
    if doc.get("bomFormat") == "CycloneDX":
        comps = list(walk(doc.get("components")))
        mc = doc.get("metadata", {}).get("component")
        if mc:
            comps.append(mc)
        for c in comps:
            d = digest(c.get("purl"))
            if d and "hashes" in c:
                keep = [h for h in c["hashes"] if not (h.get("alg") == "SHA-256" and h.get("content") == d)]
                n += len(c["hashes"]) - len(keep)
                if keep: c["hashes"] = keep
                else: del c["hashes"]
        return n, "cdx"
    if "spdxVersion" in doc:
        for p in doc.get("packages", []):
            purl = next((r.get("referenceLocator") for r in p.get("externalRefs", []) if r.get("referenceType") == "purl"), None)
            d = digest(purl)
            if d and "checksums" in p:
                keep = [h for h in p["checksums"] if not (h.get("algorithm") == "SHA256" and h.get("checksumValue") == d)]
                n += len(p["checksums"]) - len(keep)
                if keep: p["checksums"] = keep
                else: del p["checksums"]
        return n, "spdx23"
    if "@graph" in doc:
        for e in doc["@graph"]:
            d = digest(e.get("software_packageUrl")) if e.get("type") == "software_Package" else None
            if d and "verifiedUsing" in e:
                keep = [h for h in e["verifiedUsing"] if not (h.get("algorithm") == "sha256" and h.get("hashValue") == d)]
                n += len(e["verifiedUsing"]) - len(keep)
                if keep: e["verifiedUsing"] = keep
                else: del e["verifiedUsing"]
        return n, "spdx3"
    return 0, None

base, tsv, files = sys.argv[1], sys.argv[2], sys.argv[3:]
pred = {}
for line in open(tsv):
    k, fmt, f = line.split()
    pred[f] = int(k)
bad = 0
for f in files:
    old_text = subprocess.run(["git", "show", f"{base}:{f}"], capture_output=True, text=True).stdout
    new_text = open(f).read()
    try:
        old, new = json.loads(old_text), json.loads(new_text)
    except Exception:
        print("FAIL not-json", f); bad += 1; continue
    a, fmt = strip(old)
    b, _ = strip(new)
    gained = b - a
    same = old == new
    ok = same and gained == pred.get(f, 0)
    if not ok:
        bad += 1
    print("OK  " if ok else "FAIL", fmt, f"gained={gained}", f"predicted={pred.get(f, 0)}", "rest-equal" if same else "REST-DIFFERS", f)
print("files", len(files), "failures", bad)
