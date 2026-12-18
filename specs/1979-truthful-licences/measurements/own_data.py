#!/usr/bin/env python3
"""Spec 1979: per-tree counts of what a component's own data states, against
what the document carries (#2043, #2056, #2046).

    own_data.py <tree> <scan.cdx.json>

Run with `python3 -I -B`.
- composer: locked packages (composer.lock `packages` + `packages-dev`) with a
  `license`, and how many of their components carry one.
- go: the tree's own modules (go.mod outside vendor/ and testdata/), each
  directory's plain-named licence files (name without one extension is
  LICENSE, LICENCE or COPYING, any case), and how many golang main modules in
  the document carry a licence.
- vcpkg: dependencies whose components carry a version and a licence.
"""
import json
import os
import sys


def components(doc):
    def walk(cs):
        for c in cs or []:
            yield c
            yield from walk(c.get("components"))
    mc = doc.get("metadata", {}).get("component")
    return ([mc] if mc else []) + list(walk(doc.get("components")))


def prop(c, k):
    return next((p["value"] for p in c.get("properties", []) if p["name"] == k), None)


def plain(name):
    stem = name.rsplit(".", 1)[0] if "." in name else name
    return stem.upper() in ("LICENSE", "LICENCE", "COPYING")


def suffixed(name):
    u = name.upper()
    return (u.startswith("LICENSE") or u.startswith("LICENCE") or u.startswith("COPYING")) and not plain(name)


def main():
    tree, doc = sys.argv[1], json.load(open(sys.argv[2]))
    comps = components(doc)
    out = {}
    lock = os.path.join(tree, "composer.lock")
    if os.path.isfile(lock):
        data = json.load(open(lock))
        pkgs = (data.get("packages") or []) + (data.get("packages-dev") or [])
        with_lic = [p for p in pkgs if p.get("license")]
        names = {p["name"] for p in with_lic}
        cc = [c for c in comps if (c.get("purl") or "").startswith("pkg:composer/")]
        licensed = [c for c in cc if c.get("licenses") and f'{c.get("group","")}/{c.get("name")}'.lstrip("/") in names]
        out["composer"] = {"locked": len(pkgs), "locked_with_licence": len(with_lic),
                           "components": len(cc), "licensed_components_with_lock_licence": len(licensed)}
    mods = []
    for root, dirs, files in os.walk(tree):
        dirs[:] = [d for d in dirs if d not in (".git", "vendor", "testdata", "node_modules")]
        if "go.mod" in files:
            mods.append((os.path.relpath(root, tree), sum(plain(f) for f in files), sum(suffixed(f) for f in files)))
    if mods:
        gm = [c for c in comps if (c.get("purl") or "").startswith("pkg:golang/") and prop(c, "waybill:component-role") == "main-module"]
        out["go"] = {"modules": len(mods),
                     "plain_files": {str(k): sum(1 for m in mods if m[1] == k) for k in sorted({m[1] for m in mods})},
                     "with_suffixed": sum(1 for m in mods if m[2]),
                     "main_module_components": len(gm),
                     "main_modules_licensed": sum(1 for c in gm if c.get("licenses"))}
    vc = [c for c in comps if (c.get("purl") or "").startswith("pkg:vcpkg/")]
    if vc:
        out["vcpkg"] = {"components": len(vc), "versioned": sum(1 for c in vc if c.get("version")),
                        "licensed": sum(1 for c in vc if c.get("licenses")),
                        "names": sorted(f'{c.get("name")}@{c.get("version") or "-"}' for c in vc)}
    print(json.dumps(out, sort_keys=True))


if __name__ == "__main__":
    main()
