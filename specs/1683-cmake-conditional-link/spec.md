# Feature Specification: A CMake link under a condition that holds by default does not make a library optional (#1655)

**Feature Branch**: `1683-cmake-conditional-link`
**Created**: 2026-12-02
**Status**: Draft
**Input**: #1655. Spec 1543's link half makes an installed-library record Optional (C122 `cmake-conditional-link`) when every link to it sits inside a block, whatever the condition. A shipped library linked only under `if(UNIX)` or `if(WIN32)` is reported as not shipping. This is the defect class spec 1641 fixed for fetches and package searches (#1639). Refs #1655, #1639, #1602, #1543. Based on `main` after #1758 (spec 1673) and #1783 (spec 1680) merged, which changed the scope-combining code this spec feeds.

## Background

Spec 1543 (#1602) attaches an installed-library record (spec 1531: a pkg-config file or a CMake package version file in an install location) to the project that links it by link directory and plain name. It was written for vendored prebuilt SDKs that no `find_package` reaches, such as TheRock's `wkmi`. Its scope rule: a record linked only inside blocks (`if()`, `elseif()`, `else()`, `function()`), with no unconditional link, no existing scope and no incoming edge, is Optional. That is CycloneDX `scope: excluded` and SPDX 2.3 `OPTIONAL_DEPENDENCY_OF`, with C122 `waybill:optional-derivation` = `cmake-conditional-link` and C235 `waybill:cmake-link-conditions` recording the union of the conditions.

Spec 1641 changed the same catch-all for fetches (C232) and package searches (C236). A condition is evaluated three-valued in the default configuration. A platform check, its negation and the super-build guard hold; an option takes its default from definitions in reach; anything unreadable is unknown and kept in scope. Only a chain that does not hold by default leaves the component Optional. The link half was not covered.

**Measured** (`measurements/control.md`, branch base `bb8dc224`). One record, linked by directory and plain name from the top `CMakeLists.txt` under each condition:

| Enclosing condition | Today |
|---|---|
| none | required |
| `if(CMAKE_SYSTEM_NAME STREQUAL "Linux")` | excluded, `cmake-conditional-link` |
| `if(UNIX)` | excluded, `cmake-conditional-link` |
| `else()` of `if(WIN32)` | excluded, `cmake-conditional-link` |
| super-build guard | excluded, `cmake-conditional-link` |
| `option(X "" ON)` + `if(X)` | excluded, `cmake-conditional-link` |
| `option(X "" OFF)` + `if(X)` | excluded, `cmake-conditional-link` |
| `if(SOME_UNSET_THING)` (unknown) | excluded, `cmake-conditional-link` |
| inside a `function()` body | excluded, `cmake-conditional-link` |

Only the default-OFF row is optional in the default configuration. With a `find_package` of the same name beside the link, spec 1641's evaluation of the search already decides correctly (`if(UNIX)` required, default-OFF Optional). So the defect reaches only records that **links alone** bring into the graph. How many there are on TheRock or the corpora is not yet measured (SC-001).

## Clarifications

### Session 2026-12-02

- Defaults taken without asking, each following spec 1641's recorded decision for the same question (see Assumptions): an unknown chain keeps a record in scope; C235 keeps recording conditions for a record that is no longer Optional.
- Q: Does a link inside a `function()`/`macro()` body count as conditional? → A: Yes, as today (FR-003), matching spec 1641's treatment of `cmake-function-body`. The census counts these records separately, and if it finds any, a follow-up issue is filed with the count to decide whether a helper function's links should count as running.
- Q: Does the census (SC-001) gate the fix, as spec 1680's US1 gated its US2? → A: No. The census only informs: the fixtures already reproduce the defect (`measurements/control.md`), which is the bar spec 1680's gate applied. The fix lands whatever the census finds; a zero count is recorded in the census and lowers the PR's priority.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Find out how many records the link half wrongly excludes (Priority: P1)

Before any rule changes, a maintainer counts the records that links alone make Optional on TheRock, the quality corpus and the public corpus. The count is split by the kind of condition, and gives how many would change scope and how many of those carry a version.

**Why this priority**: The defect is confirmed on fixtures but its reach is not. CLAUDE.md's measure-first rule and spec 1641's precedent both require a census before the design is fixed. The census does not gate the fix (Clarifications): the fixtures already reproduce the defect. A zero count on every real tree is recorded and lowers the PR's priority; the fix lands either way, since it is cheap and closes a known inconsistency between the link and search halves.

**Independent Test**: A record in `measurements/` lists, per tree, the records with C122 `cmake-conditional-link`, each link's conditions and their category, and what each would become under FR-001–FR-004.

**Acceptance Scenarios**:

1. **Given** TheRock's source tree, the quality corpus and the public corpus at their pins, **When** the census runs at a log-only commit, **Then** it reports, per tree, the count of `cmake-conditional-link` records by category (platform, super-build guard, option ON, option OFF, literal, unknown, function body, compound), and the count that would change scope.
2. **Given** the census, **When** it is written up, **Then** no figure in this spec or the plan was predicted before it ran.

---

### User Story 2 - A library linked under a condition that holds stays in scope (Priority: P1)

A team scans a source tree that links a vendored SDK only under a platform check, the super-build guard or a default-ON option. They give the SBOM to a vulnerability scanner that ignores excluded components. The SDK is scanned.

**Why this priority**: This is the defect. The excluded library is one the tree ships.

**Independent Test**: Each row of the Background's table is a fixture. Under a platform check, its `else()`, the super-build guard, a default-ON option or an unknown condition, the record is in scope in all three formats, and C235 still records the condition. Under a default-OFF option it stays Optional with `cmake-conditional-link`.

**Acceptance Scenarios**:

1. **Given** a record linked only under `if(UNIX)`, **When** scanned, **Then** it is in scope in every format, carries no C122, and C235 lists `UNIX`.
2. **Given** a record linked only in the `else()` of `if(WIN32)`, **When** scanned, **Then** it is in scope.
3. **Given** a record linked only under the super-build guard, **When** scanned, **Then** it is in scope.
4. **Given** `option(X "" ON)` and a record linked only under `if(X)`, **When** scanned, **Then** it is in scope.
5. **Given** `option(X "" OFF)` and a record linked only under `if(X)`, **When** scanned, **Then** it is Optional with C122 `cmake-conditional-link` and C235, as today.
6. **Given** a record linked only under a condition the rule cannot read, **When** scanned, **Then** it is in scope with C235.

---

### User Story 3 - Links and searches agree (Priority: P2)

A record reached by both a link and a package search gets one scope that both halves would accept, decided by the same evaluation.

**Why this priority**: Spec 1614 R7.2 combines the two halves; after this spec they must use the same rule, or one half's stale answer overrides the other's.

**Independent Test**: Fixtures pairing a link and a search under different conditions give the scope FR-005 predicts.

**Acceptance Scenarios**:

1. **Given** a record searched under a default-OFF option and linked under `if(UNIX)`, **When** scanned, **Then** it is in scope (the link runs by default).
2. **Given** a record searched and linked only under a default-OFF option, **When** scanned, **Then** it is Optional, as today.
3. **Given** a record searched under `if(UNIX)` and linked under a default-OFF option, **When** scanned, **Then** it is in scope, as today.

---

### User Story 4 - Nothing else changes (Priority: P2)

Link matching, edge attachment, owners, test scoping and every other reader behave as before, except where FR-001 changes a scope.

**Why this priority**: Spec 1543's matching rules were measured on TheRock. A scope fix must not move an edge.

**Independent Test**: Every existing link and installed-record fixture, and a tree with no conditional link, give the same output as the branch base.

**Acceptance Scenarios**:

1. **Given** a tree with no link inside a block, **When** scanned, **Then** the output is byte-identical to the branch base.
2. **Given** any fixture, **When** scanned, **Then** its edges (from, to, type) are identical to the branch base's.

### Edge Cases

- **Several links to one record:** the record is in scope when any link's chain holds or is unknown, and Optional only when every link's chain does not hold (and FR-005's search rule agrees). C235 is the union of every link's conditions.
- **A link reached through `include()`:** the conditions at the include site are part of the chain (the reader already carries them as a seed), and evaluate like any enclosing condition.
- **A link in a subdirectory:** option defaults in reach follow spec 1641 FR-002: the same file, files that `include()` it, and enclosing directories' `CMakeLists.txt` and their includes.
- **A link inside a `function()`/`macro()` body:** unchanged (FR-003). It still counts as conditional, as spec 1641 left the `cmake-function-body` fetch shape alone. A record with one function-body link and one link whose chain holds is in scope (FR-001: any link that runs suffices).
- **A link inside `foreach()`/`while()`:** not a condition today (the block stack records no condition for a loop) and not changed.
- **`BUILD_TESTING` or a test directory:** the link half has no Test rule today; this spec adds none. A link under `if(BUILD_TESTING)` evaluates as an option like any other.
- **A configured build tree overlay** (spec 1653 US2): where a build tree supplies configured values, the evaluation uses them, as spec 1641's search evaluation does.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: An installed-library record that is Optional today only because of the link half (C122 `cmake-conditional-link`) MUST be in scope when at least one link's enclosing chain holds or is unknown in the default configuration. It stays Optional with C122 `cmake-conditional-link` only when every link's chain does not hold by default.
- **FR-002**: A link's chain MUST be evaluated with spec 1641's rule unchanged: the same atoms (platform predicates and their negations, the super-build guard, option and literal defaults in reach, everything else unknown), the same three-valued operators, the same `else`/`elseif` and nesting semantics, and the same reach for defaults. The chain is the link's include-site and enclosing blocks only: unlike a search's, it does not start from the conditions under which `add_subdirectory()` reaches the link's file, which C235 has never recorded (research R2; a follow-up decides whether it should).
- **FR-003**: A link inside a `function()`/`macro()` body MUST keep today's treatment (conditional), independent of any `if()` around it. If the census (SC-001) finds any record whose links are all in function bodies, a follow-up issue MUST be filed with the count and the trees they occur in.
- **FR-004**: C235 MUST record the union of every link's conditions for each record whose links are all inside blocks and whose scope the link half decides, whether or not it is Optional after FR-001. A record now in scope carries C235 and no C122. A record a package search requires keeps today's output: the link half writes neither C122 nor C235 on it.
- **FR-005**: Where links and package searches both reach a record, the combined rule (spec 1614 R7.2) MUST treat a link whose chain holds or is unknown as an unconditional link. A record is Optional only when no link and no search runs by default, nothing else scopes it, and nothing targets it.
- **FR-006**: Edges, owners, root anchors, link matching and every other component's output MUST be unchanged.
- **FR-007**: The three formats MUST agree (`waybill sbom parity-check`). CycloneDX MUST validate against the vendored 1.6 schema.
- **FR-008**: A scan with no link inside a block MUST be byte-identical to the branch base. Repeat scans MUST produce identical output.
- **FR-009**: The C122 and C235 rows of `docs/reference/sbom-format-mapping.md` MUST state when a conditionally linked record is in scope.
- **FR-010**: No new Cargo dependencies.

### Key Entities

- **Link:** one `target_link_libraries`/`link_libraries` plain name paired with a link directory, with the conditions reaching it (spec 1543).
- **Link chain:** the enclosing blocks and include-site conditions of one link, as C235 records them.
- **Evaluation:** *holds*, *does not hold*, *unknown* or *platform*, per spec 1641; everything but *does not hold* runs by default.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Before the rule changes, a census at a log-only commit counts `cmake-conditional-link` records on TheRock's source tree, the quality corpus and the public corpus, split by category (platform, super-build guard, option ON, option OFF, literal, unknown, function body, compound), with the count that would change scope and how many of those are versioned. No figure is predicted before it runs. The census informs the PR's priority and the follow-ups; it does not decide whether US2–US4 ship.
- **SC-002**: Every row of the Background's table and every User Story 2–3 scenario has a fixture giving the stated scope in all three formats. On the branch base, each fixture this spec changes gives Optional (the control, `measurements/control.md`).
- **SC-003**: Every existing link and installed-record test passes unchanged, except tests that pin a scope FR-001 changes, each named and traced.
- **SC-004**: The public corpus regenerated on the branch differs from the committed goldens only in records whose scope FR-001 or FR-005 changes, each traced. TheRock's source tree and the quality corpus, against a branch-base control, have equal component and edge counts, and every changed component is traced to an FR.
- **SC-005**: Removing any one part of the rule (the per-link evaluation, the "any link runs" aggregation, the unknown-keeps-in-scope case, or FR-005's combination) makes at least one test fail.
- **SC-006**: Scan time on TheRock's source tree is at most 1.05× the branch base's, median of at least 3 runs.
- **SC-007**: Every fixture scanned 10 times gives byte-identical output, parity-check agrees, and CycloneDX validates.

## Assumptions

- **Unknown keeps a record in scope.** Spec 1641's clarification for fetches and searches applies: over-reporting an optional feature is spec 1269's safe direction, and C235 is the record of what gates it. #1655 asks for the same.
- **C235 is kept on an in-scope record** (FR-004), as spec 1641 FR-005 kept C232 and C236, so the conditions remain visible to a consumer.
- **Function bodies are out of scope** (FR-003, Clarifications), matching spec 1641, which left `cmake-function-body` alone. Whether a helper function's links should count as running is the follow-up FR-003 files, informed by the census.
- **"Supported platform"** and **command-line overrides** mean what spec 1641 says: a platform the tree declares any condition for; the default configuration is what the SBOM describes.
- **The census** follows spec 1641's method: a log-only commit, TheRock through the fixture repository's CI workflow, quality-corpus targets at their pins, and the public corpus.
- **Base.** #1758 and #1783, which change how search and compile scopes combine (`cmake_search_pair.rs`, `scan_fs/mod.rs`), are merged; this branch is based on `main` at `bb8dc224`.
- **Out of scope:** the fetch and search halves (spec 1641), Test scoping for links, and link matching itself.
