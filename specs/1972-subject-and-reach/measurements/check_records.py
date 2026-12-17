#!/usr/bin/env python3
"""Spec 1972: the installed-records decision (plan session, last question).

    check_records.py <base-commit> <cdx.json> [...]

For each document regenerated after the decision, against its version at
`<base-commit>` (the commit before it):
- every added root edge targets an installed record: a component whose
  `waybill:source-mechanism` is `pkg-config`, `cmake-package-version` or
  `cmake-package-config`, or an installed-package database's package;
- no root edge is removed;
- a reason disappears only from a component that became reachable;
- nothing else differs outside `check_diff.py`'s masks.

Run with `python3 -I -B`.
"""
import json
import os
import subprocess
import sys

sys.path.insert(0, os.path.dirname(__file__))
import check_diff as cd  # noqa: E402

RECORD_MECHANISMS = {"pkg-config", "cmake-package-version", "cmake-package-config"}


def is_record(c):
    p = cd.props(c)
    if p.get("waybill:source-mechanism") in RECORD_MECHANISMS:
        return True
    if p.get("waybill:evidence-kind") in ("rpmdb-sqlite", "alpm-local-db", "opkg-status-db",
                                          "brew-install-receipt", "brew-cask-metadata"):
        return True
    purl = c.get("purl") or ""
    return (purl.startswith("pkg:deb/") or purl.startswith("pkg:apk/")) and p.get("waybill:sbom-tier") == "deployed"


def main(base, paths):
    bad = checked = 0
    for path in paths:
        try:
            new = json.load(open(path))
        except (OSError, ValueError):
            continue
        if not isinstance(new, dict) or new.get("bomFormat") != "CycloneDX":
            continue
        shown = subprocess.run(["git", "show", f"{base}:{path}"], capture_output=True)
        if shown.returncode != 0:
            continue
        old = json.loads(shown.stdout)
        checked += 1
        rb, _, eb, reach_b = cd.reach(old)
        rn, comps_n, en, reach_n = cd.reach(new)
        added = set(en.get(rn, [])) - set(eb.get(rb, []))
        problems = [f"added root edge to a non-record: {t}" for t in sorted(added)
                    if t not in comps_n or not is_record(comps_n[t][0])]
        pred = {"removed_root_edges": [], "added_root_edges": sorted(added),
                "reason_removed": sorted(reach_n - reach_b), "relabel_flake": []}
        problems += cd.check(old, new, pred)
        if problems:
            bad += 1
            print(f"FAIL {path}")
            for p in problems:
                print(f"   {p}")
    print(f"# {checked} CycloneDX documents checked, {bad} with differences outside the records rule", file=sys.stderr)
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1], sys.argv[2:]))
