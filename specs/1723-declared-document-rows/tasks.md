# Tasks: Every reader document row is declared (#1834, and #1835's catalog half)

**Input:** `specs/1723-declared-document-rows/`: the spec (2 clarifications, amended at plan), the plan, research R1–R11, the data model, `contracts/document-facts.md` and the quickstart.
**Base:** `main` at `c0b2bb3d`. The branch's commits before T004 change only `specs/`, `tests/` and `#[cfg(test)]` code.

Tests are requested: the spec's acceptance scenarios and SC-001 to SC-007 are tests.

**Rules for every task** (spec 1722's, plus what it taught):
- **Fixtures:** synthetic `waybill-fixture-*` trees only, built in the test. Baselines are saved at the base commit, before any production code changes.
- **Baselines must not depend on the host:**
  - mask temp paths without their trailing separator, `tempfile` random names, `bytes=` and elapsed times;
  - **canonicalize every test root that reaches an archive (#1977);**
  - before committing a baseline, grep it for `/var/folders`, `/Users/`, `/private/` and `/tmp/`.
- **When a baseline differs on CI only:** read which side of `assert_eq!` is the baseline from the test source before reasoning, and put any debug output before the first assertion.
- **Predictions first:** write every expected change into `measurements/predictions.md` before its run, then mark it held or failed. Search for affected tests by **every** moved name: fields, setters, functions and resources.
- **Order:** never build while a suite runs.
- **Clippy:** after adding tests too: `cargo clippy --workspace --all-targets -- -D warnings`.
- **Formatting:** never run `cargo fmt` (it reformats the whole workspace). Indent moved code by hand.
- **Shell:** Python as `python3 -I -B`. Never pipe a check through `head`. zsh does not word-split `$var`.
- **Mutations:**
  - restore with `cp` and check with `cmp`, never `git checkout`;
  - a struct pattern's `field: _` does not move the field out.
- **Code:**
  - no new `unwrap` outside `#[cfg(test)]`, and no new dependency;
  - row text and conditions move unchanged from the emitters into each fact's rows;
  - log lines keep their text and target.
- **Before each commit:** `git ls-files --others --ignored --exclude-standard waybill-cli/src waybill-cli/tests specs/1723-declared-document-rows` lists nothing new except `*.actual.json`.
- **The gate:** `scripts/gate.sh` with both `--expect` patterns, no `+toolchain`. No commit after the final corpus run; its result goes in the PR description.

## Phase 1: Setup (on the base commit's production code)

- [x] T001 Write `specs/1723-declared-document-rows/measurements/paths.md`, `fields.md` and `count_fields.py` (spec 1722's script, with this part's moved names) from `c0b2bb3d`:
  - **Each of the twelve facts' path** (research R1):
    - its writer, and the channel declaration it comes from, if any;
    - every field it occupies:
      - `ScanDiagnostics`, `DbScanResult`, `ScanResult`;
      - the component, entry, pre-join and command pass states;
      - `ScanArtifacts`;
      - CycloneDX's setters, builder fields and `MetadataExtras` fields;
    - its rule in `waybill-cli/src/scan_fs/archive/merge.rs`;
    - its emitter blocks, with line numbers and keys, in all three formats:
      - `generate/cyclonedx/metadata.rs`, `generate/spdx/annotations.rs`, `generate/spdx/v3_annotations.rs`;
      - check R3's contiguity, and cache warming's two positions;
    - every other reader, editor or remover: the advisory log, the CMake edits, the coordinate's suppression, and root selection's readers.
  - **R11, the coordinate's dependants:** drop `scan_target_coord` where `read_all` resolves it, once, on a scratch copy restored with `cp`. Run the Maven suites and the binary's unit tests, and record which fail. If no committed document fails, T002 adds a case that pins it.
  - **The fallback count's presence:** confirm `go_transitive_fallback_count` is set iff the Go reader ran (R6), so its fact is present exactly then.
  - **`fields.md` "before":** the counts of `ScanDiagnostics`, `DbScanResult`, `ScanResult`, `ScanArtifacts`, `CycloneDxBuilder`, `MetadataExtras`, `ComponentPassState`, `EntryPassState`, `PreJoinState` and `CommandState`.
  - **Every test naming a moved field, setter, function or resource,** searched by every name. Save the full output in `measurements/sites/`; it feeds T003.
- [x] T002 Write `waybill-cli/tests/declared_document_rows.rs` with research R10's three cases. Save their baselines in `waybill-cli/tests/fixtures/declared_document_rows/` at the base (`WAYBILL_UPDATE_DECLARED_DOCUMENT_ROWS`). Each case scans once and saves three formats; the archive case also saves the archives INFO line.
  - **`go-signals`:**
    - **The tree:** a `go.work` naming two modules (each with `go.mod` and `go.sum`), and a GOROOT-shaped directory (`src/go.mod` declaring `module std`).
    - **The scan:** `--warm-go-cache=per-workspace`, with `PATH` set to a directory holding no `go`, and **without `--offline`** (under it, warming is `offline-inhibited` and C119 never appears; research R10). Instead:
      - every network switch is off: `--no-go-proxy-fetch`, `--no-deps-dev`, `--no-clearly-defined`;
      - `HTTPS_PROXY` and `HTTP_PROXY` point at an unroutable address, so any request fails rather than reaching the network.
    - **Assert at the base:** C112, C136, C119 (`go-binary-absent`) and C118 (`per-workspace`) are present, with C110, C117 and C195.
  - **`cmake-coverages`:**
    - **The tree:** a root `CMakeLists.txt` with a `FetchContent_Declare` and a `find_package`, and a synthetic build tree (`compile_commands.json`) given with `--cmake-build-tree`. Reuse spec 1653 and 1673's test trees where one fits.
    - **Assert:** C231, C237 and C246 are present, and C246 carries `compile-edges`.
  - **`archive-members`:**
    - **The root is canonicalized.**
    - **The parent:** the CMake fetch and find coverages.
    - **The member `.tar`, files at its root:** CMake (fetch and find), a `go.work` naming a Go module (so the workspace mode is produced too), a GOROOT-shaped directory, a `Chart.yaml`, an `etc/os-release` without `VERSION_ID`, and a Maven `pom.xml` if T001 found that a member produces the coordinate.
    - **`summaries_not_merged`:** record its value at the base, and assert it equals the number of parent-only values the member produced. Name each counted field in `paths.md`, from the merge's DEBUG lines (`archive sub-scan value not merged`). Assert the Go toolchains row lists the member's path as `<archive>!/…`.
  - **If a planned value does not appear at the base:** adjust the case before saving, or record in `paths.md` that only its constructed-value unit test (T007–T018) covers it.
  - **The build-tree coverage in a member:** T001 records whether `--cmake-build-tree` reaches a member's scan (`ScanRequest::for_member`). If it does, the member gets a build tree; if not, `paths.md` says why the case cannot hold one.
  - **A coordinate case,** if T001 found no committed document that depends on it.
- [x] T003 Write `specs/1723-declared-document-rows/measurements/predictions.md` before any code changes:
  - **Documents:** none change, in any suite, after any step. Nor do the archives INFO line, `summaries_not_merged`, or any log line.
  - **Test changes, named from T001's search:**
    - tests constructing `ScanArtifacts` (`generate/spdx/*`, `generate/openvex/mod.rs`), `ScanResult`, `MetadataExtras` or the builder with a moved field. These include C110's, C112's and C22's unit tests in `generate/cyclonedx/metadata.rs`.
    - `package_db` tests reading a moved diagnostics field: the os-release test, and the coordinate's at `package_db/mod.rs:4593`;
    - root-selection tests passing a coordinate.
  - **Scope (US3):** 283 rows gain a scope, with the counts by scope predicted from `scope.tsv` once T021 writes it.

  Commit Phase 1.

## Phase 2: Foundational, the interface (blocks every story)

- [x] T004 Tests first, in `waybill-cli/src/scan_fs/catalog/facts.rs` (`tests`), with test-only `DocumentFact`s:
  - **`Across::Drop`:** the parent's value is kept and nothing is counted, with or without a parent value;
  - **`rebase`:** it is applied to a member's value before `Union`, and also when the parent has none;
  - **`rows_keyed`:** returns only the rows with that key, and none for an absent fact;
  - **`remove`:** returns the value and makes the fact absent, and returns `None` once the set has been cloned;
  - **`keys`:** a row whose key is not declared fails the `debug_assert` in `rows` (`#[should_panic]`).
- [x] T005 Implement in `waybill-cli/src/scan_fs/catalog/facts.rs` (data model):
  - `keys` and `rebase` on `DocumentFact`, and `Across::Drop`;
  - `rows_keyed` and `remove`;
  - `merge_member(member, rebase: &dyn Fn(&Path) -> PathBuf)`, with `archive/merge.rs` passing `&|p| mount.path(p)`.

  Spec 1722's seven declarations gain their keys and `rebase: None`.
- [x] T006 `DECLARED_DOCUMENT_FACTS` (the `Declared` trait: `id`, `keys`) in `waybill-cli/src/scan_fs/catalog/facts.rs`, listing spec 1722's seven. Add a unit test that every `static …: DocumentFact<` outside a `#[cfg(test)]` module in `waybill-cli/src` is listed, by id. The search must not be truncated, and its control is a declaration left out of the list. Run the suite: no change. Commit.

## Phase 3: User Story 1, every reader document fact travels in the set (P1)

**Goal:** the twelve facts reach the emitters through the set, and their per-fact fields are gone.
**Independent test:** the full suite and every baseline are byte-identical, and the fields are gone (`fields.md`).

Each move, in order:
1. **Test first:** a constructed-value unit test beside the declaration, giving its rows with today's keys and text.
2. **Declare it** (keys, rows, `Across`, `rebase`), list it in `DECLARED_DOCUMENT_FACTS`, and insert it where today's field is set.
3. **Remove its fields** from every carrier and CycloneDX's setter, builder field and extra, and its rule from the merge.
4. **Call its rows** where each emitter wrote them.
5. **Run the gate's suite:** only predicted test changes, and every baseline identical.

- [x] T007 [US1] The os-release missing fields (`MISSING_FIELDS_DOC`: C22; `Across::Drop`; present iff non-empty). `read_all` inserts after its two `record_missing_os_release_field` calls. `ScanDiagnostics::record_missing_os_release_field` and its field go, or move to a local in `read_all`.
- [x] T008 [US1] Helm's extraction mode (`helm::EXTRACTION_MODE_DOC`: C123; `ParentOnly`). Inserted where `read_all` resolves `helm::EXTRACTION_MODE`.
- [x] T009 [US1] The Go transitive coverage (`TRANSITIVE_COVERAGE_DOC`: C110, and C111 when not complete; `ParentOnly`), from `golang::SIGNALS` in `read_all`.
- [x] T010 [US1] The go.sum fallback count (`FALLBACK_COUNT_DOC`: C117; `ParentOnly`). The advisory log in `waybill-cli/src/cli/scan_cmd.rs` reads it from the set; the log line is unchanged.
- [x] T011 [US1] Cache warming (`CACHE_WARMING_DOC`: C119 when a workspace failed, and C118; `ParentOnly`). Each emitter writes C119 and C118 at their two positions with `rows_keyed`.
- [x] T012 [US1] The Go workspace mode (`WORKSPACE_MODE_DOC`: C112 for `Detected` and `Malformed`, nothing for `Absent`; `ParentOnly`; present whenever the reader set it, `Absent` included).
- [x] T013 [US1] The Go toolchains (`TOOLCHAINS_DOC`: C136; `Union`, sorted and deduplicated; `rebase` maps each path).
  - **Test first:** a `merge_member` test with a member path under the scratch directory: the union lists it in the parent's terms.
  - Commit the Go signals and the non-Go facts (T007–T013).
- [x] T014 [US1] `go mod why`'s status (`GO_MOD_WHY_DOC`: C195, and C196 when a reason is set; `ParentOnly`). `EntryPassState` (`package_db/entry_passes.rs`) carries the set: `read_all` moves it in and takes it back, as `execute` does with `PreJoinState`. `pass:go-mod-why` inserts when the status is `Some`; its resource writes change accordingly.
- [x] T015 [US1] The CMake fetch coverage (`FETCH_COVERAGE_DOC`: C231; `Sum(sum_counts)`). `read_all` inserts after the entry passes, where it sets the field today.
- [x] T016 [US1] The CMake build-tree coverage (`BUILD_TREE_COVERAGE_DOC`: C246; `Sum(sum_counts)`). `ComponentPassState` (`waybill-cli/src/scan_fs/component_passes.rs`) carries the set, moved in and taken back in `scan_path_with`. The compile-edge edit goes through `get_mut`.
- [x] T017 [US1] The CMake find coverage (`FIND_COVERAGE_DOC`: typed `FindCoverage`; C237 from `wire()`, none when `wire()` is `None`; `Sum(typed)`).
  - **Test first,** beside `FindCoverage`: the typed field-wise sum (checked addition) against `archive::merge::sum_counts` over the two `wire()` strings, including zeros and large counts.
  - `cmake_search_pair::pair` edits it through `get_mut`.
  - Commit CMake (T014–T017).
- [x] T018 [US1] The Maven scan-target coordinate (`maven::SCAN_TARGET_COORD_DOC`: no rows; `ParentOnly`):
  - `DbScanResult`'s and `ScanResult`'s fields go;
  - the suppression at `scan_fs/mod.rs` (the component pass for a Maven main module) uses `remove`;
  - the pre-join and command passes, the scan command's call sites, root selection (`generate/root_selector.rs`), the orphan classifier (`generate/orphan_reason.rs`) and OpenVEX (`generate/openvex/mod.rs`) read it from the set;
  - `PreJoinState`'s and `CommandState`'s fields go, and their passes declare `DocumentFacts` as a resource where they read it.

  Run the full gate. Commit US1.

## Phase 4: User Story 2, archive members combine as today (P1)

**Goal:** the merge holds no per-fact rule for a moved fact; each declared rule gives today's result.
**Independent test:** `archive-members` (documents and the archives INFO line) and `tests/archives.rs` are byte-identical.

**`--split` (spec edge case):** no case of this suite. Spec 1722's `split` case pins the mechanism (`ScanArtifacts::narrow` shares the set), and a moved fact needs nothing of its own there (research R10). Its baselines must stay identical after each move.

- [x] T019 [US2] Confirm that `waybill-cli/src/scan_fs/archive/merge.rs` names none of the twelve facts, and that its exhaustive `ScanResult` destructure no longer binds them. Each removed rule is covered by a `DocumentFact` rule and a test:
  - `Drop`: T004, T007;
  - `rebase` and `Union`: T004, T013;
  - the typed sum: T017.
- [x] T020 [US2] Run `tests/declared_document_rows.rs::archive-members`, spec 1722's `tests/document_facts.rs` and `tests/archives.rs`: byte-identical, with `summaries_not_merged` unchanged in the INFO line. Mark the predictions.

## Phase 5: User Story 3, the catalog says each row's scope (P2)

**Goal:** every catalog row has one scope, equal to its extractor's declared scope and to what that extractor reads.
**Independent test:** the scope tests pass, and fail when any one row's catalog scope is changed alone.

- [x] T021 [US3] Write `specs/1723-declared-document-rows/measurements/scope.tsv`: each of the 283 row ids, its scope, and the source of that scope:
  - the `cdx_anno!` argument, for 250 C rows;
  - the section, for A and D (component), B (relationship), and E, F and G (document);
  - read from the extractor, for C23, C185, C208, C263 and H1.

  Record the counts by scope, and the predictions in T003's file.
- [x] T022 [US3] Tests first, in `waybill-cli/src/parity/` (`tests`):
  - **Parsing:** every catalog row parses with a scope; a row with a missing or unknown scope fails parsing (a synthetic table).
  - **Catalog against registry:** each row's catalog scope equals its `ParityExtractor.scope`.
  - **Behaviour:** for every row whose label is one exact backticked `waybill:` key (C23's prefix label is probed with each sub-key, or excluded with its reason in `scope.tsv`), a document with the key once in `metadata.properties` and once on a component yields a value only at the registry scope.
- [x] T023 [US3] Implement:
  - **The catalog:** a last column, `Scope`, on every table holding catalog rows in `docs/reference/sbom-format-mapping.md`, filled from `scope.tsv`. The "Maintenance contract" section says a new row states its scope.
  - **The parser:** `Scope` and `CatalogRow.scope` in `waybill-cli/src/parity/catalog.rs`. Check every other parser of the catalog still reads its columns (search for `parse_mapping_doc` and for direct reads of the file).
  - **The registry:** `ParityExtractor.scope` in `waybill-cli/src/parity/extractors/mod.rs`, filled by a script from `scope.tsv` and checked by T022.

  T022 passes. Run the suite. Commit US3.

## Phase 6: User Story 4, a declared document row must be catalogued (P2)

**Goal:** a declared document fact's key without a catalog row of document scope fails a test, with no scan.
**Independent test:** the audit passes on the branch's declarations and fails on each mutation in T027.

- [x] T024 [US4] The audit, a unit test in `waybill-cli/src/scan_fs/catalog/facts.rs`. Every key of every fact in `DECLARED_DOCUMENT_FACTS` has a catalog row (`parity::catalog::parse_mapping_doc`) whose label is that key and whose scope is `document`. On failure it names the fact and the key. Run it: it passes for the 19 facts. If a key fails, the catalog is fixed (it describes what is emitted today), not the key.

## Phase 7: Polish and cross-cutting

- [ ] T025 Write `fields.md` "after" with the same script (SC-001): no moved fact has a field of its own on any carrier. Compare with the data model's predicted removals.
- [ ] T026 [P] Update the documentation:
  - `docs/architecture/scanning.md`'s "Document facts": declared keys, the declared list, `Drop`, `rebase`, `rows_keyed` and `remove`;
  - spec 1722's contract, pointing at this one for what changed.
- [ ] T027 Write `specs/1723-declared-document-rows/measurements/mutate.py` (spec 1722's, adapted) and `mutations.md`. Run each mutation on the targeted subset (the binary's unit tests, the format goldens, `declared_document_rows`, `document_facts`, `archives`, `mapping_doc_bidirectional`, and the suites `sites/` lists):
  - each fact's rows call removed, one format at a time;
  - each fact's `Across` swapped: `Drop` to `ParentOnly` must change the INFO line, `ParentOnly` to `Union`, and a `Sum` that always keeps the parent's;
  - `rebase` dropped;
  - `rows_keyed` given the other key;
  - each pass write, edit or removal dropped: `go mod why`, C246's edit, the find pairing's edit, the coordinate's removal;
  - the advisory log's read dropped;
  - for the audits: a declared key renamed, a fact unlisted, one catalog scope changed, one registry scope changed.

  Each survivor is explained as equivalent, recorded as unexercised with its reason, or gets a test.
- [ ] T028 File the scan-ambiguity issue (clarification 2):
  - scan a Yocto tree that records a scan ambiguity (the reader's own test fixture), and show `waybill:scan-ambiguity` absent from all three formats while `docs/ecosystems.md` documents it;
  - with a positive control: the ambiguity is recorded (a DEBUG line or the diagnostics), so the absence is not a tree that never triggers it.

  End with the attribution line.
- [ ] T029 Dispatch `public-corpus.yml` on the branch and confirm 45 of 45. On a `corpus-infra` failure, dispatch again before reading it as a result. The result goes in the PR description, not in a commit.
- [ ] T030 Add the CHANGELOG `[Unreleased]` entry and the hand-written CLAUDE.md "Recent Changes" entry; do not run `update-agent-context.sh`. Amend any spec, plan or research statement the measurements proved false, with a note.
- [ ] T031 Run the gate: `scripts/gate.sh` with both `--expect` patterns. Record the `Summary` line. Check FR-011: `git diff main -- '*Cargo.toml' Cargo.lock` is empty.
- [ ] T032 Open the PR (`Refs #1834`, `Refs #1835`):
  - predictions against results;
  - the field counts;
  - the new baselines;
  - the scope counts;
  - mutations;
  - the corpus result;
  - the attribution line.

  After the land: sync main, delete the branch, update the project memory. Close #1834 with a comment naming what stays out (FR-012), and comment on #1835 that its catalog half landed.

## Dependencies

- **Phase 1:** T001 → T002 → T003, all on the base's production code.
- **Phase 2:** T004 → T005 → T006, after Phase 1.
- **US1:** T007–T018 in order. Each move edits the same carriers and emitters, so none runs in parallel.
- **US2:** after US1.
- **US3:** after Phase 2; independent of US1 (it touches the catalog and `parity/` only). Run it after US1 to keep one stretch of carrier edits.
- **US4:** after US1 (all 19 facts listed with keys) and US3 (the catalog's scope).
- **Polish:** T025 and T027 after US4; T026 and T028 in parallel with T027; then T029 → T030 → T031 → T032.

## Parallel opportunities

Few, by design: the moves edit the same files.
- T021 (`scope.tsv`) can be written while US1's suites run, since it touches no source file.
- T026 (documentation) and T028 (the issue) can run while T027's mutations run.

## Implementation strategy

- **MVP:** Phases 1–3 (US1). The twelve facts travel through the set and their fields are gone, which finishes #1834.
- **Then US2:** verification that the declared rules hold on archives.
- **Then US3 and US4:** the catalog half of #1835.
- **Then polish.** Each phase ends with every baseline identical.
