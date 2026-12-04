"""SC-002, SC-003 on every census root (spec 1688, T016).

Usage: python3 -I -B join_roots.py <census.json> <artifact dir> [<census.json> <artifact dir> ...]

Each artifact dir is a `census-defined` job's output with refs given: the
probe's JSON plus `base-<root>.cdx.json` and `branch-<root>.cdx.json`.

A document identifies (library, file) when a component whose purl is
`pkg:generic/<library>` (one of the 7) lists the file among its source files
and either has evidence kind `symbol-fingerprint` (every file counts), or
carries `waybill:fingerprint-symbols-matched` as corroboration of another
identification. A corroboration annotation describes the component, not each
file, so on such a component only files the probe matched on any symbol
count: its other files (CMake text, a library the version string found)
were never fingerprinted.

Per root:
- **Control:** of the probe's any-symbol matches, how many the base (main)
  scan identifies. Matches waybill does not evaluate (for example files a
  package database claims) are reported, not judged.
- **SC-002:** every probe defined-only match the base scan identifies is
  still identified by the branch.
- **SC-003:** every probe import-only match the base scan identifies is no
  longer identified by the branch.
- **Anything else:** identifications outside the probe's matches must be the
  same in base and branch.
"""

import json
import os
import sys

SEVEN = {"openssl", "zlib", "libcurl", "sqlite", "pcre", "pcre2", "gnutls"}


def walk(cs):
    for c in cs or []:
        yield c
        yield from walk(c.get("components"))


def identified(path, probe_any):
    doc = json.load(open(path))
    out = set()
    for c in walk(doc.get("components")):
        purl = c.get("purl") or ""
        if not purl.startswith("pkg:generic/"):
            continue
        lib = purl[len("pkg:generic/"):].split("@")[0].split("?")[0]
        if lib not in SEVEN:
            continue
        p = {x["name"]: x["value"] for x in c.get("properties") or []}
        fingerprint = p.get("waybill:evidence-kind") == "symbol-fingerprint"
        if not fingerprint and "waybill:fingerprint-symbols-matched" not in p:
            continue
        try:
            files = json.loads(p.get("waybill:source-files") or "[]")
        except ValueError:
            files = []
        for f in files if isinstance(files, list) else [files]:
            pair = (lib, f.replace("\\", "/"))
            if fingerprint or pair in probe_any:
                out.add(pair)
    return out


def main(args):
    ok = True
    for census_path, d in zip(args[::2], args[1::2]):
        census = json.load(open(census_path))
        for root in sorted(census["roots"]):
            b, n = os.path.join(d, f"base-{root}.cdx.json"), os.path.join(d, f"branch-{root}.cdx.json")
            if not (os.path.exists(b) and os.path.exists(n)):
                print(f"== {root}: no waybill documents (not scanned)")
                continue
            recs = [r for r in census["records"] if r["root"] == root]
            any_m = {(l, r["path"]) for r in recs for l, v in r.get("existing7", {}).items() if v["any"] >= v["required"]}
            def_m = {(l, r["path"]) for r in recs for l, v in r.get("existing7", {}).items() if v["defined"] >= v["required"]}
            base, branch = identified(b, any_m), identified(n, any_m)
            reach = any_m & base
            kept_expected = def_m & base
            lost_expected = (any_m - def_m) & base
            kept_missing = kept_expected - branch
            lost_remaining = lost_expected & branch
            outside_base, outside_branch = base - any_m, branch - any_m
            print(f"== {root}: probe any {len(any_m)}, defined {len(def_m)}; base identifies {len(reach)} of the probe's matches"
                  f" (not evaluated by waybill: {sorted(any_m - base)})")
            print(f"   SC-002 real copies kept: {len(kept_expected - kept_missing)} of {len(kept_expected)}; missing {sorted(kept_missing)}")
            print(f"   SC-003 import-only removed: {len(lost_expected - lost_remaining)} of {len(lost_expected)}; remaining {sorted(lost_remaining)}")
            print(f"   outside the probe's matches: base {len(outside_base)}, branch {len(outside_branch)}, same: {outside_base == outside_branch}")
            if outside_base != outside_branch:
                print(f"      base only {sorted(outside_base - outside_branch)}; branch only {sorted(outside_branch - outside_base)}")
            ok &= not kept_missing and not lost_remaining and outside_base == outside_branch
    print(f"\nall roots pass: {ok}")


if __name__ == "__main__":
    main(sys.argv[1:])
