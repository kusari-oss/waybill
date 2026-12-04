# After the change (spec 1688)

**Date:** 2026-12-04. Measured in CI only. **waybill:** branch `a881d0fb` against `main` `a3002a67`.

## SDK: `measure-full` (T015)

**Run:** 47273478711 (`kusari-sandbox/waybill-fixture-therock-sdk`). **Join:** `join_after.py <run dir>`.

| Criterion | Result |
|---|---|
| **SC-001** | **Met.** `pkg:generic/sqlite`'s `waybill:source-files` is `["lib/rocm_sysdeps/lib/librocm_sysdeps_sqlite3.so"]` (before: also `lib/librocprof-sys.so.1.7.0`). |
| **SC-003 on the SDK** | **Met, exactly as predicted** (`census.md`). 3,132 components on both sides, none added or removed, and one changed: `pkg:generic/sqlite`. Its `waybill:source-files` and evidence occurrences lose `librocprof-sys.so.1.7.0`, and `waybill:fingerprint-symbols-matched` goes `9/10` → `10/10`. Dependencies (0 entries differing), compositions and document properties are identical. |
| **SC-005** | **Met.** The three branch runs are identical once serial and timestamp are masked (sha256 prefix `c6652ec77c66157d`). |

**Scan time** (not a criterion): `main` 18.57–18.97 s, branch 18.50–18.93 s.

## Every census root: `census-defined` with both refs (T016)

**Run:** 47273485363. Each job built waybill at both refs (`refs.txt`: base `a3002a67`, branch `a881d0fb`) and scanned each of its roots, `--offline --no-deep-hash`.

**Join:** `join_roots.py`. On a corroborated component, a file counts as fingerprint-identified only when the probe matched it; see the script.

| Root | Probe: any / defined | Evaluated by waybill (base) | SC-002: real copies kept | SC-003: import-only removed |
|---|---|---|---|---|
| SDK | 4 / 3 | 4 of 4 | **3 of 3** | **1 of 1** |
| runner `/usr/bin` | 9 / 0 | 9 of 9 | 0 of 0 | **9 of 9** |
| runner `/usr/lib` | 26 / 7 | 26 of 26 | **7 of 7** | **19 of 19** |
| `postgres:16` | 7 / 4 | 0 of 7 | — | — |
| macOS Homebrew | 26 / 5 | 24 of 26 | **5 of 5** | **19 of 19** |
| macOS `/usr/bin`, `/usr/lib`, `/usr/libexec` | 0 / 0 | — | — | — |
| Windows System32 DLLs | 3 / 3 | 3 of 3 | **3 of 3** | 0 of 0 |
| Windows Git `usr/bin` | 5 / 5 | 5 of 5 | **5 of 5** | 0 of 0 |
| Windows Strawberry `c/bin` | 5 / 5 | 5 of 5 | **5 of 5** | 0 of 0 |

**SC-002: met.** 28 of 28 real copies waybill evaluates are still identified.

**SC-003: met.** 48 of 48 import-only identifications are gone.

**Outside the probe's matches,** no identification differs between base and branch on any root.

**Not evaluated by waybill, and so not judged:**
- **`postgres:16`'s 7 files** belong to Debian packages; the binary tier does not fingerprint package-owned files.
- **Homebrew's two Python `_sqlite3` modules.**

**Whole-document check (FR-005).** Base and branch were compared per component and per dependency entry, on every root:
- **The changes are on fingerprinted libraries' components only:** source files, evidence, and `waybill:fingerprint-symbols-matched`. On zlib, `waybill:workspace-member` changes too, as it follows the source files.
- **Matched counts corrected:** on Homebrew, pcre2 `8/10` → `10/10` and gnutls `9/10` → `10/10`; both old counts came from an importer.
- **Version-string identifications keep their identity:** Homebrew's `pkg:generic/openssl@4.0.3` and CMake-found `pkg:generic/zlib` lose only their corroboration, which came from importers. This is FR-004.
- **Components with no file left are not emitted:** on the runner's `/usr/bin`, the libcurl, pcre2 and sqlite fingerprint components held only importers. Their dependency entries, and the root's edges to them, go with them; no other dependency entry changes.
- **One unrelated difference, pre-existing and filed as #1826:** on Homebrew, 12 components from cached `.gem` archives record the random temporary extraction directory. They differ between any two scans, `main` included, and are identical once that path is masked.

## Corpus: `public-corpus.yml` (T017)

**Run:** 47273490386, `scanned commit: a881d0fbfc3c714e473626f822860f2f6e38a902` (the branch head), `test result: ok. 38 passed; 0 failed`.

**SC-004: met.** All 87 regenerated files are byte-identical to the committed ones, as predicted (0 changes).

## Tests affected (T006's decisive check)

One existing test changed, deliberately: spec 1685's `s1685_us3_the_existing_seven_are_unchanged`. It pinned the clarification this spec reverses, and is now `s1685_us3_the_existing_seven_count_defined_symbols_since_spec_1688`, with a defined-copy control. T006's literal search missed it because the symbols were in a local array. No other test changed (gate: 9,846 of 9,846).
