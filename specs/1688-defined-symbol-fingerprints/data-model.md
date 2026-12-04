# Data model (spec 1688)

## `BinaryScan` (`waybill-cli/src/scan_fs/binary/entry.rs`)

| Field | Before | After |
|---|---|---|
| `symbol_names` | ELF: every `.dynsym` entry. Mach-O: every global symbol. PE: export names. | **ELF:** `.dynsym` entries that are not undefined. **Mach-O:** global symbols that are not undefined. **PE:** export names (unchanged). |
| `defined_symbols` | ELF: `.dynsym` entries that are not undefined; empty otherwise. | Unchanged in meaning; on ELF, built from `symbol_names`. |
| `imports` | unchanged | unchanged (linkage) |

**Readers of `symbol_names`, all following the new rule:**
- the built-in 7 (`symbol_fingerprint::scan`);
- the external corpus v1 (`scan_with_corpus`);
- the external corpus v2 (`v2_bridge::binary_artifact_from_scan` → `BinaryArtifact::exported_symbols`).

`scan.rs`'s PE anchor list reads PE export names and is unaffected.

## Fingerprint (unchanged)

A library name, a symbol list and a required count: 8 for each of the 7 and for each corpus record at the pin.

**A match** is `matched_count ≥ required`, where `matched_count` now counts defined symbols only.

## Outcomes per file and library

| Any-symbol count | Defined count | Version-string identification? | Result after |
|---|---|---|---|
| ≥ 8 | ≥ 8 | no | identified, count = defined count |
| ≥ 8 | < 8 | no | **not identified** (was identified) |
| ≥ 8 | ≥ 8 | yes | `waybill:fingerprint-symbols-matched` = defined count |
| ≥ 8 | < 8 | yes | **annotation removed**; the identification stays |
| < 8 | < 8 | either | unchanged (nothing) |
