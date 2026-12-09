"""Spec 1712 T006: per committed baseline, the number of components that are
files waybill hashed, per format: each is predicted to gain exactly one
SHA-512 (FR-001).

File component: a PURL carrying `file-sha256`, or a file-tier component
(CycloneDX property / SPDX 2.3 annotation `waybill:component-tier` = `file`;
in SPDX 3 a `software_File` carrying a SHA-256).

Usage: python3 -I -B predict_sha512.py <file>...  → "<n> <fmt> <file>" for n > 0
"""
import json, sys

def walk(cs):
    for c in cs or []:
        yield c
        yield from walk(c.get("components"))

def is_tier_cdx(c):
    return any(p.get("name") == "waybill:component-tier" and p.get("value") == "file" for p in c.get("properties", []) or [])

def is_tier_spdx23(p):
    for a in p.get("annotations", []) or []:
        try:
            v = json.loads(a.get("comment", ""))
        except Exception:
            continue
        if v.get("field") == "waybill:component-tier" and v.get("value") == "file":
            return True
    return False

def count(d):
    if not isinstance(d, dict):
        return None, 0
    if d.get("bomFormat") == "CycloneDX":
        cs = list(walk(d.get("components")))
        mc = d.get("metadata", {}).get("component")
        if mc:
            cs.append(mc)
        return "cdx", sum(1 for c in cs if "?file-sha256=" in (c.get("purl") or "") or is_tier_cdx(c))
    if "spdxVersion" in d:
        n = 0
        for p in d.get("packages", []):
            refs = [r.get("referenceLocator", "") for r in p.get("externalRefs", []) if r.get("referenceType") == "purl"]
            if any("?file-sha256=" in r for r in refs) or is_tier_spdx23(p):
                n += 1
        return "spdx23", n
    if "@graph" in d:
        n = 0
        for e in d["@graph"]:
            if e.get("type") == "software_Package" and "?file-sha256=" in (e.get("software_packageUrl") or ""):
                n += 1
            elif e.get("type") == "software_File" and any(h.get("algorithm") == "sha256" for h in e.get("verifiedUsing", []) or []):
                n += 1
        return "spdx3", n
    return None, 0

for f in sys.argv[1:]:
    try:
        d = json.load(open(f))
    except Exception:
        continue
    fmt, n = count(d)
    if fmt and n:
        print(n, fmt, f)
