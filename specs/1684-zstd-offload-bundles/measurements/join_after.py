"""SC-001 / SC-002: join the census with a waybill scan (spec 1684).

Usage: python3 -I -B join_after.py <ccob.json> <branch.cdx.json>

For every compressed bundle in the census (`ccob.json`, `census/ccob.py`):
- **Standalone file:** the component whose `waybill:source-files` names the
  path must carry C250 with the census's entries and targets, and no
  `entries-read`.
- **Host section:** the component naming the path must carry C251:
  - `compressed-bundles` equal to the census's count for that section, or a
    single-bundle record with `compressed`;
  - its targets a superset of the union of the census's compressed bundles'
    targets (uncompressed bundles in the same section may add more);
  - no `unread-bundles`.

Prints the counts and every mismatch. A comparison of two outputs, not a
model of a reader.
"""

import collections
import json
import sys

census = json.load(open(sys.argv[1]))
doc = json.load(open(sys.argv[2]))


def walk(cs):
    for c in cs or []:
        yield c
        yield from walk(c.get("components"))


def props(c):
    return {p.get("name"): p.get("value") for p in c.get("properties") or []}


by_path = {}
for c in walk(doc.get("components")):
    p = props(c)
    try:
        paths = json.loads(p.get("waybill:source-files") or "[]")
    except ValueError:
        paths = []
    for path in paths if isinstance(paths, list) else [paths]:
        by_path.setdefault(path, []).append(p)

files = [r for r in census["records"] if r["where"] == "file"]
sections = collections.defaultdict(list)
for r in census["records"]:
    if r["where"] == "section":
        sections[r["path"]].append(r)

problems = []
ok_files = 0
for r in files:
    vals = [json.loads(p["waybill:device-code"]) for p in by_path.get(r["path"], []) if "waybill:device-code" in p]
    if len(vals) != 1:
        problems.append(f"file {r['path']}: {len(vals)} C250 records")
        continue
    v = vals[0]
    if v.get("entries") != r["entries"] or v.get("targets", []) != r["targets"] or "entries-read" in v:
        problems.append(f"file {r['path']}: {v} vs census entries={r['entries']} targets={r['targets']}")
        continue
    ok_files += 1

ok_sections = 0
bundles_in_ok_sections = 0
for path, recs in sorted(sections.items()):
    vals = [json.loads(p["waybill:embedded-device-code"]) for p in by_path.get(path, []) if "waybill:embedded-device-code" in p]
    if len(vals) != 1:
        problems.append(f"section {path}: {len(vals)} C251 records")
        continue
    v = vals[0]
    want = set(t for r in recs for t in r["targets"] or [])
    have = set(v.get("targets", []))
    count = v.get("compressed-bundles", 1 if "compressed" in v else 0)
    if count != len(recs) or not want <= have or "unread-bundles" in v or v.get("entries-read") is False:
        problems.append(
            f"section {path}: compressed-bundles={count} (census {len(recs)}), "
            f"missing targets={sorted(want - have)}, unread={v.get('unread-bundles')}, entries-read={v.get('entries-read')}"
        )
        continue
    ok_sections += 1
    bundles_in_ok_sections += len(recs)

total = len(census["records"])
read = ok_files + bundles_in_ok_sections
print(f"census compressed bundles: {total} ({len(files)} files, {total - len(files)} in {len(sections)} sections)")
print(f"files matching: {ok_files} / {len(files)}")
print(f"sections matching: {ok_sections} / {len(sections)} ({bundles_in_ok_sections} bundles)")
print(f"SC-001 bundles recorded with the census's entries and targets: {read} / {total}")
print(f"problems: {len(problems)}")
for p in problems[:40]:
    print("-", p)
