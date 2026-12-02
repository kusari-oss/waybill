#!/usr/bin/env python3
"""Spec 1679 (1a): per closure golden, the bootstrap compilers C219 names,
their boot sets in milestone 966's table, and how many are components today.

    python3 -I -B boot_sets.py <public_corpus dir> <ghc_boot_libraries.tsv>

Reads only committed files. A boot library "is a component" when a hackage
component carries C218 equal to the compiler's label; its scope and C203 are
reported. Platform rows: `all` and the closure's system family (C219
`system`, e.g. x86_64-linux -> linux).
"""

import hashlib
import json
import os
import sys

C218 = "waybill:boot-library-compiler"
C219 = "waybill:ghc-boot-libraries"
C203 = "waybill:scope-classification-source"


def walk(cs):
    for c in cs:
        yield c
        yield from walk(c.get("components", []))


def props(x):
    return {p["name"]: p["value"] for p in x.get("properties", [])}


def table(path):
    rows = {}
    for line in open(path, encoding="utf-8"):
        if line.startswith("#") or line.startswith("ghc\t"):
            continue
        ghc, lib, ver, _src, plat = line.rstrip("\n").split("\t")
        rows.setdefault(ghc, []).append((lib, ver, plat))
    return rows


def family(system):
    return {"linux": "linux", "darwin": "darwin"}.get(system.split("-", 1)[-1], system)


def sha(path):
    return hashlib.sha256(open(path, "rb").read()).hexdigest()


def main():
    corpus, tsv = sys.argv[1], sys.argv[2]
    rows = table(tsv)
    print(f"table {os.path.basename(tsv)} sha256 {sha(tsv)}")
    for target in sorted(os.listdir(corpus)):
        f = os.path.join(corpus, target, "cdx.json")
        if not os.path.isfile(f):
            continue
        doc = json.load(open(f, encoding="utf-8"))
        c219 = props(doc.get("metadata", {})).get(C219)
        if not c219:
            continue
        v = json.loads(c219)
        boot = [k for k in v.get("compilers", {}) if k.startswith("ghc-binary-")]
        if not boot or "source" in v:
            continue
        fam = family(v.get("system") or "")
        print(f"\n## {target} (cdx.json sha256 {sha(f)}) system {v.get('system')}")
        comps = [c for c in walk(doc.get("components", [])) if c.get("purl", "").startswith("pkg:hackage/")]
        for label in sorted(boot):
            release = label[len("ghc-binary-"):]
            state = v["compilers"][label]
            libs = [(l, ver) for l, ver, p in rows.get(release, []) if p in ("all", fam)]
            present = {c["name"]: c for c in comps if props(c).get(C218) == label}
            missing = [(l, ver) for l, ver in libs if l not in present]
            print(f"- {label}: C219 {state}; table rows {len(libs)}; components {len(present)}; would add {len(missing)}")
            for n, c in sorted(present.items()):
                print(f"    present {n}@{c.get('version')} scope={c.get('scope')} C203={props(c).get(C203)}")
            print(f"    would add: {', '.join(f'{l}@{ver}' for l, ver in missing)}")


if __name__ == "__main__":
    main()
