# Tasks: Go modules the reader loses (#2030, #2032, #2033, #2034)

**Input**: [plan.md](plan.md), [spec.md](spec.md), [research.md](research.md), [data-model.md](data-model.md), [contracts/go-modules.md](contracts/go-modules.md)

**Tests**: requested (FR-008, the constitution's gate).
- **Iteration:** a build-time subset per step (`cargo nextest run -p waybill --lib --bins --test <suite>`).
- **Full run:** only the gate (`scripts/gate.sh … prepr -- ./scripts/pre-pr.sh`).

## Phase 1: Setup (before any source change)

- [X] T001 Write the suite `waybill-cli/tests/go_module_losses.rs`, modelled on `tests/file_owners.rs` (offline scans, three formats, masks, `#![cfg(unix)]`).
  - **Environment:** scans run with `PATH` holding no `go` binary, and with `GOMODCACHE` pointing at an empty directory.
  - **Trees:** built in code with synthetic `example.com/waybill-fixture-*` modules and hand-written `go.sum` lines (fake `h1:` hashes, as `subject_and_reach.rs::go_module` does).
    - `hidden-dirs`: `app/` (requiring `example.com/waybill-fixture-shared v1.0.0`);
      - `.citools/lint/` (requiring `-lint-dep v1.0.0` and the shared module);
      - `_tools/gen/` (requiring `-gen-dep v1.0.0`);
      - `.github/tool/` (requiring `-ci-dep v1.0.0`);
      - `testdata/fixture/`, `.cache/mod/` and `cache/example.com/waybill-fixture-cached@v1.0.0/` (each requiring `-never v1.0.0`), plus a control `stores/pkg@1.0.0/` (no `v`: read, since it is not a module-cache shape);
      - every module has a `go.sum`;
    - `no-gosum`: `m/go.mod` requiring `-direct v1.2.0` and `-indirect v0.3.0 // indirect`, no `go.sum`;
    - `with-gosum`: the same module with a `go.sum` (the control);
    - `workspace-no-gosum`: a `go.work` using `a/` and `shared/`, where `a/go.mod` requires the member `example.com/waybill-fixture-shared v1.0.0` and `-ext v1.0.0`, with no `go.sum`;
    - `replace-local`: a module with no `go.sum` requiring `-dep v1.0.0`, `replace`d by `../dep`;
    - `incompatible`: requiring `example.com/waybill-fixture-jwt v3.2.2+incompatible` and `.../jwt/v5 v5.4.0`, with a `go.sum` listing both;
    - `residue`: requiring only `.../jwt/v5 v5.4.0`, with a `go.sum` that also lists `jwt v3.2.2+incompatible` (#256's case);
    - `symlinked-hidden`: a module at `tools/lint/` and a symlink `.tools` pointing at `tools` (read once).
  - **Baselines:** every case's CycloneDX, SPDX 2.3 and SPDX 3 documents, saved at the base commit under `waybill-cli/tests/fixtures/go_module_losses/` (`WAYBILL_UPDATE_GO_MODULE_LOSSES=1`).
  - **Before changing code:** run the story tests and confirm each fails for its predicted reason; the controls (`with-gosum`, `residue`, the never-read trees) pass.
- [X] T002 Committed documents and suites.
  - List every committed document built from a tree with a `go.mod` and no `go.sum` that has requirements (research R4: `golang/mod_why_scaling`), or with a hidden module or an `+incompatible` pair (R5, R6: none).
  - For each, predict the change per component before regenerating, in `specs/1974-go-module-losses/measurements/predictions.json`.
  - Copy spec 1973's `measurements/check.py` into this spec's `measurements/`, with its controls.
  - Read `tests/mod_why_scaling.rs`, `go_per_mainmod_scope.rs`, `split_modes.rs`, `warm_go_cache.rs` and `golang_workspace_mode_preflight.rs`, and list each assertion that counts Go components or edges from the affected fixtures, with its predicted new value.
  - **FR-003a:** read the completeness rules (`generate/cyclonedx/compositions.rs::coverage`, `scan_fs::inventory_evidence`, the Go reason codes) and predict what C104 and the Go composition say for `no-gosum` once its requirements are `design` components. If the prediction is `complete`, add the change to T008.
- [X] T003 The four public repositories, before (`specs/1974-go-module-losses/measurements/public_repos.md`):
  - fetch the manifests at the pins (grafana `e555f0b2`: every `go.mod`/`go.sum` under `.citools/`; newrelic/go-agent `ca833510`: its 63 `go.mod` files; argo-cd `d8e3800c`: root `go.mod`/`go.sum`; kubernetes `0a80eebe`: `_mock`'s `go.mod`, `go.sum`, `go.work`);
  - scan each laid out as in the repository, with main's binary (no `go` on `PATH`);
  - predict per module what each fix adds;
  - for grafana, count the module versions the `.citools` modules add that its root `go.sum` does not list, to verify or correct #2030's 247.

## Phase 2: Foundational (blocks US1)

- [X] T004 `waybill-cli/src/scan_fs/walk_registry/{mod,walker}.rs`:
  - `pub struct DescendRule { include: GlobSet, exclude: Option<GlobSet> }`, with `impl From<GlobSet>`;
  - `ReaderRegistration.descend_into: Option<DescendRule>`;
  - `compute_descend_into_scope` matches `include` and not `exclude`;
  - every registration that sets one wraps it with `.into()` (`git grep -n 'descend_into: Some'` and the `descend_into)` shorthand sites in `go_binary`, `cocoapods`, `composer`, `maven`);
  - a walker unit test: a name the include matches and the exclude matches is not descended into;
  - every existing `descend_into` becomes a rule with no exclusion, so no registration's behaviour changes; T013's regeneration confirms that no committed baseline moves for it.

## Phase 3: User Story 1, a Go module the repository builds is in its document (P1)

**Goal**: FR-001, FR-002. **Independent test**: `hidden-dirs`: the `.citools`, `_tools` and `.github` modules are read; the `testdata`, `.cache` and `@v1.0.0` ones are not.

- [X] T005 [US1] `waybill-cli/src/scan_fs/package_db/golang/legacy.rs`:
  - `registration()`: `descend_into = Some(DescendRule { include: ".*", exclude: <research R2's names> })`, case-insensitive (a `const` list beside the function, with its reason);
  - `go_mod_ancestor_filter`: keep `testdata` and the `go/pkg/mod` window; add a segment shaped `<name>@v<semver>` (a module cache) and R2's excluded names; drop the `_` rule;
  - `should_skip_descent` (the fallback walk): `.` and `_` no longer skip, except R2's names; `testdata`, `vendor` and the rest stay;
  - update `walker_skips_underscore_prefixed_subtree` to the new rule;
  - unit tests for an excluded name, a cache segment, and `testdata`.
- [X] T006 [US1] `waybill-cli/src/scan_fs/ci_scope.rs`:
  - a `pkg:golang` component that is runtime and whose every source file lies under a `.`- or `_`-prefixed directory below the scan root (and under no listed CI or docs directory, whose class wins) becomes `Development`, with C62 `hidden-directory` (`DERIVATION_HIDDEN_DIRECTORY`);
  - `CiScopeSummary.hidden_go`, in the pass's INFO line (`cli/command_passes.rs` ~779);
  - unit tests: hidden only → `Development`; hidden and outside (merged source files) → unchanged; under `.github` → `ci-directory`; a non-Go component under `.citools` (none is read today) → unchanged.
- [X] T007 [US1] In `go_module_losses.rs`, assert on `hidden-dirs`, in all three formats:
  - the `.citools`, `_tools` and `.github` modules' main modules and their only-there dependencies are `Development`, with C62 `hidden-directory` (`ci-directory` under `.github`);
  - the shared module required by `app/` too stays runtime;
  - `-never` is absent;
  - every component the hidden modules add is reachable;
  - `symlinked-hidden`: the module is one main module and its dependencies appear once.

## Phase 4: User Story 2, a module with no `go.sum` still lists what it requires (P1)

**Goal**: FR-003. **Independent test**: `no-gosum` lists both requirements at tier `design`.

- [X] T008 [P] [US2] `golang/legacy.rs`:
  - where a project's `go.sum` is read, when `<dir>/go.sum` does not exist (absent, not empty), build entries with new `build_entries_from_requires(doc, go_mod_path, lookup, members)`;
  - **what each entry is:** each `doc.requires` after `apply_replace_and_exclude`, tier `Design`, no hashes, `source_path` = the `go.mod`, `depends` from the lookup;
  - **skipped:** a requirement whose path an enclosing `go.work` `use`s, or whose replacement is a local path;
  - unit tests: two requirements (one `// indirect`); a workspace member; a local-path `replace`; a non-local `replace`.
- [X] T009 [US2] In `go_module_losses.rs`, assert:
  - `no-gosum`: `-direct@v1.2.0` and `-indirect@v0.3.0` are components, tier `design`, no hashes; the main module depends on the direct one, and the `// indirect` one carries `unresolved-indirect-require`, as in `with-gosum` (FR-003 as amended); `waybill:unresolved-declared-dep` is gone;
  - `with-gosum` is unchanged from its baseline;
  - `no-gosum`'s C104 and Go composition are not `complete` (FR-003a), with the value T002 predicted;
  - `workspace-no-gosum`: the member is one component (its main module), not also `pkg:golang/example.com/waybill-fixture-shared@v1.0.0`, and `-ext` is `design`;
  - `replace-local`: no `-dep@v1.0.0` component.

## Phase 5: User Story 3, a required `+incompatible` version is kept (P2)

**Goal**: FR-004, FR-005. **Independent test**: `incompatible` lists both versions; `residue` drops the unrequired one.

- [X] T010 [P] [US3] `golang/legacy.rs` (~2074–2146):
  - the residue filter keeps an entry whose path and version (after `replace`) `doc.requires` names;
  - comments: "Issue #255" → "Issue #256";
  - unit tests: required `+incompatible` beside `/vN` kept; unrequired one dropped.
- [X] T011 [US3] In `go_module_losses.rs`, assert:
  - `incompatible` has `jwt@v3.2.2+incompatible` and `jwt/v5@v5.4.0`, and the main module depends on both;
  - `residue` has only `/v5`.

## Phase 6: Polish & cross-cutting

- [X] T012 Write the docs:
  - `docs/reference/sbom-format-mapping.md`: C62's `hidden-directory`;
  - `docs/ecosystems.md`, Go section: hidden module directories, `go.mod` with no `go.sum`, `+incompatible`;
  - `CHANGELOG.md` `[Unreleased]`;
  - CLAUDE.md "Recent Changes".
- [X] T013 Regenerate every committed baseline (each suite's `WAYBILL_UPDATE_*`, with `${=ENVS}`, excluding `WAYBILL_UPDATE_C249_BASELINE`).
  - Run `check.py` over every changed document; update the assertions T002 listed to their predicted values.
  - Gate: no unpredicted difference, and the controls fire.
  - Record in `measurements/goldens.md`, including any miss.
- [X] T014 The four public repositories, after: rescan as in T003 with the branch and compare with the predictions. Then:
  - scan kubernetes' `_mock` layout (it has its own `go.work`, which the reader's workspace paths, milestones 161 and 231, can act on when `go` is present) with and without `go` on `PATH`, and compare (FR-007);
  - time a scan of a tree holding `.venv/` and `.git/` before and after (the plan's performance goal).

  Record in `measurements/public_repos.md` and `measurements/walk_cost.md`.
- [X] T015 The gate: `./scripts/gate.sh --expect '>>> all pre-PR checks passed\.' --expect '<nextest summary>' prepr -- ./scripts/pre-pr.sh`.
- [X] T016 Open the PR ("Closes #2030, #2032, #2033, #2034") and dispatch `public-corpus.yml` with `regen_goldens`.
  - Check every corpus golden change against the prediction, including `compositions` and the graph-completeness reason, which the goldens' filter keeps.
  - Scan a target's tree at its pin for any change not predicted.
  - Then commit the regenerated goldens.
- [X] T017 After the PR opens, run mutations on the decision points only (`measurements/mutations.py`, spec 1973's runner):
  - the descend rule's exclusion;
  - Go's dot-directory include;
  - the `_` filter;
  - the `@v` cache segment;
  - `testdata`;
  - the hidden-directory scope;
  - the no-`go.sum` path;
  - the workspace-member skip;
  - the residue filter's requirement check.
- [X] T018 Final read-only corpus run on the PR head. Record it in the PR description (no commit after). Its result is in PR #2042's description, not here.

## Dependencies & Execution Order

- **T001–T003** run before any source change; they record the base.
- **T004** blocks **US1**. **US2** (T008–T009) and **US3** (T010–T011) depend only on Setup.
- **US1:** T005 before T006, and T006 before T007.
- **T012–T014** after all stories; **T015** after T013; **T016–T018** after the gate.

## Parallel opportunities

- T008 (US2) and T010 (US3) alongside Phase 2: different functions in one file, so run them in sequence if editing together.
- T002 and T003 (different measurements).

## Implementation Strategy

- **MVP:** US3 is the smallest change, and US2 the one with the largest public measurement (newrelic's 92 requirements).
- **US1:** the walker change (T004) and the scope (T006), verified on `hidden-dirs` and the public repositories.
