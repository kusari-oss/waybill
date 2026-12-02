# Feature Specification: CMake compile edges, rank a fetch/search tie by resolution rule

**Feature Branch**: `1680-compile-edge-rule-rank`
**Created**: 2026-12-01
**Status**: Draft
**Input**: Issue #1757, the follow-up spec 1673 US3 filed (#1734). Stacked on PR #1758
(branch `1673-cmake-compile-edge-findings`). Refs #1757, #1734, #1758, #1535.

## Background

Spec 1653 US3 turns a build's compile includes into dependency edges. Each include
directory resolves to a name by one of four rules (`compile_db.rs` `Resolver`):

1. `_deps/<n>-src`, a FetchContent population;
2. an ExternalProject source directory;
3. `<prefix>/include` of a `<Name>_DIR`, i.e. a package search's install prefix;
4. a git submodule (resolves straight to a PURL, not a name).

`compile_edges` (`scan_fs/package_db/cmake.rs`) then maps the name to one entry
through `by_name`. FetchContent ranks 0, and ExternalProject and `find_package` both
rank 1 (`.map(|r| r.min(1))`). A tie at the same rank goes to the lower PURL string.
So when a fetch and a search of one name both survive pairing, **sort order, not the
rule that matched the include, decides which component the edge targets.**

Spec 1673 US3 measured the tie on a real CMake 4.4.5 build tree
(`specs/1673-cmake-compile-edge-findings/measurements/us3-ranking.md`):

- In `c1673-github-named`, a rule-3 include of the installed ZLIB prefix tied between
  `pkg:generic/zlib` (the search) and `pkg:github/madler/zlib@v1.3` (the
  ExternalProject). The search won because `generic` sorts before `github`. That
  was the right answer, but by accident.
- A variant binary that ranked fetches first gave identical output. Both candidates
  already had declaration edges from the project that compiled the include, so the
  compile edge's target never showed.

Spec 1673's FR-003 says code changes only after a reproduction, so it filed #1757
instead. #1757 suggests a reproduction needs the two candidates to have different
owners.

**Read from the code (to be confirmed, not assumed):** the issue's example, a fetch
PURL type sorting before `generic` (`pkg:bitbucket/…`), may be unreachable. The CMake
reader appears to emit only `pkg:github/…` and `pkg:generic/…` for fetches. Other ways
sort order could pick the wrong candidate:

- **FetchContent vs search.** FetchContent ranks 0 and always beats a search, even for
  a rule-3 include of the search's install prefix. That needs both entries to survive
  with one component name, for example when a wrapper names the fetch.
- **Two `pkg:generic` PURLs.** A wrapper-named fetch (`name_from_archive`, spec 1539)
  and a search versioned by a package-version file. The version strings decide the
  tie (`pkg:generic/zlib@1.3` vs `pkg:generic/zlib@1.4`).
- **Different owners.** The GitHub-named shape from spec 1673, where the project
  compiling the include does not itself declare the losing candidate.

## User Scenarios & Testing *(mandatory)*

Every story follows spec 1673's shape:
1. A fixture produced by real CMake (version recorded) reproduces the defect or shows
   it does not occur.
2. A dated record under `measurements/`, committed with its probe, states the outcome.
3. Code changes only if the record shows a defect that is visible in the emitted
   documents.

### User Story 1 - Find out whether the tie can attribute an include to the wrong component (Priority: P1)

An SBOM consumer reading a CMake project's compile edges can trust that each edge
names the component whose files the build actually compiled against. This story
establishes whether the tie can break that trust in output anyone can see.

**Why this priority**: every later story depends on its verdict. Under FR-003 nothing
changes without it.

