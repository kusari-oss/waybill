#!/usr/bin/env python3
"""Spec 1971 (T024): caliptra-sw's branch document against
`caliptra_predictions.json`, and its crates.io crates against main's.

    check_caliptra.py <main.cdx.json> <branch.cdx.json>

Run with `python3 -I -B`. Components are found recursively (CycloneDX nests).
"""
import json
import os
import sys
import urllib.parse

HERE = os.path.dirname(os.path.abspath(__file__))


def components(doc):
    out = []
    stack = list(doc.get("components", []))
    if doc.get("metadata", {}).get("component"):
        stack.append(doc["metadata"]["component"])
    while stack:
        c = stack.pop()
        out.append(c)
        stack.extend(c.get("components", []))
    return out


def prop(c, name):
    for p in c.get("properties", []) or []:
        if p.get("name") == name:
            return p.get("value")
    return None


def vcs_url(purl):
    q = purl.partition("?")[2]
    for pair in q.split("&"):
        k, _, v = pair.partition("=")
        if k == "vcs_url":
            return urllib.parse.unquote(v)
    return None


def main(main_path, branch_path):
    main_doc = json.load(open(main_path))
    branch_doc = json.load(open(branch_path))
    preds = json.load(open(os.path.join(HERE, "caliptra_predictions.json")))
    branch = [c for c in components(branch_doc) if str(c.get("purl", "")).startswith("pkg:cargo/")]
    findings = []
    for p in preds["components"]:
        head = f"pkg:cargo/{p['name']}@{p['version']}"
        found = [c for c in branch if c["purl"].split("?")[0] == head]
        if len(found) != 1:
            findings.append(f"{head}: {len(found)} components")
            continue
        c = found[0]
        if p["source_type"] == "git":
            if vcs_url(c["purl"]) != p["vcs_url"]:
                findings.append(f"{head}: vcs_url {vcs_url(c['purl'])!r}, predicted {p['vcs_url']!r}")
            vcs = [r["url"] for r in c.get("externalReferences", []) if r["type"] == "vcs"]
            if vcs != [p["vcs_url"]]:
                findings.append(f"{head}: vcs references {vcs}")
        elif "?" in c["purl"]:
            findings.append(f"{head}: qualified {c['purl']}")
        if prop(c, "waybill:source-type") != p["source_type"]:
            findings.append(f"{head}: source-type {prop(c, 'waybill:source-type')}")
        refs = [r["type"] for r in c.get("externalReferences", []) if r["type"] != "vcs"]
        if refs:
            findings.append(f"{head}: references {refs}")
        if c.get("supplier"):
            findings.append(f"{head}: supplier {c['supplier']}")
        if c.get("licenses"):
            findings.append(f"{head}: licences {c['licenses']}")
        if prop(c, "waybill:deps-dev-match"):
            findings.append(f"{head}: deps.dev match")
        if prop(c, "waybill:deps-dev-outcome") != p["c191"]:
            findings.append(f"{head}: C191 {prop(c, 'waybill:deps-dev-outcome')!r}")
    # The crates.io crates, compared whole with main's.
    def crates_io(doc):
        out = {}
        for c in components(doc):
            purl = str(c.get("purl", ""))
            if purl.startswith("pkg:cargo/") and "?" not in purl and prop(c, "waybill:source-type") is None:
                out.setdefault(purl, []).append(json.dumps(c, sort_keys=True))
        return out
    a, b = crates_io(main_doc), crates_io(branch_doc)
    if set(a) != set(b):
        findings.append(f"crates.io crates: {len(set(a) - set(b))} only at main, {len(set(b) - set(a))} only on the branch")
    changed = sorted(k for k in set(a) & set(b) if sorted(a[k]) != sorted(b[k]))
    for k in changed:
        findings.append(f"crates.io crate changed: {k}")
    print(f"{len(preds['components'])} predicted components, {len(a)} crates.io crates at main, {len(changed)} changed, {len(findings)} findings")
    for f in findings:
        print("  " + f)
    return 1 if findings else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1], sys.argv[2]))
