# Tasks: CycloneDX validity fixes (#2007, #1928, #1633)

**Input**: `specs/1968-cdx-validity-fixes/` (spec.md, plan.md, research.md, data-model.md, contracts/output.md, quickstart.md)
**Tests**: requested by the spec (US1 and US2 independent tests, FR-007, FR-008, SC-001 to SC-005), so each story writes its tests first and sees them fail.

**Iteration** (CLAUDE.md, memory):
- Each step builds and runs a build-time subset (`cargo nextest run -p waybill --lib --bins --test cdx_validity --test <touched suites>`).
- The gate is the only full suite.
- Never build while a suite runs.
- Never pipe a check through `head`.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: can run in parallel (different files, no dependency on an unfinished task)
- **[Story]**: US1 (one package, one component), US2 (every license id the schema accepts)

---

## Phase 1: Setup

- [X] T001 Embed CycloneDX's own license lists:
  - copy `schema/spdx.schema.json` from CycloneDX/specification at commit `4017ce48` (1.6) and `f33fae5e` (1.7) to `waybill-cli/src/generate/cyclonedx/spdx-1.6.schema.json` and `spdx-1.7.schema.json`, byte for byte;
  - check their SHA-256 against research R5's fetch (prefixes `baa9d3bd1ed57b67`, `54a6288292bc6c90`) and their `enum` lengths (704, 778);
  - record source URL, commit, date and full SHA-256 in `specs/1968-cdx-validity-fixes/measurements/schemas.md`.
- [X] T002 [P] Correct the spec's known answer in `specs/1968-cdx-validity-fixes/spec.md` (Context and SC-001). It says 1 of 326 documents carry an unlisted id. Research R6 measured 2 of 417: `image-postgres16`, plus `installed_tree_licences/brew_forms.cdx.json` (`HPND-export2-US`), which is newer than #1928.

---

## Phase 2: Foundational (the validator; blocks every validity assertion in US1 and US2)

- [X] T003 In `waybill-cli/tests/common/cdx_schema.rs`, serve the real license list per version:
  - `CdxRefRetriever` carries the version and returns `src/generate/cyclonedx/spdx-<v>.schema.json` for `spdx.schema.json`;
  - `cdx16_validator()` and `cdx17_validator()` each build with their own;
  - rewrite the module doc's "The SPDX stub is retained" paragraph, which is now false, to say why the list is real (#1928: the stub let `image-postgres16` pass every suite).
- [X] T004 Create `waybill-cli/tests/cdx_validity.rs` (`#[cfg_attr(test, allow(clippy::unwrap_used))]` as elsewhere) with the validator controls (FR-007). The test fails on the pre-T003 validator; check by running it once with T003 reverted by `cp`, then restore with `cp` and `cmp`.
  - A minimal 1.6 document whose component has `license.id` `SMAIL-GPL` fails `cdx16_validator()` and passes `cdx17_validator()`.
  - `license.id` `waybill-fixture-not-a-licence` fails both.
  - `MIT` passes both.
- [X] T005 Add `s1968_every_committed_cyclonedx_document_validates` to `waybill-cli/tests/cdx_validity.rs`.
  - Walk `waybill-cli/tests/fixtures`, selecting `bomFormat == "CycloneDX"` and skipping the gitignored `*.actual.json`.
  - Give a masked `serialNumber` a valid UUID, as spec 1708's `validate.py` did.
  - Validate each document with the validator of its `specVersion`, listing every failing file and its errors.
  - Run it at this commit, before any source change. Record every failure in `specs/1968-cdx-validity-fixes/measurements/committed-validation.md`:
    - the license failures must be exactly research R6's two documents (known answer);
    - any other failure is listed with its cause, and either fixed by this spec or named in the test's exclusion list with that cause;
    - R6 checked only `license.id` values, so other failures are possible and not yet measured. If the exclusion list is not empty, amend `spec.md` SC-001 to name each excluded document and its cause.

  The test stays red until T019.

**Checkpoint**: the validator refuses what the official schema refuses, and the known answer is reproduced.

---

## Phase 3: User Story 1 - One package, one component (Priority: P1)

**Goal**: a Maven package found by a Gradle build and a pom is one component, under the pom reader's name, at `source` tier. Edges are unchanged, and the order is stable.

**Independent Test**: scan the reproduction tree three times. Each document has one component for `pkg:maven/com.amazonaws/aws-lambda-java-core@1.2.0`, all three are byte-identical (timestamp and serial masked), and each validates.

