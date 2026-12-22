# Quickstart: checking spec 1987

The probes build their own synthetic trees. Run them with the base binary and the head binary, then compare.

```sh
S=<scratch dir>
specs/1987-jvm-host-reads/measurements/gradle-cache-probe.sh target/debug/waybill "$S/g"
specs/1987-jvm-host-reads/measurements/edges-probe.sh target/debug/waybill "$S/e"
```

## Expected on the head

**`gradle-cache-probe.sh`:**

| Row | Expected |
|---|---|
| `empty` | unchanged from main |
| `warm` | equals `empty`: no `leaf`, no `cache-freshness`, C104 `partial` |
| `warm` with `--gradle-host-cache` (a row the probe gains) | `waybill-fixture-app` → `dep` → `leaf`; `dep` and `leaf` each carry a `gradle-cache` C345 element; `leaf` has `waybill:source-type` `transitive` |

**`edges-probe.sh`:**

| Case | Expected |
|---|---|
| `tree-with-jar` | unchanged: → child, `complete` |
| `tree-pom-no-jar` | → child, `complete` |
| `host-no-flag` | unchanged: dep only, `unknown` |
| `host-flag` | dep, child; → child; `host-repository` / `dependencies` elements |

## Whole documents

For every probe document and every changed committed document:

- run `check.py --survey` (spec 1986's checker, copied into `measurements/`);
- run a masked whole-document diff, base against head, in CycloneDX, SPDX 2.3 and SPDX 3;
- confirm nothing outside the predicted kinds differs.

## Real trees (SC-004)

```sh
specs/1987-jvm-host-reads/measurements/synthetic-cache.sh <waybill> <tree> <out-dir>
```

This builds a cache for the tree from its own declared coordinates, then scans the tree with an empty `HOME`, with the cache, and with the cache plus `--gradle-host-cache`.

| Binary | Expected |
|---|---|
| base | the cache changes the document |
| head, without the flag | the cache changes nothing |
| head, with the flag | the empty-`HOME` document plus additions |
