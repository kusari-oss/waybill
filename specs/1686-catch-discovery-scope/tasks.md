# Tasks: Test-scope executables named by Catch2 discovery scripts (spec 1686)

**Input**: `specs/1686-catch-discovery-scope/`: spec.md, plan.md, research.md (R1–R6), data-model.md, contracts/wire.md, quickstart.md.

**Tests**: requested by the spec (Testing, SC-003, SC-006).

**Paths**: `M/` = `specs/1686-catch-discovery-scope/measurements/`; `L/` = `waybill-cli/src/scan_fs/package_db/installed_lib/`.

**Constraints for every task:**
- **The ROCm SDK** is measured only in `kusari-sandbox/waybill-fixture-therock-sdk` CI.
- **Python** runs as `python3 -I -B`.
- **Fixtures** use synthetic `waybill-fixture-*` names.
- **Unwrap in tests:** `#[cfg_attr(test, allow(clippy::unwrap_used))]` on test modules.
- **Symbolic-link tests:** file-scope `#![cfg(unix)]`, or a separate unix-only test file.

## Phase 1: Measure first (FR-001)

- [X] T001 Commit the census:
  - **The probe:** copy the fixture repository's `census/catch_discovery.py` to `M/catch_discovery.py`, byte-identical (check with `cmp`).
  - **The runs:** write `M/census.md` covering both runs, each with its date and the probe's sha256.
    - run 47236988461: superseded, because it took the executable's name from the hash-suffixed script name;
    - run 47237354993: 1 CTest file, 54 includes, one shape, 54 ELF files of 0.485 GB, and 24 unnamed helpers;
    - the join with spec 1534's census: 54 ⊂ 56, the 2 that only option A would reach, and the 22 helpers with no project path.
- [X] T002 Generate upstream CMake's discovery scripts locally (research R2):
  - **The project:** a minimal one under `M/upstream-forms/` with one `catch_discover_tests(<t> DISCOVERY_MODE PRE_TEST)`, using Catch2's `extras/Catch.cmake` and `extras/CatchAddTests.cmake` fetched at a pinned Catch2 tag with sha256, and one `gtest_discover_tests(<t> DISCOVERY_MODE PRE_TEST)` from CMake's `GoogleTest` module. The test executables can be stubs: only configuring and generating is needed.
  - **What to commit:** the two generated `<t>[...]_include.cmake` files, the CMake version and the Catch2 tag.
  - **Where to run it:** with a local `cmake` if one is installed; otherwise in a `debian` container with `cmake` from apt, as spec 1685's corpus census ran `readelf`. Record which, and the version.
  - **What to record** in `M/upstream-forms/README.md`: whether either contains research R3's first-three-commands derivation.
- [X] T003 Write the golden prediction (research R5) into `M/census.md`:
  - `grep -l test-scope-coverage` over `waybill-cli/tests/fixtures/public_corpus/`: expected 0 files;
  - `find ~/.cache/waybill/corpus -name CTestTestfile.cmake`: expected 0;
  - the prediction: **0 golden changes**.

## Phase 2: Foundation

- [X] T004 [P] Add `TestRule::CtestDiscoveryScript` (C62 `ctest-discovery-script`) to `waybill-cli/src/scan_fs/test_scope.rs`, between `CtestDeclaration` and `TestDirectory` (research R5).
  - **Extend:** `ALL` (4 entries) and the existing order and C62-value tests (`test_scope.rs` around lines 354–362).
  - **Update:** the expected C226 string in `test_scope.rs`'s unit test, and `tests/installed_test_scope.rs`'s expected `scoped` object, each gaining `"ctest-discovery-script": 0`.
- [X] T005 [P] Keep each `include()`'s words in `L/ctest.rs`: `Parsed::includes` becomes `Vec<Vec<String>>` (data-model). In `L/resolve.rs`, `resolve_ctest` keeps counting `includes.len()` as `unresolved` until T008. Update `includes_and_subdirs` to assert the words.

## Phase 3: User Story 1 — test executables an installed CTest file declares are marked as tests (P1) 🎯 MVP

