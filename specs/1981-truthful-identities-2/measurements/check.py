#!/usr/bin/env python3
"""Spec 1981 (T003): committed documents change only as research R8 predicts.

    check.py [--controls]

Run from the repository root with `python3 -I -B`. Every committed JSON file
under waybill-cli/tests/fixtures that differs from the base commit must be a
predicted file, and in it only the predicted change may differ:

- MASK files: the predicted components are removed from both versions with
  every reference to them (bom-refs, SPDX IDs, relationships, dependency
  lists), and the rest must be equal. Document rows that follow from them
  (C209, C105, compositions) are compared separately and printed.
- SUBST files: the base, with each predicted text replaced, must equal the
  new file exactly.

example-django's CycloneDX golden also gets the positive check the masking
hides: its 12 unpinned requirements are no longer emitted unversioned, and
each of the 13 locked twins cites requirements.txt.

example-python was added after the local corpus diff (corpus-local.md): its
two range requirements, already merged on main, cite requirements.txt and
are depended on by the root, as its `==` requirements already were.

`--controls` damages copies of predicted files (another component's purl, a
removed unpredicted component, a second reason text changed) and expects each
to be reported.
"""
import copy
import json
import re
import subprocess
import sys

BASE = "37f369eb0"
FIX = "waybill-cli/tests/fixtures"
FORMATS = ("cdx.json", "spdx-2.3.json", "spdx-3.json")

OLD_REASON = "no version specifier in requirements.txt; no uv.lock / poetry.lock fallback"
NEW_REASON = "no version specifier in requirements.txt, and no lockfile in the scan pins it"

# Research M6: example-django's requirements.txt, names normalised; all 13 are
# locked in lockfiles/python-default.lock, 12 are unpinned.
DJANGO_NAMES = ("ansicolors", "django", "django-debug-toolbar", "django-stubs", "gunicorn", "mypy", "protobuf",
                "pytest", "pytest-django", "requests", "setuptools", "translate", "types-requests")
DJANGO_MASK = tuple(f"pkg:pypi/{n}" for n in DJANGO_NAMES)

MASK = {f"{FIX}/public_corpus/pants-example-django/{f}": DJANGO_MASK for f in FORMATS}
# corpus-local.md: example-python's two range requirements.
PYTHON_NAMES = ("setuptools", "types-setuptools")
MASK.update({f"{FIX}/public_corpus/pants-example-python/{f}": tuple(f"pkg:pypi/{n}" for n in PYTHON_NAMES)
             for f in FORMATS})
MASK.update({f"{FIX}/declared_url_credentials/ctl-golden/{f}": ("pkg:generic/waybill-fixture-git", "pkg:pypi/waybill-fixture-git")
             for f in FORMATS})
SUBST = {f"{FIX}/public_corpus/haskell-language-server/{f}": [(OLD_REASON, NEW_REASON)] for f in FORMATS}
SUBST.update({f"{FIX}/wildcard_pins_note_os/{f}": [(OLD_REASON, NEW_REASON)]
              for f in ("pins.cdx.json", "pins.spdx.json", "pins.spdx3.json")})
SUBST[f"{FIX}/cataloger_documents/pip.json"] = [(OLD_REASON, NEW_REASON)]
CONSEQUENCE_FIELDS = {"waybill:cpe-coverage", "waybill:graph-completeness", "waybill:graph-completeness-reason", "compositions"}


def git(*args):
    return subprocess.run(["git", *args], capture_output=True, text=True, check=True).stdout


def masked_ids(doc, prefixes):
    ids = set()

    def masked(purl):
        if not isinstance(purl, str):
            return False
        # A prefix masks `pkg:pypi/<name>` itself and `pkg:pypi/<name>@…` or
        # `?…`, never a longer name (`django` must not mask `django-stubs`).
        return any(purl == p or purl.startswith((p + "@", p + "?")) for p in prefixes)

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


LIFECYCLE_NOTE = re.compile(r"Observed lifecycle phases: [^.]*\.")


def consequences(doc):
    """Pull the consequence rows out of a document; return them separately.

    The document's lifecycle phases follow the tiers of the components left:
    when the masked components were its only design-tier ones (example-django),
    `design` leaves CycloneDX `metadata.lifecycles`, SPDX 3 `software_sbomType`
    and the SPDX 3 document comment. Found on the regenerated goldens."""
    taken = {}
    if isinstance(doc.get("metadata"), dict) and "lifecycles" in doc["metadata"]:
        taken["lifecycles"] = [lc.get("phase") for lc in doc["metadata"].pop("lifecycles")]
    for e in doc.get("@graph") or []:
        if "software_sbomType" in e:
            taken["software_sbomType"] = e.pop("software_sbomType")
        if isinstance(e.get("comment"), str) and LIFECYCLE_NOTE.search(e["comment"]):
            taken["lifecycle note"] = LIFECYCLE_NOTE.search(e["comment"]).group(0)
            e["comment"] = LIFECYCLE_NOTE.sub("", e["comment"])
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


def compare_subst(base_text, new_text, substs):
    for old, new in substs:
        if new_text.count(new) == 0:
            return [f"the new text {new!r} is missing"]
        base_text = base_text.replace(old, new)
    return [] if json.loads(base_text) == json.loads(new_text) else ["differs beyond the predicted text"]


