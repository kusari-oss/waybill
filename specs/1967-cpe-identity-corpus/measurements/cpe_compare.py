"""Spec 1967 T002: compare every component's CPEs between two sets of CycloneDX documents.

    python3 -I -B specs/1967-cpe-identity-corpus/measurements/cpe_compare.py <base dir> <head dir> \
        [--expect expected_additions.tsv]
    python3 -I -B specs/1967-cpe-identity-corpus/measurements/cpe_compare.py --self-test

Each directory is a downloaded census run (its `census-1963-*/` directories)
or any directory of `*.cdx.json` files; documents pair by path relative to it.
Per document and purl (components nested at any depth), compares:
  - `cpe`;
  - `waybill:cpe-candidates`;
  - every `syft:cpe23` property (the secondary CPEs, #1430);
and, per document, C209 `waybill:cpe-coverage`'s counts.

`--expect` lists predicted additions, one per line: `<document suffix>\t<purl>\t<cpe>`.
A component that gains exactly that primary CPE, where it had none, is
expected; so is the C209 move those additions imply (`unaddressable` down and
`with_candidates` up by the number of expected additions in the document).
Anything else that differs is a finding.

`--self-test` must report two controls: a changed CPE and a removed one.
"""

import copy
import json
import pathlib
import sys


def components(doc):
    out, stack = [], list(doc.get("components", []))
    if doc.get("metadata", {}).get("component"):
        stack.append(doc["metadata"]["component"])
    while stack:
        c = stack.pop()
        stack.extend(c.get("components", []))
        out.append(c)
    return out


def view(doc):
    comps = {}
    for c in components(doc):
        if not c.get("purl"):
            continue
        props = c.get("properties", [])
        cands = [p["value"] for p in props if p.get("name") == "waybill:cpe-candidates"]
        secondary = sorted(p["value"] for p in props if p.get("name") == "syft:cpe23")
        # Several components can share a purl (and even a bom-ref); compare
        # them as a sorted list, so their order in the document does not
        # matter (found on the census's Homebrew Cellar, T031).
        comps.setdefault(c["purl"], []).append((c.get("cpe"), cands[0] if cands else None, secondary))
    for purl in comps:
        comps[purl] = sorted(comps[purl], key=lambda t: json.dumps(t, sort_keys=True))
    cov = [p["value"] for p in doc.get("metadata", {}).get("properties", []) if p.get("name") == "waybill:cpe-coverage"]
    return comps, json.loads(cov[0]) if cov else None


def compare(name, base, head, expected):
    """Findings for one document; `expected` maps purl -> predicted primary CPE."""
    out = []
    (bc, bcov), (hc, hcov) = view(base), view(head)
    added = 0
    for purl in sorted(set(bc) | set(hc)):
        if purl not in bc or purl not in hc:
            continue  # component sets are not this tool's question
        if bc[purl] == hc[purl]:
            continue
        want = expected.get(purl)
        if want and len(bc[purl]) == 1 == len(hc[purl]) and bc[purl][0][0] is None and hc[purl][0][0] == want:
            added += 1
            continue
        out.append(f"{name}: {purl}: {bc[purl]} -> {hc[purl]}")
    for purl, want in expected.items():
        if purl in hc and [t[0] for t in hc[purl]] != [want]:
            out.append(f"{name}: {purl}: expected {want}, got {[t[0] for t in hc[purl]]}")
    if bcov != hcov:
        moved = bcov and hcov and hcov.get("with_candidates", 0) - bcov.get("with_candidates", 0) == added \
            and bcov.get("unaddressable", 0) - hcov.get("unaddressable", 0) == added \
            and {k: v for k, v in bcov.items() if k not in ("with_candidates", "unaddressable")} \
            == {k: v for k, v in hcov.items() if k not in ("with_candidates", "unaddressable")}
        if not moved:
            out.append(f"{name}: C209 {bcov} -> {hcov} (expected additions {added})")
    return out, added


def documents(root):
    root = pathlib.Path(root)
    return {str(p.relative_to(root)): p for p in sorted(root.rglob("*.cdx.json"))}


def self_test():
    doc = {"components": [{"purl": "pkg:generic/zlib@1.3.2", "cpe": "cpe:2.3:a:zlib:zlib:1.3.2:*:*:*:*:*:*:*"},
                          {"purl": "pkg:generic/x@1", "cpe": "cpe:2.3:a:x:x:1:*:*:*:*:*:*:*"}]}
    changed = copy.deepcopy(doc)
    changed["components"][0]["cpe"] = "cpe:2.3:a:other:zlib:1.3.2:*:*:*:*:*:*:*"
    removed = copy.deepcopy(doc)
    del removed["components"][1]["cpe"]
    reordered = copy.deepcopy(doc)
    reordered["components"].reverse()
    found, _ = compare("control", doc, reordered, {})
    print(f"control two components reordered: {'not reported' if not found else 'REPORTED'}")
    ok = not found
    for label, head in (("a changed CPE", changed), ("a removed CPE", removed)):
        found, _ = compare("control", doc, head, {})
        print(f"control {label}: {'reported' if found else 'NOT REPORTED'}")
        ok &= bool(found)
    return ok


def main():
    args = sys.argv[1:]
    if "--self-test" in args:
        return 0 if self_test() else 1
    expect = {}
    if "--expect" in args:
        i = args.index("--expect")
        for line in pathlib.Path(args[i + 1]).read_text().splitlines():
            if line.strip() and not line.startswith("#"):
                suffix, purl, cpe = line.split("\t")
                expect.setdefault(suffix, {})[purl] = cpe
        del args[i:i + 2]
    base, head = documents(args[0]), documents(args[1])
    findings, total = [], 0
    for name in sorted(set(base) & set(head)):
        exp = {p: c for s, m in expect.items() if name.endswith(s) for p, c in m.items()}
        f, added = compare(name, json.loads(base[name].read_text()), json.loads(head[name].read_text()), exp)
        findings += f
        total += added
    for name in sorted(set(base) ^ set(head)):
        findings.append(f"{name}: only on one side")
    for f in findings:
        print(f"FINDING {f}")
    print(f"compared {len(set(base) & set(head))} documents; {total} expected addition(s); {len(findings)} finding(s)")
    return 0 if not findings else 1


if __name__ == "__main__":
    sys.exit(main())