### Tests for User Story 1 (write first, see them fail)

- [X] T006 [US1] Before any source change, record the six Gradle baselines' state in `specs/1968-cdx-validity-fixes/measurements/gradle_before.json`. These are `waybill-cli/tests/fixtures/catalog_facts/gradle_options/*.cdx.json`, and the record is per document:
  - each of the 17 components named `group:artifact` (`measurements/maven_colon_names.tsv`), with its `bom-ref`;
  - its whole `dependencies` entry, and every entry whose `dependsOn` names it.

  This is SC-004's "before". Use `jq`, not an ad-hoc script over the data.
- [X] T007 [US1] Add `s1968_one_package_one_component` to `waybill-cli/tests/cdx_validity.rs`:
  - a temp tree with `gradle/build.gradle` (`implementation 'com.amazonaws:aws-lambda-java-core:1.2.0'`) and `maven/pom.xml` (project `waybill.fixture:waybill-fixture-hello:1.0` depending on the same coordinate). Real coordinate because the reproduction needs it; everything else synthetic.
  - scan three times with `--offline`;
  - assert one component for the package URL, recursively (memory: CycloneDX components nest), named `aws-lambda-java-core`, with `waybill:sbom-tier` `source`;
  - assert no two components anywhere share a `bom-ref`;
  - assert the three documents are equal after masking `serialNumber` and `metadata.timestamp`, and each validates with `cdx16_validator()`.

  Must fail now.
- [X] T008 [P] [US1] Add `bom_ref_unique.py` in `specs/1968-cdx-validity-fixes/measurements/` (SC-003): reads paths on stdin, walks every CycloneDX document's components recursively (`metadata.component` included), and prints each document with a repeated `bom-ref`. Run it over `git ls-files '*.json'` now and record the output in `bom_ref_unique_before.txt` (known answer: none committed; the Cellar census is not committed). Give it a control: a copy of one document with one component duplicated must be reported.

### Implementation for User Story 1

- [X] T009 [US1] Name Gradle Maven components by artifact (research R1):
  - `waybill-cli/src/scan_fs/package_db/gradle/static_parser.rs:325` and `cache_reader.rs:374`: `name: coord.artifact.clone()`;
  - `subprocess.rs:387`: `name: entry.artifact.clone()`;
  - leave the dependency names (`cache_reader.rs:451`, `subprocess.rs:485`) as `group:artifact`;
  - add a unit test per reader asserting the name equals the package URL's name; one test may cover all three where a shared fixture builds them;
  - add `s1968_two_groups_one_artifact` to `waybill-cli/tests/cdx_validity.rs` (research R1, the spec's edge case):
    - a Gradle tree whose `gradle-cache` (as in `tests/fixtures/golden_inputs/gradle/no_wrapper_warm_cache`) holds `waybill-fixture.one:common:1.0` and `waybill-fixture.two:common:2.0`;
    - each is depended on by its own seed;
    - each edge must land on its own group's package URL;
    - run it before T009's code change (it pins today's resolution) and after it.
- [X] T010 [US1] Maven tier rule in `waybill-cli/src/resolve/deduplicator.rs`, after the Go rule (about line 381). When the merged component is Maven, the winner's tier is `design` and the other's `source`, set `source` (research R2). Unit tests in the module's `tests`:
  - a design winner merged with a source record → `source`;
  - the reverse order → `source`;
  - a non-Maven design/source pair keeps today's result (control).
- [X] T011 [US1] Deterministic order in `waybill-cli/src/resolve/deduplicator.rs` (research R3):
  - collect groups in a `BTreeMap<DedupKey, …>` (the key is a tuple of `String`/`Option<String>`, so `Ord`);
  - `total_order` gains `.then_with(name)` and then `.then_with(serde_json::to_string of each)`; `ResolvedComponent` derives `Serialize`;
  - correct the doc comment above it ("Distinct components differ in at least one"), which #2007 disproves;
  - unit test: two components sharing package URL, parent, hash and first source path, differing in name or one annotation, give the same output for both input orders.
- [X] T012 [US1] Run the US1 subset (`--lib --bins --test cdx_validity --test gradle_ladder --test gradle_options_context`):
  - T007 passes, and T009–T011's unit tests pass;
  - `gradle_ladder` passes unchanged; its warm-cache test pins the cache reader's edge `cache-root → cache-leaf`, the one cache-reader edge any suite asserts;
  - `gradle_options_context` fails only on the six baselines' predicted names (T020 regenerates them).

