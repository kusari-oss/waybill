# Quickstart: spec 1687

## Measure

1. **Commit the census.** `measurements/nested_vendored.py` must be byte-identical to the fixture repository's `census/nested_vendored.py`, and `measurements/census.md` records run 47251519529.
2. **Before and after, per file:** `python3 -I -B measurements/join_before.py <nested.json> <measure-full branch.cdx.json>`, written to `measurements/census.md`.
3. **The corpus:** run the probe over `image-postgres16` locally, using the spec 1685 `corpus_census.py` pattern, then record the 0-change golden prediction.

## Build

- **`binary/embedded_paths.rs`:** read every tree in `extract`, and add the `BUNDLED_ALIASES` const and its tests.
- **`binary/entry.rs`:** `bundled_tree_to_entry` takes the component name and the directory names, and sets C254.
- **`binary/mod.rs`:** group a binary's kept trees by component name.
- **Parity extractors:** C254 in `parity/extractors/{cdx,spdx2,spdx3,mod}.rs`.
- **Docs:** `docs/reference/sbom-format-mapping.md`, rows C228 and C254.

## Verify

```sh
cargo nextest run -p waybill --color never -E 'test(s1687) | binary(nested_vendored_trees)'
./scripts/gate.sh --expect '>>> all pre-PR checks passed\.' --expect '^ +Summary \[ *[0-9.]+s\] [1-9][0-9]* tests? run: [1-9][0-9]* passed( \([0-9]+ slow\))?(, [0-9]+ skipped)?$' prepr -- ./scripts/pre-pr.sh
gh workflow run measure-full.yml -R kusari-sandbox/waybill-fixture-therock-sdk -f waybill_ref=1687-nested-vendored-trees -f base_ref=main
gh workflow run public-corpus.yml -f branch=1687-nested-vendored-trees -f regen_goldens=true
```
