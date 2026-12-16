"""Spec 1963 T014: the proposed output shapes, built on real waybill documents and validated.

Usage (from the repository root):
    python3 -I -B specs/1963-fingerprint-record-model/measurements/output_shapes.py <base-dir>

<base-dir> holds the three documents `output_shapes.sh` writes: waybill at
this branch scanning a directory with one file, Homebrew's OpenSSL 3.6.5
`libcrypto.3.dylib`. Every shape is that real document, edited only as
design.md section 6 proposes, so whatever validates here validates as a whole
document, not a fragment.

Shapes (design.md section 6):
- narrowed: a fingerprint identified one library and no banner gave a version.
  The library component `pkg:generic/openssl` carries an identity entry with
  the symbols as the method's value, and a `waybill:version-range` row (vers
  syntax): no format has a native field for "version within this range"
  (output_audit.md, and CycloneDX 1.7 `versionRange`, which is for an external
  component's accepted range).
- ambiguous: two candidates remain. The file component keeps its file-level
  identity. CycloneDX: one `evidence.identity[]` entry per candidate (native).
  SPDX 2.3 and 3.0.1: a `waybill:identity-candidates` annotation, no native
  field existing (output_audit.md).

The candidate values in the ambiguous shape are constructed for the shape:
the census found no fork file that the proposed own-symbol sets leave
ambiguous (h1.md). Every count in a method's value is the measured one for this
file (census.md, the `openssl` and `brew-cellar` rows).

Validators: CycloneDX 1.6 and 1.7 and SPDX 2.3 with ajv-cli 5.0.0 (draft-07,
with CycloneDX's referenced schemas resolved as the test suite resolves them:
JSF and cryptography-defs vendored, spdx.schema.json a string stub, per
waybill-cli/tests/common/cdx_schema.rs); SPDX 3.0.1 with spdx3-validate 0.0.5
(milestone 078). Before any shape: the unedited documents must pass (control)
and a deliberately broken one must fail (negative control).

Writes measurements/shapes/*.json and measurements/output_validation.md.
"""

import copy
import json
import pathlib
import subprocess
import sys
import tempfile

M = pathlib.Path("specs/1963-fingerprint-record-model/measurements")
OUT = M / "shapes"
S = pathlib.Path("waybill-cli/tests/fixtures/schemas")
SPDX3_VALIDATE = pathlib.Path(".venv/spdx3-validate/bin/spdx3-validate")
AJV = ["npx", "-y", "-p", "ajv-cli@5.0.0", "-p", "ajv-formats@2.1.1", "ajv", "validate", "--spec=draft7",
       "--strict=false", "-c", "ajv-formats"]

# Measured for this file (census.md section 2/3, h1.md): Homebrew OpenSSL's
# libcrypto defines all 560 of OpenSSL's own symbols and none of the others'.
NARROWED_VALUE = ("defines 560 of the 560 symbols every OpenSSL build defines and no LibreSSL or BoringSSL build "
                  "does; 0 of LibreSSL's 76; 0 of BoringSSL's 542")
RANGE = "vers:generic/>=3.6.0|<3.7.0"
RANGE_VALUE = ("defines 23 of the 23 symbols OpenSSL 3.6 added over 3.5, and no symbol 3.6 does not export")
CONFIDENCE = 0.8
CANDIDATES = [
    ("pkg:generic/openssl", "defines 560 of OpenSSL's 560 own symbols"),
    ("pkg:generic/libressl", "defines 76 of LibreSSL's 76 own symbols"),
]


def walk(cs):
    for c in cs:
        yield c
        yield from walk(c.get("components", []))


def cdx_shapes(base):
    out = {}
    # Narrowed: the library component is identified by symbols, version unknown.
    n = copy.deepcopy(base)
    for c in walk(n["components"]):
        if c.get("name") == "openssl":
            c.pop("version", None)
            c["purl"] = "pkg:generic/openssl"
            c["bom-ref"] = "pkg:generic/openssl"
            c["evidence"]["identity"] = [{
                "field": "purl", "confidence": CONFIDENCE, "concludedValue": "pkg:generic/openssl",
                "methods": [{"technique": "binary-analysis", "confidence": CONFIDENCE, "value": NARROWED_VALUE}],
            }]
            c.setdefault("properties", []).append({"name": "waybill:version-range",
                                                   "value": json.dumps({"range": RANGE, "evidence": RANGE_VALUE})})
            c["properties"] = [p for p in c["properties"] if p["name"] != "waybill:evidence-kind"] + \
                [{"name": "waybill:evidence-kind", "value": "symbol-fingerprint"}]
    for dep in n.get("dependencies", []):
        dep["ref"] = "pkg:generic/openssl" if dep["ref"] == "pkg:generic/openssl@3.6.5" else dep["ref"]
        dep["dependsOn"] = ["pkg:generic/openssl" if r == "pkg:generic/openssl@3.6.5" else r for r in dep.get("dependsOn", [])]
    out["narrowed"] = n
    # Ambiguous: no library component; the file component lists the candidates.
    a = copy.deepcopy(base)

    def drop(cs):
        return [dict(c, components=drop(c.get("components", []))) if c.get("components") else c
                for c in cs if c.get("name") != "openssl"]
    a["components"] = drop(a["components"])
    for c in walk(a["components"]):
        if c.get("name") == "libcrypto.3.dylib":
            c["evidence"]["identity"] += [{
                "field": "purl", "confidence": CONFIDENCE, "concludedValue": purl,
                "methods": [{"technique": "binary-analysis", "confidence": CONFIDENCE, "value": value}],
            } for purl, value in CANDIDATES]
    a["dependencies"] = [dict(d, dependsOn=[r for r in d.get("dependsOn", []) if r != "pkg:generic/openssl@3.6.5"])
                         for d in a.get("dependencies", []) if d["ref"] != "pkg:generic/openssl@3.6.5"]
    out["ambiguous"] = a
    return out


