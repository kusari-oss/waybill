#!/usr/bin/env python3
"""Spec 1982 (T003): committed documents change only as research M4 predicts.

    check.py [--controls]

Run from the repository root with `python3 -I -B`. Every committed JSON file
under waybill-cli/tests/fixtures that differs from the base commit must be a
predicted file, and in it only the predicted change may differ.

The prediction (research M4): in maven-guice's three documents,
`pkg:maven/com.google.truth/truth` loses its test scope and nothing else
changes. The component is masked from both versions, with every reference
to it (bom-refs, SPDX IDs, relationships, dependency lists), and the rest
must be equal. A positive check then reads truth's scope directly: test in
the base, runtime in the new file, in each format.

`--controls` damages copies of a predicted file (another component's scope,
a removed component, an added edge) and runs the positive check on the base;
each must be reported.

Adapted from spec 1981's check.py.
"""
import copy
import json
import subprocess
import sys

BASE = "ce6aa7f2c"
FIX = "waybill-cli/tests/fixtures"
FORMATS = ("cdx.json", "spdx-2.3.json", "spdx-3.json")

TRUTH = "pkg:maven/com.google.truth/truth"
# Not predicted in research M4, found at T016 by the head scan
# (measurements/real-trees.md): core declares it <optional>, two extensions
# plainly, so the merge is runtime.
ERROR_PRONE = "pkg:maven/com.google.errorprone/error_prone_annotations"
MASK = {f"{FIX}/public_corpus/maven-guice/{f}": (TRUTH, ERROR_PRONE) for f in FORMATS}
CONSEQUENCE_FIELDS = {"waybill:cpe-coverage", "waybill:graph-completeness", "waybill:graph-completeness-reason", "compositions"}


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


def lifecycle(doc, prefix):
    """The waybill:lifecycle-scope values (and CycloneDX scope) of the component `prefix` names."""
    out = []
    for c in doc.get("components") or []:
        if masked(c.get("purl"), (prefix,)):
            out += [p["value"] for p in c.get("properties") or [] if p.get("name") == "waybill:lifecycle-scope"]
            out.append(f"cdx-scope={c.get('scope')}")
    ids = masked_ids(doc, (prefix,)) - {c.get("bom-ref") for c in doc.get("components") or []}
    for p in doc.get("packages") or []:
        if p.get("SPDXID") in ids:
            for a in p.get("annotations") or []:
                v = json.loads(a.get("comment") or "{}")
                if v.get("field") == "waybill:lifecycle-scope":
                    out.append(v.get("value"))
    for e in doc.get("@graph") or []:
        if e.get("type") == "Annotation" and e.get("subject") in ids:
            v = json.loads(e.get("statement") or "{}")
            if v.get("field") == "waybill:lifecycle-scope":
                out.append(v.get("value"))
    return out


def truth_positive(base, new):
    """truth is test, and error_prone_annotations optional, in the base; both
    are runtime in the new file."""
    problems = []
    for name, prefix, was in (("truth", TRUTH, "test"), ("error_prone_annotations", ERROR_PRONE, "optional")):
        b, n = lifecycle(base, prefix), lifecycle(new, prefix)
        if was not in b:
            problems.append(f"{name} is not {was} in the base ({b})")
        if "test" in n or "optional" in n or "cdx-scope=excluded" in n:
            problems.append(f"{name} is not runtime ({n})")
        if not masked_ids(new, (prefix,)):
            problems.append(f"{name} is missing")
    return problems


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
        problems, notes = compare_masked(base, new, MASK[path])
        problems += truth_positive(base, new)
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
    path = f"{FIX}/public_corpus/maven-guice/cdx.json"
    doc = json.loads(git("show", f"{BASE}:{path}"))
    others = [c for c in doc["components"] if c.get("purl") and not masked(c["purl"], (TRUTH, ERROR_PRONE))]

    def report(label, found):
        nonlocal ok
        print(f"control {label}: {'reported' if found else 'MISSED'}")
        ok &= found

    d = copy.deepcopy(doc)
    junit = next(c for c in d["components"] if (c.get("purl") or "").startswith("pkg:maven/junit/junit@"))
    junit.pop("scope", None)
    junit["properties"] = [p for p in junit.get("properties") or [] if p.get("name") != "waybill:lifecycle-scope"]
    report("another component's scope", bool(compare_masked(doc, d, (TRUTH, ERROR_PRONE))[0]))

    d = copy.deepcopy(doc)
    d["components"] = [c for c in d["components"] if c["bom-ref"] != others[-1]["bom-ref"]]
    report("removed component", bool(compare_masked(doc, d, (TRUTH, ERROR_PRONE))[0]))

    d = copy.deepcopy(doc)
    dep = next(x for x in d["dependencies"] if x.get("ref") == others[0]["bom-ref"])
    dep.setdefault("dependsOn", []).append(others[1]["bom-ref"])
    report("added edge", bool(compare_masked(doc, d, (TRUTH, ERROR_PRONE))[0]))

    for f in FORMATS:
        p = f"{FIX}/public_corpus/maven-guice/{f}"
        base = json.loads(git("show", f"{BASE}:{p}"))
        report(f"positive check on the base ({f})", bool(truth_positive(base, base)))
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(controls() if "--controls" in sys.argv else main())
