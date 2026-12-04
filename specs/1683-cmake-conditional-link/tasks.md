# Tasks: A CMake link under a condition that holds by default does not make a library optional

**Input**: `specs/1683-cmake-conditional-link/` (plan.md, spec.md, research.md R1–R8, data-model.md, contracts/link-scope.md, quickstart.md, measurements/control.md)
**Prerequisites**: plan.md, spec.md
**Base**: `main` at `bb8dc224`. Gate: `./scripts/gate.sh --expect '>>> all pre-PR checks passed\.' --expect '^ +Summary \[ *[0-9.]+s\] [1-9][0-9]* tests? run: [1-9][0-9]* passed( \([0-9]+ slow\))?(, [0-9]+ skipped)?$' prepr -- ./scripts/pre-pr.sh`. Default features, no `+toolchain`, never pipe a check through `head`.

**Tests**: requested by the spec (SC-002 fixtures, SC-003 unchanged tests, SC-005 mutations, SC-007 repeatability).

**Paths** (all under `waybill-cli/`):
- `src/scan_fs/package_db/cmake/links.rs`: the link reader (`read_links`, `read_file`, `commands`, `LinkDeclaration`, `PendingLink`)
- `src/scan_fs/package_db/cmake/fetches.rs`: `Declarations` (line ~153), `read_declarations` (`reach` computed ~222), `census` (~552)
- `src/scan_fs/package_db/cmake.rs`: the `read_links` call (~394)
- `src/scan_fs/cmake_link_attach.rs`: `LinkAttachment`, `attach`, `apply_scope`
- `src/scan_fs/mod.rs`: the link/search scope block (~1637–1657)
- `tests/installed_record_scope.rs`: integration fixtures (helpers `scan`, `by_purl`, `scope`, `conds`, `shipped_record`, `bare_record`, `assert_repeatable`)

## Format: `[ID] [P?] [Story] Description`

---

## Phase 1: Setup

- [X] T001 Confirm the branch base still matches the control: build `cargo build --release -p waybill`, run `specs/1683-cmake-conditional-link/measurements/probe/probe.sh target/release/waybill <scratch>/control` and check all 11 rows equal `specs/1683-cmake-conditional-link/measurements/control.md`. Save the binary as the branch-base control for later comparisons (copy to `<scratch>/waybill-base`).
- [X] T002 [P] In the TheRock SDK fixture repository, read `census/conditions.py` and `.github/workflows/census-conditions.yml` and record in `specs/1683-cmake-conditional-link/measurements/census.md` (new, "Method" section) whether events with `kind="link"` and `kind="link-record"` on target `waybill::cmake_conditions` pass through the summariser or are dropped/rejected. If they would be dropped, note the change needed there (a fixture-repo PR, filed separately) before T012 dispatches it.

---

## Phase 2: Foundational (the evaluation, carried but not yet used)

**Purpose**: research R2–R5. Every link gets `eval`, `runs` and `category`. Scope is unchanged, so every golden and test stays byte-identical. Blocks US1–US3.

