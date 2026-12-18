#!/usr/bin/env python3
"""Spec 1978 (T004): committed documents change only as research R9 predicts.

    check.py [--controls]

Run from the repository root with `python3 -I -B`. Every committed JSON file
under waybill-cli/tests/fixtures that differs from the base commit must be one
of the predicted files, and in those, only the predicted components may differ:
the pip `waybill-fixture-cred` direct reference and the Dart git
`waybill_fixture_lib` package. Each is removed from both versions with every
reference to it (bom-refs, SPDX IDs, relationships, dependency lists), then the
rest must be equal.

`--controls` damages a copy of a predicted file three ways (another
component's supplier, another component's purl, a removed component), a
composition naming no predicted component, a one-line document's other row,
and a corpus golden's other reference, and expects each to be reported.
"""
import copy
import json
import subprocess
import sys

BASE = "b0999a0da"
PREDICTED = {
    "waybill-cli/tests/fixtures/declared_url_credentials/ctl-golden/cdx.json",
    "waybill-cli/tests/fixtures/declared_url_credentials/ctl-golden/spdx-2.3.json",
    "waybill-cli/tests/fixtures/declared_url_credentials/ctl-golden/spdx-3.json",
}
MASKED_PURLS = ("pkg:pypi/waybill-fixture-cred", "pkg:pub/waybill_fixture_lib")

# Found at the gate (T040): spec 1690's byte-identity baselines write their
# build.gradle with a one-line `dependencies { … }` block, which US3 now
# reads. oneline_block.sh shows the branch's document for that block equals
# the base's for the same block on several lines. Here only the declared
# Maven component and the two document rows the static tier sets may differ.
ONELINE = {
    "waybill-cli/tests/fixtures/catalog_facts/gradle.cdx.json",
    "waybill-cli/tests/fixtures/catalog_facts/merged-archive.cdx.json",
}
ONELINE_PURLS = ("pkg:maven/dev.waybill.fixture/waybill-fixture-lib",)

# Found by the first read-only corpus run (run 50364808870): ogmios's
# package-lock.json takes json-schema-to-typescript from a fork by git, which
# main named as the registry package. The corpus golden is a reduced view in
# which only that package URL changes, so the new golden must equal the base
# once the new URL is replaced by the old.
CORPUS = {
    "waybill-cli/tests/fixtures/public_corpus/hpack-ogmios/cdx.json",
    "waybill-cli/tests/fixtures/public_corpus/hpack-ogmios-no-generated-cabal/cdx.json",
}
CORPUS_OLD = "pkg:npm/json-schema-to-typescript@10.1.5"
CORPUS_NEW = ("pkg:npm/json-schema-to-typescript@10.1.5?vcs_url=git+https://github.com/CardanoSolutions/"
              "json-schema-to-typescript.git%4009cdb4c5d46a7eeae4fbb39b6815ad385b3160eb")
ONELINE_ROWS = {"waybill:gradle-resolution-tier", "waybill:workspaces-detected"}


def git(*args):
    return subprocess.run(["git", *args], capture_output=True, text=True, check=True).stdout


def masked_ids(doc, purls=MASKED_PURLS):
    ids = set()

    def masked(purl):
        return isinstance(purl, str) and purl.startswith(purls)

    def walk_cdx(cs):
        for c in cs or []:
            if masked(c.get("purl")):
                ids.add(c.get("bom-ref"))
            walk_cdx(c.get("components"))

    walk_cdx(doc.get("components"))
    for p in doc.get("packages") or []:
        for r in p.get("externalRefs") or []:
            if r.get("referenceType") == "purl" and masked(r.get("referenceLocator")):
                ids.add(p.get("SPDXID"))
    for e in doc.get("@graph") or []:
        if masked(e.get("software_packageUrl")):
            ids.add(e.get("spdxId"))
    ids.discard(None)
    return ids


def strip(node, ids):
    """Remove every dict naming a masked id, and masked ids from lists."""
    if isinstance(node, list):
        out = []
        for x in node:
            if isinstance(x, str) and x in ids:
                continue
            if isinstance(x, dict) and any(isinstance(v, str) and v in ids for v in x.values()):
                continue
            out.append(strip(x, ids))
        return out
    if isinstance(node, dict):
        return {k: strip(v, ids) for k, v in node.items()}
    return node


