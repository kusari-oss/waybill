#!/usr/bin/env python3
"""Spec 1977 (T003, T037): a regenerated document may differ from its base
version only where predict.md says this feature changes committed documents:

- the subject's identity: its identifier wherever it is referenced (CycloneDX
  `bom-ref`, SPDX 2.3 `SPDXID`, SPDX 3 `spdxId`, and every SPDX 3 element ID
  derived from it), its `name`, version, purl and download location, and the
  SPDX 2.3 synthesized root's `supplier` (a repository subject has none: the
  placeholder named waybill as its supplier, which a repository is not);
- the order of SPDX 3's `@graph`, which is sorted by those IDs;
- the document rows C339 `waybill:source-checkout` and C69
  `waybill:root-selection-heuristic`.

Everything else must be identical. Run from the repository root:

    python3 -I -B check.py <base-commit> <file> [...]
    python3 -I -B check.py --controls <base-commit> <file>

`--controls` damages copies of the base document (a non-subject component's
name, a removed component, a changed licence) and exits 0 only if each is
reported, and if an undamaged copy is not.
"""
import copy
import json
import subprocess
import sys

ROWS = {"waybill:source-checkout", "waybill:root-selection-heuristic"}
TOKEN = "<SUBJECT>"


def replace_strings(node, old, new):
    if isinstance(node, dict):
        return {k: replace_strings(v, old, new) for k, v in node.items()}
    if isinstance(node, list):
        return [replace_strings(v, old, new) for v in node]
    if isinstance(node, str) and old and old in node:
        return node.replace(old, new)
    return node


def mask_cdx(doc):
    meta = doc.get("metadata", {})
    subject = meta.get("component") or {}
    for key in ("bom-ref", "purl"):
        if subject.get(key):
            doc = replace_strings(doc, subject[key], TOKEN)
    meta = doc.get("metadata", {})
    subject = meta.get("component") or {}
    for key in ("name", "version", "purl", "bom-ref"):
        subject.pop(key, None)
    meta["properties"] = [p for p in meta.get("properties") or [] if p.get("name") not in ROWS]
    return doc


def spdx2_purl(pkg):
    for r in pkg.get("externalRefs") or []:
        if r.get("referenceType") == "purl":
            return r.get("referenceLocator")
    return None


def mask_spdx2(doc):
    root = (doc.get("documentDescribes") or [None])[0]
    pkg = next((p for p in doc.get("packages", []) if p.get("SPDXID") == root), None)
    if pkg is not None:
        purl = spdx2_purl(pkg)
        if purl:
            doc = replace_strings(doc, purl, TOKEN)
        doc = replace_strings(doc, root, TOKEN)
        pkg = next(p for p in doc["packages"] if p.get("SPDXID") == TOKEN)
        for key in ("name", "versionInfo", "downloadLocation", "supplier"):
            pkg.pop(key, None)
    doc["annotations"] = [a for a in doc.get("annotations") or []
                          if not any(k in (a.get("comment") or "") for k in ROWS)]
    return doc


def mask_spdx3(doc):
    graph = doc.get("@graph", [])
    spdx_doc = next((e for e in graph if e.get("type") == "SpdxDocument"), {})
    root = (spdx_doc.get("rootElement") or [None])[0]
    elem = next((e for e in graph if e.get("spdxId") == root), None)
    if elem is not None:
        if elem.get("software_packageUrl"):
            doc = replace_strings(doc, elem["software_packageUrl"], TOKEN)
        doc = replace_strings(doc, root, TOKEN)
        graph = doc["@graph"]
        elem = next(e for e in graph if e.get("spdxId") == TOKEN)
        for key in ("name", "software_packageVersion", "software_downloadLocation"):
            elem.pop(key, None)
    kept = []
    for e in doc["@graph"]:
        if e.get("type") == "Annotation" and any(k in (e.get("statement") or "") for k in ROWS):
            continue
        # An element whose ID is derived from the subject's (a relationship
        # from or to it, an annotation on it) has an ID that moves with it.
        refs = [e.get("from"), e.get("subject")] + list(e.get("to") or [])
        if TOKEN in refs:
            e = dict(e)
            e.pop("spdxId", None)
        kept.append(e)
    # The graph is sorted by ID; compare it as a multiset.
    doc["@graph"] = sorted(kept, key=lambda e: json.dumps(e, sort_keys=True))
    return doc


