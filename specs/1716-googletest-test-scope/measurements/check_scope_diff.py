"""Spec 1716 T010/T014 (adapted from spec 1715's): every change between two
sets of baselines is this spec's, in all three formats: a library scoped
`test-framework-library`, or a component whose `inherited` scope is new.

For each tree present in both directories (`<tree>.cdx.json`,
`<tree>.spdx.json`, `<tree>.spdx3.json`), the components a new rule scoped
are those whose C62 in the new CycloneDX document is `named-by-test`,
`installed-example-directory` or `named-by-example`. Everything that does
not touch one of them, apart from C226 itself, must be identical:

- CycloneDX: every component and dependency, with a scoped component's
  `scope`, C42 and C62 removed; metadata with C226 removed.
- SPDX 2.3: every package with a scoped package's annotations removed;
  every relationship not naming a scoped package; document annotations with
  C226 removed.
- SPDX 3: every element not naming a scoped element, with a scoped
  element's purposes removed; every relationship as (type, from, kind,
  scope, completeness, target) for targets that are not scoped, without
  its derived id; the C226 annotation removed.

Usage: python3 -I -B check_scope_diff.py <base dir> <new dir>
"""
import json
import os
import sys

NEW = {"test-framework-library", "inherited"}
C226 = "waybill:test-scope-coverage"
CHANGED_PROPS = {"waybill:lifecycle-scope", "waybill:lifecycle-scope-derivation"}


def load(path):
    with open(path) as f:
        return json.load(f)


def props(c):
    return {p["name"]: p["value"] for p in c.get("properties", [])}


def walk(cs, out):
    for c in cs or []:
        out.append(c)
        walk(c.get("components"), out)
    return out


def scoped_keys(cdx):
    """PURLs of the scoped components, and names of those with no PURL
    (file-tier components)."""
    out = set()
    for c in walk(cdx.get("components"), []):
        if props(c).get("waybill:lifecycle-scope-derivation") in NEW:
            out.add(c.get("purl") or ("name", c["name"]))
    return out


def cdx_view(doc, scoped):
    def strip(c):
        c = dict(c)
        if (c.get("purl") or ("name", c.get("name"))) in scoped:
            c.pop("scope", None)
            c["properties"] = [p for p in c.get("properties", []) if p["name"] not in CHANGED_PROPS]
        if "components" in c:
            c["components"] = [strip(x) for x in c["components"]]
        return c

    meta = dict(doc.get("metadata", {}))
    meta["properties"] = [p for p in meta.get("properties", []) if p["name"] != C226]
    return {"metadata": meta, "components": [strip(c) for c in doc.get("components", [])], "dependencies": doc.get("dependencies")}


def envelope_field(text):
    try:
        return json.loads(text).get("field")
    except (ValueError, AttributeError, TypeError):
        return None


def spdx23_view(doc, scoped):
    ids = {
        p["SPDXID"]
        for p in doc.get("packages", [])
        if any(r.get("referenceLocator") in scoped for r in p.get("externalRefs", []))
        or (not p.get("externalRefs") and ("name", p.get("name")) in scoped)
    }
    pkgs = []
    for p in doc.get("packages", []):
        p = dict(p)
        if p["SPDXID"] in ids:
            p.pop("annotations", None)
        pkgs.append(p)
    rels = [r for r in doc.get("relationships", []) if r.get("spdxElementId") not in ids and r.get("relatedSpdxElement") not in ids]
    anns = [a for a in doc.get("annotations", []) if envelope_field(a.get("comment", "")) != C226]
    return {"packages": pkgs, "relationships": rels, "annotations": anns}


def spdx3_view(doc, scoped):
    graph = doc.get("@graph", [])
    ids = {
        e["spdxId"]
        for e in graph
        if "spdxId" in e
        and (e.get("software_packageUrl") in scoped or (not e.get("software_packageUrl") and ("name", e.get("name")) in scoped))
    }

    def touches(e):
        refs = [e.get("from"), e.get("subject")] + list(e.get("to", []) or [])
        return any(r in ids for r in refs if isinstance(r, str))

    # A relationship groups its targets and its id is derived from them, so
    # it is compared as (from, type, scope, completeness, one target)
    # triples, without the id.
    elements, triples = [], set()
    for e in graph:
        if e.get("type") == "Annotation" and envelope_field(e.get("statement", "")) == C226:
            continue
        if str(e.get("type", "")).endswith("Relationship"):
            if e.get("from") in ids:
                continue
            for t in e.get("to", []) or []:
                if t not in ids:
                    triples.add((e.get("type"), e.get("from"), e.get("relationshipType"), e.get("scope"), e.get("completeness"), t))
            continue
        if touches(e):
            continue
        if e.get("spdxId") in ids:
            e = {k: v for k, v in e.items() if k not in ("software_primaryPurpose", "software_additionalPurpose")}
        elements.append(e)
    return {"elements": elements, "relationships": sorted(triples, key=repr)}


def main(base_dir, new_dir):
    trees = sorted({f.rsplit(".", 2)[0] for f in os.listdir(new_dir) if f.endswith(".cdx.json")})
    bad = 0
    for t in trees:
        paths = {fmt: (os.path.join(base_dir, f"{t}.{fmt}.json"), os.path.join(new_dir, f"{t}.{fmt}.json")) for fmt in ("cdx", "spdx", "spdx3")}
        if not all(os.path.exists(b) for b, _ in paths.values()):
            print(f"{t}: no base")
            continue
        scoped = scoped_keys(load(paths["cdx"][1]))
        results = []
        for fmt, view in (("cdx", cdx_view), ("spdx", spdx23_view), ("spdx3", spdx3_view)):
            a, b = view(load(paths[fmt][0]), scoped), view(load(paths[fmt][1]), scoped)
            results.append(f"{fmt}={'ok' if a == b else 'DIFFERS'}")
            bad += a != b
        print(f"{t}: {len(scoped)} scoped; " + " ".join(results))
    print("all changes are this spec's" if bad == 0 else f"{bad} unexplained differences")
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1], sys.argv[2]))
