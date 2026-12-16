"""Spec 1963 T013: print every schema fact output_audit.md quotes.

Run from the repository root:
    python3 -I -B specs/1963-fingerprint-record-model/measurements/output_audit.py

Reads the vendored schemas under waybill-cli/tests/fixtures/schemas/ and the
committed golden output_audit.md cites. Nothing is fetched.
"""

import json
import re

S = "waybill-cli/tests/fixtures/schemas/"


def cdx(version):
    d = json.load(open(f"{S}cyclonedx-{version}.json"))["definitions"]
    print(f"## CycloneDX {version}")
    print("identity:", d["componentEvidence"]["properties"]["identity"]["description"])
    ci = d["componentIdentityEvidence"]["properties"]
    for k in ("field", "confidence", "concludedValue", "tools"):
        print(f"{k}:", ci[k].get("description"))
    m = ci["methods"]["items"]["properties"]
    print("methods.technique:", m["technique"]["enum"])
    for k in ("confidence", "value"):
        print(f"methods.{k}:", m[k]["description"])


def spdx23():
    s = json.load(open(f"{S}spdx-2.3.json"))
    er = s["properties"]["packages"]["items"]["properties"]["externalRefs"]["items"]["properties"]
    print("## SPDX 2.3")
    print("externalRefs fields:", sorted(er))
    print("referenceCategory:", er["referenceCategory"]["enum"])
    print("'confidence' occurrences:", json.dumps(s).lower().count("confidence"))


def spdx301():
    s = json.load(open(f"{S}spdx-3.0.1.json"))
    defs = s["$defs"]

    def props(name):
        out = set()

        def walk(x):
            if isinstance(x, dict):
                if isinstance(x.get("properties"), dict):
                    out.update(k for k in x["properties"] if k not in ("@id", "type", "spdxId"))
                for v in x.values():
                    walk(v)
            elif isinstance(x, list):
                for v in x:
                    walk(v)

        walk(defs.get(name, {}))
        return sorted(out)

    txt = json.dumps(s)
    print("## SPDX 3.0.1")
    for n in ("ExternalIdentifier_props", "Annotation_props", "software_Package_props", "Element_props"):
        print(n, props(n))
    for key in ("ExternalIdentifierType", "AnnotationType", "RelationshipType"):
        vals = sorted(set(re.findall(r"%s/([A-Za-z0-9]+)" % key, txt)))
        print(key, len(vals), vals if len(vals) < 20 else "(%d values)" % len(vals))
    print("'confidence' occurrences:", txt.lower().count("confidence"))


def golden():
    f = "waybill-cli/tests/fixtures/version_string_boundary/b1-golden/cdx.json"
    d = json.load(open(f))
    for c in d["components"]:
        if c.get("purl") == "pkg:generic/expat@2.7.5":
            print("## today's identity evidence,", f)
            print(json.dumps(c["evidence"]["identity"]))


def techniques():
    """The technique on identity[0] of every file-level component (#2000)."""
    import collections
    import glob
    counts, docs = collections.Counter(), 0

    def walk(cs):
        for x in cs:
            yield x
            yield from walk(x.get("components", []))

    for f in sorted(glob.glob("waybill-cli/tests/fixtures/**/*.json", recursive=True)):
        try:
            d = json.load(open(f))
        except (ValueError, UnicodeDecodeError):
            continue
        if not isinstance(d, dict) or d.get("bomFormat") != "CycloneDX":
            continue
        hit = False
        for comp in walk(d.get("components", [])):
            if "file-sha256=" in comp.get("purl", ""):
                for ident in (comp.get("evidence") or {}).get("identity", [])[:1]:
                    for m in ident.get("methods", []):
                        counts[m.get("technique")] += 1
                        hit = True
        docs += hit
    print("## file-level components' identity technique in committed CycloneDX documents")
    print(f"documents: {docs}; techniques: {dict(counts)}")


cdx("1.6")
cdx("1.7")
spdx23()
spdx301()
golden()
techniques()
