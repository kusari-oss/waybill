"""Spec 1714 T004 (SC-001, SC-005): a prediction, not a measurement.

Models the document graph after US1's containment on a base CycloneDX document:
  - edges:      every `dependencies[].dependsOn` edge, by bom-ref;
  - nesting:    every container -> nested component, by bom-ref;
  - new:        every C227 lister -> each top-level binary file component it
                lists (US1), the edge spec 1541's containment rule adds;
  - new:        every record -> each binary file that has a file -> record
                edge and that the record lists among its source files
                (spec 1705's attribution, FR-018); that file's edge to the
                record is dropped.
Reachability is a breadth-first search seeded with waybill's own reachable
set: every component except those waybill's graph completeness logged as
unreachable (`RUST_LOG=waybill::graph_completeness::unreachable=debug`, the
spec 1714 debug line, run on a base build with only that line added). An
earlier version seeded with "no `waybill:orphan-reason`", which was wrong:
an orphan matching no classifier rule carries no reason (272 on the SDK).

Usage: python3 -I -B predict_reachability.py <base waybill.cdx.json> <unreachable keys file> [<per-component out.tsv>]
"""
import collections, json, sys

doc = json.load(open(sys.argv[1]))
P = lambda c: {p["name"]: p["value"] for p in c.get("properties", [])}

comps, parent = {}, {}
def walk(cs, par=None):
    for c in cs or []:
        comps[c["bom-ref"]] = c
        if par:
            parent[c["bom-ref"]] = par
        walk(c.get("components"), c["bom-ref"])
walk(doc.get("components"))
root = doc["metadata"]["component"]["bom-ref"]

adj = collections.defaultdict(set)
dep_edges = collections.defaultdict(set)
for d in doc.get("dependencies", []):
    adj[d["ref"]].update(d.get("dependsOn", []))
    dep_edges[d["ref"]].update(d.get("dependsOn", []))
for child, par in parent.items():
    adj[par].add(child)

unreachable_base = {l.strip() for l in open(sys.argv[2]) if l.strip()}
seeds = {root} | {r for r in comps if r not in unreachable_base}

def reach(adj):
    seen, q = set(seeds), collections.deque(seeds)
    while q:
        for n in adj.get(q.popleft(), ()):
            if n not in seen:
                seen.add(n); q.append(n)
    return seen

before = reach(adj)

# US1: lister -> listed top-level binary file components, by path.
by_path = collections.defaultdict(set)
for ref, c in comps.items():
    if ref in parent or "waybill:binary-class" not in P(c):
        continue
    for p in json.loads(P(c).get("waybill:source-files", "[]")):
        by_path[p].add(ref)
listers = collections.defaultdict(set)
for ref, c in comps.items():
    for e in json.loads(P(c).get("waybill:embedded-path-binaries", "[]")):
        for b in by_path.get(e["path"], ()):
            adj[ref].add(b)
            listers[ref].add(b)
# FR-018: spec 1705's file -> record edges become record -> file containment.
record_owned = set()
for ref, c in comps.items():
    if ref in parent or "waybill:binary-class" not in P(c):
        continue
    mine = set(json.loads(P(c).get("waybill:source-files", "[]")))
    # Dependency edges only (not nesting), to top-level non-file components.
    for t in list(dep_edges.get(ref, ())):
        tc = comps.get(t)
        if not tc or t in parent or "file-sha256" in tc.get("purl", ""):
            continue
        if mine & set(json.loads(P(tc).get("waybill:source-files", "[]"))):
            adj[ref].discard(t)
            adj[t].add(ref)
            record_owned.add(ref)
after = reach(adj)

def reason(ref):
    return P(comps[ref]).get("waybill:orphan-reason")

ub_before = {r for r in comps if reason(r) == "unowned-binary"}
became_reachable = {r for r in ub_before if r in after}
still = ub_before - became_reachable
listed = set().union(*listers.values()) if listers else set()
# Contained after the change: nested today, or a binary US1/FR-018 contains.
contained_in_orphan = {r for r in still if r in parent or r in listed or r in record_owned}

print(f"listers {len(listers)}, listed top-level binary files {len(listed)}, record-attributed {len(record_owned)} (both {len(listed & record_owned)})")
print(f"  listers reachable before: {sum(1 for l in listers if l in before)} of {len(listers)}")
print(f"unowned-binary before: {len(ub_before)}")
print(f"  become reachable: {len(became_reachable)}")
kinds = collections.Counter()
for r in became_reachable:
    c = comps[r]
    k = ("listed binary file (C227)" if r in listed else
         "record-attributed binary file" if r in record_owned else
         "nested" if r in parent else "top-level, by edge")
    kinds[k] += 1
for k, n in kinds.most_common():
    print(f"    {k}: {n}")
print(f"  still unreachable: {len(still)}")
print(f"    nested, so contained-in-orphan: {len(contained_in_orphan)}")
print(f"    top-level, stay unowned-binary: {len(still) - len(contained_in_orphan)}")
if len(sys.argv) > 3:
    # T025: one line per base `unowned-binary` component: its base bom-ref
    # and the predicted outcome.
    with open(sys.argv[3], "w") as out:
        for r in sorted(ub_before):
            v = "reachable" if r in became_reachable else "contained-in-orphan" if r in contained_in_orphan else "unowned-binary"
            out.write(f"{r}\t{v}\n")
print("per lister (binaries listed):")
for l, bs in sorted(listers.items(), key=lambda x: -len(x[1])):
    print(f"  {len(bs):4d} {comps[l].get('purl', l)[:80]}")
