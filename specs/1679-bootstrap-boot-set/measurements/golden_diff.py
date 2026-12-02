#!/usr/bin/env python3
"""Spec 1679 T014: regenerated goldens against T001's predictions.

    python3 -I -B golden_diff.py --before <committed public_corpus dir> \
        --after <regenerated public_corpus dir> --predictions predictions.json

Stdlib only. For each closure target in the predictions it checks the
CycloneDX golden:
- the components added are exactly the predicted purls, each with C218 =
  the predicted label, tier `build`, `scope: excluded`, C203
  `bootstrap-compiler`, and C247 with no `absent`;
- every component present before is unchanged (as JSON);
- each added component's `dependsOn` is the predicted edge set, and no
  present component's `dependsOn` changes;
- document properties are unchanged except C190, which must equal the
  prediction;
- compositions: the Hackage group's `assemblies` and the `dependencies`
  composition each grow by exactly the added refs.

For SPDX 2.3 and SPDX 3 it checks that the package purls gained are exactly
the added ones, and that none are lost.

Every other target's three files must be byte-identical. Prints mismatches
(an observed change no prediction covers) and misses (a predicted change
that did not happen); exits 1 if either is non-zero.
"""

import argparse
import json
import os
import sys

C218 = "waybill:boot-library-compiler"
C203 = "waybill:scope-classification-source"
C247 = "waybill:boot-library-dependencies"
C190 = "waybill:graph-completeness-reason"
TIER = "waybill:sbom-tier"


def walk(cs):
    for c in cs:
        yield c
        yield from walk(c.get("components", []))


def props(x):
    return {p["name"]: p["value"] for p in x.get("properties", [])}


def comps(doc):
    return {c["bom-ref"]: c for c in walk(doc.get("components", [])) if "bom-ref" in c}


def deps(doc):
    return {d["ref"]: sorted(d.get("dependsOn", [])) for d in doc.get("dependencies", [])}


def spdx23_purls(doc):
    out = set()
    for p in doc.get("packages", []):
        for r in p.get("externalRefs", []):
            if r.get("referenceType") == "purl":
                out.add(r["referenceLocator"])
    return out


