#!/usr/bin/env python3
"""Spec 1983 (T003): committed documents change only as research M3 predicts.

    check.py [--controls]

Run from the repository root with `python3 -I -B`. Every committed JSON file
under waybill-cli/tests/fixtures that differs from the base commit must be a
predicted file, and in it only the predicted change may differ.

Predictions (research M3; R8 as superseded, so no subject changes:
measurements/subject.md):
- catalog_facts/gradle.cdx.json and merged-archive.cdx.json: the Gradle
  declaration `waybill-fixture-lib` and the new `jvmapp` project component
  are masked; the rest must be equal. Positive check: no component carries
  C151 while not design tier, and `waybill-fixture-lib` cites a build file.
- catalog_facts/gradle_options/none.cdx.json: the declarations `direct` and
  `test-only` and the new project component `waybill-fixture-app` are masked.
- catalog_facts/gradle_options/{daemon,extra-configurations,resolve,
  resolve-buildscript,timeout}.cdx.json (`--gradle-resolve`, the subprocess
  tier, #1843): the base with its scan-directory paths rewritten to what the
  head cites (REWRITE) must equal the head exactly: nothing is masked.
- Every predicted CycloneDX document keeps its base subject (positive check).

Found by the test suite, not by M3 (M3 read committed documents for Gradle
components; these trees' `build.gradle` gives none, or a test writes the tree
at run time; measurements/baselines.md). Each holds a new `pkg:generic/jvmapp`
project component, masked:
- catalog_facts/malformed.cdx.json;
- document_facts/archive-members/o.*.json;
- document_facts/split/* other than the manifest: only consequence rows.

`--controls` damages copies of a predicted file (another component's purl, a
removed component, an added edge, a changed subject) and runs the positive
checks on the base; each must be reported.

Adapted from spec 1982's check.py (masking, the relationship rule).
"""
import copy
import json
import subprocess
import sys

BASE = "543f44708"
FIX = "waybill-cli/tests/fixtures"
CF = f"{FIX}/catalog_facts"
DF = f"{FIX}/document_facts"

LIB = "pkg:maven/dev.waybill.fixture/waybill-fixture-lib"
JVMAPP = "pkg:generic/jvmapp"
MASK = {
    f"{CF}/gradle.cdx.json": (LIB, JVMAPP),
    f"{CF}/merged-archive.cdx.json": (LIB, JVMAPP),
    f"{CF}/gradle_options/none.cdx.json": (
        "pkg:maven/com.example.waybillfixture/direct",
        "pkg:maven/com.example.waybillfixture/test-only",
        "pkg:generic/waybill-fixture-app",
    ),
    # Found by the suite (see above).
    f"{CF}/malformed.cdx.json": (JVMAPP,),
    **{f"{DF}/archive-members/o.{ext}.json": (JVMAPP,) for ext in ("cdx", "spdx", "spdx3")},
    **{f"{DF}/split/waybill-fixture-{n}.{ext}.json": (JVMAPP,)
       for n in ("a.cargo", "b.cargo", "hs.hackage") for ext in ("cdx", "spdx", "spdx3")},
}
# #1843 in the subprocess tier: the base's text, rewritten, must equal the head.
# The test replaced the scan directory with `<scan-dir>` before saving.
REWRITE_RULES = (
    ('"<scan-dir>/waybill-fixture-gradle"', '"build.gradle"'),
    ('\\"<scan-dir>/waybill-fixture-gradle\\"', '\\"build.gradle\\"'),
    ('\\"<scan-dir>\\"', '\\".\\"'),
    ('{\\"sha256\\":\\"\\"}', '{\\"sha256\\":\\"<masked-sha256>\\"}'),
)
REWRITE = {f"{CF}/gradle_options/{n}.cdx.json": REWRITE_RULES
           for n in ("daemon", "extra-configurations", "resolve", "resolve-buildscript", "timeout")}
