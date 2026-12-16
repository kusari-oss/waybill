"""Spec 1966 T001 (research R1): today's symbol identifications, by kind.

Run from the waybill repository root, with a downloaded census-1963 run:

    python3 -I -B specs/1966-fingerprint-identity-output/measurements/identity_kinds.py <run dir> [--json OUT]

For every non-file component carrying `waybill:fingerprint-symbols-matched`
(C283) in each `waybill-<root>.cdx.json`, prints its kind, the CycloneDX
identity entry's methods (technique and confidence, in order), and
`waybill:evidence-kind`. Kinds:
- `symbols`: no version, no installed-library record mechanism;
- `banner`: versioned, no record mechanism (a version string on the file);
- `manifest`: a manifest-sourced component (it carries a source mechanism:
  an installed-library record joined by reconciliation, or a CMake reference
  sharing the package URL), versioned or not.

`--json` writes the per-component rows keyed by (root, purl), the base
T023's `identity_check.py --base` compares joined records against.
"""

import argparse
import collections
import json
import pathlib

def components(doc):
    out, stack = [], list(doc.get("components", []))
    while stack:
        c = stack.pop()
        out.append(c)
        stack.extend(c.get("components", []))
    return out


def props(c):
    return {p["name"]: p["value"] for p in c.get("properties", [])}


def kind(c, p):
    if p.get("waybill:source-mechanism"):
        return "manifest"
    return "banner" if "@" in c.get("purl", "") else "symbols"


def methods(c):
    ids = c.get("evidence", {}).get("identity", [])
    first = ids[0] if ids else {}
    return [(m.get("technique"), m.get("confidence")) for m in first.get("methods", [])]


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("run")
    ap.add_argument("--json")
    a = ap.parse_args()
    rows = {}
    counts = collections.Counter()
    shapes = collections.Counter()
    for f in sorted(pathlib.Path(a.run).rglob("waybill-*.cdx.json")):
        root = f.name[len("waybill-"):-len(".cdx.json")]
        for c in components(json.loads(f.read_text())):
            p = props(c)
            purl = c.get("purl", "")
            if "waybill:fingerprint-symbols-matched" not in p or "file-sha256=" in purl:
                continue
            k = kind(c, p)
            versioned = "@" in purl
            m = methods(c)
            counts[(k, versioned)] += 1
            shapes[(k, tuple(m), p.get("waybill:evidence-kind"))] += 1
            rows[f"{root}|{purl}"] = {"kind": k, "methods": m, "evidence_kind": p.get("waybill:evidence-kind"),
                                      "c283": p["waybill:fingerprint-symbols-matched"]}
    print("components with symbol evidence, by (kind, versioned):")
    for (k, v), n in sorted(counts.items()):
        print(f"  {n:4d}  {k:8s} versioned={v}")
    print(f"  total {sum(counts.values())}")
    print("\nidentity shapes (kind, methods, evidence kind):")
    for (k, m, e), n in sorted(shapes.items(), key=lambda x: (-x[1], str(x[0]))):
        print(f"  {n:4d}  {k:8s} {list(m)} {e}")
    if a.json:
        pathlib.Path(a.json).write_text(json.dumps(rows, indent=1, sort_keys=True) + "\n")


if __name__ == "__main__":
    main()
