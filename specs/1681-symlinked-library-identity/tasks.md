# Tasks: One component per shipped library file, and linkage that resolves to it

**Input**: `specs/1681-symlinked-library-identity/` (spec.md, plan.md, research.md, data-model.md, contracts/binary-identity.md, quickstart.md, measurements/)
**Tests**: the spec requests them (synthetic fixtures in three formats, `assert_parity`, mutation tests, SDK re-measurement, corpus predictions), so in each story the tests come before the code.

Standing rules for every task:
- Run the gate with `./scripts/gate.sh` and no `+toolchain`.
- Never pipe a check through `head`.
- Run Python as `python3 -I -B`.
- Revert a mutation with plain `cp` from a saved copy, then `touch`, then `cmp`, then rebuild. Never `git checkout`.
- Fixtures use synthetic `waybill-fixture-*` names and are built at test time.
- Never fetch or scan the SDK locally. It is measured only through the fixture repository's workflows.
- Grep every public artifact for private identifiers before pushing, and count the matches. Never write that pattern list into the repository.

**Scope note** (research R2, plan): soname resolution covers ELF `DT_NEEDED`, through the standard directories and `RUNPATH`/`RPATH` with `$ORIGIN`. Mach-O `@rpath`/`@loader_path` loads keep today's behaviour, including spec 1536's by-name internal links.

## Phase 1: Setup (predictions before code)

