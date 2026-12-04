"""SC-001, SC-003 (SDK), SC-005: the SDK after the change (spec 1688, T015).

Usage: python3 -I -B join_after.py <measure-full dir>

<measure-full dir> holds `base.cdx.json` (main), `branch.cdx.json` and
`branch-run{0,1,2}.cdx.json`.

- Every component, keyed by purl: which fields differ between base and
  branch (properties by name, evidence, everything else as whole keys).
- Dependencies (per bom-ref) and compositions: any difference.
- Document-level properties: any difference.
- SC-001: `pkg:generic/sqlite`'s source files and matched count.
- SC-005: three branch runs identical once serial and timestamp are masked.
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


def by_purl(doc):
    out = {}
    for c in walk(doc.get("components")):
        key = c.get("purl") or c.get("bom-ref")
        out.setdefault(key, []).append(c)
    return out


def component_diff(a, b):
    diffs = []
    pa, pb = props(a), props(b)
    for k in sorted(set(pa) | set(pb)):
        if pa.get(k) != pb.get(k):
            diffs.append(f"property {k}: {pa.get(k)!r} -> {pb.get(k)!r}")
    for k in sorted(set(a) | set(b)):
        if k in ("properties", "components"):
            continue
        if a.get(k) != b.get(k):
            diffs.append(f"field {k} differs")
    return diffs


def main(d):
    base = json.load(open(os.path.join(d, "base.cdx.json")))
    branch = json.load(open(os.path.join(d, "branch.cdx.json")))
    pb, pn = by_purl(base), by_purl(branch)
    print(f"components: base {sum(map(len, pb.values()))}, branch {sum(map(len, pn.values()))}")
    print(f"purls only in base: {sorted(set(pb) - set(pn))}")
    print(f"purls only in branch: {sorted(set(pn) - set(pb))}")
    changed = 0
    for k in sorted(set(pb) & set(pn)):
        if len(pb[k]) != len(pn[k]):
            print(f"{k}: {len(pb[k])} -> {len(pn[k])} components")
            changed += 1
            continue
        for a, b in zip(pb[k], pn[k]):
            diffs = component_diff(a, b)
            if diffs:
                changed += 1
                print(f"{k}:")
                for x in diffs:
                    print(f"   {x}")
    print(f"components changed: {changed}")

    deps = lambda doc: {x["ref"]: sorted(x.get("dependsOn", [])) for x in doc.get("dependencies", [])}
    db, dn = deps(base), deps(branch)
    ddiff = sorted(r for r in set(db) | set(dn) if db.get(r) != dn.get(r))
    print(f"dependency entries differing: {len(ddiff)} {ddiff[:10]}")
    print(f"compositions identical: {base.get('compositions') == branch.get('compositions')}")
    mp = lambda doc: {p["name"]: p["value"] for p in doc.get("metadata", {}).get("properties", [])}
    mb, mn = mp(base), mp(branch)
    print(f"document properties differing: {sorted(k for k in set(mb) | set(mn) if mb.get(k) != mn.get(k))}")

    for c in pn.get("pkg:generic/sqlite", []):
        p = props(c)
        print(f"\nSC-001 pkg:generic/sqlite: source-files {p.get('waybill:source-files')}, matched {p.get('waybill:fingerprint-symbols-matched')}")

    def mask(doc):
        doc = json.loads(json.dumps(doc))
        doc.pop("serialNumber", None)
        doc.get("metadata", {}).pop("timestamp", None)
        return json.dumps(doc, sort_keys=True)

    runs = [hashlib.sha256(mask(json.load(open(os.path.join(d, f"branch-run{i}.cdx.json")))).encode()).hexdigest()[:16] for i in range(3)]
    print(f"SC-005: branch runs {runs}, identical: {len(set(runs)) == 1}")


if __name__ == "__main__":
    main(sys.argv[1])