**Independent Test**: real CMake build trees produced with spec 1673's probe
(`specs/1673-cmake-compile-edge-findings/measurements/probe/`, extended in place or
copied into this spec's `measurements/`). In each tree, one name has both a fetch and
a package search that survive pairing as separate components, and a unit includes one
candidate's directory. At least these shapes:

- (a) the two candidates are declared by **different** projects (`CMakeLists.txt`
  owners), and the project compiling the include declares only one of them;
- (b) a FetchContent fetch (rank 0) beside a search, with a rule-3 include of the
  search's prefix;
- (c) two `pkg:generic` candidates whose version strings sort against the rule.

Each tree is scanned with `--cmake-build-tree`, once with the current binary and once
with a variant that ranks by rule.

*Refined by research R1–R3 (2026-12-01).* A search's PURL is `pkg:generic/<name>` with
no version, so (c) as first written, version-string order, cannot decide a tie: the
search's PURL is a prefix of the fetch's and always sorts first. The record states
this as unreachable by reading. The shapes actually built are:

- (b) a wrapper-named FetchContent (rank 0) beside `find_package` of that name;
- (c′) a wrapper-named ExternalProject whose archive name differs from the search only
  in case (`pkg:generic/ZLib@1.3` sorts before `pkg:generic/zlib`).

Each is built in two layouts: *same-owner*, and *split-owner*, which is (a): the fetch
declared in a sub-project, the search declared and compiled by the top project.

**Acceptance Scenarios**:

1. **Given** each fixture on this branch, **When** scanned, **Then** the record states:
   how many components carry the name, which rule resolved each include, which
   component the compile edge targets, and whether that is the component the rule
   identifies.
2. **Given** each fixture scanned with the rule-ranking variant, **Then** the record
   states whether any of the three documents differs (CycloneDX ignoring
   `serialNumber`, SPDX 2.3, SPDX 3, including annotations such as C245's
   `compile-include` basis).
3. **Given** a shape that cannot be built (for example, pairing always merges the two
   entries), **Then** the record names the pairing or naming rule that prevents it.

---

### User Story 2 - The rule that matched an include decides the edge's target (Priority: P2)

When US1 reproduces a visible defect, a compile include resolved by a fetch rule
(1 or 2) targets the fetch, and one resolved by the package-search rule (3) targets
the search, whatever their PURLs or versions sort as.

**Why this priority**: it only exists if US1 reproduces.

**Independent Test**: US1's reproducing fixture(s), kept as integration tests, plus a
mutation check: reverting the ranking change makes at least one test fail.

**Acceptance Scenarios**:

1. **Given** a reproducing fixture after the change, **When** scanned, **Then** the
   compile edge targets the component the matching rule identifies, in all three
   formats, and edge parity (row B1) holds.
2. **Given** two candidates of the same kind for one name (two fetches, or two
   searches), **Then** the lower PURL still decides, so output is stable.
3. **Given** a name with only one candidate, or a rule with no candidate of its kind,
   **Then** the edge targets what it targets today.
4. **Given** every existing CMake build-tree fixture and every public-corpus golden,
   **Then** output is byte-identical (CycloneDX ignoring `serialNumber`).

---

### User Story 3 - The outcome is recorded where the next reader looks (Priority: P3)

A maintainer reading `compile_edges` or issue #1757 sees what was measured and why the
code ranks the way it does.

**Why this priority**: a documentation close-out, needed whichever way US1 goes.

**Independent Test**: inspection. The ranking comment in `compile_edges` matches the
code and cites this spec's record. #1757 is answered with the record's verdict.

**Acceptance Scenarios**:

1. **Given** US1 does not reproduce, **Then** the fixtures stay as regression tests,
   the comment states that the tie is unreachable or invisible and why, and no ranking
   code changes.
2. **Given** US2 landed, **Then** the comment describes rule-based ranking, and
   spec 1673's `us3-ranking.md` "Latent risk" section points to this spec.

---

### Edge Cases

- A rule-2 include resolves to the ExternalProject's **stamp** name, not its component
  name (spec 1673 measured `zlibdep` vs `zlib`). A rule-2 include may therefore never
  reach a tie. The record states whether it can.
- A name with a fetch candidate but a rule-3 include and **no** search candidate (or
  the reverse) keeps today's behaviour. The edge goes to the only candidate rather
  than becoming unresolved.
- Rule 4 (submodules) resolves straight to a PURL and is out of scope.
- R7.1 pairing runs only on the tree-wide walker path. A tie reachable only on another
  path is recorded, not assumed.
- A tie the variant resolves differently, but which changes nothing in any document,
  is "not reproduced" (spec 1673's standard), not a defect.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: Each US1 fixture MUST come from a real CMake build (the version is
  recorded; 4.4.5 and 3.31.6 as in spec 1673), reduced with the existing `@SRC@` /
  `@BUILD@` / `@PREFIX@` placeholder convention.
- **FR-002**: The US1 record MUST give a verdict for each built shape × layout ((b) and
  (c′), each same-owner and split-owner) and for (c) by reading: reproduced (a visible
  difference), invisible (the target differs but the documents don't), or unreachable
  (with the preventing rule named).
- **FR-003**: No change to ranking code before US1's record shows a visible defect.
- **FR-004**: If changed, the edge target MUST be chosen by the kind of rule that
  resolved the include: fetch for rules 1–2, package search for rule 3. Among
  candidates of that kind, the existing rank and PURL order break ties.
- **FR-005**: If changed, when no candidate of the matching kind exists, the edge MUST
  go to the candidate chosen today.
- **FR-006**: Output for every existing build-tree fixture and public-corpus golden
  MUST be byte-identical (CycloneDX `serialNumber` excepted).
- **FR-007**: Any fix MUST be covered by an integration test on a reproducing fixture,
  plus a recorded mutation check that the test fails without the fix.
- **FR-008**: Zero new Cargo dependencies.
- **FR-009**: The `compile_edges` ranking comment MUST describe the code as it is after
  this spec and cite the record.

### Key Entities

- **Candidate**: a surviving CMake declaration entry (FetchContent, ExternalProject,
  or `find_package`) with a component name, mechanism, and PURL.
- **Resolution rule**: which of the resolver's rules matched an include directory.
  Rules 1–2 identify a fetch and rule 3 a package search.
- **Tie**: two or more candidates whose lower-cased names equal the resolved name.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Every built shape × layout ((b), (c′) × same/split) has a recorded
  verdict backed by a committed fixture (or, if it cannot be built, its build log) and
  the probe; (c) has a verdict by reading. None is left as "not tried".
- **SC-002**: If US2 lands, in 100% of reproducing fixtures the compile edge targets
  the component the matching rule identifies, in all three formats.
- **SC-003**: 0 byte differences on existing fixtures and corpus goldens (FR-006).
- **SC-004**: If US2 lands, its mutation check fails at least one test.
- **SC-005**: Issue #1757 is answered with the verdict and a link to the record.

## Assumptions

- This branch is stacked on PR #1758. Spec 1673's probe, fixtures, test harness
  (`tests/cmake_bt_harness/`) and `tests/cmake_compile_edges.rs` are available here,
  and this branch will be rebased onto `main` once #1758 merges.
- The probe environment is spec 1673's: the pinned Debian image, CMake from PyPI, and
  Ninja.
- "Visible" means a difference in any emitted document. Logs and coverage counters
  that are identical either way don't count.
- The PURL types the CMake reader emits for fetches are confirmed from code and
  output during US1, not assumed from the issue's `pkg:bitbucket` example.