- [X] T003 Add `reach: super::reach::ReachMap` to `Declarations` in `waybill-cli/src/scan_fs/package_db/cmake/fetches.rs` and populate it from the `reach` already computed in `read_declarations` (move, do not recompute; R4, R8). Fix every `Declarations { .. }` construction site the compiler reports.
- [X] T004 In `waybill-cli/src/scan_fs/package_db/cmake/links.rs`, tokenise `if`/`elseif` arguments with `super::conditions::with_parens` in `commands()` the way `reach::parse_commands` does (R3), so `BlockStack::branches()` carries grouping. C235 strings must stay byte-identical (BlockStack already drops the sentinel tokens from `conditions()`); verify with the existing `links.rs` unit tests and `tests/installed_record_scope.rs`.
- [X] T005 Extend `LinkDeclaration` in `waybill-cli/src/scan_fs/package_db/cmake/links.rs` with `runs: bool`, `eval: super::conditions::Eval`, `category: &'static str` (data-model.md). Keep the derived ordering; for that, add `PartialOrd, Ord` to `Eval`'s derive in `waybill-cli/src/scan_fs/package_db/cmake/conditions.rs` with a comment that the order is declaration order and carries no meaning beyond sorting (F2). Add a doc comment stating `runs` is true whenever `conditions` is empty (FR-008).
- [X] T006 Change `read_links(scan_root, files)` to `read_links(scan_root, files, reach: &super::reach::ReachMap, build_tree: Option<&super::build_tree::BuildEvidence>)` in `waybill-cli/src/scan_fs/package_db/cmake/links.rs`, store both on `Ctx`, and update the call in `waybill-cli/src/scan_fs/package_db/cmake.rs` (~line 394) to pass `&decls.reach` and `build_tree`.
- [X] T007 In `read_file` (`links.rs`): add `seed_branches: &[super::conditions::Branch]` beside `seed`; at the top compute `defaults = ctx.reach.defaults_for(file)` and, when a build tree is given, `.with_overlay(&bt.overlay_for(file))`, once per file (R4, R8). Record each `PendingLink`'s chain as `[seed_branches, blocks.branches()].concat()` when it is pushed. At an `include()`, pass `seed_branches ++ blocks.branches()` to the included file alongside the existing string seed (R2). `read_links` starts every walked file with an empty branch seed. Do **not** seed with `reach_eval` (R2: the file's own reach is out of scope).
- [X] T008 When `read_file` emits each `LinkDeclaration` (`links.rs`): empty `conditions` → `eval = Holds`, `runs = true`, `category = ""`; any condition string starting with `function: ` → `runs = false`, `category = "function-body"`, `eval` still computed (R5); otherwise `eval = defaults.chain(Eval::Holds, &chain, &[], &mut atoms)`, `runs = eval.in_scope()`, `category = conditions::category(&atoms)`.
- [X] T009 In `links.rs`, emit a `tracing::debug!` with target `waybill::cmake_conditions` and spec 1641's `census` fields (`kind = "link"`, `subject` = name, `versioned = false`, `category`, `eval = eval.as_str()`, `conditions` as JSON) plus `function_body` (bool) and `file` (path relative to the scan root), once per link with conditions. Emit **after** `read_links` sorts and dedups, once per distinct (`file`, `name`, `conditions`, `eval`), not per directory (data-model "Ordering and dedup"). `fetches::census` is left as is.
- [X] T010 [P] Unit tests in the `#[cfg(test)]` module of `waybill-cli/src/scan_fs/package_db/cmake/links.rs` (with `#[cfg_attr(test, allow(clippy::unwrap_used))]`), extending the `links()` helper to return `runs`/`category`: `if(UNIX)` runs (platform); `else()` of `if(WIN32)` runs; super-build guard runs; `option(X "" ON)`+`if(X)` runs; `option(X "" OFF)`+`if(X)` does not; unknown variable runs (unknown); `function(helper)` body does not run whatever its `if()`; `if((A OR B) AND C)` with `option(A ON)`, `option(C OFF)` does not run (grouping, R3); an `include()` under `if(OFF_OPTION)` makes the included file's unconditional-looking link not run (include seed, R2); the C235 strings of every case equal the pre-change strings.
- [X] T011 Log-only check: run `cargo nextest run -p waybill --color never -E 'test(installed_record_scope) | test(cmake_link) | test(links::)'` and regenerate nothing; confirm `git status` shows no golden change. Run the probe (T001) with the new binary: all 11 rows must be unchanged.

**Checkpoint**: the evaluation exists and is logged; outputs are byte-identical. Commit as the log-only commit ("Spec 1683: evaluate each CMake link's chain, log only").

---

## Phase 3: User Story 1 — Count the records the link half wrongly excludes (P1)