def spdx23_annotation(template, field, value):
    t = copy.deepcopy(template)
    t["comment"] = json.dumps({"schema": "waybill-annotation/v1", "field": field, "value": value}, separators=(",", ":"))
    return t


def spdx23_shapes(base):
    out = {}
    tmpl = next(a for p in base["packages"] for a in p.get("annotations", []))
    n = copy.deepcopy(base)
    for p in n["packages"]:
        if p["name"] == "openssl":
            p.pop("versionInfo", None)
            for r in p.get("externalRefs", []):
                if r["referenceType"] == "purl":
                    r["referenceLocator"] = "pkg:generic/openssl"
            p["externalRefs"] = [r for r in p.get("externalRefs", []) if r["referenceType"] == "purl"]
            p["annotations"] = [a for a in p.get("annotations", []) if "waybill:evidence-kind" not in a["comment"]] + [
                spdx23_annotation(tmpl, "waybill:evidence-kind", "symbol-fingerprint"),
                spdx23_annotation(tmpl, "waybill:version-range", json.dumps({"range": RANGE, "evidence": RANGE_VALUE})),
            ]
    out["narrowed"] = n
    a = copy.deepcopy(base)
    for p in a["packages"]:
        if p["name"].startswith("libcrypto"):
            p.setdefault("annotations", []).append(spdx23_annotation(tmpl, "waybill:identity-candidates", json.dumps(
                [{"purl": purl, "confidence": CONFIDENCE, "evidence": value} for purl, value in CANDIDATES])))
    out["ambiguous"] = a
    return out


def spdx3_shapes(base):
    out = {}
    g = base["@graph"]
    anns = [e for e in g if e.get("type") == "Annotation"]
    tmpl = anns[0]

    def ann(subject, field, value, i):
        t = copy.deepcopy(tmpl)
        t["spdxId"] = f"{tmpl['spdxId'].rsplit('/', 1)[0]}/annotation-1963-{i}"
        t["subject"] = subject
        t["statement"] = json.dumps({"schema": "waybill-annotation/v1", "field": field, "value": value}, separators=(",", ":"))
        return t

    n = copy.deepcopy(base)
    lib = next(e for e in n["@graph"] if e.get("type") == "software_Package" and e.get("name") == "openssl")
    lib.pop("software_packageVersion", None)
    lib["software_packageUrl"] = "pkg:generic/openssl"
    lib["externalIdentifier"] = [x for x in lib.get("externalIdentifier", []) if x.get("externalIdentifierType") == "packageUrl"]
    for x in lib["externalIdentifier"]:
        x["identifier"] = "pkg:generic/openssl"
    n["@graph"].append(ann(lib["spdxId"], "waybill:version-range", json.dumps({"range": RANGE, "evidence": RANGE_VALUE}), 1))
    out["narrowed"] = n
    a = copy.deepcopy(base)
    f = next(e for e in a["@graph"] if e.get("type") in ("software_Package", "software_File") and str(e.get("name", "")).startswith("libcrypto"))
    a["@graph"].append(ann(f["spdxId"], "waybill:identity-candidates", json.dumps(
        [{"purl": purl, "confidence": CONFIDENCE, "evidence": value} for purl, value in CANDIDATES]), 2))
    out["ambiguous"] = a
    return out


def run(argv):
    r = subprocess.run(argv, capture_output=True, text=True)
    lines = (r.stdout + "\n" + r.stderr).strip().splitlines()
    # The verdict line, not a schema warning: ajv prints "<file> valid" or
    # "<file> invalid"; spdx3-validate a check mark or an error message.
    verdict = [l for l in lines if l.endswith(" valid") or l.endswith(" invalid") or "Message:" in l or "✔" in l]
    return r.returncode, (verdict[-1:] or lines[-1:] or [""])


def validate(kind, path, tmp):
    if kind in ("cdx16", "cdx17"):
        schema = S / ("cyclonedx-1.6.json" if kind == "cdx16" else "cyclonedx-1.7.json")
        stub = tmp / "spdx.schema.json"
        stub.write_text(json.dumps({"$id": "http://cyclonedx.org/schema/spdx.schema.json",
                                    "$schema": "http://json-schema.org/draft-07/schema#", "type": "string"}))
        refs = ["-r", str(S / "jsf-0.82.schema.json"), "-r", str(stub)]
        if kind == "cdx17":
            refs += ["-r", str(S / "cryptography-defs.schema.json")]
        return run(AJV + ["-s", str(schema), *refs, "-d", str(path)])
    if kind == "spdx23":
        return run(AJV + ["-s", str(S / "spdx-2.3.json"), "-d", str(path)])
    return run([str(SPDX3_VALIDATE), "--json", str(path)])


