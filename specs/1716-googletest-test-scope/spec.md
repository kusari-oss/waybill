# Feature Specification: googletest's test scope in the ROCm SDK: the googletest libraries rdctst ships are test payload

**Feature Branch**: `1716-googletest-test-scope`
**Created**: 2026-12-10
**Status**: Draft
**Input**: User description: "googletest's test scope in the ROCm SDK: rdctst's own googletest libraries are test payload, so googletest's nested copies can be scoped (#1893, #1896)." The full description, with its measurements, is in the conversation that created this branch; its facts are restated under Context.

## Context

Waybill gives a nested component its container's non-runtime scope only when every copy of its PURL sits in a container of that scope (spec 1705). SPDX holds same-PURL copies as one package, so copies that disagree must stay unscoped in every format.

**Measured on the ROCm SDK** (gfx1150 `7.14.0a20260612`), `main` at `299e6e5b`. The document is spec 1715's after-run, whose production code equals `06f98b17`.

- **googletest** is a bundled tree nested in 446 binaries. 444 of its containers are test-scoped.
  - **The other 2** are `share/rdc/rdctst_tests/libgtest.so.1.14.0` and `libgtest_main.so.1.14.0`, each with a `libgtest*.so` link beside it.
  - **Result:** the every-copy rule leaves all 446 googletest copies unscoped.
- **abseil-cpp** (42 runtime / 20 test containers), **fmt** (13 / 15) and **ptl** (5 / 11) are shared with runtime code. They stay unscoped, and this spec does not change them.
- **The pair** carries googletest's runner evidence: C226 `runner-evidence.googletest.library` is 2. Spec 1714 gives both `unrecorded-vendoring-project`: they were built from rdc's `_deps/googletest-src`, and no installed record lists them.
- **Spec 1706 adopted no library rule** (its US3, FR-006).
  - **Its premise was wrong.** Its measurement wrote that the pair is "linked only by rdctst", but no control showed that signal clean.
  - **What spec 1715 measured:** `rdctst` does **not** link the pair (`DT_NEEDED`: `libc.so.6`, `libgcc_s.so.1`, `libstdc++.so.6`) and does not name it (its string region names `count` and `rdcd` only).
  - **Across the SDK:** nothing links or names the pair, and 0 runtime libraries have only test-scoped dependents.
- **`share/rdc/rdctst_tests/`** holds only:
  - `rdctst`, test-scoped by spec 1706's `test-runner`;
  - the pair and its links;
  - `rdctst.exclude`, a gtest filter file.

## Clarifications

### Session 2026-12-10

- Q: Which signals make a framework library test payload (FR-001)? → A: All three of FR-002: it ships beside a test-scoped program, no runtime evidence points at it, and nothing owns it.
- Q: Does a framework's main library (`libgtest_main`) count (FR-003)? → A: Yes, under the same rule.
- Q: Which scope (FR-004)? → A: Test, like the programs it serves and googletest's other 444 containers.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - A test framework's library shipped only for the tests beside it is test payload (Priority: P1)

The ROCm SDK ships googletest's libraries in `share/rdc/rdctst_tests/`, beside the test program they were built for. Nothing that runs in production links or names them. A consumer filtering the SBOM to what runs in production should not see them as runtime.

**Why this priority**: The pair is 2 files, but it alone keeps 446 googletest copies unscoped. A rule that is wrong here would hide a product's framework library, so the signal must be shown clean on controls before it is adopted.

**Independent Test**: A synthetic installed tree with a test program carrying googletest's runner evidence and, beside it, a library carrying the same evidence that nothing links or names. The library is test-scoped in all three formats with a new C62 value. The same library shipped as a product, by a framework install or a product tree, is not.

**Acceptance Scenarios**:

1. **Given** a library carrying a test framework's runner evidence that ships beside a test-scoped program, with no runtime evidence pointing at it and no owner, **When** the tree is scanned, **Then** it is test-scoped, and C62 names the new rule.
2. **Given** the same library linked, named or depended on by a component that stays runtime, **When** the tree is scanned, **Then** it stays runtime.
3. **Given** a framework's own install (its libraries listed by its CMake package record), **When** the tree is scanned, **Then** nothing in it is scoped by this rule.
4. **Given** a framework library an OS package owns, **When** the tree is scanned, **Then** it is not scoped (spec 1533 FR-013).
5. **Given** a library with no runner evidence beside a test program, **When** the tree is scanned, **Then** this rule does not scope it: a location alone never does.

---

### User Story 2 - googletest's nested copies take test scope (Priority: P2)

Once the pair is test-scoped, every container of googletest's bundled tree is test-scoped. Spec 1705's every-copy rule then gives each googletest copy test scope, with no change to that rule.

**Why this priority**: This is the outcome #1893 and #1896 ask for. It follows from US1 with no new rule.

**Independent Test**: A synthetic tree in which every container of one bundled tree is test-scoped, one of them only through US1's rule. Every copy of the bundled tree is test-scoped (C62 `inherited`) in all three formats.

**Acceptance Scenarios**:

1. **Given** a bundled tree whose last runtime container US1 scopes, **When** the tree is scanned, **Then** every copy takes test scope.
2. **Given** a bundled tree with one container that stays runtime, **When** the tree is scanned, **Then** no copy changes, as today.

---

### Edge Cases

