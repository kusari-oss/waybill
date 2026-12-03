"""SC-001 / SC-003: the SDK's copies after the change (spec 1685, T020).

Usage: python3 -I -B join_after.py <selection.json> <cdx.json>

For every SDK true copy in `selection.json` (`sdk:<path>`), it lists the
components whose `waybill:source-files` name the path and that name the
library (by the slug and the record names a copy may carry, `join_gap.NAMES`),
and reports:
- **identified:** at least one such component (SC-001);
- **duplicates:** more than one distinct purl naming the library on that one
  file (SC-003);
- **C253:** the declared name a renamed record kept, when present.

A comparison of two outputs: it does not model a reader.
"""

import json
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from join_gap import NAMES, norm, purl_name, walk  # noqa: E402


def main(sel_path, cdx_path):
    sel = json.load(open(sel_path))
    cdx = json.load(open(cdx_path))
    by_path = {}
    for c in walk(cdx.get("components")):
        props = {p["name"]: p["value"] for p in c.get("properties") or []}
        try:
            paths = json.loads(props.get("waybill:source-files") or "[]")
        except ValueError:
            paths = []
        for p in paths if isinstance(paths, list) else [paths]:
            by_path.setdefault(norm(p), []).append((c, props))
    identified = dups = total = 0
    for lib, e in sorted(sel.items()):
        for copy in e.get("true_copies", []):
            root, _, path = copy.partition(":")
            if root != "sdk":
                continue
            total += 1
            names = NAMES[lib] | {lib}
            hits = [(c, p) for c, p in by_path.get(norm(path), [])
                    if (c.get("name") or "").lower() in names or purl_name(c.get("purl")) in names]
            purls = sorted({(c.get("purl") or "").split("?")[0] for c, _ in hits})
            identified += bool(hits)
            dups += len(purls) > 1
            c253 = sorted({p["waybill:record-declared-name"] for _, p in hits if "waybill:record-declared-name" in p})
            fp = sorted({p["waybill:fingerprint-symbols-matched"] for _, p in hits if "waybill:fingerprint-symbols-matched" in p})
            print(f"{lib:9} {'OK ' if hits else 'MISSING'} {purls} fingerprint={fp} C253={c253}  {path}")
    print(f"\nSDK copies: {total}; identified: {identified}; with more than one identity: {dups}")


if __name__ == "__main__":
    main(*sys.argv[1:3])
