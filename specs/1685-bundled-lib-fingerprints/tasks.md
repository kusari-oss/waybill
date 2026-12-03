# Tasks: Symbol fingerprints for common bundled C libraries (spec 1685)

**Input**: `specs/1685-bundled-lib-fingerprints/`: spec.md, plan.md, research.md (R1–R10), data-model.md, contracts/fingerprints.md, quickstart.md.

**Tests**: requested by the spec (Testing, SC-007), so they are included.

**Paths**: `M/` = `specs/1685-bundled-lib-fingerprints/measurements/`; `B/` = `waybill-cli/src/scan_fs/binary/`.

**Constraints for every task:**
- **The ROCm SDK** is measured only in `kusari-sandbox/waybill-fixture-therock-sdk` CI, never fetched or scanned locally.
- **Python** runs as `python3 -I -B`.
- **Fixtures** use synthetic `waybill-fixture-*` file names and sonames. Symbol names are each library's real public API.
- **Unwrap in tests:** `#[cfg_attr(test, allow(clippy::unwrap_used))]` on test modules.

## Phase 1: Measure first (FR-001; blocks every design value)

- [X] T001 Write the probe `M/fingerprints.py` (research R1). It reads every ELF file under the given roots through `readelf --dyn-syms -W` and `readelf -d` only, never waybill code.
  - **Per file, it emits JSON with:**
    - path, soname, symbol version names;
    - for each library in `M/api/*.txt`: the pinned API symbols the file **defines** and those it only **imports**;
    - for each of the existing 7 fingerprints (copied verbatim from `B/symbol_fingerprint.rs`), whether it matches on defined symbols, and whether it matches on imports alone.
  - **Header:** the date, the probe's sha256, and every input file's sha256.
- [X] T002 Write `M/extract_api.py` (research R2).
  - **Inputs:** for each of the 15 libraries, it fetches the upstream file listed in R2 at a release tag chosen and pinned here, and parses it by its form.
  - **Outputs:**
    - `M/api/<slug>.txt`, sorted and unique;
    - `M/api-sources.md`, with the URL, tag, file and sha256 for each.
  - **Deferrals (FR-008):** a library whose file is missing or cannot be parsed without a C preprocessor is listed as deferred, with the reason.
- [X] T003 In the fixture repository (`scratchpad/fixture-therock`):
  - **Add the files:** copy `M/fingerprints.py` and `M/api/` to `census/`, keeping the probe's sha256 identical, and add `.github/workflows/census-fingerprints.yml`.
  - **What the workflow does:**
    - installs binutils;
    - runs the probe over the SDK fixture tree (`sdk.json`);
    - runs it over the runner's `/usr/lib` and `/usr/bin` (`runner.json`);
    - uploads both.
  - **Then:** push, dispatch, download to `scratchpad/fp-census/`, and record the run ID, the file counts and the probe sha256 in `M/census.md`.
