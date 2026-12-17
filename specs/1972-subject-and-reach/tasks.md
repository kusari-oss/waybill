# Tasks: The subject of a document and what it reaches (#2022, #1980, #2014)

**Input**: [plan.md](plan.md), [spec.md](spec.md), [research.md](research.md), [data-model.md](data-model.md), [contracts/](contracts/)

**Tests**: requested (FR-012, the constitution's gate). Iteration: a build-time subset per step (`cargo nextest run -p waybill --lib --bins --test <suite>`); the gate (`scripts/gate.sh … prepr -- ./scripts/pre-pr.sh`) is the only full run.

## Phase 1: Setup (before any source change)

- [ ] T001 Write the suite `waybill-cli/tests/subject_and_reach.rs`. Build its trees in code with synthetic `waybill-fixture-*` names, reusing existing helpers: JARs as built by the Maven tests, an image archive as built by the image tests (find both by search in `waybill-cli/tests/common/`). Save every case's three documents at the base commit under `waybill-cli/tests/fixtures/subject_and_reach/<case>/` (`WAYBILL_UPDATE_SUBJECT_AND_REACH`). Cases:
  - `cellar`: `appA/lib/waybill-fixture-cli-1.0.jar` (`Main-Class`), `appB/lib/waybill-fixture-tool-2.0.jar` (fat);
  - `root-target`: only `target/waybill-fixture-app-1.0.0.jar`;
  - `target-name`: a directory `waybill-fixture-tool` with `lib/waybill-fixture-tool-1.0.jar`, and a second JAR whose artifactId also matches;
  - `nested-target`: `sub/target/waybill-fixture-sub-1.0.jar`;
  - `image-one-jar` and `image-two-jars`: an image archive holding one executable JAR, then two matching JARs;
  - `projects`: a cargo crate with one dependency, a Go module, and a `flake.lock` beside neither; no flag, `--root-name`, and `--root-purl` equal to the crate's own package URL (the self-edge edge case);
  - `lockfile-only`: a lone `Cargo.lock`; no flag and `--root-name`;
  - `lone-module-no-deps`: one main module with no dependencies plus an unrelated `requirements.txt` in a subdirectory;
  - `flake-unreferenced`: a `flake.lock` with one node no other node references;
  - `go-indirect`: two Go modules, one requiring `golang.org/x/text` `// indirect` at a version the other requires differently, offline.
- [ ] T002 Write `specs/1972-subject-and-reach/measurements/predict.py`, run with `python3 -I -B`. From the committed documents at the base commit, it writes `predictions.json`, listing per document and per component:
  - US3 root edges removed: graph-tops in a non-image directory scan with main modules whose root had no relationship of its own;
  - US3 root edges added: to each main module the root did not already target;
  - the components that become unreachable, each predicted to carry a reason;
  - US4 relabels: flake components referenced in their lock; reachable components that carry a reason;
  - US2: the one scan-target baseline.

  Controls: one document known to change (`declared_document_rows/maven-coordinate`) and one known not to (`golden/cyclonedx/cargo.cdx.json`).
- [ ] T003 Write `specs/1972-subject-and-reach/measurements/check_diff.py`. For each regenerated document it compares against the base, masks only the changes `predictions.json` names (plus the fields they recompute: C104, C105, compositions, and SPDX completeness), and prints every other difference. Controls: an unpredicted component removal, an unpredicted root edge, and an unpredicted reason must each be reported.

## Phase 2: Foundational (blocks US2 and US3)

- [ ] T004 `waybill-cli/src/generate/root_edges.rs`:
  - add `attaches_graph_tops(components, kind) -> bool` (explicit image, or no component with `waybill:component-role = main-module`);
  - replace `fallback_open` with an `attach: bool` parameter on `synthesized_root_targets` and `root_targets`;
  - update the module comment (the rule) and its unit tests, including I-4;
  - add unit tests for `attaches_graph_tops`: an explicit image holding a main module is true; a directory with a demoted main module (`waybill:demoted-from-main-module`, no role) still counts only through the input components.
- [ ] T005 `waybill-cli/src/generate/graph_completeness/document.rs`:
  - add `root_main_modules` and `attaches_graph_tops` to `DocumentGraph`;
  - compute them in `for_document` from the input (pre-demotion) components and the selection;
  - remove `workspace_peer_edges`, and `build_workspace_peer_edges` in `graph_completeness/mod.rs`;
  - feed `root_main_modules` through `anchor_retained_mainmod_edges` into `compute_graph_completeness`, and pass `attach` to `root_targets`.

  Update `s1537_root_edges_tests` and the `m860_*` tests in `graph_completeness/mod.rs`.

## Phase 3: User Story 1 — a directory is not one of its JARs (P1)

**Goal**: FR-001, FR-002, FR-003. **Independent test**: `cellar` has no Maven subject and two `pkg:maven` components.

- [ ] T006 [US1] `waybill-cli/src/scan_fs/package_db/maven.rs`:
  - `finalize` takes `scan_mode: ScanMode`, passed from `MavenCataloger::finalize` (`ctx.scan_mode`);
  - in `Image` mode no rule applies;
  - in `Path` mode only `target_name_matches` and new `jar_is_root_target_output(path, rootfs)` apply (unclaimed, stem `<a>-<v>`, parent `target` directly under the root);
  - only the first match is removed and recorded; a later match is a component (DEBUG line).
- [ ] T007 [US1] Remove `is_unclaimed_fat_jar`, `is_executable_unclaimed_jar`, and their helpers (`jar_has_main_class_manifest`, `jar_is_under_maven_target_dir`) if a search finds no other caller.
- [ ] T008 [US1] Update the `maven.rs` unit tests (around `:6777`–`:7066`) to pass a scan mode and assert the new rules. Each case is asserted in both modes: fat JAR kept, executable JAR kept, root `target/` taken in `Path`, nested `target/` kept, target-name match taken in `Path` only, a second match kept.
- [ ] T009 [US1] Update `waybill-cli/tests/scan_maven_executable_jar.rs` and `tests/file_tier_archive_catalogers.rs:617` to the new rules. State in each changed assertion which rule now decides.
- [ ] T010 [US1] In `subject_and_reach.rs`, assert US1 scenarios 1–5 and the nested-target and two-matches edge cases, in all three formats.

## Phase 4: User Story 2 — one subject in every format (P1)

**Goal**: FR-004, FR-005. **Independent test**: `root-target` names `pkg:maven/dev.waybill.fixture/waybill-fixture-app@1.0.0` in all three formats.

- [ ] T011 [US2] `graph_completeness/document.rs::target_ref_for`: `MavenCoord` returns the coordinate's package URL. Use the same encoding as `cyclonedx/metadata.rs`'s `pkg:maven/{}/{}@{}`; move it into one shared helper if the two differ.
- [ ] T012 [US2] `waybill-cli/src/generate/cyclonedx/metadata.rs`: a `MavenCoord` subject's `bom-ref` is its package URL.
- [ ] T013 [US2] `waybill-cli/src/generate/spdx/document.rs`: add a `MavenCoord` arm that synthesizes the coordinate's package (SPDXID from the package URL, name, version, package URL) for `documentDescribes`.
- [ ] T014 [US2] `waybill-cli/src/generate/spdx/v3_document.rs::pick_root_iri`: the same; `m158_target_ref` maps to it.
- [ ] T015 [US2] `waybill-cli/tests/cdx_validity.rs`: assert every committed CycloneDX document's `dependencies` references resolve to a contained `bom-ref` (control: the base `maven-coordinate` document must fail). Update `declared_document_rows.rs::s1723_a_scan_target_jar_is_the_document_root` to assert the subject in all three formats.
- [ ] T016 [US2] In `subject_and_reach.rs`, assert US2 scenarios 1–2 on `root-target` and `target-name`.

## Phase 5: User Story 3 — naming the root changes nothing (P1)

**Goal**: FR-006, FR-006a, FR-007, FR-008, FR-009. **Independent test**: `projects` has the same reachable set and reasons with no flag, `--root-name` and `--root-purl`.

- [ ] T017 [US3] CycloneDX (`generate/cyclonedx/builder.rs`, `dependencies.rs`):
  - root edges from `root_main_modules` through `anchor_retained_mainmod_edges`, replacing the workspace-peer block (`builder.rs` around `:1022`);
  - `build_dependencies` passes `attaches_graph_tops` to `synthesized_root_targets`;
  - update the `primary_fallback_*` tests.
- [ ] T018 [US3] SPDX 2.3 (`generate/spdx/document.rs`):
  - remove the root → retained and root → loser pushes (around `:615`–`:660`);
  - build root edges from its `for_document` result's `root_main_modules`, and pass `attaches_graph_tops` to `root_targets`;
  - update the `synth_root_*` tests.
- [ ] T019 [US3] SPDX 3 (`generate/spdx/v3_document.rs`): the same, around `:599`–`:805`.
- [ ] T020 [US3] Search for every remaining caller of `synthesized_root_targets`, `root_targets`, `workspace_peer_edges` and `anchor_retained_mainmod_edges`. All must take the two `DocumentGraph` values: the classifier, `orphan_reason::classify_orphans_pre_emit` through `for_document`, and `--split` through the builders. None may compute its own.
- [ ] T021 [US3] In `subject_and_reach.rs`, assert:
  - invariant R1 (no flag, `--root-name`, `--root-purl` agree on reachability and reasons, per format) on `projects`, `lockfile-only` and `lone-module-no-deps`;
  - US3 scenario 2: in `projects`, the stray component is unreachable with a reason and the root has no edge to it;
  - scenario 3: `lockfile-only` and `image-one-jar` keep every graph-top;
  - scenario 4: anchors still reached, reusing a supplement and a root `requirements.txt`.
- [ ] T022 [US3] Run `tests/declared_requirements.rs`, `tests/package_archives.rs`, `tests/git_submodule_reader.rs`, `tests/pants_resolve_anchoring_m868.rs`, `tests/identifiers_root_component_override.rs`, `tests/root_override_subject_alias.rs` and `tests/scan_therock_last_orphans.rs`. For each failure, compare against `predictions.json`: update a test only where the prediction names the change; otherwise stop and find why.

## Phase 6: User Story 4 — reasons say why (P2)

**Goal**: FR-010, FR-011, FR-013. **Independent test**: `flake-unreferenced` and `go-indirect` carry the contract's labels.

- [ ] T023 [P] [US4] `waybill-common/src/types/annotation_keys.rs`: register `waybill:go-indirect-require` as `Internal`, keeping the list sorted.
- [ ] T024 [US4] `waybill-cli/src/scan_fs/package_db/golang/legacy.rs`:
  - after `build_entries_from_go_module_with_lookup` (around `:2027`), mark entries whose path and version, after replace, equal a `doc.requires` entry with `indirect`;
  - `merge_shared_module_entry` keeps the marker if either side has it;
  - add a unit test.
- [ ] T025 [US4] `waybill-cli/src/generate/orphan_reason.rs`:
  - step 2a removes `waybill:orphan-reason` from a reachable component;
  - a Go arm for the marker, ahead of `("golang", true)`;
  - the flake arm checks references (root-input marker, or a relationship from a component of the same `flake.lock`): `ReachableOnlyThroughUnemittedPackage` when referenced, `UnreferencedLockNode` otherwise;
  - `classify_orphans` gains the relationships, or a precomputed referenced set from `classify_orphans_pre_emit`.
- [ ] T026 [US4] Update the `orphan_reason.rs` tests `m1218_d_fires_on_the_production_flake_input_shape`, `m1218_us2_lock_node_and_foreign_build_system_differ`, `t005`, `t008` and `t015` to the contract. Add tests for the flake arm (referenced and unreferenced), the Go marker with a reachable sibling, and step 2a's removal.
- [ ] T027 [US4] In `subject_and_reach.rs`, assert US4 scenarios 1–4.

## Phase 7: Polish & cross-cutting

- [ ] T028 Write the docs:
  - `docs/reference/sbom-format-mapping.md`: C45's two amended meanings, C69's `maven-scan-target-coord` (directory scans), and the root-edge rule where spec 1537's gate is described;
  - `docs/ecosystems.md`: Maven scan targets;
  - `CHANGELOG.md` `[Unreleased]`;
  - CLAUDE.md "Recent Changes".
- [ ] T029 Regenerate every committed baseline (each suite's `WAYBILL_UPDATE_*`, found by `git grep -h -o 'WAYBILL_UPDATE_[A-Z0-9_]*' waybill-cli/tests | sort -u`). Run `check_diff.py` over every changed document. Gate: 0 unpredicted differences, and the controls fire.
- [ ] T030 caliptra-sw: scan with no flag and with `--root-purl` at main and at the branch, then check `measurements/check_caliptra.py`:
  - equal reachability and reasons on the branch;
  - no unreachable non-file component without a reason;
  - 12 flake inputs `reachable-only-through-unemitted-package`;
  - 4 Go modules `unresolved-indirect-require`;
  - `kr/pretty` with no reason.

  Record in `measurements/caliptra.md`.
- [ ] T031 Invariant R4 over every committed document: no component reachable from the root carries `waybill:orphan-reason`. Put it beside the FR-005 check in `cdx_validity.rs`.
- [ ] T032 The gate: `./scripts/gate.sh --expect '>>> all pre-PR checks passed\.' --expect '<nextest summary>' prepr -- ./scripts/pre-pr.sh`.
- [ ] T033 Open the PR (Closes #2022, #1980, #2014) and dispatch `public-corpus.yml` with `regen_goldens`. Check every corpus golden change against predictions (`haskell-security-advisories`' three flake inputs relabelled; FR-013 removals; nothing else), then commit the goldens.
- [ ] T034 Dispatch `census-1963` in the fixture repository. Check the Cellar: no Maven subject, and `gradle-daemon-main`, `gradle-gradle-cli-main` and `jansi` present as `pkg:maven` components. Record in `measurements/census.md`.
- [ ] T035 Final read-only corpus run with the PR; record in the PR description (no commit after).
- [ ] T036 File a follow-up issue: `flake.lock` inputs are not attached to a co-located cargo or Go main module, because owners need a `*-main-module` source type (`nix/mod.rs:337`).
- [ ] T037 After the PR opens, run mutations on the decision points only:
  - each rule by scan mode;
  - keeping a second match;
  - the subject's reference in each format;
  - `attaches_graph_tops`' two arms;
  - `root_main_modules` with and without an override;
  - step 2a, the Go arm, the flake arm.

## Dependencies & Execution Order

- **T001–T003** run before any source change; they record the base.
- **T004–T005** block **US2 and US3**. **US1** (T006–T010) depends only on Setup.
- **US2** before **US3**, because `target_ref_for` changes the root reference US3's edges start from.
- **US4** (T023–T027) is independent of US1–US3, except that its suite cases read reachability; run it after T005.
- **T029** after all stories; **T030–T032** after T029; **T033–T037** after the gate.

## Parallel opportunities

- T002 and T003 (different scripts).
- T006–T009 (US1) alongside T011–T014 (US2): different files, once T004–T005 are done.
- T023 alongside T024 (different crates).

## Implementation Strategy

**MVP**: US1 and US2 together. Each is small and fixes a wrong subject on its own. US3 is the largest document change, verified against `predictions.json`. US4 last.
