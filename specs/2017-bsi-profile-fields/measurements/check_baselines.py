"""Spec 2017: a profile baseline may change only by what the spec adds.

Usage: python3 -I -B check_baselines.py <base-commit> <path>...

From the working copy it removes:
- the three `bsi:component:*` properties and C350 (CycloneDX properties, SPDX annotations);
- a version equal to `common::pin_mtimes`'s 2026-01-01T00:00:00Z (CycloneDX `version`, SPDX 2.3 `versionInfo` back to NOASSERTION);
- SPDX 3's `software_additionalPurpose` values `executable`/`archive`/`container`/`firmware` and §8.2's comment.

The result must equal the base document.
"""
import json, subprocess, sys

PINNED = "2026-01-01T00:00:00Z"
BSI = {"bsi:component:executable", "bsi:component:archive", "bsi:component:structured", "waybill:version-derivation"}
PURPOSES = {"executable", "archive", "container", "firmware"}
COMMENT = "software_additionalPurpose field is used to indicate the properties of BSI TR-03183-2"


def undo(v, base):
    if isinstance(v, dict):
        out = {}
        for k, x in v.items():
            b = base.get(k) if isinstance(base, dict) else None
            if k == "properties" and isinstance(x, list):
                x = [p for p in x if p.get("name") not in BSI]
                if not x and b is None:
                    continue
            if k == "annotations" and isinstance(x, list):
                x = [a for a in x if "waybill:version-derivation" not in str(a.get("comment", a.get("statement", "")))]
                if not x and b is None:
                    continue
            if k in ("version", "software_packageVersion") and x == PINNED and (b is None or b == ""):
                if b is None:
                    continue
                x = b
            if k == "versionInfo" and x == PINNED:
                x = "NOASSERTION"
            if k == "software_additionalPurpose" and isinstance(x, list):
                x = [p for p in x if p not in PURPOSES or (isinstance(b, list) and p in b)]
                if not x and b is None:
                    continue
            if k == "comment" and x == COMMENT and b is None:
                continue
            out[k] = undo(x, b)
        return out
    if isinstance(v, list):
        bl = base if isinstance(base, list) else []
        return [undo(x, bl[i] if i < len(bl) else None) for i, x in enumerate(v)]
    return v


fails = 0
base_commit, paths = sys.argv[1], sys.argv[2:]
for p in paths:
    base = json.loads(subprocess.run(["git", "show", f"{base_commit}:{p}"], capture_output=True, text=True, check=True).stdout)
    head = json.load(open(p))
    if "@graph" in head:
        # SPDX 3: annotations are graph elements; drop C350's, then match the
        # rest to the base by spdxId.
        head["@graph"] = [e for e in head["@graph"] if not (e.get("type") == "Annotation" and "waybill:version-derivation" in e.get("statement", ""))]
        by_id = {e.get("spdxId"): e for e in base.get("@graph", [])}
        head["@graph"] = [undo(e, by_id.get(e.get("spdxId"))) for e in head["@graph"]]
        rest = {k: x for k, x in head.items() if k != "@graph"}
        ok = rest == {k: x for k, x in base.items() if k != "@graph"} and head["@graph"] == base["@graph"]
        if not ok:
            fails += 1
            print("FAIL", p)
        continue
    if undo(head, base) != base:
        fails += 1
        print("FAIL", p)
print(f"{len(paths)} baselines, {fails} with an unpredicted change")
sys.exit(1 if fails else 0)