- [X] T004 Write `M/join_gap.py` (FR-001b). It joins `sdk.json` with `main`'s `measure-full` `base.cdx.json` by path (`waybill:source-files`).
  - **For each file defining ≥ 3 of a library's pinned API, record:**
    - the components naming it, with `evidence_kind`, purl and version;
    - whether an installed-library record lists it;
    - whether it is OS-owned.
  - **Write to `M/census.md`:**
    - the unidentified copies per library (SC-001's before count);
    - the existing 7's import-only matches (FR-012).
  - **STOP POINT (plan):** if no SDK copy of any of the 15 libraries is unidentified, report to the user before Phase 2.
- [X] T005 Write `M/corpus_census.py`, which runs the probe locally.
  - **Inputs:**
    - the cached corpus trees under `~/.cache/waybill/corpus/`;
    - the `image-postgres16` root filesystem, from `docker export` of the golden's pinned image, with `readelf` run in a `debian` container. macOS has no `readelf`.
  - **Output:** `scratchpad/fp-census/corpus.json`.
- [X] T006 Write `M/select.py`, which applies research R5 over `sdk.json`, `runner.json` and `corpus.json`.
  - **For each library:** the symbol set (prefix-restricted, defined by every true copy, up to 12), the required count (the smallest at which every true copy matches and no other file does; at least 6), or deferral.
  - **Outputs:**
    - **Deferral (FR-008):** a library with no measured true copy on the SDK, the runner or the corpus is deferred, with the reason.
    - `M/selection.md`: per library, the symbols with reasons, the required count, and the record names (R6). Record names are checked against the names spec 1531 records actually carry in `base.cdx.json`.
    - `M/precision.md`: every match, classified true or false with its evidence (soname, file name, API fraction).
- [X] T007 Write `M/predict_goldens.py` (FR-001d). For each golden under `waybill-cli/tests/fixtures/public_corpus/`, it predicts every component added or changed by the selected fingerprints, using the rule in research R1. Write the predictions and the final library list (with any deferrals) to `M/census.md`, before any code change.

**Checkpoint:** every value in data-model's `BundledFingerprint` is fixed by `M/selection.md`.

## Phase 2: Foundation

- [X] T008 [P] Add `defined_symbols: Vec<String>` to `BinaryScan` (`B/entry.rs`) and fill it in `B/scan.rs` beside `symbol_names` (research R3): ELF `.dynsym` entries that are not undefined. It stays empty for Mach-O and PE.

  Unit tests `s1685_defined_symbols_*` in `B/scan.rs` cover:
  - defined vs. undefined on an ELF built with `elf_shared_lib_with_dynsym`;
  - that `symbol_names` is unchanged;
  - that a Mach-O file's `defined_symbols` is empty.
- [X] T009 [P] Create `B/bundled_fingerprints.rs` with `BundledFingerprint`, `Provenance` and `BUNDLED_LIBRARIES`, filled from `M/selection.md` and `M/api-sources.md`, and register it in `B/mod.rs`.
  - **Table tests (`s1685_table_*`):** symbols sorted, unique and at most 12; `6 ≤ required ≤ symbols.len()`; `record_names` non-empty; `library` equals `CuratedLibrary::slug()` where `CuratedLibrary::from_slug(library)` exists; provenance fields non-empty, with each `sha256` 64 hex digits.
  - **Guard:** a count test whose comment names spec 1685 and says what a new entry needs.
- [X] T010 [P] Add `elf_bundled_lib(soname, defined, undefined, private_version)` to `waybill-cli/tests/common/installed_lib.rs` (research R10). It produces an ELF shared library with a `.dynamic` `DT_SONAME`, a `.dynsym`/`.dynstr`, and a `.gnu.version_d` defining the private version.
  - **Built from:** `elf_with_tables` and `elf_with_dynamic`.
  - **Self-test:** a test reading it back through `object` checks the soname, the defined and undefined counts, and the version-definition name.

## Phase 3: User Story 1 — a renamed bundled library is identified (P1) 🎯 MVP

**Goal**: a file defining at least `required` of a bundled library's symbols is identified as `pkg:generic/<library>`, with no version.
**Independent test**: a `libwaybill-fixture_<x>.so.N` with a private symbol version, exporting one library's selected symbols, yields that component in all three formats.

- [X] T011 [US1] Implement `match_defined(defined: &[String]) -> Vec<SymbolFingerprintMatch>` in `B/bundled_fingerprints.rs`:
  - `target_purl = pkg:generic/<library>`, `corpus_sha_annotation: None`;
  - `also_matched` among this table's matches on overlapping symbols, using the existing FR-013 rule, sorted;
  - output in table order.

  Unit tests `s1685_match_*` cover: at the required count; one below it; two libraries in one file; and that the output is independent of the input symbol order.
- [X] T012 [US1] Wire it into `B/mod.rs`, after the existing fingerprint scan, at the `symbol_matches` loop (`B/mod.rs:1024`):
  - the table is matched on `scan.defined_symbols` regardless of `external_corpus`;
  - each match goes through the existing `by_library` corroboration, then `symbol_match_to_entry`.

  Add the INFO line `binary tier bundled-library fingerprints` (`matched`, `corroborated`, `per_library`) to `TierTiming`. Its `merged` / `name_unrelated` / `ambiguous` counts are filled by T016.
- [X] T013 [US1] Write integration tests in `waybill-cli/tests/bundled_fingerprints.rs` (`s1685_us1_*`):
  - **Identification, for every selected library:** a fixture built with T010's helper (renamed soname, private version, the selected symbols) gives one `pkg:generic/<library>` component with no version, `waybill:fingerprint-symbols-matched` = `n/n`, and `assert_parity` across CycloneDX, SPDX 2.3 and SPDX 3.
  - **Corroboration:** a fixture also carrying liblzma's curated version string gives one versioned `liblzma` component carrying `waybill:fingerprint-symbols-matched`, not two components.
  - **The external corpus:** with the external corpus opted in, the new table still applies (FR-005). Use `WAYBILL_FINGERPRINTS_CORPUS=1` with `--offline` and a cache miss, through the shared `EnvGuard`. Before writing it, verify the variable names in `B/fingerprints/mod.rs` and `B/fingerprints/cache.rs`; only `WAYBILL_FINGERPRINTS_CORPUS` (`mod.rs:140`) has been seen so far.
  - **Byte-identity (FR-009):** no test-only switch. FR-009 is verified by T021: every golden with no predicted change stays byte-identical. The existing golden tests also cover it.

**Checkpoint**: US1 is done; renamed copies are identified.

## Phase 4: User Story 3 — fingerprints do not misidentify (P1)

**Goal**: no identification from too few symbols, from imports, or from another library.
**Independent test**: the fixtures below produce no component for the target library.

- [X] T014 [US3] Write integration tests in `waybill-cli/tests/bundled_fingerprints.rs` (`s1685_us3_*`):
  - **Below the required count:** a file defining `required − 1` of a library's symbols gives no component.
  - **Imports only (FR-012):** a program importing every selected symbol and defining none gives no component.
  - **The existing 7 unchanged:** a program importing zlib's 10 symbols still yields `pkg:generic/zlib`, as today.
  - **Two libraries in one file:** one shared library defining both zstd's and expat's selected symbols gives both components.
  - **Determinism:** a library's symbols defined in reverse order give the same document (SC-006 in miniature).

## Phase 5: User Story 2 — a library already identified is not duplicated (P1)

**Goal**: a fingerprint match on a file an installed-library record lists becomes evidence on the record's component.
**Independent test**: a bundled libdrm with a pkg-config record listing the file gives exactly one libdrm component, with the record's version.

- [X] T015 [US2] Extend `waybill-cli/src/scan_fs/library_identity.rs` (research R7). `findings()` also yields a finding for each entry with `evidence_kind = "symbol-fingerprint"` whose `name` is a `BUNDLED_LIBRARIES` library, matched against the records that list its file and qualifying by `record_names`.
  - **`reconcile()` on `merge`:** the fingerprint entry takes the record's purl, name and version. `depends` are rewritten as for curated merges.
  - **Other verdicts:** no change.
  - **`renamed` (FR-013):** exactly one record lists the file, its `extra_source_paths` are that file alone, and its name is not in `record_names`. The record's purl and name become `pkg:generic/<library>@<record version>`, C253 `waybill:record-declared-name` holds its old name, and the fingerprint entry takes the same purl.
  - **Return:** the counts for T012's line.
  - **Unit tests `s1685_reconcile_*`:** merge; renamed; a record matching two library files is not renamed; `name-unrelated`; `ambiguous`; no record; and that existing curated findings are unchanged.
- [X] T016 [US2] Write integration tests in `waybill-cli/tests/bundled_fingerprints.rs` (`s1685_us2_*`), with a `libdrm.pc` record (spec 1531 fixture helpers) whose library files include a fingerprinted `libwaybill-fixture_drm.so.2`:
  - **Merge:** exactly one libdrm component; its purl and version are the record's; it carries `waybill:fingerprint-symbols-matched` and the record's `waybill:source-mechanism`; `assert_parity` holds.
  - **Two qualifying records:** two components (`ambiguous`).
  - **A renamed record (FR-013):** a `waybill-fixture_blkid.pc` record (declared name not `blkid`) listing only the fingerprinted file gives one `pkg:generic/libblkid@<record version>` component, with C253 holding the declared name and `assert_parity` holding.
  - **A record matching two library files:** not renamed; the fingerprint component stays separate.

  Fill T012's `merged` / `name_unrelated` / `ambiguous` counts.

## Phase 6: Polish and verification

- [X] T016a [US2] Add catalog row C253 `waybill:record-declared-name` (component scope, string, `SymmetricEqual`) in `docs/reference/sbom-format-mapping.md`, with its parity extractor in the same change (the gate is in the lib target), and its emission in all three formats through the existing annotation channel.
- [X] T017 Mutations, recorded in `M/mutations.md`. Each is reverted with `cp` and `cmp`, never `git checkout`, and the build is redone afterwards.
  - **M1:** `required` compared with `>` instead of `>=`. Expect T013's identification tests to fail.
  - **M2:** the new table matched on `symbol_names` instead of `defined_symbols`. Expect T014's imports-only test to fail.
  - **M3:** the `merge` branch in `reconcile()` skipped for fingerprint entries. Expect T016's merge test to fail.
  - **M4:** `by_library` corroboration skipped for the new table. Expect T013's corroboration test to fail.
  - **M5:** the `renamed` guard (matched library files are that file alone) removed. Expect T016's two-file record test to fail.
- [X] T018 [P] Docs:
  - `docs/reference/binary-identity.md`: the bundled-library table, the defined-symbol rule, reconciliation, the counters line;
  - `CHANGELOG.md`: an Unreleased entry;
  - `CLAUDE.md`: a Recent Changes line, added by hand.
- [X] T019 Check that `git diff main -- Cargo.lock` adds no package (FR-011). Then run the full gate (`./scripts/gate.sh … prepr -- ./scripts/pre-pr.sh`, both `--expect` patterns). Require `GATE_RESULT=pass` and the `Summary` line.
- [ ] T020 Privacy-grep the diff, commit (`Assisted-by: Claude:claude-opus-5-5`) and push. Then:
  - **Dispatch:** `measure-full` with `waybill_ref=1685-bundled-lib-fingerprints` and `base_ref=main`.
  - **Join:** write `M/join_after.py` (`sdk.json` against `branch.cdx.json`).
  - **Record in `M/after.md`:**
    - SC-001: every copy T004 found unidentified, of a library that got a fingerprint, is now identified; deferred libraries are listed with their reasons and unidentified-copy counts;
    - SC-002, SDK side: 0 false identifications per `M/precision.md`'s classes;
    - SC-003: no duplicate identities;
    - SC-005: the bound, using the `symbols_ms` change. Record whether `symbols_ms` is wall time or summed across threads, and report the wall-clock difference beside it;
    - SC-006: three branch runs identical once serial and timestamp are masked;
    - the counters line.
- [ ] T021 Dispatch `public-corpus.yml` with `branch=1685-bundled-lib-fingerprints` and `regen_goldens=true`. Verify the log's `scanned commit:` is the branch head, and compare every regenerated golden with T007's predictions (SC-004, 0 mismatches). The predictions contain only matches `M/precision.md` classifies as true, so 0 mismatches is also SC-002's corpus side, and every golden with no predicted change being byte-identical is FR-009. Commit the regenerated goldens only if they differ, and record the result in `M/after.md`.
- [ ] T022 Close-out:
  - **Follow-up issues, only where measured:**
    - the existing 7's import-only matches, if T004 found any (FR-012);
    - `libcurl` vs `curl`, if a measured tree shows the pair (research R6).
  - **Then:** privacy-grep the whole branch diff and the fixture-repository commits, tick the tasks, and open the PR with "Refs #1527, #1543, #1667" and the attribution line.

## Dependencies

- **Measurement before code:** Phase 1 (T001→T002→T003→T004→T005→T006→T007) comes first. T001 and T002 can be written in parallel, but T003 needs both. **T004's stop point** can end the spec before Phase 2.
- **Phase 2:** T008, T009 and T010 are independent `[P]`. T009 needs T006's selection.
- **US1:** T011 needs T008 and T009. T012 needs T011. T013 needs T010 and T012.
- **US3:** T014 needs T012 and reuses T013's file and helpers.
- **US2:** T015 needs T009. T016 needs T012 and T015.
- **Polish:** T017 needs T013–T016; T019 needs everything before it; T020 and T021 can be dispatched together after T019; T022 is last.

## Parallel examples

- **Phase 1:** T001 (probe) and T002 (API extraction) are different files and can be written together.
- **Phase 2:** T008 (`scan.rs`/`entry.rs`), T009 (`bundled_fingerprints.rs`) and T010 (test helper).
- **After T012:** T014 (US3 tests) and T015 (reconciliation) touch different files.
- **Polish:** T018 (docs) alongside T017 (mutations).

## Implementation strategy

- **MVP:** Phases 1–3. Renamed copies are identified, with the measured precision behind every fingerprint.
- **Then:** US3's negative tests lock precision in, and US2 removes duplicates against records.
- **Delivery:** one PR and one gate (spec), after the after-change measurement and the corpus regeneration.
