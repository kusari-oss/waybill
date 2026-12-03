"""FR-001d: predict golden changes before any code change (spec 1685, T007).

Usage: python3 -I -B predict_goldens.py <selection.json> <goldens-dir> <corpus.json>

A selected fingerprint changes a golden only if a file it matches (defines at
least `required` of its symbols) is a scanned binary in that golden, meaning
a component's `waybill:source-files` names the file's path (research R1).
OS-owned files are never scanned as binaries, so they fall out by this rule.

Prints, per golden, every predicted new identification, and the count of
matched corpus files no golden names (expected: OS-owned files).
"""

import json
import os
import sys


def walk(cs):
    for c in cs or []:
        yield c
        yield from walk(c.get("components"))


def main(selection_path, goldens_dir, corpus_path):
    sel = {k: v for k, v in json.load(open(selection_path)).items() if "required" in v}
    corpus = json.load(open(corpus_path))
    matches = []  # (root, path, library)
    for r in corpus["records"]:
        for lib, e in sel.items():
            have = set(r["libs"].get(lib, {}).get("defined_names", []))
            if len(have & set(e["symbols"])) >= e["required"]:
                matches.append((r["root"], r["path"], lib))
    print(f"corpus files matching a selected fingerprint: {len(matches)}")
    named_anywhere = set()
    for target in sorted(os.listdir(goldens_dir)):
        cdx = os.path.join(goldens_dir, target, "cdx.json")
        if not os.path.exists(cdx):
            continue
        paths = set()
        for c in walk(json.load(open(cdx)).get("components")):
            for p in c.get("properties") or []:
                if p.get("name") == "waybill:source-files":
                    try:
                        v = json.loads(p["value"])
                    except ValueError:
                        v = []
                    paths.update(x[2:] if x.startswith("./") else x for x in (v if isinstance(v, list) else [v]))
        hits = [(root, path, lib) for root, path, lib in matches if path in paths]
        named_anywhere.update(hits)
        print(f"{target}: {len(hits)} predicted new identification(s)" +
              "".join(f"\n  - {lib}: {path}" for _, path, lib in hits))
    unnamed = [m for m in matches if m not in named_anywhere]
    print(f"matched corpus files named by no golden (not scanned as binaries): {len(unnamed)}")
    for root, path, lib in unnamed:
        print(f"  - {root}: {lib}: {path}")


if __name__ == "__main__":
    main(*sys.argv[1:4])
