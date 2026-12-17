#!/usr/bin/env python3
"""Spec 1973 (#2027): compare a document's flake-input edges with each lock's
own node graph (`follows` resolved).

    flake_edges.py <cdx.json> <lock>[=<prefix>] [...]

For every node of every lock that takes inputs, each input's target is the
node its edge resolves to. The edge is right when the document's
`dependencies` entry for the node's package URL names the target's package
URL; wrong when it names another revision of the same repository; missing
otherwise. Only `github` nodes are compared (every measured lock's nodes are
`github`); others are counted as skipped. Run with `python3 -I -B`.
"""
import json
import sys


def purl(node):
    lk = node.get("locked") or {}
    if lk.get("type") != "github":
        return None
    return f"pkg:github/{lk['owner'].lower()}/{lk['repo'].lower()}@{lk['rev']}"


def resolve(lock, edge):
    nodes = lock["nodes"]
    if isinstance(edge, str):
        return edge
    cur = lock["root"]
    for seg in edge:
        nxt = nodes[cur]["inputs"][seg]
        cur = nxt if isinstance(nxt, str) else resolve(lock, nxt)
    return cur


def compare(doc, locks):
    deps = {d["ref"]: set(d.get("dependsOn") or []) for d in doc.get("dependencies", [])}
    out = {"right": 0, "wrong": 0, "missing": 0, "skipped": 0, "wrong_edges": [], "missing_edges": []}
    for name, lock in locks:
        nodes = lock["nodes"]
        for key, node in nodes.items():
            if key == lock["root"] or "locked" not in node:
                continue
            src = purl(node)
            for edge in (node.get("inputs") or {}).values():
                tgt = purl(nodes[resolve(lock, edge)])
                if not src or not tgt:
                    out["skipped"] += 1
                    continue
                got = deps.get(src, set())
                if tgt in got:
                    out["right"] += 1
                    continue
                same = [g for g in got if g.split("@")[0] == tgt.split("@")[0]]
                if same:
                    out["wrong"] += 1
                    out["wrong_edges"].append((name, src, tgt, same[0]))
                else:
                    out["missing"] += 1
                    out["missing_edges"].append((name, src, tgt))
    return out


def main(argv):
    doc = json.load(open(argv[0]))
    locks = [(a, json.load(open(a))) for a in argv[1:]]
    r = compare(doc, locks)
    for e in r["wrong_edges"]:
        print("  WRONG", *e)
    for e in r["missing_edges"]:
        print("  MISSING", *e)
    print(f"right {r['right']}, wrong {r['wrong']}, missing {r['missing']}, skipped {r['skipped']}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
