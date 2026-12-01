# Tasks: CMake compile edges, rank a fetch/search tie by resolution rule

**Input**: `specs/1677-compile-edge-rule-rank/` (plan.md, spec.md, research.md, data-model.md, contracts/compile-edges.md, quickstart.md)
**Prerequisites**: plan.md, spec.md

**Tests**: required. The verdict comes from fixtures (FR-001–FR-003), and any fix needs
a test plus a mutation check (FR-007).

**Gate rule:** US1 (measure) ends in a record with a verdict per row. US2's tasks
run **only if** at least one row is "reproduced". Otherwise US2 is skipped, and that
is written in the record. US3 always runs. No production code changes before T011
is done (FR-003).

**Paths:**
- `F` = `specs/1677-compile-edge-rule-rank/`
- `P` = `F/measurements/probe/`
- `P73` = `specs/1673-cmake-compile-edge-findings/measurements/probe/`
- `FX` = `waybill-cli/tests/fixtures/cmake_build_tree/`
- `CM` = `waybill-cli/src/scan_fs/package_db/cmake.rs`
- `CDB` = `waybill-cli/src/scan_fs/package_db/cmake/build_tree/compile_db.rs`
- `T` = `waybill-cli/tests/cmake_compile_edges.rs`

## Format: `[ID] [P?] [Story] Description`

---

## Phase 1: Setup

- [ ] T001 Commit the planning artifacts on branch `1677-compile-edge-rule-rank`: `F/{spec.md,plan.md,research.md,data-model.md,quickstart.md,tasks.md,contracts/compile-edges.md,checklists/requirements.md}` and the two hand-added `CLAUDE.md` Active Technologies lines. Message: `Spec 1677: plan for #1757`. Do **not** run `.specify/scripts/bash/update-agent-context.sh`; it deleted Recent Changes entries during spec 1673.
- [ ] T002 Copy the probe (research R5): `P73/{run.sh,inner.sh,reduce.sh,analyze.py,scan-fixture.sh}` and `P73/project/deps/` into `P/`. Then:
  - change each header comment to say spec 1677 and cite the spec 1673 original;
  - in `P/reduce.sh`, write fixtures as `c1677-$cfg` and make the default `CONFIGS` the four T003–T006 names;
  - in `P/inner.sh`, drop the spec 1673 configurations from the default list;
  - keep the image digest, the CMake 3.31.6 / 4.4.5 venvs and Ninja unchanged.

  `P/reduce.sh` must still call `specs/1653-cmake-build-tree/measurements/probe/reduce.py` by path.

---

## Phase 2: Foundational

None. The harness (`waybill-cli/tests/cmake_bt_harness/`), `T`, and the fixture
placeholders already exist from spec 1673.

---

## Phase 3: User Story 1 - Find out whether the tie can attribute an include to the wrong component (Priority: P1) 🎯 MVP

**Goal**: a verdict for each shape × layout (FR-002).
**Independent Test**: `F/measurements/us1-tie.md` has one row per configuration and CMake version, each ending in reproduced / invisible / unreachable, backed by committed fixtures and the probe.

- [ ] T003 [P] [US1] Create `P/project/fc-wrapper-same/`, shape (b) with one owner:
  - `CMakeLists.txt`: `project(us1 LANGUAGES C)` and `include(FetchContent)`;
  - a wrapper `function(my_fetch name url)` whose body is `FetchContent_Declare(${name} URL ${url} DOWNLOAD_COMMAND ${CMAKE_COMMAND} -E copy_directory ${DEPS}/zlib-1.3 <SOURCE_DIR>)` then `FetchContent_MakeAvailable(${name})`;
  - `my_fetch(zlibdep https://example.invalid/releases/zlib-1.3.tar.gz)`, a **literal** URL (analyze H1). The reader can't expand `${DEPS}`, and an unexpanded URL takes the unresolved-variable path (`cmake.rs` ~1365): no version, so `name_from_archive` would not rename. `DOWNLOAD_COMMAND` makes CMake copy the local directory, so nothing is fetched. The declared name is `zlibdep`, and spec 1539 `name_from_archive` should name the entry `zlib@1.3`. If CMake rejects `DOWNLOAD_COMMAND` in `FetchContent_Declare`, fall back to `-DFETCHCONTENT_SOURCE_DIR_ZLIBDEP=$WORK/deps/zlib-1.3` in T007 (the URL stays literal), and record that `_deps/zlibdep-src` is then absent;
  - `find_package(ZLIB CONFIG REQUIRED)` against the out-of-tree prefix, as in `P73/project/github-named`;
  - `add_library(app STATIC a.c b.c)` with `a.c` including `${zlibdep_SOURCE_DIR}/include` and `b.c` linked to `ZLIB::ZLIB` (so it includes `<prefix>/include`).

  Give the fetched tree no `CMakeLists.txt` that adds targets, or guard it with `SOURCE_SUBDIR` pointing at an empty directory, so `MakeAvailable` only populates. Copy `a.c`/`b.c` from `P73/project/github-named/`.
