# Tasks: A Gradle declaration is a dependency of the project that declares it, and a merged component's annotations agree with what was merged (spec 1983)

**Input**: `specs/1983-gradle-projects-merge/` (spec, plan, research R1–R7 and M1–M4, data-model, contracts, quickstart, measurements)
**Tests**: included. Each story's tests come first, and fail before its change.
**Loop** (plan "Iteration and verification", spec 1982's lessons):
- **After each task:** `cargo nextest run -p waybill --no-fail-fast --color never --bins --test gradle_projects_merge <touched test files>`, plus `cargo clippy --workspace --all-targets`. `--bins`, not `--lib`: `waybill-cli`'s unit tests are in its binary.
- **After each story:** one full `cargo nextest run --workspace --no-fail-fast --color never`, with nothing else building.
- **Predictions:** the base binary's output against the head's, not a hand-written census of inputs.
- **Before the PR:** `scripts/corpus-diff-local.sh`.
- **The gate:** once, at the end.

Revert any experiment with `cp` (new mtime), never `git checkout` or `cp -p`. Never pipe a check through `head`.

## Format: `[ID] [P?] [Story] Description`

## Phase 1: Setup

- [X] T001 Build the "before" binary from main's code (`543f447`), and copy it with `cp` to `<scratch>/m1983/waybill-base`. Record its commit in `specs/1983-gradle-projects-merge/measurements/before.md`, with `measurements/scan.sh`'s output (`WAYBILL_BIN` set to it) for every `measurements/fixtures/*`, `kts` with `EXTRA_ARGS=--include-declared-deps`. Scan these with it, offline, with a fresh `HOME`, and keep the documents in `<scratch>/m1983/base/` for T021:
  - operatorfabric-core (`<scratch>/m1981/trees/operatorfabric-core`, `b5f9068`);
  - the quality corpus's `gradle-apache-solr` and `gradle-bitwarden-android`, shallow-cloned into `<scratch>/m1983/trees/` at the `sha` in `xtask/corpus/quality-corpus.toml`, with the harness's flags (read them from `xtask/src/corpus/` first);
  - the bench's `gradle-multi-project-medium` (`~/.cache/waybill/fixtures/891f6342…/benchmark/source-tier/`), in the bench's default mode.
- [X] T002 [P] Create `waybill-cli/tests/gradle_projects_merge.rs` and `waybill-cli/tests/fixtures/gradle_projects_merge/`:
  - copy `measurements/fixtures/{edges,edges-npm,lock,kts,groovy-control,dedup}` there;
  - add these, with synthetic `waybill-fixture-*` names:
    - `coords/`: the `edges` tree, with `group`/`version` set three ways. The root `build.gradle` sets `allprojects { group = 'org.waybill.fixture' }`, `svc/build.gradle` sets `version = '2.0.0'`, and `gradle.properties` sets `version=1.0.0` for the root.
    - `nested/`: `settings.gradle` with `include 'a', 'a:b'`, and a declaration in `a/b/build.gradle`.
    - `compile-and-impl/`: one coordinate under `compileOnly` in `svc` and `implementation` in the root.
    - `maven-optional-gradle-test/`: a `pom.xml` declaring `waybill-fixture-shared:2.0.0` `<optional>true</optional>`, and a `build.gradle` declaring it `testImplementation`.
    - ~~`pypi-optional-test/`~~: dropped. Measured on the base binary, a pip requirements file in `docs/` and a `requirements-test.txt` both give optional (a test file is optional with a `test` label, C155), so no requirements-file pair gives pip an optional record and a test record. T010 (e)'s unit test covers `pkg:pypi` optional against test with constructed components.
    - `project-dep/`: `settings.gradle` with `include 'core', 'svc'`, and `svc/build.gradle` declaring `implementation project(':core')`.
    - `mixed-dsl/`: a Groovy root whose `settings.gradle` includes `app`, where `app/` has only `build.gradle.kts`.
    - `kts-shapes/`: `build.gradle.kts` with a quoted literal, `kotlin("stdlib")`, `project(":core")`, `platform("…")`, a concatenation and a `libs.` alias, scanned with `--include-declared-deps`.
  - helpers, as `tests/maven_effective_pom.rs` has: `scan(name, extra_args)` (all three formats), `components`, `named`, `one`, `prop`, `files`, `edges_from`, `orphan_reason(c)`, `spdx2_annotation`, `spdx3_annotation`, `same_identities_in_all_formats`.
- [X] T003 [P] Copy spec 1982's `measurements/check.py` to `specs/1983-gradle-projects-merge/measurements/check.py`, keeping its relationship rule (a relationship whose every target is masked goes with them).
  - **Predictions** (research M3): `catalog_facts/gradle.cdx.json`, `catalog_facts/merged-archive.cdx.json` and `catalog_facts/gradle_options/none.cdx.json` change. The changes:
    - new project components and their edges;
    - each static declaration's source file and occurrence (directory → `build.gradle`);
    - C151 gone from the source-tier `waybill-fixture-lib` in the first two.
  - **Masking:** for these documents, check.py masks the Gradle components (project and declaration). Its positive check reads, per component, the C151, source files and edges listed above.
  - **Controls:** another component's change, a removed component, an added edge, and the positive check on the base.

## Phase 2: Foundational (blocks US1 and US3)

- [X] T004 Tests (red first) in `waybill-cli/tests/gradle_projects_merge.rs`. In `edges`, every static-tier declaration cites its build file: `rootdep` cites `build.gradle`, and `impl`, `testdep` and `compileonly` cite `svc/build.gradle`. No `waybill:source-files` or occurrence location begins with the scan root's path, and no occurrence has `sha256` `""`.
- [X] T005 In `waybill-cli/src/scan_fs/package_db/gradle/static_parser.rs`, `resolve_via_static_parse_in` (`:458`) cites `project_dir.join("build.gradle")` instead of `project_dir` (research R5). T004 passes.

  **Checkpoint:** subset plus clippy, then one full nextest run, which shows every test that pins the old directory citation.

---

## Phase 3: User Story 1 — a Gradle declaration hangs off the project that declares it (P1) 🎯 MVP

**Goal**: FR-001–FR-004. **Independent test**: `edges`, `edges-npm`, `coords`, `nested`.

- [X] T006 [US1] Tests (red first) in `waybill-cli/tests/gradle_projects_merge.rs`:
  - **(a) `edges`:**
    - components for the root project (`pkg:generic/waybill-fixture-root`, from `rootProject.name`) and for `svc` (`pkg:generic/svc`), each with no role (superseded G1, `measurements/subject.md`), citing its directory (`.`, `svc`) and its `build.gradle`;
    - edges: root → `rootdep` and root → `svc`; `svc` → `impl`, `testdep`, `compileonly`;
    - every Maven component has an incoming edge;
    - each edge carries its declaration's scope: `svc` → `testdep` is test in SPDX 2.3 (`TEST_DEPENDENCY_OF`) and SPDX 3 (`LifecycleScopedRelationship` `test`);
    - the document's subject (`metadata.component`) is unchanged, the directory's placeholder, and it reaches the root project (R8, superseded);
    - the same identities in all three formats.
  - **(b) `edges-npm`:** the npm project is still the subject. The same project edges. Every Gradle component (projects and declarations) is either reachable from the subject or carries `waybill:orphan-reason` `foreign-build-system`; none is an orphan with no reason.
  - **(c) `coords`:** the root is `pkg:maven/org.waybill.fixture/waybill-fixture-root@1.0.0`, and `svc` is `pkg:maven/org.waybill.fixture/svc@2.0.0`.
  - **(d) `nested`:** `a:b`'s project hangs off `a`'s, and its declaration off `a:b`'s.
  - **(f) `project-dep`:** `svc` depends on `core`'s project component (FR-002).
  - **(g) `mixed-dsl`:** the root has no dangling edge to `app`, which has no Gradle project component. Measure what links `app`, and record it.
  - **(e)** A unit test in `static_parser.rs` or `gradle/mod.rs`: the project identity from `group`/`version` in each of the three places, and with none.
- [X] T007 [US1] In `waybill-cli/src/scan_fs/package_db/gradle/static_parser.rs`, a function giving a project's name, `group` and `version` through the existing variable layers (`gradle/variables.rs`, spec 1978): `rootProject.name` from `settings.gradle`, `group`/`version` assignments in `build.gradle`, the root's `allprojects`/`subprojects` blocks, and `gradle.properties`. T006 (e) passes.
- [X] T008 [US1] In `waybill-cli/src/scan_fs/package_db/gradle/mod.rs`, for each project directory whose static tier produced the graph, emit the project component (data-model):
  - `pkg:maven` or `pkg:generic` (R1);
  - `source_path` the `path+file://` marker of its directory, and its `build.gradle` in `extra_source_paths`;
  - no role (superseded G1);
  - `depends` its declarations' `group:artifact`, with `depends_ecosystem: Some("maven")` when the project is `pkg:generic`.

  T006 (a) and (c) pass.
- [X] T009 [US1] In `waybill-cli/src/scan_fs/package_db/gradle/mod.rs`, add each included subproject's project-component package URL to its parent's `depends`, only for a subproject that has an emitted component, and the same for a `project(':x')` declaration. The parent is the root, or `a` for `a:b`, from `enumerate_subprojects_static` and the include path. Full purls resolve exactly (spec 1530). T006 (a), (b), (d), (f) and (g) pass. If (b) fails on research R3's risk (a reachable `pkg:generic` component), stop and record the measurement before changing anything.

  **Done, with two findings (2026-12-20):** `include 'a:b'` includes `a` implicitly (fixture `implicit-parent`), and G1's `main-module` role was replaced by no role after measurement (`measurements/subject.md`; fixtures `mixed-dsl`, `lock-transitive`). (g): `applib` is reached from the subject, as on main.

  **Story checkpoint:** full nextest.

---

## Phase 4: User Story 2 — a merged component's annotations say what the merge says (P1)

**Goal**: FR-009–FR-011. **Independent test**: `lock`, `dedup`, `maven-optional-gradle-test`, and (e)'s unit tests for `pkg:pypi`.

- [X] T010 [US2] Tests (red first) in `waybill-cli/tests/gradle_projects_merge.rs`:
  - **(a) `lock`:** `waybill-fixture-lib` is source tier, with no C151.
  - **(b) `dedup`:** `waybill-fixture-shared` is runtime, with no C122 and no C151.
  - **(c) `maven-optional-gradle-test`:** optional, with C122 `maven-optional-element`.
  - **(d)** `pkg:pypi` optional against test: in (e), as a unit test (T002's note).
  - **(e)** Unit tests in `waybill-cli/src/resolve/deduplicator.rs`:
    - two design-tier records, one with C151: C151 stays;
    - a design record with C151 merged with a source record: no C151;
    - optional + runtime: no C122;
    - optional + optional: C122 stays;
    - for `pkg:maven`, optional + test is optional; for `pkg:pypi`, it is test.
- [X] T011 [US2] In `waybill-cli/src/resolve/deduplicator.rs`, after the annotation fold (`:571`): remove `waybill:unresolved-reason` unless the merged tier is design, and `waybill:optional-derivation` unless the merged scope is `Optional` (R7). T010 (a), (b) and (e)'s first four pass.
- [X] T012 [US2] In `waybill-cli/src/resolve/deduplicator.rs`, a `pkg:maven`-aware rank: optional beats build, development and test for a Maven coordinate, and `merge_lifecycle_scope` is unchanged otherwise. Use it at `:343`. Make `waybill-cli/src/scan_fs/package_db/maven.rs`'s `merge_declared_scope` call it instead of its own match, so the ranking lives once (spec 1982's tests must still pass). T010 passes.

  **Story checkpoint:** full nextest.

---

## Phase 5: User Story 3 — a Gradle document holds no host path (P2)

**Goal**: FR-006, FR-007 (T005 did the citation). **Independent test**: two scans of `edges` from different directories.

- [X] T013 [US3] Tests in `waybill-cli/tests/gradle_projects_merge.rs`: scan `edges` copied to two different temporary directories. The CycloneDX, SPDX 2.3 and SPDX 3 documents are identical apart from the serial number, timestamps and document namespace (mask them as `tests/cdx_regression.rs` does). Check `waybill:workspace-member` and `waybill:workspaces-detected` too.
- [X] T014 [US3] In `waybill-cli/tests/gradle_options_context.rs`, remove the workaround that replaced the scan directory before comparing documents (spec 1690, named in #1843), and confirm the test still passes. Fix any remaining absolute path T013 finds, at its source.
  - **Done (2026-12-20):** the replacement is gone. It had also hidden the subprocess and cache tiers' host path, now fixed at its source in both (`us3_the_cache_tier_cites_the_build_file`, shown to fail without the fix; the gradle_options tests for the subprocess tier).

---

## Phase 6: User Story 4 — a configuration's scope is what Gradle gives it (P2)

**Goal**: FR-005. **Independent test**: `edges`, `compile-and-impl`.

- [X] T015 [US4] Tests (red first) in `waybill-cli/tests/gradle_projects_merge.rs`:
  - **(a) `edges`:** `compileonly` is CycloneDX `excluded`, `waybill:lifecycle-scope` `optional`, C122 `gradle-compile-only`; `testdep` is test.
  - **(b) `compile-and-impl`:** runtime, with no C122.
- [X] T016 [US4] In `waybill-cli/src/scan_fs/package_db/gradle/static_parser.rs`, `config_to_scope` (`:304`) maps `compileOnly` to `EdgeScope::Optional`, and `build_entry_with` adds C122 `gradle-compile-only` when the scope is `Optional`, as `gradle/lockfile.rs:159` does (R4). Update the doc table at `:79`. T015 passes.
  - **Also (2026-12-20):** the Kotlin DSL reader's `config_to_lifecycle_scope`, which FR-005 covers too (spec.md, implement-time notes).

  **Story checkpoint:** full nextest.

---

## Phase 7: User Story 5 — a Kotlin DSL declaration the reader cannot read is recorded (P3)

**Goal**: FR-008. **Independent test**: `kts`, `kts-shapes` (with `--include-declared-deps`).

- [X] T017 [US5] Tests (red first) in `waybill-cli/tests/gradle_projects_merge.rs`, with `--include-declared-deps`:
  - **(a) `kts`:** one C341 `gradle-notation-unread` record for the concatenation, C105 `declarations-unread: 1 gradle`, and the log names `--gradle-resolve`.
  - **(b) `kts-shapes`:**
    - the literal and the alias are read;
    - `project(…)` and `platform(…)` are not recorded;
    - `kotlin("stdlib")` and the concatenation are recorded, 2 records.
  - **(c) `groovy-control`:** unchanged.
  - **(d)** Unit tests in `waybill-cli/src/scan_fs/package_db/kotlin_dsl/build_script.rs` for the rule (R6).
- [X] T018 [US5] In `waybill-cli/src/scan_fs/package_db/kotlin_dsl/build_script.rs`, `extract_deps` (`:85`): a line that starts with one of the configurations followed by `(`, matches none of `GAV_RE`, `CATALOG_RE` and `NAMED_ARGS_RE`, and whose argument does not begin with Groovy's `NOT_EXTERNAL` calls, becomes an `UnnamedDeclaration { reason: GradleNotationUnread }`. Share the list with `gradle/static_parser.rs:191` rather than copying it. Thread the record to `kotlin_dsl/mod.rs`'s `unnamed` channel. T017 (b) and (d) pass.
- [X] T019 [US5] In `waybill-cli/src/scan_fs/package_db/kotlin_dsl/mod.rs`, log one line naming `--gradle-resolve` when any Kotlin DSL declaration is unread, worded as `gradle/mod.rs`'s. T017 passes.

  **Story checkpoint:** full nextest.

---

## Phase 8: Polish, verification and the PR

- [X] T020 [P] Docs:
  - `docs/ecosystems.md`: the Gradle section (project components, edges, build-file citations, `compileOnly`) and the Kotlin DSL section (unread records);
  - `docs/reference/sbom-format-mapping.md`: C151 and C122, saying each follows the merged tier and scope; C122's `gradle-compile-only` now also from the static reader; the `pkg:maven` optional rank;
  - `CHANGELOG.md`;
  - spec 1983's note at the top of `docs/development/spec-notes.md`.
- [X] T021 Predictions verified (SC-002, SC-007). Rescan with the head binary everything T001 scanned with the base binary, and diff them. Record in `specs/1983-gradle-projects-merge/measurements/real-trees.md`:
  - **operatorfabric-core:** incoming edges into the 42 Maven components, and C105's orphan count;
  - **`gradle-apache-solr` and `gradle-bitwarden-android`:** packages, files and edges against their bands;
  - **the bench fixture:** output bytes and component count against `docs/perf/baseline.json`;
  - **the document's subject** for each, base against head (R8): every subject that changes is listed and explained.

  Any number that misses its prediction is a finding, explained before the PR.
- [X] T022 Regenerate the committed baselines, scoped to the two test binaries: `WAYBILL_UPDATE_CATALOG_FACTS_BASELINE=1 cargo nextest run -p waybill --test catalog_facts_byte_identity --test gradle_options_context`.
  - **Check:** `git status` lists only the documents research M3 predicts, with their subjects as R8 predicts.
  - **Verify:** run `check.py` and `--controls`. Run the M2 invariant census again: 0 violations.
- [X] T023 Run `scripts/corpus-diff-local.sh`. With no Gradle target in the public corpus, any difference can come only from R7 (merge rules) or R4. Explain each with `check.py`-style masking, and record it in `measurements/corpus-local.md`.
- [X] T024 Dispatch `quality-corpus.yml` on the branch (after pushing it). Re-author `gradle-apache-solr`'s or `gradle-bitwarden-android`'s band in `xtask/corpus/quality-corpus.toml` if it moves, with the measurement from T021 and the run. If the bench's numbers move, dispatch `bench.yml` on the branch and take its run file for `docs/perf/baseline.json` (as #2096 did). Record it in `measurements/nightly.md`.
- [X] T025 Gate, once: `./scripts/gate.sh --expect '>>> all pre-PR checks passed\.' --expect '^ +Summary \[ *[0-9.]+s\] [1-9][0-9]* tests? run: [1-9][0-9]* passed( \([0-9]+ slow\))?(, [0-9]+ skipped)?$' prepr -- ./scripts/pre-pr.sh`.
- [ ] T026 Commit (`Assisted-by: Claude:claude-opus-5-5`), push, and open the PR "Spec 1983: Gradle projects and merged annotations (#2089, #1843, #2092, #2064, #2098)". Its body gives the predictions and their verification, and "Closes #2089, #1843, #2092, #2064, #2098". Dispatch `public-corpus.yml` with `regen_goldens`.
  - **Tell Mike the PR is not ready to land** until T029's final run.
- [ ] T027 Mutations, on the plan's decision points, while the regen runs. Select tests with an `-E` filterset (`test(/spec1983/) | binary_id(waybill::gradle_projects_merge)`, plus the deduplicator and Kotlin DSL unit tests by name), never a positional filter. First run the filter alone, as a positive control. Revert each mutation with `cp`. Record them in `measurements/mutations.md`, and add a test for any surviving gap.
- [ ] T028 Close-out (before the final run):
  - verify the regenerated goldens (`check.py`), and commit them with the mutation records;
  - re-verify each ticked task's claim against the diff, and each SC's evidence;
  - draft follow-ups for Mike, including the Kotlin DSL root's `@0.0.0` and project components for `--gradle-resolve`;
  - commit the close-out as the branch's last commit.
- [ ] T029 Dispatch the final read-only corpus run, and check its log's checkout SHA against the branch head. No commits after it.

---

## Dependencies

- **Phase 1** → **Phase 2** (T004–T005) → the stories.
- **US1** (T006–T009) needs T005: the declarations' build-file citation is what US1 (b)'s `foreign-build-system` reads.
- **US3** (T013–T014) needs T005, and is otherwise independent.
- **US2** (T010–T012), **US4** (T015–T016) and **US5** (T017–T019) need only Phase 1.
- **Shared files:**
  - `static_parser.rs`: T005, T007 and T016, in that order;
  - `gradle/mod.rs`: T008 and T009;
  - `deduplicator.rs` and `maven.rs`: T011 and T012.
- **Phase 8** follows all stories:
  - T021–T024 run before T025 (none during a suite);
  - T026 comes after T025;
  - T027 follows the PR;
  - T028 and T029 come last.

## Parallel opportunities

- T002 and T003.
- US2 (deduplicator) and US5 (Kotlin DSL), beside US1 (Gradle reader): disjoint files.
- T020 beside T021–T024.

## Implementation strategy

- **MVP = Phase 2 + US1:** declarations hang off their projects, and nothing under another subject is an orphan without a reason. This is the widest gap: 42 orphans on operatorfabric-core.
- **Then US2** (contradicting annotations, every ecosystem), **US3** (host paths, mostly done by T005), **US4**, and **US5**.

All five land in one PR, with one baseline regeneration and one corpus regeneration.