def check_counts():
    """The counts in NARROWED_VALUE and RANGE_VALUE, computed for this file from
    the committed data: the learned sets (h1.json), this host's file
    (homebrew_overlap.json) and the 3.6 series' additions (ledgers.json)."""
    learned = {k: set(v) for k, v in json.loads((M / "h1.json").read_text())["learned_crypto_sets"].items()}
    hb = json.loads((M / "homebrew_overlap.json").read_text())
    d = set(next(x for x in hb["files"] if x["path"].endswith("libcrypto.3.dylib"))["defined"])
    got = {k: (len(d & v), len(v)) for k, v in learned.items()}
    assert got == {"openssl": (560, 560), "libressl": (0, 76), "boringssl": (0, 542)}, got
    deltas = json.loads((M / "ledgers.json").read_text())["openssl_minor_deltas"]["libcrypto"]
    added = set(deltas["3.6"]["added"])
    assert len(added) == 23 and len(d & added) == 23, (len(added), len(d & added))


def main():
    check_counts()
    base_dir = pathlib.Path(sys.argv[1])
    cdx = json.loads((base_dir / "base.cdx.json").read_text())
    s23 = json.loads((base_dir / "base.spdx23.json").read_text())
    s3 = json.loads((base_dir / "base.spdx3.json").read_text())
    cdx17 = dict(copy.deepcopy(cdx), specVersion="1.7")
    docs = {("cdx16", "base"): cdx, ("cdx17", "base"): cdx17, ("spdx23", "base"): s23, ("spdx3", "base"): s3}
    for k, v in cdx_shapes(cdx).items():
        docs[("cdx16", k)] = v
        docs[("cdx17", k)] = dict(copy.deepcopy(v), specVersion="1.7")
    for k, v in spdx23_shapes(s23).items():
        docs[("spdx23", k)] = v
    for k, v in spdx3_shapes(s3).items():
        docs[("spdx3", k)] = v
    # Negative controls: one broken document per validator.
    broken = {}
    b = copy.deepcopy(docs[("cdx16", "ambiguous")])
    next(c for c in walk(b["components"]) if c.get("name") == "libcrypto.3.dylib")["evidence"]["identity"][1]["confidence"] = 1.5
    broken["cdx16"] = b
    b = copy.deepcopy(docs[("cdx17", "ambiguous")])
    next(c for c in walk(b["components"]) if c.get("name") == "libcrypto.3.dylib")["evidence"]["identity"][1]["field"] = "candidate"
    broken["cdx17"] = b
    b = copy.deepcopy(docs[("spdx23", "ambiguous")])
    b["packages"][0]["externalRefs"] = [{"referenceCategory": "LIKELY", "referenceLocator": "x", "referenceType": "purl"}]
    broken["spdx23"] = b
    b = copy.deepcopy(docs[("spdx3", "ambiguous")])
    next(e for e in b["@graph"] if e.get("type") == "Annotation")["annotationType"] = "candidate"
    broken["spdx3"] = b

    OUT.mkdir(exist_ok=True)
    rows = []
    with tempfile.TemporaryDirectory() as t:
        tmp = pathlib.Path(t)
        for (kind, shape), doc in sorted(docs.items()):
            p = OUT / f"{kind}-{shape}.json"
            p.write_text(json.dumps(doc, indent=1) + "\n")
            code, last = validate(kind, p, tmp)
            rows.append((kind, shape, "pass" if code == 0 else "FAIL", last[0][:120]))
        for kind, doc in sorted(broken.items()):
            p = tmp / f"{kind}-broken.json"
            p.write_text(json.dumps(doc))
            code, last = validate(kind, p, tmp)
            rows.append((kind, "broken (negative control)", "rejected" if code != 0 else "ACCEPTED",
                         last[0].replace(str(tmp), "<tmp>")[:120]))
    L = ["# Output shape validation (spec 1963 T014)", "",
         "Generated by `output_shapes.py`. Base documents: `output_shapes.sh` (waybill at this branch, one scanned file). "
         "Shapes: `shapes/`. Validators: ajv-cli 5.0.0 with ajv-formats 2.1.1 (draft-07) for CycloneDX and SPDX 2.3; "
         "spdx3-validate 0.0.5 for SPDX 3.0.1.", "",
         "| format | document | result | validator's last line |", "|---|---|---|---|"]
    for kind, shape, res, last in rows:
        L.append(f"| {kind} | {shape} | {res} | `{last}` |")
    (M / "output_validation.md").write_text("\n".join(L) + "\n")
    for r in rows:
        print(*r)
    ok = all(r[2] in ("pass", "rejected") for r in rows)
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