**Goal**: SC-001, measured before the rule changes.
**Independent test**: `measurements/census.md` lists per tree the `cmake-conditional-link` records, their category and whether they would change scope.

- [X] T012 [US1] Add the `link-record` census event in `waybill-cli/src/scan_fs/cmake_link_attach.rs::attach`: for each record whose links are all in blocks (the branch that inserts into `out.conditional` today), emit `tracing::debug!(target: "waybill::cmake_conditions", kind = "link-record", subject = purl, versioned, category, eval, function_body, would_change, conditions)`, where `category` is the single category of its links or `compound`, `eval` the aggregate in the fixed order holds > platform > unknown > does-not-hold (the first of those any link has; so does-not-hold only when no link runs), `function_body` whether any link is in a function body, and `would_change` = any link `runs`. `attach` needs the `LinkDeclaration`s' new fields; the scope result is unchanged. Amend the log-only commit or add a second log-only commit.
- [X] T013 [US1] Census, local trees: run quickstart.md §2 on each fixture in `measurements/probe/` output and on a local checkout of TheRock if available; save the `kind="link"`/`kind="link-record"` lines' counts by category to `specs/1683-cmake-conditional-link/measurements/census.md`.
- [ ] T014 [US1] Census, TheRock and the quality corpus: push the log-only commit and dispatch the fixture repository's `census-conditions.yml` with `-f waybill_ref=<log-only sha>` (only after T002 confirms the summariser passes the new kinds). Record the run id, per-tree counts by category, `would_change` count and versioned count in `measurements/census.md`.
- [X] T015 [US1] Census, public corpus: at the log-only commit, count components with C122 `cmake-conditional-link` in `waybill-cli/tests/fixtures/public_corpus/*/cdx.json` (use `jq` and `wc -l`, never `head`) and, for each, its C235 value; record in `measurements/census.md`.
- [ ] T016 [US1] Write the census reading in `measurements/census.md`: totals, the split by category, how many change scope, how many are versioned, and the function-body count. If any record's links are all in function bodies, file the FR-003 follow-up issue with the count and trees (`gh issue create`) and link it. File the plan's other follow-up (file reach for links, R2) with the count of links in conditionally reached files if the census captured it. No figure here may appear in spec.md or plan.md before this task.

**Checkpoint**: SC-001 is met; the census informs, it does not gate (Clarifications).

---

## Phase 4: User Story 2 — A library linked under a condition that holds stays in scope (P1)

**Goal**: FR-001, FR-004. **Independent test**: each Background row as a fixture gives the stated scope in all three formats.

### Tests (write first; they fail on the log-only commit)

