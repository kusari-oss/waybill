#!/usr/bin/env python3
"""Spec 1977 (research R3): how many real repositories' root licence files
an exact-text rule identifies, and why the rest are not identified.

The rule measured here ("body match"):
- both texts are lowercased; quote and dash variants become one character,
  `https://` becomes `http://`, and every run of whitespace becomes one space
  (the SPDX matching guidelines treat all of these as equivalent);
- each licence's body runs from a fixed start phrase to a fixed end phrase,
  taken from the SPDX reference text; the candidate's body must equal the
  reference's;
- every line before the body is blank, a copyright notice (it contains
  "copyright", "(c)", the copyright sign or "all rights reserved") or a
  title (at most 80 characters, containing "licen");
- nothing follows the body, except, for Apache-2.0, its "APPENDIX: How to
  apply" section.

Usage: python3 -I -B licence_match.py <spdx-text-dir> <file> [...]
"""
import os
import re
import sys

BODIES = {
    "Apache-2.0": ("apache license version 2.0, january 2004", "end of terms and conditions"),
    "MIT": ("permission is hereby granted, free of charge,", "or other dealings in the software."),
    "BSD-2-Clause": ("redistribution and use in source and binary forms", "even if advised of the possibility of such damage."),
    "BSD-3-Clause": ("redistribution and use in source and binary forms", "even if advised of the possibility of such damage."),
    "ISC": ("permission to use, copy, modify, and", "performance of this software."),
    "MPL-2.0": ("mozilla public license version 2.0", "defined by the mozilla public license, v. 2.0."),
}
NOTICE = re.compile(r"copyright|\(c\)|©|all rights reserved", re.I)
QUOTES = str.maketrans({c: '"' for c in "'`‘’‚‛“”„″"})
DASHES = str.maketrans({c: "-" for c in "‐‑‒–—―−"})


def norm(text):
    t = text.lower().translate(QUOTES).translate(DASHES).replace("https://", "http://")
    return re.sub(r"\s+", " ", t).strip()


def preamble_ok(text, start):
    """Every line before the one the body starts on is blank, a notice or a title."""
    head = " ".join(start.split()[:2])
    for line in text.splitlines():
        n = norm(line)
        if n.startswith(head):
            return True
        if not n or NOTICE.search(line) or (len(n) <= 80 and "licen" in n):
            continue
        return False
    return False


def body(t, start, end):
    i = t.find(start)
    if i < 0:
        return None
    j = t.find(end, i)
    if j < 0:
        return None
    j += len(end)
    return t[:i].strip(), t[i:j], t[j:].strip()


def identify(text, refs):
    t = norm(text)
    hits = []
    for lid, (start, end) in BODIES.items():
        cand = body(t, start, end)
        ref = body(refs[lid], start, end)
        if cand is None or ref is None or cand[1] != ref[1]:
            continue
        if not preamble_ok(text, start):
            continue
        after = cand[2]
        if after and not (lid == "Apache-2.0" and after.startswith("appendix: how to apply")):
            continue
        hits.append(lid)
    return hits


def nearest(text, refs):
    t = norm(text)
    best = None
    for lid, (start, end) in BODIES.items():
        cand = body(t, start, end)
        ref = body(refs[lid], start, end)
        if cand is None or ref is None:
            continue
        a, b = cand[1], ref[1]
        k = next((i for i in range(min(len(a), len(b))) if a[i] != b[i]), min(len(a), len(b)))
        if best is None or k > best[1]:
            best = (lid, k, len(a), len(b), a[max(0, k - 40):k + 60], b[max(0, k - 40):k + 60], cand[2][:80])
    return best


def main():
    refdir, files = sys.argv[1], sys.argv[2:]
    refs = {lid: norm(open(os.path.join(refdir, lid + ".txt"), encoding="utf-8").read()) for lid in BODIES}
    for f in files:
        try:
            text = open(f, encoding="utf-8").read()
        except (UnicodeDecodeError, OSError) as e:
            print(f"UNREAD   {f}: {e.__class__.__name__}")
            continue
        hits = identify(text, refs)
        if len(hits) == 1:
            print(f"MATCH    {hits[0]:13s} {f}")
        elif hits:
            print(f"SEVERAL  {','.join(hits)} {f}")
        else:
            n = nearest(text, refs)
            print(f"NONE     {f}")
            if n:
                print(f"         nearest {n[0]}: body differs at char {n[1]} (file body {n[2]}, reference {n[3]})"
                      f"\n           file: {n[4]!r}\n           ref:  {n[5]!r}\n           after: {n[6]!r}")


if __name__ == "__main__":
    main()
