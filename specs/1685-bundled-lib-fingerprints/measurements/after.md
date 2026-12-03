# After the change (spec 1685)

**Date:** 2026-12-03. Measured in CI only. **waybill:** branch `bb67bb6b` against `main` `2e0a8c18`.

## SDK: `measure-full`

**Run:** 47210159167 (`kusari-sandbox/waybill-fixture-therock-sdk`).

| Criterion | Result |
|---|---|
| **SC-001** | **Met.** `join_after.py`: all 15 SDK copies are identified, with every copy's fingerprint matched in full (10/10 to 12/12). Before, 11 (the same script on `main`'s output, the control). The 4 the change identifies: `pkg:generic/libcap` and `pkg:generic/libnl` (new, no version), `pkg:generic/libblkid@2.42.1` and `pkg:generic/libmount@2.42.1` (renamed records, FR-013). No library was deferred. |
| **SC-002** (SDK) | **Met.** No new-table identification names a library file that is not a measured copy. The counters line: `matched=15`. |
| **SC-003** | **Met.** No copy has more than one identity. The renamed records keep their declared names in C253: `rocm_sysdeps_blkid`, `rocm_sysdeps_mount`. Reconciliation: `merged=7 renamed=2 name_unrelated=0 ambiguous=0`; in-file corroboration of curated matches: `corroborated=4` (expat, gmp, liblzma, ncurses). |
| **SC-005** | **Met.** Bound: `main` median 21.33 s + `main` spread 0.33 s (21.33–21.65) + the change in `symbols_ms` 0.05 s (74 → 124 ms in all six runs) = **21.71 s**. Branch median: **21.56 s** (21.54, 21.56, 21.56). The wall-clock difference of medians is +0.23 s, inside `main`'s own spread. `symbols_ms` is timed in the binary tier's serial loop, so it is wall time, not time summed across threads. |
| **SC-006** | **Met.** The three branch runs' CycloneDX documents are identical, serial number and timestamp masked (sha256 prefix `79107bac0c8ac8df` for all three). |

**Everything else in the document.** Of 3,121 components on `main` (3,123 on the branch), every difference is one of these:

| Component(s) | Difference | Why |
|---|---|---|
| libcap, libnl | new | US1 |
| `rocm_sysdeps_blkid`, `rocm_sysdeps_mount` → `libblkid`, `libmount` | renamed, C253 added | FR-013 |
| libdrm, libdw, libelf, libva, mpfr, numa, zstd | `waybill:fingerprint-symbols-matched` added; `evidence.identity[].methods` gains `binary-analysis` beside `manifest-analysis` | spec 1646's rule for a binary match merged into a record |
| expat, gmp, liblzma, ncurses | `waybill:fingerprint-symbols-matched` added | in-file corroboration |

At document level:
- **`compositions`:** gains 2 assemblies and 2 dependency entries, the two new components.
- **Metadata `waybill:cpe-coverage`:** `unaddressable` 2969 → 2971, the same two; neither library has a CPE table entry.

## Corpus: `public-corpus.yml`

**Run:** 47210166400, `scanned commit: bb67bb6b41d3247985a2fc45d86bd15649b293ab` (the branch head), `test result: ok. 38 passed; 0 failed`.

**SC-004: met.** The regenerated goldens are **84 of 84 byte-identical** to the committed ones, as T007 predicted.

The predictions held only true matches (`precision.md`), so this is also SC-002's corpus side. It is FR-009 too: every golden without a predicted change is byte-identical.

## Follow-ups (T022)

- **The existing 7 fingerprints match on imports** (FR-012): 1 file on the SDK (`lib/librocprof-sys.so.1.7.0` → sqlite, listed today among `pkg:generic/sqlite`'s source files), 28 on the runner, 3 in `postgres:16` (`census.md`). Filed as #1814.
- **`curl` vs `libcurl`** (research R6): no measured output shows the pair. The SDK has only a CMake `curl` reference, and no golden has a `curl` or `libcurl` component. Not filed.
- **`WAYBILL_FINGERPRINTS_CORPUS=1`**, as the flag's help, an error hint and two docs say, is rejected: the variable is bound to the clap flag, which accepts `true`/`false` (`invalid value '1' for '--fingerprints-corpus'`, seen while writing T013). Outside this spec. Filed as #1815.
