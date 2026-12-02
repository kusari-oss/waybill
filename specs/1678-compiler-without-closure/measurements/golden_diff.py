#!/usr/bin/env python3
"""Spec 1678 T043: regenerated goldens against probe-before.md's predictions.

    python3 -I -B golden_diff.py --before <committed public_corpus dir> \
        --after <regenerated public_corpus dir> --predictions probe-before.md

For each target with a CycloneDX golden on both sides, it lists the changes
at the level the probe predicts:
- a Hackage component's purl, C151, C170, C218, tier or scope;
- an added or removed component;
- C219 at document scope;
- any other document-scope property that changed (by name).

Each component change is matched against a predicted line. The report
lists:
- changes no prediction covers (mismatches);
- predictions that did not happen (misses);
- byte-identical targets.

Relationship and edge changes are counted, not matched: renaming a
component's purl moves the edges that point at it.
"""

import argparse
import json
import os
import re
import sys

C151 = "waybill:unresolved-reason"
C170 = "waybill:haskell-version-unresolved-reason"
C218 = "waybill:boot-library-compiler"
C219 = "waybill:ghc-boot-libraries"
TIER = "waybill:sbom-tier"


def walk(cs):
    for c in cs:
        yield c
        yield from walk(c.get("components", []))


def props(c):
    return {p["name"]: p["value"] for p in c.get("properties", [])}


def hackage(doc):
    out = {}
    for c in walk(doc.get("components", [])):
        purl = c.get("purl", "")
        if not purl.startswith("pkg:hackage/"):
            continue
        key = purl.split("@")[0].split("?")[0]
        p = props(c)
        out.setdefault(key, []).append({
            "purl": purl, "c151": p.get(C151), "c170": p.get(C170), "c218": p.get(C218),
            "tier": p.get(TIER), "scope": c.get("scope"),
        })
    return out


def doc_props(doc):
    return {p["name"]: p["value"] for p in doc.get("metadata", {}).get("properties", [])}


def strip_volatile(doc):
    d = json.loads(json.dumps(doc))
    d.pop("serialNumber", None)
    d.get("metadata", {}).pop("timestamp", None)
    return d


def predictions(path):
    preds = {}
    text = open(path, encoding="utf-8").read()
    sec = text.split("## Predicted golden changes", 1)[1].split("## Inputs", 1)[0]
    for line in sec.splitlines():
        m = re.match(r"^- ([a-z0-9-]+): (.*)$", line)
        if m:
            preds.setdefault(m.group(1), []).append(m.group(2))
    return preds


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--before", required=True)
    ap.add_argument("--after", required=True)
    ap.add_argument("--predictions", required=True)
    a = ap.parse_args()
    preds = predictions(a.predictions)
    mismatches = misses = 0
    for target in sorted(preds):
        bp = os.path.join(a.before, target, "cdx.json")
        ap_ = os.path.join(a.after, target, "cdx.json")
        if not (os.path.isfile(bp) and os.path.isfile(ap_)):
            print(f"## {target}: MISSING golden ({'before' if not os.path.isfile(bp) else 'after'})")
            mismatches += 1
            continue
        b, r = json.load(open(bp)), json.load(open(ap_))
        identical = strip_volatile(b) == strip_volatile(r)
        print(f"## {target}: {'byte-identical (volatile fields masked)' if identical else 'changed'}")
        want = preds[target]
        if identical:
            if any(w not in ("unchanged", "unchanged (FR-010)") for w in want):
                print(f"  MISS: predicted changes but none happened: {want}")
                misses += 1
            continue
        if want in (["unchanged"], ["unchanged (FR-010)"]):
            print("  MISMATCH: predicted unchanged")
            mismatches += 1
        hb, hr = hackage(b), hackage(r)
        seen_preds = set()
        for key in sorted(set(hb) | set(hr)):
            before, after = hb.get(key, []), hr.get(key, [])
            if before == after:
                continue
            if len(before) == 1 and len(after) == 1:
                x, y = before[0], after[0]
                changed = {k: (x[k], y[k]) for k in x if x[k] != y[k]}
                # Which predicted line covers it?
                hit = [w for w in want if w.startswith(x["purl"] + " ")]
                verdict = "ok" if hit else "UNPREDICTED"
                if hit:
                    seen_preds.update(hit)
                    w = hit[0]
                    if "-> @" in w:
                        v = w.split("-> @", 1)[1].split(",", 1)[0]
                        if y["purl"] != f"{x['purl']}@{v}" or y["tier"] != "source" or not y["c218"] or y["c151"] or y["c170"]:
                            verdict = "WRONG-VALUE"
                    elif "C151 ->" in w:
                        expect = w.split("C151 -> ", 1)[1].strip("'")
                        if y["c151"] != expect or set(changed) - {"c151"}:
                            verdict = "WRONG-VALUE"
                    elif "stays versionless" in w:
                        if y["c170"] != "compiler-supplied" or "@" in y["purl"]:
                            verdict = "WRONG-VALUE"
                if verdict != "ok":
                    mismatches += 1
                print(f"  {verdict}: {key}: {changed}")
            else:
                mismatches += 1
                print(f"  UNPREDICTED: {key}: {len(before)} -> {len(after)} components")
        for w in want:
            if w.startswith("pkg:") and w not in seen_preds:
                print(f"  MISS: {w}")
                misses += 1
        dpb, dpr = doc_props(b), doc_props(r)
        for name in sorted(set(dpb) | set(dpr)):
            if dpb.get(name) == dpr.get(name):
                continue
            if name == C219:
                pred = [w for w in want if w.startswith("C219 added ")]
                got = dpr.get(C219)
                exp = pred[0].split("C219 added ", 1)[1] if pred else None
                ok = exp is not None and dpb.get(C219) is None and json.loads(got) == json.loads(exp)
                if not ok:
                    mismatches += 1
                print(f"  {'ok' if ok else 'C219-MISMATCH'}: C219 {got}" + ("" if ok else f" (predicted {exp})"))
                if pred:
                    seen_preds.add(pred[0])
            else:
                print(f"  doc property changed (explain): {name}: {dpb.get(name)!r} -> {dpr.get(name)!r}")
        for w in want:
            if w.startswith("C219 added") and w not in seen_preds:
                print(f"  MISS: {w}")
                misses += 1
        db = {d["ref"]: sorted(d.get("dependsOn", [])) for d in b.get("dependencies", [])}
        dr = {d["ref"]: sorted(d.get("dependsOn", [])) for d in r.get("dependencies", [])}
        print(f"  dependency entries: {len(db)} -> {len(dr)}; changed refs: {sum(1 for k in set(db) | set(dr) if db.get(k) != dr.get(k))}")
    print(f"\nTOTAL mismatches: {mismatches}; misses: {misses}")
    sys.exit(1 if mismatches or misses else 0)


if __name__ == "__main__":
    main()
