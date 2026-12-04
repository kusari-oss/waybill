# Tasks: One interface for readers, and the first readers moved onto it

**Input**: `specs/1689-cataloger-trait/` (spec.md, plan.md, research.md, data-model.md, contracts/cataloger.md, quickstart.md)
**Tests**: required by the spec (Testing section).

Paths are relative to the repository root. `PDB` = `waybill-cli/src/scan_fs/package_db`, `CAT` = `waybill-cli/src/scan_fs/catalog`, `M` = `specs/1689-cataloger-trait/measurements`.

Rules for every task: no `+toolchain`; never pipe a check through `head`; revert a mutation with `cp` and confirm with `cmp`; fixtures use `waybill-fixture-*` names; goldens are regenerated, never hand-edited.

## Phase 1: Measure (no code)

- [X] T001 Record the slice in `M/slice.md` (FR-001): for each of the 24 readers that finalize inside `run_shared_walker_pilot` (`PDB/mod.rs`), one row with: in or out; `finalize` signature; which `read_all` parameters it uses; every `std::env::var` reachable from its `registration`, callbacks and `finalize` (file:line); what it does on unreadable input (log level and message, or panic, or error); its registration position and its splice line in `read_all`; anything between the pilot and its splice that touches its entries; whether its `finalize` logs, and whether it reads or writes state another reader touches. A reader is in only if its sole output is `Vec<PackageDbEntry>`, its sole inputs are walker state and `read_all` parameters (so no flag-set environment variable, FR-005), and its `finalize` touches no shared state. If more than 5 of the expected 15 are out, stop and report. Expected in: erlang, scala, kotlin_dsl, gem, nuget, pants_shell, cocoapods, composer, dart, nix, elixir, swift, vcpkg, conan, bazel. If a reader fails the rule, mark it out with the reason and remove it from T012–T026 and `BUILTIN_CATALOGERS`.
- [X] T002 In `M/slice.md`, record whether registration order is observable (research R3): read `waybill-cli/src/scan_fs/walk_registry/walker.rs` and `waybill-cli/src/report/` for any output or dispatch that depends on the order of `registrations()`. State the finding and the file:line evidence.
- [X] T003 Record the baseline in `M/baseline.md` (FR-002): base commit SHA; `git status --short waybill-cli/tests/fixtures` empty after `./scripts/regen-goldens.sh` at the base commit; `cargo run -p xtask -- bench` medians per fixture (the command, the machine, min/median/max); the list of `read_all` callers (`grep -rn 'read_all(' waybill-cli/src waybill-cli/tests`), each marked production or test. Also (US1 scenario 3): build a temp tree of malformed `waybill-fixture-*` manifests for at least five slice readers (for example a truncated `Gemfile.lock`, invalid JSON in `composer.lock`, invalid YAML in `pubspec.lock`, a broken `packages.lock.json`, a broken `mix.lock`), commit the tree's generator as a test helper in `waybill-cli/tests/common/`, scan it with the base-commit binary, and save the CycloneDX document (masked) and the sorted WARN lines to `M/malformed-baseline/`.

## Phase 2: Foundational (blocks every story)

