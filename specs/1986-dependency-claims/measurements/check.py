#!/usr/bin/env python3
"""Spec 1986 (T003): committed documents change only as predicted.

    check.py [--controls | --survey]

Run from the repository root with `python3 -I -B`. Every committed JSON file
under waybill-cli/tests/fixtures that differs from the base commit must be a
predicted file (MASK), and in it only the predicted kinds of change may differ.

The predicted kinds (research R8, contracts/dependency-claims.md):
- a component's dependency claim: CycloneDX `compositions[]` records and SPDX 3
  `dependsOn -> NoAssertionElement` leaves. Taken out and reported per
  component as a note, never a failure, so each note is read and explained;
- C104, C105 and C341 (document-level), reported as notes;
- C345's shape, an object becoming a one-element array (US4), normalized on
  both sides before comparing, so a changed `from` or `decided` still fails.

MASK maps a predicted file to purl prefixes whose components may differ in
other ways; it starts empty and each baseline is added with its explanation.

`--survey` compares every changed file with nothing masked, before it is
added to MASK.

`--controls` damages copies (another component's purl, a removed component, an
added edge, a changed C345 `from`) and each must be reported as a failure; a
moved claim must be reported as a note and not as a failure.

Adapted from spec 1985's check.py (masking, the relationship rule).
"""
import copy
import json
import subprocess
import sys

BASE = "21bf78423"
FIX = "waybill-cli/tests/fixtures"

# Predicted files: path -> purl prefixes masked (added as the suite finds them).
MASK = {}
CONSEQUENCE_FIELDS = {"waybill:graph-completeness", "waybill:graph-completeness-reason",
                      "waybill:unnamed-declarations",
                      # SPDX 2.3 and SPDX 3's E1 annotation, the projection of
                      # CycloneDX `compositions` (its `complete_ecosystems`).
                      "compositions"}
# Files that are not SBOMs, each read and explained by hand.
REVIEWED = {
    f"{FIX}/cataloger_documents/pip.json":
        "the pip cataloger's own document lists its internal keys under `process_state`; "
        "the dependencies-unread mark is one (research R1), on the hand-written requirements pin",
}
C345 = "waybill:management-source"


def git(*args):
    return subprocess.run(["git", *args], capture_output=True, text=True, check=True).stdout


def masked(purl, prefixes):
    if not isinstance(purl, str):
        return False
    return any(purl == p or purl.startswith((p + "@", p + "?")) for p in prefixes)


def masked_ids(doc, prefixes):
    ids = set()

    def walk_cdx(cs):
        for c in cs or []:
            if masked(c.get("purl"), prefixes):
                ids.add(c.get("bom-ref"))
            walk_cdx(c.get("components"))

    walk_cdx(doc.get("components"))
    for p in doc.get("packages") or []:
        for r in p.get("externalRefs") or []:
            if r.get("referenceType") == "purl" and masked(r.get("referenceLocator"), prefixes):
                ids.add(p.get("SPDXID"))
    for e in doc.get("@graph") or []:
        if masked(e.get("software_packageUrl"), prefixes):
            ids.add(e.get("spdxId"))
    ids.discard(None)
    return ids


def only_masked_targets(x, ids):
    to = x.get("to")
    return isinstance(to, list) and to != [] and all(isinstance(t, str) and t in ids for t in to)


def strip(node, ids):
    """Remove every dict naming a masked id, and masked ids from lists."""
    if isinstance(node, list):
        out = []
        for x in node:
            if isinstance(x, str) and x in ids:
                continue
            if isinstance(x, dict) and any(isinstance(v, str) and v in ids for v in x.values()):
                continue
            if isinstance(x, dict) and only_masked_targets(x, ids):
                continue
            out.append(strip(x, ids))
        return out
    if isinstance(node, dict):
        return {k: strip(v, ids) for k, v in node.items()}
    return node


