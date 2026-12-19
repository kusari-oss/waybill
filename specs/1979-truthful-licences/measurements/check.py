#!/usr/bin/env python3
"""Spec 1979 (T003): committed documents change only as research R9 predicts.

    check.py [--controls]

Run from the repository root with `python3 -I -B`. Every committed JSON file
under waybill-cli/tests/fixtures that differs from the base commit must be a
predicted file. In it, only the licence fields of the predicted root module
may differ:
- CycloneDX: `licenses` and the `waybill:licence-files` property;
- SPDX 2.3: `licenseDeclared`, `licenseInfoFromFiles`, the module's
  `waybill:licence-files` annotation, and `hasExtractedLicensingInfos`
  entries the base lacked;
- SPDX 3: licence elements and the module's licence relationships, and its
  `waybill:licence-files` annotation.
That module must also have gained a declared licence (CycloneDX).

`--controls` damages a copy of a predicted file three ways (another
component's licence, the module's purl, a removed component) and expects each
to be reported.
"""
import copy
import json
import subprocess
import sys

BASE = "a87c95921"
TARGETS = {
    "go-cobra": "pkg:golang/github.com/spf13/cobra@v1.9.1",
    "go-opentelemetry": "pkg:golang/go.opentelemetry.io/otel@trace/v1.47.0-rc.1-139-g55899e389",
    "pants-example-golang": "pkg:golang/github.com/pantsbuild/example-golang@048c22e",
}
FIX = "waybill-cli/tests/fixtures/public_corpus"
PREDICTED = {f"{FIX}/{t}/{f}": purl for t, purl in TARGETS.items() for f in ("cdx.json", "spdx-2.3.json", "spdx-3.json")}
C263 = "waybill:licence-files"


def git(*args):
    return subprocess.run(["git", *args], capture_output=True, text=True, check=True).stdout


def annotation_field(a):
    text = a.get("comment") or a.get("statement") or ""
    try:
        return json.loads(text).get("field")
    except (ValueError, AttributeError):
        return None


def strip_cdx(doc, purl):
    def walk(cs):
        for c in cs or []:
            if c.get("purl") == purl:
                c.pop("licenses", None)
                c["properties"] = [p for p in c.get("properties", []) if p.get("name") != C263]
            walk(c.get("components"))
    walk(doc.get("components"))
    return doc


def strip_spdx23(doc, purl):
    ids = {p["SPDXID"] for p in doc.get("packages", [])
           if any(r.get("referenceLocator") == purl for r in p.get("externalRefs", []))}
    for p in doc.get("packages", []):
        if p["SPDXID"] in ids:
            p.pop("licenseDeclared", None)
            p.pop("licenseInfoFromFiles", None)
            p["annotations"] = [a for a in p.get("annotations", []) if annotation_field(a) != C263]
    doc["annotations"] = [a for a in doc.get("annotations", [])
                          if not (annotation_field(a) == C263 and a.get("spdxElementId") in ids)]
    doc.pop("hasExtractedLicensingInfos", None)
    return doc


def strip_spdx3(doc, purl):
    graph = doc.get("@graph", [])
    ids = {e["spdxId"] for e in graph if e.get("software_packageUrl") == purl}
    keep = []
    for e in graph:
        t = e.get("type", "")
        if t.startswith("simplelicensing_") or t.startswith("expandedlicensing_"):
            continue
        if e.get("relationshipType") in ("hasDeclaredLicense", "hasConcludedLicense") and e.get("from") in ids:
            continue
        if t == "Annotation" and e.get("subject") in ids and annotation_field(e) == C263:
            continue
        keep.append(json.dumps(e, sort_keys=True))
    doc["@graph"] = sorted(keep)
    return doc


def strip(path, doc, purl):
    doc = copy.deepcopy(doc)
    if path.endswith("cdx.json"):
        return strip_cdx(doc, purl)
    if path.endswith("spdx-2.3.json"):
        return strip_spdx23(doc, purl)
    return strip_spdx3(doc, purl)


def gained(path, base, new, purl):
    """The predicted consequence: the module has a licence now."""
    problems = []
    if path.endswith("cdx.json"):
        def find(d):
            def walk(cs):
                for c in cs or []:
                    if c.get("purl") == purl:
                        return c
                    r = walk(c.get("components"))
                    if r:
                        return r
            return walk(d.get("components"))
        b, n = find(base), find(new)
        if n is None:
            problems.append("the module is missing")
        elif not n.get("licenses"):
            problems.append("the module gained no licence")
        if b is not None and b.get("licenses"):
            problems.append("the module had a licence at the base")
    if path.endswith("spdx-2.3.json"):
        old = {e.get("licenseId") for e in base.get("hasExtractedLicensingInfos", [])}
        now = {e.get("licenseId") for e in new.get("hasExtractedLicensingInfos", [])}
        if not old <= now:
            problems.append("a base extracted licence is gone")
    return problems


def compare(path, base, new, purl):
    problems = []
    if strip(path, base, purl) != strip(path, new, purl):
        problems.append("differs outside the module's licence fields")
    return problems + gained(path, base, new, purl)


def changed_files():
    out = git("diff", "--name-only", "--diff-filter=M", BASE, "--", "waybill-cli/tests/fixtures")
    return [p for p in out.split() if p.endswith(".json")]


def main():
    bad = 0
    files = changed_files()
    for path in files:
        if path not in PREDICTED:
            print(f"UNPREDICTED {path}")
            bad += 1
            continue
        problems = compare(path, json.loads(git("show", f"{BASE}:{path}")), json.load(open(path)), PREDICTED[path])
        print(f"{'FAIL' if problems else 'ok  '} {path}{': ' + '; '.join(problems) if problems else ''}")
        bad += bool(problems)
    missing = sorted(set(PREDICTED) - set(files))
    for path in missing:
        print(f"NOT CHANGED (predicted) {path}")
    print(f"# {len(files)} changed files, {bad} with unpredicted differences, {len(missing)} predicted but unchanged",
          file=sys.stderr)
    return 1 if bad or missing else 0


def controls():
    path = f"{FIX}/go-cobra/cdx.json"
    purl = PREDICTED[path]
    base = json.loads(git("show", f"{BASE}:{path}"))
    good = copy.deepcopy(base)
    for c in good["components"]:
        if c.get("purl") == purl:
            c["licenses"] = [{"license": {"id": "Apache-2.0", "acknowledgement": "declared"}}]
    others = [c for c in good["components"] if c.get("purl") != purl]
    damaged = []
    d = copy.deepcopy(good)
    next(c for c in d["components"] if c.get("purl") == others[0]["purl"])["licenses"] = [{"license": {"id": "MIT"}}]
    damaged.append(("another component's licence", d))
    d = copy.deepcopy(good)
    next(c for c in d["components"] if c.get("purl") == purl)["purl"] = purl + "x"
    damaged.append(("the module's purl", d))
    d = copy.deepcopy(good)
    d["components"] = [c for c in d["components"] if c.get("purl") != others[-1]["purl"]]
    damaged.append(("a removed component", d))
    ok = not compare(path, base, good, purl)
    print(f"control undamaged: {'clean' if ok else 'REPORTED'}")
    for name, d in damaged:
        found = bool(compare(path, base, d, purl))
        print(f"control {name}: {'reported' if found else 'MISSED'}")
        ok &= found
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(controls() if "--controls" in sys.argv else main())
