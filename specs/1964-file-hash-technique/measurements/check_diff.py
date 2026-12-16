"""Spec 1964 T003: the committed documents changed only where predicted.

Run from the repository root:
    python3 -I -B specs/1964-file-hash-technique/measurements/check_diff.py [--self-test] [--skip-dir NAME ...]

Compares the base (predicted.json's `base`, read with `git archive`) with the
working copy, for every file under waybill-cli/tests/fixtures that either
changed (`git diff --name-only <base>`, tracked files) or is predicted to:
- each predicted component's predicted fields hold the new values:
  CycloneDX `evidence.identity[0]` confidence 1.0, `methods[0]` technique
  `hash-comparison`, confidence 1.0; SPDX 2.3 and SPDX 3 D1 value
  `{"confidence": 1.0, "technique": "hash-match"}`;
- with those fields masked in both versions, the documents are equal;
- the set of changed files equals the predicted set.
Exits 0 only when every check holds, and prints every mismatch.

`--skip-dir` leaves a fixture directory out (public_corpus, until CI
refreshes it). `--self-test` builds the correct change for one predicted
CycloneDX document in memory, checks it passes, then runs three controls on
it, each of which must be reported. A component id can occur more than once
in a document (a nested copy under each container); every copy is checked.
"""

import copy
import io
import json
import pathlib
import subprocess
import sys
import tarfile

M = pathlib.Path("specs/1964-file-hash-technique/measurements")
FIX = "waybill-cli/tests/fixtures"
MASK = "<masked-1964>"
NEW_CDX = ("hash-comparison", 1.0)
NEW_D1 = {"confidence": 1.0, "technique": "hash-match"}


def walk(cs):
    for c in cs:
        yield c
        yield from walk(c.get("components", []))


def d1(comment):
    try:
        v = json.loads(comment)
        return v if v.get("field") == "evidence.identity" else None
    except (ValueError, AttributeError):
        return None


def mask(doc, fmt, ids):
    """Mask the predicted fields of `ids` in `doc`; return every copy's values."""
    doc = copy.deepcopy(doc)
    seen = {}
    if fmt == "cdx":
        for c in walk(doc.get("components", [])):
            if c.get("purl") in ids:
                ident = c["evidence"]["identity"][0]
                m = ident["methods"][0]
                seen.setdefault(c["purl"], []).append((m.get("technique"), ident.get("confidence"), m.get("confidence")))
                ident["confidence"] = m["technique"] = m["confidence"] = MASK
    elif fmt == "spdx23":
        for p in doc.get("packages", []):
            if p.get("SPDXID") in ids:
                for a in p.get("annotations", []):
                    v = d1(a.get("comment", ""))
                    if v is not None:
                        seen.setdefault(p["SPDXID"], []).append(v["value"])
                        v["value"] = MASK
                        a["comment"] = json.dumps(v, sort_keys=True)
    elif fmt == "spdx3":
        for e in doc.get("@graph", []):
            if isinstance(e, dict) and e.get("type") == "Annotation" and e.get("subject") in ids:
                v = d1(e.get("statement", ""))
                if v is not None:
                    seen.setdefault(e["subject"], []).append(v["value"])
                    v["value"] = MASK
                    e["statement"] = json.dumps(v, sort_keys=True)
    return doc, seen


def check_file(path, base_doc, new_doc, pred):
    """Mismatch messages for one file."""
    out = []
    if pred is None:
        if base_doc != new_doc:
            out.append(f"{path}: changed but not predicted")
        return out
    fmt, ids = pred["format"], set(pred["components"])
    mb, _ = mask(base_doc, fmt, ids)
    mn, seen = mask(new_doc, fmt, ids)
    missing = ids - set(seen)
    if missing:
        out.append(f"{path}: predicted components missing: {sorted(missing)[:3]}")
    for cid, vals in sorted(seen.items()):
        for val in vals:
            if fmt == "cdx":
                if val != (NEW_CDX[0], NEW_CDX[1], NEW_CDX[1]):
                    out.append(f"{path}: {cid}: {val} is not hash-comparison at 1.0")
            elif val != NEW_D1:
                out.append(f"{path}: {cid}: {val} is not {NEW_D1}")
    if mb != mn:
        out.append(f"{path}: differs outside the predicted fields")
    return out


