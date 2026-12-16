"""Spec 1968 SC-003: CycloneDX documents in which a `bom-ref` repeats.

    git ls-files '*.json' | python3 -I -B specs/1968-cdx-validity-fixes/measurements/bom_ref_unique.py

Reads paths on stdin. For each CycloneDX document, walks `metadata.component` and
every component recursively (components nest) and prints each `bom-ref` that
appears more than once, with its count. Prints a summary line last.
"""
import collections, json, pathlib, sys

docs = repeated_docs = 0
for line in sys.stdin:
    path = line.strip()
    try:
        d = json.loads(pathlib.Path(path).read_text())
    except Exception:
        continue
    if not isinstance(d, dict) or d.get("bomFormat") != "CycloneDX":
        continue
    docs += 1
    seen, stack = collections.Counter(), []
    if isinstance(d.get("metadata", {}).get("component"), dict):
        stack.append(d["metadata"]["component"])
    stack.extend(d.get("components") or [])
    while stack:
        c = stack.pop()
        if not isinstance(c, dict):
            continue
        if isinstance(c.get("bom-ref"), str):
            seen[c["bom-ref"]] += 1
        stack.extend(c.get("components") or [])
    dup = {r: n for r, n in sorted(seen.items()) if n > 1}
    if dup:
        repeated_docs += 1
        print(f"{path}: {dup}")
print(f"{docs} CycloneDX documents, {repeated_docs} with a repeated bom-ref")
