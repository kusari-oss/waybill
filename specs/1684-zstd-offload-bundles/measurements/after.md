# After the change (spec 1684)

**Date:** 2026-12-03. Measured in CI only.

**waybill:** branch `69e6453c` against `main` `4881ce96`.

## SDK: `measure-full`

Run 47189161378 (`kusari-sandbox/waybill-fixture-therock-sdk`).

| Criterion | Result |
|---|---|
| **SC-001** | Met. `measurements/join_after.py` over the census (`ccob.json` of run 47184302572) and `branch.cdx.json`: 69 / 69 files and 546 / 546 sections match, **2,785 / 2,785** compressed bundles recorded with the census's entries and targets, 0 problems. Before: 0. |
| **SC-002** | Met. Every bundle was read, so none is unread. All three branch runs log `compressed_bundles_read=2785`, every reason in `compressed_bundles_unread` at 0, `multi_bundle_sections=253` and `bundle_trailing_bytes=0`. |
| **SC-003** | Met. With C250/C251 set aside, all 3,121 components are identical to `base`. Metadata properties, `compositions` and `dependencies` are identical too. |
| **SC-005** | Met. Bound: `base` median 22.97 s + `base` spread 0.23 s (22.90–23.13) + median `head_read_seconds` 5.36 s = **28.56 s**. Branch median: **25.52 s** (25.44, 25.52, 25.58). |
| **SC-006** | Met. The three branch runs' CycloneDX documents are identical, with serial number and timestamp masked (sha256 prefix `a1aef732c77ba19f` for all three). |

**About SC-005's third term.** `head_read_seconds` sums the head reads across the binary tier's worker threads (up to 8), so it is thread time, not wall time.

The wall-clock cost is the median difference: **+2.55 s** (22.97 → 25.52). It agrees with the binary tier's own timing line:
- `prepare_wall_ms` rose 8,187 → 10,667 (+2.48 s);
- `worker_parse_ms` rose 642 → 5,779, where section head reads happen.

The bound holds either way, since the wall-clock cost is less than the thread time.

**Observation, not a criterion:** about 1.9 ms per head read, 5.36 s of thread time over 2,785 reads, each decoding at most 64 KiB. Where that time goes inside the decoder was not measured; it could be decoder setup for frames whose windows reach 128 MiB. Recorded here in case it is worth a follow-up.

## Corpus: `public-corpus.yml`

Run 47189168492, `scanned commit: 69e6453ca5e923ee1d0212c05eca2858f28281f8`, `test result: ok. 38 passed; 0 failed`.

The goldens were regenerated, and **84 of 84 files are byte-identical** to the committed ones, as research R2 predicted. No golden changes are committed.
