# Tasks: Binary hashes in the hash fields, and CMake's other version-file spellings

**Input**: `specs/1711-binary-hashes-version-files/` (spec, plan, research R1–R9, data-model, contracts/, quickstart, measurements/base.md)
**Base commit**: `d26b5360`. Tests are requested by the spec (FR-014 to FR-016, SC-001 to SC-007).

**Rules for every task:**
- **Synthetic fixtures only:** `waybill-fixture-*` binaries and CMake files. No third-party file is committed.
- **The SDK** is measured on the local sha256-verified copy (`scratchpad/rocm-local/vol/sdk`), with `measurements/hash_coverage.py`, `measurements/hashless_per_document.py` and spec 1709's `sdk_timing.sh`. Only counts are committed.
- **Predictions first:** every count is predicted (research R7, `measurements/baselines-predicted.tsv`) before its run, then marked held or failed, and each failure is explained.
- **Python** as `python3 -I -B`. Never pipe a check through `head`. Mutations are restored with `cp` and checked with `cmp`.
- **Exhaustive matches** on `RecordKind` (Principle IV). No new `unwrap` outside `#[cfg(test)]`.
- **The gate** runs with no `+toolchain` (#1189), through `scripts/gate.sh` with both `--expect` patterns.
- **No commit after the final corpus run.** Every task is ticked before it is dispatched; its result goes in the PR description.

## Phase 1: Setup

- [x] T001 Copy the base binary built at `d26b5360` (`scratchpad/sdk1711/base/waybill`, the build `measurements/base.md` used) to `target/release/waybill-base-1711`. Confirm no source diff since `d26b5360` (`git diff --stat d26b5360 -- waybill-cli waybill-common` empty). Record commit, toolchain and host in `specs/1711-binary-hashes-version-files/measurements/environment.md`.

## Phase 2: Foundational (blocks every story)

- [x] T002 Write `waybill-cli/tests/binary_hashes_version_files.rs`: a three-format scan harness (copy the shape of `tests/llvm_runtime_ownership.rs`: update switch `WAYBILL_UPDATE_BINARY_HASHES_VERSION_FILES`, baselines under `tests/fixtures/binary_hashes_version_files/`, `<root>` masked). Builders come from `tests/common/installed_lib.rs`:
  - ELF: `elf_shared_lib`, `elf_with_dynamic`;
  - device code: `amdgpu_code_object`; the offload-bundle and bitcode builders used by `tests/gpu_device_code.rs`, moved into `common` if they are local to that file;
  - static libraries: the `ar` builder from `tests/shipped_binaries_complete.rs`;
  - archives: a tar.

  Add a CMake package writer taking the version-file name, the version text, the config file name, the config body and the export set's locations. Give the harness a helper `hash_entries(docs, purl) -> (cdx, spdx23, spdx3)` that returns each format's SHA-256 values for one component.
- [x] T003 Add these trees to the harness:
  - `hashes_elf`: an unowned ELF shared library and an ELF executable;
  - `hashes_device`: an AMDGPU code object, an uncompressed and a compressed offload bundle, and an LLVM bitcode file with an `amdgcn` triple;
  - `hashes_already`: a static library and a tar archive (FR-003 control);
  - `hashes_copies`: two identical copies of one library in one directory (spec 1709 fold), and the same name and bytes in a second directory (dedup);
  - `hashes_test_input_copy`: a shipped library at `lib/`, and an identical copy at `share/waybill-fixture/tests/` (a parent component in `binary::discover::TEST_INPUT_DIRS`: `test`, `tests`, `unittests`, `Inputs`), which the binary tier skips (research R3);
  - `lockfile_only`: a `Cargo.toml` plus `Cargo.lock` project with no binary and no CMake file (FR-014 control);
  - `spell_config_dash_version`: `waybill-fixture-aConfig.cmake` with `waybill-fixture-aConfig-version.cmake` (`1.2.3`), and an export set naming a shipped `lib/libwaybill-fixture-a.so.1`;
  - `spell_dash_config_Version`: the same shape for `waybill-fixture-b-config.cmake` with `waybill-fixture-b-configVersion.cmake` (`2.3.4`);
  - `spell_known_two`: the two spellings read today, with the same export-set shape (control);
  - `spell_both_differ`: `waybill-fixture-dConfigVersion.cmake` (`1.0`) and `waybill-fixture-dConfig-version.cmake` (`2.0`) in one directory;
  - `spell_wrong_case`: `waybill-fixture-eConfig-Version.cmake` (`9.0`) beside an export set;
  - `spell_computed`: `waybill-fixture-fConfig-version.cmake` setting `PACKAGE_VERSION` from a variable;
  - `include_literal`: `waybill-fixture-c-config.cmake` containing `include(${CMAKE_CURRENT_LIST_DIR}/waybill-fixture-c-version.cmake)` and an export set naming a shipped library; the version file sets `3.4.5`;
  - `include_quoted`: the same with the argument in double quotes;
  - `include_absent`: `waybill-fixture-g-version.cmake` present, but the config never includes it;
  - `include_variable`: `include(${waybill-fixture-h_DIR}/waybill-fixture-h-version.cmake)`;
  - `include_outside`: `include(${CMAKE_CURRENT_LIST_DIR}/../waybill-fixture-i-version.cmake)` and `include(${CMAKE_CURRENT_LIST_DIR}/sub/waybill-fixture-i-version.cmake)`;
  - `include_targets_file`: `include("${CMAKE_CURRENT_LIST_DIR}/waybill-fixture-jTargets.cmake")` only;
  - `include_and_named`: a config including `waybill-fixture-k-version.cmake` (`1.0`) beside `waybill-fixture-k-config-version.cmake` (`2.0`);
  - `include_in_block`: the include inside an `if()` block;
  - `guard_stray_module`: an export set naming a shipped library, no version record, and a module `WaybillFixtureSetupVersion.cmake` beside it;
  - `guard_empty_version`: an export set beside `waybill-fixture-m-config-version.cmake` with `set(PACKAGE_VERSION "")` (rdc's shape).
- [x] T004 Save every tree's three documents as baselines **before any production change** (`WAYBILL_UPDATE_BINARY_HASHES_VERSION_FILES=1`, at a tree whose only diff from `d26b5360` is the new test file). In `measurements/predictions.md`, write for each tree what changes and why:
  - hashes trees: the exact number of components gaining one SHA-256, per format;
  - CMake trees: records added, locations attached, C225 keys moved, C261 present or absent;
  - `lockfile_only` and `hashes_already`: byte-identical. Every other tree ships a library and gains its hash. (Corrected when written: `measurements/predictions.md`.)

## Phase 3: User Story 1 — A binary's hash is where consumers read hashes (P1) 🎯 MVP

**Goal**: every `file-sha256` component carries that SHA-256 in all three formats (FR-001 to FR-006).
**Independent test**: `hashes_*` trees: one SHA-256 per component, equal to the PURL's digest, in every format.

- [x] T005 [US1] In `waybill-cli/src/scan_fs/binary/entry.rs`, set `hashes: vec![hash]` in `make_file_level_component_hashed` and `make_device_code_component`. Delete `with_sha256_placeholder`, its trait or impl block, and its comment (FR-006). `rg -n "with_sha256_placeholder" waybill-cli` must then count 0.
- [x] T006 [US1] Assertions in `waybill-cli/tests/binary_hashes_version_files.rs`:
  - FR-001/FR-002: in `hashes_elf` and `hashes_device`, each `file-sha256` component has exactly one SHA-256 entry per format, equal to the PURL digest and to the file's own `sha256`, computed in the test.
  - FR-003: `hashes_already` matches its baseline byte for byte. In `hashes_copies`, the folded component and the deduplicated one each carry one entry.
  - FR-004: `hashes_elf` with `--no-hashes` has no hash on any component.
  - FR-005: in `hashes_elf`, each changed component's JSON minus its hash field equals the baseline's.
  - Research R3: in `hashes_test_input_copy`, the file-tier outcome for the copy is stated: covered, and absent as a file-tier component.
  - Principle V: `hashes_elf`'s and `hashes_device`'s CycloneDX documents validate against the 1.6 schema and, scanned with `--cyclonedx-version 1.7`, against the 1.7 schema (`tests/common/cdx_schema.rs`). Their SPDX 3 documents pass `spdx3-validate` when it is installed (milestone 078's helper, skipped with a printed marker otherwise).
- [x] T007 [US1] Run `cargo nextest run --workspace --no-fail-fast --color never` with no update variable. List every failing test in `measurements/goldens.md` against the 13 suites predicted in `plan.md`, plus any unit test. A failure outside the prediction is investigated before any regeneration.
- [x] T008 [US1] Regenerate the 13 suites, each through its own variable (`plan.md` "Structure decision"). Run `pkg_alias_binding_us1` alone under `WAYBILL_UPDATE_CDX_GOLDENS`. Write `specs/1711-binary-hashes-version-files/measurements/check_baseline_churn.py`: for every changed baseline, the only difference from `git show HEAD:<file>` is added SHA-256 entries on `file-sha256` components, numbering exactly `baselines-predicted.tsv`'s count for that file and format. Every file in the TSV changed; no other file changed. Record the result in `measurements/goldens.md`.
- [x] T009 [US1] Fix any unit test that asserted an empty `hashes` on a binary entry (found at T007), and record each one in `measurements/goldens.md` with the reason.

**Checkpoint**: US1 complete. Hashes in all formats; 217 baselines changed exactly as predicted.

## Phase 4: User Story 2 — The coverage document measures hash coverage (P2)

**Goal**: the CISA rows 12 and 13 state the share, and I17 checks the binding claim (FR-007, FR-008).
**Independent test**: the recipes print `<with> of <total>`; I17 fails on a document with a hashless `file-sha256` component.

- [x] T010 [P] [US2] In `docs/cisa-2026-coverage.md` Appendix A, replace the element 12 and 13 recipes with `contracts/cisa-hash-recipes.md`'s. Each must print nothing when no component has a hash. Run each on `scratchpad/sdk1711/base/out/*` (predicted `file-sha256` line: 824 of 2,692 in every format) and on the T023 output (predicted 2,692 of 2,692), and on a no-hash document (`hashes_elf --no-hashes`), recording the output in `measurements/cisa-recipes.md`. Run `cargo nextest run -p waybill --test cisa_2026_coverage_matrix`.
- [x] T011 [P] [US2] Rewrite rows 12 and 13 of the table in `docs/cisa-2026-coverage.md` (research R8): what carries a hash and what by nature cannot. The SDK share is filled in from T020.
- [x] T012 [US2] Add invariant I17 per `contracts/i17-file-hash-present.md`:
  - code: `waybill-cli/tests/corpus_harness_195/invariants/checks/file_hash_present.rs` and its registration in `checks/mod.rs` and `invariants/mod.rs`;
  - docs: the table row and section in `docs/reference/sbom-invariants.md`;
  - cases: n/a on a document with no `file-sha256` component; a violation on a hashless one and on a repeated one; a pass on `hashes_elf`'s documents (unit tests beside the checker, built from small JSON values).
- [x] T013 [US2] Find how the corpus harness evaluates invariants on committed goldens locally (`rg -n "evaluate_cell|REGISTRY" waybill-cli/tests`). Predict I17's outcome per target: `image-postgres16` violation on the committed golden (one hashless ELF) until T014; n/a on the other 27. Find any registry of invariants by `rg -n "must.pass|MUST_PASS|invariant-declarations" waybill-cli/tests` (no `invariant-must-pass.toml` exists under `tests/corpus_harness_195/` at the base). If a declarations or must-pass file has to list the new invariant, update it, with the reason in `measurements/goldens.md`.
- [x] T014 [US2] Commit and push US1+US2, then dispatch `gh workflow run public-corpus.yml -f branch=1711-binary-hashes-version-files -f regen_goldens=true`.
  - Before reading it, predict: only `image-postgres16`'s three goldens change, one ELF gaining one SHA-256 each.
  - Check the run's `scanned commit:` line.
  - Download `corpus-goldens-regen` and compare all 84 files to the branch with `check_baseline_churn.py`. Commit only the three `image-postgres16` files, verified as predicted.
  - Record in `measurements/goldens.md`. This runs in the background while Phases 5 and 6 proceed.

**Checkpoint**: US2 complete.

## Phase 5: User Story 3 — Every version-file spelling CMake reads is read (P3)

**Goal**: four spellings, exact case, `-version` first (FR-009 to FR-011).
**Independent test**: the `spell_*` trees.

- [x] T015 [US3] In `waybill-cli/src/scan_fs/package_db/installed_lib/mod.rs`, extend `classify_name`'s suffix list to `ConfigVersion.cmake`, `Config-version.cmake`, `-config-version.cmake`, `-configVersion.cmake`, matched with exact case. Unit tests in the same file:
  - each of the four spellings gives `(CmakeVersion, stem)`;
  - `FooConfig-Version.cmake` and `fooconfigversion.cmake` give `None`;
  - `Config-version.cmake` alone gives `None`;
  - `FooConfig-version.cmake.in` gives `None`;
  - `wanted_metadata` accepts the new names.
- [x] T016 [US3] In `installed_lib/mod.rs::finalize`, drop a record whose file is `<X>Version.cmake` when `<X>-version.cmake` is also among the matched paths in the same directory (research R4, data-model rule 2). Add a unit test with both present and differing versions.
- [x] T017 [US3] Assertions in `tests/binary_hashes_version_files.rs`:
  - `spell_config_dash_version` gives `pkg:generic/waybill-fixture-a@1.2.3` with the library attached and the file edge;
  - `spell_dash_config_Version` gives `pkg:generic/waybill-fixture-b@2.3.4`;
  - `spell_both_differ` gives exactly one record, at `2.0`;
  - `spell_known_two` differs from its baseline only by hashes; `spell_wrong_case` becomes a versionless package (CMake reads no wrong-case file), per `predictions.md`;
  - `spell_computed` gives C225 `skipped.computed-version` +1 and `version-file-present` as predicted, with no invented version.
  - SC-007: the four spellings give the same record from identical packages (`a`, `b`, and the two known ones, compared with the name masked).

**Checkpoint**: US3 complete.

## Phase 6: User Story 4 — A version file the config includes (P3)

**Goal**: FR-012 and C261; the guard of FR-013.
**Independent test**: the `include_*` and `guard_*` trees.

- [x] T018 [US4] In `installed_lib/targets.rs`, add `Parsed.version_includes: Vec<String>`. `parse` records each **top-level** `include` (block depth counted as in `cmake_version::parse`) whose single argument, quoted or not, is exactly `${CMAKE_CURRENT_LIST_DIR}/<f>`, where:
  - `<f>` has no `/`, `$` or `..`;
  - `<f>` ends `-version.cmake` or `Version.cmake`, exact case.

  Unit tests cover: unquoted, quoted, another variable, a subdirectory, `..`, a targets file, an include inside `if()`, and an include with two arguments.
- [x] T019 [US4] In `installed_lib/mod.rs`:
  - add `Record.included_by: Option<PathBuf>`, set to `None` by `read_record`;
  - in `finalize`, for each `PackageConfig` targets file whose `parsed.version_includes` names a file, resolve it in the config's directory with `location::resolve_in_root`, read it with `read_record` under the config's stem (`targets::classify_config`), and set `included_by` to the config path;
  - skip the include when a record from one of the four names already exists for that stem in that directory (data-model rule 3).

  The config is read once: reuse the text `read_targets` already parsed.
- [x] T020 [US4] C261 `waybill:cmake-version-included-by`:
  - in `installed_lib/resolve.rs::entry`, add it to `extra_annotations` when `l.record.included_by` is `Some`, as the config path relative to the scan root with `/` separators;
  - parity extractors: add `c261_cdx`, `c261_spdx23` and `c261_spdx3` and the `ParityExtractor` row (`SymmetricEqual`, not order-sensitive) in `waybill-cli/src/parity/extractors/{cdx,spdx2,spdx3,mod}.rs`;
  - add the row to `docs/reference/sbom-format-mapping.md` per `contracts/c261-cmake-version-included-by.md`.
- [x] T021 [US4] In `installed_lib/resolve.rs`, replace `has_version_file(dir)` with a set of directories holding a CMake version record of any outcome, included records counted, passed into `attach_exported_targets` (research R6). Update C225's description of `version-file-present` in `docs/reference/sbom-format-mapping.md`. Unit test: a directory holding only `WaybillFixtureSetupVersion.cmake` is not guarded; one with an empty-version record is. *(Done as an integration test, `s1711_us4_only_a_version_record_guards`, over `guard_stray_module`, `spell_wrong_case` and `guard_empty_version`: the guard needs `resolve`'s whole Phase 1 input, which no unit test in `resolve.rs` builds.)*
- [x] T022 [US4] Assertions in `tests/binary_hashes_version_files.rs`:
  - `include_literal` and `include_quoted` give `pkg:generic/waybill-fixture-c@3.4.5`, with C261 equal to `lib/cmake/waybill-fixture-c/waybill-fixture-c-config.cmake` in all three formats, the library attached and the file edge present;
  - `include_absent`, `include_variable` and `include_in_block` give spec 1710's versionless package with no C261; `include_outside` and `include_targets_file` differ from baseline only by hashes;
  - `include_and_named` gives one record at `2.0` (the named file) with no C261;
  - `guard_stray_module` gives a versionless package (spec 1710) where the baseline counted `version-file-present`;
  - `guard_empty_version` differs only by its hash and still counts `version-file-present` 1.
  - Spec 1710's `guard_version_file` tree: its `Config-version.cmake` is now read; `s1710_us1_the_guards_make_no_versionless_package` is updated to assert the G1 record, and the guard case moves to `guard_empty_version` (`predictions.md`).

**Checkpoint**: US4 complete.

## Phase 7: Polish & cross-cutting

- [x] T023 SDK after-run: build release, then scan the SDK in three formats exactly as `measurements/base.md` did. Check every research R7 prediction in `measurements/sdk-after.md` (held or failed, failures explained):
  - with `hash_coverage.py` and `hashless_per_document.py`: hashless 1,868 → 0 per format; hash share 928/3,982 → 2,796/3,984; file tier 104;
  - the two new records and their PURLs; C261 on `rocprofiler-systems` only;
  - the C225 keys;
  - sizes against the +1% to +2% prediction.

  Fill T011's share.
- [x] T024 Timing: run spec 1709's `sdk_timing.sh` (3 runs each, base and branch alternating) and record min, median and max in `measurements/sdk-after.md` (SC-008).
- [x] T025 Mutations, each restored with `cp` and checked with `cmp`. Each must be killed by a named test. Record in `measurements/mutations.md`; copy spec 1709's `mutate.py` to `measurements/mutate.py`.
  - (a) `make_file_level_component_hashed` back to `Vec::new()`;
  - (b) `make_device_code_component` back to `Vec::new()`;
  - (c) the hash pushed twice;
  - (d)–(e) each new suffix removed;
  - (f) the suffixes matched case-insensitively;
  - (g) the `-version` precedence inverted;
  - (h) the include rule accepting any variable;
  - (i) the include rule accepting any file name;
  - (j) includes read inside blocks;
  - (k) the old `has_version_file` restored;
  - (l) C261 not emitted;
  - (m) I17's equality check removed.
- [x] T026 [P] Docs: a `CHANGELOG.md` `[Unreleased]` entry, and a hand-written "Recent Changes" entry in `CLAUDE.md`. In `docs/architecture/scanning.md`, add a line on version-file spellings and included version files if that file describes `classify_name`; check with `rg -n "ConfigVersion" docs/architecture`.
- [x] T027 Gate: `./scripts/gate.sh --expect '>>> all pre-PR checks passed\.' --expect '^ +Summary \[ *[0-9.]+s\] [1-9][0-9]* tests? run: [1-9][0-9]* passed( \([0-9]+ slow\))?(, [0-9]+ skipped)?$' prepr -- ./scripts/pre-pr.sh`. Read both expected lines and the doctest `ok. N passed; 0 failed` lines. FR-017: `git diff --stat d26b5360 -- Cargo.lock '*Cargo.toml'` is empty.
- [x] T028 Push, open the PR (body from `quickstart.md` and the measurements; ends with the attribution line), and enumerate every CI job's conclusion.
- [x] T029 Final corpus run at the PR head: `gh workflow run public-corpus.yml -f branch=1711-binary-hashes-version-files -f regen_goldens=true`. Predict 0 changed goldens (T014 committed `image-postgres16`'s) and I17 passing on `image-postgres16`. Check `scanned commit:` equals the PR head and read "Goldens changed by this regen". Put the result in the PR description (`gh pr edit --body-file`), with no commit. *(Ticked in the last commit before the dispatch, so the run scans the PR head.)*

## Dependencies

- T001 → T002 → T003 → T004 (baselines before any production change).
- US1 (T005–T009) → US2 (T010–T014): the I17 cases and the corpus regen need the hashes.
- US3 (T015–T017) can follow T004 independently of US1/US2; it touches only `installed_lib/mod.rs` and the test file.
- US4 depends on US3 (T016's per-directory handling, and the shared `finalize`).
- T021 (guard) depends on T019 (included records count as version records).
- Polish depends on all stories. T029 runs last.

## Parallel opportunities

- T010 and T011 (docs) run alongside T012 (invariant code).
- T014's corpus run proceeds in the background through Phases 5 and 6.
- T026 runs alongside T023–T025.

## Implementation strategy

MVP is US1 alone: the hashes in every format, with the 217 baselines verified. US2 makes the coverage claim honest and checked. US3 and US4 are small reader changes, measured on one SDK package each.