**Goal**: an `include()`d script of the measured shape scopes the executable it names, with C62 `ctest-discovery-script`.
**Independent test**: a synthetic tree whose CTest file includes a measured-shape script naming a synthetic ELF; the ELF is test-scoped in all three formats, and C226 counts it as resolved.

- [X] T006 [US1] Create `L/discovery.rs` with `pub(crate) fn recognise(text: &str) -> Option<String>` (research R3), and register it in `L/mod.rs`.
  - **Tokenise** with `cmake_version::{strip_comments, commands}`.
  - **The first three commands** must be:
    - `file(REAL_PATH ${CMAKE_CURRENT_LIST_FILE} <A>)`;
    - `get_filename_component(<B> ${<A>} DIRECTORY)`;
    - `file(REAL_PATH ${<B>}/.. <C>)`.

    Command names and keywords are matched case-insensitively. `<A>`, `<B>` and `<C>` must be distinct identifiers.
  - **No later command** has `<A>`, `<B>` or `<C>` as a bare word.
  - **Exactly one `TEST_EXECUTABLE`** in the whole script, inside a `catch_discover_tests_impl` command, followed by exactly `${<C>}/<name>`. `<name>` is non-empty, has none of `/ $ ; < >`, and is not `.` or `..`.
- [X] T007 [US1] Write unit tests in `L/discovery.rs` (`s1686_recognise_*`):
  - **Accepted:** the measured script, verbatim from `M/census.md`'s shape with `RTC` as the name, gives `Some("RTC")`.
  - **Case:** lowercase and uppercase command names are both accepted.
  - **Deviations rejected:** each case in research R6 gives `None`.
- [X] T008 [US1] Resolve each `include()` in `resolve_ctest` (`L/resolve.rs`, research R4):
  - **The argument** must be one plain relative word; otherwise `unresolved`.
  - **The script:** `join_within(dir_rel, arg)`. `None` means `outside_root`. If the script is not a regular file in the root, or `recognise()` returns `None`, the include is `unresolved`.
  - **The real directory:** `real = resolve_in_root(root, script_rel)`, `B = real.parent()`, then `C = resolve_in_root(root, rel(B)/..)`. Either step leaving the root means `outside_root`.
  - **The location** is `rel(C)/<name>` through `shipped()`:
    - found: `resolved` +1, and `declare(…, TestRule::CtestDiscoveryScript)`;
    - absent: `not_shipped` +1.
  - **A script included twice** declares one path, since `declare` keeps the strongest rule, and still counts two locations.