def django_positive(new):
    """12 unversioned requirement components gone; 13 locked twins cite
    requirements.txt, and the root depends on each (close-out: a lock edge
    between two requirements had taken 3 off the root)."""
    problems = []
    comps = {c.get("purl"): c for c in new.get("components") or []}
    root = (new.get("metadata") or {}).get("component", {}).get("bom-ref")
    root_deps = next((d.get("dependsOn") or [] for d in new.get("dependencies") or [] if d.get("ref") == root), [])
    for n in DJANGO_NAMES:
        if f"pkg:pypi/{n}" in comps:
            problems.append(f"{n} still emitted unversioned")
        twins = [c for p, c in comps.items() if isinstance(p, str) and p.startswith(f"pkg:pypi/{n}@")]
        if len(twins) != 1:
            problems.append(f"{n}: {len(twins)} locked components")
            continue
        files = next((p["value"] for p in twins[0].get("properties") or [] if p["name"] == "waybill:source-files"), "")
        if "requirements.txt" not in files:
            problems.append(f"{n}: does not cite requirements.txt ({files})")
        if twins[0].get("bom-ref") not in root_deps:
            problems.append(f"{n}: the root does not depend on it")
    return problems


def python_positive(new):
    """Each range requirement is one locked component citing requirements.txt, and the root depends on it."""
    problems = []
    comps = {c.get("purl"): c for c in new.get("components") or []}
    root = (new.get("metadata") or {}).get("component", {}).get("bom-ref")
    root_deps = next((d.get("dependsOn") or [] for d in new.get("dependencies") or [] if d.get("ref") == root), [])
    for n in PYTHON_NAMES:
        twins = [c for p, c in comps.items() if isinstance(p, str) and p.startswith(f"pkg:pypi/{n}@")]
        if len(twins) != 1:
            problems.append(f"{n}: {len(twins)} locked components")
            continue
        files = next((p["value"] for p in twins[0].get("properties") or [] if p["name"] == "waybill:source-files"), "")
        if "requirements.txt" not in files:
            problems.append(f"{n}: does not cite requirements.txt ({files})")
        if twins[0].get("bom-ref") not in root_deps:
            problems.append(f"{n}: the root does not depend on it")
    return problems


def changed_files():
    out = git("diff", "--name-only", "--diff-filter=M", BASE, "--", FIX)
    return [p for p in out.split() if p.endswith(".json")]


def main():
    bad = 0
    files = changed_files()
    for path in files:
        base_text = git("show", f"{BASE}:{path}")
        new_text = open(path).read()
        notes = []
        if path in SUBST:
            problems = compare_subst(base_text, new_text, SUBST[path])
        elif path in MASK:
            problems, notes = compare_masked(json.loads(base_text), json.loads(new_text), MASK[path])
            if path.endswith("pants-example-django/cdx.json"):
                problems += django_positive(json.loads(new_text))
            if path.endswith("pants-example-python/cdx.json"):
                problems += python_positive(json.loads(new_text))
        else:
            print(f"UNPREDICTED {path}")
            bad += 1
            continue
        print(f"{'FAIL' if problems else 'ok  '} {path}{': ' + '; '.join(problems) if problems else ''}")
        for n in notes:
            print(f"       consequence {n}")
        bad += bool(problems)
    missing = sorted((set(MASK) | set(SUBST)) - set(files))
    for path in missing:
        print(f"NOT CHANGED (predicted) {path}")
    print(f"# {len(files)} changed files, {bad} with unpredicted differences, {len(missing)} predicted but unchanged",
          file=sys.stderr)
    return 1 if bad or missing else 0


def controls():
    ok = True
    path = f"{FIX}/public_corpus/pants-example-django/cdx.json"
    doc = json.loads(git("show", f"{BASE}:{path}"))
    others = [c for c in doc["components"] if not any((c.get("purl") or "").startswith(p) for p in DJANGO_MASK)]
    d = copy.deepcopy(doc)
    next(c for c in d["components"] if c["bom-ref"] == others[1]["bom-ref"])["purl"] = "pkg:generic/x@1"
    found = bool(compare_masked(doc, d, DJANGO_MASK)[0])
    print(f"control another purl: {'reported' if found else 'MISSED'}")
    ok &= found
    d = copy.deepcopy(doc)
    d["components"] = [c for c in d["components"] if c["bom-ref"] != others[-1]["bom-ref"]]
    found = bool(compare_masked(doc, d, DJANGO_MASK)[0])
    print(f"control removed component: {'reported' if found else 'MISSED'}")
    ok &= found
    found = bool(django_positive(doc))
    print(f"control django positive check on the base: {'reported' if found else 'MISSED'}")
    ok &= found
    found = bool(python_positive(json.loads(git("show", f"{BASE}:{FIX}/public_corpus/pants-example-python/cdx.json"))))
    print(f"control python positive check on the base: {'reported' if found else 'MISSED'}")
    ok &= found
    path = f"{FIX}/public_corpus/haskell-language-server/cdx.json"
    text = git("show", f"{BASE}:{path}")
    damaged = text.replace(OLD_REASON, NEW_REASON).replace('"waybill:sbom-tier"', '"waybill:sbom-tierx"', 1)
    found = bool(compare_subst(text, damaged, SUBST[path]))
    print(f"control a second change beside the reason: {'reported' if found else 'MISSED'}")
    ok &= found
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(controls() if "--controls" in sys.argv else main())
