"""Spec 1963 T016: one migration row per current record (SC-003).

Run from the repository root:
    python3 -I -B specs/1963-fingerprint-record-model/measurements/migration.py

Reads records.json (T002) and spec 1962's library entries in the embedded
snapshot. For each of the 29 records: the library entry it joins (an existing
entry, or a new one), the package URL it emits today and would emit, and
whether the record's symbols are identical to another record's (the external
copies). Prints a Markdown table for design.md section 8.
"""

import itertools
import json
import pathlib
import sys

M = pathlib.Path("specs/1963-fingerprint-record-model/measurements")
SNAPSHOT = pathlib.Path("waybill-cli/src/scan_fs/binary/identity/snapshot/libraries")
# Clarification of the slug drift: the curated entry, the CPE table and the
# Nix closure tier all say `curl`.
SLUG = {"libcurl": "curl"}


def main():
    data = json.loads((M / "records.json").read_text())
    entries = {json.loads(f.read_text())["slug"] for f in SNAPSHOT.glob("*.json") if f.name != "index.json"}
    builtin = {r["slug"]: r for r in data["records"] if r["source"] == "built-in"}
    rows = []
    for r in data["records"]:
        slug = SLUG.get(r["slug"], r["slug"])
        today = r["purl"]
        after = f"pkg:generic/{slug}"
        dup = r["source"] == "external" and builtin.get(r["slug"], {}).get("symbols") == r["symbols"] \
            and builtin[r["slug"]]["required"] == r["required"]
        rows.append({
            "source": r["source"], "record": r["slug"], "entry": f"libraries/{slug}.json",
            "entry_exists": slug in entries, "symbols": len(r["symbols"]), "required": r["required"],
            "purl_today": today, "purl_after": after, "duplicate_of_builtin": dup,
        })
    print("| # | Record | Today's package URL | Joins | Entry exists | Package URL after |")
    print("|---|---|---|---|---|---|")
    for i, x in enumerate(rows, 1):
        note = " (same symbols as the built-in record)" if x["duplicate_of_builtin"] else ""
        print(f"| {i} | {x['source']} `{x['record']}`{note} | `{x['purl_today']}` | `{x['entry']}` | "
              f"{'yes' if x['entry_exists'] else 'new'} | `{x['purl_after']}`{' **changes**' if x['purl_after'] != x['purl_today'] else ''} |")
    n_new = len({x["entry"] for x in rows if not x["entry_exists"]})
    print(f"\nrecords {len(rows)}; entries joined {len({x['entry'] for x in rows})} "
          f"({n_new} new); purl changes {sum(x['purl_after'] != x['purl_today'] for x in rows)}; "
          f"external duplicates {sum(x['duplicate_of_builtin'] for x in rows)}")
    # FR-004: the catalog would refuse two entries whose symbol sets share a
    # name. Do the current built-in and bundled records already satisfy that?
    own = [r for r in data["records"] if r["source"] != "external"]
    shared = [(a["slug"], b["slug"], sorted(set(a["symbols"]) & set(b["symbols"])))
              for a, b in itertools.combinations(own, 2) if set(a["symbols"]) & set(b["symbols"])]
    pairs = len(own) * (len(own) - 1) // 2
    print(f"record pairs sharing a symbol: {len(shared)} of {pairs}")
    (M / "migration.json").write_text(json.dumps({"rows": rows, "shared_symbol_pairs": shared, "pairs": pairs},
                                                 indent=1) + "\n")
    return 0


if __name__ == "__main__":
    sys.exit(main())
