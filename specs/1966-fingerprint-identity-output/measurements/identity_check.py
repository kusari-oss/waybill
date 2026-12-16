"""Spec 1966 T002: every symbol identification against contracts/output.md.

Run from the waybill repository root:

    python3 -I -B specs/1966-fingerprint-identity-output/measurements/identity_check.py \
        <head census run dir> --base-rows <identity_kinds.py --json of the base run> \
        [--expect-range 'root|purl=vers:generic/...'] ... \
        [--triple CDX SPDX23 SPDX3] ... | --self-test

The base rows (T001) list every component that carried symbol evidence at
the base. A document cannot say which component should carry it except by
that list, so a component that lost its evidence is caught, not skipped.

CycloneDX, for each base row found at the head:
- the identity entry's `concludedValue` is the component's purl;
- its `binary-analysis` method has a value of the contract's form,
  `defines M of the T symbols in the <file> set of pkg:generic/<library>`;
- confidences by kind: symbols-only, entry and method 0.8; manifest-sourced,
  `manifest-analysis` 0.85 first and `binary-analysis` 0.8, or 0.85 when a
  version banner is also among the binary evidence (one method per technique
  at its strongest evidence, FR-002; counted, since a document cannot say
  which); banner, one `binary-analysis` at 0.85;
- the primary technique and `waybill:evidence-kind` equal the base's
  (research R9: no merge winner changes).
Every component: no `waybill:fingerprint-symbols-matched` property; no
`waybill:version-range` on a versioned component; a range only where
`--expect-range` names it, with that value.

`--triple`: one scan's three formats (the SDK's measure-full documents;
census-1963 writes CycloneDX alone). C283 in SPDX 2.3 and 3 equals the
CycloneDX value's counts, and C335 is the same in all three.

`--self-test`: three controls on in-memory documents, each of which must be
reported: a missing value, a C283 property left in CycloneDX, a range on a
versioned component.
"""

import argparse
import json
import pathlib
import re
import sys

# Manifest-sourced components by their binary method's confidence: 0.8,
# symbols only; 0.85, a banner too.
MANIFEST_BINARY = {}

VALUE = re.compile(r"^defines (\d+) of the (\d+) symbols in the (\S+) set of pkg:generic/(\S+)$")


def components(doc):
    out, stack = [], list(doc.get("components", []))
    if "component" in doc.get("metadata", {}):
        stack.append(doc["metadata"]["component"])
    while stack:
        c = stack.pop()
        out.append(c)
        stack.extend(c.get("components", []))
    return out


def props(c):
    return {p["name"]: p["value"] for p in c.get("properties", [])}


def identity(c):
    for e in c.get("evidence", {}).get("identity", []):
        if e.get("field") == "purl":
            return e
    return {}


def symbol_value(c):
    for m in identity(c).get("methods", []):
        if m.get("technique") == "binary-analysis" and "value" in m:
            return m["value"]
    return None


def check_doc(root, doc, base_rows, expect_ranges):
    """Findings for one CycloneDX document."""
    out = []
    by_purl = {c.get("purl", ""): c for c in components(doc)}
    for key, row in base_rows.items():
        r, purl = key.split("|", 1)
        if r != root:
            continue
        c = by_purl.get(purl)
        if c is None:
            out.append(f"{root}: {purl}: missing at the head")
            continue
        e = identity(c)
        v = symbol_value(c)
        if v is None or not VALUE.match(v):
            out.append(f"{root}: {purl}: no binary-analysis value of the contract's form ({v!r})")
        if e.get("concludedValue") != purl:
            out.append(f"{root}: {purl}: concludedValue {e.get('concludedValue')!r}")
        m = [(x.get("technique"), x.get("confidence")) for x in e.get("methods", [])]
        wants = {"symbols": [[("binary-analysis", 0.8)]],
                 "manifest": [[("manifest-analysis", 0.85), ("binary-analysis", 0.8)],
                              [("manifest-analysis", 0.85), ("binary-analysis", 0.85)]],
                 "banner": [[("binary-analysis", 0.85)]]}[row["kind"]]
        if m not in wants:
            out.append(f"{root}: {purl}: methods {m}, want one of {wants}")
        elif row["kind"] == "manifest":
            MANIFEST_BINARY[m[-1][1]] = MANIFEST_BINARY.get(m[-1][1], 0) + 1
        if row["kind"] == "symbols" and e.get("confidence") != 0.8:
            out.append(f"{root}: {purl}: entry confidence {e.get('confidence')}")
        if m and row["methods"] and m[0][0] != row["methods"][0][0]:
            out.append(f"{root}: {purl}: primary technique {m[0][0]}, base {row['methods'][0][0]}")
        if props(c).get("waybill:evidence-kind") != row["evidence_kind"]:
            out.append(f"{root}: {purl}: evidence kind {props(c).get('waybill:evidence-kind')}, base {row['evidence_kind']}")
    for purl, c in by_purl.items():
        p = props(c)
        if "waybill:fingerprint-symbols-matched" in p:
            out.append(f"{root}: {purl}: C283 property in CycloneDX")
        rng = p.get("waybill:version-range")
        want = expect_ranges.get(f"{root}|{purl}")
        if rng is not None:
            value = json.loads(rng).get("range")
            if "@" in purl:
                out.append(f"{root}: {purl}: range {value} on a versioned component")
            elif want is None:
                out.append(f"{root}: {purl}: range {value} not predicted")
            elif value != want:
                out.append(f"{root}: {purl}: range {value}, predicted {want}")
        elif want is not None:
            out.append(f"{root}: {purl}: predicted range {want} missing")
    return out


