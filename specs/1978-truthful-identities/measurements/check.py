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
component's supplier, another component's purl, a removed component) and
expects each to be reported.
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


def git(*args):
    return subprocess.run(["git", *args], capture_output=True, text=True, check=True).stdout


def masked_ids(doc):
    ids = set()

    def masked(purl):
        return isinstance(purl, str) and purl.startswith(MASKED_PURLS)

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


def compare(base, new):
    ids = masked_ids(base) | masked_ids(new)
    a, b = strip(base, ids), strip(new, ids)
    if a == b:
        return []
    return [f"differs outside the predicted components (masked ids: {sorted(ids)})"]


def changed_files():
    out = git("diff", "--name-only", BASE, "--", "waybill-cli/tests/fixtures")
    return [p for p in out.split() if p.endswith(".json")]


def main():
    bad = 0
    files = changed_files()
    for path in files:
        if path not in PREDICTED:
            print(f"UNPREDICTED {path}")
            bad += 1
            continue
        base = json.loads(git("show", f"{BASE}:{path}"))
        new = json.load(open(path))
        problems = compare(base, new)
        if problems:
            bad += 1
            print(f"FAIL {path}: " + "; ".join(problems))
        else:
            print(f"ok   {path}")
    missing = sorted(PREDICTED - set(files))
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
        found = bool(compare(doc, d))
        print(f"control {name}: {'reported' if found else 'MISSED'}")
        ok &= found
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(controls() if "--controls" in sys.argv else main())