def mask(doc):
    doc = copy.deepcopy(doc)
    if "bomFormat" in doc:
        return mask_cdx(doc)
    if "spdxVersion" in doc:
        return mask_spdx2(doc)
    return mask_spdx3(doc)


def differs(base, new):
    return mask(base) != mask(new)


def base_of(commit, path):
    shown = subprocess.run(["git", "show", f"{commit}:{path}"], capture_output=True)
    return json.loads(shown.stdout) if shown.returncode == 0 else None


def walk(cs):
    for c in cs or []:
        yield c
        yield from walk(c.get("components"))


def controls(commit, path):
    base = base_of(commit, path)
    damaged = []
    if "bomFormat" in base:
        d1 = copy.deepcopy(base)
        other = next(iter(walk(d1.get("components"))), None)
        if other is not None:
            other["name"] = other.get("name", "") + "-damaged"
            damaged.append(("component name", d1))
        d2 = copy.deepcopy(base)
        if d2.get("components"):
            d2["components"].pop()
            damaged.append(("removed component", d2))
        d3 = copy.deepcopy(base)
        target = next((c for c in walk(d3.get("components")) if c.get("licenses")), None) or next(iter(walk(d3.get("components"))), None)
        if target is not None:
            target["licenses"] = [{"license": {"id": "0BSD"}}]
            damaged.append(("component licence", d3))
    elif "spdxVersion" in base:
        d1 = copy.deepcopy(base)
        root = (d1.get("documentDescribes") or [None])[0]
        other = next((p for p in d1["packages"] if p.get("SPDXID") != root), None)
        if other is not None:
            other["name"] += "-damaged"
            damaged.append(("package name", d1))
            d3 = copy.deepcopy(base)
            o3 = next(p for p in d3["packages"] if p.get("SPDXID") == other["SPDXID"])
            o3["licenseDeclared"] = "0BSD"
            damaged.append(("package licence", d3))
        d2 = copy.deepcopy(base)
        if d2.get("relationships"):
            d2["relationships"].pop()
            damaged.append(("removed relationship", d2))
    else:
        d1 = copy.deepcopy(base)
        pkg = next((e for e in d1["@graph"] if e.get("type") == "software_Package"
                    and e.get("spdxId") not in (next((x for x in d1["@graph"] if x.get("type") == "SpdxDocument"), {}).get("rootElement") or [])), None)
        if pkg is not None:
            pkg["name"] = pkg.get("name", "") + "-damaged"
            damaged.append(("package name", d1))
        d2 = copy.deepcopy(base)
        d2["@graph"].pop()
        damaged.append(("removed element", d2))
    failures = 0
    for name, doc in damaged:
        reported = differs(base, doc)
        print(f"control {name}: {'reported' if reported else 'NOT REPORTED'}")
        failures += not reported
    clean = not differs(base, copy.deepcopy(base))
    print(f"control unchanged copy: {'clean' if clean else 'REPORTED'}")
    return 1 if failures or not damaged or not clean else 0


def main(args):
    if args and args[0] == "--controls":
        return controls(args[1], args[2])
    commit, paths = args[0], args[1:]
    bad = 0
    for path in paths:
        base = base_of(commit, path)
        if base is None:
            print(f"NEW  {path}")
            continue
        if differs(base, json.load(open(path))):
            bad += 1
            print(f"FAIL {path}")
    print(f"# {len(paths)} files checked, {bad} with differences outside the subject and C339/C69", file=sys.stderr)
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
