# Tasks: CMake compile edges, the unreproduced #1717 review findings

**Input**: `specs/1673-cmake-compile-edge-findings/` (plan.md, spec.md, research.md, data-model.md, contracts/compile-edges.md, quickstart.md)
**Prerequisites**: plan.md, spec.md

**Tests**: required. Each story's verdict comes from a fixture (FR-001–FR-003), and each fix needs a mutation test (SC-003).

**Gate rule for every story:** the *Measure* tasks run first and end in a record with
a verdict. Tasks marked **(if reproduced)** are skipped when the verdict is "not
reproduced". In that case the *Close* task runs instead. No production code changes
before the story's verdict task is done (FR-003).

**Paths:**
- `F` = `specs/1673-cmake-compile-edge-findings/`
- `P` = `F/measurements/probe/`
- `FX` = `waybill-cli/tests/fixtures/cmake_build_tree/`
- `BT` = `waybill-cli/src/scan_fs/package_db/cmake/build_tree/`

## Format: `[ID] [P?] [Story] Description`

---

## Phase 1: Setup

- [X] T001 Commit the R5 local probe already written: `F/measurements/launcher-probe.sh` and `F/measurements/launcher-probe.md` (CMake 4.5.1, Unix Makefiles: launcher absent from `compile_commands.json`; file API marks SYSTEM includes with `isSystem`). No edits, just stage them with the spec, plan and research files in one commit, `Spec 1673: plan for #1734's findings`.
- [X] T002 Create the probe skeleton `P/run.sh` and `P/inner.sh`, modelled on `specs/1653-cmake-build-tree/measurements/probe/{run.sh,inner.sh}`:
  - the same pinned image (`debian@sha256:e67eeead736ff7bbe258ef088bff683635c561b1fcfefad0806c1df4ab49ce0e`) and local-only sources;
  - CMake 3.31.6 and 4.4.5 from PyPI in venvs (`pip install cmake==4.4.5`; 4.5.1 is not on PyPI, checked 2026-11-30), Ninja as the generator;
  - one function per configuration named in T006, T012, T018;
  - `image.txt` and `cmake --version` written into the output for each run.
- [X] T003 [P] Create `P/reduce.sh`, a thin wrapper that calls `specs/1653-cmake-build-tree/measurements/probe/reduce.py` by path for each 1673 configuration, so the reducer is reused rather than copied (research R6). If a 1673 configuration needs a placeholder `reduce.py` lacks, such as `@STAGE@` for US2's staging prefix, extend `reduce.py` in place, and keep spec 1653's fixtures byte-identical (re-run its reduction, then `git diff --exit-code waybill-cli/tests/fixtures/cmake_build_tree/{fetch,system,confonly,failed}`).
- [X] T004 [P] Create `P/analyze.py` (Python 3 stdlib, run with `-I -B`). Given a scan's three output documents, it prints:
  - every compile edge, meaning `dependencies` entries whose source file is a `CMakeLists.txt` with `cmake-compile-include` provenance (SPDX relationship comments carry it);
  - every edge target absent from the document's components;
  - the C246 object;
  - per name, the components carrying it.

  It reads waybill's output only to report it; a verdict cites these rows.

---

## Phase 2: Foundational (blocks every story's tests)

- [X] T005 Move the harness from `waybill-cli/tests/cmake_build_tree.rs` into a new `waybill-cli/tests/cmake_bt_harness/mod.rs`:
  - items: `Fixture`, `fixture_dir`, `copy_tree`, `materialise`, `Scan`, `binary`, `run`, `scan_bt`, `assert_bt_invariants`, `coverage_bt`, `parity`, `masked`, `assert_no_host_paths`;
  - it uses `super::corpus_harness_195` and `super::common`, and starts with `#![allow(dead_code)]`, as `tests/common/mod.rs` does;
  - `cmake_build_tree.rs` and `cmake_compile_edges.rs` each include it with `#[path = "cmake_bt_harness/mod.rs"] mod cmake_bt_harness;`, after their own `mod common;` and `corpus_harness_195` declarations;
  - do **not** put it in `tests/common/`: 196 test files include that module and only 18 include `corpus_harness_195`, so `masked` would break the other 178;
  - extend `materialise`'s placeholder set with whatever T003 added.

  Verify with `cargo nextest run -p waybill --test cmake_build_tree --color never`: the same pass count as on `main`, and no test renamed. `cargo clippy --workspace --all-targets` must also be clean.

