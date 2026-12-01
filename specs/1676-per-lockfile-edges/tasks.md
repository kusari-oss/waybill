# Tasks: Dependency edges resolve within the declaring lockfile

**Input**: `specs/1676-per-lockfile-edges/` (plan.md, spec.md, research.md R1–R5, data-model.md, contracts/wire.md, quickstart.md)

**Tests**: requested by the spec:
- #1761's two shapes;
- the fallback;
- byte-identical controls;
- `assert_parity`;
- mutations (FR-009).

Any test with a `waybill-fixture-*` name is synthetic. No fixture, record or golden carries anything from outside the public corpus.

## Phase 1: Setup

- [X] T001 Record in `specs/1676-per-lockfile-edges/measurements/inputs.md` every public corpus target in `waybill-cli/tests/corpus_harness_195/manifest.rs` with its clone URL and pin. For each one with no clone under `~/.cache/waybill/corpus/`, fetch it into a fresh scratchpad directory with `git init`, `git fetch --depth 1 <url> <pin>` and `git checkout FETCH_HEAD`. Record which source was used.

## Phase 2: Foundational

- [X] T002 Write the reader survey (research R5) in `specs/1676-per-lockfile-edges/measurements/survey.md`. It covers every `PackageDbEntry` construction under `waybill-cli/src/scan_fs/package_db/` that fills `depends` with names. Find them by grepping for `depends:` and reading each site, not from a list, and do not pipe the grep through `head`. For each, record:
  - ecosystem;
  - `source_path` form for lock entries and for main modules (file, directory, `path+file://` URI);
  - whether its `depends` names already carry a version (m087 cargo `"name version"`, #262 npm, m233 go);
  - the file and line.
- [X] T003 Write `specs/1676-per-lockfile-edges/measurements/lock_scope.py` (research R5), Python 3 stdlib only, run as `python3 -I -B`, with paths taken as arguments and no network.
  - **Parse** the lockfiles of each target, by name: `Cargo.lock`, `package-lock.json`, `yarn.lock` (v1 and Berry), `pnpm-lock.yaml`, and any further format T002 shows occurs in the corpus. Parse each into entries `(name, version, dependency names → version as this lockfile resolves them)`.
  - **Find conflicts:** names that two or more lockfiles of one ecosystem pin at different versions.
  - **Find wrong edges:** for each dependent on such a name, compare the version its own lockfile resolves with the edge target in the committed golden. Walk components recursively, and label this column `waybill-output`.
  - **Find orphan changes:** components labelled `dead-lockfile-entry`, or attached to the root, that would gain an incoming edge.
  - **Print** JSON with the run date and every input's sha256.
- [X] T004 Positive control for the probe: build #1761's two shapes as synthetic trees (T008's and T015's fixtures), run the probe on them, and confirm it reports exactly the conflicts and wrong edges #1761 states. If it doesn't, fix the probe before going further.

## Phase 3: User Story 1 — the extent is measured (P1)

**Independent test**: re-running quickstart.md's probe command over the recorded inputs reproduces `measurements/lock-scope.json` apart from the run date.

- [X] T005 [US1] Run the probe over every corpus target from T001, and save `specs/1676-per-lockfile-edges/measurements/lock-scope.json`.
- [X] T006 [US1] Write `specs/1676-per-lockfile-edges/measurements/lock-scope.md`. It contains:
  - the survey summary;
  - the per-target table (ecosystem, lockfiles, conflicting names, wrong edges, orphan changes);
  - the predicted golden churn: the target list, and per target the edges and orphan reasons expected to change.

  Label every waybill-derived column as read from goldens.
- [X] T007 [US1] From T002, list any reader whose lock entries' `source_path` is not a lockfile path, and any main-module form that R3's mapping cannot read. Record the reader-side change each one needs, or that it is out of scope, in `measurements/lock-scope.md`.

## Phase 4: User Story 2 — an edge goes to the version its own lockfile pins (P1)

**Goal**: lock-scoped resolution between #910's resolve scope and the flat index.

**Independent test**: `cargo nextest run -p waybill --color never -E 'test(s1676)'`. The cargo fixture's edge points at its own lockfile's version, and `assert_parity` passes.

### Tests for User Story 2 (write first; they must fail on main)

- [X] T008 [P] [US2] Create `waybill-cli/tests/lock_scoped_edges.rs`. Generate the fixtures in-test as temp trees and scan with `--offline --no-deep-hash --root-name waybill-fixture-root` in three formats. Assert parity on every scan with `common::parity::assert_parity`. Tests:
  - `s1676_cargo_dependent_resolves_in_its_own_lockfile` (#1761 shape 1). The root `Cargo.toml` and `Cargo.lock` give `waybill-fixture-app → waybill-fixture-shared 1.0.0`; `tools/helper/` has its own `[workspace]` and `Cargo.lock` with `waybill-fixture-helper → waybill-fixture-shared 2.0.0`. Assert:
    - app → shared@1.0.0, and helper → shared@2.0.0;
    - neither version carries `dead-lockfile-entry`;
    - CONTROL: both versions are components.
  - `s1676_a_name_the_lockfile_lacks_falls_back` (FR-003). A dependent whose lockfile does not hold the dependency still resolves it scan-wide, exactly as on main.

  Run the file and confirm both resolution tests fail on main; the fallback test must pass on main.
- [X] T009 [P] [US2] Add the controls to `waybill-cli/tests/lock_scoped_edges.rs`:
  - `s1676_a_single_lockfile_is_unchanged` and `s1676_lockfiles_that_agree_are_unchanged`. Assert the exact edge set (SC-003); whole-document identity is checked by T020. In the agreeing case, a component present in both lockfiles has exactly one edge to the agreed version (FR-004, "no duplicates").
  - `s1676_a_main_module_with_two_lockfiles_resolves_as_today`. One directory holds `package.json`, `yarn.lock` and `package-lock.json`, which pin `waybill-fixture-shared` at 1.0.1 and 1.0.2. The main module has no lock scope (R3), so its edge equals the flat index's choice, asserted as main's edge set. Mutation M3 must fail it.
  - `s1676_the_scope_is_per_ecosystem`. One directory holds `Cargo.lock` and `package-lock.json`, each pinning a dependency named `waybill-fixture-shared` at different versions. Each ecosystem's dependents resolve within their own lockfile, and no edge crosses ecosystems. Mutation M6 must fail it.
  - `s1676_cargo_name_version_form_is_unchanged`. A `Cargo.lock` that pins two versions of one name writes `"name version"`; its edges are unchanged (m087).

### Implementation for User Story 2

- [X] T010 [US2] In `waybill-cli/src/scan_fs/mod.rs`, build `lock_scoped_name_to_purl` and `folded_lock_scoped_name_to_purl`, keyed `(ecosystem, lockfile, name)` (data-model.md). Build them from `db_entries`, before dedup, in the loop that builds `name_to_purl`, with the same `normalize_dep_name`/`folded_dep_name` rules and the maven `groupId:artifactId` extra key. An entry with no lock scope (data-model.md) is not inserted.
- [X] T011 [US2] In the same file, compute each entry's lock scope:
  - **Lock entry:** its `source_path`, when T002 shows that is a lockfile path.
  - **Main module** whose `source_path` is a project directory: the single lockfile of its `dep_lookup_ecosystem` whose entries' `source_path` is in that directory, or none (R3). Precompute a `(ecosystem, directory) → lockfiles` map once.
- [X] T012 [US2] In the edge-emission loop, add lookup step 3, lock-scoped exact then folded, after the #910 `scoped_hit` and before `flat_hit`. Keep `scoped_hit` first (FR-006).
- [X] T013 [US2] Make T008 pass. Then run the precedence and case suites unchanged: `cargo nextest run -p waybill --color never -E 'binary(pants_resolve_scoped_edges) | binary(pants_resolve_anchoring_m868) | binary(pants_resolve_membership) | binary(pants_resolve_ownership) | binary(case_sensitive_edges)'`.
- [X] T014 (replaced: no fixture can give one entry both scopes, see Close-out notes) [US2] Add `s1676_resolve_scope_outranks_lock_scope` to `waybill-cli/tests/lock_scoped_edges.rs`: a Pants resolve-scoped entry whose lockfile also pins the name. The resolve scope's target wins (FR-006).

## Phase 5: User Story 3 — a component two lockfiles share keeps both lockfiles' edges (P2)

**Goal**: #1761 shape 2. One component, both lockfiles' edges, both lockfiles in `waybill:source-files`.

**Independent test**: the npm fixture's `waybill-fixture-mid@1.0.0` has edges to `waybill-fixture-shared@1.0.1` and `@1.0.2`, lists `web/yarn.lock` and `docs/package-lock.json`, and neither shared version hangs off the root.

- [X] T015 [P] [US3] Add `s1676_npm_shared_component_keeps_both_lockfiles` to `waybill-cli/tests/lock_scoped_edges.rs` (#1761 shape 2): `web/package.json` + `web/yarn.lock` (v1) and `docs/package.json` + `docs/package-lock.json` (v3), as in #1761. Assert:
  - one `waybill-fixture-mid@1.0.0`;
  - edges to shared@1.0.1 and @1.0.2;
  - both lockfiles in `waybill:source-files`;
  - root edges unchanged, with no shared version attached to the root;
  - `assert_parity`.

  Confirm it fails on main.
- [X] T016 [US3] Reproduce R4's source-file cause on T015's fixture. Use the debug log and the pre-dedup entries, not inference: find whether `web/yarn.lock`'s entry carries a non-file `source_path`, or whether the m148 union does not run for this merge. Record the finding in `research.md` (R4, "Found at implementation"), and fix it at the cause in the reader or dedup site it names.
- [X] T017 [US3] Make T015 pass, and re-run T008/T009.

## Phase 6: Polish and cross-cutting concerns

- [X] T018 Mutations (FR-009). Apply each with copyfile and restore it with copyfile plus utime, never `git checkout`. Record each failing test in Close-out notes.
  - M0: lock-scoped lookup removed (fails T008 and T015).
  - M1: lock scope taken from the directory, not the lockfile.
  - M2: lock-scoped consulted before the resolve scope (fails T014).
  - M3: the main-module mapping accepts several lockfiles by picking the first.
  - M4: T016's fix reverted (fails T015).
  - M5: skip edge emission for an entry whose PURL an earlier entry already emitted. This drops the merged component's second lockfile's edges (FR-009, second clause), and must fail T015's edge assertion.
  - M6: the lock-scope key drops the ecosystem (fails `s1676_the_scope_is_per_ecosystem`).
  - M7: drop the folded lock-scoped lookup. If no test fails, record why in Close-out notes (spec 1669 twin; G2).

  Also record in Close-out notes that `--exclude-path` is untested here, because excluded lockfiles produce no entries (G3).
- [X] T019 Run the gate: `./scripts/gate.sh --expect '>>> all pre-PR checks passed\.' --expect '^ +Summary \[ *[0-9.]+s\] [1-9][0-9]* tests? run: [1-9][0-9]* passed( \([0-9]+ slow\))?(, [0-9]+ skipped)?$' prepr -- ./scripts/pre-pr.sh`, with no `+toolchain`. Quote the `Summary` line and the doctest lines.
- [X] T020 Commit and push. Dispatch `gh workflow run public-corpus.yml --ref 1676-per-lockfile-edges -f branch=1676-per-lockfile-edges -f regen_goldens=true`. Download the artifact into a fresh scratchpad directory, and confirm its file set equals the committed one. Then compare every differing file with T006's prediction:
  - components, edges and document properties are diffed semantically, normalized and sorted;
  - every changed line must be explained by the record;
  - a target that changed but was not predicted is a finding: stop and record it.
- [X] T021 Install the regenerated goldens, and re-run the gate (T019).
- [X] T022 Add the 1676 line at the top of Recent Changes in `CLAUDE.md`, by hand. Tick each task only after verifying its claim, and add a "Close-out notes" section here.
- [X] T023 Before every commit, push and PR, grep the full diff (including new files) and the PR body for any identifier outside the public corpus and `waybill-fixture-*` names. Commit with the `Assisted-by: Claude:claude-opus-5-5` trailer only, and open one PR with "Refs #1761".

## Dependencies

- T001 → T002, T003 → T004 → T005 → T006 → T007.
- T008, T009 and T015 (tests) can be written any time after T004 shares their fixture shapes.
- T010 → T011 → T012 → T013 → T014.
- T016 depends on T015. T017 depends on T012 and T016.
- T018 runs after T017, T019 after T018, then T020 → T021 → T022 → T023.

## Parallel opportunities

- T002 ∥ T003 (survey and probe are different files).
- T008 ∥ T009 ∥ T015 (test cases in one file but independent; write them together).

## Implementation strategy

1. US1 first. The record predicts every golden change, and it is how T020 is judged.
2. US2, the core lookup, which fixes shape 1 and most of shape 2's edges.
3. US3, the source-file half of shape 2, fixed at the cause found.
4. Polish: mutations, gate, corpus, one PR.

## Close-out notes

- **US1:** only hpack-ogmios shows #1761 in the public corpus (30 names, 95 edges). Its golden filters to Hackage, so the evidence is the fixtures plus the T020 reproduction.
- **Probe corrections, made before the recorded run:**
  - within-lockfile multi-version names are not #1761 conflicts;
  - an ecosystem a golden filters out is `not-in-document`.
- **Survey correction:** its first pass missed main modules that bind `source_path` locally (cargo's included).
- **T016, the cause:** readers deduplicated lock entries by PURL across lockfiles, dropping a second lockfile's entry whole.
  - Found first in npm, then cargo; enumerated across readers.
  - Fixed in npm, cargo, composer, dart, cocoapods, elixir and gem via `lock_scope::first_in_lockfile`.
  - Erlang and golang are left as they are, with reasons (survey).
- **Gate regression, fixed:** composer's `installed.json` orphan check reads a set of lockfile-pinned PURLs fed from the same variable. A composite key there marked installed packages as orphans (`composer_tier_fallbacks::lockfile_orphan_drift_detection`). Callers now keep the bare PURL variable.
- **Main-module mapping:** cargo and npm lockfiles list the root package, so the lock entry already gives the right edge. The mapping matters for yarn, which has no root entry, and for flask's `uv.lock` (T020).
  - `s1676_a_yarn_main_module_resolves_in_its_lockfile` documents the yarn case, but its fixture's scan-wide fallback happens to agree. `s1676_the_scope_is_per_ecosystem` is the test that fails without the mapping (M8, M6).
- **T014:** no reader gives one entry both a Pants resolve and a lockfile scope (Pants lockfiles are not lock-reader names), so resolve precedence holds by construction. M2 survives for that reason.
- **Mutations:**
  - Caught: M0, M1, M3a, M3b, M4, M4b, M5, M6, M8.
  - Survived: M2 (above); M4c (recording the bare PURL in a reader's `seen` set only avoids a pre-merge duplicate the scan-level dedup absorbs); M7 (no fixture has a case-mismatched name inside one lockfile).
- **Untested:** `--exclude-path`. Excluded lockfiles produce no entries.
- **Out of scope, observed:** npm packages nested at several versions within one lockfile can still resolve to the wrong nested version. That is a within-lockfile resolution question, not #1761.
