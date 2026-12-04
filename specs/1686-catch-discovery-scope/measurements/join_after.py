"""SC-001, SC-002, SC-005, FR-006: the SDK after the change (spec 1686, T015).

Usage: python3 -I -B join_after.py <catch.json> <measure-full dir>

- <catch.json>: the census (run 47237354993), naming the 54 executables
  the scripts name and listing every file under catch_tests/.
- <measure-full dir>: `base.cdx.json`, `branch.cdx.json`, `branch-run{0,1,2}.cdx.json`.

Prints C226 before and after; which components carry C62
`ctest-discovery-script`, joined with the census by path; the 24 helpers'
scope; every other component whose scope or identity differs; and whether
the three branch runs are identical once serial and timestamp are masked.
A comparison of outputs: it does not model a reader.
"""

import hashlib
import json
import os
import sys


def walk(cs):
    for c in cs or []:
        yield c
        yield from walk(c.get("components"))


def props(c):
    return {p["name"]: p["value"] for p in c.get("properties") or []}


def paths(c):
    try:
        v = json.loads(props(c).get("waybill:source-files") or "[]")
    except ValueError:
        v = []
    return v if isinstance(v, list) else [v]


def c226(doc):
    for p in doc.get("metadata", {}).get("properties", []):
        if p["name"] == "waybill:test-scope-coverage":
            return json.loads(p["value"])
    return None


def key(c):
    """Identity, plus scope, without the bom-ref."""
    return (c.get("purl") or c.get("name"), c.get("version"))


def main(census_path, d):
    census = json.load(open(census_path))
    ct = census["ctests"][0]
    named = {h["path"] for i in ct["includes"] for h in i.get("executables_named_target", [])}
    elf = {f["path"] for f in ct["files"] if f["elf"]}
    helpers = elf - named
    base = json.load(open(os.path.join(d, "base.cdx.json")))
    branch = json.load(open(os.path.join(d, "branch.cdx.json")))

    print("C226 base:  ", json.dumps(c226(base), sort_keys=True))
    print("C226 branch:", json.dumps(c226(branch), sort_keys=True))

    scoped = [c for c in walk(branch["components"]) if props(c).get("waybill:lifecycle-scope-derivation") == "ctest-discovery-script"]
    scoped_paths = {p for c in scoped for p in paths(c)}
    print(f"\ncomponents with C62 ctest-discovery-script: {len(scoped)}")
    print(f"  their paths ∩ the 54 named: {len(scoped_paths & named)}; named not covered: {sorted(named - scoped_paths)[:5]}")
    print(f"  paths outside the named 54: {sorted(scoped_paths - named)[:5]}")
    print(f"  all CycloneDX scope 'excluded': {all(c.get('scope') == 'excluded' for c in scoped)}")

    by_path = {}
    for c in walk(branch["components"]):
        for p in paths(c):
            by_path.setdefault(p, []).append(c)
    helper_scoped = [p for p in sorted(helpers) if any(c.get("scope") == "excluded" for c in by_path.get(p, []))]
    print(f"\nFR-006: helpers {len(helpers)}; scoped among them: {helper_scoped}")

    bmap = {key(c): c for c in walk(base["components"])}
    nmap = {key(c): c for c in walk(branch["components"])}
    print(f"\ncomponents base {len(bmap)} branch {len(nmap)}; only in base {len(set(bmap) - set(nmap))}; only in branch {len(set(nmap) - set(bmap))}")
    changed = []
    for k in set(bmap) & set(nmap):
        b, n = bmap[k], nmap[k]
        if (b.get("scope"), props(b).get("waybill:lifecycle-scope-derivation")) != (n.get("scope"), props(n).get("waybill:lifecycle-scope-derivation")):
            if not set(paths(n)) & named:
                changed.append(k)
    print(f"SC-002: scope changed on a component naming none of the 54: {len(changed)} {changed[:5]}")

    def mask(doc):
        doc = json.loads(json.dumps(doc))
        doc.pop("serialNumber", None)
        doc.get("metadata", {}).pop("timestamp", None)
        return json.dumps(doc, sort_keys=True)

    runs = [hashlib.sha256(mask(json.load(open(os.path.join(d, f"branch-run{i}.cdx.json")))).encode()).hexdigest()[:16] for i in range(3)]
    print(f"\nSC-005: branch runs {runs}, identical: {len(set(runs)) == 1}")


if __name__ == "__main__":
    main(*sys.argv[1:3])
