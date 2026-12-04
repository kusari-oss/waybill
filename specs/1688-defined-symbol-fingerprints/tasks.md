# Tasks: The original 7 symbol fingerprints count only symbols a file defines (spec 1688)

**Input**: `specs/1688-defined-symbol-fingerprints/`: spec.md, plan.md, research.md (R1–R8), data-model.md, contracts/wire.md, quickstart.md.

**Tests**: requested by the spec (Testing, SC-006).

**Paths**: `M/` = `specs/1688-defined-symbol-fingerprints/measurements/`; `B/` = `waybill-cli/src/scan_fs/binary/`; `F/` = the fixture repository clone at `scratchpad/fixture-therock` (`kusari-sandbox/waybill-fixture-therock-sdk`).

**Constraints for every task:**
- **The ROCm SDK** is measured only in the fixture repository's CI.
- **Python** runs as `python3 -I -B`.
- **Fixtures** use synthetic `waybill-fixture-*` names.
- **Unwrap in tests:** `#[cfg_attr(test, allow(clippy::unwrap_used))]` on test modules; `#![allow(clippy::unwrap_used)]` in integration test files.

## Phase 1: Measure first (FR-001)

- [X] T001 Write the census probe `F/census/defined_symbols.py` and copy it byte-identically to `M/defined_symbols.py` (check with `cmp`).
  - **Input:** `M/existing7.json`, the 7 fingerprints' symbols and required counts, copied from `B/symbol_fingerprint.rs`. Check it against the corpus pin's `corpus/*.json` (R6) and record the equality.
  - **Also for FR-007:** spec 1685's 15 (`specs/1685-bundled-lib-fingerprints/measurements/selection.json`), counted on Mach-O and PE defined symbols only, for information.
  - **Per file:** path, format, and for each of the 7 the any-symbol count and the defined count, read with the R4 tool: `readelf --dyn-syms -W` (defined = `Ndx` not `UND`), Apple `nm -g` / `nm -gU`, or `llvm-readobj --coff-exports`.
  - **Fail closed:** exit non-zero when the tool is missing or no file of the expected format was read, and print the number of files read per format.
- [X] T002 Add `F/.github/workflows/census-defined.yml`, SHA-pinned actions, `permissions: contents: read`, with three jobs, each uploading its JSON as an artifact.
  - **Optional inputs `waybill_ref` and `base_ref`:** when given, each job also builds waybill at both refs (as `measure-full` does) and scans each of its roots with both, uploading the CycloneDX documents. T002's own dispatch gives no refs (probe only); T016 gives them.
  - **The jobs:**
    - **linux** (`ubuntu-24.04`): the SDK at `measure-full`'s pin, the runner's `/usr`, and `postgres:16` at the harness pin (exported with `docker export`);
    - **macos** (`macos-latest`): `/usr/bin`, `/usr/lib`, `/usr/libexec` and the Homebrew prefix;
    - **windows** (`windows-latest`): `C:\Windows\System32` and the bundled tools' DLLs (Git for Windows' `mingw64\bin`, and others the job lists).

  Privacy-grep, commit, push and dispatch. Commit the artifacts to `M/census/` after a privacy grep.
- [X] T003 Write `M/census.md` from the artifacts:
  - **Per root and format:** files read; files matching one of the 7 on any symbol; files matching on defined symbols; files that lose their match (FR-001b), with every file listed;
  - **The real copies:** every file the probe matches on defined symbols, per root. T016 checks that each is still identified after the change (SC-002);
  - **FR-007:** the count of Mach-O and PE files on which spec 1685's 15 would match on defined symbols (T001);
  - **FR-001d:** the corpus equality from T001.
- [X] T004 Write `M/join_before.py` (R5). It joins the census's SDK records with today's `measure-full` `branch.cdx.json` (a fresh `main` run, dispatched now) and prints, per file and library, the predicted outcome (data-model.md's table). Write the table and the golden prediction (0 changes, R7, with the grep's names) into `M/census.md`.

## Phase 2: Foundation

- [X] T005 Add `pub fn pe_dll_with_exports(exports: &[&str]) -> Vec<u8>` to `waybill-cli/tests/common/installed_lib.rs`: a minimal PE32+ DLL whose export directory lists `exports`.
  - **Check it is read:** a unit check in the new test file asserts that a scan of a DLL exporting zlib's 10 fingerprint symbols is identified as zlib, before any other PE test relies on it.
