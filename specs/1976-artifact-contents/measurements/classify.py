"""Spec 1976: classify a --split document's cargo components by the first of
cargo's edge sets that reaches them (cargo_reach.sh outputs), and by which
lockfiles pin them (from the whole-repository document's source files).

Usage: python3 -I -B classify.py <split doc> <whole doc> <reach dir> <crate> [<all-targets reach dir>]
"""
import json, sys, collections, urllib.parse

split_doc, whole_doc, reach, crate = sys.argv[1:5]
all_targets = sys.argv[5] if len(sys.argv) > 5 else None

def walk(cs):
    for c in cs or []:
        yield c
        yield from walk(c.get("components"))

def props(c):
    return {p["name"]: p.get("value") for p in c.get("properties") or []}

def key(purl):
    base = (purl or "").split("?")[0]
    # A version with `+build` metadata is percent-encoded in the package URL.
    return urllib.parse.unquote(base[len("pkg:cargo/"):]) if base.startswith("pkg:cargo/") else None

def load(d, edges):
    return set(open(f"{d}/{crate}.{edges}.txt").read().split())

whole = {c.get("purl"): c for c in walk(json.load(open(whole_doc)).get("components"))}
doc = json.load(open(split_doc))
comps = list(walk(doc.get("components"))) + [doc["metadata"]["component"]]
img, norm, build, dev = (load(reach, e) for e in ("normal,no-proc-macro", "normal", "normal,build", "normal,build,dev"))
alldev = load(all_targets, "normal,build,dev") if all_targets else set()
rows = collections.Counter()
scope = collections.Counter()
for c in comps:
    k = key(c.get("purl"))
    if not k or k == crate + "@" + c.get("version", ""):
        continue
    sf = props(whole.get(c.get("purl"), c)).get("waybill:source-files") or "[]"
    try:
        sf = json.loads(sf)
    except Exception:
        sf = [sf]
    locks = {s for s in sf if s.endswith("Cargo.lock")}
    if k in img: row = "1 image (normal, no proc-macro)"
    elif k in norm: row = "2 proc-macro and what only it uses"
    elif k in build: row = "3 build edges"
    elif k in dev: row = "4 dev edges"
    elif k in alldev: row = "5 other targets (--target all)"
    elif locks and "Cargo.lock" not in locks: row = "7 pinned only by another lockfile"
    else: row = "6 other features, or not from this crate"
    rows[row] += 1
    p = props(c)
    label = p.get("waybill:lifecycle-scope") or (c.get("scope") or "required")
    if p.get("waybill:build-inclusion") == "not-needed":
        label = "not-needed"
    scope[(row, label)] += 1
print(f"{crate}: {sum(rows.values())} cargo components besides the subject")
for r in sorted(rows):
    print(f"  {r}: {rows[r]}   scopes today: " + ", ".join(f"{s}={n}" for (rr, s), n in sorted(scope.items()) if rr == r))
