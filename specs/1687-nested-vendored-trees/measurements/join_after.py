"""SC-001, SC-002, SC-004: the SDK after the change (spec 1687, T014).

Usage: python3 -I -B join_after.py <nested.json> <measure-full dir>

<measure-full dir> holds `base.cdx.json`, `branch.cdx.json` and
`branch-run{0,1,2}.cdx.json`.

- Per file with a nested chain: T002's predicted bundled set (computed the same
  way as `join_before.py`) against the bundled components the branch emits,
  and the C254 value on `boringssl`.
- Document-wide: every component added or removed, keyed by purl and source
  files, so that anything outside the prediction shows.
- C228 before and after; three branch runs identical once serial and
  timestamp are masked.
"""

import hashlib
import json
import os
import sys

BUNDLED_EXCLUSIONS = {"sysdeps"}
BUNDLED_ALIASES = {"boringssl-with-bazel": "boringssl"}


def walk(cs):
    for c in cs or []:
        yield c
        yield from walk(c.get("components"))


def props(c):
    return {p["name"]: p["value"] for p in c.get("properties") or []}


def files(c):
    try:
        v = json.loads(props(c).get("waybill:source-files") or "[]")
    except ValueError:
        v = []
    return tuple(sorted(v if isinstance(v, list) else [v]))


def bundled_by_file(doc):
    out = {}
    for c in walk(doc.get("components")):
        p = props(c)
        if p.get("waybill:evidence-kind") == "embedded-source-path":
            for f in files(c):
                out.setdefault(f, {})[c.get("name")] = p.get("waybill:bundled-tree-directory")
    return out


def c228(doc):
    for p in doc.get("metadata", {}).get("properties", []):
        if p["name"] == "waybill:bundled-source-trees":
            return json.loads(p["value"])
    return None


def main(nested_path, d):
    nested = json.load(open(nested_path))
    base = json.load(open(os.path.join(d, "base.cdx.json")))
    branch = json.load(open(os.path.join(d, "branch.cdx.json")))
    before, after = bundled_by_file(base), bundled_by_file(branch)
    predicted_added = set()
    ok = True
    for r in nested["records"]:
        if r["member"] is not None or not r["chains"]:
            continue
        trees = {t.lower() for ch in r["chains"] for t in ch["chain"]}
        kept = {BUNDLED_ALIASES.get(t, t) for t in trees if t not in BUNDLED_EXCLUSIONS}
        now = set(before.get(r["path"], {}))
        predicted = now | kept
        actual = set(after.get(r["path"], {}))
        predicted_added |= {(n, r["path"]) for n in predicted - now}
        match = predicted == actual
        ok &= match
        print(f"{r['path']}: predicted {sorted(predicted)} actual {sorted(actual)} -> {'MATCH' if match else 'MISMATCH'}")
        if "boringssl" in actual:
            print(f"   boringssl C254 = {after[r['path']]['boringssl']!r}")

    def keyed(doc):
        return {(c.get("purl"), files(c)) for c in walk(doc.get("components"))}

    kb, kn = keyed(base), keyed(branch)
    added, removed = kn - kb, kb - kn
    print(f"\ncomponents base {len(kb)} branch {len(kn)}; added {len(added)}, removed {len(removed)}")
    unpredicted = [a for a in added if not any(a[0] and a[0].split("?")[0] == f"pkg:generic/{n}" and p in a[1] for n, p in predicted_added)]
    print(f"added but not predicted: {unpredicted}")
    print(f"removed: {sorted(map(str, removed))[:5]}")
    print(f"C228 base:   {c228(base)}\nC228 branch: {c228(branch)}")

    def mask(doc):
        doc = json.loads(json.dumps(doc))
        doc.pop("serialNumber", None)
        doc.get("metadata", {}).pop("timestamp", None)
        return json.dumps(doc, sort_keys=True)

    runs = [hashlib.sha256(mask(json.load(open(os.path.join(d, f"branch-run{i}.cdx.json")))).encode()).hexdigest()[:16] for i in range(3)]
    print(f"\nSC-004: branch runs {runs}, identical: {len(set(runs)) == 1}")
    print(f"per-file predictions all match: {ok}")


if __name__ == "__main__":
    main(*sys.argv[1:3])
