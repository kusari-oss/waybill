#!/usr/bin/env python3
"""Spec 1978: count the five wrong-identity defects in CycloneDX documents.

    count_defects.py <doc.cdx.json>...

Prints one line per document: components (recursive, subject included) and
each defect's count. Run with `python3 -I -B`.
"""
import json
import sys

NON_REGISTRY = ("file:", "github:", "git+", "git:", "http:", "https:", "link:", "workspace:")
PLACEHOLDER = ("{{", "}}", "<%", "%>")


def walk(cs):
    for c in cs:
        yield c
        yield from walk(c.get("components", []))


def props(c):
    return {p["name"]: p["value"] for p in c.get("properties", [])}


def counts(doc):
    mc = (doc.get("metadata") or {}).get("component")
    cs = list(walk(doc.get("components", []))) + ([mc] if mc else [])
    n = {k: 0 for k in ("components", "pypi-unknown", "pypi-direct-claims-pypi", "version-variable",
                        "pub-sdk-mismatch", "npm-specifier-version", "placeholder-name")}
    for c in cs:
        purl = c.get("purl") or ""
        ver = c.get("version") or ""
        p = props(c)
        n["components"] += 1
        if purl.startswith("pkg:pypi/unknown"):
            n["pypi-unknown"] += 1
        if purl.startswith("pkg:pypi/") and p.get("waybill:source-type") in ("git", "url", "local") \
                and (c.get("supplier") or {}).get("name") == "PyPI":
            n["pypi-direct-claims-pypi"] += 1
        if "$" in ver or "$" in purl.split("?")[0]:
            n["version-variable"] += 1
        if purl.startswith("pkg:pub/") and p.get("waybill:source-type") == "pub-sdk":
            pv = purl.split("@", 1)[1].split("?")[0] if "@" in purl else ""
            if pv != ver:
                n["pub-sdk-mismatch"] += 1
        if purl.startswith("pkg:npm/") and ver.startswith(NON_REGISTRY):
            n["npm-specifier-version"] += 1
        if any(m in (c.get("name") or "") or m in purl for m in PLACEHOLDER):
            n["placeholder-name"] += 1
    return n


for path in sys.argv[1:]:
    n = counts(json.load(open(path)))
    print(path.rsplit("/", 1)[-1], " ".join(f"{k}={v}" for k, v in n.items()))