- **Links to the library** (`libgtest.so` → `libgtest.so.1.14.0`): one component with two paths (spec 1681). The rule reads every path.
- **Copies of the library elsewhere** with the same PURL: scoped together or not at all, as spec 1715's rule does.
- **A static library** (`.a`) of a framework: spec 1709 does not open static libraries, so it carries no runner evidence and this rule never applies.
- **A benchmark framework's library** (google-benchmark): the same rule, with the same evidence spec 1706 reads.
- **A library already scoped** by another rule (a test directory, a declaration): keeps that scope and derivation.
- **A framework library linked only by test-scoped programs** (the case spec 1706 imagined): the links are not runtime evidence, so it is scoped when it also ships beside a test program and nothing owns it.
- **Mach-O and PE libraries**: the same rule; the evidence and the signals do not depend on the format.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: A library component carrying a test or benchmark framework's runner evidence (spec 1706) MUST be given a non-runtime scope, with a new C62 value (for example `test-framework-library`), when all three FR-002 signals hold.
- **FR-002**: The candidate signals, each recorded per library by the measurement (FR-009):
  - **Beside a test:** every path of the library lies in a directory that holds a test-scoped program (a binary whose role is application and whose scope is Test, by any earlier rule).
  - **No runtime evidence:** no component that stays runtime links it, names it (spec 1715's relation) or depends on it.
  - **Unowned:** no installed package record lists it (C227) or contains it (spec 1714), and no OS package owns it (spec 1533 FR-013).
- **FR-003**: A framework's main library, which supplies `main` and imports the runner (`libgtest_main`), MUST count as a framework library under the same rule. It carries the framework's evidence through its own `main` string (spec 1706).
- **FR-004**: The scope given MUST be Test, as the programs the library serves have. Spec 1705 gives a nested copy its containers' scope only when they share it, and googletest's other 444 containers are Test.
- **FR-005**: Spec 1705's every-copy rule MUST then apply unchanged. No change is made to how nested components inherit scope.
- **FR-006**: The rule MUST NOT scope anything in a framework's own install, in an OS package, or in a product tree that ships a framework library beside no test program. The measurement MUST show it clean on each control (SC-003) before it is adopted.
- **FR-007**: C226 `waybill:test-scope-coverage` MUST count the new rule under `scoped` only when it scoped something. `runner-evidence.<framework>.library` keeps its meaning: libraries carrying evidence. A tree where the rule scopes nothing keeps C226 byte-identical.
- **FR-008**: The scope MUST be stated in all three formats as the existing test-scope rules state it.
- **FR-009**: Every library carrying runner evidence in the SDK, each control and the corpus MUST be listed with each FR-002 signal's value (amended at analysis):
  - **Before predictions,** from the scan's documents (owners, neighbours, incoming edges), C226's runner counts and spec 1715's committed probe output (names).
  - **After the change,** from the scan itself: one DEBUG event per library with its signals and decision, which is the probe (research R6). The two are compared library by library.
- **FR-010**: A file's name, or the name of its directory, MUST NOT decide this rule. Only the runner evidence and the signals do.

### Key Entities

- **Framework library:** a library component whose bytes carry a test or benchmark framework's runner evidence (spec 1706's reading).
- **Signals:** what decides whether a framework library is test payload (FR-002).
- **Control tree:** a tree in which a framework library is a product, where the rule must scope nothing.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001 (SDK, US1)**: Both components of the pair (`libgtest.so.1.14.0`, `libgtest_main.so.1.14.0`, each with its link) become Test, under the new C62 value. Predicted per component, with each signal's value, before the run.
- **SC-002 (SDK, US2)**: googletest's 446 nested copies take test scope (C62 `inherited`) in all three formats. abseil-cpp, fmt and ptl are unchanged.
- **SC-003 (controls)**: Each control scopes nothing:
  - googletest's own CMake install into a prefix (shared libraries);
  - Fedora's `gtest` package, shared and rpm-owned (added at plan, research R1);
  - a product tree shipping `libgtest.so` beside no test program (spec 1706's products tree);
  - every other library carrying runner evidence in the SDK (expected: none beyond the pair).

  **Static only** (research R1): Debian's `libgtest-dev` and Homebrew's googletest bottle ship only `.a` files, which carry no evidence (spec 1709). They are scanned and listed, but cannot test the rule.
- **SC-004 (no regression)**: No other SDK component changes. The corpus goldens change only on targets predicted before the run (predicted: none, since no corpus target has a test-scoped binary). Every other committed baseline is byte-identical unless a change is predicted with its cause.
- **SC-005 (validity)**: The SDK documents and this spec's fixture documents validate against the CycloneDX 1.6 and 1.7 schemas and the SPDX 2.3 schema, and pass `spdx3-validate`, each with a positive control.
- **SC-006 (size and time)**: Document sizes in three formats, and scan wall and user time, are measured against the base. Predicted before the run.

## Assumptions

- **Runner evidence is reliable for libraries.** Spec 1706 reads it from symbols and strings, never from names. On the SDK it counts 2 libraries, the pair.
- **Controls are measured where they install cleanly.** Debian runs in a container. Homebrew's keg and googletest's CMake install are measured on a hosted runner or in a scratch prefix, never by installing into the developer's own machine.
- **Spec 1715's relation is the naming relation.** "Names it" means a whole string or a path's last segment, in the same directory (not an install-layout one) or a source-segment directory.
- **Fixtures are synthetic** (`waybill-fixture-*`), with real ELF bytes and names chosen to exercise each rule.

## Out of Scope

- abseil-cpp, fmt and ptl, which are shared with runtime code.
- The 30 files spec 1715 lists as `not-named`.
- Static framework libraries (`.a`), which carry no evidence (spec 1709).
- A directory-name rule (`*_tests`), rejected by spec 1715 FR-007.