---

## Phase 3: User Story 1 - A compile edge always points at a component in the document (P1)

**Goal**: no compile edge targets a PURL that pairing removed (FR-004, contract C1).
**Independent test**: scanning `FX/c1673-paired-search/` leaves no edge target absent in any format, and parity holds.

### Measure

- [X] T006 [US1] Add configuration `paired-search` to `P/inner.sh`. Its app is a new `P/project/paired/CMakeLists.txt` that:
  - does `find_package(Foo CONFIG REQUIRED)` with `Foo_DIR` set to `<prefix>/lib/cmake/Foo`;
  - installs a prefix **inside the source tree** (`<src>/sysroot/`) holding `lib/cmake/Foo/FooConfig.cmake`, `lib/cmake/Foo/FooConfigVersion.cmake` (version 1.2.3, so the installed-library reader emits a `cmake-package-version` record named `foo`), and `include/foo/foo.h`;
  - has one target whose source includes `<foo/foo.h>`.

  Build with `CMAKE_EXPORT_COMPILE_COMMANDS=ON`, then reduce into `FX/c1673-paired-search/`.
- [X] T007 [US1] Build `main`'s release binary. Scan the materialised fixture in all three formats (quickstart "Check a story's verdict"), and run `P/analyze.py`. Write `F/measurements/us1-stale-targets.md` with: date, host, CMake versions, the pairing case that fired (C237 `paired`), every compile edge, every absent target per format, and a **verdict**. "Reproduced" means an absent compile-edge target, or a parity difference on a compile edge, in at least one format.
- [X] T008 [P] [US1] Add `waybill-cli/tests/cmake_compile_edges.rs` (with `#![allow(clippy::unwrap_used)]`, `mod common;`, the `corpus_harness_195` `#[path]` module, and `cmake_bt_harness`) containing `us1_every_compile_edge_target_is_a_component`. It materialises `c1673-paired-search`, scans all three formats, and asserts that every target of a `cmake-compile-include` edge is a component (CycloneDX `bom-ref`, SPDX 2.3 `SPDXID` via the PURL external ref, SPDX 3 element), plus `parity(&s)`. On `main`, this test's result must agree with T007's verdict; record that in the US1 record.

### Fix (if reproduced)

- [X] T009 [US1] (if reproduced) In `waybill-cli/src/scan_fs/cmake_search_pair.rs`, make `pair` also return `BTreeMap<String, Option<String>>`, mapping each removed search entry's PURL to `Some(absorbing PURL)` for cases 1–3 and `None` for case 4 (data-model "Search rewrite"). Update both call sites in `waybill-cli/src/scan_fs/mod.rs` (~1649 and ~1819).
- [X] T010 [US1] (if reproduced) In `waybill-cli/src/scan_fs/cmake_fetch_attach.rs` `attach_compile`:
  - take the map and the current components;
  - rewrite each `to` through the map;
  - drop and count any target that is `None` or absent from the components;
  - return the count in `CompileAttach` as `dropped`.

  In `mod.rs`, write it to C246 as `compile-edges-dropped`, beside `compile-edges`. Add unit tests in the module's `#[cfg(test)]` block for the rewrite, the case-4 drop, and the unknown-target drop.
- [X] T011 [US1] (if reproduced) Document `compile-edges-dropped` in the C246 row of `docs/reference/sbom-format-mapping.md` and in the C246 sentence of `docs/reference/reading-a-mikebom-sbom.md`. Add a mutation note to `F/measurements/us1-stale-targets.md`: revert T010's rewrite, confirm T008 fails, restore, and record the command and its failing line.

### Close (if not reproduced)

- [X] T011a [US1] (N/A: US1 reproduced) (if not reproduced) Keep T008 as a regression test, and add to the record which later step (named by file:line) keeps the edge valid.

---

## Phase 4: User Story 2 - A project's own generated headers are not a dependency (P1)

**Goal**: rule 3 never treats a build root as an install prefix (FR-005, contract C2).
**Independent test**: the #1734-shape fixture gives no edge to `Sub` from generated headers, and the staged control keeps its edge.

### Measure

