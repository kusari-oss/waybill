#!/usr/bin/env python3
"""Spec 1989 (T002; from spec 1986): compare two census.sh runs, tree by tree.

    census-diff.py BASE_DIR HEAD_DIR

For each tree, the components whose dependency claim changed (CycloneDX
compositions), C104/C105/C341 changes, and any difference in components,
edges or C345 outside those (which must be explained). Run with `python3 -I -B`.
"""
import json
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import check  # noqa: E402


def load(d, name):
    p = os.path.join(d, name)
    return json.load(open(p)) if os.path.exists(p) else None


def main(base_dir, head_dir):
    names = sorted(n for n in set(os.listdir(base_dir)) | set(os.listdir(head_dir)) if n.endswith(".cdx.json"))
    changed = 0
    for n in names:
        a, b = load(base_dir, n), load(head_dir, n)
        if a is None or b is None:
            print(f"MISSING {n} base={a is not None} head={b is not None}")
            changed += 1
            continue
        for doc in (a, b):
            for k in ("serialNumber",):
                doc.pop(k, None)
            if isinstance(doc.get("metadata"), dict):
                doc["metadata"].pop("timestamp", None)
        problems, notes = check.compare_masked(a, b, ())
        if problems or notes:
            changed += 1
            print(f"{'FAIL' if problems else 'ok  '} {n}{': ' + '; '.join(problems) if problems else ''}")
            for note in notes:
                print(f"       {note}")
    print(f"# {len(names)} trees, {changed} changed", file=sys.stderr)


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2])
