"""Spec 1677 (copied from spec 1673's probe): report what a scan emitted, for the US1 record.

Usage:
  python3 -I -B analyze.py <scan dir> [<baseline scan dir>]

A scan dir holds o.cdx.json, o.spdx.json and o.spdx3.json from one
`waybill sbom scan`. The baseline is the same scan with every
compile_commands*.json and .cmake/api/v1/reply/ removed from the build tree.
Edge provenance (`cmake-compile-include`) is internal and is not emitted, so
compile edges are identified as the CycloneDX edges present in the scan and
absent from the baseline.

Prints, per format: every dependency edge, every edge whose target is not an
element of the document, the C246 object, and the components per name. It only
reports waybill's output; a verdict cites these rows.
"""
import json
import os
import sys

C246 = "waybill:cmake-build-tree-coverage"


def load(d):
    r = lambda n: json.load(open(os.path.join(d, n)))
    return r("o.cdx.json"), r("o.spdx.json"), r("o.spdx3.json")


def cdx_purl_by_ref(cdx):
    refs = {}
    for c in cdx.get("components", []):
        refs[c.get("bom-ref")] = c.get("purl") or c.get("name")
    mc = cdx.get("metadata", {}).get("component", {})
    if mc.get("bom-ref"):
        refs[mc["bom-ref"]] = mc.get("purl") or mc.get("name")
    return refs


def cdx_edges(cdx):
    edges = set()
    for d in cdx.get("dependencies", []):
        for t in d.get("dependsOn", []) or []:
            edges.add((d["ref"], t))
    return edges


def spdx23(doc):
    ids = {p["SPDXID"] for p in doc.get("packages", [])} | {doc.get("SPDXID")}
    ids |= {f["SPDXID"] for f in doc.get("files", [])}
    purl = {}
    for p in doc.get("packages", []):
        for r in p.get("externalRefs", []):
            if r.get("referenceType") == "purl":
                purl[p["SPDXID"]] = r["referenceLocator"]
    rels = [(r["spdxElementId"], r["relationshipType"], r["relatedSpdxElement"]) for r in doc.get("relationships", [])]
    dangling = [r for r in rels if r[2] not in ids and not r[2].startswith(("NOASSERTION", "NONE", "DocumentRef-"))]
    return rels, dangling, purl


def spdx3(doc):
    graph = doc.get("@graph", [])
    ids = {e.get("spdxId") for e in graph if e.get("spdxId")}
    purl = {e["spdxId"]: e.get("software_packageUrl") for e in graph if e.get("type") == "software_Package"}
    rels = []
    for e in graph:
        if e.get("type") in ("Relationship", "LifecycleScopedRelationship"):
            for t in e.get("to", []):
                rels.append((e.get("from"), e.get("relationshipType"), t))
    dangling = [r for r in rels if r[2] not in ids]
    return rels, dangling, purl


def c246(cdx):
    for p in cdx.get("metadata", {}).get("properties", []):
        if p["name"] == C246:
            return json.loads(p["value"])
    return None


def main(scan, baseline=None):
    cdx, s23, s3 = load(scan)
    refs = cdx_purl_by_ref(cdx)
    edges = cdx_edges(cdx)
    print("== CycloneDX dependency edges (%d)" % len(edges))
    for f, t in sorted(edges):
        print("  %s -> %s%s" % (refs.get(f, f), refs.get(t, t), "" if t in refs else "   [TARGET NOT A COMPONENT]"))
    if baseline:
        base = cdx_edges(load(baseline)[0])
        print("== compile edges: in the scan, not in the baseline (%d)" % len(edges - base))
        for f, t in sorted(edges - base):
            print("  %s -> %s%s" % (refs.get(f, f), refs.get(t, t), "" if t in refs else "   [TARGET NOT A COMPONENT]"))
    print("== CycloneDX targets not a component: %d" % sum(1 for _f, t in edges if t not in refs))
    for name, (rels, dangling, purl) in (("SPDX 2.3", spdx23(s23)), ("SPDX 3", spdx3(s3))):
        deps = [r for r in rels if "DEPEND" in r[1].upper() or r[1] in ("dependsOn",)]
        print("== %s dependency relationships: %d; dangling: %d" % (name, len(deps), len(dangling)))
        for r in dangling:
            print("  dangling: %s %s %s" % (purl.get(r[0], r[0]), r[1], r[2]))
    print("== C246")
    print("  " + json.dumps(c246(cdx), sort_keys=True))
    by_name = {}
    for c in cdx.get("components", []):
        by_name.setdefault(c.get("name", "").lower(), []).append(c.get("purl"))
    print("== components by name (names with more than one component, and the US names)")
    for n, ps in sorted(by_name.items()):
        if len(ps) > 1 or n in ("foo", "sub", "zlib", "zlibdep", "foo_ep"):
            print("  %s: %s" % (n, sorted(p or "-" for p in ps)))
    # Spec 1677 T009: C245 on each tie candidate (its `basis` shows compile-include).
    print("== C245 on zlib / zlibdep candidates")
    for c in cdx.get("components", []):
        if c.get("name", "").lower() in ("zlib", "zlibdep"):
            for p in c.get("properties", []):
                if "cmake-build-settlement" in p.get("name", ""):
                    print("  %s: %s" % (c.get("purl"), p.get("value")))


if __name__ == "__main__":
    main(*sys.argv[1:3])
