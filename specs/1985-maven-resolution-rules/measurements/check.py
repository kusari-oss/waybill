#!/usr/bin/env python3
"""Spec 1985 (T003): committed documents change only as predicted.

    check.py [--controls]

Run from the repository root with `python3 -I -B`. Every committed JSON file
under waybill-cli/tests/fixtures that differs from the base commit must be a
predicted file (MASK), and in it only the predicted components may differ.

Predictions (T003, `census.sh` and `census-diff.py`): base against head over
the 33 committed trees that hold a pom.xml, plus what each story's full-suite
census finds. MASK starts empty; each baseline is added with its explanation,
or its cause is fixed.

Positive checks, on every changed CycloneDX document:
- no JAR is both a pkg:maven component's file and a pkg:generic component (FR-011);
- no C151 carries spec 1982's text naming a local repository (FR-013).

`--controls` damages copies (another component's purl, a removed component, an
added edge, a JAR listed twice, the old C151 text) and each must be reported.

Adapted from specs 1982-1984's check.py (masking, the relationship rule).
"""
import copy
import json
import re
import subprocess
import sys

BASE = "2bf84329e"
FIX = "waybill-cli/tests/fixtures"

# Predicted files: path -> purl prefixes masked (added as the suite finds them).
MASK = {}
# US6 checkpoint (FR-011, research R8): the Maven reader claims the JARs it
# identifies, so the binary tier no longer lists each as a `pkg:generic` file
# too; the archive counts (`archives-not-opened`, `cpe-coverage`) and the
# completeness reason follow. Maven now produces claims, so when a producer it
# reads is lost or deselected, the readers of Maven's claims record Maven as
# degraded (`cataloger-failures`, C255) as Maven already recorded its own input.
_JARS = {
    "os_readers_on_trait/database-in-tar": ("pkg:generic/waybill-fixture-free.jar",),
    "os_readers_on_trait/ipk-claims": ("pkg:generic/waybill-fixture-free.jar",),
    "os_readers_on_trait/maven-owned": ("pkg:generic/waybill-fixture-free.jar",),
    "os_readers_on_trait/maven-unowned": ("pkg:generic/waybill-fixture-free.jar", "pkg:generic/waybill-fixture-owned.jar"),
    "os_readers_on_trait/unreadable-dpkg-after": ("pkg:generic/waybill-fixture-free.jar",),
    "subject_and_reach/cellar/none/o": ("pkg:generic/waybill-fixture-cli-1.0.jar", "pkg:generic/waybill-fixture-tool-2.0.jar"),
    "subject_and_reach/image-one-jar/none/o": ("pkg:generic/waybill-fixture-cli-1.0.jar",),
    "subject_and_reach/image-two-jars/none/o": ("pkg:generic/waybill-fixture-cli-1.0.jar", "pkg:generic/waybill-fixture-tool-2.0.jar"),
    "subject_and_reach/target-name/none/o": ("pkg:generic/waybill-fixture-root-2.0.jar",),
}
_RECORDS_ONLY = [
    "binary_tier_cataloger/lost-claimer", "binary_tier_cataloger/lost-claimer-no-binary",
    "binary_tier_cataloger/lost-claimer-no-binary-scan-all",
    "cataloger_pass_hooks/dedup-deselect-ipk_file", "cataloger_pass_hooks/dedup-deselect-opkg",
    "os_readers_on_trait/berkeley-rpm-after", "os_readers_on_trait/unreadable-apk-after",
    "os_readers_on_trait/unreadable-dpkg-alone-after", "os_readers_on_trait/unreadable-dpkg-project-after",
    "os_readers_on_trait/unreadable-dpkg-no-go-after", "os_readers_on_trait/unreadable-opkg-after",
    "os_readers_on_trait/unreadable-rpm-after",
]
for _stem, _prefixes in list(_JARS.items()) + [(s, ()) for s in _RECORDS_ONLY]:
    for _ext in ("cdx", "spdx", "spdx3"):
        MASK[f"{FIX}/{_stem}.{_ext}.json"] = _prefixes
for _fmt, _ext in (("cyclonedx", "cdx"), ("spdx-2.3", "spdx"), ("spdx-3", "spdx3")):
    MASK[f"{FIX}/golden/{_fmt}/rpm.{_ext}.json"] = ()
CONSEQUENCE_FIELDS = {"waybill:cpe-coverage", "waybill:graph-completeness", "waybill:graph-completeness-reason",
                      "waybill:workspaces-detected", "compositions",
                      # US6: the claimed JARs' archive count, and C255's records.
                      "waybill:archives-not-opened", "waybill:cataloger-failures"}
OLD_C151 = "neither in the scan root nor in the local repository"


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
    found = []
    cs = components(new)
    files = lambda c: json.loads(next((p["value"] for p in c.get("properties") or [] if p["name"] == "waybill:source-files"), "[]"))
    maven_files = {f for c in cs if str(c.get("purl", "")).startswith("pkg:maven/") for f in files(c)}
    for c in cs:
        purl = str(c.get("purl", ""))
        if re.match(r"pkg:generic/[^?]*\.(jar|war|ear)(\?|$)", purl) and set(files(c)) & maven_files:
            found.append(f"{purl}: a JAR listed twice")
        for p in c.get("properties") or []:
            if p["name"] == "waybill:unresolved-reason" and OLD_C151 in p["value"]:
                found.append(f"{purl}: spec 1982's C151 text")
    return found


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
    d = copy.deepcopy(doc)
    d["components"][0]["purl"] = "pkg:maven/g/a@1"
    d["components"][0]["properties"] = [{"name": "waybill:source-files", "value": "[\"x/a.jar\"]"}]
    d["components"][1]["purl"] = "pkg:generic/a.jar?file-sha256=00"
    d["components"][1]["properties"] = [{"name": "waybill:source-files", "value": "[\"x/a.jar\"]"}]
    report("a JAR listed twice", bool(positive(path, doc, d)))
    d = copy.deepcopy(doc)
    d["components"][0]["properties"] = [{"name": "waybill:unresolved-reason", "value": "x (the parent POM is " + OLD_C151 + ")"}]
    report("spec 1982's C151 text", bool(positive(path, doc, d)))
    d = copy.deepcopy(doc)
    d["components"][1]["purl"] = "pkg:generic/b.jar?file-sha256=00"
    d["components"][1]["properties"] = [{"name": "waybill:source-files", "value": "[\"x/b.jar\"]"}]
    report("a JAR no Maven component cites is not reported", not positive(path, doc, d))
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(controls() if "--controls" in sys.argv else main())