- [X] T001 Write `specs/1681-symlinked-library-identity/measurements/affected-tests.md`. For every existing test the survey found, read it and predict, before any code change, whether and how it changes. Then record the actual outcome under each prediction after T013 and T022.
  - **Tests that create symlinks:**
    - `tests/scan_binary.rs`. Its directory links at 295 and 390 are unchanged (#1056). For `python_collapse_catches_unversioned_symlink` at 722 (`usr/local/bin/python3 → python3.11`), predict whether the CPython collapse still fires, given that the link is now an alias.
    - `tests/installed_lib_us1.rs` (`.pc` links, not binaries).
    - `tests/installed_lib_targets.rs` (a directory link).
    - `tests/scan_determinism.rs` (link `w`).
    - `tests/closure_runtime_scope.rs` (links into store outputs; predict whether those targets are inside the scan root).
    - `tests/scan_walker_loops.rs`.
    - `tests/path_target_name.rs`, `tests/project_discovery_haskell.rs` and `tests/cmake_walker_depth_symlink_cycle.rs`.
  - **Tests that assert soname or linkage components:**
    - `tests/binary_kind_technique.rs` (k1 and k6);
    - `tests/binary_source_paths.rs`;
    - `tests/python_owned_binaries.rs` (control, and lines 522, 528 and 793);
    - `tests/scan_binary.rs` (`/bin/ls`, 967–992).

    For each, state whether any soname it asserts resolves in its fixture tree.
- [X] T002 [P] Re-derive `measurements/corpus-predict.md` at the branch base with `measurements/corpus_predict.py` (no golden change predicted, research R3). Commit it with T001, before any code change.

## Phase 2: Foundational (shared test helpers)

- [X] T003 Add an ELF builder to `waybill-cli/tests/common/installed_lib.rs`: `elf_shared_lib_with_dynamic(soname: Option<&str>, needed: &[&str], runpath: &[&str], rodata: &[u8]) -> Vec<u8>`.
  - It writes a minimal ELF64 little-endian `ET_DYN` with `.dynstr` and `.dynamic`, carrying `DT_SONAME`, one `DT_NEEDED` per name and one `DT_RUNPATH` (entries joined by `:`).
  - Prove that waybill reads it with a unit-style test in `tests/binary_symlink_identity.rs`: a scan of the builder's output yields a soname component for each needed name that resolves nowhere. This is the control that the builder produces what `BinaryScan.imports` and `runpath` read.
- [X] T004 Add a fixture builder in `waybill-cli/tests/binary_symlink_identity.rs` (new file, `#![cfg(unix)]`, `#![allow(clippy::unwrap_used)]`), following `quickstart.md`. Under a tempdir it plants:
  - `lib/libwaybill-fixture-x.so.1.2.3` (SONAME `libwaybill-fixture-x.so.1`), with the links `libwaybill-fixture-x.so.1 → libwaybill-fixture-x.so.1.2.3` and `libwaybill-fixture-x.so → libwaybill-fixture-x.so.1`;
  - `lib/out.so → <a file outside the root>`, `lib/gone.so → nowhere`, and `lib/loopa ⇄ lib/loopb`;
  - `opt/app/lib/libwaybill-fixture-y.so.2`;
  - `opt/app/bin/tool`, which needs `libwaybill-fixture-x.so.1`, `libwaybill-fixture-y.so.2` and `libc.so.6`, with RUNPATH `$ORIGIN/../lib`;
  - `opt/other/bin/tool2`, which needs `libwaybill-fixture-y.so.2` with no RUNPATH, so it resolves for `tool` but not for `tool2`.

  It also provides a `scan(root) -> Docs` that writes all three formats.

**Checkpoint**: the builders are proven to produce what waybill reads (T003's control).

## Phase 3: User Story 1, one component per shipped library file (Priority: P1) 🎯 MVP

**Goal**: a link to an in-root binary is an occurrence of the target's component, not a component of its own (FR-002 to FR-005).

**Independent Test**: scanning T004's tree gives exactly one component for `libwaybill-fixture-x.so.1.2.3`, with all three paths, identically in all three formats, over three scans.

### Tests for User Story 1 (write first; they must fail before T010)

- [X] T005 [P] [US1] In `tests/binary_symlink_identity.rs`, `us1_a_chain_is_one_component`:
  - exactly one component whose PURL starts with `pkg:generic/libwaybill-fixture-x.so.1.2.3?file-sha256=`, and none starting with `pkg:generic/libwaybill-fixture-x.so?` or `pkg:generic/libwaybill-fixture-x.so.1?`;
  - its CycloneDX `evidence.occurrences` are exactly `lib/libwaybill-fixture-x.so`, `lib/libwaybill-fixture-x.so.1`, `lib/libwaybill-fixture-x.so.1.2.3`, in that lexicographic order (spec 148 sorts them);
  - its `version` is empty: no filename version is used (FR-010);
  - C18 `waybill:source-files` lists the same set in all three formats;
  - `assert_parity` passes.
- [X] T006 [P] [US1] `us1_links_out_of_the_root_dangling_and_looping_are_as_today`:
  - `lib/out.so` is reported as today, a component named `out.so` if its outside target is a binary (make it one);
  - `gone.so`, `loopa` and `loopb` produce no component;
  - the scan finishes.
- [X] T007 [P] [US1] `us1_a_link_to_a_claimed_file_is_as_today`: with a package-db claim on the target (reuse the claimed-path setup from `tests/scan_binary.rs`, or a dpkg `status` plus `.list` fixture), the link's result equals main's (FR-008). Record main's result in the test's comment.
- [X] T008 [P] [US1] `us1_a_link_follows_its_target`:
  - **Skipped target:** a link outside a test-input directory points to a binary under `tests/` in a directory scan. Neither produces a component (the test-input skip, #1524).
  - **Collapsed target:** `usr/local/bin/python3 → python3.11` with a CPython install. The link's path is among the collapsed runtime component's paths, exactly as `scan_binary::python_collapse_catches_unversioned_symlink` expects today.
- [X] T009 [P] [US1] `us1_three_scans_and_reordered_entries_are_identical`. Scan T004's tree three times, and once more after creating the links in the reverse order. The documents are identical, masking only serial number and timestamp with the existing harness helpers.

### Implementation for User Story 1

- [X] T010 [US1] In `waybill-cli/src/scan_fs/binary/discover.rs`, change `discover_binaries` to return `Discovered { paths: Vec<PathBuf>, aliases: BTreeMap<PathBuf, BTreeSet<PathBuf>> }` (data-model.md).
  - **Classification:** in the `safe_walk` callback, for a path whose `symlink_metadata` is a symlink and which `is_file()`, canonicalize it.
    - **Regular file under the canonical root:** compute the target's reported path the way `ResolvedPaths::relative` reports a file (canonical parent joined with the target's own name, rebased onto `root`).
    - **Claimed target:** keep today's path (FR-008).
    - **Otherwise:** insert the link's reported path into `aliases[target]` and don't push it.
  - **After the walk:** drop alias entries whose target is not in `paths`.
  - **Not touched:** `walk::ResolvedPaths`.
  - **Callers:** update every caller of `discover_binaries`, and keep the single-file `root.is_file()` path returning no aliases. `binary/embedded.rs::embedded_contents` (the closure tier's binary-contents reader) gets `paths` plus every alias link, the same set as today, so closure documents cannot move (affected-tests.md).
- [X] T011 [US1] In `waybill-cli/src/scan_fs/binary/mod.rs::read`, take `Discovered`. A link's path goes wherever its target's goes (spec edge case, data-model.md):
  - **File-level entry:** where `make_file_level_component_hashed(&path, …)` builds one, set `extra_source_paths` to the aliases of `path`, as `String`s in the same absolute form as `source_path`, so #1060's normalisation applies.
  - **Collapsed target:** where the CPython or OpenJDK collapser takes `path`, hand it each alias too, through the same call it makes for `path`, so the runtime component's paths keep the link as today.
  - **Dropped target:** for a target dropped in `read` (size bounds, build intermediate, a parse failure, claimed by inode), the aliases produce nothing.
  - **Summary:** count `aliases_folded` for the tier's INFO summary (`TierTiming` or its sibling summary).
- [X] T012 [US1] Run `cargo nextest run -p waybill --test binary_symlink_identity` until T005–T009 pass. Run T003's control again.
- [X] T013 [US1] Mutations, each must fail at least one US1 test. Record them in `measurements/mutations.md`:
  - M1: no folding (push every link);
  - M2: fold without dropping aliases of an unreturned target;
  - M3: order aliases by walk order instead of sorting.

**Checkpoint**: US1 is complete. Record T001's US1 outcomes.

## Phase 4: User Story 2, a needed library resolves to the file in the tree (Priority: P2)

**Goal**: a `DT_NEEDED` soname that resolves in the tree, through the standard directories or `RUNPATH`/`RPATH` with `$ORIGIN`, becomes a runtime dependency edge to that file's component, and no soname component is emitted (FR-006 to FR-009).

**Independent Test**: in T004's tree:
- `tool` depends on the `x` and `y` components;
- `tool2` does not, and keeps a `pkg:generic/libwaybill-fixture-y.so.2` soname component that lists only `tool2`;
- `libc.so.6` stays a soname component;
- the library components' occurrences never include `tool`.

### Tests for User Story 2 (write first; they must fail before T018)

- [X] T014 [P] [US2] `us2_a_resolved_soname_is_an_edge_in_every_format`:
  - CycloneDX: `tool`'s `dependsOn` contains the `x` and `y` file components;
  - SPDX 2.3: `DEPENDS_ON`;
  - SPDX 3: a `dependsOn` relationship;
  - edges are compared across formats with `assert_parity`;
  - no `pkg:generic/libwaybill-fixture-x.so.1` component.
- [X] T015 [P] [US2] `us2_partial_resolution_keeps_the_soname_for_the_rest` (FR-007, US2 scenario 4): `pkg:generic/libwaybill-fixture-y.so.2` exists, with `tool2` its only occurrence, and `tool2` has no edge to the `y` file component. `tool`, for which it resolves, has the edge.
- [X] T016 [P] [US2] `us2_library_occurrences_are_only_its_own_paths`: the `x` component's occurrences and C18 entries are exactly its file and link paths.
- [X] T017 [P] [US2] `us2_unresolved_and_claimed_sonames_are_as_today`:
  - `libc.so.6` is one soname component listing `tool` and `tool2`;
  - a soname resolving to a claimed path produces no component, as today.
  - Also confirm `python_owned_binaries`' existing tests stay green, which are spec 1536's by-name internal links (FR-009).

### Implementation for User Story 2

- [X] T018 [US2] In `waybill-cli/src/scan_fs/binary/linkage.rs`, add `pub(super) fn resolve_in_tree(soname: &str, binary: &Path, runpath: &[String], root: &Path, index: &BTreeMap<PathBuf, PathBuf>) -> Option<PathBuf>`.
  - **Candidate order:**
    1. `<root>/<d>/<soname>` for each `STANDARD_LIBRARY_DIRS` entry, in order;
    2. each `runpath` entry with `$ORIGIN`/`${ORIGIN}` replaced by `binary`'s directory, kept only if absolute and under `root` after `normpath`.
  - **Result:** the first candidate present in `index` (keys are absolute reported paths of discovered binaries and aliases), returning its target.
  - **Unit tests:** order, `$ORIGIN`, a runpath outside the root, a missing candidate.
- [X] T019 [US2] In `waybill-cli/src/scan_fs/binary/mod.rs::read`:
  - **Before the per-file loop,** build `index` from `Discovered.paths` (each to itself) and `aliases` (each link to its target).
  - **In the import loop,** after `is_host_system_path` and the owned-internal check, and before `add_with_claim_check`: if `soname_resolves_to_claimed` would be true, do as today (FR-008). Otherwise, if `resolve_in_tree(soname, &path, &scan.runpath, rootfs, &index)` hits, record `(path, target, soname)`, count the route (`sonames_resolved_standard` / `sonames_resolved_runpath`), and skip the linkage observation.
  - **After the loop,** sort the pairs and map each target to its file-level component's PURL (from `out`, by `source_path`):
    - **Found:** push the PURL onto the needing binary's file-level `depends` once, and for an owned binary replace the soname in its `OwnedBinary.links`.
    - **Not found:** call `linkage_agg.add(soname, &path, …)` as today (FR-007 fallback).
  - **Summary:** count `sonames_unresolved` in the INFO summary.
- [X] T020 [US2] Run `cargo nextest run -p waybill --test binary_symlink_identity --test python_owned_binaries --test binary_kind_technique --test binary_source_paths --test scan_binary` until all pass. Any change to an existing assertion must match T001's prediction, or be recorded as unpredicted with its cause.
- [X] T021 [US2] Mutations, recorded in `measurements/mutations.md`. Each must fail at least one US2 test:
  - M4: no `RUNPATH` route;
  - M5: resolve but draw no edge;
  - M6: resolve for every needing binary once any resolves (breaks partial resolution);
  - M7: drop the not-found fallback.

**Checkpoint**: US1 and US2 both work. Record T001's US2 outcomes.

## Phase 5: User Story 3, nothing else moves (Priority: P3)

**Goal**: every change in the documents is one FR-001 predicted.

**Independent Test**: the regenerated corpus goldens match `corpus-predict.md` (no change), the in-repo goldens move only as T001 predicted, and the SDK re-measurement meets SC-001 to SC-003.

- [X] T022 [US3] Run the full gate:
  ```sh
  ./scripts/gate.sh --expect '>>> all pre-PR checks passed\.' --expect '^ +Summary \[ *[0-9.]+s\] [1-9][0-9]* tests? run: [1-9][0-9]* passed( \([0-9]+ slow\))?(, [0-9]+ skipped)?$' prepr -- ./scripts/pre-pr.sh
  ```
  - If an in-repo golden changed, regenerate it with `./scripts/regen-goldens.sh` only after explaining every change against T001.
- [ ] T023 [US3] Push the branch. Dispatch `measure-full` in `kusari-sandbox/waybill-fixture-therock-sdk` with `waybill_ref=1681-symlinked-library-identity` and `base_ref=main`. Download its artifact, then run:
  ```sh
  python3 -I -B measurements/analyze.py <census linkage.json> <branch.cdx.json>
  ```
  Write `measurements/after.md` with:
  - SC-001: 0 components exist only through links (was 265);
  - SC-002: the only shared-hash extras left are the 37 same-bytes copies;
  - SC-003: the soname components that fully resolve are gone (was 25), and partial ones list only unresolved binaries;
  - SC-006: the three runs are identical;
  - the scan-time ratio.
- [ ] T024 [US3] Dispatch the corpus with `gh workflow run public-corpus.yml -f branch=1681-symlinked-library-identity -f regen_goldens=false`, and check the log's `scanned commit:` against the branch head.
  - **Expected:** all targets pass with no golden change (research R3).
  - **If any golden drifts,** explain it against `corpus-predict.md` before regenerating with `-f regen_goldens=true`.

## Phase 6: Polish

- [X] T025 [P] Document links as occurrences and resolved needed libraries as edges in the binary-tier section of `docs/reference/` that describes linkage components (find it with `grep -rln 'linkage' docs/reference/`).
- [X] T026 [P] Add a CHANGELOG `[Unreleased]` entry under Fixed, with the SDK before/after numbers from `measurements/after.md`, and a CLAUDE.md Recent Changes line written by hand. Do not run the agent-context script; it truncates CLAUDE.md.
- [ ] T027 Close-out: verify each task's claim against the code and measurements, and mark tasks `[X]` only when done. Run the privacy grep over the diff as counts, then open the PR with "Refs #1805".

## Dependencies & Execution Order

- T001–T002 (predictions) → T003–T004 (helpers) → US1 (T005–T013) → US2 (T014–T021) → US3 (T022–T024) → Polish (T025–T027).
- **US2 depends on US1:** its index includes US1's aliases, so a soname reaching a link resolves to the target.
- **Within a story:** tests first, implementation next, then the mutations.

## Parallel Opportunities

- T002 runs alongside T001.
- T005–T009 are separate test functions in one new file; write them together, then run.
- T014–T017 likewise.
- T025 and T026 touch different files.

## Implementation Strategy

- **MVP:** US1 alone removes the 265 phantom components on the SDK, and could ship by itself.
- **US2** adds the edges.
- **US3** is the evidence that nothing else moved.
- One gate and one PR for the whole spec, as the spec asks.
