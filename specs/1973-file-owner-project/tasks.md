# Tasks: Which project a file belongs to (#2026, #2027, #2028 in part)

**Input**: [plan.md](plan.md), [spec.md](spec.md), [research.md](research.md), [data-model.md](data-model.md), [contracts/file-owners.md](contracts/file-owners.md)

**Tests**: requested (FR-010, the constitution's gate).
- **Iteration:** a build-time subset per step (`cargo nextest run -p waybill --lib --bins --test <suite>`).
- **Full run:** only the gate (`scripts/gate.sh … prepr -- ./scripts/pre-pr.sh`).

## Phase 1: Setup (before any source change)

- [X] T001 Write the suite `waybill-cli/tests/file_owners.rs`.
  - **Trees:** built in code with synthetic `waybill-fixture-*` names. Flake locks are written in the real `flake.lock` v7 shape (copy spec 1972's `subject_and_reach.rs::flake_node`/`flake_lock` helpers). Every scan is `--offline`.
    - `crate-flake`: a cargo virtual workspace (root `Cargo.toml` `[workspace]`, one root `Cargo.lock`) with members `tools/a` and `tools/b`, and `tools/a/flake.lock` (root inputs `nixpkgs`, `utils`; `utils` takes `nixpkgs` through `follows`);
    - `go-flake`: `svc/go.mod` and `svc/flake.lock`;
    - `haskell-flake`: a `.cabal` project beside its `flake.lock` (today's case, the control);
    - `two-projects-flake`: a crate and an npm package in one directory with a `flake.lock`;
    - `two-locks`: `a/flake.lock` and `b/flake.lock`, each with a node `utils` whose input `nixpkgs` is pinned to a different revision in each lock;
    - `one-lock-two-revisions`: one lock pinning two revisions of one repository under node names `nixpkgs` and `nixpkgs_2`, each taken by a different node (US2 scenario 2);
    - `one-lock-two-repos`: one lock pinning `flake-compat` from two owners under node names `flake-compat` and `flake-compat_2`, each taken by a different node (US2 scenario 4, slacklinker's shape);
    - `flake-in-submodule`: a git submodule (built with the git submodule suite's helper) whose directory holds a `flake.lock` and no main module;
    - `lone-flake`: `infra/flake.lock`, no project anywhere;
    - `flake-under-project`: a crate in `a/` with `a/nix/flake.lock`;
    - `flake-above-project`: a root `flake.lock` with one crate in `pkgs/a/`;
    - `virtual-ws-reqs`: the probe, a virtual workspace (`crate-a`, `crate-b`) with root `requirements.txt` and `dev-requirements.txt`;
    - `rooted-ws-reqs`: a workspace whose root is itself a package, with a root `requirements.txt`;
    - `py-dev-reqs`: a `pyproject.toml` project with `dev-requirements.txt`, `requirements-test.txt` and `.ci/requirements.txt`.
  - **Baselines:** each case's CycloneDX, SPDX 2.3 and SPDX 3 documents, saved at the base commit under `waybill-cli/tests/fixtures/file_owners/` (`WAYBILL_UPDATE_FILE_OWNERS=1`). Masked as spec 1972's suite masks.
- [X] T002 Write `specs/1973-file-owner-project/measurements/predict.py` and `check_diff.py`, run with `python3 -I -B`. Copy spec 1972's `check_diff.py` shape, with its fixed-point reachability.
  - **What `predict.py` names:** for each committed CycloneDX document with flake components that no project depends on today (research R5: six), the predicted change:
    - the root gains edges to flake components only;
    - every flake component except one labelled `unreferenced-lock-node` becomes reachable and loses its reason;
    - nothing else changes outside the masked recomputed fields (C104, C105, compositions; SPDX's matching fields).
  - **What `check_diff.py` checks:** a regenerated document against its base version, failing on any difference the prediction does not name.
  - **Controls:** a document known to change (`subject_and_reach/projects/none/o.cdx.json`), and two known not to (`nix_closure_cataloger/no-flags.cdx.json`, `golden/cyclonedx/cargo.cdx.json`). Plus an injected unpredicted edge, which must be reported.

## Phase 2: Foundational (blocks US1 and US4)

- [X] T003 `waybill-cli/src/scan_fs/declared_attach.rs`:
  - add `pub(crate) fn project_dir(c, scan_root, canonical_root, mode) -> Option<PathBuf>` (data-model): an archive member's rewritten path; else `root_selector::MANIFEST_DIR_KEY`; else `project_path`. The result goes through `derive_workspace_root`, `""` for the root;
  - `OwnerIndex::build` uses it;
  - unit tests: a crate whose source is a shared `Cargo.lock` and whose hint names `tools/a`; an Erlang project's hint above `src/`; an archive member ignoring the hint; spec 1642's directory preference kept.
- [X] T004 `waybill-cli/src/generate/root_selector.rs::own_directory` calls `project_dir` (trying both scan-root forms, as now) and returns its `/`-separated `String`.
  - Keep `a_projects_own_directory_is_derived_from_what_its_reader_recorded` passing.
  - Run `tests/root_when_reader_lost.rs` and `tests/post_move_reader_fixes.rs`: their baselines must not change (research R3).

## Phase 3: User Story 1, a flake belongs to the project beside it (P1)

**Goal**: FR-001, FR-002, FR-005, FR-008. **Independent test**: in `crate-flake` and `go-flake`, the project depends on its flake's root inputs, with build scope.

- [X] T005 [US1] `declared_attach.rs`:
  - the index's candidates hold `Purl` (parse a submodule's package URL once; skip an unparsable one with a DEBUG line); `owner_of` and `enclosing` keep returning `&str` through `as_str`;
  - add `OwnerIndex::flake_owners(&self, rel_file: &Path) -> FlakeOwners<'_>`, where `enum FlakeOwners<'a> { Projects(Vec<&'a Purl>), Subject }`.
  - It walks up from the file's directory to the root.
  - At the first directory with any candidate, it returns every candidate ranked below `RANK_SUBMODULE`, or the submodule if that is all there is.
  - Unit tests: two main modules in one directory both returned; a submodule-only directory; walking up past an empty directory; nothing up to the root gives `Subject`; a CMake project counts; `/r/foo` does not contain `/r/foobar`.
- [X] T006 [US1] `waybill-cli/src/scan_fs/package_db/nix/mod.rs`:
  - `attach_inputs_to_projects(components, relationships, scan_root, mode, submodule_dirs) -> Vec<Purl>`, returning the flake root anchors (sorted by `as_str`, de-duplicated). With no root input, it returns before building an `OwnerIndex`. For each root input (`ROOT_INPUT_KEY`), the owners come from `index.flake_owners(lock path)`: an edge from each owner except the input itself, else the input's `Purl` into the anchors;
  - remove `owners_of` and the source-type filter;
  - update the module tests (around `:700`–`:900`). The `rc` helper gains the main-module role. `a_project_above_the_flake_does_not_own_it` becomes `a_project_above_the_flake_owns_it_when_nothing_nearer_does`, and `with_no_project_beside_the_flake_only_an_unambiguous_nearest_one_owns_it` becomes "a project below does not own it; the subject does". The other tests keep their assertions.
- [X] T007 [US1] `waybill-cli/src/scan_fs/component_passes.rs`:
  - `ComponentPassState.flake_root_anchors: Vec<Purl>` and a `FlakeRootAnchors` resource;
  - `NIX_FLAKE_INPUTS` keeps its place, reads `Components, Relationships, SubmoduleDirs, Root, ScanMode`, builds an `OwnerIndex`, and writes `Relationships, FlakeRootAnchors`;
  - `root_anchors` reads `FlakeRootAnchors`, converts each with `as_str().to_string()`, and adds them to `anchors` and to `non_runtime_root_anchors`;
  - search `pass:cmake-search-pair` and `pass:cmake-mark-vendored` for any write to a main module or its source paths. Record the result in plan.md (US1). If either writes one, build the flake index in `pass:owner-edges` instead and move the flake attachment there;
  - update `tests/cataloger_reachability.rs` if it names the old call shape.
- [X] T008 [US1] In `file_owners.rs`, assert in all three formats, including build scope (FR-008) for both a project's edge and the subject's anchor: CycloneDX's non-runtime scope, SPDX 2.3 `BUILD_DEPENDENCY_OF`, SPDX 3's build-scoped relationship. Cover:
  - **scenarios 1–4:** `crate-flake` (only `tools/a`'s crate owns it), `go-flake`, `haskell-flake` (unchanged from its baseline), and `two-projects-flake` (both own it);
  - **the edge cases:** `lone-flake` (the subject depends on each root input; every flake component reachable), `flake-under-project` (`a/`'s crate owns it), `flake-above-project` (the subject owns it, not `pkgs/a`), `flake-in-submodule` (the submodule owns it).

## Phase 4: User Story 2, a flake's edges land on the revision its lock pins (P1)

**Goal**: FR-007. **Independent test**: `two-locks` and `one-lock-two-repos` have every node edge on its own lock's revision.

- [X] T009 [P] [US2] `nix/mod.rs::emit_for_lockfile`: `depends` holds `identify(target).purl.as_str()`. Unit test: a lock with two same-named repositories, where each referencing node's `depends` names its own package URL.
- [X] T010 [US2] In `file_owners.rs`, assert:
  - US2 scenarios 1–4 (`two-locks`, `one-lock-two-revisions`, the `follows` in `crate-flake`, `one-lock-two-repos`). Port `flake_edges.py`'s comparison to Rust: each lock's graph with `follows` resolved, against the document's `dependencies`;
  - right = all, wrong = 0, missing = 0.

## Phase 5: User Story 3, every requirements file the scan reads is connected (P2)

**Goal**: FR-006. **Independent test**: in `py-dev-reqs`, the project depends on each package of all three files.

- [X] T011 [P] [US3] `declared_attach.rs`:
  - remove `is_requirements_file`; `members_by_file` calls `crate::scan_fs::package_db::pip::requirements_txt::is_requirements_file(&rel, None)`;
  - unit tests: `dev-requirements.txt` and `.ci/requirements.txt` are members; `notes.txt` is not.
- [X] T012 [US3] In `file_owners.rs`, assert US3 scenarios 1–2 on `py-dev-reqs`: each package is a dependency of the project, scoped as its file is (spec 1615).

## Phase 6: User Story 4, a file at a virtual-workspace root (P2)

**Goal**: FR-003, FR-004. **Independent test**: in `virtual-ws-reqs`, no crate depends on the root requirements.

- [X] T013 [US4] In `file_owners.rs`, assert US4 scenarios 1–2:
  - `virtual-ws-reqs`: the subject depends on both packages, and neither crate does;
  - `rooted-ws-reqs`: the root crate owns its root `requirements.txt`.

  The implementation is T003.

## Phase 7: Polish & cross-cutting

- [X] T014 Update spec 1972's suite (`waybill-cli/tests/subject_and_reach.rs`) to research R6:
  - `us4_a_referenced_flake_input_is_reached_only_through_the_flake` becomes "a flake with no project is the subject's", asserting the inputs are reachable with no reason;
  - `us4_an_unreferenced_flake_node_keeps_its_label` stays;
  - regenerate its `flake-unreferenced` and `projects` baselines in T016.
- [X] T015 Write the docs:
  - `docs/ecosystems.md`: who owns a `flake.lock`, and exact flake edges;
  - `docs/reference/sbom-format-mapping.md`: amend C45's sentence that `reachable-only-through-unemitted-package` covers a flake input its lock references. After this spec, every flake's root inputs are reached, so the label applies only to a node referenced solely by unreachable nodes (research R6);
  - `CHANGELOG.md` `[Unreleased]`;
  - CLAUDE.md "Recent Changes".
- [X] T016 Regenerate every committed baseline. Run each suite's `WAYBILL_UPDATE_*`, listed by `git grep -h -o 'WAYBILL_UPDATE_[A-Z0-9_]*' waybill-cli/tests | sort -u`, with `${=ENVS}` in zsh. Exclude the frozen C249 baseline's variable.
  - Run `check_diff.py` over every changed document.
  - Gate: no unpredicted differences, and the controls fire.
  - Record the result in `measurements/goldens.md`.
- [X] T017 caliptra-sw: scan with no flag and with `--root-purl` at the branch, then check against the prediction. Record in `measurements/caliptra.md`. Expected:
  - `flake_edges.py` 17 of 17 right (locks from `measurements/fetch_locks.sh`);
  - all 12 flake components reachable;
  - root targets 79;
  - spec 1972's `check_caliptra.py` invariants (same reach and reasons for both scans, no unexplained component) still hold.
- [X] T018 The gate: `./scripts/gate.sh --expect '>>> all pre-PR checks passed\.' --expect '<nextest summary>' prepr -- ./scripts/pre-pr.sh`.
- [ ] T019 Open the PR ("Closes #2026, #2027", "Refs #2028") and dispatch `public-corpus.yml` with `regen_goldens`.
  - Check every corpus golden change against the prediction: only `haskell-security-advisories`' three flake inputs, now the subject's build dependencies.
  - Then commit the regenerated goldens.
- [ ] T020 Dispatch `census-1963` in the fixture repository and record the result in `measurements/census.md`. Predicted:
  - `/usr/lib`: the 15 `dev-requirements.txt` packages are dependencies of `urllib3`, and none are unexplained;
  - the Cellar: one unexplained component (junit, #2028's other half);
  - everything else the same as spec 1972's final run.
- [ ] T021 After the PR opens, run mutations on the decision points only (`measurements/mutations.py`, spec 1972's runner):
  - `flake_owners`: walking up; every main module vs the best; the submodule-only case; `Subject`;
  - `project_dir`: the hint; the archive case; the directory preference;
  - the requirements-file test;
  - the exact package URL;
  - flake anchors on the non-runtime list.
- [ ] T022 Final read-only corpus run on the PR head. Record it in the PR description (no commit after).

## Dependencies & Execution Order

- **T001–T002** run before any source change; they record the base.
- **T003–T004** block **US1** and **US4**. **US2** (T009–T010) and **US3** (T011–T012) depend only on Setup.
- **US1:** T005 before T006, and T006 before T007.
- **T014–T016** after all stories; **T017–T018** after T016; **T019–T022** after the gate.

## Parallel opportunities

- T009 (US2) and T011 (US3) alongside Phase 2: different functions, no shared state.
- T002 alongside T001 (different files).

## Implementation Strategy

- **MVP:** US2 alone fixes caliptra-sw's six wrong edges. It is the smallest change.
- **US1 with Phase 2:** the owner rule, the largest document change, verified against `predict.py`.
- **Last:** US3 and US4 are small and change no committed document.
