"""Spec 1712 T012: a changed baseline differs from the base only by SHA-512
entries, and by exactly the predicted number.

Every SHA-512 entry is removed from both documents (CycloneDX `hashes`,
SPDX 2.3 `checksums`, SPDX 3 `verifiedUsing`, wherever they occur); the
rest must be equal, and the difference in removed entries must equal the
prediction for that file.

Usage: python3 -I -B check_sha512_churn.py <base-rev> <predicted.tsv> <file>...
"""
import json, subprocess, sys

def strip(v):
    n = 0
    if isinstance(v, dict):
        for k in ("hashes", "checksums", "verifiedUsing"):
            if isinstance(v.get(k), list):
                keep = [h for h in v[k] if not (isinstance(h, dict) and (h.get("alg") == "SHA-512" or h.get("algorithm") in ("SHA512", "sha512")))]
                n += len(v[k]) - len(keep)
                if keep:
                    v[k] = keep
                else:
                    del v[k]
        for x in list(v.values()):
            n += strip(x)
    elif isinstance(v, list):
        for x in v:
            n += strip(x)
    return n

base, tsv, files = sys.argv[1], sys.argv[2], sys.argv[3:]
pred = {}
for line in open(tsv):
    k, fmt, f = line.split()
    pred[f] = int(k)
bad = 0
for f in files:
    old_text = subprocess.run(["git", "show", f"{base}:{f}"], capture_output=True, text=True).stdout
    try:
        old, new = json.loads(old_text), json.load(open(f))
    except Exception:
        print("FAIL not-json", f); bad += 1; continue
    a, b = strip(old), strip(new)
    gained, same = b - a, old == new
    ok = same and gained == pred.get(f, 0)
    bad += not ok
    print("OK  " if ok else "FAIL", f"gained={gained}", f"predicted={pred.get(f, 0)}", "rest-equal" if same else "REST-DIFFERS", f)
print("files", len(files), "failures", bad)