- [X] T006 Audit existing tests for fixtures that reach one of the 7 only through undefined symbols:
  - **The search:** grep `waybill-cli/tests/` and `B/` for `elf_shared_lib_with_dynsym`, `elf_bundled_lib` and `macho_dylib_with_symbols` calls whose undefined list holds a fingerprint symbol, and for assertions on `symbol-fingerprint` or `waybill:fingerprint-symbols-matched`.
  - **The record:** list each hit, and whether it is expected to change, in `M/census.md` under "Tests affected". Expected: none.

## Phase 3: User Story 1 — a program that calls a library is not reported as containing it (P1) 🎯 MVP

**Goal**: ELF and Mach-O files that only import a fingerprint's symbols are not identified.
**Independent test**: synthetic ELF and Mach-O files importing 10 of a fingerprint's symbols carry no component for that library.

- [X] T007 [US1] In `B/scan.rs`, build `symbol_names` from defined symbols (R1, R2):
  - **ELF:** add `.filter(|s| !s.is_undefined())`;
  - **Mach-O:** `.filter(|s| s.is_global() && !s.is_undefined())`;
  - **PE:** unchanged;
  - **`defined_symbols`:** on ELF, `symbol_names.clone()`; otherwise empty, as today.

  Update the comments that say `symbol_names` keeps imports (around `scan.rs:300` and `scan.rs:352`), the field docs in `B/entry.rs` (around line 612), and the `scan()` doc in `B/symbol_fingerprint.rs:244`.