# Document rows that follow from the pip component gaining a version (found
# at T036, goldens.md): one more component with CPE candidates (C209), pypi
# no longer named unresolvable (C104's reason), pypi's composition complete.
CONSEQUENCE_FIELDS = {"waybill:cpe-coverage", "waybill:graph-completeness-reason", "compositions"}


def drop_consequences(doc):
    """Remove the three consequence rows, and the compositions they move."""
    if isinstance(doc.get("metadata"), dict):
        props = doc["metadata"].get("properties") or []
        doc["metadata"]["properties"] = [p for p in props if p.get("name") not in CONSEQUENCE_FIELDS]
        doc.pop("compositions", None)

    def keep_annotation(a):
        text = a.get("comment") or a.get("statement") or ""
        try:
            field = json.loads(text).get("field")
        except (ValueError, AttributeError):
            return True
        return field not in CONSEQUENCE_FIELDS

    if "annotations" in doc:
        doc["annotations"] = [a for a in doc["annotations"] if keep_annotation(a)]
    if "@graph" in doc:
        doc["@graph"] = [e for e in doc["@graph"] if e.get("type") != "Annotation" or keep_annotation(e)]
        # SPDX 3 dependency claims carry the composition's completeness;
        # they move with it, so compare them without it.
        for e in doc["@graph"]:
            if e.get("type") in ("Relationship", "LifecycleScopedRelationship"):
                e.pop("completeness", None)
    return doc


def consequences_as_predicted(base, new):
    """The three consequence rows changed exactly as predicted (CycloneDX):
    C209 has one more component with candidates and one fewer addressable
    without a CPE; C104's reason no longer names pypi; and only the
    compositions naming a masked component changed."""
    problems = []
    prop = lambda d, k: next((p["value"] for p in d["metadata"].get("properties", []) if p["name"] == k), None)
    b209, n209 = json.loads(prop(base, "waybill:cpe-coverage")), json.loads(prop(new, "waybill:cpe-coverage"))
    want = dict(b209, with_candidates=b209["with_candidates"] + 1, addressable_without_cpe=b209["addressable_without_cpe"] - 1)
    if n209 != want:
        problems.append(f"C209 {b209} -> {n209}")
    if prop(base, "waybill:graph-completeness-reason").replace(", pypi", "") != prop(new, "waybill:graph-completeness-reason"):
        problems.append("C104 reason changed beyond dropping pypi")
    ids = masked_ids(base) | masked_ids(new)
    names_masked = lambda c: any(r in ids for r in c.get("assemblies", []) + c.get("dependencies", []))
    keep = lambda d: sorted(json.dumps(c, sort_keys=True) for c in d.get("compositions", []) if not names_masked(c))
    if keep(base) != keep(new):
        problems.append("a composition not naming a predicted component changed")
    return problems


def as_multiset(doc):
    """Relationship order follows derived IDs; compare SPDX relationships
    and graph elements as a multiset, without a relationship's own ID."""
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


def compare(base, new, consequences=True):
    ids = masked_ids(base) | masked_ids(new)
    a, b = strip(copy.deepcopy(base), ids), strip(copy.deepcopy(new), ids)
    if consequences:
        a, b = drop_consequences(a), drop_consequences(b)
    a, b = as_multiset(a), as_multiset(b)
    if a == b:
        return []
    return [f"differs outside the predicted components (masked ids: {sorted(ids)})"]


def compare_oneline(base, new):
    """The one-line block documents: equal once the declared component and
    the static tier's two document rows are removed."""
    ids = masked_ids(base, ONELINE_PURLS) | masked_ids(new, ONELINE_PURLS)
    a, b = strip(copy.deepcopy(base), ids), strip(copy.deepcopy(new), ids)
    for d in (a, b):
        d["metadata"]["properties"] = [p for p in d["metadata"].get("properties", []) if p["name"] not in ONELINE_ROWS]
    if not ids:
        return ["the declared component is missing"]
    return [] if a == b else [f"differs outside the declared component and {sorted(ONELINE_ROWS)}"]


def compare_corpus(base_text, new_text):
    if new_text.count(CORPUS_NEW) == 0:
        return ["the fork's package URL is missing"]
    if json.loads(new_text.replace(CORPUS_NEW, CORPUS_OLD)) != json.loads(base_text):
        return ["differs beyond the fork's package URL"]
    return []