def normalize_c345(doc):
    """C345 as an array on both sides: an object becomes `[object]`."""
    def fix_value(v):
        try:
            parsed = json.loads(v)
        except (TypeError, ValueError):
            return v
        if isinstance(parsed, dict):
            return json.dumps([parsed], separators=(",", ":"))
        return json.dumps(parsed, separators=(",", ":"))

    def walk(cs):
        for c in cs or []:
            for p in c.get("properties") or []:
                if p.get("name") == C345:
                    p["value"] = fix_value(p["value"])
            walk(c.get("components"))

    walk(doc.get("components"))
    if isinstance((doc.get("metadata") or {}).get("component"), dict):
        walk([doc["metadata"]["component"]])

    def fix_annotation(text):
        try:
            a = json.loads(text)
        except (TypeError, ValueError):
            return text
        if isinstance(a, dict) and a.get("field") == C345 and isinstance(a.get("value"), dict):
            a["value"] = [a["value"]]
            return json.dumps(a, sort_keys=True)
        return text

    for a in doc.get("annotations") or []:
        if "comment" in a:
            a["comment"] = fix_annotation(a["comment"])
    for p in doc.get("packages") or []:
        for a in p.get("annotations") or []:
            if "comment" in a:
                a["comment"] = fix_annotation(a["comment"])
    for e in doc.get("@graph") or []:
        if e.get("type") == "Annotation" and "statement" in e:
            e["statement"] = fix_annotation(e["statement"])


def purl_of_ref(doc):
    out = {}

    def walk(cs):
        for c in cs or []:
            if c.get("bom-ref"):
                out[c["bom-ref"]] = c.get("purl") or c["bom-ref"]
            walk(c.get("components"))

    walk(doc.get("components"))
    mc = (doc.get("metadata") or {}).get("component")
    if isinstance(mc, dict) and mc.get("bom-ref"):
        out[mc["bom-ref"]] = mc.get("purl") or mc["bom-ref"]
    for e in doc.get("@graph") or []:
        if e.get("spdxId"):
            out[e["spdxId"]] = e.get("software_packageUrl") or e.get("name") or e["spdxId"]
    return out


def claims(doc):
    """Take the claim records out; return {purl: [(kind, aggregate)]}."""
    names = purl_of_ref(doc)
    taken = {}
    if "compositions" in doc:
        for rec in doc.pop("compositions"):
            for kind in ("assemblies", "dependencies"):
                for r in rec.get(kind) or []:
                    taken.setdefault(names.get(r, r), []).append((kind, rec.get("aggregate")))
    if "@graph" in doc:
        keep = []
        for e in doc["@graph"]:
            if e.get("type") == "Relationship" and e.get("to") == ["NoAssertionElement"]:
                taken.setdefault(names.get(e.get("from"), e.get("from")), []).append(("spdx3", "noAssertion"))
                continue
            keep.append(e)
        doc["@graph"] = keep
        for e in doc["@graph"]:
            if e.get("type") in ("Relationship", "LifecycleScopedRelationship"):
                e.pop("completeness", None)
    return {k: sorted(v) for k, v in taken.items()}


def consequences(doc):
    taken = {}
    if isinstance(doc.get("metadata"), dict):
        props = doc["metadata"].get("properties") or []
        taken.update({p["name"]: p["value"] for p in props if p.get("name") in CONSEQUENCE_FIELDS})
        doc["metadata"]["properties"] = [p for p in props if p.get("name") not in CONSEQUENCE_FIELDS]

    def keep_annotation(a):
        text = a.get("comment") or a.get("statement") or ""
        try:
            parsed = json.loads(text)
            field = parsed.get("field")
        except (ValueError, AttributeError):
            return True
        if field in CONSEQUENCE_FIELDS:
            taken[field] = parsed.get("value")
            return False
        return True

    if "annotations" in doc:
        doc["annotations"] = [a for a in doc["annotations"] if keep_annotation(a)]
    if "@graph" in doc:
        doc["@graph"] = [e for e in doc["@graph"] if e.get("type") != "Annotation" or keep_annotation(e)]
    return taken


def as_multiset(doc):
    if "@graph" in doc:
        items = []
        for e in doc["@graph"]:
            if e.get("type") in ("Relationship", "LifecycleScopedRelationship"):
                e = {k: v for k, v in e.items() if k != "spdxId"}
            items.append(json.dumps(e, sort_keys=True))
        doc["@graph"] = sorted(items)
    if "relationships" in doc:
        doc["relationships"] = sorted(json.dumps(r, sort_keys=True) for r in doc["relationships"])
    return doc