- [X] T008 [US1] **Covered by integration tests instead (2026-12-04):** no unit-test builder for ELF `.dynsym` or Mach-O symbol tables exists under `src/`, and duplicating `tests/common`'s would add about 150 lines of test-only code. Each format's rule is pinned separately by T009 (ELF and Mach-O imports only) and T010 (8/7 boundary, PE exports), and M1–M3 fail them (`M/mutations.md`). The original task: Unit tests in `B/scan.rs`'s test module (`s1688_*`): an ELF built with `.dynsym` defined and undefined entries, and a Mach-O with `N_SECT|N_EXT` and `N_UNDF|N_EXT` entries, give `symbol_names` holding the defined names only. A PE's export names are unchanged.
- [X] T009 [US1] Integration tests in the new `waybill-cli/tests/defined_symbol_fingerprints.rs` (`s1688_us1_*`), every scan checked with `assert_parity`:
  - **ELF imports only:** an ELF program importing 10 of sqlite's symbols gives no `pkg:generic/sqlite`.
  - **Mach-O imports only:** a Mach-O importing 10 of libcurl's gives no libcurl.
  - **Edges remain (FR-005):** add `pub fn elf_program_importing(needed: &[&str], undefined: &[&str]) -> Vec<u8>` to `waybill-cli/tests/common/installed_lib.rs` (`DT_NEEDED` entries plus named undefined `.dynsym` entries, sharing `elf_with_dynamic`'s writer). A program needing `libwaybill-fixture-sql.so.0` and importing sqlite's 10 symbols, and one needing the same library but importing unrelated names, have identical file components and identical dependency edges.
  - **Control in the same tree:** a second file defining the 10 sqlite symbols is identified, so a missing identification is not a broken scan.

## Phase 4: User Story 2 — a file that contains one of the 7 is still identified (P1)

**Goal**: real copies stay identified in every format; the corroboration follows the defined count.
**Independent test**: ELF, Mach-O and PE files defining or exporting a fingerprint's symbols are identified as before.

- [X] T010 [US2] Integration tests in `waybill-cli/tests/defined_symbol_fingerprints.rs` (`s1688_us2_*`):
  - **Defined:** an ELF defining 10 of zlib's, a Mach-O defining 10 of openssl's and a PE exporting 10 of pcre2's are each identified, with `matched/total` `10/10`.
  - **Mixed:** 8 defined plus 2 imported is identified (`8/10`); 7 defined plus 3 imported is not.
  - **Corroboration:** a file carrying a sqlite version string (build it as `tests/merged_binary_evidence.rs` does) and defining 9 sqlite symbols has `waybill:fingerprint-symbols-matched` `9/10` on its version-string component. With 7 defined and 3 imported, the annotation is absent and the component remains.
  - **Also-matched:** two fingerprints sharing defined symbols are evaluated on the defined set only.
- [X] T011 [US2] Corpus-path tests in the same file (`s1688_us2_corpus_*`), for FR-006:
  - **The setup:** seed `WAYBILL_FINGERPRINTS_CACHE_DIR` with a pinned-revision layout (as `airgapped_fingerprint_roundtrip.rs` does) and scan with `--offline --fingerprints-corpus`.
  - **v1:** a record for `waybill-fixture-lib` (10 symbols, `min_symbols` 8): an ELF importing them gives no component; one defining them gives one carrying `waybill:fingerprint-corpus-sha`.
  - **v2:** the same with a v2 record (as `fingerprints_v2_e2e.rs` builds one).

## Phase 5: Polish and verification

- [X] T012 [P] Docs:
  - **`docs/ecosystems.md`:** the binary-tier fingerprint passage (find it by grepping `symbol fingerprint`) says matching counts symbols the file defines, in every format.
  - **`docs/reference/sbom-format-mapping.md`:** the rows for `waybill:fingerprint-symbols-matched` (and the other fingerprint rows, if they describe the input) say the count is of defined symbols.
  - **CHANGELOG.md:** an Unreleased entry under Fixed.
  - **CLAUDE.md:** a Recent Changes line, added by hand.
- [X] T013 Mutations, recorded in `M/mutations.md`. Each is reverted with `cp` and checked with `cmp`, and the build is redone afterwards.
  - **M1:** the ELF filter removed. Expect T008's ELF and T009's ELF tests to fail.
  - **M2:** the Mach-O `!is_undefined()` removed. Expect T008's Mach-O and T009's Mach-O tests to fail.
  - **M3:** `defined_symbols` built for Mach-O too. Expect spec 1685's `s1685_us3_a_macho_dylib_is_not_matched` to fail (FR-007).
  - **Corpus paths:** M1 must also fail T011's v1 and v2 import tests (SC-006).
- [X] T014 Check `git diff main -- Cargo.lock` adds no package (FR-008). Then run the full gate. Require `GATE_RESULT=pass` and the `Summary` line.
- [ ] T015 Privacy-grep, commit (`Assisted-by: Claude:claude-opus-5-5`) and push. Then:
  - **Dispatch:** `measure-full` with `waybill_ref=1688-defined-symbol-fingerprints` and `base_ref=main`.
  - **Join:** write `M/join_after.py`, comparing T004's prediction with `branch.cdx.json` per file and library, plus a whole-document diff against `base.cdx.json` of components and of dependency relationships. Relationships may change only where a removed fingerprint component was their source or target (FR-005).
  - **Record in `M/after.md`:**
    - SC-001: `librocprof-sys.so.1.7.0` is no longer among `pkg:generic/sqlite`'s source files, and `librocm_sysdeps_sqlite3.so` still is;
    - SC-003: every other change is one T004 predicted;
    - SC-005: three branch runs identical once serial and timestamp are masked.
- [ ] T016 Dispatch `census-defined.yml` with `waybill_ref=1688-defined-symbol-fingerprints` and `base_ref=main` (SC-002, SC-003). Write `M/join_roots.py`, which compares per root and file:
  - the probe's defined-only prediction (T003) with the fingerprint identifications in the branch's document;
  - the base document's identifications with the probe's any-symbol matches, as a control that the base scan identifies what the probe predicts it does today.

  Record per root in `M/after.md`: real copies kept (expected: all), import-only identifications removed (expected: all those T003 listed), and anything else, file by file. Roots waybill cannot scan whole, if any, are named with the reason.
- [ ] T017 Dispatch `public-corpus.yml` with `branch=1688-defined-symbol-fingerprints` and `regen_goldens=true`. Verify `scanned commit:` is the branch head, and that all regenerated files equal the committed ones (SC-004). Record the result in `M/after.md`.
- [ ] T018 Close-out:
  - **Follow-ups:** file one only if T003 found Mach-O or PE files spec 1685's 15 would match (FR-007).
  - **Then:** privacy-grep the branch diff and the fixture-repository commits, tick the tasks, and open the PR with "Refs #1814, #1527, #1543", noting #1825, and the attribution line.

## Dependencies

- **Measurement first:** T001 → T002 → T003 → T004. T005 and T006 are independent of them.
- **US1:** T007 → T008, then T009.
- **US2:** T010 and T011 need T007; T010 needs T005 for its PE case.
- **Polish:** T012 runs alongside the code. T013 needs T008–T011. T016 needs T002's workflow inputs. T013 → T014 → T015 → T016 → T017 → T018.
- **Code before prediction:** T007 starts only after T004 is committed, so the prediction cannot be fitted to the code.

## Parallel examples

- T005 (PE builder) and T006 (test audit) alongside T001–T004.
- T012 (docs) alongside Phases 3 and 4.

## Implementation strategy

**MVP:** Phases 1–3. The import-only identifications are gone, measured against a prediction made first. US2 then locks in that no real copy is lost, in all three formats and on the corpus path. One PR, one gate.
