"""Probe: identify each licence file in an installed tree against the SPDX
licence texts the `spdx` crate ships (feature `text`).

Rule tried: normalise (lowercase, words only), drop lines that hold a
copyright statement, then require the file's word sequence to CONTAIN the
licence text's word sequence (minus its own copyright/placeholder lines),
or the reverse within a small slack. Reports per file: exact-contain match,
best token-set Dice score, and the title line.
Usage: python3 -I -B probe.py <spdx crate dir> <tree root>
"""
import os, re, sys, collections
crate, root = sys.argv[1:3]
WORD = re.compile(r"[a-z0-9]+")
def norm(t):
    keep = [l for l in t.splitlines() if not re.search(r"copyright|\(c\)|©|<year>|all rights reserved", l, re.I)]
    return WORD.findall(" ".join(keep).lower())
texts = {}
for name in os.listdir(f"{crate}/src/text/licenses"):
    raw = open(f"{crate}/src/text/licenses/{name}", encoding="utf-8", errors="replace").read()
    raw = re.sub(r'^r#*"', "", raw); raw = re.sub(r'"#*\s*$', "", raw)
    texts[name] = norm(raw)
sets = {k: set(v) for k, v in texts.items()}
files = []
for dp, dn, fn in os.walk(root):
    for f in fn:
        if re.match(r"(license|copying|notice)", f, re.I) and not os.path.islink(os.path.join(dp, f)):
            files.append(os.path.join(dp, f))
res = collections.Counter()
for f in sorted(files):
    t = open(f, encoding="utf-8", errors="replace").read()
    w = norm(t); s = " ".join(w); ws = set(w)
    contains = sorted(k for k, v in texts.items() if len(v) > 20 and " ".join(v) in s)
    # most specific: longest contained text
    best_contain = max(contains, key=lambda k: len(texts[k])) if contains else None
    dice = max(((2 * len(ws & sets[k]) / (len(ws) + len(sets[k])), k) for k in sets if sets[k]), default=(0, None))
    title = next((l.strip() for l in t.splitlines() if l.strip()), "")[:50]
    spdx_hdr = re.search(r"SPDX-License-Identifier:\s*([^\s*]+)", t)
    kind = best_contain or (f"~{dice[1]} {dice[0]:.2f}")
    res["contain" if best_contain else ("dice>=0.9" if dice[0] >= 0.9 else "none")] += 1
    print(f"{os.path.relpath(f, root)[:58]:58s} | {kind:34s} | hdr={spdx_hdr.group(1) if spdx_hdr else '-':10s} | {title}")
print(res)