**Checkpoint**: US1 is complete and testable alone.

---

## Phase 4: User Story 2 - Every license identifier is one the schema accepts (Priority: P1)

**Goal**: `license.id` holds only identifiers the declared version lists; any other goes to `license.name`, one entry per license.

**Independent Test**: scan a tree whose components carry `SMAIL-GPL`, `Artistic-dist` and `MIT AND SMAIL-GPL`, writing 1.6 and 1.7. Both validate. In 1.6 neither unlisted id is in `license.id`; in 1.7 both are.

### Tests for User Story 2 (write first, see them fail)

- [X] T013 [US2] Add `s1968_license_ids_follow_the_version` to `waybill-cli/tests/cdx_validity.rs`:
  - a temp tree of three synthetic Cargo crates (`waybill-fixture-smail`, `-artistic`, `-mixed`) declaring `license = "SMAIL-GPL"`, `"Artistic-dist"`, `"MIT AND SMAIL-GPL"`. The cargo reader records declared licenses (spec 1010); use a lockfile or a workspace so all three are components.
    - on first run, confirm each crate's license appears. If the cargo reader does not record them for this shape, use `node_modules/<pkg>/package.json` `"license"` instead;
    - either way, one license must land on the document's top component, so `build_metadata_component_licenses` is exercised as well as the component writer.
  - scan with `--cyclonedx-version 1.6` and `1.7`;
  - assert per component and version which slot each identifier is in (contracts/output.md);
  - assert `MIT` stays in `id` in both;
  - assert each document validates with its version's validator.

  Must fail now on the 1.6 half.