- [X] T012 [US2] Add two configurations to `P/inner.sh`, each with a `P/project/<name>/` app:
  - **`build-root-prefix`** (#1734's shape): the top project `configure_file`s a header into `${CMAKE_BINARY_DIR}/include/gen/config.h` and includes it. A sub-project `Sub` is built with `ExternalProject_Add(... INSTALL_DIR ${CMAKE_BINARY_DIR})`, so `Sub_DIR` becomes `<build>/lib/cmake/Sub`, and the top project does `find_package(Sub CONFIG)` after a first build. Two-phase configure, documented in the script.
  - **`staged-subpackage`** (TheRock's shape): the same, but `INSTALL_DIR ${CMAKE_BINARY_DIR}/stage/sub`, and a target that includes `<sub/sub.h>` from the staged prefix.

  Reduce into `FX/c1673-build-root-prefix/` and `FX/c1673-staged-subpackage/`.
- [X] T013 [US2] Scan both fixtures with `main`'s release binary and run `P/analyze.py`. Write `F/measurements/us2-build-root-prefix.md` with each fixture's `Sub_DIR`, the resolved prefix, the edges to `Sub`, and a **verdict**: reproduced if `build-root-prefix` has an edge to `Sub` whose only cause is an include under `<build>/include`. Also state whether any spec 1653 fixture or the TheRock census tree has a dependency installed directly into a build root, which is the cost the spec's edge case asks about.
- [X] T014 [P] [US2] In `waybill-cli/tests/cmake_compile_edges.rs`, add:
  - `us2_generated_headers_under_the_build_root_are_not_a_dependency`: no `cmake-compile-include` edge to `Sub` in `c1673-build-root-prefix`;
  - `us2_a_staged_sub_package_keeps_its_edge`: the edge exists in `c1673-staged-subpackage`;
  - `parity` on both.

### Fix (if reproduced)

- [X] T015 [US2] (if reproduced) In `BT/compile_db.rs`, add `build_roots: &'a BTreeSet<PathBuf>` to `Resolver`. In rule 3's walk, `continue` past any prefix candidate contained in `build_roots`, instead of matching or breaking (research R2), and record that the path had a build-root match (return it alongside `Option<Target>`, or report it to the caller another way). Add unit tests beside the existing `resolve` tests (~line 400): the build-root candidate is skipped, a deeper non-root prefix still matches, and a sub-build root is also skipped (spec US2 scenario 4).
- [X] T016 [US2] (if reproduced) In `waybill-cli/src/scan_fs/package_db/cmake.rs` `compile_edges`, build the set once from every `ev.dirs[].root`, canonical, and pass it to each `Resolver`. Apply the same to any other `Resolver` construction (`grep -rn "Resolver {" waybill-cli/src`). Count distinct include directories that end up treated as the project's own after a skipped build-root match into `BuildTreeCoverage` as `build_root_prefixes_skipped`, and serialise it as the C246 key `build-root-prefixes-skipped` (Principle X, spec FR-005). Document the key in the C246 row of `docs/reference/sbom-format-mapping.md` and in `docs/reference/reading-a-mikebom-sbom.md`. Assert the count is ≥1 in `us2_generated_headers_under_the_build_root_are_not_a_dependency` and 0 in the staged-control test. Mutation: drop the `continue`, confirm T014's first test fails, restore, and note it in the US2 record.

### Close (if not reproduced)

- [X] T016a [US2] (N/A: US2 reproduced) (if not reproduced) Keep both T014 tests, and record the step that already prevents the edge.

---

## Phase 5: User Story 4 - Compile-edge resolution cost is known at superbuild scale (P2)

**Goal**: a measured cost against R4's threshold (10% of scan wall time, or 2 s).
**Independent test**: `F/measurements/us4-performance.md` states both trees' medians and the verdict.

### Measure

- [X] T017 [P] [US4] Write `F/measurements/perf/generate.py` (stdlib, `-I -B`). It emits a CMake project with N targets × M translation units each and K `find_package` packages, installed into in-tree prefixes with `include/` directories, and every unit including from several packages. Parameters come from the command line. Commit `F/measurements/perf/run.sh`, which configures the project with CMake 4.4.5 from a PyPI venv (`pip install cmake==4.4.5`), `CMAKE_EXPORT_COMPILE_COMMANDS=ON` and a file-API query, without building.
- [X] T018 [US4] **Revised 2026-11-30 (user-approved):** get tree (a)'s counts from the existing artifact of spec 1653's census run, not a rerun: `gh run download 45418947072 -R kusari-sandbox/waybill-fixture-therock-sdk -n census-buildtree` (54 KB, expires 2027-02-22). Measured: 41 compile units, 7 distinct include directories, 39 `<Name>_DIR` entries (CMake 3.31.6). That subset is only four third-party subprojects, and scanning it needs a TheRock source checkout, so tree (a) is **not timed**: its counts are the baseline the ladder is sized from.
- [X] T019 [US4] **Revised:** generate a ladder of trees with T017 at about 10×, 100× and 1,000× tree (a)'s units, with package counts scaled alongside (capped where CMake's configure time makes a rung impractical, recorded as such). For each rung, time `waybill sbom scan --path <src> --cmake-build-tree <build>` 5× with a release build, and 5× more with every `compile_commands*.json` and `.cmake/api/v1/reply/` removed. Compile-edge cost = median(with) − median(without). Write `F/measurements/us4-performance.md` with host, CPU, binary commit, all raw times, medians, cost in seconds and as a share of scan time, the growth across rungs, and a **verdict** against R4's threshold (fixed before measuring): over 10% of scan time or over 2 s on any rung means a change. Every number is labelled measured; extrapolation goes under "Prediction".

### Fix (if over threshold)

- [X] T020 [US4] (if over threshold) In `waybill-cli/src/scan_fs/package_db/cmake.rs` `compile_edges`, memoise `canonical_lenient(inc)` and `r.resolve(&inc)` per distinct include string within one `ev.dirs` entry (a `HashMap<&str, Option<Target>>` local to the loop). Verify FR-007: every fixture under `FX/` scans byte-identically before and after (a loop over the `materialise`d fixtures, diffing masked CycloneDX). Re-run T019 and append the after-times to the record.

### Close (if under threshold)

- [X] T020a [US4] (N/A: over threshold, fixed) (if under threshold) Record the verdict, and attach no code change.

---

## Phase 6: User Story 5 - MSVC builds give compile edges (P2)

**Goal**: every launcher and SYSTEM-include spelling the captures show is read (FR-008, contract C4).
**Independent test**: each captured MSVC configuration gives the same compile edges as the plain capture.

### Measure

- [X] T021 [P] [US5] Write `F/measurements/msvc-probe/project/` with one library, one PRIVATE include and one SYSTEM include of a local "dependency" directory (via `find_package` with an in-tree prefix, so an edge is expected). Write `.github/workflows/msvc-probe-1673.yml` (`on: push` to `branches: [1673-cmake-compile-edge-findings]`, with the `paths` filter from research R5; no `workflow_dispatch`, no `pull_request`; actions SHA-pinned as in `.github/workflows/ci.yml`).
  - **`windows-latest` matrix:** {`cl`, `clang-cl`} × {`Ninja`, `NMake Makefiles`} × {plain, launcher via `CMAKE_C_COMPILER_LAUNCHER` set to a `.cmd` pass-through, SYSTEM include}, run in an MSVC developer shell.
  - **`ubuntu-24.04` job:** Ninja with a launcher, plus Unix Makefiles as a control.
  - Every job uploads `compile_commands.json`, `.cmake/api/v1/reply/` and `cmake --version` as an artifact.
- [X] T022 [US5] Push the branch, which triggers the workflow. Find the run with `gh run list --workflow msvc-probe-1673.yml --branch 1673-cmake-compile-edge-findings`, and wait for it with `gh run watch <id>`. Download the artifacts into `F/measurements/msvc-probe/captures/<config>/`, reduced with placeholders by a new `F/measurements/msvc-probe/reduce.py`. Write `F/measurements/us5-msvc.md` with the run ID, and per configuration and source: the token in front of the compiler, and the spelling of each include (`/I`, `-I`, `/external:I`, `-external:I`, `-imsvc`, `isSystem`).
- [X] T023 [US5] **Revised during implementation:** the captures name `D:\\a\\…` runner paths, which can't be materialised on a POSIX host, so they are committed as unit-test data (`build_tree/testdata/msvc/`) and US5's evidence is unit tests, as in spec 1653. Copy each capture that differs from the plain one into `FX/c1673-msvc-<config>/`. Scan each with `main`'s release binary, and add to the US5 record which configurations lose an edge that the plain capture gives. **Verdict** per spelling.
- [X] T024 [P] [US5] In `waybill-cli/tests/cmake_compile_edges.rs`, add `us5_msvc_configurations_match_the_plain_capture`. For each `c1673-msvc-*` fixture, the set of compile-edge targets equals the plain fixture's.

### Fix (if reproduced, per spelling)

- [X] T025 [US5] (N/A: launchers not reproduced; measurements/us5-msvc.md) (if a launcher spelling reproduced) In `BT/compile_db.rs` `include_dirs`, detect the compiler as the first argument whose file stem (lowercased, `.exe` stripped) is `cl` or `clang-cl`, skipping leading arguments only when their stem is one the captures showed as a launcher. Pass the remaining arguments to `include_flags`. Unit-test with the captured argument vectors.
- [X] T026 [US5] (if a flag spelling reproduced) In `BT/compile_db.rs` `include_flags`, add to the MSVC flag list exactly the spellings the captures showed (`/external:I`, `-external:I`, `-imsvc`), longest prefix first so `/I` doesn't shadow `/external:I`. `fragment_include_dirs` in the same file inherits this for file-API replies; add a unit test for each spelling in both paths. Mutation: remove one spelling, confirm T024 fails, restore, and record it.

### Close (if not reproduced)

- [X] T026a [US5] (done for the launcher spelling; flag spellings reproduced and fixed) (if not reproduced) Record per spelling why it does not occur, e.g. "CMake does not write the launcher into the database (generators …)", and keep T024.

---

## Phase 7: User Story 3 - A fetch outranks a package search for one name (P3)

**Goal**: the ranking comment and the behaviour agree (FR-006, contract C3).
**Independent test**: `us3_*` tests pass on the three US3 fixtures.

### Measure

- [X] T027 [US3] Add three configurations to `P/inner.sh`, with apps under `P/project/<name>/`, all with `find_package(ZLIB CONFIG)` satisfied by an in-tree prefix and a unit including from the fetched source:
  - **`archive-named-ep`**: `ExternalProject_Add(foo_ep URL file://…/zlib-1.3.tar.gz URL_HASH …)`, so `name_from_archive` names the component `zlib` (research R3);
  - **`github-named`**: a FetchContent declaration whose name is an unexpanded variable and whose `GIT_REPOSITORY` is a local repo with a GitHub-shaped URL rewrite via `url.<base>.insteadOf`, so the component takes the repository name `zlib`. If the local-only rule makes this impossible, record why and drop the configuration;
  - **`plain-named`**: `ExternalProject_Add(zlib …)`, the control R7.1 already pairs.

  Reduce each into `FX/c1673-<name>/`.
- [X] T028 [US3] Scan each fixture with `main`'s release binary and `P/analyze.py`. Write `F/measurements/us3-ranking.md` with, per fixture, the components named `zlib` and their mechanisms, the compile edge's target, and whether the include was instead counted in C246 `include-dirs-unresolved` (R3's second question). **Verdict:**
  - "reproduced (ranking)" if the edge targets the search while a fetch component survives;
  - "reproduced (unresolved)" if the include is unresolved because rule 2's stamp name (`foo_ep`) has no `by_name` key;
  - "not reproduced" otherwise.
- [X] T029 [P] [US3] In `waybill-cli/tests/cmake_compile_edges.rs`, add `us3_a_fetch_outranks_a_search_of_the_same_name`: for each US3 fixture where two components survive, the compile edge targets the fetch. **Revised during implementation:** the measurement showed the tie's right answer for the include that reaches it is the *search* (rule 3, its install prefix), and the output is identical either way. So the tests assert what the output can show instead: `us3_a_fetch_and_a_search_of_one_name_both_survive_and_resolve` and `us3_same_named_declarations_pair_and_different_names_do_not` (see `measurements/us3-ranking.md`).

### Fix (if reproduced)

- [X] T030 [US3] (N/A: not reproduced) (if "reproduced (ranking)") In `waybill-cli/src/scan_fs/package_db/cmake.rs` `compile_edges`, rank FetchContent and ExternalProject 0 and find-package 1, replacing `.map(|r| r.min(1))` with an explicit `match`, and make the comment state it. Mutation: restore `.min(1)`, confirm T029 fails, and record it.
- [X] T031 [US3] (N/A: not reproduced) (if "reproduced (unresolved)") In the same function, key `by_name` by the **declared** name as well as `entry.name` for fetch entries. The declared name is the stamp or `_deps` name the resolver returns; take it from the entry's C245 settlement key or the declaration record, whichever the reader already carries (check `fetches.rs` `Declaration`), and add no new state if one exists. Add a unit test, plus a fixture assertion that the edge exists.

### Close (if not reproduced)

- [X] T031a [US3] (if not reproduced) Correct the comment at `cmake.rs` ~495 to say ExternalProject and find-package rank equal, and why that's unreachable (R7.1 pairs same-named declarations), citing `F/measurements/us3-ranking.md`. Keep T029.

---

## Phase 8: Polish & cross-cutting

- [X] T032 Run SC-004: a scan without `--cmake-build-tree` is byte-identical to `main`, using the existing `source_only_is_byte_identical_to_main` in `waybill-cli/tests/cmake_build_tree.rs` plus a run over `FX/c1673-*` with the flag omitted.
- [X] T033 Corpus check (SC-002, SC-005): confirm no public-corpus target uses `--cmake-build-tree` (`grep -rn "cmake-build-tree" waybill-cli/tests/corpus_harness_195/`). If none does, record "goldens unaffected" in `F/measurements/README.md`. If one does, regenerate through the `public-corpus.yml` dispatch only.
- [X] T034 Write `F/measurements/README.md`: one line per story, linking its record and verdict, in the order of #1734's list. This is the text for SC-006.
- [X] T035 Delete `.github/workflows/msvc-probe-1673.yml`, and confirm the US5 record carries its run ID (plan, R5).
- [X] T036 Add the 1673 entry to `CLAUDE.md` "Recent Changes", describing only what landed. Do **not** run `update-agent-context.sh` again: it deletes older Recent Changes entries (seen during `/speckit-plan`).
- [ ] T037 Run the pre-PR gate with default features and no `+toolchain`:
  `./scripts/gate.sh --expect '>>> all pre-PR checks passed\.' --expect '^ +Summary \[ *[0-9.]+s\] [1-9][0-9]* tests? run: [1-9][0-9]* passed( \([0-9]+ slow\))?(, [0-9]+ skipped)?$' prepr -- ./scripts/pre-pr.sh`.
  Read `GATE_RESULT=` from the log. Don't pipe the gate through `head`.
- [ ] T038 Open the PR (refs #1734, #1717). Its body has the T034 table and the mutation results. After merge, comment on #1734 with the T034 lines and close it (SC-006).

---

## Dependencies & execution order

- **Setup (T001–T004)** → **Foundational (T005)** → stories.
- **Each story:** Measure → verdict → Fix or Close. Fix tasks within a story run in order.
- **Between stories:**
  - US1, US2 and US3 all edit `P/inner.sh` (T006, T012, T027) and `tests/cmake_compile_edges.rs`. Do their measure tasks one after another, or give each configuration its own `P/configs/<name>.sh` sourced by `inner.sh`, which allows parallel edits.
  - US2's fix (T015) and US5's fixes (T025, T026) both edit `BT/compile_db.rs` and must not run in parallel.
  - US1's fix touches `cmake_search_pair.rs`, `cmake_fetch_attach.rs` and `mod.rs`, which no other story touches.
  - US4 (T017–T019) and US5's capture (T021–T022) run on CI or remote runners, and can start right after T005 alongside US1.
- **Polish (T032–T038)** after every story has a verdict and its Fix or Close is done.

## Parallel example

```text
After T005:
  local:   T006 → T007 → T008        (US1 measure)
  CI:      T021 → T022               (US5 capture)
  sandbox: T017, T018                (US4 trees)
Then:      T012 → T013 → T014        (US2 measure), while T019 times runs
```

## Implementation strategy

- **MVP:** US1 (T006–T011, or T011a). It is the only finding that can make a
  document's formats disagree about an edge. Ship it as its own PR if it reproduces.
- **Then:** US2, then US4/US5 as their CI results arrive, then US3. A story that
  doesn't reproduce still lands its fixture, test and record.
- **PRs:** one PR per reproduced fix is preferred. Not-reproduced stories can share
  one "records and regression fixtures" PR.
