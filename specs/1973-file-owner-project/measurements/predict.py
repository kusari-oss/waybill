#!/usr/bin/env python3
"""Spec 1973 (T002): predict, from each committed CycloneDX document at a
base commit, what the owner rule changes.

    predict.py <base-commit> <out.json>

A flake no project owns today (no component outside the flake depends on
any of its inputs) goes to the document's subject (clarification 1):
- the root gains an edge to each of its root inputs: the flake components no
  other flake component depends on, except a node labelled
  `unreferenced-lock-node` (checked against haskell-security-advisories'
  lock: equal);
- every flake component reached from those through flake edges loses its
  orphan reason.

A flake a project owns today keeps that owner: no committed document has a
second project in its flake's directory, or a project above it (research
R2). Nothing else is predicted to change (research R1, R3, R4). The output
is spec 1972's `check_diff.py` format. Run with `python3 -I -B`.
"""
import json
import subprocess
import sys


def props(c):
    return {p.get("name"): p.get("value") for p in c.get("properties") or []}


def walk(cs, out):
    for c in cs or []:
        out.append(c)
        walk(c.get("components"), out)
    return out


def predict(doc):
    comps = walk(doc.get("components"), [])
    flakes = {}
    for c in comps:
        files = json.loads(props(c).get("waybill:source-files") or "[]")
        locks = [f for f in files if str(f).endswith("flake.lock")]
        if locks:
            flakes[c["bom-ref"]] = (c, locks)
    if not flakes:
        return None
    edges = {d["ref"]: set(d.get("dependsOn") or []) for d in doc.get("dependencies") or []}
    root = doc["metadata"]["component"]["bom-ref"]
    owned_locks = set()
    for src, tgts in edges.items():
        if src in flakes or src == root:
            continue
        for t in tgts & set(flakes):
            owned_locks.update(flakes[t][1])
    unowned = {r for r, (_, locks) in flakes.items() if not set(locks) & owned_locks}
    if not unowned:
        return None
    incoming = {t for s in flakes for t in edges.get(s, set()) if t in flakes}
    unref = {r for r in unowned if props(flakes[r][0]).get("waybill:orphan-reason") == "unreferenced-lock-node"}
    roots = sorted(r for r in unowned if r not in incoming and r not in unref)
    reached, stack = set(), list(roots)
    while stack:
        r = stack.pop()
        if r in reached:
            continue
        reached.add(r)
        stack.extend(t for t in edges.get(r, set()) if t in flakes)
    root_targets = edges.get(root, set())
    return {
        "removed_root_edges": [],
        "added_root_edges": [r for r in roots if r not in root_targets],
        "reason_removed": sorted(r for r in reached if props(flakes[r][0]).get("waybill:orphan-reason")),
        "relabel_flake": [],
    }


def main(base, out_path):
    files = subprocess.run(["git", "ls-tree", "-r", "--name-only", base, "--", "waybill-cli/tests/fixtures"],
                           capture_output=True, text=True, check=True).stdout.split()
    out = []
    for f in files:
        # The new suite's documents change by design; its own assertions
        # check them (spec 1972 treated its suite the same way).
        if not f.endswith(".json") or "/fixtures/file_owners/" in f:
            continue
        shown = subprocess.run(["git", "show", f"{base}:{f}"], capture_output=True)
        try:
            doc = json.loads(shown.stdout)
        except ValueError:
            continue
        if not isinstance(doc, dict) or doc.get("bomFormat") != "CycloneDX":
            continue
        p = predict(doc)
        if p and (p["added_root_edges"] or p["reason_removed"]):
            out.append({"file": f, **p})
    json.dump(out, open(out_path, "w"), indent=1)
    print(f"# {len(out)} documents predicted to change", file=sys.stderr)
    for p in out:
        print(f"  {p['file']}: +{len(p['added_root_edges'])} root edges, -{len(p['reason_removed'])} reasons")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1], sys.argv[2]))
