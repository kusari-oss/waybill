# Feature Specification: Test-scope executables named by Catch2 discovery scripts

**Feature Branch**: `1686-catch-discovery-scope`
**Created**: 2026-12-04
**Status**: Draft
**Input**: #1574, option B. Related: #1564 (spec 1533, installed-tree test scope), #1534 (spec 1534, embedded-path attribution), #1543.

## Context

**What #1564 does today.** Spec 1533 gives an installed tree's test payload the test scope from declarations:
- an installed `CTestTestfile.cmake` whose `add_test` names a shipped file;
- a test package's exported targets;
- a conventional test directory.

It does not follow `include()` in a CTest file, because a discovery script "names nothing without running CMake" (C226's definition). HIP's `share/hip/catch_tests/CTestTestfile.cmake` declares its tests only through 54 `include(script/<S>_include.cmake)` lines. So C226 counts them as 54 `unresolved` locations, and their executables stay unscoped: they appear in the document as ordinary shipped components.

**Measured since** (`census-catch`, fixture-repository runs 47236988461 and 47237354993, ROCm 7.14 SDK fixture, CI only):
- **One shape.** All 54 included scripts have the same shape, differing only in names.
- **Each names its executable** with a fixed sequence of three commands, then the discovery call:
  ```cmake
  file(REAL_PATH ${CMAKE_CURRENT_LIST_FILE} V1)
  get_filename_component(V2 ${V1} DIRECTORY)
  file(REAL_PATH ${V2}/.. V3)
  catch_discover_tests_impl(TEST_EXECUTABLE ${V3}/<name> …)
  ```
  That is `<script dir>/../<name>`.
- **54 of 54 name exactly one existing ELF file**, 0.485 GB in total.
- **The script's file name is not the executable's name.** It carries a hash suffix (`RTC-b12d07c_include.cmake` for `RTC`), so the executable's name comes from `TEST_EXECUTABLE`.

**How this relates to #1574's other option.** The 54 are a subset of the 56 binaries #1574 found carrying only `hip-tests` source paths (spec 1534's census, joined with this one). The other 2 (`hipSquareGenericTargetOnly`, `hipSquareGenericTargetOnlyCompressed`) and 22 more helper executables in `catch_tests/` are named by no script. Option A, a rule on `*-tests` project names, is not adopted: these 24 stay unscoped and counted.

**One project's form, so far.** The scripts say they were "updated by hip-tests/catch folder for portability". Whether upstream CMake's own discovery scripts could match this shape is measured in FR-001, not assumed.

## Clarifications

### Session 2026-12-04

- Q: Which C62 value do the executables a recognised discovery script names carry? → A: A new value, `ctest-discovery-script`. The evidence differs from an `add_test` declaration, so a consumer, and C226's `scoped` counts, can tell these apart from files `add_test` scoped.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Test executables an installed CTest file declares are marked as tests (Priority: P1)

A security engineer scans an installed SDK that ships its test suite. The test executables that the installed CTest file declares through Catch2 discovery scripts are marked as test components in every format, so they are not counted as shipped runtime code.

**Why this priority**: 0.485 GB of test executables currently look like runtime components on the SDK. That inflates the vulnerability surface a consumer sees.

**Independent Test**: scan a synthetic tree holding a CTest file that `include()`s a script of the measured shape naming a synthetic ELF executable. The executable has the test scope in all three formats, and the include counts as resolved.

**Acceptance Scenarios**:

1. **Given** `catch_tests/CTestTestfile.cmake` with `include(script/waybill-fixture-t-abc1234_include.cmake)`, a script of the measured shape naming `${V3}/waybill-fixture-t`, and `catch_tests/waybill-fixture-t` an ELF file, **When** scanned, **Then**:
   - `waybill-fixture-t` carries the test scope exactly as a file named by `add_test` does today (CycloneDX `scope: excluded`, SPDX 3 `primaryPurpose: test`, the SPDX 2.3 equivalent), with C62 `ctest-discovery-script`;
   - C226 counts the location as resolved, not unresolved.
2. **Given** the same tree where the named file does not exist, **When** scanned, **Then** nothing is scoped and the location is counted as not shipped.

---

### User Story 2 - Anything that is not the measured shape stays unresolved (Priority: P1)

A script that deviates from the measured shape in any way is not interpreted. It stays counted as unresolved, as today, so the rule never guesses.

**Why this priority**: the rule recognises one exact form instead of evaluating CMake. That is what separates it from the "first step of an interpreter" that spec 1533 rejected.

**Independent Test**: for each deviation, scan a synthetic tree and observe no scope change and an unresolved count.

**Acceptance Scenarios**:

1. **Given** a script with any of these deviations, **When** scanned, **Then** the named file is not scoped and the include is counted as unresolved:
   - an extra command among the three;
   - the three in another order;
   - the executable path built from a variable the three did not bind;
   - an absolute name, or a name containing `${…}` or `/`;
   - two `TEST_EXECUTABLE` arguments.
2. **Given** a script of the measured shape, **When** scanned, **Then** each of these is not scoped, and is counted under the outcome #1564 already uses for an `add_test` location:
   - a named file that is a symbolic link leading outside the scanned tree: `not-shipped`;
   - a script reached through such a link: it can't be read, so `unresolved`;
   - a path whose `..` climbs above the root: `outside-root`;
   - a named file an OS package owns: declared, counted `resolved`, and refused by the scope pass.

   *(Corrected at implementation: `location::resolve_in_root`, which `add_test` locations already go through, cannot tell a link leaving the root from a missing file without opening host paths outside the root, which it never does. So a link leaving the tree takes `add_test`'s existing outcome, as FR-004 requires.)*

---

### Edge Cases

- **Not the executable's name:** the include script's file name, with its hash suffix, is never taken as the executable's name.
- **Nothing outside the matched sequence is read:** `if()`, `set()`, `file(GLOB)` and the `LIB_PATH` lines, like any other content of the script, never change the outcome.
- **Several CTest files:** each `include()` is resolved relative to its own CTest file's directory, and each included script relative to its own location.
- **A script included twice** names one executable, which is scoped once. C226 still counts each `include()` as a location, so it is counted twice.
- **The 24 helper executables** that no script names stay unscoped. Their count is unchanged.
- **Scripts inside OS-package-owned trees:** they are handled as #1564 handles any OS-owned declaration.
- **Determinism:** the outcome does not depend on the order in which CTest files or scripts are read.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001 (measure first)**: Before code, record, with the date and the probe's and inputs' sha256s:
  - **a.** `census-catch` re-run at the fixture pin used by `measure-full`, CI only for the SDK. The probe (`census/catch_discovery.py`) is committed beside the spec.
  - **b.** The form of the include scripts that upstream CMake's own `catch_discover_tests` and `gtest_discover_tests` generate (`PRE_TEST` discovery mode), produced by running CMake on a minimal project, so it is a fact rather than an expectation. Record whether that form could match FR-002's sequence.
  - **c.** Predictions of every public-corpus golden change, written before any code change.
- **FR-002**: An `include()` in an installed CTest file MUST resolve to `<script dir>/../<name>` exactly when its target script's **first three commands** are this sequence:
  - `file(REAL_PATH ${CMAKE_CURRENT_LIST_FILE} <A>)`;
  - then `get_filename_component(<B> ${<A>} DIRECTORY)`;
  - then `file(REAL_PATH ${<B>}/.. <C>)`;
  - with no other command binding `<A>`, `<B>` or `<C>`;
  - and exactly one `TEST_EXECUTABLE ${<C>}/<name>` in the script, as an argument of a `catch_discover_tests_impl` command, where `<name>` is a plain file name: non-empty, none of `/ $ ; < >`, not `.` or `..`.

  All 54 measured scripts begin with the sequence and make that call (research R3). A script with anything before it, or with `TEST_EXECUTABLE` in another command, is a deviation.
- **FR-003**: No other CMake command is interpreted, and no variable other than `<A>`, `<B>` and `<C>` is substituted. Any deviation from FR-002 leaves the `include()` counted as unresolved, as today.
- **FR-004**: A resolved location that is a regular file under the scan root and not OS-owned MUST be declared a test location exactly as a resolved `add_test` location is today: the same scope, propagation and markers in every format. A location that is missing, outside the scan root through a symbolic link, or OS-owned is counted under #1564's existing outcome for that case, not guessed.
- **FR-005**: C226 MUST count a resolved `include()` as `resolved`, and its definition is updated to say which `include()`s are read. A component scoped this way MUST carry the new C62 value `ctest-discovery-script`, and C226's `scoped` object gains the matching key with its count. The C62 and C226 catalog rows are updated to define both.
- **FR-006**: The 24 helper executables that no script names, and every file not named by a declaration, keep today's scope.
- **FR-007**: Deterministic; reads files only; no network at scan time; no new Cargo dependency.
- **FR-008**: All three formats carry the scope and C226 with equal content (`assert_parity`).

### Key Entities

- **Discovery include**: an `include()` line in an installed CTest file, and the script it names.
- **Recognised script**: a discovery script whose content matches FR-002's sequence, yielding exactly one executable name.
- **Declared test location**: the file a recognised script names, resolved under the scan root. It is scoped as any other CTest declaration is, with its own C62 value, `ctest-discovery-script`.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: On the SDK fixture, C226's `unresolved` count falls by 54 and `scoped.ctest-discovery-script` is 54, and exactly the 54 executables the scripts name (0.485 GB) gain the test scope. The counts before and after come from FR-001a and the after-change measurement.
- **SC-002**: On the SDK fixture, no component other than those 54 changes scope or identity.
- **SC-003**: Each deviation in User Story 2's first scenario leaves the file unscoped and the include counted as `unresolved`. In its second scenario, every case is unscoped and counted as listed there: `not-shipped`, `unresolved`, `outside-root`, or declared and refused.
- **SC-004**: Regenerated public-corpus goldens match FR-001c's predictions with 0 mismatches.
- **SC-005**: Three scans of the same input produce identical documents once the serial number and timestamps are masked.
- **SC-006**: A mutation that removes the shape check, and one that removes the existence check, are each caught by at least one test.

## Testing

**Fixtures:** synthetic `waybill-fixture-*` trees, each holding a CTest file whose `include()`d scripts follow the measured shape and name a synthetic ELF executable.

**Cases:**
- each deviation in User Story 2;
- a missing named file;
- an OS-owned named file;
- a symbolic link leading out of the tree;
- a script included twice.

**Checks:**
- scope and C226 in all three formats, through `assert_parity`;
- mutation tests per SC-006;
- the SDK fixture re-measured after the change;
- goldens regenerated only through the `public-corpus.yml` dispatch and checked against FR-001c's predictions.

## Assumptions

- **Rejected for now:** option A (a rule on `*-tests` project names, #1574). It would add 2 files at the cost of a naming-based rule. It can be revisited separately.
- **One project's form:** the recognised shape is HIP's, and research records whether upstream CMake's forms could also match (FR-001b). The rule is not widened to forms that are not measured.
- **What runs at test time:** spec 1533's line holds. Nothing that a discovery script would do when `ctest` runs (running the executable to list its tests) is reproduced. Only the executable's location is read.
- **One PR:** one gate, one PR. Refs #1574, #1564, #1543.
