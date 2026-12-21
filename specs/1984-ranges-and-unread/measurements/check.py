#!/usr/bin/env python3
"""Spec 1984 (T003): committed documents change only as predicted.

    check.py [--controls]

Run from the repository root with `python3 -I -B`. Every committed JSON file
under waybill-cli/tests/fixtures that differs from the base commit must be a
predicted file (MASK), and in it only the predicted components may differ.

Predictions (T003, `census.sh`): no committed fixture document holds a range,
dynamic or placeholder version, or one of pip's C341 reasons (0 findings in
123 directories; the control, this spec's own fixtures, gives 42). So MASK
starts empty; each baseline the full-suite census finds is added here with
its explanation, or its cause is fixed.

Positive check, on every changed CycloneDX document: no package URL in the
eleven readers' ecosystems has a range, dynamic or `unspecified` version.

`--controls` damages copies (another component's purl, a removed component, an
added edge, a range version) and each must be reported.

Adapted from specs 1982 and 1983's check.py (masking, the relationship rule).
"""
import copy
import json
import re
import subprocess
import sys

BASE = "383eecbe2"
FIX = "waybill-cli/tests/fixtures"

# Predicted files: path -> purl prefixes masked (added as the suite finds them).
MASK = {}
# Found by the US1 checkpoint suite (code-written trees, out of T003's census):
# post_move_reader_fixes' erlang baselines. The OTP applications `kernel` and
# `stdlib` lose `@unspecified` (FR-012); their content-addressed SPDX ids
# follow.
PM = f"{FIX}/post_move_reader_fixes"
for _tree in ("erlang-flat", "erlang-sub-with-loss", "erlang-sub-with-loss-removed", "erlang-umbrella"):
    for _ext in ("cdx", "spdx", "spdx3"):
        MASK[f"{PM}/{_tree}.{_ext}.json"] = ("pkg:generic/kernel", "pkg:generic/stdlib")
CONSEQUENCE_FIELDS = {"waybill:cpe-coverage", "waybill:graph-completeness", "waybill:graph-completeness-reason",
                      "waybill:workspaces-detected", "compositions"}
RANGE_VERSION = re.compile(
    r"^pkg:(composer|cocoapods|hex|maven|helm|nuget|pub|conan|generic)/[^?#]*@"
    r"[^?#]*(%5E|%7E|%3C|%3E|%3D|%2A|%5B|%28|%2C|%20|\^|~|<|>|=|\*|\[|\(|,| |latest|dev-|unspecified|!!|RELEASE$|LATEST$)"
    r"|^pkg:[a-z]+/[^?#]*@([^?#]*\.)?(%2B|\+)(?:[?#]|$)|@any(?:[?#]|$)"
)


def git(*args):
    return subprocess.run(["git", *args], capture_output=True, text=True, check=True).stdout


def masked(purl, prefixes):
    if not isinstance(purl, str):
        return False
    # `pkg:maven/com.google.truth/truth` masks itself and `…@` or `…?`, never a
    # longer name.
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
    """An SPDX 3 relationship whose every target is masked: it exists for
    them. A scope change moves such a target between a LifecycleScopedRelationship
    and a plain one, so the emptied relationship is on one side only."""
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