- [X] T009 [US1] Write integration tests in `waybill-cli/tests/catch_discovery_scope.rs` (`s1686_us1_*`), on synthetic trees under `share/waybill-fixture/catch_tests/`.
  - **Build the trees first, on spec 1533's setup.** Check what `tests/installed_test_scope.rs`'s `us1_tree` needs for the test-scope pass to run and C226 to be emitted, and build these trees on the same setup. Include a control: the same tree without the `include()` emits a C226 with `unresolved` 0 and scopes nothing, so the positive case isn't vacuous.
  - **The cases:**
  - **Resolved:** a measured-shape script naming the ELF `waybill-fixture-t`. In all three formats it is test-scoped (CycloneDX `scope: excluded`, SPDX 3 purpose `test`), with C62 `ctest-discovery-script` and C226 `locations.resolved` 1, `unresolved` 0, `scoped.ctest-discovery-script` 1. `assert_parity` holds.
  - **Not shipped:** the named file is missing, so nothing is scoped and C226 shows `not-shipped` 1.
  - **Duplicates:** the same script included twice gives one scoped component.
  - **Precedence:** an `add_test` naming the same file as well gives C62 `ctest-declaration`.
  - **OS-owned:** the named file sits in a dpkg database (spec 1533's `dpkg_owning` helper), so it is not scoped.

**Checkpoint**: US1 is done; the measured shape scopes its executable.

## Phase 4: User Story 2 — anything that is not the measured shape stays unresolved (P1)

**Goal**: no deviation scopes anything.
**Independent test**: each deviation, end to end, leaves the file unscoped and counted as unresolved.

- [X] T010 [US2] Write integration tests in `waybill-cli/tests/catch_discovery_scope.rs` (`s1686_us2_*`), each asserting the named file is unscoped and C226 shows `unresolved` 1:
  - an extra command before the three;
  - the three reordered;
  - `<C>` rebound by a later `set()`;
  - two `TEST_EXECUTABLE`s;
  - `${X}` in the name;
  - an absolute name;
  - an `include()` argument containing `${`.
- [X] T011 [P] [US2] Write `waybill-cli/tests/catch_discovery_scope_unix.rs` (`#![cfg(unix)]`, `s1686_us2_symlink_*`). Each case scopes nothing (research R4, corrected):
  - a script reached through a link leading outside the scan root: `unresolved`;
  - an executable that is such a link: `not-shipped`;
  - a script at the root, whose `..` climbs out: `outside-root`.

  A control: a script linked *inside* the root resolves from its real path.

## Phase 5: Polish and verification

- [X] T012 Update the catalog rows in `docs/reference/sbom-format-mapping.md`:
  - **C62:** the value `ctest-discovery-script`.
  - **C226:** the `scoped` key, and the replacement for "an `include()`d discovery script, which names nothing without running CMake" (contracts/wire.md).

  Then add a CHANGELOG entry (Unreleased) and a CLAUDE.md Recent Changes line, added by hand.
- [X] T013 Mutations, recorded in `M/mutations.md`. Each is reverted with `cp` and checked with `cmp`, and the build is redone afterwards.
  - **M1:** `recognise()` accepts any script with one `TEST_EXECUTABLE ${…}/<name>`. Expect T007's and T010's deviation tests to fail.
  - **M2:** declare without `shipped()`. Expect T009's not-shipped test to fail.
  - **M3:** `CtestDiscoveryScript` placed before `CtestDeclaration`. Expect T009's precedence test to fail.
- [X] T014 Run the full gate. Require `GATE_RESULT=pass` and the `Summary` line, and check `git diff main -- Cargo.lock` adds no package (FR-007).
- [X] T015 Privacy-grep, commit (`Assisted-by: Claude:claude-opus-5-5`) and push. Then:
  - **Dispatch:** `measure-full` with `waybill_ref=1686-catch-discovery-scope` and `base_ref=main`.
  - **Record in `M/after.md`:**
    - SC-001: C226 `unresolved` −54, `scoped.ctest-discovery-script` 54, and exactly the 54 named executables (0.485 GB) newly test-scoped, each carrying C62 `ctest-discovery-script`, by a join with T001's list;
    - SC-002: no other component changes scope or identity, by a component diff against `base.cdx.json`. Name the 24 helpers in T001's list explicitly: each must still be unscoped (FR-006);
    - SC-005: three branch runs identical once serial and timestamp are masked.
- [X] T016 Dispatch `public-corpus.yml` with `branch=1686-catch-discovery-scope` and `regen_goldens=true`. Verify `scanned commit:` is the branch head, and that the regenerated goldens equal the committed ones (SC-004: T003 predicted 0 changes). Record the result in `M/after.md`.
- [X] T017 Close-out: privacy-grep the branch diff and the fixture-repository commits, tick the tasks, and open the PR with "Refs #1574, #1564, #1543" and the attribution line.

## Dependencies

- **Measurement first:** T001–T003 come before code. T002 is independent of T001 and T003.
- **Foundation:** T004 and T005 are independent `[P]`.
- **US1:** T006 → T007. T008 needs T004, T005 and T006. T009 needs T008.
- **US2:** T010 and T011 need T008. T011 is `[P]` with T010, as a separate file.
- **Polish:** T012 runs alongside the code. T013 needs T009–T011. T014 → T015 → T016 → T017.

## Parallel examples

- T004 (`test_scope.rs`) and T005 (`ctest.rs`).
- T010 and T011: different test files.
- T012 (docs) alongside T006–T011.

## Implementation strategy

**MVP:** Phases 1–3. The measured shape scopes its 54 executables. US2's negative tests then lock the boundary in. One PR, one gate.
