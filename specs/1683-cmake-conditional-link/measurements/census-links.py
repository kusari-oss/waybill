"""Tally spec 1683's link census events (SC-001).

usage: python3 -I -B census-links.py SCAN_LOG [SCAN_LOG ...]

Reads the `waybill::cmake_conditions` debug events a log-only waybill build
writes (`kind="link"`, one per distinct conditional link; `kind="link-record"`,
one per installed-library record whose links are all inside blocks) and
prints, per log, Markdown tables of the counts. It counts what the binary
reports; it does not model the reader. ANSI colour codes are stripped, as
the fixture repository's `census/conditions.py` does.
"""

import collections
import re
import sys

ANSI = re.compile(r"\x1b\[[0-9;]*m")
FIELD = re.compile(r'(\w+)=(?:"((?:[^"\\]|\\.)*)"|(\S+))')


def events(path):
    out = []
    with open(path, encoding="utf-8", errors="replace") as f:
        for line in f:
            line = ANSI.sub("", line)
            if "waybill::cmake_conditions" not in line:
                continue
            fields = {k: (q if q else b) for k, q, b in FIELD.findall(line)}
            if fields.get("kind") in ("link", "link-record"):
                out.append(fields)
    return out


def main():
    for path in sys.argv[1:]:
        evs = events(path)
        links = [e for e in evs if e["kind"] == "link"]
        records = [e for e in evs if e["kind"] == "link-record"]
        change = [e for e in records if e.get("would_change") == "true"]
        print(f"## {path}\n")
        print(f"- conditional links: {len(links)}")
        print(f"- records whose links are all inside blocks: {len(records)}")
        print(f"- of those, would change scope: {len(change)} "
              f"({sum(1 for e in change if e.get('versioned') == 'true')} versioned)")
        print(f"- of those, a package search already requires: {sum(1 for e in records if e.get('search_required') == 'true')}")
        print(f"- records with a function-body link: {sum(1 for e in records if e.get('function_body') == 'true')}")
        print(f"- records whose links are all in function bodies: "
              f"{sum(1 for e in records if e.get('category') == 'function-body')}\n")
        for name, rows in (("link", links), ("link-record", records)):
            table = collections.Counter((e.get("category", ""), e.get("eval", "")) for e in rows)
            if not table:
                continue
            print(f"| {name}: category | eval | count |\n|---|---|---|")
            for (c, v), n in sorted(table.items()):
                print(f"| {c} | {v} | {n} |")
            print()


if __name__ == "__main__":
    main()