def consequences(doc):
    """Pull the document-level rows that follow from components; return them."""
    taken = {}
    if isinstance(doc.get("metadata"), dict):
        props = doc["metadata"].get("properties") or []
        taken.update({p["name"]: p["value"] for p in props if p.get("name") in CONSEQUENCE_FIELDS})
        doc["metadata"]["properties"] = [p for p in props if p.get("name") not in CONSEQUENCE_FIELDS]
        if "compositions" in doc:
            taken["compositions"] = len(doc.pop("compositions"))
        # The document's lifecycle phases follow its components' tiers.
        if "lifecycles" in doc["metadata"]:
            taken["lifecycles"] = [x.get("phase") for x in doc["metadata"].pop("lifecycles")]

    def keep_annotation(a):
        text = a.get("comment") or a.get("statement") or ""
        try:
            field = json.loads(text).get("field")
        except (ValueError, AttributeError):
            return True
        if field in CONSEQUENCE_FIELDS:
            taken[field] = json.loads(text).get("value")
            return False
        return True

    if "annotations" in doc:
        doc["annotations"] = [a for a in doc["annotations"] if keep_annotation(a)]
    if "@graph" in doc:
        doc["@graph"] = [e for e in doc["@graph"] if e.get("type") != "Annotation" or keep_annotation(e)]
        for e in doc["@graph"]:
            if e.get("type") in ("Relationship", "LifecycleScopedRelationship"):
                e.pop("completeness", None)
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
    a, b = strip(copy.deepcopy(base), ids), strip(copy.deepcopy(new), ids)
    ca, cb = consequences(a), consequences(b)
    a, b = as_multiset(a), as_multiset(b)
    problems = [] if a == b else [f"differs outside the predicted components ({len(ids)} masked ids)"]
    notes = [f"{k}: {ca.get(k)!r} -> {cb.get(k)!r}" for k in sorted(set(ca) | set(cb)) if ca.get(k) != cb.get(k)]
    return problems, notes




def components(doc):
    out = []

    def walk(cs):
        for c in cs or []:
            out.append(c)
            walk(c.get("components"))

    walk(doc.get("components"))
    if isinstance((doc.get("metadata") or {}).get("component"), dict):
        out.append(doc["metadata"]["component"])
    return out


def positive(path, base, new):
    return [f"{c.get('purl')}: a range or placeholder version" for c in components(new)
            if isinstance(c.get("purl"), str) and RANGE_VERSION.search(c["purl"])]


def compare(path, base, new):
    return compare_masked(base, new, MASK.get(path, ()))


def changed_files():
    out = git("diff", "--name-only", "--diff-filter=M", BASE, "--", FIX)
    return [p for p in out.split() if p.endswith(".json")]


def main():
    bad = 0
    files = changed_files()
    for path in files:
        if path not in MASK:
            print(f"UNPREDICTED {path}")
            bad += 1
            continue
        base, new = json.loads(git("show", f"{BASE}:{path}")), json.load(open(path))
        problems, notes = compare(path, base, new)
        if "bomFormat" in new:
            problems += positive(path, base, new)
        print(f"{'FAIL' if problems else 'ok  '} {path}{': ' + '; '.join(problems) if problems else ''}")
        for note in notes:
            print(f"       consequence {note}")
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
    d["components"] = [dict(c) for c in d["components"]]
    next(c for c in d["components"] if c["bom-ref"] == cs[1]["bom-ref"])["purl"] = "pkg:generic/x@1"
    report("another component's purl", bool(compare_masked(doc, d, ())[0]))
    d = copy.deepcopy(doc)
    d["components"] = [c for c in d["components"] if c["bom-ref"] != cs[-1]["bom-ref"]]
    report("removed component", bool(compare_masked(doc, d, ())[0]))
    d = copy.deepcopy(doc)
    dep = next(x for x in d["dependencies"] if x.get("ref") == cs[0]["bom-ref"])
    dep.setdefault("dependsOn", []).append(cs[1]["bom-ref"])
    report("added edge", bool(compare_masked(doc, d, ())[0]))
    for bad_purl in ("pkg:composer/waybill-fixture/lib@%5E1.2", "pkg:maven/g/a@1.%2B", "pkg:pub/p@unspecified",
                     "pkg:maven/g/a@%5B1.0%2C2.0%29", "pkg:hex/h@~>_1.2", "pkg:pub/p@any"):
        d = copy.deepcopy(doc)
        d["components"][0]["purl"] = bad_purl
        report(f"a range or placeholder version ({bad_purl})", bool(positive(path, doc, d)))
    for good in ("pkg:cargo/curl-sys@0.4.83%2Bcurl-8.15.0", "pkg:deb/debian/bash@5.2.37-2%2Bb9", "pkg:maven/g/a@r09"):
        d = copy.deepcopy(doc)
        d["components"][0]["purl"] = good
        report(f"a real version is not reported ({good})", not positive(path, doc, d))
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(controls() if "--controls" in sys.argv else main())