MASK.update({p: () for p in REWRITE})
# The documents whose declarations must cite their build file (#1843, #2064).
CITES_BUILD = (f"{CF}/gradle.cdx.json", f"{CF}/merged-archive.cdx.json")
CONSEQUENCE_FIELDS = {"waybill:cpe-coverage", "waybill:graph-completeness", "waybill:graph-completeness-reason",
                      "waybill:workspaces-detected", "waybill:root-selection-heuristic", "compositions"}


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


def prop(c, key):
    return next((p.get("value") for p in c.get("properties") or [] if p.get("name") == key), None)


def positive(path, base, new):
    """The predicted changes, read directly."""
    problems = []
    for c in components(new):
        if prop(c, "waybill:unresolved-reason") is not None and prop(c, "waybill:sbom-tier") != "design":
            problems.append(f"{c.get('purl')}: C151 while {prop(c, 'waybill:sbom-tier')}")
    if "bomFormat" in new and subject_purl(new) != subject_purl(base):
        problems.append(f"subject {subject_purl(base)} -> {subject_purl(new)}")
    if path in CITES_BUILD:
        for c in components(new):
            if (c.get("purl") or "").startswith(LIB):
                files = prop(c, "waybill:source-files") or ""
                if "build.gradle" not in files:
                    problems.append(f"{c.get('purl')}: cites {files}, no build file")
    return problems


def subject_purl(doc):
    return ((doc.get("metadata") or {}).get("component") or {}).get("purl")


def compare(path, base, new):
    return compare_masked(base, new, MASK[path])


def changed_files():
    # Against the working tree, so regenerated baselines count before a commit.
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
        text = git("show", f"{BASE}:{path}")
        for old, new_text in REWRITE.get(path, ()):
            text = text.replace(old, new_text)
        base, new = json.loads(text), json.load(open(path))
        problems, notes = compare(path, base, new)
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

    # merged-archive: 11 components, enough unmasked ones to damage (gradle.cdx.json has 1).
    path = f"{CF}/merged-archive.cdx.json"
    doc = json.loads(git("show", f"{BASE}:{path}"))
    others = [c for c in doc["components"] if c.get("purl") and not masked(c["purl"], MASK[path])]
    d = copy.deepcopy(doc)
    d["components"] = [dict(c) for c in d["components"]]
    next(c for c in d["components"] if c["bom-ref"] == others[1]["bom-ref"])["purl"] = "pkg:generic/x@1"
    report("another component's purl", bool(compare(path, doc, d)[0]))
    d = copy.deepcopy(doc)
    d["components"] = [c for c in d["components"] if c["bom-ref"] != others[-1]["bom-ref"]]
    report("removed component", bool(compare(path, doc, d)[0]))
    d = copy.deepcopy(doc)
    dep = next(x for x in d["dependencies"] if x.get("ref") == others[0]["bom-ref"])
    dep.setdefault("dependsOn", []).append(others[1]["bom-ref"])
    report("added edge", bool(compare(path, doc, d)[0]))
    for p in CITES_BUILD:
        base = json.loads(git("show", f"{BASE}:{p}"))
        report(f"positive check on the base ({p.split('/')[-1]})", bool(positive(p, base, base)))
    p = f"{CF}/gradle_options/none.cdx.json"
    base = json.loads(git("show", f"{BASE}:{p}"))
    d = copy.deepcopy(base)
    d["metadata"]["component"]["purl"] = "pkg:generic/waybill-fixture-app"
    report("a changed subject", any("subject" in x for x in positive(p, base, d)))
    # The rewrite must not hide a difference: an unrewritten base differs.
    p = f"{CF}/gradle_options/resolve.cdx.json"
    if p in changed_files():
        raw = json.loads(git("show", f"{BASE}:{p}"))
        report("an unrewritten subprocess-tier base", bool(compare(p, raw, json.load(open(p)))[0]))
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(controls() if "--controls" in sys.argv else main())