- [X] T004 Create `CAT/mod.rs` with `CatalogerId` (alias of `walk_registry::ReaderId`), `CatalogContext<'a>` (8 fields, data-model.md), `PathClaims`, `CatalogOutput` (private fields; `Default`, `from_entries`, `with_components`, `with_claims`; one extra `#[cfg(test)]` field for FR-008a; one consuming `into_parts() -> CatalogParts` for `read_all`), `CatalogError` (`thiserror`: message plus optional boxed source, built only by `CatalogError::new`) and the `Cataloger` trait (research R4). Add `pub(crate) mod catalog;` to `waybill-cli/src/scan_fs/mod.rs`. Module-level doc comment states the contract in `contracts/cataloger.md`.
- [X] T005 Create `CAT/dispatch.rs`: `CatalogOutputs` (`take(id)`, `drain_unpinned()`, debug assertion that nothing remains when dropped after a drain), a function that calls `registration(ctx)` for one cataloger with the pilot's existing WARN text on failure, and a function that, given the built registry and a slice of catalogers, calls `finalize` for each registered one in list order, stamps the output with its identifier, and on `Err` logs one `tracing::warn!` with `cataloger` and `error` fields and stores no output (FR-010, FR-012a).
- [X] T006 Unit tests in `CAT/dispatch.rs` (`#[cfg(test)]`, `#[cfg_attr(test, allow(clippy::unwrap_used))]`) with a synthetic `waybill-fixture-cataloger` defined in the test module: (a) entries come back stamped with its identifier, in the order returned; (b) a cataloger returning `Err` has no output and a second cataloger's output is intact; (c) a failed cataloger's partial results are not kept; (d) two catalogers finalize in list order (a shared counter records the order); (e) two catalogers with one identifier make `ReaderRegistryBuilder::build` fail (FR-011); (f) `take` twice returns empty the second time; (g) an output built with `from_entries` only has empty components, relationships and claims; (h) the `#[cfg(test)]` extra field exists and defaults empty (FR-008a's control).
- [X] T007 Change `read_all` in `PDB/mod.rs` to `read_all(ctx: &CatalogContext<'_>)`. Inside, bind the old names from `ctx` so the body is otherwise unchanged; drop `_deb_codename`. Update every caller from T003's list (`waybill-cli/src/scan_fs/mod.rs`, `waybill-cli/src/report/mod.rs`, tests in `PDB/mod.rs`) to build a context. `run_shared_walker_pilot` takes `ctx` in place of the parameters it duplicates.
- [X] T008 Verify Phase 2 changed no output: `cargo clippy --workspace --all-targets`; `cargo nextest run -p waybill --no-fail-fast --color never`; `./scripts/regen-goldens.sh` then `git status --short waybill-cli/tests/fixtures` empty. Record the three results in `M/baseline.md` under "after the context change".

**Checkpoint**: types and dispatcher exist and are tested; `read_all` has one parameter; no reader migrated; goldens unchanged.

## Phase 3: User Story 1 - A scan produces exactly the document it produced before (P1)

**Goal**: the 15 readers run through the trait and every document is byte-identical.
**Independent test**: format goldens regenerate with no diff; three scans identical.

- [X] T009 [US1] Create `CAT/builtin.rs` with `pub(crate) const BUILTIN_CATALOGERS: &[&dyn Cataloger]`, initially empty, and a doc comment: the list is in pilot finalize order; a cataloger with no pinned position is registered and spliced after the pinned ones.
- [X] T010 [US1] In `run_shared_walker_pilot` (`PDB/mod.rs`): add `catalog: CatalogOutputs` to `SharedPilotOutput`; after the existing registrations, register every `BUILTIN_CATALOGERS` entry that has no pinned registration position; after the walk, run the dispatcher over `BUILTIN_CATALOGERS` and store the result. With the list empty this must change nothing (run T008's three checks).
- [X] T011 [US1] Write the migration recipe at the top of `CAT/builtin.rs` as a comment, and follow it for T012–T026. Per reader `X`: (1) in `X`'s module add a zero-sized `pub(crate) struct XCataloger;` and `impl Cataloger` whose `registration` calls the existing `registration()` and whose `finalize` calls the existing `extract_*` and `finalize` with values from `ctx`, returning `Ok(CatalogOutput::from_entries(..))`; (2) add `&XCataloger` to `BUILTIN_CATALOGERS` at its pilot-order position; (3) in the pilot, replace the `register("x", x::registration())` line with a registration through the dispatcher at the same position, and delete `X`'s extract/finalize block; (4) in `read_all`, replace `out.extend(std::mem::take(&mut shared_pilot.x))` with `out.extend(shared_pilot.catalog.take(ReaderId::X).into_parts().entries)` at the same line (claims, components and relationships of a pinned cataloger are handled with the unpinned ones in T032); (5) delete `X`'s field from `SharedPilotOutput`; (6) remove `pub(crate)` from `X`'s `registration`, `extract_*` and `finalize`; (7) `cargo nextest run -p waybill X` and the format-golden check.
- [X] T012 [US1] Migrate erlang (`PDB/erlang.rs`, `PDB/mod.rs`, `CAT/builtin.rs`) per T011.
- [X] T013 [US1] Migrate scala (`PDB/scala.rs`) per T011.
- [X] T014 [US1] Migrate kotlin_dsl (`PDB/kotlin_dsl/mod.rs`) per T011.
- [X] T015 [US1] Migrate gem (`PDB/gem.rs`) per T011.
- [X] T016 [US1] Migrate nuget (`PDB/nuget/mod.rs`) per T011.
- [X] T017 [US1] Migrate pants_shell (`PDB/pants_shell/mod.rs`) per T011.
- [X] T018 [US1] Migrate cocoapods (`PDB/cocoapods.rs`) per T011.
- [X] T019 [US1] Migrate composer (`PDB/composer.rs`) per T011.
- [X] T020 [US1] Migrate dart (`PDB/dart.rs`) per T011.
- [X] T021 [US1] Migrate nix, the flake.lock reader only (`PDB/nix/mod.rs`) per T011.
- [X] T022 [US1] Migrate elixir (`PDB/elixir.rs`) per T011.
- [X] T023 [US1] Migrate swift (`PDB/swift/mod.rs`) per T011.
- [X] T024 [US1] Migrate vcpkg (`PDB/vcpkg.rs`) per T011.
- [X] T025 [US1] Migrate conan (`PDB/conan.rs`) per T011.
- [X] T026 [US1] Migrate bazel (`PDB/bazel.rs`) per T011.
- [X] T027 [US1] Test in `PDB/mod.rs` tests: `BUILTIN_CATALOGERS` identifiers, in order, equal the expected list (the pilot's finalize order for the migrated readers), so a reorder fails by name (FR-013; the dispatch-order mutation's target).
- [X] T028 [US1] Test in `waybill-cli/tests/` (new file `cataloger_byte_identity.rs`): a temp tree with `waybill-fixture-*` manifests for at least gem, composer, dart, nuget and elixir; scan it three times through the binary; the three CycloneDX documents are equal after `mask_nondeterministic`; `assert_parity` across the three formats (US1 scenario 2, SC-007).
- [X] T029 [US1] Test in `PDB/mod.rs` tests: with `include_dev` false and then true in the context, a `waybill-fixture-*` Gemfile.lock tree yields different entry sets, matching what the gem reader's own tests expect (the context mutation's target, US1 scenario 3 for inputs).
- [X] T047 [US1] Test in `PDB/mod.rs` tests: build the full production registry (every registration the pilot makes, legacy and `BUILTIN_CATALOGERS`) for a temp root and assert `build()` succeeds (FR-011: no duplicate identifier can reach a scan).
- [X] T048 [US1] Test in `waybill-cli/tests/cataloger_byte_identity.rs`: scan T003's malformed-manifest tree; the masked CycloneDX document equals `M/malformed-baseline/`'s and the sorted WARN lines are equal (US1 scenario 3). The saved files are copied to `waybill-cli/tests/fixtures/cataloger_malformed/` so the test does not read `specs/`.
- [X] T030 [US1] Confirm `SharedPilotOutput` lost one field per migrated reader and record the before and after counts in `M/slice.md` (SC-006).

**Checkpoint**: 15 readers on the trait; format goldens unchanged.

## Phase 4: User Story 2 - A new reader needs only itself and one registration (P1)

**Goal**: a cataloger with no pinned position works end to end through `read_all`, for all three carried kinds.
**Independent test**: a synthetic cataloger injected in a test reaches `read_all`'s result with no production edit.

- [X] T031 [US2] In `PDB/mod.rs`, make the cataloger list an argument of an inner function (`read_all_with(ctx, catalogers)`), with `read_all(ctx)` calling it with `BUILTIN_CATALOGERS`. Test-only callers pass a longer list. No behaviour change.
- [X] T032 [US2] In `read_all_with`, after the last pinned splice (haskell) and before the cross-reader passes: `for (id, output) in shared_pilot.catalog.drain_unpinned()` append its entries to `out`. Merge every cataloger's `PathClaims` into the non-OS `claimed` sets at the existing merge point, before `maven::finalize` and `go_binary::finalize`. Add `catalog_components: Vec<ResolvedComponent>` and `catalog_relationships: Vec<Relationship>` to `DbScanResult`, filled from every cataloger's output in dispatch order (research R5).
- [X] T033 [US2] In `waybill-cli/src/scan_fs/mod.rs` (`scan_path`), add `debug_assert!` that `catalog_components` and `catalog_relationships` are empty, with a comment naming the follow-up (#1483 slice 3 consumes them).
- [X] T034 [US2] Tests in `PDB/mod.rs` with a synthetic `waybill-fixture-cataloger` (matches a file `waybill-fixture.catalog` in a temp tree) passed to `read_all_with` after the built-ins: (a) its entries are in `entries`, after every built-in reader's, in the order returned (US2 scenario 1); (b) the resolved component and relationship it returns are on `catalog_components` / `catalog_relationships` unchanged (FR-008b); (c) the path it claims is in `claimed_paths` (FR-008b); (d) when it returns `Err`, none of (a)–(c) appear, the built-ins' entries equal a run without it, and `read_all_with` returns `Ok` (US2 scenario 2); (e) with the tree lacking its file, it contributes nothing and nothing fails.
- [X] T035 [US2] Confirm FR-015 and SC-005 in `M/slice.md`: list the production files T034's cataloger required editing (expected: none), and the edit a real new reader needs (its module, one line in `CAT/builtin.rs`).

**Checkpoint**: a new cataloger is one implementation and one line.

## Phase 5: User Story 3 - Every migrated reader is reachable only through the interface (P2)

**Goal**: no migrated reader can be called around the trait.
**Independent test**: the reachability test fails when a direct call is introduced.

- [X] T036 [US3] Create `waybill-cli/tests/cataloger_reachability.rs`: read the Rust sources under `waybill-cli/src`; for each reader named in a `MIGRATED` list in the test (kept equal to `BUILTIN_CATALOGERS` by T037), fail if any file outside that reader's own module contains `<reader>::finalize(`, `<reader>::registration(`, `<reader>::extract_paths(` or `<reader>::extract_marker(`; fail if `fn read_all(` has more than one parameter (SC-003); and fail if any file under `PDB/` other than `mod.rs` contains `CatalogError::new(` (FR-010c: no built-in cataloger returns an error in this feature).
- [X] T037 [US3] In the same test, parse `CAT/builtin.rs` for the catalogers listed and fail if the set differs from `MIGRATED` (so a reader added to the list is checked without a second edit being forgotten).
- [X] T038 [US3] Control for T036: introduce `erlang::finalize(` in `PDB/mod.rs` behind a temporary `pub(crate)`, confirm the test fails naming the file, revert with `cp`, confirm with `cmp`. Record in `M/mutations.md`.

**Checkpoint**: all three stories done.

## Phase 6: Verify and finish

- [X] T039 Mutations, each recorded in `M/mutations.md` with the test that failed, then reverted with `cp` and confirmed with `cmp`, and the binary rebuilt: (M1) swap two entries in `BUILTIN_CATALOGERS` → T027; (M2) make the dispatcher return on a cataloger `Err` → T006(b) and T034(d); (M3) keep a failed cataloger's output → T006(c); (M4) build the context with `include_dev` forced false → T029; (M5) skip `drain_unpinned` → T034(a); (M6) skip the claims merge → T034(c); (M7) return `Err(CatalogError::new(..))` from `ErlangCataloger::finalize` → T036.
- [X] T040 Format goldens: `./scripts/regen-goldens.sh`; `git status --short waybill-cli/tests/fixtures` empty (SC-001).
- [X] T041 Gate: `./scripts/gate.sh --expect '>>> all pre-PR checks passed\.' --expect '^ +Summary \[ *[0-9.]+s\] [1-9][0-9]* tests? run: [1-9][0-9]* passed( \([0-9]+ slow\))?(, [0-9]+ skipped)?$' prepr -- ./scripts/pre-pr.sh`, default features; read `GATE_RESULT` and the Summary line from the log.
- [X] T042 Bench: `cargo run -p xtask -- bench` at the branch head, same machine and session as T003; record medians and the ratio to baseline in `M/baseline.md`; each within the harness's noise budget (SC-008).
- [X] T043 Docs: a section in `docs/design-notes.md` (or the reader-registry quickstart it points to) on adding a cataloger, citing `contracts/cataloger.md`; update the `1689-cataloger-trait` line under "Recent Changes" in `CLAUDE.md` by hand from "planned" to what shipped, with the measured counts; CHANGELOG: one line under `[Unreleased]` in a `### Changed` section, saying this is internal and no document changes.
- [X] T044 Follow-ups (SC-010): post the spec's Follow-ups table on #1483 (slices 2 and 3 rows, plus "`scan_path` consumes `catalog_components`"), and the matching rows on #1833, #1834, #1484 and #1485, each ending with the attribution line. Record the comment URLs in `M/slice.md`.
- [X] T045 Privacy check on every added line and file (the standing pattern list, not written into any file); commit with the `Assisted-by:` trailer; push; open the PR ("Refs #1483, #1833, #1545"; not "Fixes").
- [X] T046 Corpus goldens: `gh workflow run public-corpus.yml -f branch=1689-cataloger-trait -f regen_goldens=true`; confirm `scanned commit:` equals the branch head and `test result: ok`; download the regenerated files and `cmp` all 87 against the committed ones; record `files 87, differing 0` in `M/baseline.md` (SC-002).

## Dependencies

- Phase 1 → Phase 2 → US1 → US2 → US3 → Phase 6.
- T001 gates the list in T012–T026.
- T004 → T005 → T006. T007 is independent of T004–T006 except for the `CatalogContext` type (T004).
- T009 → T010 → T011 → T012…T026 (sequential: all edit `PDB/mod.rs` and `CAT/builtin.rs`).
- US2 needs US1's dispatcher wiring (T010). US3 needs the visibility changes from T012–T026.
- T046 needs the pushed branch (T045).

## Parallel opportunities

Few, by design: every migration edits `PDB/mod.rs`. Parallel-safe pairs: T001 with T003; T002 with T003; T028 with T029 (different files) once T026 is done; T036 with T034.

## Implementation strategy

- **MVP**: Phases 1–3. The 15 readers are on the trait and documents are unchanged.
- **Then** US2 (the unpinned path and the carried kinds) and US3 (the guard).
- One gate, one PR. Stop and report if T001 removes more than 5 readers from the slice (spec A1), or if any golden changes at T008, T010 or after any migration.

## Counts

48 tasks: Phase 1: 3, Phase 2: 5, US1: 24, US2: 5, US3: 3, Phase 6: 8. (T047 and T048 were added by the analysis and sit in US1.)

## Implementation notes (2026-12-04)

- **T011–T026 were done in one pass, not one reader at a time.** All 15 were moved by one scripted edit, then verified together: format goldens regenerated with no diff, and the malformed-manifest baseline unchanged. The per-reader golden check the recipe asked for would have localised a difference; there was none to localise.
- **T004/T011: no `into_parts()`.** `read_all` takes pinned entries, claims and the remainder at three different places, through `CatalogOutputs::{take_entries, take_claims, finish}` (data-model.md).
- **T047 found a defect.** Its control (a second cataloger with a built-in's identifier must not build) failed: a pinned identifier was never registered twice, so the builder never saw the duplicate. `build_pilot_registry` now checks the list first (mutation M10).
- **T027/T029 use dart, not gem,** for the `include_dev` test: composer ignores the flag, and dart's `direct dev` lock entries show it directly. An output-order test (`pinned_readers_keep_their_output_order`) and mutation M8 were added for FR-013.
- **T043:** the reader documentation is `docs/architecture/scanning.md` (there is no `docs/design-notes.md`).
- **T042:** two bench rows were outside the budget in the single before/after pair and one moved as far the other way; three repeats show the samples are bimodal in both builds (`measurements/baseline.md`). SC-008 is reported as not decided by this harness for those rows, not as met.
- **T046:** the corpus run scanned `8fb3f41d`, the commit with every code change; the commit after it touches only `specs/`.