def spdx23_annotations(doc, field):
    out = {}
    for p in doc.get("packages", []):
        purl = next((r["referenceLocator"] for r in p.get("externalRefs", []) if r.get("referenceType") == "purl"), None)
        for a in p.get("annotations", []):
            try:
                v = json.loads(a.get("comment", ""))
            except ValueError:
                continue
            if v.get("field") == field and purl:
                out[purl] = v.get("value")
    return out


def spdx3_annotations(doc, field):
    purls = {}
    for e in doc.get("@graph", []):
        if e.get("software_packageUrl"):
            purls[e.get("spdxId")] = e["software_packageUrl"]
    out = {}
    for e in doc.get("@graph", []):
        if e.get("type") != "Annotation":
            continue
        try:
            v = json.loads(e.get("statement", ""))
        except ValueError:
            continue
        if v.get("field") == field and e.get("subject") in purls:
            out[purls[e["subject"]]] = v.get("value")
    return out


def check_triple(cdx, s23, s3):
    out = []
    values = {c.get("purl"): symbol_value(c) for c in components(cdx) if symbol_value(c)}
    ranges = {c.get("purl"): props(c).get("waybill:version-range") for c in components(cdx) if props(c).get("waybill:version-range")}
    for name, doc, read in (("spdx-2.3", s23, spdx23_annotations), ("spdx-3", s3, spdx3_annotations)):
        c283 = read(doc, "waybill:fingerprint-symbols-matched")
        for purl, v in values.items():
            m = VALUE.match(v)
            want = f"{m.group(1)}/{m.group(2)}" if m else None
            if c283.get(purl) != want:
                out.append(f"{name}: {purl}: C283 {c283.get(purl)!r}, CycloneDX value says {want!r}")
        r = read(doc, "waybill:version-range")
        for purl, v in ranges.items():
            if json.dumps(r.get(purl), sort_keys=True) != json.dumps(json.loads(v), sort_keys=True) and r.get(purl) != v:
                out.append(f"{name}: {purl}: C335 differs from CycloneDX")
    return out


def self_test():
    base = {"t|pkg:generic/waybill-fixture": {"kind": "symbols", "methods": [["binary-analysis", 0.85]],
                                               "evidence_kind": "symbol-fingerprint", "c283": "10/10"}}

    def comp(value=True, c283=False, purl="pkg:generic/waybill-fixture", rng=False):
        m = {"technique": "binary-analysis", "confidence": 0.8}
        if value:
            m["value"] = "defines 10 of the 10 symbols in the libz set of pkg:generic/zlib"
        p = [{"name": "waybill:evidence-kind", "value": "symbol-fingerprint"}]
        if c283:
            p.append({"name": "waybill:fingerprint-symbols-matched", "value": "10/10"})
        if rng:
            p.append({"name": "waybill:version-range", "value": json.dumps({"range": "vers:generic/<3.0.0", "evidence": "x"})})
        return {"purl": purl, "properties": p,
                "evidence": {"identity": [{"field": "purl", "confidence": 0.8, "concludedValue": purl, "methods": [m]}]}}

    good = check_doc("t", {"components": [comp()]}, base, {})
    assert good == [], good
    controls = {
        "a missing value": check_doc("t", {"components": [comp(value=False)]}, base, {}),
        "a C283 property left in CycloneDX": check_doc("t", {"components": [comp(c283=True)]}, base, {}),
        "a range on a versioned component": check_doc(
            "t", {"components": [comp(), comp(purl="pkg:generic/openssl@3.5.10", rng=True)]}, base, {}),
    }
    ok = True
    for name, findings in controls.items():
        print(f"control {name}: {'reported' if findings else 'NOT REPORTED'}")
        ok &= bool(findings)
    return 0 if ok else 1


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("run", nargs="?")
    ap.add_argument("--base-rows")
    ap.add_argument("--expect-range", action="append", default=[])
    ap.add_argument("--triple", nargs=3, action="append", default=[])
    ap.add_argument("--self-test", action="store_true")
    a = ap.parse_args()
    if a.self_test:
        return self_test()
    expect = dict(x.split("=", 1) for x in a.expect_range)
    findings = []
    if a.run:
        base = json.loads(pathlib.Path(a.base_rows).read_text())
        seen = 0
        for f in sorted(pathlib.Path(a.run).rglob("waybill-*.cdx.json")):
            root = f.name[len("waybill-"):-len(".cdx.json")]
            findings += check_doc(root, json.loads(f.read_text()), base, expect)
            seen += 1
        print(f"checked {seen} documents against {len(base)} base rows")
    for cdx, s23, s3 in a.triple:
        load = lambda p: json.loads(pathlib.Path(p).read_text())
        findings += check_triple(load(cdx), load(s23), load(s3))
    if MANIFEST_BINARY:
        print(f"manifest-sourced components by binary-analysis confidence: {dict(sorted(MANIFEST_BINARY.items()))}")
    for x in findings:
        print(f"  FINDING {x}")
    print(f"{len(findings)} finding(s)")
    return 1 if findings else 0


if __name__ == "__main__":
    sys.exit(main())