- [ ] T017 [P] [US2] In `waybill-cli/tests/installed_record_scope.rs`, add a helper `linked_tree(cmake_body: &str) -> tempfile::TempDir` that writes `shared/sdk/lnx/lib/cmake/waybill-fixture-sdk/waybill-fixture-sdkConfigVersion.cmake` (`PACKAGE_VERSION 1.0.0`) and a top `CMakeLists.txt` of `project(top)` plus the body, exactly as `measurements/probe/probe.sh` does, and a constant `LINK` with the probe's `target_link_directories`/`target_link_libraries` lines.
- [ ] T018 [P] [US2] Add tests in `waybill-cli/tests/installed_record_scope.rs`, one per Background row, each asserting CycloneDX scope, C122 and C235 across all three formats (use the file's existing `scan`/`by_purl`/`scope`/`conds` helpers and check SPDX 2.3 `OPTIONAL_DEPENDENCY_OF` absence/presence and the SPDX 3 annotation): `s1683_if_linux_is_required`, `s1683_if_unix_is_required` (C235 `["UNIX"]`, no C122), `s1683_else_of_win32_is_required`, `s1683_superbuild_guard_is_required`, `s1683_option_on_is_required`, `s1683_unknown_condition_is_required`, `s1683_option_off_stays_optional` (C122 `cmake-conditional-link`, C235 `["X"]`), `s1683_function_body_stays_optional`, `s1683_unconditional_link_unchanged` (no C235).
- [ ] T019 [P] [US2] Add `s1683_any_running_link_keeps_record_in_scope` (one link under `option(X OFF)`, another under `if(UNIX)`: in scope, C235 the union `["UNIX","X"]`) and `s1683_function_body_plus_running_link_is_required` (Edge Cases) in `waybill-cli/tests/installed_record_scope.rs`.
- [ ] T020 [P] [US2] Add `s1683_include_site_condition_decides` (an `include(sub.cmake)` under `option(X OFF)`+`if(X)`, the link unconditional inside `sub.cmake`: Optional; same with `option(X ON)`: required) and `s1683_build_tree_overlay_decides` (a build tree whose `CMakeCache.txt` sets `X:BOOL=OFF` over `option(X "" ON)`: Optional, following the existing build-tree fixtures' setup) in `waybill-cli/tests/installed_record_scope.rs`.

### Implementation

- [ ] T021 [US2] In `waybill-cli/src/scan_fs/cmake_link_attach.rs`, add `conditions_only: BTreeMap<String, BTreeSet<String>>` to `LinkAttachment` with a doc comment (data-model.md), and in `attach` keep each record's links' `runs` alongside their conditions: after the existing `unconditional || scoped || targeted` skip, put a record with any running link into `conditions_only`, otherwise into `conditional` (R6). Update the module doc (lines ~15–30) to state the narrowed rule.
- [ ] T022 [US2] Add `pub(crate) fn apply_conditions(components: &mut [ResolvedComponent], conditions_only: &BTreeMap<String, BTreeSet<String>>)` in `waybill-cli/src/scan_fs/cmake_link_attach.rs`: writes C235 (`ANN_CMAKE_LINK_CONDITIONS`) only, never scope or C122 (FR-004).
- [ ] T023 [US2] In `waybill-cli/src/scan_fs/mod.rs` (~1654–1657), after `record_scopes`, remove `scopes.required` records from `links.conditions_only` the same way `link_conditional.retain` does, then call `cmake_link_attach::apply_conditions(&mut components, &link_conditions_only)`. A search-required record gets nothing from the link half, as today (FR-004, contract "Combined with the search half").
- [ ] T024 [US2] Run T018–T020 and the probe; each row must match quickstart.md §1's expected table.

**Checkpoint**: US2 delivers the fix.

---

## Phase 5: User Story 3 — Links and searches agree (P2)

**Goal**: FR-005. **Independent test**: link+search fixtures give FR-005's scope.

- [ ] T025 [P] [US3] Add to `waybill-cli/tests/installed_record_scope.rs`: `s1683_search_off_link_unix_is_required`, `s1683_search_and_link_off_is_optional` (C122 from the search or link half as today; record which), `s1683_search_unix_link_off_is_required` (no C235 and no C122 from the link half, as today; FR-004) and `s1683_search_and_link_unix_is_unchanged` (the control's `search+link-if-unix` row: required, no C235), each over all three formats. Reuse T017's helper plus a `find_package(waybill-fixture-sdk)` under the stated condition.
- [ ] T026 [US3] Confirm `waybill-cli/src/scan_fs/cmake_search_pair.rs::record_scopes` needs no change (it reads `link_conditional`, R6): T025 passes without editing it. If it does not, stop and record why in `research.md` R6 before changing `record_scopes`.

---

## Phase 6: User Story 4 — Nothing else changes (P2)

**Goal**: FR-006, FR-008, SC-003, SC-004, SC-006, SC-007.

- [ ] T027 [US4] Add `s1683_no_block_link_is_byte_identical` to `waybill-cli/tests/installed_record_scope.rs` in the style of `i_ctl_is_byte_identical_to_main`, and `s1683_edges_unchanged` asserting the edge set (from, to, type) of an `if(UNIX)` fixture equals that of the same tree with the link unconditional (FR-006, L4).
- [ ] T028 [P] [US4] Add `s1683_repeatable_and_parity` in `waybill-cli/tests/installed_record_scope.rs`: for each T018 fixture, `assert_repeatable` (10 scans) and run `waybill sbom parity-check` and the CycloneDX 1.6 schema check (`tests/common/cdx_schema.rs`) (SC-007, L5).
- [ ] T029 [US4] Run `cargo nextest run --workspace --no-fail-fast --color never`; any failing test that pins a scope FR-001/FR-005 changes is updated and listed, with its FR, in `specs/1683-cmake-conditional-link/measurements/corpus.md` (SC-003). No other test may change.
- [ ] T030 [US4] Regenerate the public-corpus goldens (the m195 harness's regenerate mode); diff against main's goldens and trace every changed component to FR-001/FR-005 in `measurements/corpus.md`. Expected changes are only on records the census (T015) listed with `would_change`; anything else is a defect to fix before continuing (SC-004).
- [ ] T031 [US4] TheRock and quality corpus vs the branch-base control (`measure-source` workflow, as spec 1641 run 44959627444): equal component and edge counts, every changed component traced; scan time median of ≥3 ≤ 1.05× base (SC-004, SC-006). Record run ids and figures in `specs/1683-cmake-conditional-link/measurements/therock.md`.

---

## Phase 7: Polish & Cross-Cutting

- [ ] T032 SC-005 mutations, each run against `cargo nextest run -p waybill --color never -E 'test(s1683) | test(links::)'` and reverted: (a) `runs = true` always; (b) `runs = conditions.is_empty()` (no evaluation); (c) aggregation "all links run" instead of "any"; (d) `Unknown` treated as not running; (e) `apply_conditions` not called / `conditions_only` merged back into `conditional` (FR-005). Record which test fails for each in `specs/1683-cmake-conditional-link/measurements/mutations.md`; a mutation no test catches gets a test.
- [ ] T033 [P] FR-009: in `docs/reference/sbom-format-mapping.md`, rewrite C235's "Present iff the record's C122 value is `cmake-conditional-link` …" sentence (row at ~line 275) to contracts/link-scope.md rows 3–4 (present on Optional records and on in-scope records whose links are all in blocks, at least one running by default; spec 1683, #1655), and add to C122's `cmake-conditional-link` entry (~line 174) the narrowing sentence spec 1641 gave `cmake-conditional`, for links.
- [ ] T034 [P] Rewrite the 1683 placeholder in CLAUDE.md's Recent Changes with the shipped behaviour, the census figures (T016) and the corpus/TheRock outcome (T030–T031). Keep it one entry; do not run `update-agent-context.sh` (it trims older entries).
- [ ] T035 Tick every task above in this file, update `plan.md`'s Follow-ups with the filed issue numbers, and run the pre-PR gate (header command). Report the `Summary` line and `GATE_RESULT`.
- [ ] T036 Open the PR against `main` (`Refs #1655`, closes it if the fix lands), body summarising the census, the fixture table and the corpus trace.

---

## Dependencies

- Phase 1 → Phase 2 → {US1, US2}. T002 must finish before T014.
- US1 (T012–T016) must complete before US2's implementation is committed (SC-001: census before the rule), but US2's tests (T017–T020) can be written in parallel with US1.
- US3 depends on US2's T021–T023. US4 depends on US2 and US3.
- Polish depends on all stories; T032 needs T018–T025.

## Parallel opportunities

- T002 alongside T001; T010 alongside T009 once T008 lands.
- T017–T020 (one file, but independent test functions: draft together, commit together) alongside T013–T016.
- T025 and T027–T028 together after T023; T033 and T034 together.

## Implementation strategy

1. Log-only commit (Phases 1–2 + T012), census (US1).
2. MVP: US2 (T017–T024): the defect is fixed.
3. US3 confirms the combined rule; US4 proves nothing else moved; Polish documents and gates.
