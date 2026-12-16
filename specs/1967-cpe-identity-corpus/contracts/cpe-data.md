# Contract: `cpe/` in the identity corpus, and what waybill does with it

## Files (corpus repository)

```text
cpe/index.json
cpe/<slug>.json          one per slug, 84 at the move
measurements/cpe/...     evidence files the pairs cite (the corpus chooses the layout)
scripts/probe-cpe-dictionary.sh
schema/cpe-index.v1.json, schema/cpe-entry.v1.json
```

`cpe/index.json`:

```json
{
  "version": 1,
  "entries": [
    { "slug": "automake", "path": "automake.json" },
    { "slug": "bash", "path": "bash.json" }
  ]
}
```

`cpe/curl.json` (a row with two pairs; the primary first):

```json
{
  "slug": "curl",
  "pairs": [
    {
      "vendor": "haxx",
      "product": "curl",
      "dictionary_entries": 228,
      "observed": "2026-11-13",
      "dictionary_evidence": "measurements/cpe/1375-generic-cpe-table/nvd-vendor-cves-2026-11-13.tsv",
      "title_evidence": "measurements/cpe/1375-generic-cpe-table/nvd-titles-existing.txt"
    },
    {
      "vendor": "curl",
      "product": "curl",
      "dictionary_entries": 2,
      "observed": "2026-11-13",
      "dictionary_evidence": "measurements/cpe/1375-generic-cpe-table/nvd-vendor-cves-2026-11-13.tsv",
      "title_evidence": "measurements/cpe/1375-generic-cpe-table/nvd-titles-existing.txt"
    }
  ]
}
```

These are curl's real values from `cpe_table.toml`. The evidence directory (`measurements/cpe/<originating spec directory>/`) is a proposal; the corpus chooses its layout, and the converter rewrites the paths to it.

## Rules waybill enforces when it loads the data

Each failure is refused, naming the file and the reason:
- unknown fields;
- an index version other than 1;
- a listed file missing, or holding a different slug;
- a slug repeated in the index or the layer;
- an entry with no pairs;
- a vendor and product pair repeated within an entry;
- a pair that does not form a valid CPE 2.3 name;
- `dictionary_entries` not a positive integer;
- `observed` not `YYYY-MM-DD`;
- an empty evidence path.

**Embedded snapshot:** a refusal is a test failure at build time, never a scan without CPEs.
**Fetched commit:** a refusal is refused before the commit is stored.
**Local source:** a refusal ends the scan before anything is read, exit 1, as other local-source refusals do.

## Rules the corpus enforces (its CI)

Everything above, plus:
- the evidence files exist, and each `dictionary_entries` matches its evidence file;
- a pair appearing in two entries carries the same evidence;
- every product has a committed title query;
- the file holds identifiers and evidence only, never vulnerability data;
- the rejected names (`ninja`, `cmake`, `libxcrypt`, with their reasons) have no entry.

## Commits without `cpe/`

| Situation | Behaviour |
|---|---|
| `--corpus-rev <commit>` whose tree has no `cpe/` | Exit 1 before anything is read: `identity corpus commit <short> has no CPE data (cpe/), which this waybill reads its curated CPEs from; use <embedded snapshot short> (the embedded snapshot) or a later commit`. |
| `waybill corpus update --rev <commit>` with no `cpe/` | Refused with the same message; `current.json` unchanged. |
| A cache entry without `cpe/` (written by an older waybill) | As spec 1965's `OLDER_ENTRY`: `--corpus-rev` re-fetches online and is refused offline. A `current.json` pointing at it falls back to the embedded snapshot with a WARN naming `waybill corpus update`. |

## Output

No new row, and no change in where CPEs are written. A component that gains a CPE gets it where every CPE goes today:
- **CycloneDX:** `component.cpe`, plus `waybill:cpe-candidates` and the secondary-CPE properties (#1430);
- **SPDX 2.3:** a `cpe23Type` external reference;
- **SPDX 3:** an external identifier.

C209 counts follow.
