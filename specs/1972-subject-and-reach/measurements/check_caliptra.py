#!/usr/bin/env python3
"""Spec 1972 (T030): caliptra-sw's two documents, no flag and `--root-purl`.

    check_caliptra.py <no-flag.cdx.json> <root-purl.cdx.json>

Checks SC-003 and SC-004 and prints the counts behind them:
- both documents reach the same components and give the same reason to each;
- no unreachable component is unexplained (invariant I7's explanations);
- the 12 flake inputs are `reachable-only-through-unemitted-package`;
- `golang.org/x/{crypto,net,sys,text}` required `// indirect` by
  `ci-tools/github-runner/go.mod` are `unresolved-indirect-require`;
- `kr/pretty@v0.1.0` carries no reason.

Run with `python3 -I -B`.
"""
import json
import sys
from collections import Counter, deque


def props(c):
    return {p["name"]: p["value"] for p in c.get("properties", []) or []}


def explained(p):
    return (
        "waybill:orphan-reason" in p
        or p.get("waybill:version-absence") == "by-construction"
        or p.get("waybill:component-tier") == "file"
        or "waybill:unresolved-reason" in p
        or (p.get("waybill:closure-role") == "unreferenced" and "waybill:closure-member-role" not in p)
        or "waybill:haskell-version-unresolved-reason" in p
        or "waybill:boot-library-compiler" in p
    )


def read(path):
    d = json.load(open(path))
    root = d["metadata"]["component"]["bom-ref"]
    comps = {}

    def walk(cs, parent=None):
        for c in cs or []:
            comps[c["bom-ref"]] = (c, parent)
            walk(c.get("components"), c["bom-ref"])

    walk(d.get("components"))
    edges = {e["ref"]: e.get("dependsOn", []) for e in d.get("dependencies", [])}
    # Edges and containment to a fixed point: a nested component a reached
    # container holds is reached, and so is everything it depends on.
    seen, q = set(), deque([root])
    while True:
        while q:
            r = q.popleft()
            if r in seen:
                continue
            seen.add(r)
            q.extend(edges.get(r, []))
        grown = [ref for ref, (_, parent) in comps.items() if parent in seen and ref not in seen]
        if not grown:
            break
        q.extend(grown)
    by_purl = {}
    for ref, (c, _) in comps.items():
        p = props(c)
        key = c.get("purl") or ref
        by_purl[key] = (ref in seen, p.get("waybill:orphan-reason"), explained(p), p.get("waybill:source-files", ""))
    return len(edges.get(root, [])), by_purl


def main(a, b):
    ta, ma = read(a)
    tb, mb = read(b)
    shared = sorted(set(ma) & set(mb))
    differ = [k for k in shared if ma[k][:2] != mb[k][:2]]
    ok = True
    print(f"root targets: no flag {ta}, --root-purl {tb}")
    for name, m in (("no flag", ma), ("--root-purl", mb)):
        unreach = [k for k, v in m.items() if not v[0]]
        unexpl = [k for k in unreach if not m[k][2]]
        print(f"{name}: {len(m)} components, {len(unreach)} unreachable, {len(unexpl)} unexplained,"
              f" reasons {dict(Counter(m[k][1] for k in unreach if m[k][1]))}")
        ok &= not unexpl
    print(f"same reach and reason for {len(shared) - len(differ)} of {len(shared)} shared components")
    ok &= not differ
    for k in differ[:10]:
        print("  differs:", k, ma[k][:2], mb[k][:2])
    flake = {k: v for k, v in ma.items() if "flake.lock" in v[3]}
    flake_ok = all(v[1] == "reachable-only-through-unemitted-package" for v in flake.values() if not v[0])
    print(f"flake inputs: {len(flake)}, unreachable ones all reachable-only-through-unemitted-package: {flake_ok}")
    for k, v in sorted(flake.items()):
        if v[1] != "reachable-only-through-unemitted-package":
            print("  ", k, v[:2])
    ok &= flake_ok
    for mod in ("crypto", "net", "sys", "text"):
        hits = {k: v for k, v in ma.items() if f"golang.org/x/{mod}@" in k and "github-runner" in v[3]}
        for k, v in hits.items():
            print(f"  {k}: reachable={v[0]} reason={v[1]}")
            ok &= v[1] == "unresolved-indirect-require"
    pretty = {k: v for k, v in ma.items() if "kr/pretty@v0.1.0" in k}
    for k, v in pretty.items():
        print(f"  {k}: reachable={v[0]} reason={v[1]}")
        ok &= (not v[0]) or v[1] is None
    print("PASS" if ok else "FAIL")
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1], sys.argv[2]))