def base_files(base):
    data = subprocess.run(["git", "archive", "--format=tar", base, FIX], capture_output=True, check=True).stdout
    with tarfile.open(fileobj=io.BytesIO(data)) as t:
        return {m.name: t.extractfile(m).read() for m in t.getmembers() if m.isfile() and m.name.endswith(".json")}


def run(root, base_raw, predicted, skip):
    changed = set(subprocess.run(["git", "diff", "--name-only", predicted["base"], "--", FIX],
                                 capture_output=True, text=True, check=True).stdout.split())
    files = {p for p in changed | set(predicted["files"]) if p.endswith(".json")}
    files = {p for p in files if p.split("/")[3] not in skip}
    problems, checked = [], 0
    for path in sorted(files):
        f = root / path
        if not f.exists() or path not in base_raw:
            problems.append(f"{path}: added or removed")
            continue
        checked += 1
        problems += check_file(path, json.loads(base_raw[path]), json.loads(f.read_text()), predicted["files"].get(path))
    return problems, checked


def self_test(base_raw, predicted):
    """Three controls on documents built from the base by applying the
    prediction; each must be reported."""
    def applied(path):
        doc = json.loads(base_raw[path])
        pred = predicted["files"][path]
        ids = set(pred["components"])
        if pred["format"] == "cdx":
            for c in walk(doc["components"]):
                if c.get("purl") in ids:
                    i = c["evidence"]["identity"][0]
                    i["confidence"] = 1.0
                    i["methods"][0].update(technique="hash-comparison", confidence=1.0)
        return doc
    cdx = next(p for p, v in sorted(predicted["files"].items()) if v["format"] == "cdx")
    pred = predicted["files"][cdx]
    good = applied(cdx)
    ok = check_file(cdx, json.loads(base_raw[cdx]), good, pred)
    assert ok == [], ok  # the correct change passes
    # 1. A non-predicted field changed.
    bad = copy.deepcopy(good)
    next(walk(bad["components"]))["name"] += "-changed"
    r1 = check_file(cdx, json.loads(base_raw[cdx]), bad, pred)
    # 2. A predicted component left at the old technique.
    bad2 = copy.deepcopy(good)
    for c in walk(bad2["components"]):
        if c.get("purl") == pred["components"][0]:
            c["evidence"]["identity"][0]["methods"][0]["technique"] = "manifest-analysis"
    r2 = check_file(cdx, json.loads(base_raw[cdx]), bad2, pred)
    # 3. An unpredicted file changed.
    other = next(p for p in sorted(base_raw) if p not in predicted["files"] and p.endswith(".json"))
    od = json.loads(base_raw[other])
    od2 = {"changed": True} if not isinstance(od, dict) else dict(od, **{"waybill-1964-control": 1})
    r3 = check_file(other, od, od2, None)
    for name, r in (("non-predicted field", r1), ("old technique left", r2), ("unpredicted file", r3)):
        print(f"control {name}: {'reported' if r else 'NOT REPORTED'}: {r[:1]}")
    return all((r1, r2, r3))


def main():
    args = sys.argv[1:]
    skip = {args[i + 1] for i, a in enumerate(args) if a == "--skip-dir"}
    predicted = json.loads((M / "predicted.json").read_text())
    base_raw = base_files(predicted["base"])
    if "--self-test" in args:
        return 0 if self_test(base_raw, predicted) else 1
    problems, checked = run(pathlib.Path("."), base_raw, predicted, skip)
    for p in problems:
        print(p)
    print(f"checked {checked} files; {len(problems)} mismatches; skipped dirs: {sorted(skip)}")
    return 0 if not problems else 1


if __name__ == "__main__":
    sys.exit(main())
