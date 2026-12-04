"""FR-001b: per-file bundled trees before, and predicted after (spec 1687, T002).

Usage: python3 -I -B join_before.py <nested.json> <cdx.json>

For every ELF file (not archive member: the scan opens no archives) the
census found with a nested vendored chain:
- before: the bundled components today's document gives it (evidence
  `embedded-source-path`, joined by `waybill:source-files`);
- predicted after: before, plus every tree in the file's chains, lowercased,
  minus `BUNDLED_EXCLUSIONS`, named through `BUNDLED_ALIASES` (research R2, R3).

The two constants are copied from the spec's research, not read from code:
the prediction is written before the code exists.
"""

import json
import sys

BUNDLED_EXCLUSIONS = {"sysdeps"}
BUNDLED_ALIASES = {"boringssl-with-bazel": "boringssl"}


def walk(cs):
    for c in cs or []:
        yield c
        yield from walk(c.get("components"))


def main(nested_path, cdx_path):
    nested = json.load(open(nested_path))
    cdx = json.load(open(cdx_path))
    before = {}
    for c in walk(cdx.get("components")):
        props = {p["name"]: p["value"] for p in c.get("properties") or []}
        if props.get("waybill:evidence-kind") != "embedded-source-path":
            continue
        try:
            files = json.loads(props.get("waybill:source-files") or "[]")
        except ValueError:
            files = []
        for f in files:
            before.setdefault(f, set()).add(c.get("name"))
    print("| File | Chains | Bundled today | Predicted after | Added |")
    print("|---|---|---|---|---|")
    total_added = 0
    for r in nested["records"]:
        if r["member"] is not None or not r["chains"]:
            continue
        trees = {t.lower() for ch in r["chains"] for t in ch["chain"]}
        kept = {BUNDLED_ALIASES.get(t, t) for t in trees if t not in BUNDLED_EXCLUSIONS}
        now = before.get(r["path"], set())
        after = now | kept
        added = sorted(after - now)
        total_added += len(added)
        chains = "; ".join(" > ".join(ch["chain"]) for ch in r["chains"])
        print(f"| `{r['path']}` | {chains} | {', '.join(sorted(now)) or '-'} | {', '.join(sorted(after))} | {', '.join(added) or '-'} |")
    print(f"\nComponents added in total: {total_added}")


if __name__ == "__main__":
    main(*sys.argv[1:3])