def compare_masked(base, new, prefixes):
    ids = masked_ids(base, prefixes) | masked_ids(new, prefixes)
    a, b = copy.deepcopy(base), copy.deepcopy(new)
    normalize_c345(a)
    normalize_c345(b)
    ka, kb = claims(a), claims(b)
    a, b = strip(a, ids), strip(b, ids)
    ca, cb = consequences(a), consequences(b)
    a, b = as_multiset(a), as_multiset(b)
    problems = [] if a == b else [f"differs outside the predicted kinds ({len(ids)} masked ids)"]
    notes = [f"{k}: {ca.get(k)!r} -> {cb.get(k)!r}" for k in sorted(set(ca) | set(cb)) if ca.get(k) != cb.get(k)]
    notes += [f"claim {p}: {ka.get(p)} -> {kb.get(p)}" for p in sorted(set(ka) | set(kb)) if ka.get(p) != kb.get(p)]
    return problems, notes


def changed_files():
    out = git("diff", "--name-only", "--diff-filter=M", BASE, "--", FIX)
    return [p for p in out.split() if p.endswith(".json")]


def main(survey=False):
    bad = 0
    files = changed_files()
    for path in files:
        if survey and path not in MASK and path not in REVIEWED:
            # `--survey`: compare a not-yet-predicted file with nothing
            # masked, to explain it before it joins MASK.
            MASK[path] = ()
        if path in REVIEWED:
            print(f"ok   {path}: reviewed: {REVIEWED[path]}")
            continue
        if path not in MASK:
            print(f"UNPREDICTED {path}")
            bad += 1
            continue
        base, new = json.loads(git("show", f"{BASE}:{path}")), json.load(open(path))
        problems, notes = compare_masked(base, new, MASK[path])
        print(f"{'FAIL' if problems else 'ok  '} {path}{': ' + '; '.join(problems) if problems else ''}")
        for note in notes:
            print(f"       {note}")
        bad += bool(problems)
    missing = sorted(set(MASK) - set(files))
    for path in missing:
        print(f"NOT CHANGED (predicted) {path}")
    print(f"# {len(files)} changed files, {bad} with unpredicted differences, {len(missing)} predicted but unchanged",
          file=sys.stderr)
    return 1 if bad or missing else 0


def controls():
    ok = True

    def report(label, found):
        nonlocal ok
        print(f"control {label}: {'reported' if found else 'MISSED'}")
        ok &= found

    path = f"{FIX}/catalog_facts/merged-archive.cdx.json"
    doc = json.loads(git("show", f"{BASE}:{path}"))
    cs = [c for c in doc["components"] if c.get("purl")]
    d = copy.deepcopy(doc)
    next(c for c in d["components"] if c["bom-ref"] == cs[1]["bom-ref"])["purl"] = "pkg:generic/x@1"
    report("another component's purl", bool(compare_masked(doc, d, ())[0]))
    d = copy.deepcopy(doc)
    d["components"] = [c for c in d["components"] if c["bom-ref"] != cs[-1]["bom-ref"]]
    report("removed component", bool(compare_masked(doc, d, ())[0]))
    d = copy.deepcopy(doc)
    dep = next(x for x in d["dependencies"] if x.get("ref") == cs[0]["bom-ref"])
    dep.setdefault("dependsOn", []).append(cs[1]["bom-ref"])
    report("added edge", bool(compare_masked(doc, d, ())[0]))
    # A moved claim is a note, not a failure.
    d = copy.deepcopy(doc)
    moved = cs[0]["bom-ref"]
    for rec in d.get("compositions") or []:
        if rec.get("aggregate") == "complete" and moved in (rec.get("dependencies") or []):
            rec["dependencies"] = [r for r in rec["dependencies"] if r != moved]
    d.setdefault("compositions", []).append({"aggregate": "unknown", "dependencies": [moved]})
    problems, notes = compare_masked(doc, d, ())
    report("a moved claim is a note", not problems and any(n.startswith("claim ") for n in notes))
    # C345: an object and its one-element array are the same; a changed `from` is not.
    obj = {"source": "host-repository", "from": "a/b/1/b-1.pom", "decided": ["version"]}
    d1, d2, d3 = copy.deepcopy(doc), copy.deepcopy(doc), copy.deepcopy(doc)
    d1["components"][0].setdefault("properties", []).append({"name": C345, "value": json.dumps(obj)})
    d2["components"][0].setdefault("properties", []).append({"name": C345, "value": json.dumps([obj])})
    d3["components"][0].setdefault("properties", []).append(
        {"name": C345, "value": json.dumps([dict(obj, **{"from": "a/b/2/b-2.pom"})])})
    report("C345 object and array agree", not compare_masked(d1, d2, ())[0])
    report("a changed C345 from", bool(compare_masked(d1, d3, ())[0]))
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(controls() if "--controls" in sys.argv else main(survey="--survey" in sys.argv))
