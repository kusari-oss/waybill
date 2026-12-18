#!/usr/bin/env python3
"""Spec 1977 (research R0): a per-ecosystem profile of one CycloneDX document
(subject, counts, orphan reasons, completeness, compositions). Reads the
emitted document only. Usage: python3 -I -B caliptra_profile.py <cdx.json>"""
import json, sys, collections
d = json.load(open(sys.argv[1]))
def walk(cs, depth=0):
    for c in cs or []:
        yield c, depth; yield from walk(c.get("components"), depth + 1)
comps = list(walk(d.get("components")))
def props(c): return {p["name"]: p.get("value") for p in c.get("properties") or []}
meta = {p["name"]: p["value"] for p in d["metadata"].get("properties", [])}
print("subject:", d["metadata"]["component"].get("purl"), d["metadata"]["component"].get("name"))
print("components:", len(comps), "nested:", sum(1 for _, dep in comps if dep))
by = collections.defaultdict(lambda: collections.Counter())
for c, _ in comps:
    purl = c.get("purl") or ""
    eco = purl.split(":")[1].split("/")[0] if purl.startswith("pkg:") else ("file" if c.get("type") == "file" else "(none)")
    p = props(c)
    b = by[eco]
    b["n"] += 1
    b["version"] += bool(c.get("version")) and c.get("version") not in ("0.0.0", "unspecified")
    b["licence"] += bool(c.get("licenses"))
    b["hash"] += bool(c.get("hashes"))
    b["cpe"] += bool(c.get("cpe"))
    b["supplier"] += bool(c.get("supplier"))
    b["excluded"] += c.get("scope") == "excluded"
    b["main-module"] += p.get("waybill:component-role") == "main-module"
    b["orphan"] += "waybill:orphan-reason" in p
    b["tier:" + str(p.get("waybill:sbom-tier"))] += 1
print(f"{'eco':10s} {'n':>5s} {'ver':>5s} {'lic':>5s} {'hash':>5s} {'cpe':>5s} {'supl':>5s} {'excl':>5s} {'main':>5s} {'orph':>5s}  tiers")
for eco, b in sorted(by.items(), key=lambda kv: -kv[1]["n"]):
    tiers = {k[5:]: v for k, v in b.items() if k.startswith("tier:")}
    print(f"{eco:10s} {b['n']:5d} {b['version']:5d} {b['licence']:5d} {b['hash']:5d} {b['cpe']:5d} {b['supplier']:5d} {b['excluded']:5d} {b['main-module']:5d} {b['orphan']:5d}  {tiers}")
reasons = collections.Counter(props(c).get("waybill:orphan-reason") for c, _ in comps if "waybill:orphan-reason" in props(c))
print("orphan reasons:", dict(reasons))
for k in ("waybill:graph-completeness", "waybill:graph-completeness-reason", "waybill:root-selection-heuristic", "waybill:cataloger-failures", "waybill:deps-dev-enrichment"):
    if k in meta: print(k, "=", meta[k][:300])
print("compositions:", [(c.get("aggregate"), len(c.get("assemblies", [])), len(c.get("dependencies", []))) for c in d.get("compositions", [])])
