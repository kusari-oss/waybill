# Tasks: LLVM toolchain runtimes owned by what ships them

**Input**: `specs/1710-llvm-runtime-ownership/` (spec, plan, research R1–R8, data-model, contracts/document.md, quickstart)
**Base commit**: `02d303b1`. Tests are requested by the spec (SC-001 to SC-005).

**Rules for every task:**
- **Synthetic fixtures only:** `waybill-fixture-*` CMake configs, export sets, bitcode, ELF files and `ar` archives. No third-party file is committed.
- **The SDK** is measured on the local sha256-verified copy (`scratchpad/rocm-local/vol/sdk`), with spec 1709's `sdk_measure.sh` and `sdk_timing.sh`. Only counts are committed.
- **Predictions first:** every count is predicted in `measurements/` before its run, then marked held or failed, and each failure is explained.
- **Python** as `python3 -I -B`. Never pipe a check through `head`. Mutations are restored with `cp` and checked with `cmp`.
- **Exhaustive matches** on `RecordKind` (Principle IV). The six string sites of research R5 are each decided explicitly.
- **The gate** runs with no `+toolchain` (#1189), through `scripts/gate.sh` with both `--expect` patterns.

## Phase 1: Setup

- [x] T001 Build the base binary at `02d303b1` as `target/release/waybill-base-1710` (`waybill-main-02d303b1` is the same build: confirm no source diff since). Record commit, toolchain and host in `specs/1710-llvm-runtime-ownership/measurements/environment.md`.

## Phase 2: Foundational (blocks every story)

- [x] T002 Write `waybill-cli/tests/llvm_runtime_ownership.rs`: a three-format scan harness (copied from `tests/shipped_binaries_complete.rs`, update switch `WAYBILL_UPDATE_LLVM_RUNTIME_OWNERSHIP`, baselines under `tests/fixtures/llvm_runtime_ownership/`). Add these builders:
  - a hand-written config writer: `get_filename_component(<V> "${CMAKE_CURRENT_LIST_FILE}" PATH)`, n raises, `add_library(... STATIC IMPORTED)` + `IMPORTED_LOCATION "${<V>}/<rel>"`;
  - an export-set writer with no version file (copy `cmake_record` from `tests/shipped_binaries_complete.rs` without the `ConfigVersion` file);
  - bitcode via `common::installed_lib::llvm_bitcode`;
  - an ELF relocatable object (`ET_REL`) with a `.rodata.str1.1` section holding given strings, and one with the same strings only in `.debug_str`. Extend `common::installed_lib` if no builder exists.
  - an `ar` builder over those objects (copy `ar()` from `tests/shipped_binaries_complete.rs`).
- [x] T003 Add these trees to the harness:
  - `config_versionless`: a hand-written config naming three shipped bitcode files and one that does not ship, one location using a foreign variable, no version file;
  - `config_with_version`: the same config, with a `ConfigVersion.cmake` beside it;
  - `config_generated`: a `configure_package_config_file`-style config (`PACKAGE_PREFIX_DIR`, `ABSOLUTE`, no `IMPORTED_LOCATION`);
  - `exports_versionless`: an export set naming a shipped shared library, no version file;
  - `exports_also_versioned`: a file named by a versionless export set and by a versioned record;
  - `two_versionless`: one file named by two versionless packages;
  - `static_paths_therock`: a TheRock manifest (spec 1705 fixture shape) with a submodule at `compiler/waybill-fixture-llvm`, and a static library whose member `.rodata.str1.1` holds `/__w/x/compiler/waybill-fixture-llvm/src/a.c`;
  - `static_debug_only`: the same path only in a member's `.debug_str`;
  - `static_headers_only`: only `.h` paths;
  - `static_vendored`: a member path under `third_party/waybill-fixture-zz/`;
  - `static_thin`: a thin archive;
  - `search_pairs_versionless`: an in-tree project whose `CMakeLists.txt` calls `find_package(WaybillFixtureV)`, beside an installed versionless export set `WaybillFixtureV` naming a shipped library (research R5);
  - `test_package_versionless`: a versionless export set named as a test package (spec 1533's `is_test_package`), naming a shipped program;
  - `traps`: a library whose only LLVM evidence is the compiler stamp string, one with `LLVM OMP version: 5.0.20140926`, and a file in `lib/clang/23/lib/linux/` with no paths;
  - `control`: none of the shapes (an ELF library and a versioned CMake record).
- [x] T004 Predict each tree's base output in `specs/1710-llvm-runtime-ownership/measurements/baseline.md`, then save the baselines at the base commit and mark each prediction held or failed.
- [x] T005 Write the SDK predictions in `specs/1710-llvm-runtime-ownership/measurements/sdk-before.md`, taking the base numbers from `measurements/base.md`:
  - **Owned:** `lib/llvm` components with no owner (142 → predicted 142 − 64 − the static runtimes attributed − `libomp`'s edge).
  - **Versionless packages:** components depending on `amddevicelibs` (64) and on `openmp` (1).
  - **Static libraries:** those listed by `llvm-project` (predicted by reading each unowned `lib/llvm` static runtime's member `.rodata*` with the T009 reader before wiring it in; at most 54).
  - **Bundled trees:** new components under static libraries, SDK-wide.
  - **Search pairing:** new C243 pairings for `amddevicelibs` and `openmp`.
  - **Size** in each format, and **timing**.

## Phase 3: User Story 1, device-library bitcode has an owner (P1)

**Goal:** FR-001, FR-002, FR-006 (`package-config`, `versionless`); clarification Q1.
**Independent test:** the `config_*`, `exports_*`, `two_versionless`, `search_pairs_versionless` and `test_package_versionless` baselines.

- [x] T006 [US1] In `waybill-cli/src/scan_fs/package_db/installed_lib/targets.rs`, generalise `parse` to the first variable derived from `${CMAKE_CURRENT_LIST_FILE}` with `PATH` (not only `_IMPORT_PREFIX`), recording its name with the raise count. Add unit tests: `_IMPORT_PREFIX` files parse exactly as before (existing tests unchanged), a custom variable, a foreign variable in a location, and the generated `PACKAGE_PREFIX_DIR` form (no derivation).
- [x] T007 [US1] In `installed_lib/mod.rs`:
  - match `<Pkg>Config.cmake` and `<pkg>-config.cmake` in the walker (a `Role` or file kind for configs beside `targets::Role`);
  - add `RecordKind::CmakeConfig` with `source_mechanism()` = `cmake-package-config`;
  - fix every exhaustive match the compiler lists.
- [x] T008 [US1] In `installed_lib/resolve.rs`:
  - route configs through `attach_exported_targets`' per-directory path (`import_location` with the parsed variable);
  - when a directory has no record but ships a named file, make the versionless package (data-model);
  - extend `add_file_package_edges` with data-model's owner table (versioned wins; one versionless gives an edge; two or more give none and count `ambiguous`);
  - add the C225 keys (`exported-targets.versionless`, `package-config`), present only when non-zero or read.

  Then decide the R5 sites: include `cmake-package-config` in `test_scope.rs:237`, `cmake_search_pair.rs:179` and `cmake_link_attach.rs:56`; leave `library_identity.rs:29` and `therock/join.rs:87` out, each with a comment citing research R5.
- [x] T009 [US1] Docs for C55 and C225: in `docs/reference/sbom-format-mapping.md`, add the C55 value `cmake-package-config` and the C225 keys, and note in C197 that `not-declared` also marks a versionless CMake package. If C55's values are enumerated in a parity extractor or an allowlist, update it (grep for `cmake-project` to find every list).
- [x] T010 [US1] Regenerate the `config_*`, `exports_*`, `two_versionless`, `search_pairs_versionless` and `test_package_versionless` baselines, and assert in all three formats:
  - `config_versionless`: one `pkg:generic/<name>` with no version, C197 `not-declared`, C55 `cmake-package-config`; three files depend on it; `not-shipped` 1 and `unresolved-location` 1 in `package-config`;
  - `config_with_version`: the files depend on the versioned record, and there is no versionless package;
  - `config_generated`: byte-identical to its base;
  - `exports_versionless`: the shared library depends on the versionless package;
  - `exports_also_versioned`: the edge goes to the versioned record only;
  - `two_versionless`: no edge, counted ambiguous;
  - `search_pairs_versionless`: the project's search pairs with the versionless package (C243 counts it), and the consumer has its edge;
  - `test_package_versionless`: the named program is test-scoped (C62 `exported-targets-test-package`), as with a versioned test package.

## Phase 4: User Story 2, static runtimes attributed by their paths (P1)

**Goal:** FR-003, FR-004; clarification Q2.
**Independent test:** the `static_*` baselines.

- [x] T011 [US2] In `waybill-cli/src/scan_fs/binary/static_lib.rs`, add `string_region(file) -> Vec<u8>`: `object::read::archive::ArchiveFile` over `object::ReadCache<File>`; for each ELF member, `.rodata*` and `.data.rel.ro*` section data, capped at 16 MB in total; thin archives give nothing. Unit tests use T002's builders:
  - `.rodata.str1.1` strings are read;
  - `.debug_str` strings are not;
  - a non-ELF member is skipped;
  - the cap holds.
- [x] T012 [US2] Before wiring it in, run the T011 reader over the SDK's unowned `lib/llvm` static runtimes, through a `#[test] #[ignore]` probe in `waybill-cli` taking a path list from an environment variable. That uses the T011 reader itself, never a separate parser. Record in `sdk-before.md` how many carry a `compiler/amd-llvm/` compiled-source path under the rule. That is the SC-002 prediction.
- [x] T013 [US2] In `waybill-cli/src/scan_fs/binary/mod.rs`, extend spec 1709's `hash_files` worker to also return the region (one open file: stream the hash, then read the region through `ReadCache`). In the static-library loop, when the embedded-paths context exists:
  - run `embedded_paths::extract_with(&region, ctx.lookup)`;
  - emit `bundled_tree_to_entry` children under the static library (its PURL as parent);
  - insert the finding into `ctx.findings` under its path, exactly as the binary loop does.

  Count `embedded-paths.static-libraries` (C225; reach it through the finding map or a counter in `TierTiming` passed to the installed-library coverage, whichever the existing `with_paths` count uses). Static libraries folded as copies (spec 1709) take the first copy's finding.
- [x] T014 [US2] Regenerate the `static_*` baselines, and assert in all three formats:
  - `static_paths_therock`: listed in the submodule component's `waybill:embedded-path-binaries`;
  - `static_debug_only` and `static_headers_only`: not attributed;
  - `static_vendored`: a bundled-tree component nested under the static library;
  - `static_thin`: unchanged from its base;
  - no member is ever a component.

## Phase 5: User Story 3, what has no evidence says so (P3)

**Goal:** FR-005.
**Independent test:** the `traps` baseline.

- [x] T015 [US3] Assert on `traps`: no file is attributed to anything LLVM-named by the stamp, the interface version or the directory (`unowned-binary`, no edge, no listing). The tree is expected byte-identical to its base. If not, explain before accepting.

## Phase 6: Polish and cross-cutting

- [x] T016 Measure the SDK after: the same scans as T005 into `specs/1710-llvm-runtime-ownership/measurements/sdk-after.md`. Compare against every prediction, explaining each mismatch before continuing. Time it with `sdk_timing.sh`, 3 runs each, alternating base and branch.
- [x] T017 Run the full suite (`cargo nextest run --workspace --no-fail-fast`) and predict first in `measurements/goldens.md`:
  - **Predicted unchanged:** existing installed-library, exported-targets and TheRock tests; format goldens; `image-postgres16` (reads two OS-owned CMake files and no export set).
  - **Predicted to change:** any test whose fixture has an export set with no version file, or a `*Config.cmake` with a self-derived prefix. Grep the fixtures first and list each.

  Explain every failure, and each disposition, before accepting.
- [x] T018 Mutations, script in `specs/1710-llvm-runtime-ownership/measurements/mutate.py` (copy spec 1709's, with multi-replacement support), results in `measurements/mutations.md`:
  - configs not read;
  - variable fixed to `_IMPORT_PREFIX`;
  - a foreign-variable location resolved;
  - no versionless package made;
  - a version taken from the neighbouring record;
  - versionless owner beats versioned;
  - two versionless owners give an edge;
  - static libraries' regions not read;
  - debug sections read;
  - bundled trees not emitted for static libraries.

  Predict any equivalent mutation before the run.
- [x] T019 [P] Documentation:
  - `docs/architecture/scanning.md`: versionless CMake packages, hand-written configs, static-library string regions;
  - the CHANGELOG under `[Unreleased]`;
  - the CLAUDE.md "Recent Changes" entry, written by hand.
- [ ] T020 Run the gate: `./scripts/gate.sh --expect '>>> all pre-PR checks passed\.' --expect '^ +Summary \[ *[0-9.]+s\] [1-9][0-9]* tests? run: [1-9][0-9]* passed( \([0-9]+ slow\))?(, [0-9]+ skipped)?$' prepr -- ./scripts/pre-pr.sh`.
- [ ] T021 Confirm the branch contains `origin/main`. Open the PR (`Refs #1914`, `Refs #1807`; neither closes, since both have scope beyond this spec). Include SDK before and after, mutations and size. Dispatch the corpus run (`gh workflow run public-corpus.yml -f branch=1710-llvm-runtime-ownership -f regen_goldens=true`), then check the `scanned commit:` line and that every golden is byte-identical or changed only as predicted.

## Dependencies

- T001 → T005. T002 → T003 → T004 → every story.
- US1 (T006–T010) and US2 (T011–T014) are independent. T012 needs T011.
- US3 (T015) needs US1 and US2 merged, because its control is that neither attributes the traps.
- T016–T021 after all three stories. T019 can run with T018.

## Parallel examples

- T006 (`targets.rs`) and T011 (`static_lib.rs`): different files, different stories.
- T009 (mapping doc) once T007 fixes the value's name.

## Implementation strategy

US1 first: it is self-contained in the installed-library reader and closes the largest group (64 bitcode components). Then US2, whose SDK prediction (T012) needs the reader before the wiring. US3 is tests only.