- [ ] T004 [P] [US1] Create `P/project/fc-wrapper-split/`. It is T003 with the fetch moved:
  - top `CMakeLists.txt` declares `find_package(ZLIB CONFIG REQUIRED)`, defines `my_fetch`, calls `add_subdirectory(sub)`, and builds `app` from `b.c` only;
  - `sub/CMakeLists.txt` has `project(sub LANGUAGES C)` and calls `my_fetch(zlibdep …)`.

  The project compiling the rule-3 include (top) then does not declare the fetch (research R3, split-owner).
- [ ] T005 [P] [US1] Create `P/project/ep-case-same/`, shape (c). It is T003 with these changes:
  - the wrapper body is `ExternalProject_Add(${name} URL ${url} DOWNLOAD_COMMAND ${CMAKE_COMMAND} -E copy_directory ${DEPS}/zlib-1.3 <SOURCE_DIR> UPDATE_COMMAND "" CONFIGURE_COMMAND "" BUILD_COMMAND "" INSTALL_COMMAND "")`, with `include(ExternalProject)`;
  - the call is `my_fetch(zlibdep https://example.invalid/releases/ZLib-1.3.tar.gz)`: a literal, mixed-case URL (H1). The entry is `pkg:generic/ZLib@1.3`, which sorts before `pkg:generic/zlib` (research R1; `archive_name` keeps case, as its `Catch2` unit test shows);
  - `a.c` includes the ExternalProject's `SOURCE_DIR`/include via `ExternalProject_Get_Property`.
