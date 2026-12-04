# Research (spec 1688)

## R1: where the rule lives

**Decision:** change how `scan.rs` builds `BinaryScan::symbol_names`:

| Format | Today | After |
|---|---|---|
| ELF | every `.dynsym` entry | `.dynsym` entries that are not undefined |
| Mach-O | every global symbol | global symbols that are not undefined (underscore stripped as today) |
| PE | export directory names | unchanged |

`defined_symbols` (spec 1685) stays ELF-only. On ELF it becomes a copy of `symbol_names`, built from it instead of from a second iteration.

**Rationale:**
- **Every reader is a fingerprint matcher.** A full grep of `waybill-cli/src` (2026-12-04) finds three readers of `symbol_names`: `symbol_fingerprint::scan` (the 7), `scan_with_corpus` (corpus v1) and `v2_bridge::binary_artifact_from_scan` (corpus v2, whose field is named `exported_symbols`). The fourth use is `scan.rs`'s PE anchor list, which reads export names and is unaffected. Linkage reads `imports`, a separate field.
- **One rule:** changing the list at its source applies FR-002 and FR-006 to every fingerprint at once (clarification, 2026-12-04).
- **The 15 stay ELF-only by construction:** they read `defined_symbols`, which does not change (FR-007).

**Alternatives considered:**
- **A new `exported_symbols` field, with each matcher switched to it.** It means more surface for the same result, and `symbol_names` would be left holding a list no one reads.
- **Filtering inside each matcher.** Not possible: the matchers receive names only, without the defined/undefined flag.
- **Renaming `symbol_names`.** Not needed for the fix; its documentation is updated instead.

## R2: the per-format predicates

- **ELF:** `!is_undefined()`, as spec 1644's anchors and spec 1685's `defined_symbols` already use. A weak definition counts as defined.
- **Mach-O:** `is_global() && !is_undefined()`, as spec 1644's Mach-O anchors use.
  - In `object` 0.36.7, `is_undefined()` is `n_type & N_TYPE == N_UNDF` (`read/macho/symbol.rs:391`). An import is an `N_UNDF` external, so it is excluded.
  - `N_SECT`, `N_ABS` and `N_INDR` symbols are kept. `N_INDR` is a re-export alias: rare, and it names a symbol the image provides.
- **PE:** the export directory only lists what the image provides, forwarded exports included. Unchanged.
- **Fat Mach-O:** not read today (`scan.rs:714`), and unchanged.

## R3: corroboration and also-matched follow automatically

`mod.rs` passes the same `scan.symbol_names` to the matcher whose result feeds both:
- **The corroboration path:** `waybill:fingerprint-symbols-matched` on a version-string component (`mod.rs:1046`);
- **The also-matched collision handling** inside `scan_with_corpus`.

So FR-004 and the also-matched edge case need no code of their own. Tests cover them.

## R4: the census (FR-001)

**Where:** a new `census-defined.yml` in the fixture repository, the home of every SDK census. Three jobs:
- **linux** (`ubuntu-24.04`): the SDK at the `measure-full` pin, the runner's `/usr`, and `postgres:16` exported at the harness pin;
- **macos** (`macos-latest`): `/usr/bin`, `/usr/lib`, `/usr/libexec`, and the Homebrew prefix the runner image ships;
- **windows** (`windows-latest`): `C:\Windows\System32` and the DLLs of the tools the image bundles (Git for Windows' `mingw64\bin`, among others).

**Reader per format.** The prediction must not come from waybill (assumption in the spec):

| Format | All symbols | Defined only |
|---|---|---|
| ELF | `readelf --dyn-syms -W` | the same, rows with `Ndx` not `UND` |
| Mach-O | Apple `nm -g` | `nm -gU` |
| PE | `llvm-readobj --coff-exports` | the same (no change by construction) |

**Fail closed:** each job checks its tool exists and reports the count of files read. A missing tool or zero files read fails the job, so a silent zero cannot pass for "no matches".

**The fingerprints:** `existing7.json`, copied from `symbol_fingerprint.rs` and checked against the corpus records (R6). A per-file record holds the path, format, and for each of the 7 the any-symbol count and the defined count.

## R5: the SDK prediction (FR-001c)

`join_before.py` joins the census's SDK records with today's `measure-full` `branch.cdx.json`, per file:
- **any ≥ 8, defined < 8:** the file leaves the fingerprint component's source files, or loses its corroboration annotation when the library came from a version string;
- **both ≥ 8 with different counts:** the corroboration value changes;
- **otherwise:** no change.

A fingerprint component left with no source files disappears.

## R6: the external corpus (FR-001d, FR-006)

- **The pin:** `tests/fingerprints.rev` = `fff39c6ad22ce8420b506323ce1d5cce4b628d5c` (2026-06-02).
- **What it holds:** 7 v1 records (`corpus/*.json`) whose `symbols` and `min_symbols` equal the built-in 7 exactly (compared 2026-12-04). It holds no v2 records.
- **Consequence for the census:** it is the same comparison as the built-in one, and the census records that equality instead of repeating the run.
- **v2:** tested with a synthetic record only.
- **A separate defect, found here and not fixed here:** the default source URL and `fetch.rs`'s `REPO_PATH` name `kusari-sandbox/waybill-fingerprints`, which returns 404. The repository is still `kusari-sandbox/mikebom-fingerprints`, and its pinned archive answers 302. The URL was changed by the m214 rename (#624). An opted-in scan therefore falls back to the built-in records. Filed as #1825.

**Corpus-path tests:** seed `WAYBILL_FINGERPRINTS_CACHE_DIR` with a pinned-revision layout, as `airgapped_fingerprint_roundtrip.rs` and `fingerprints_v2_e2e.rs` do, and scan with `--offline --fingerprints-corpus`.

## R7: the public corpus

- **The check:** no golden carries `waybill:fingerprint-symbols-matched`, `-confidence`, `-corpus-sha` or `-also-matched`, or the `symbol-fingerprint` technique (87 files, 2026-12-04).
- **The positive control:** the grep's names are the ones `waybill-cli/src` emits, and `tests/bundled_fingerprints.rs` and `tests/fingerprints_v1_regression.rs` contain them.
- **Prediction:** 0 golden changes.

## R8: no new wire surface

- **No new catalog row or annotation.**
- **What changes:** which fingerprint components exist, their `waybill:source-files`, and the value or presence of `waybill:fingerprint-symbols-matched`.
- **Parity:** all three formats derive from one component set, so it holds.
- **No log line:** a rejected import-only match is a file with too few defined symbols, the same as a file with no overlap. The census and after-measurement report the counts.