def changed_files():
    # Modified files only: files this spec adds (its own fixtures) existed
    # nowhere at the base, so they cannot have changed.
    out = git("diff", "--name-only", "--diff-filter=M", BASE, "--", "waybill-cli/tests/fixtures")
    return [p for p in out.split() if p.endswith(".json")]


def main():
    bad = 0
    files = changed_files()
    for path in files:
        if path in CORPUS:
            problems = compare_corpus(git("show", f"{BASE}:{path}"), open(path).read())
            print(f"{'FAIL' if problems else 'ok  '} {path} (corpus golden){': ' + '; '.join(problems) if problems else ''}")
            bad += bool(problems)
            continue
        if path in ONELINE:
            problems = compare_oneline(json.loads(git("show", f"{BASE}:{path}")), json.load(open(path)))
            print(f"{'FAIL' if problems else 'ok  '} {path} (one-line block){': ' + '; '.join(problems) if problems else ''}")
            bad += bool(problems)
            continue
        if path not in PREDICTED:
            print(f"UNPREDICTED {path}")
            bad += 1
            continue
        base = json.loads(git("show", f"{BASE}:{path}"))
        new = json.load(open(path))
        problems = compare(base, new)
        if path.endswith("cdx.json"):
            problems += consequences_as_predicted(base, new)
        if problems:
            bad += 1
            print(f"FAIL {path}: " + "; ".join(problems))
        else:
            print(f"ok   {path}")
    missing = sorted((PREDICTED | ONELINE | CORPUS) - set(files))
    for path in missing:
        print(f"NOT CHANGED (predicted) {path}")
    print(f"# {len(files)} changed files, {bad} with unpredicted differences, {len(missing)} predicted but unchanged",
          file=sys.stderr)
    return 1 if bad or missing else 0


def controls():
    path = "waybill-cli/tests/fixtures/declared_url_credentials/ctl-golden/cdx.json"
    doc = json.load(open(path))
    others = [c for c in doc["components"] if not (c.get("purl") or "").startswith(MASKED_PURLS)]
    damaged = []
    d = copy.deepcopy(doc)
    next(c for c in d["components"] if c["bom-ref"] == others[0]["bom-ref"])["supplier"] = {"name": "x"}
    damaged.append(("supplier", d))
    d = copy.deepcopy(doc)
    next(c for c in d["components"] if c["bom-ref"] == others[0]["bom-ref"])["purl"] = "pkg:generic/x@1"
    damaged.append(("purl", d))
    d = copy.deepcopy(doc)
    d["components"] = [c for c in d["components"] if c["bom-ref"] != others[-1]["bom-ref"]]
    damaged.append(("removed", d))
    ok = True
    for name, d in damaged:
        found = bool(compare(doc, d, consequences=False))
        print(f"control {name}: {'reported' if found else 'MISSED'}")
        ok &= found
    # A composition that names no predicted component, damaged.
    base = json.loads(git("show", f"{BASE}:{path}"))
    d = copy.deepcopy(doc)
    ids = masked_ids(base) | masked_ids(doc)
    other = next(c for c in d["compositions"] if not any(r in ids for r in c.get("assemblies", []) + c.get("dependencies", [])))
    other["aggregate"] = "unknown" if other.get("aggregate") != "unknown" else "complete"
    found = bool(consequences_as_predicted(base, d))
    print(f"control composition: {'reported' if found else 'MISSED'}")
    ok &= found
    # The one-line documents: another document row changed.
    path = sorted(ONELINE)[0]
    base = json.loads(git("show", f"{BASE}:{path}"))
    d = copy.deepcopy(json.load(open(path)))
    row = next(p for p in d["metadata"]["properties"] if p["name"] not in ONELINE_ROWS)
    row["value"] = row["value"] + "x"
    found = bool(compare_oneline(base, d))
    print(f"control one-line row: {'reported' if found else 'MISSED'}")
    ok &= found
    # A corpus golden: another reference changed as well.
    path = sorted(CORPUS)[0]
    base_text = git("show", f"{BASE}:{path}")
    damaged = base_text.replace(CORPUS_OLD, CORPUS_NEW).replace('"pkg:npm/', '"pkg:npm/x', 1)
    found = bool(compare_corpus(base_text, damaged))
    print(f"control corpus: {'reported' if found else 'MISSED'}")
    ok &= found
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(controls() if "--controls" in sys.argv else main())