- [ ] T006 [P] [US1] Create `P/project/ep-case-split/`. It is T005 with the wrapper call in `sub/CMakeLists.txt` (`project(sub)`), and the top declares `find_package` and compiles `b.c`.
- [ ] T007 [US1] In `P/inner.sh`:
  - give the four configurations the out-of-tree ZLIB prefix (`CMAKE_PREFIX_PATH`, as the spec 1673 US3 case does) and `-DDEPS=$WORK/deps`;
  - keep a failed configure or build's log in the output instead of aborting the run, so an unbuildable shape can be recorded as "unreachable" (FR-002).

  Then run `CONFIGS="fc-wrapper-same fc-wrapper-split ep-case-same ep-case-split" P/run.sh $TMPDIR/probe-1677` (needs Docker; run it at a time the user's CPU can be busy). Record `versions.txt` and `image.txt`.
- [ ] T008 [US1] Reduce each 4.4.5 tree that built: `CONFIGS=… P/reduce.sh $TMPDIR/probe-1677` → `FX/c1677-<cfg>/`. Check each fixture contains `@SRC@`/`@BUILD@`/`@DEPS@`/`@PREFIX@` placeholders and no absolute probe path (`grep -r /work FX/c1677-*` finds nothing). Spec 1653's and 1673's fixtures must be untouched: `git diff --exit-code FX/c1653* FX/c1673*` and the other spec 1653 fixture directories.
- [ ] T009 [US1] Build the current release binary (`cargo build --release`) and copy it to `$TMPDIR/waybill-current`. For each fixture, run `P/scan-fixture.sh $TMPDIR/waybill-current c1677-<cfg> $TMPDIR/s-<cfg>`, then `python3 -I -B P/analyze.py $TMPDIR/s-<cfg>/scan $TMPDIR/s-<cfg>/baseline`. Capture:
  - the components carrying `zlib` (any case) and `zlibdep`, with PURLs. This confirms R1's PURL types from output;
  - every compile edge and which owner emits it;
  - whether each candidate carries C245, and its `basis`;
  - C246.

  For the 3.31.6 trees (FR-001), reduce each into the scratchpad with `P/reduce.sh $TMPDIR/probe-1677 pip3.31` writing to a scratch fixture directory (not committed; point the reducer's destination there or copy the outputs away and `git checkout FX/c1677-*` after), materialise and scan them the same way, and record their rows. If a 3.31.6 tree differs from 4.4.5 in anything the verdict depends on, say so per version.
- [ ] T010 [US1] Make the R4 variant as a local, uncommitted patch:
  - `Target::Name(String, RuleKind)` in `CDB`;
  - the `by_kind` lookup with `by_name` fallback in `CM` `compile_edges` (data-model.md).

  `cargo build --release`, copy to `$TMPDIR/waybill-variant`, and scan every T009 fixture with it. Diff each document against T009's: CycloneDX with `serialNumber` removed (`jq 'del(.serialNumber)'`), SPDX 2.3 and SPDX 3 raw. Then save the patch to a file, `git diff waybill-cli/src > $TMPDIR/r4.patch` (the scratchpad), and keep it for T013–T014. Run `git checkout waybill-cli/src`, `cargo build --release`, and `git diff --exit-code waybill-cli/src`.
- [ ] T011 [US1] Write `F/measurements/us1-tie.md`:
  - date, host, CMake/Ninja versions, image digest;
  - one table row per configuration × CMake version with the data-model "US1 record row" fields;
  - the diffs from T010 quoted;
  - a **verdict** per row, and an overall verdict: "reproduced" if any row shows a document difference (edges or annotations), else "not reproduced".

  Name the preventing rule for any "unreachable" row (for example, R7.1 paired the search, or `name_from_archive` didn't rename). State that every fixture takes the tree-wide walker path, where R7.1 runs, and that the other read path is not measured (spec Edge Cases). State whether US2 runs.
- [ ] T012 [US1] In `T`, add a `// US1 (spec 1677)` section with one test per kept fixture. Each test calls `scan_checked("c1677-<cfg>")` (schema, refs and B1 edge parity), asserts `cdx_dangling_targets` is empty, and asserts the component set for `zlib`/`zlibdep` (via `names`) as T009 observed.
  - For rows that are **not** reproduced, also assert the compile-edge targets and C246 `compile-edges` exactly as observed (regression tests).
  - For **reproduced** rows, leave the target assertion to T016.

  Run `cargo nextest run -p waybill --test cmake_compile_edges --color never` and confirm it passes with today's code.

**Checkpoint**: US1's record exists with a verdict. Stop here if it says "not reproduced", and go to Phase 5.

---

## Phase 4: User Story 2 - The rule that matched an include decides the edge's target (Priority: P2) — **only if T011 reproduced**

**Goal**: contract C6.
**Independent Test**: T016's test fails on the pre-fix code (T017) and passes after the fix. Every existing fixture is unchanged (T018).

- [ ] T013 [US2] In `CDB`:
  - add `pub(crate) enum RuleKind { Fetch, Search }` (derive `Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash`);
  - change `Target::Name(String)` to `Target::Name(String, RuleKind)`;
  - rules 1–2 (the `_deps/<n>-src` and ExternalProject branches, ~lines 319/325) return `RuleKind::Fetch`, and rule 3 (~line 359) returns `RuleKind::Search`;
  - update the unit tests' `Target::Name(…)` constructions (~lines 504–551) and add `rule_kind_follows_the_rule` asserting one include per rule 1/2/3.

  Start from `git apply $TMPDIR/r4.patch` (T010) if it still applies cleanly.
- [ ] T014 [US2] In `CM` `compile_edges`:
  - build `by_kind: BTreeMap<(String, RuleKind), (usize, String, usize)>` beside the unchanged `by_name`. The candidate kind is `Search` for `cmake-find-package` and `Fetch` otherwise; keep the minimum `(rank, purl, index)` per key;
  - resolve `Target::Name(n, k)` via `by_kind.get(&(n.to_lowercase(), k)).or_else(|| by_name.get(&n.to_lowercase()))` (FR-004/FR-005);
  - update the `matches!(t, Target::Name(_))` unit filter to `Target::Name(..)`.
- [ ] T015 [P] [US2] In `CM`'s test module, add a unit test of the lookup rule over hand-built entries. The cases: fetch + search with a rule-3 target picks the search; with a rule-1 target picks the fetch; a search-only name with a rule-1 target picks the search (fallback); two fetches pick the lower `(rank, purl)`.
- [ ] T016 [US2] In `T`, for each reproducing fixture, assert C6: the top project's compile edge targets the search component and not the fetch (unless a rule-1/2 include of the fetch reaches it), in all three formats via `scan_checked`, and C245 `compile-include` sits on the rule's candidate.
- [ ] T017 [US2] Mutation check (FR-007, SC-004): replace the T014 lookup with `by_name` only, run `cargo nextest run -p waybill --test cmake_compile_edges --bin waybill --color never`, confirm T016 (and T015) fail, then revert. Record the command and failing test names in `F/measurements/us1-tie.md` § "US2 mutation".
- [ ] T018 [US2] FR-006 / SC-003: run `cargo nextest run -p waybill --test cmake_build_tree --test cmake_compile_edges --color never`. All `c1653`/`c1673` and spec 1653 fixture assertions must pass unchanged. Also confirm no corpus golden uses `--cmake-build-tree` (`grep -rn cmake-build-tree waybill-cli/tests/corpus_harness_195 waybill-cli/tests/fixtures/public_corpus | wc -l`), and record the result in the record.

**Checkpoint**: C6 holds on the reproducing fixtures and nothing else moved.

---

## Phase 5: User Story 3 - The outcome is recorded where the next reader looks (Priority: P3)

**Goal**: contract C7, and SC-005.
**Independent Test**: inspection. The comment matches the code, and spec 1673's record and #1757 point at `us1-tie.md`.

- [ ] T019 [US3] Rewrite the ranking comment above `by_name` in `CM` `compile_edges`. If US2 landed, describe the rule-kind lookup and the fallback. If not, state why the tie is unreachable or invisible, citing the verdicts. Cite `specs/1677-compile-edge-rule-rank/measurements/us1-tie.md` either way.
- [ ] T020 [P] [US3] In `specs/1673-cmake-compile-edge-findings/measurements/us3-ranking.md` § "Latent risk", add one closing sentence that points to spec 1677's record and verdict. Don't edit the measured content.
- [ ] T021 [P] [US3] Add a `CLAUDE.md` Recent Changes entry for `1677-compile-edge-rule-rank` at the top of the list, by hand. Give the verdict, what changed (or that nothing did), and **Zero new Cargo dependencies.**

---

## Phase 6: Polish & Cross-Cutting

- [ ] T022 Run the pre-PR gate on default features, with no `+toolchain` (spec 1673's command, quickstart "Gate"), and check its own exit status and both `--expect` lines. Record the `Summary` line in `F/measurements/us1-tie.md`. FR-008: `git diff --exit-code 1673-cmake-compile-edge-findings -- Cargo.lock ':(glob)**/Cargo.toml'` must exit 0.
- [ ] T023 Commit and push `1677-compile-edge-rule-rank`. Open a draft PR with **base `1673-cmake-compile-edge-findings`** (stacked on #1758), body: verdict table, mutation result (if US2), gate summary, "Refs #1757, #1734, #1758", ending with the Claude Code attribution line. Once #1758 merges, rebase onto `main` and retarget the base to `main`.
- [ ] T024 Comment on #1757 with the verdict and a link to `us1-tie.md` on the PR branch (SC-005). If the verdict is "not reproduced", say the issue can close when the PR merges.

---

## Dependencies & Execution Order

- **T001 → T002 → US1.** Within US1, T003–T006 run in parallel; then T007 → T008 → T009 → T010 → T011 → T012.
- **US2 (T013–T018)** depends on T011 = reproduced. Order: T013 → T014 → (T015 ∥ T016) → T017 → T018.
- **US3 (T019–T021)** depends on T011 and, if it runs, US2. T020 and T021 can run in parallel with T019.
- **Polish:** T022 after all code and docs; T023 after T022; T024 after T023 (it links the pushed record).

## Parallel Example: User Story 1

```text
T003 fc-wrapper-same project   ┐
T004 fc-wrapper-split project  ├─ different directories, no shared files
T005 ep-case-same project      │
T006 ep-case-split project     ┘
```

## Implementation Strategy

- **MVP = US1** (T001–T012): a verdict backed by committed fixtures. That alone answers #1757.
- If US1 reproduces, US2 lands with its test and mutation check. US3 closes either way.
- Like spec 1673's US3, the expected (not assumed) outcome may be "not reproduced" for the ExternalProject rows and something else for FetchContent. The record decides.
