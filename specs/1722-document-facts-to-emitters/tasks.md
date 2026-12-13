# Tasks: Document facts reach the emitters through the channel (#1834, emitter side, part 1)

**Input:** `specs/1722-document-facts-to-emitters/`: the spec (with 3 clarifications), the plan, research R1–R10, the data model, `contracts/document-facts.md` and the quickstart.
**Base:** `main` at `ef567b5b`. The branch's commits before T006 change only `specs/`, `tests/` and `#[cfg(test)]` code.

Tests are requested: the spec's acceptance scenarios and SC-001 to SC-006 are tests.

**Rules for every task** (specs 1720 and 1721's, plus what they taught):
- **Fixtures:** synthetic `waybill-fixture-*` trees only, built in the test. Baselines are saved at the base commit, before any production code changes.
- **Baselines must not depend on the host.**
  - Mask temp paths without their trailing separator, `tempfile` and `waybill-image-` random names, `bytes=`, and elapsed times.
  - Strip ANSI escape codes when a harness does not set `NO_COLOR`.
  - Before committing a baseline, grep it for `/var/folders`, `/Users/`, `/private/` and `/tmp/`.
- **Predictions first:** write every expected change into `measurements/predictions.md` before its run, then mark it held or failed. Search for affected tests by **every** moved name: fields, setters and functions.
- **Order:** never build while a suite runs.
- **Clippy:** after adding tests too, not only after production code: `cargo clippy --workspace --all-targets -- -D warnings`.
- **Formatting:** never run `cargo fmt`. It formats the whole workspace, which is not rustfmt-formatted (spec 1721 found 1,041 files reformatted). Indent moved code by hand.
- **Shell:** Python as `python3 -I -B`. Never pipe a check through `head`. zsh does not word-split `$var`; use arrays.
- **Mutations:**
  - restore with `cp` and check with `cmp`, never `git checkout`;
  - a struct pattern's `field: _` does not move the field out, so a mutation meant to drop a value must bind it and `drop` it.
- **Code:**
  - no new `unwrap` outside `#[cfg(test)]`, and no new dependency;
  - row text and conditions move unchanged from the emitters into each fact's rows;
  - log lines keep their text and target.
- **Before each commit:** `git ls-files --others --ignored --exclude-standard waybill-cli/src waybill-cli/tests specs/1722-document-facts-to-emitters` lists nothing new except `*.actual.json`.
- **The gate:** `scripts/gate.sh` with both `--expect` patterns, no `+toolchain`. No commit after the final corpus run; its result goes in the PR description.

## Phase 1: Setup (on the base commit's production code)

- [x] T001 Write `specs/1722-document-facts-to-emitters/measurements/paths.md` and `fields.md` from `ef567b5b`:
  - **Each of the six facts' path:**
    - the channel declaration and where `read_all` resolves it (`waybill-cli/src/scan_fs/package_db/mod.rs`);
    - every field it occupies on `ScanDiagnostics`, `ScanResult`, `PreJoinState` and `ScanArtifacts`, and in CycloneDX's own carriers (`cyclonedx/mod.rs` setters, `CycloneDxBuilder` fields, `MetadataExtras` fields);
    - its rule in `waybill-cli/src/scan_fs/archive/merge.rs`;
    - its emitter blocks in `generate/cyclonedx/metadata.rs`, `generate/spdx/annotations.rs` and `generate/spdx/v3_annotations.rs`, with line numbers and the keys each writes (R3's contiguity, confirmed);
    - every other reader or editor (R7).
  - **R2, confirmed on committed baselines:** the Pants row is an object in SPDX 2.3 and 3 and a string in CycloneDX, and every other moved row is a string in all three.
  - **The reader root anchors' four readers** and their thread-local (R9).
  - **`fields.md` "before":** the field counts of `ScanDiagnostics`, `ScanResult`, `ScanArtifacts`, `CycloneDxBuilder` and `MetadataExtras`, counted by a script that is kept next to the file.
  - **Every test naming a moved field, setter or function,** searched by every name, with the full output saved in `measurements/sites/`. This feeds T003.
- [x] T002 Write `waybill-cli/tests/document_facts.rs` with research R10's three cases, and save their baselines in `waybill-cli/tests/fixtures/document_facts/` at the base (`WAYBILL_UPDATE_DOCUMENT_FACTS`). Each case scans once and saves three formats; the archive case also saves the archives INFO line. Build the trees in the test, as `tests/archives.rs` does:
  - **`archive-members`:** a parent and a `.tar` member, each with a `.gitmodules` (C222) and a CMake declared download (C229). The member also has Gradle, Haskell and Pants projects and a divergent cargo workspace. One scan; no second scan of the member (FR-010). The baseline pins the summed C222 and C229, and T014's merge unit tests check the summing itself.
    - **`summaries_not_merged`:** record its value at the base. Assert that it equals the number of parent-only values the member produced, each one named in `paths.md` from the member's documents and the merge's DEBUG lines (`archive sub-scan value not merged`). Do not assume 4: a member may fill other parent-only fields too.

    Reuse each reader's existing synthetic fixture where one exists (`tests/fixtures/cataloger_errors/` for divergences; `catalog_facts_byte_identity.rs`'s trees for Gradle and Haskell; `last_four_readers` for Pants).
  - **`split`:** two subprojects, one with Haskell, Pants and Gradle, scanned with `--split`. Save every split document.
  - **`anchors-with-supplement`:** a tree with a top-level git submodule, scanned with a supplement (`--supplement-cdx`) that declares root anchors. Assert at the base that both sets of anchors are dependencies of the root. Build the submodule as `tests/git_submodule_reader.rs` builds its trees, a real git repository where the reader needs one, and the supplement as `tests/supplement_cdx_integration.rs` writes its files.

  If a fact cannot be produced inside an archive member, record why in `paths.md`, and drop that part of the case.
- [x] T003 Write `specs/1722-document-facts-to-emitters/measurements/predictions.md` before any code changes:
  - **Documents:** none change, in any suite, after any step. Nor do the archives INFO line, `summaries_not_merged`, or any log line.
  - **Test changes, named from T001's search:**
    - every test constructing `ScanArtifacts` (`generate/spdx/{mod,packages,relationships,document}.rs`, `generate/openvex/mod.rs`) or `ScanResult` (`archive/merge.rs`) with a moved field;
    - CycloneDX builder tests using a removed setter;
    - spec 1720's `s1720_the_guards_live_in_the_state`, and its anchors test in `cli/pre_join_passes.rs`;
    - the supplement's reader-anchor tests in `supplement/mod.rs`;
    - `graph_completeness/mod.rs`'s test that installs reader anchors.

  Commit Phase 1.

## Phase 2: Foundational, the fact set (blocks every story)

- [x] T004 Tests first, in `waybill-cli/src/scan_fs/catalog/facts.rs` (`tests`), with test-only `DocumentFact`s:
  - insert, get and get_mut return the value by its declaration;
  - get_mut returns `None` once the set has been cloned;
  - `rows` is empty for an absent fact;
  - **`merge_member`, per rule:**
    - `ParentOnly`: keeps the parent's value and counts 1 when the member has one, and counts 0 otherwise;
    - `Sum`: the parent absent takes the member's value; `Some` gives the sum; `None` keeps the parent's and counts 1;
    - `Union`: unions the member's in, and counts 0;
  - CycloneDX's rendering of a row value: a string as itself, an object in compact form.
- [x] T005 Implement, in `waybill-cli/src/scan_fs/catalog/facts.rs` (data-model):
  - `DocumentFact<T>`, `Row`, `Across<T>`;
  - `DocumentFacts`, with `Arc` values and type-erased across and rows functions captured at insert;
  - `Row::cdx_value`.

  Nothing outside the tests uses them yet. Commit.

## Phase 3: User Story 1, a document fact travels to the emitters on its own (P1)

**Goal:** the six facts reach the emitters through the set, and their per-fact fields are gone.
**Independent test:** the full suite and every baseline are byte-identical, and the fields are gone (`fields.md`).

- [x] T006 [US1] Carry an empty set end to end, with no fact in it yet:
  - `DbScanResult.document_facts` (`waybill-cli/src/scan_fs/package_db/mod.rs`);
  - `ScanResult.document_facts` (`waybill-cli/src/scan_fs/mod.rs`), and `archive::merge` calling `merge_member` and adding its count to `not_merged`;
  - `PreJoinState.document_facts` (`waybill-cli/src/cli/pre_join_passes.rs`), taken back in `execute`;
  - `ScanArtifacts.document_facts: &'a DocumentFacts` (`waybill-cli/src/generate/mod.rs`), and the test helpers that construct it;
  - `CycloneDxBuilder::with_document_facts`, its field, and `MetadataExtras.document_facts` (`waybill-cli/src/generate/cyclonedx/`).

  Run the suite: no change. Commit.
- [x] T007 [US1] Tests first: a unit test in `waybill-cli/src/scan_fs/package_db/mod.rs` (`tests`), using `read_all_with` over test catalogers returning each moved channel fact. *Changed at T001:* spec 1690's `migrated_facts_reach_the_diagnostics_fields` already runs the real readers on a tree and checks the Haskell, Pants and Gradle facts present and absent. T007 extends that test (adding a `.gitmodules`, a CMake download and divergent crates to its tree) to read the set, so `read_all`'s real insertions are tested, rather than adding a test cataloger. `catalog/testing.rs`'s `Synthetic` returns only its own test fact id, so add a small test cataloger that returns a given list of typed facts (`CatalogOutput::with_fact` for each), rather than widening `Synthetic`. It checks that `read_all` puts each fact in the set exactly when today's field would be set (R1's presence rule): an empty divergence list is absent, and an absent C222 is absent. It fails until T008–T013. *As done:* each move added its fact's assertion first and saw it fail, rather than one test failing to compile through six moves (no suite could run between them).
- [x] T008 [US1] Move C229 (`cmake_download::DECLARED_DOWNLOADS_DOC`: one row; `Across::Sum(sum_counts)`). This covers:
  - the declaration beside `DECLARED_DOWNLOADS` in `waybill-cli/src/scan_fs/package_db/cmake_download.rs`;
  - the insert in `read_all`;
  - removing the field from `ScanDiagnostics`, `ScanResult` (`declared_downloads`), `ScanArtifacts`, and CycloneDX's setter, field and extra;
  - removing the field's rule from `archive/merge.rs`;
  - one rows call in place of each emitter's block, in all three formats.

  Run the suite: only predicted test changes, and every baseline identical.
- [x] T009 [US1] Tests first: in `waybill-cli/src/scan_fs/package_db/git_submodule/mod.rs` (`tests`), C222's typed sum (a field-wise add of `pinned` and each `skipped` reason, with checked addition) against `archive::merge::sum_counts` over the two `wire()` strings, for generated coverages including zeros and large counts. Then move C222 (`git_submodule::COVERAGE_DOC`: the `wire()` row; `Across::Sum(typed)`) as T008 did. `scan_path_with` no longer renders the wire form; its row does.
- [x] T010 [US1] Move the Gradle summary (`gradle::SCAN_SUMMARY_DOC`: the tier row and the conditional fallback-reason row; `ParentOnly`) as T008 did.
- [x] T011 [US1] Move the Pants summary. Declare `pants::RESOLVE_SUMMARY_DOC` (`PantsResolveSummary`: the `resolve-ownership` row from `as_wire_value()`; `ParentOnly`). `read_all` inserts the merged summary where it set the field. `RESOLVE_PART` stays the channel fact.
- [x] T012 [US1] Move cargo divergences (`cargo::DIVERGENCES_DOC`: no rows; `ParentOnly`; present only when non-empty). The collision check in `execute` (`waybill-cli/src/cli/scan_cmd.rs`) reads it from the set.
- [x] T013 [US1] Move the Haskell summary (`haskell::PARSE_SUMMARY_DOC`: the C162 row and the conditional C200 row; `ParentOnly`):
  - `PreJoinState.haskell_parse_summary` goes, and the `HaskellParseSummary` resource becomes `DocumentFacts`;
  - `pass:project-discovery` reads `root_declared_member_dirs`, and amends C200, through `get` and `get_mut`;
  - each format's graph completeness reads `hpack_unread` through `get` (`generate/cyclonedx/builder.rs`, `generate/spdx/document.rs`, `generate/spdx/v3_document.rs`).

  T007 now passes. Run the full gate. Commit US1.

## Phase 4: User Story 2, archive members combine by declared rules (P1)

**Goal:** the archive merge holds no per-fact rule for a moved fact; each fact's declared rule gives today's result.
**Independent test:** `archive-members` (documents and the archives INFO line) is byte-identical, and so are the archive suites.

- [x] T014 [US2] Confirm that `waybill-cli/src/scan_fs/archive/merge.rs` names none of the six facts, and that its exhaustive `ScanResult` destructure binds `document_facts` once. Its unit tests that built `ScanResult`s with the moved fields now build sets, and they still check:
  - each counted drop;
  - a summed C222 and C229;
  - an unsummable C229 (different JSON shapes) keeping the parent's value and counting 1.

  *As done:* `merge.rs` names none of the six, and binds `document_facts` once (line 208), adding `merge_member`'s count to `not_merged` (216). Its unit tests never named the moved fields (T001), so there were none to convert. What this task asked to check is covered elsewhere, and a merge-level copy would duplicate it:
  - each `Across` outcome, including a `Sum` that cannot combine: T004;
  - C222's typed sum against `sum_counts`: T009;
  - the end-to-end drops and sums: the `archive-members` baseline.

  C229's wire form always has the same five keys, so its sum cannot fail on shape in practice; T004's generic `Sum` covers that path.
- [x] T015 [US2] Run `tests/document_facts.rs::archive-members` and `tests/archives.rs`: byte-identical, with `summaries_not_merged` unchanged in the INFO line. Mark the predictions.

## Phase 5: User Story 3, the reader root anchors need no thread-local (P2)

**Goal:** the anchors reach their four readers through the set.
**Independent test:** `anchors-with-supplement` and the spec 1530 suites are byte-identical, and the cell is gone.

- [x] T016 [US3] Tests first:
  - in `waybill-cli/src/supplement/mod.rs` (`tests`), `root_anchors(&facts)` returns the sorted union of the supplement's cell and the fact, each alone and both together. This replaces the reader-cell tests;
  - in `waybill-cli/src/cli/pre_join_passes.rs` (`tests`), `pass:reader-root-anchors` writes `READER_ROOT_ANCHORS_DOC`. This replaces spec 1720's guard assertions for the reader anchors.
- [x] T017 [US3] Implement:
  - `supplement::READER_ROOT_ANCHORS_DOC` (`Vec<String>`: no rows; `Union`);
  - the pass writing it into `PreJoinState.document_facts`;
  - `root_anchors(&DocumentFacts)` at the four readers (`generate/cyclonedx/dependencies.rs`, `generate/spdx/document.rs`, `generate/spdx/v3_document.rs`, `generate/graph_completeness/mod.rs`).

  Remove the reader cell, `install_reader_root_anchors`, `ReaderAnchorGuard`, `PreJoinState.reader_anchor_guard` and the `ReaderAnchorGuard` resource. The supplement's own three cells stay. Run the suite: every baseline identical, `anchors-with-supplement` included. Commit US3.

  *Found at T017: a fifth reader.* The orphan classifier (`pass:orphan-reasons`, part 3a) reaches graph completeness too, so the set also travels through `CommandState` (resource `DocumentFacts`, read by that pass), and `execute` takes it back after part 3a for the emitters. The anchors reach graph completeness through a new `DocumentSubject.root_anchors`, and CycloneDX's `build_dependencies` through a parameter. Each format computes them once (`supplement::root_anchors`).

## Phase 6: Polish and cross-cutting

- [ ] T018 Write `fields.md` "after" with the same script (SC-001): the moved facts have no field on the three structs or in CycloneDX's carriers. Compare with research R8's predicted counts. Then, for SC-005, search `waybill-cli/src` for the removed names (`install_reader_root_anchors`, `ReaderAnchorGuard`, the reader cell's name), saving the full output and reading its count: 0 expected. The control is the same search at `ef567b5b`, which finds each.
- [ ] T019 Write `specs/1722-document-facts-to-emitters/measurements/mutate.py` (spec 1721's, adapted) and `mutations.md`. Run each mutation on the targeted subset (the binary's unit tests, the format goldens, `document_facts`, `archives`, and the suites `sites/` lists):
  - each fact's rows call removed, one format at a time;
  - each fact's `Across` swapped (`ParentOnly` and `Sum` exchanged where the types allow; otherwise its count dropped);
  - the presence rule broken (an empty divergence list inserted);
  - `pass:project-discovery`'s C200 edit dropped;
  - `hpack_unread`'s read dropped;
  - the anchors' union dropped at one reader;
  - the collision check's read of `cargo::DIVERGENCES_DOC` dropped (expected kill: `divergent_purl_summary.rs`, `cataloger_errors`' `divergent`);
  - `merge_member`'s count not added.

  Each survivor is explained as equivalent, recorded as unexercised with its reason, or gets a test.
- [ ] T020 [P] Update the documentation:
  - `docs/architecture/scanning.md`: the document fact set, the two declarations, and how a reader adds a row (`contracts/document-facts.md`);
  - `specs/1690-catalog-document-facts/contracts/facts.md`'s "Not in this contract": point it at this spec's contract.
- [ ] T021 Dispatch `public-corpus.yml` on the branch and confirm 45 of 45. On a `corpus-infra` failure, dispatch again before reading it as a result. The result goes in the PR description, not in a commit.
- [ ] T022 Add the CHANGELOG `[Unreleased]` entry and the hand-written CLAUDE.md "Recent Changes" entry; do not run `update-agent-context.sh`. Amend any spec, plan or research statement the measurements proved false, with a note.
- [ ] T023 Run the gate: `scripts/gate.sh` with both `--expect` patterns. Record the `Summary` line. Check FR-011: `git diff main -- '*Cargo.toml' Cargo.lock` is empty.
- [ ] T024 Open the PR (`Refs #1834`):
  - predictions against results;
  - the field counts;
  - the archive and split baselines;
  - mutations;
  - the corpus result;
  - the attribution line.

  After the land: sync main, delete the branch, update the project memory, and comment on #1834 with what remains (the ten fields that are not document facts yet, facts from passes, and a generic emission place).

## Dependencies

- **Phase 1:** T001 → T002 → T003. All three run on the base's production code.
- **Phase 2:** T004 → T005, after Phase 1.
- **US1:** T006 → T007 → T008–T013, in order. Each move edits the same carriers and emitters, so none runs in parallel. T009's test precedes its move.
- **US2:** after US1. The merge reads the set once US1 has moved every fact; T014 and T015 check it.
- **US3:** after T006 (the set in the pre-join state); independent of T008–T013. Run it after US1 to keep the carriers' edits in one stretch.
- **Polish:** T018 and T019 after US3; T020 in parallel with T019; then T021 → T022 → T023 → T024.

## Parallel opportunities

Few, by design: the moves edit the same files.
- T020 (documentation) can run while T019's mutations run, since it touches no source file.
- Within T001, the searches can run in parallel.

## Implementation strategy

- **MVP:** Phases 1–3 (US1). The six facts travel through the set and their fields are gone: #1834's "done when" for these facts.
- **Then US2:** verification that the declared rules hold on archives, which US1's code already uses.
- **Then US3:** the anchors, the last reader fact on thread-local state.
- **Then polish.** Each phase ends with every baseline identical.