- [X] T014 [P] [US2] Before changing any writer, list every code path that writes `license.id` in a CycloneDX document and record each in `specs/1968-cdx-validity-fixes/research.md` as R8:
  - `licenses.rs::array_entry` and `license_entry_for_token` (the AND split);
  - metadata's data license `CC0-1.0` (on both lists);
  - supplement pass-through (`supplement/merge.rs`: the operator's own objects);
  - `sbom edit` patches (`sbom/mutator.rs`: operator-supplied).

  State which this spec gates: waybill's own choice of slot. Operator-supplied objects stay as given.

### Implementation for User Story 2

- [X] T015 [US2] In `waybill-cli/src/generate/cyclonedx/licenses.rs`, add the per-version lists: a private `OnceLock<HashSet<String>>` per version, read only through `fn version_lists(version: CycloneDxVersion, id: &str) -> bool`, parsed from `include_str!("spdx-1.6.schema.json")` / `-1.7` (`enum`). Add the unit test `s1968_the_embedded_lists_load` (704 and 778 entries; `SMAIL-GPL` in 1.7 only; `MIT` in both).
  - If an embedded file failed to parse, a set must still be returned (empty), so every id goes to `name`, which stays valid (plan, Design 3). The test is the guard.
- [X] T016 [US2] Gate both writers in `waybill-cli/src/generate/cyclonedx/licenses.rs`: `array_entry` and `license_entry_for_token` put an identifier in `id` only when it is on the SPDX list (as today) AND `version_lists(version, id)`; otherwise `name`. Thread `version: CycloneDxVersion` through `render_licenses` and the helpers that reach these two.
- [X] T017 [US2] Pass the version from both callers:
  - `waybill-cli/src/generate/cyclonedx/builder.rs:1880`: `self.config.version`;
  - `metadata.rs::build_metadata_component_licenses` (line 1874), through a new `MetadataExtras` field set where the builder constructs it (`builder.rs:829`).

  Update every `render_licenses` call in the unit tests (`licenses.rs` from line 307, `builder.rs` 2210/2224), plus a unit test per writer: `SMAIL-GPL` → `name` at 1.6, `id` at 1.7.
- [X] T018 [US2] Run the US2 subset. T013 passes; the licenses unit tests pass; `installed_tree_licences` fails only on `brew_forms.cdx.json` (`HPND-export2-US` to `name`), regenerated in T020.

**Checkpoint**: US2 is complete and testable alone.

---

## Phase 4b: User Story 3 - The document root appears once (Priority: P1; added at T008)

**Goal** (#1633, clarification 3): a root the selector picks from several main modules is `metadata.component` only.

- [X] T030 [US3] In `waybill-cli/src/generate/cyclonedx/builder.rs::build_components`, hold back the component whose package URL is `subject_main_module`, in any ecosystem, generalising spec 1618's CMake clause (research R9).
- [X] T031 [US3] Add `s1968_a_root_picked_from_several_main_modules_appears_once` to `waybill-cli/tests/cdx_validity.rs`: a Cargo workspace with a root crate and two members. The root is `metadata.component` only, both members are in `components[]`, the root has one `dependencies` entry, no `bom-ref` repeats, and the document validates.
- [X] T032 [US3] Extend `s1968_every_committed_cyclonedx_document_validates` to fail on any repeated `bom-ref` (SC-003). Known answer before: the 9 documents in `measurements/bom_ref_unique_before.txt` under `tests/fixtures`.
- [X] T033 [US3] FR-010 (clarification 4). In `waybill-cli/src/generate/cyclonedx/metadata.rs`:
  - write `metadata.component.evidence` always, built as the `components[]` entry's is;
  - write its `waybill:component-role` from the component's own annotation;
  - in `waybill-cli/src/parity/extractors/common.rs::walk_cdx_components_and_main_module`, admit `workspace-root` as well as `main-module`.
- [X] T034 [US3] Update the 19 tests that found the root by searching `components[]` alone, keeping each assertion (research R9):
  - `closure_binary_contents`, `closure_declared_cpe`, `closure_runtime_scope`, `closure_subject`;
  - `haskell_cross_manifest_m936`, `haskell_purl_casing_m943`;
  - `root_selection_integration` (`m1376`, renamed `m1376_a_root_elected_from_several_is_counted_once`);
  - `scan_kotlin_dsl`, `scan_kmp_polyglot`, `archives`;
  - C209's row in `docs/reference/sbom-format-mapping.md`.
- [X] T035 [US3] Add the follow-on to `measurements/predictions.md` and `check_diff.py` before regenerating: the subject's evidence and role. Regenerate `cdx_regression`, `cataloger_errors`, `bsi_sha512_deployable_hash`, `root_when_reader_lost`, `document_facts`, `requirements_owner`, `wildcard_pins_note_os` and `component_passes`. `check_diff.py` against `daf77d68` must find 0 unpredicted differences (result: 28 changed files, 0).

---

## Phase 5: Polish & cross-cutting

- [X] T019 Write `specs/1968-cdx-validity-fixes/measurements/predictions.md` before regenerating anything (FR-008). Per document and per component:
  - the six Gradle baselines: each of the 17 names from `group:artifact` to artifact, nothing else (every `dependencies` entry byte-identical to T006);
  - `brew_forms.cdx.json`: one `HPND-export2-US` from `id` to `name`;
  - `public_corpus/image-postgres16/cdx.json`: 8 `Artistic-dist` and 2 `SMAIL-GPL` from `id` to `name`;
  - the 9 #1633 baselines (`measurements/bom_ref_unique_before.txt`): the root's `components[]` entry removed, and `metadata.component` gains the properties that entry carried (spec 1654); nothing else;
  - no SPDX document changes;
  - no merge in any committed document (confirm no committed tree holds both a Gradle and a pom record of one package).

  Then write `measurements/check_diff.py`. It masks only the predicted fields per document and reports any other difference. Its controls must each be reported: a component name changed elsewhere, a `license.id` changed on an unpredicted component, a component removed.
- [X] T020 Regenerate the committed baselines:
  - `WAYBILL_UPDATE_CATALOG_FACTS_BASELINE=1` for `gradle_options_context`;
  - `WAYBILL_UPDATE_INSTALLED_TREE_LICENCES=1` for `installed_tree_licences`;
  - any other suite T012/T018 showed failing only as predicted.

  Run `check_diff.py` over base versus regenerated (0 unpredicted findings, controls fire). Compare T006's record with the regenerated `dependencies` (SC-004: identical). Re-run T008's script (SC-003: none).
- [X] T021 [P] Update readers of `license.id` alone:
  - `docs/reference/monorepos.md:148` and `docs/reference/reading-a-mikebom-sbom.md:478` (add `// .license.name`); run each recipe against a scan of T013's tree and record the output;
  - `docs/reference/sbom-format-mapping.md` row A7: CycloneDX cell adds `license.name` for an identifier the version's list lacks.
- [X] T022 [P] `CHANGELOG.md` `[Unreleased]`: both fixes, as consumer-visible changes. A Gradle-found Maven component is named by its artifact and merges with the pom's. `license.id` holds only identifiers the declared CycloneDX version lists. Closes #2007, #1928.
- [X] T023 [P] `CLAUDE.md` Recent Changes: add the spec 1968 line in the house form (what changed, where, what was measured), at the top of the list.
- [X] T024 Run the gate, the only full suite:

  ```sh
  ./scripts/gate.sh --expect '>>> all pre-PR checks passed\.' --expect '^ +Summary \[ *[0-9.]+s\] [1-9][0-9]* tests? run: [1-9][0-9]* passed( \([0-9]+ slow\))?(, [0-9]+ skipped)?$' prepr -- ./scripts/pre-pr.sh
  ```

  Read `GATE_RESULT`. On failure, fix and re-run the gate.
- [ ] T025 Commit (`Assisted-by: Claude:claude-opus-5-5`), push, open the PR ("Closes #2007, Closes #1928"). The body ends with the attribution line, and has no tool comparisons and no session link. In the same step, dispatch `public-corpus.yml` `regen_goldens` with `-f branch=1968-cdx-validity-fixes`.
- [ ] T026 Census and SDK through the fixture repository (kusari-sandbox/waybill-fixture-therock-sdk):
  - dispatch `census-1963` at main and at the branch, and `measure-full` at the branch;
  - for the Cellar root: the `aws-lambda-java-core` component is one, at `source`, and no `bom-ref` repeats (T008's script);
  - every difference from main is a predicted kind (Maven names and merges; license slots); record per file in `measurements/census.md`.
- [ ] T027 Corpus goldens, per `docs/development/refreshing-corpus-goldens.md`:
  - `xtask corpus-diff` on T025's regen; predicted: `image-postgres16/cdx.json` license slots only;
  - a read-only run before install that fails on exactly the changed targets;
  - a second regen, identical;
  - `rsync -a --delete` install, commit;
  - a final read-only run. No commit after it unless a fix is needed.
- [ ] T028 Mutations, after the PR opens, on the decision points only. Each is applied with an edit, its build-time subset run, and reverted with `cp` and checked with `cmp`, recorded in `measurements/mutations.md`:
  - the Gradle name back to `group:artifact` at each of the three sites;
  - Gradle dependency names changed to the bare artifact (must break edge tests);
  - for both of the above, the subset includes `--test gradle_ladder` (the cache reader's edge) and `s1968_two_groups_one_artifact`;
  - `total_order` without the new tie-breakers;
  - groups back to `HashMap`. This may be equivalent (research R3: the tie-breakers fix the order); if it survives, record why rather than invent a test;
  - the Maven tier rule removed;
  - the gate using the 1.7 list for 1.6;
  - the gate removed (`id` for every SPDX id);
  - the unlisted identifier dropped instead of written to `name`;
  - #1633's clause removed (the subject held back only by the count rule);
  - the validator's stub restored.
- [ ] T029 Close-out: re-check each task's claim against the tree (not its checkbox), confirm SC-001 to SC-005 with their measurements, and report.

---

## Dependencies & Execution Order

- **Phase 1 → Phase 2 → stories.** T001 provides the files T003 and T015 read. T003 blocks every validation assertion (T004, T005, T007, T013).
- **US1 (T006–T012) and US2 (T013–T018) are independent:** different source files (`gradle/`, `deduplicator.rs` against `cyclonedx/`). They share only `tests/cdx_validity.rs`, so their test tasks are sequential.
- **T005 goes green only after both stories** and the T020 regeneration.
- **Polish:** T019 before T020 (predictions before regeneration). T024 before T025. T026–T028 after the PR opens. T029 last.

## Parallel opportunities

- T002 with T001.
- T008 with T006/T007 (a separate script).
- T014 with T013 (research note, not code).
- T021, T022, T023 with one another after T020.

## Implementation strategy

- **MVP:** Phase 1, Phase 2 and either story makes the documents of that defect valid. Both are P1 and small, so ship them together in one PR, as the spec decides.
- **Order:** US1 first; regenerating once after both stories keeps the masked diff to one pass.
- **What T011 can move:** it only orders components that used to tie on all four keys, whose order was unspecified. A committed document can only contain such a tie if the tied components are identical, or the document would already be flaky, so T011 should move nothing committed. T019's diff checks that.
