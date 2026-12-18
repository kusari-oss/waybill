#!/usr/bin/env python3
"""Spec 1977 (research R3): the SHA-256 of each known licence's normalised
body, as waybill embeds it. Run against SPDX license-list-data's `text/`
directory at the tag the plan names (v3.27.0); the output is the table in
`licence_files/known.rs`. Uses licence_match.py's normalisation and body
phrases, so the two cannot drift.

Usage: python3 -I -B licence_bodies.py <spdx-text-dir>
"""
import hashlib
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import licence_match as m  # noqa: E402

refdir = sys.argv[1]
for lid, (start, end) in m.BODIES.items():
    t = m.norm(open(os.path.join(refdir, lid + ".txt"), encoding="utf-8").read())
    _, b, _ = m.body(t, start, end)
    print(f"{lid}\t{len(b)}\t{hashlib.sha256(b.encode()).hexdigest()}")
