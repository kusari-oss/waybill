#!/usr/bin/env python3
"""Spec 1975 (copied from spec 1974, from spec 1973): spec 1972's `check_diff.py`, with predicted non-root edges.

    check.py <base-commit> <predictions.json> <cdx.json> [...]

Each document's `added_edges` ([from, to]) are applied to its base version,
and every `dependsOn` list is compared as a set, before spec 1972's check
runs. Run with `python3 -I -B`.
"""
import json
import os
import subprocess
import sys

sys.path.insert(0, os.path.join(os.path.dirname(__file__), "../../1972-subject-and-reach/measurements"))
import check_diff as cd  # noqa: E402


def normalize(doc):
    for e in doc.get("dependencies") or []:
        if "dependsOn" in e:
            e["dependsOn"] = sorted(set(e["dependsOn"]))
    return doc


def main(base_commit, preds_path, paths):
    preds = {p["file"]: p for p in json.load(open(preds_path))}
    bad = 0
    for path in paths:
        new = json.load(open(path))
        shown = subprocess.run(["git", "show", f"{base_commit}:{path}"], capture_output=True)
        if shown.returncode != 0:
            print(f"NEW {path}")
            continue
        base = json.loads(shown.stdout)
        pred = preds.get(path)
        for frm, to in (pred or {}).get("added_edges", []):
            entry = next((e for e in base["dependencies"] if e["ref"] == frm), None)
            if entry is None:
                base["dependencies"].append({"ref": frm, "dependsOn": [to]})
            else:
                entry.setdefault("dependsOn", []).append(to)
        problems = cd.check(normalize(base), normalize(new), pred)
        if problems:
            bad += 1
            print(f"FAIL {path}")
            for p in problems:
                print(f"   {p}")
    print(f"# {len(paths)} files checked, {bad} with unpredicted differences", file=sys.stderr)
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1], sys.argv[2], sys.argv[3:]))
