"""Spec 1691 T009: the one-time golden regeneration changed nothing but the
tool version.

Usage: python3 -I -B compare_goldens.py <old dir> <new dir> <old version>

Both directories hold `golden/` and `pkg_alias_binding/` as under
`waybill-cli/tests/fixtures`. For every JSON file present in both:

1. the old version and the placeholder become one token, wherever they
   appear as waybill's version (`waybill-<v>`, `waybill <v>`, or a
   `"version"` beside a waybill name);
2. every identifier that hashes the version is masked: any run of 16 or
   more base32 or hex characters becomes `#`. File content hashes are the
   same on both sides, so masking them hides no difference between the two;
3. arrays are sorted by their serialised elements, because several are
   ordered by those identifiers.

What remains must be equal. A file that differs is printed with its first
differing lines.
"""

import json
import os
import re
import sys

PLACEHOLDER = "0.0.0-placeholder"
HASH = re.compile(r"[A-Z2-7]{16,}|[0-9a-f]{16,}")


def mask_text(s, old):
    for v in (old, PLACEHOLDER):
        s = s.replace("waybill-" + v, "waybill-VER").replace("waybill " + v, "waybill VER")
    return HASH.sub("#", s)


def norm(x, old, parent_names_waybill=False):
    if isinstance(x, dict):
        names_waybill = any(isinstance(v, str) and "waybill" in v.lower() for k, v in x.items() if k in ("name", "vendor", "group"))
        out = {}
        for k, v in x.items():
            if k == "version" and isinstance(v, str) and v in (old, PLACEHOLDER) and names_waybill:
                out[k] = "VER"
            else:
                out[mask_text(k, old)] = norm(v, old)
        return out
    if isinstance(x, list):
        items = [norm(v, old) for v in x]
        return sorted(items, key=lambda v: json.dumps(v, sort_keys=True))
    if isinstance(x, str):
        return mask_text(x, old)
    return x


def files(root):
    out = {}
    for d, _, fs in os.walk(root):
        for f in fs:
            if f.endswith(".json"):
                p = os.path.join(d, f)
                out[os.path.relpath(p, root)] = p
    return out


def main(old_dir, new_dir, old):
    a, b = files(old_dir), files(new_dir)
    only = sorted(set(a) ^ set(b))
    differing, changed_raw = 0, 0
    for rel in sorted(set(a) & set(b)):
        ra, rb = open(a[rel]).read(), open(b[rel]).read()
        if ra != rb:
            changed_raw += 1
        na = json.dumps(norm(json.loads(ra), old), sort_keys=True, indent=1)
        nb = json.dumps(norm(json.loads(rb), old), sort_keys=True, indent=1)
        if na != nb:
            differing += 1
            la, lb = na.splitlines(), nb.splitlines()
            first = next((i for i, (x, y) in enumerate(zip(la, lb)) if x != y), min(len(la), len(lb)))
            print(f"DIFFERS: {rel} at normalised line {first}")
            print("   old:", la[first][:160] if first < len(la) else "<end>")
            print("   new:", lb[first][:160] if first < len(lb) else "<end>")
    print(f"files {len(set(a) & set(b))}, byte-different {changed_raw}, different after normalising {differing}, in one side only {len(only)}")
    return 1 if differing or only else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1], sys.argv[2], sys.argv[3]))