def spdx3_purls(doc):
    return {e["software_packageUrl"] for e in doc.get("@graph", []) if "software_packageUrl" in e}


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--before", required=True)
    ap.add_argument("--after", required=True)
    ap.add_argument("--predictions", required=True)
    a = ap.parse_args()
    pred = json.load(open(a.predictions, encoding="utf-8"))["targets"]
    mismatches = misses = 0

    def bad(kind, msg):
        nonlocal mismatches, misses
        if kind == "MISS":
            misses += 1
        else:
            mismatches += 1
        print(f"  {kind}: {msg}")

    for target in sorted(os.listdir(a.after)):
        if not os.path.isdir(os.path.join(a.after, target)):
            continue
        if target not in pred:
            for f in ("cdx.json", "spdx-2.3.json", "spdx-3.json"):
                b, r = os.path.join(a.before, target, f), os.path.join(a.after, target, f)
                if os.path.isfile(b) and open(b, "rb").read() != open(r, "rb").read():
                    print(f"## {target}/{f}")
                    bad("MISMATCH", "changed; no prediction covers this target")
            continue
        p = pred[target]
        print(f"## {target}")
        b = json.load(open(os.path.join(a.before, target, "cdx.json"), encoding="utf-8"))
        r = json.load(open(os.path.join(a.after, target, "cdx.json"), encoding="utf-8"))
        cb, cr = comps(b), comps(r)
        want = {x["purl"]: x for x in p["added"]}
        added = set(cr) - set(cb)
        for ref in sorted(added - set(want)):
            bad("MISMATCH", f"unpredicted component {ref}")
        for ref in sorted(set(want) - added):
            bad("MISS", f"predicted component not added: {ref}")
        for ref in sorted(set(cb) - set(cr)):
            bad("MISMATCH", f"component removed: {ref}")
        for ref in sorted(set(cb) & set(cr)):
            if cb[ref] != cr[ref]:
                bad("MISMATCH", f"present component changed: {ref}")
        for ref in sorted(added & set(want)):
            c, pr, w = cr[ref], props(cr[ref]), want[ref]
            got = (pr.get(C218), pr.get(TIER), c.get("scope"), pr.get(C203))
            exp = (w["label"], "build", "excluded", "bootstrap-compiler")
            if got != exp:
                bad("MISMATCH", f"{ref}: (C218, tier, scope, C203) {got} != {exp}")
            c247 = json.loads(pr.get(C247) or "{}")
            if "absent" in c247 or "source" not in c247:
                bad("MISMATCH", f"{ref}: C247 {c247}")
        db, dr = deps(b), deps(r)
        for ref in sorted(set(db) & set(dr)):
            if db[ref] != dr[ref]:
                bad("MISMATCH", f"present component's dependsOn changed: {ref}")
        for ref in sorted(set(want) & set(dr)):
            if dr[ref] != sorted(want[ref]["edges"]):
                bad("MISMATCH", f"{ref}: dependsOn {dr[ref]} != predicted {sorted(want[ref]['edges'])}")
        for ref in sorted(set(want) - set(dr)):
            if ref in cr:
                bad("MISS", f"{ref}: no dependencies entry")
        pb, pr_ = props(b.get("metadata", {})), props(r.get("metadata", {}))
        for name in sorted(set(pb) | set(pr_)):
            if pb.get(name) == pr_.get(name):
                continue
            if name == C190:
                if pr_.get(name) != p["c190_after"]:
                    bad("MISMATCH", f"C190 {pr_.get(name)!r} != predicted {p['c190_after']!r}")
            else:
                bad("MISMATCH", f"document property changed: {name}")
        if pb.get(C190) == pr_.get(C190) and p["c190_before"] != p["c190_after"]:
            bad("MISS", "C190 did not change")
        hb = [c for c in b.get("compositions", []) if any(x.startswith("pkg:hackage/") for x in c.get("assemblies", []))]
        hr = [c for c in r.get("compositions", []) if any(x.startswith("pkg:hackage/") for x in c.get("assemblies", []))]
        if hb and hr:
            grew = set(hr[0]["assemblies"]) - set(hb[0]["assemblies"])
            lost = set(hb[0]["assemblies"]) - set(hr[0]["assemblies"])
            if grew != set(want) or lost or hb[0].get("aggregate") != hr[0].get("aggregate"):
                bad("MISMATCH", f"Hackage composition: grew {len(grew)}, lost {len(lost)}, aggregate {hb[0].get('aggregate')} -> {hr[0].get('aggregate')}")
        dcb = [c for c in b.get("compositions", []) if c.get("dependencies")]
        dcr = [c for c in r.get("compositions", []) if c.get("dependencies")]
        if dcb and dcr and set(dcr[0]["dependencies"]) - set(dcb[0]["dependencies"]) != set(want):
            bad("MISMATCH", "dependencies composition did not grow by exactly the added refs")
        others_b = [c for c in b.get("compositions", []) if c not in hb + dcb]
        others_r = [c for c in r.get("compositions", []) if c not in hr + dcr]
        if others_b != others_r:
            bad("MISMATCH", "another composition changed")
        for f, reader in (("spdx-2.3.json", spdx23_purls), ("spdx-3.json", spdx3_purls)):
            sb = reader(json.load(open(os.path.join(a.before, target, f), encoding="utf-8")))
            sr = reader(json.load(open(os.path.join(a.after, target, f), encoding="utf-8")))
            if sr - sb != set(want) or sb - sr:
                bad("MISMATCH", f"{f}: gained {len(sr - sb)} purls (predicted {len(want)}), lost {len(sb - sr)}")
        print(f"  added {len(added)}, predicted {len(want)}")
    print(f"\nTOTAL mismatches: {mismatches}; misses: {misses}")
    sys.exit(1 if mismatches or misses else 0)


if __name__ == "__main__":
    main()
