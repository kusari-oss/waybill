"""Spec 1956 T002: regenerated documents differ from the base only where predicted.

Compares every committed document under waybill-cli/tests/fixtures with its
version at the base commit, as a whole document, after masking the predicted
fields (predictions.md):
  - CycloneDX: the predicted metadata.properties entries, and `compositions`;
  - SPDX 2.3: the predicted document annotations;
  - SPDX 3: the predicted annotations (and every reference to their ids), and
    the `completeness` of relationships.
Fails when a masked comparison differs, when a predicted document did not
change, or when an unpredicted document changed.

    python3 -I -B specs/1956-no-binary-scan-selection/measurements/check_diff.py <base> [--control]
"""
import copy
import json
import pathlib
import subprocess
import sys

HERE = pathlib.Path(__file__).parent
FIX = "waybill-cli/tests/fixtures/"
MASKED = {
    "waybill:cataloger-failures",
    "waybill:catalogers-selected",
    "waybill:graph-completeness",
    "waybill:graph-completeness-reason",
    "compositions",
}


def field_of(text):
    try:
        v = json.loads(text)
    except (ValueError, TypeError):
        return None
    return v.get("field") if isinstance(v, dict) and v.get("schema") == "waybill-annotation/v1" else None


def scrub_ids(node, ids):
    if isinstance(node, dict):
        return {k: scrub_ids(v, ids) for k, v in node.items()}
    if isinstance(node, list):
        return [scrub_ids(v, ids) for v in node if not (isinstance(v, str) and v in ids)]
    return node


def normalize(doc):
    d = copy.deepcopy(doc)
    if d.get("bomFormat") == "CycloneDX":
        meta = d.get("metadata", {})
        if "properties" in meta:
            meta["properties"] = [p for p in meta["properties"] if p.get("name") not in MASKED]
        d.pop("compositions", None)
    elif "spdxVersion" in d:
        d["annotations"] = [a for a in d.get("annotations", []) if field_of(a.get("comment")) not in MASKED]
    elif "@graph" in d:
        # The dependency claims (spec 1677): `completeness` on any
        # relationship (`Relationship` or `LifecycleScopedRelationship`), and
        # the claim-only `dependsOn` relationships to `NoAssertionElement`.
        # A real edge between packages is still compared.
        dropped = {e.get("spdxId") for e in d["@graph"]
                   if (e.get("type") == "Annotation" and field_of(e.get("statement")) in MASKED)
                   or (e.get("relationshipType") == "dependsOn" and e.get("to") == ["NoAssertionElement"])}
        d["@graph"] = [e for e in d["@graph"] if e.get("spdxId") not in dropped]
        for e in d["@graph"]:
            if "relationshipType" in e:
                e.pop("completeness", None)
        d = scrub_ids(d, dropped)
    return d


def first_difference(a, b, path="$"):
    if type(a) is not type(b):
        return path
    if isinstance(a, dict):
        for k in sorted(set(a) | set(b)):
            if k not in a or k not in b:
                return f"{path}.{k}"
            p = first_difference(a[k], b[k], f"{path}.{k}")
            if p:
                return p
        return None
    if isinstance(a, list):
        if len(a) != len(b):
            return f"{path}[len {len(a)} != {len(b)}]"
        for i, (x, y) in enumerate(zip(a, b)):
            p = first_difference(x, y, f"{path}[{i}]")
            if p:
                return p
        return None
    return None if a == b else path


def git(*args):
    return subprocess.run(["git", *args], capture_output=True, text=True, check=True).stdout


def control(base):
    """The checker must see edits outside the masked fields."""
    path = FIX + "cataloger_selection/baseline-no-binary-scan-all.cdx.json"
    doc = json.loads(git("show", f"{base}:{path}"))
    edits = {
        "a component's property": lambda d: d["components"][0].setdefault("properties", []).append({"name": "waybill:waybill-fixture-x", "value": "1"}),
        "the root": lambda d: d["metadata"]["component"].update({"name": "waybill-fixture-other-root"}),
        "an unpredicted metadata property": lambda d: d["metadata"]["properties"].append({"name": "waybill:waybill-fixture-y", "value": "1"}),
    }
    missed = []
    for what, edit in edits.items():
        changed = copy.deepcopy(doc)
        edit(changed)
        if first_difference(normalize(doc), normalize(changed)) is None:
            missed.append(what)
    # SPDX 3: a real edge's target changing is seen; a claim is masked.
    spdx3 = json.loads(git("show", f"{base}:" + FIX + "cataloger_selection/baseline-no-binary-scan-all.spdx3.json"))
    edges = [e for e in spdx3["@graph"] if e.get("relationshipType") == "dependsOn" and e.get("to") != ["NoAssertionElement"]]
    if edges:
        moved = copy.deepcopy(spdx3)
        for e in moved["@graph"]:
            if e.get("spdxId") == edges[0]["spdxId"]:
                e["to"] = ["urn:waybill-fixture-elsewhere"]
        if first_difference(normalize(spdx3), normalize(moved)) is None:
            missed.append("an SPDX 3 edge's target")
    else:
        missed.append("no SPDX 3 edge to test with")
    masked = copy.deepcopy(doc)
    masked["metadata"]["properties"].append({"name": "waybill:graph-completeness-reason", "value": "x"})
    masked["compositions"] = []
    if first_difference(normalize(doc), normalize(masked)) is not None:
        missed.append("a masked field was compared")
    return missed


def main():
    base = sys.argv[1]
    if "--control" in sys.argv:
        missed = control(base)
        print("control:", "ok" if not missed else f"MISSED {missed}")
        return 1 if missed else 0
    predicted = {l.split("\t")[0] for l in (HERE / "documents.tsv").read_text().splitlines()[1:]}
    changed = {p[len(FIX):] for p in git("diff", "--name-only", base, "--", FIX).split() if p.endswith(".json")}
    problems = []
    for p in sorted(changed - predicted):
        problems.append(f"unpredicted document changed: {p}")
    for p in sorted(predicted - changed):
        problems.append(f"predicted document did not change: {p}")
    for p in sorted(predicted & changed):
        before = json.loads(git("show", f"{base}:{FIX}{p}"))
        after = json.loads((pathlib.Path(FIX) / p).read_text())
        diff = first_difference(normalize(before), normalize(after))
        if diff:
            problems.append(f"{p}: differs outside the predicted fields at {diff}")
    print(f"{len(predicted & changed)} of {len(predicted)} predicted documents changed only in predicted fields"
          if not problems else "\n".join(problems))
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
