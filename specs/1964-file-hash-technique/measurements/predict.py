"""Spec 1964 T002: predict which committed documents change, and where.

Run from the repository root:
    python3 -I -B specs/1964-file-hash-technique/measurements/predict.py [BASE]

BASE defaults to 03e7381b, the branch point. Reads every JSON file under
waybill-cli/tests/fixtures at BASE (`git archive`, so the working copy does
not matter) and writes measurements/predicted.json:
  {path: {"format": "cdx"|"spdx23"|"spdx3", "components": [<id>, ...]}}
for every document holding a component predicted to change:
- CycloneDX: a component (nested ones included) whose `purl` contains
  `file-sha256=`; its `evidence.identity[0]` confidence and `methods[0]`
  technique and confidence change;
- SPDX 2.3: a package with a `file-sha256` package URL in `externalRefs`; its
  `evidence.identity` annotation's value changes;
- SPDX 3: a `software_Package` with a `file-sha256` `software_packageUrl`; the
  `evidence.identity` Annotation whose subject it is changes.
A component id is its purl (CycloneDX), SPDXID (2.3) or spdxId (3).

Known answers it must reproduce on BASE (research R4): CycloneDX 381
components in 160 documents; SPDX 2.3 and SPDX 3 376 packages in 157
documents each. It also explains the gap by fixture directory. (R4 first said
382 in 161: that count globbed the working tree and included a gitignored
failed-test output, `pkg_alias_binding/image-baz.cdx.actual.json`.)
"""

import collections
import io
import json
import pathlib
import subprocess
import sys
import tarfile

M = pathlib.Path("specs/1964-file-hash-technique/measurements")
FIX = "waybill-cli/tests/fixtures"


def walk(cs):
    for c in cs:
        yield c
        yield from walk(c.get("components", []))


def is_d1(comment):
    try:
        return json.loads(comment).get("field") == "evidence.identity"
    except (ValueError, AttributeError):
        return False


def predict(doc):
    """(format, [component ids]) for a parsed document, or None."""
    if not isinstance(doc, dict):
        return None
    if doc.get("bomFormat") == "CycloneDX":
        ids = [c["purl"] for c in walk(doc.get("components", []))
               if "file-sha256=" in c.get("purl", "") and (c.get("evidence") or {}).get("identity")]
        return ("cdx", ids) if ids else None
    if doc.get("spdxVersion") == "SPDX-2.3":
        ids = [p["SPDXID"] for p in doc.get("packages", [])
               if any("file-sha256=" in r.get("referenceLocator", "") for r in p.get("externalRefs", []))
               and any(is_d1(a.get("comment", "")) for a in p.get("annotations", []))]
        return ("spdx23", ids) if ids else None
    if isinstance(doc.get("@graph"), list):
        g = doc["@graph"]
        by_id = {e.get("spdxId"): e for e in g if isinstance(e, dict)}
        ids = sorted({e["subject"] for e in g
                      if isinstance(e, dict) and e.get("type") == "Annotation" and is_d1(e.get("statement", ""))
                      and "file-sha256=" in by_id.get(e.get("subject"), {}).get("software_packageUrl", "")})
        return ("spdx3", ids) if ids else None
    return None


def base_files(base):
    data = subprocess.run(["git", "archive", "--format=tar", base, FIX], capture_output=True, check=True).stdout
    out = {}
    with tarfile.open(fileobj=io.BytesIO(data)) as t:
        for m in t.getmembers():
            if m.isfile() and m.name.endswith(".json"):
                out[m.name] = t.extractfile(m).read()
    return out


def main():
    base = sys.argv[1] if len(sys.argv) > 1 else "03e7381b"
    predicted, counts, by_dir = {}, collections.Counter(), collections.defaultdict(collections.Counter)
    for path, raw in sorted(base_files(base).items()):
        try:
            doc = json.loads(raw)
        except ValueError:
            continue
        p = predict(doc)
        if not p:
            continue
        fmt, ids = p
        predicted[path] = {"format": fmt, "components": ids}
        counts[(fmt, "documents")] += 1
        counts[(fmt, "components")] += len(ids)
        d = path.split("/")[3]
        by_dir[d][fmt] += 1
    (M / "predicted.json").write_text(json.dumps({"base": base, "files": predicted}, indent=1, sort_keys=True) + "\n")
    for fmt in ("cdx", "spdx23", "spdx3"):
        print(f"{fmt}: {counts[(fmt, 'components')]} components in {counts[(fmt, 'documents')]} documents")
    uneven = {d: dict(c) for d, c in sorted(by_dir.items()) if len({c.get(f, 0) for f in ("cdx", "spdx23", "spdx3")}) > 1}
    print("directories whose documents differ in number by format:", json.dumps(uneven, indent=1))
    # Known answers (research R4), measured on 03e7381b.
    if base.startswith("03e7381b"):
        assert (counts[("cdx", "components")], counts[("cdx", "documents")]) == (381, 160), counts
        assert (counts[("spdx23", "components")], counts[("spdx23", "documents")]) == (376, 157), counts
        assert (counts[("spdx3", "components")], counts[("spdx3", "documents")]) == (376, 157), counts
    return 0


if __name__ == "__main__":
    sys.exit(main())
