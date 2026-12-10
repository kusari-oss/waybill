# Quickstart: checking spec 1714

## On the ROCm SDK

```sh
waybill --offline sbom scan --path <sdk> --format cyclonedx-json,spdx-2.3-json,spdx-3-json
jq -f specs/1714-listed-binary-ownership/measurements/listed_unowned.jq waybill.cdx.json | jq length   # expect 0 (was 1,432)
jq -f specs/1714-listed-binary-ownership/measurements/unowned.jq waybill.cdx.json | jq length           # expect N, predicted (was 179)
```

`unowned.jq` walks nested components, so it counts a binary wherever it is.

## On a synthetic tree

The test file `waybill-cli/tests/listed_binary_ownership.rs` builds each case with `waybill-fixture-*` names:
- a record listing a binary by compiled path;
- a `.pc` file whose `-l` names a renamed library;
- a library built wholly from `external/waybill-fixture-tree`;
- a TheRock sysdeps library.

It compares each scan with a baseline saved at the base commit, and asserts:
- containment in all three formats;
- that no listed binary carries `unowned-binary`;
- the new C45 values.

## The reader probe

```sh
S1714_FILES=<list> S1714_SUBMODULES=<comma list> S1714_OUT=<out.tsv> \
  cargo nextest run -p waybill --run-ignored only -E 'test(/s1714_probe/)'
```

It prints, per file, what the binary reader finds: `has_paths`, `toolchain_only`, `header_only`, `submodule`, `sole_tree` and `sysdeps_dir`. `measurements/probe.md` records the SDK run.
