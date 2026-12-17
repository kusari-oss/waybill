#!/usr/bin/env python3
"""Spec 1972: which CycloneDX documents carry flat-attached root edges.

A root target is a flat-attach candidate when it is a top-level component
(not nested), not a main module, and no other component's `dependsOn` lists
it: the fallback's definition of a graph-top. An emitted edge does not say
it was synthesized, so anchors (a supplement's dependencies, top-level git
submodules, requirements at the scan root) are also counted here; they are
reported by kind where the component says so.

    flat_attach_census.py <cdx.json> [...]      one line per document

Run with `python3 -I -B`.
"""
import json
import sys


def props(c):
    return {p.get("name"): p.get("value") for p in c.get("properties", []) or []}


def census(path):
    doc = json.load(open(path))
    if doc.get("bomFormat") != "CycloneDX" or not doc.get("metadata", {}).get("component"):
        return None
    root = doc["metadata"]["component"].get("bom-ref")
    top = {c.get("bom-ref"): c for c in doc.get("components", []) or []}
    deps = {d.get("ref"): d.get("dependsOn", []) or [] for d in doc.get("dependencies", []) or []}
    root_targets = deps.get(root, [])
    other_in = set()
    for ref, targets in deps.items():
        if ref != root:
            other_in.update(targets)
    # A named root demotes every other main module: its role is removed and
    # `waybill:demoted-from-main-module` added, so count both.
    mm_total = sum(1 for c in top.values()
                   if props(c).get("waybill:component-role") == "main-module"
                   or props(c).get("waybill:demoted-from-main-module") == "true")
    mm_total += 1 if props(doc["metadata"]["component"]).get("waybill:component-role") == "main-module" else 0
    kinds = sorted({c.get("purl", "").split("/")[0].split(":")[-1] for c in top.values() if c.get("purl")})
    candidates, main_modules, nested_or_unknown = [], [], []
    for t in root_targets:
        c = top.get(t)
        if c is None:
            nested_or_unknown.append(t)
            continue
        if props(c).get("waybill:component-role") == "main-module":
            main_modules.append(t)
        elif t not in other_in:
            candidates.append(t)
    heur = props(doc["metadata"]).get("waybill:root-selection-heuristic")
    if not heur:
        heur = next((p.get("value") for p in doc["metadata"].get("properties", []) or []
                     if p.get("name") == "waybill:root-selection-heuristic"), None)
    try:
        heur = json.loads(heur).get("heuristic") if heur else "none"
    except ValueError:
        heur = heur
    return {
        "file": path, "heuristic": heur, "root_targets": len(root_targets),
        "main_modules": len(main_modules), "flat_candidates": len(candidates),
        "not_top_level": len(nested_or_unknown),
        "main_modules_total": mm_total, "purl_types": kinds, "components": len(top),
        "named_root": any(props(c).get("waybill:demoted-from-main-module") == "true" for c in top.values()),
    }


def main(paths):
    skipped = 0
    for p in paths:
        try:
            r = census(p)
        except (ValueError, AttributeError, TypeError, KeyError):
            skipped += 1
            continue
        if r:
            print(json.dumps(r, sort_keys=True))
    print(f"# {len(paths)} files read, {skipped} not a CycloneDX object", file=sys.stderr)


if __name__ == "__main__":
    main(sys.argv[1:])
