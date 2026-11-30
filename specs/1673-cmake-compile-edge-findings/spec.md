# Feature Specification: CMake compile edges, the unreproduced #1717 review findings

**Feature Branch**: `1673-cmake-compile-edge-findings`
**Created**: 2026-11-30
**Status**: Draft
**Input**: Issue #1734, the five findings from the #1717 review of spec 1653 US3 that
were not reproduced before #1733 landed. Refs #1734, #1717, #1733, #1535.

## Background

Spec 1653 US3 (#1733) turns the include directories of a build's own translation
units into compile edges (FR-009 there). #1739 (US4) added the CMake file-API reply
as a second source of the same units. The #1717 review raised five more concerns
that nobody reproduced, so #1733 did not act on them. Each one is written from
reading the code, and none has been measured:

1. **Stale targets.** `compile_edges` (`scan_fs/package_db/cmake.rs:483`) captures
   each edge's target PURL inside the reader. `cmake_search_pair::pair`
   (`scan_fs/mod.rs:1650`) runs later, before `attach_compile` (`mod.rs:1666`). It
   removes a package-search entry whose name an installed record, a submodule or an
   in-tree project already claims, and the entry's PURL goes with it. An edge to that
   PURL would then point at nothing. `cmake_fetch_attach::attach` avoids this by
   reading `c.purl` from the current components.
2. **A package exported into the build tree.** Resolver rule 3 (`compile_db.rs`
   ~283) walks up to `PREFIX_LEVELS = 3` from each `<Name>_DIR`, and it runs before
   the own-directory check in `compile_edges`. With
   `Sub_DIR=<build>/lib/cmake/Sub`, the prefix walk reaches `<build>` itself. Every
   include under `<build>/include`, including the project's own generated headers,
   then becomes an edge to `Sub`.
3. **Ranking.** In `compile_edges`, `.map(|r| r.min(1))` ranks
   `cmake-externalproject` the same as `cmake-find-package`. The comment says
   fetches win. When both survive for one name with different PURLs, the PURL
   tiebreak decides. A fixture tried during the #1717 review gave a single merged
   component, so this did not reproduce.
4. **Performance.** Every include of every unit is canonicalised and resolved
   against every package directory, with no memoisation. The review called this a
   concern at TheRock scale. That is inference: it was not measured.
5. **MSVC.** Compiler detection reads only `args[0]` (`compile_db.rs:58`), so a
   launcher in front (`sccache cl`, `ccache cl`) hides `cl`. `/external:I` (CMake
   3.24+ SYSTEM includes with MSVC 19.29+) and clang-cl's `-imsvc` are not read.

This spec measures each finding before changing anything, as the issue asks.

## Clarifications

### Session 2026-11-30

- Q: Does a sub-package that a superbuild installs into its own build tree count as a dependency? → A: Yes, but only when its install prefix is a dedicated directory beneath the build root, never the build root itself. TheRock's staged sub-packages keep their edges, and the #1734 shape (`Sub_DIR=<build>/lib/cmake/Sub`, prefix `<build>`) gives none. "Build root" means each configured build directory, i.e. each directory holding a `CMakeCache.txt` that the scan reads. That includes a sub-build's own build directory.

## User Scenarios & Testing *(mandatory)*

Every story follows the same shape:
1. A fixture produced by real CMake (version recorded) reproduces the finding, or
   shows that it does not happen.
2. A dated record, committed under `measurements/` with the probe that produced it,
   states the outcome.
3. Code changes only when the record shows a defect. A story whose fixture shows no
   defect closes with that evidence and the fixture kept as a regression test.

### User Story 1 - A compile edge always points at a component in the document (Priority: P1)

An SBOM consumer following a dependency edge from a CMake project finds the
component it names. An edge to a PURL absent from the document makes the document
invalid in SPDX and misleading in CycloneDX.

**Why this priority**: a dangling reference is a correctness defect in all three
formats, and it is the only finding that could make a document fail validation.

**Independent Test**: a build-tree fixture where a project `find_package`s a name an
installed record (pkg-config or `cmake-package-version`) also provides, and compiles
against that package's install prefix. Scan with `--cmake-build-tree`, then check
that every relationship target is a component in the CycloneDX, SPDX 2.3 and SPDX 3
outputs.

**Acceptance Scenarios**:

1. **Given** the fixture, **When** scanned on `main`, **Then** the record states
   whether a compile edge targets a PURL that the pairing step removed. If it does,
   the record also says which later pass, if any, drops or rewrites that edge.
2. **Given** the fixture after any fix, **When** scanned, **Then** every compile
   edge's target is a component in each of the three documents, and an edge whose
   search entry was paired lands on the component that absorbed the entry.
3. **Given** the same fixture with the search entry merged by deduplication rather
   than paired, **Then** the edge also lands on the surviving component.

---

### User Story 2 - A project's own generated headers are not a dependency (Priority: P1)

A superbuild that exports a sub-package into its build tree doesn't gain a false
dependency on that sub-package for every unit that includes the project's own
generated headers.

**Why this priority**: in the reported shape, every unit of the project would gain a
false edge. That inflates the graph on exactly the superbuild layouts (TheRock) that
spec 1653 targets.

**Independent Test**: a build-tree fixture with a sub-project installed to
`<build>/lib/cmake/Sub` and a project including headers it generated into
`<build>/include`. A second, positive-control fixture uses TheRock's layout: a
sub-project staged in a dedicated directory under the build tree, with a sibling
that `find_package`s it.

**Acceptance Scenarios**:

1. **Given** the #1734 fixture on `main`, **Then** the record states whether
   `<build>/include` resolves to `Sub`, and lists the edges that come from it.
2. **Given** the #1734 fixture after the change, **Then** no edge to `Sub` comes from
   an include of the project's own generated headers.
3. **Given** the positive-control fixture, **Then** the sibling's edge to the staged
   sub-package is kept: its prefix is a dedicated directory beneath the build root.
4. **Given** a sub-package whose prefix is a sub-build's own build directory,
   **Then** it gives no edge either: that directory is a build root too.

---

### User Story 3 - A fetch outranks a package search for one name (Priority: P3)

When a name has both a fetch declaration (FetchContent or ExternalProject) and a
package search, and both survive as separate components, a compile include of that
name resolves to the fetch, as the code's comment says.

**Why this priority**: the review's own fixture did not reproduce this, and the
reader already pairs a fetch with a search of the same name (spec 1614 research
R7.1). It may be unreachable.

**Independent Test**: fixtures that declare one name through
`ExternalProject_Add` and `find_package`, in one directory and in sibling
directories, with conditions that keep both entries separate. Include the
ExternalProject's source from a unit.

**Acceptance Scenarios**:

1. **Given** the fixtures on `main`, **Then** the record states, for each fixture,
   how many components carry the name and which one the compile edge targets.
2. **Given** a fixture where two components survive and the edge targets the search,
   **Then** after the fix it targets the fetch.
3. **Given** no fixture in which two components survive, **Then** the story closes
   with no code change. The record names the pairing rule that makes the case
   unreachable, and the ranking comment is corrected to match the code.

---

### User Story 4 - Compile-edge resolution cost is known at superbuild scale (Priority: P2)

An operator scanning a large CMake build tree knows that compile-edge resolution
costs a bounded share of scan time, from measurement, not inference.

**Why this priority**: it only matters if the measured cost is material. The
decision has to wait for the measurement.

**Independent Test**: time the scan of (a) the TheRock `census-buildtree` tree
(spec 1653 `measurements/therock.md`) and (b) a generated project, configured by
real CMake, with at least as many translation units, include directories and
`<Name>_DIR` entries as (a). Record compile-edge resolution's share of scan wall
time, as the median of at least three runs.

**Acceptance Scenarios**:

1. **Given** both trees, **Then** the record states the unit, include and
   package-directory counts, the scan wall time, and the time spent in compile-edge
   resolution.
2. **Given** a share at or below the threshold the plan sets before measuring,
   **Then** the story closes with no code change.
3. **Given** a share above that threshold, **Then** a change brings it under the
   threshold, and the output is byte-identical to `main` on every compile-edge
   fixture.

---

### User Story 5 - MSVC builds give compile edges (Priority: P2)

A Windows build compiled through a launcher, or with SYSTEM includes, gives the same
compile edges as the equivalent build without them.

**Why this priority**: Windows builds commonly use launchers and SYSTEM includes.
Without this, those builds silently lose every compile edge.

**Independent Test**: real CMake on a Windows runner with MSVC, configured four
ways: plain, with `CMAKE_<LANG>_COMPILER_LAUNCHER` set to sccache (or ccache), with
a SYSTEM include (`/external:I`), and with clang-cl and a SYSTEM include (to see
whether `-imsvc` appears). Capture both `compile_commands.json` and the file-API
reply for each.

**Acceptance Scenarios**:

1. **Given** the captures, **Then** the record states, for each configuration and
   each source (`compile_commands.json`, file-API reply), what precedes the compiler
   and how each SYSTEM include is spelled.
2. **Given** a configuration whose include the scan misses on `main`, **Then** after
   the fix it gives the same edges as the plain configuration.
3. **Given** a spelling that does not appear in any capture (for example, CMake not
   writing the launcher into the database), **Then** it is not handled, and the
   record says so.

### Edge Cases

- **A finding reproduces in only one source.** The compilation database and the
  file-API reply are separate inputs. Each story's record covers both, and a fix
  applies to whichever source shows the defect.
- **The pairing step removes an entry that compile evidence was the only reason to
  keep.** US1 must not resurrect it. The edge moves to the absorbing component or
  is dropped and counted, never left dangling.
- **A sub-package's `<Name>_DIR` is the build root's own `lib/cmake`.** This is the
  #1734 shape. The prefix is the build root, so it gives no edge (Clarifications).
  An include of a genuine dependency installed straight into the build root is
  lost with it. The SBOM counts each such include in C246
  `build-root-prefixes-skipped` (Principle X). US2's record states whether any
  fixture or corpus tree has that layout.
- **A prefix that would be a build root at one walk depth and a dedicated directory
  at another.** The walk takes the deepest prefix (rule 3's existing order), and a
  candidate that equals a build root is skipped rather than ending the walk.
- **A launcher with its own arguments** (`ccache --some-flag cl`). US5 handles only
  the shapes the captures show.
- **A fixture cannot be produced with real CMake on any available runner.** The
  story records why. A hand-written fixture is allowed only as a labelled stand-in
  and decides nothing (as in spec 1672's darwin stand-in).

## Requirements *(mandatory)*

### Functional Requirements

**Measurement, before any change:**

- **FR-001**: Each story MUST commit a fixture produced by real CMake, with the CMake
  version and generator recorded. It must be either a reproducing fixture or one
  showing the finding does not occur.
- **FR-002**: Each story MUST commit a dated measurement record and its probe under
  `specs/1673-cmake-compile-edge-findings/measurements/`, stating whether the finding
  reproduced and how.
- **FR-003**: No production code MAY change for a story until its record shows a
  defect. A story with no defect MUST close with its fixture kept as a regression
  test.

**Per finding, applying only when the record shows a defect:**

- **FR-004** (US1): Every compile edge MUST target a component present in the
  emitted document. An edge whose target was paired or merged MUST land on the
  absorbing component. If no component absorbed it, the edge MUST be dropped and
  counted, never emitted dangling.
- **FR-005** (US2): A `<Name>_DIR` install prefix MUST NOT be a configured build
  directory (a build root). A prefix that is a dedicated directory beneath a build
  root still resolves includes as before (Clarifications). An include that no other
  rule resolves then falls to the own-directory check, as any include under the
  build directory does today. Each include whose rule-3 match is skipped because
  its prefix is a build root MUST be counted in C246 as
  `build-root-prefixes-skipped`, so the document records that a dependency
  installed directly into a build root may be missing (constitution Principle X).
- **FR-006** (US3): When both survive for one name, a fetch declaration MUST outrank
  a package search. The code comment and the behaviour MUST agree.
- **FR-007** (US4): Any performance change MUST leave the emitted documents
  byte-identical to `main` on all compile-edge fixtures and the spec 1653 fixtures.
- **FR-008** (US5): Compiler detection and include-flag reading MUST handle the
  launcher and SYSTEM-include spellings the Windows captures show, in both the
  compilation database and the file-API reply.

**Boundaries:**

- **FR-009**: Compile evidence MUST NOT change a component's scope (spec 1653
  FR-009). C246's key set is unchanged unless a story's record shows a count is
  needed. A new key is documented in `sbom-format-mapping.md` and
  `reading-a-mikebom-sbom.md`.
- **FR-010**: The three formats MUST agree under the parity check for every changed
  edge.
- **FR-011**: Zero new Cargo dependencies. No scan-time network access, and no
  subprocess beyond what spec 1653 already runs.

### Key Entities

- **Compile edge**: a (compiling project, component) pair derived from an include
  directory of the project's own unit, with `cmake-compile-include` provenance.
- **Measurement record**: per story, the fixture, the CMake version, what `main`
  emits, and the verdict (reproduced or not).

## Success Criteria *(mandatory)*

- **SC-001**: All five stories have a committed record with a reproduced or
  not-reproduced verdict. Each is reproducible from its committed probe and fixture.
- **SC-002**: No compile edge in any fixture or corpus golden points at a PURL
  absent from its document, in all three formats.
- **SC-003**: For each fixed finding, a mutation that restores the pre-fix behaviour
  makes at least one test fail, and the reproducing fixture fails on `main`.
- **SC-004**: Scans without `--cmake-build-tree` are byte-identical to `main`.
- **SC-005**: Golden changes, if any, are confined to CMake build-tree fixtures, and
  every changed line is explained by a record.
- **SC-006**: #1734 can be closed with one line per finding linking its record.

## Assumptions

- The Docker probe uses CMake 3.31.6 and 4.4.5 from PyPI. 4.4.5 is the newest 4.x
  release there (checked 2026-11-30) and the version the #1735 review used. The
  local Homebrew CMake 4.5.1 is used only for the launcher probe. The spec 1653
  TheRock census used 3.31.6. A finding that depends on the CMake version is
  recorded against each version it was checked with.
- A first-party TheRock build (needing `amd-llvm`) is out of reach on a hosted
  runner (spec 1653 `measurements/therock.md`). US4 therefore uses the
  `census-buildtree` subset plus a generated tree that is larger than it.
- MSVC captures need a Windows GitHub Actions runner. The macOS host can't produce
  them.
- The #1734 description of the code was checked against `main` at `7be2231d` on
  2026-11-30, and all five sites are unchanged.
