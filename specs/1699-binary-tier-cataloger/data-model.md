# Data model

## CatalogContext (changed)

| Field | Meaning |
|---|---|
| `os_claims: &PathClaims` (new) | For a cataloger that declares `reads_claims`: the union of OS-package claims made before it. Empty otherwise. |
| `include_test_binaries: bool` (new) | `--include-test-binaries`, read once in `catalog/context.rs`. |

## BinaryTierCataloger (new)

See research R2 for its declarations. It is in `SCAN_CATALOGERS`, not in `BUILTIN_CATALOGERS`.

## Facts (new, all internal: never serialised)

| Fact | Type | Read by |
|---|---|---|
| `binary::OWNED` | the `RECORD`-owned binaries | `binary::owned::attach` in `scan_path` |
| `binary::ARCHIVES` | the archives found on the walk | the archive descent |
| `binary::EMBEDDED_FINDINGS` | embedded-path findings by binary | C228; installed-library resolution |
| `binary::TEST_INPUTS` | the skipped test-input paths, and whether the tree is an installed system | the INFO line; `test_scope` |

## DbScanResult (changed)

Five new fields carrying the tier's entries and the four facts. Empty when the list has no binary tier.

## C255 (shape unchanged)

A scan that lost a claiming reader gains `{"cataloger":"<binary tier id>","input":"<lost reader>","reason":"input-unavailable"}`, beside the entries maven and go_binary already get, and `waybill:graph-completeness-reason` names the tier in its `cataloger-input-unavailable` list. The tier covers no ecosystem, so no composition changes.

## Removed

The direct call to `binary::read` from `scan_path`, and `scan_path`'s read of `WAYBILL_INCLUDE_TEST_BINARIES`.
