# Tasks: A JVM project's document depends only on its tree, unless the operator opts in; what the host contributes is recorded; a dependency list read reaches the document as edges (spec 1987)

**Input**: `specs/1987-jvm-host-reads/`: spec, plan, research R1–R9, data-model, contracts/jvm-host-reads.md, quickstart, and measurements (`gradle-cache-probe.sh`, `edges-probe.sh`, `specify-time.md`, `host-reads.md`).
**Tests**: included. Each story's tests come first, and fail before its change.

**Loop** (plan "Iteration and verification"):
- **After each task:** `cargo nextest run -p waybill --no-fail-fast --color never --bins --test jvm_host_reads <touched test files>`, plus `cargo clippy --workspace --all-targets`. `waybill-cli`'s unit tests are in its binary, so `--bins` runs them.
- **After each story:** one full `cargo nextest run --workspace --no-fail-fast --color never`, with nothing else building. It is also the census of byte-compared baselines. Regenerate each failing baseline, explain it with `check.py`, then `git restore` it until T026.
- **Predictions:** from the base binary's output against the head's.
- **Before the PR:** `scripts/corpus-diff-local.sh 32aabe9`.
- **The gate:** once, at the end.

**Working rules:**
- Research line numbers come from read-only surveys at `07be8bf`; re-read each site before changing it.
- Revert any experiment with `cp` (new mtime), never `git checkout` or `cp -p`.
- Never pipe a check through `head`.
- Rebuild `target/debug/waybill` (`cargo build -p waybill --bin waybill`) before scanning with it, and never while a suite runs.
- Unit-test modules that `.unwrap()` carry `#[cfg_attr(test, allow(clippy::unwrap_used))]`.
- Every scan in a test or probe gets a fresh `HOME` and has `GRADLE_USER_HOME`, `M2_REPO`, `MAVEN_HOME` and `CARGO_HOME` removed.

## Format: `[ID] [P?] [Story] Description`

## Phase 1: Setup

- [X] T001 Keep main's binary (`07be8bf`, `<scratch>/m1987/waybill-main`; main's head `32aabe9` changes only bench docs) as `<scratch>/m1987/waybill-base`. Record both commits in `specs/1987-jvm-host-reads/measurements/before.md`.
- [X] T002 [P] Copy spec 1986's `measurements/{check.py,census.sh,census-diff.py}` to `specs/1987-jvm-host-reads/measurements/`, with `BASE = "32aabe9"`. Teach `check.py` this spec's change kinds:
  - an added component;
  - an added edge;
  - an added property on an existing component (`waybill:management-source`, `waybill:cache-freshness`, `waybill:source-type`);
  - a dependencies claim moving between records;
  - C146's tier value.

  `--subset A B` checks that document B holds every component (by package URL) and every edge of A (contract invariant 2).
- [X] T003 [P] Write `specs/1987-jvm-host-reads/measurements/synthetic-cache.sh <waybill> <tree> <out>` (research R7):
  - scan `<tree>` offline with an empty `HOME`;
  - for each exact `pkg:maven` component of the Gradle reader, write `<out>/home/.gradle/caches/modules-2/files-2.1/<g>/<a>/<v>/<40 hex>/<a>-<v>.pom`, declaring one `org.waybill.fixture.synthetic:waybill-fixture-leaf-<n>:1.0.0`;
  - write that leaf's POM;
  - scan `<tree>` three ways: empty `HOME`, warm `HOME`, and warm `HOME` with `--gradle-host-cache` (the last fails on the base binary, which is expected).
- [X] T004 Base measurements, with `waybill-base`, saved in `<scratch>/m1987/base/`, and summarised in `measurements/before.md`:
  - **the probes:** the output directories of both;
  - **the real trees:** `synthetic-cache.sh` on the quality corpus's `gradle-apache-solr` and `gradle-bitwarden-android` clones at their pins (find the harness's clone directory in `xtask/src/quality/`). Record how many components, edges and claims the warm cache changes on each;
  - **R7, CI's Gradle scans:** CI's last quality run (`gh run list --workflow quality-corpus.yml`) uploads `quality-corpus-<sha>`. Download it, and compare its metrics for the two Gradle targets with the local harness's at the same commit (use the matching binary; spec 1986's `<scratch>/m1985/waybill-main` is `21bf784`). Equal metrics mean CI's runner read no Gradle cache. Record the answer;
  - **the committed fixtures:** list those whose expected output names the cache tier (`"cache"` as `waybill:gradle-subproject-tier`, or `waybill:cache-freshness`), or a Maven walk (`waybill:source-type` `transitive`). Use `git grep -l`, and count with `wc -l`.
- [X] T005 [P] Create `waybill-cli/tests/jvm_host_reads.rs` and `waybill-cli/tests/fixtures/jvm_host_reads/`, with synthetic `waybill-fixture-*` names.
  - **Trees from the probes:**
    - `gradle-tree/`, plus `gradle-home/.gradle/caches/modules-2/files-2.1/…` holding `dep`'s and `leaf`'s POMs, as `gradle-cache-probe.sh` builds them;
    - `gradle-tree-unnamed/`: `gradle-tree` plus one declaration the static tier records in C341 (for example a versionless coordinate), to show the records survive the opt-in;
    - `maven-tree-with-jar/`, `maven-tree-pom-no-jar/` and `maven-host/` (a tree plus `maven-home/.m2/repository`), as `edges-probe.sh` builds them. JARs are written by the test at run time (as `maven_resolution_rules.rs` does), not committed.
  - **Helpers,** as in `tests/maven_resolution_rules.rs`: `scan(tree, extra_args, env)` in all three formats, `--offline` and a fresh `HOME` by default, with `same_identities_in_all_formats` on every scan.
    - `masked(doc)`: serial number and timestamps removed.
    - `deps_claim(cdx, purl)`, `edges(cdx, purl)`, `prop(cdx, purl, key)`.

---

## Phase 2: Foundational (blocks US2 and US3)

- [X] T006 Move `ManagementRecord` and `add_management_records` from `waybill-cli/src/scan_fs/package_db/maven.rs` to `waybill-cli/src/scan_fs/package_db/mod.rs` as `pub(crate)` (research R3).
  - Rank `decided` as `version`, `scope`, `hashes`, `dependencies`.
  - Unit test the ranking and the `(source, from)` merge, red first for `dependencies`.
  - **Checkpoint:** run the full suite. Nothing emits `dependencies` yet, so **no baseline may change**. This is the foundation's control.

---

## Phase 3: User Story 1 — a default Gradle scan gives one document per commit, on every host (P1) 🎯 MVP

**Goal:** FR-001, FR-002. **Independent test:** `gradle-tree` with an empty `HOME`, a warm `HOME`, and `GRADLE_USER_HOME`.

- [X] T007 [US1] Write the tests (red) in `waybill-cli/tests/jvm_host_reads.rs`. Without the flag, `gradle-tree`'s masked documents, in all three formats, are equal in four cases:
  - `HOME` empty;
  - `HOME=gradle-home`;
  - `GRADLE_USER_HOME=gradle-home/.gradle`;
  - `WAYBILL_TEST_GRADLE_CACHE` pointing at the fixture's `files-2.1` (spec scenarios 1 and 2; research R1).

  Each has the project component, `dep` in the design tier, no `leaf`, and C104 `partial`.
- [X] T008 [US1] The gate (research R1).
  - **`waybill-cli/src/scan_fs/package_db/gradle/cache_reader.rs`:** add `pub(crate) const HOST_CACHE_ENV: &str = "WAYBILL_GRADLE_HOST_CACHE"`. `discover_cache` returns `CacheAbsent` unless it is non-empty, checked before `WAYBILL_TEST_GRADLE_CACHE`, which only names the location.
  - **`waybill-cli/src/cli/scan_cmd.rs`:** add `--gradle-host-cache` (`gradle_host_cache: bool`), bridged set-only to the variable beside `--maven-host-repository`'s bridge. Its help mirrors that flag's (contracts). Add it to the struct literal near line 8422.
  - **Unit tests:** the gate off with each location set gives `CacheAbsent`; the gate on with the override gives the override. These cover every scan mode, because `discover_cache` does not see the mode (spec scenario 4). No image scan is run for it: the gate is the first line of the only function that finds the cache, so a mode-specific test would exercise the same line.
  - *As built (research R1):* the flag is a `GradleCliFlags` field that reaches the ladder through the catalog context (`GradleOptions.host_cache`, `GradleLadderConfig.gradle_host_cache`, `discover_cache(requested)`), because spec 1690's reachability test forbids a Gradle file naming a flag-set variable. There is no `HOST_CACHE_ENV`, and the gate's unit test calls `discover_cache(false)` and `discover_cache(true)`.
- [X] T009 [US1] The existing cache tests set `WAYBILL_TEST_GRADLE_CACHE`. *As built:* each passes `--gradle-host-cache` instead of setting a variable. Add `WAYBILL_GRADLE_HOST_CACHE=1` beside each:
  - `waybill-cli/tests/gradle_ladder.rs` (4 sites);
  - `waybill-cli/tests/gradle_projects_merge.rs` (1);
  - `waybill-cli/tests/cdx_validity.rs` (1).

  In `gradle_ladder.rs`, add one test that sets the override without the gate, and assert the static tier.
  - *As built:* the override-alone case is `jvm_host_reads::us1_default_gradle_scan_reads_no_host_cache` (`Home::TestOverride`, whole documents in three formats). `gradle_ladder.rs` gains `c147_without_the_gate_names_no_cache_outcome`, and its two timeout tests, which pointed the override at an absent cache, need no flag. Mutation G02 (the override opens the gate) is killed.
- [X] T010 [US1] **Checkpoint:** T007 passes. Run the full suite. Predicted: no committed baseline changes, because only those tests used the cache, and they now pass the gate. Their expectations change in US2 (T014), not here.

---

## Phase 4: User Story 2 — what a host cache contributes is recorded, and only adds (P1)

**Goal:** FR-003, FR-005. **Independent test:** `gradle-tree` and `gradle-tree-unnamed` with `HOME=gradle-home` and `--gradle-host-cache`.

- [X] T011 [US2] Write the tests (red) in `waybill-cli/tests/jvm_host_reads.rs` (spec US2 scenarios 1–3).
  - **Edges:** the project component → `dep` → `leaf`.
  - **`dep`:** keeps `waybill:sbom-tier` `design` and `waybill:gradle-subproject-tier` `static`. Carries `waybill:cache-freshness` and C345 `[{"source":"gradle-cache","from":"org.waybill.fixture.ext/waybill-fixture-dep/1.0.0/<sha>/waybill-fixture-dep-1.0.0.pom","decided":["dependencies"]}]`.
  - **`leaf`:** `waybill:source-type` `transitive`, `waybill:gradle-subproject-tier` `cache`, and its own `gradle-cache` record.
  - **No absolute path** in any format.
  - **Adds only:** `check.py --subset`'s rule as an in-test assertion. The no-flag document's components and edges are all present, and so are `gradle-tree-unnamed`'s C341 records.
  - **C104:** `partial` (research R2).
- [X] T012 [US2] The augmentation (research R2).
  - **`waybill-cli/src/scan_fs/package_db/gradle/cache_reader.rs`:** replace `resolve_via_cache(project_dir)` with `augment(static_graph: &mut GradleResolvedGraph, cache_root: &Path) -> bool`.
  - **Seeds:** the static components with an exact version (`version_requirement::exact`, Maven grammar).
  - **A seed whose POM is cached:** takes the cached POM's dependencies as `depends`, by package URL at the walked version. Adds the record (T013) and `waybill:cache-freshness`.
  - **Walked coordinates no static component has:** appended through `build_entry`, with `source_type: Some("transitive")`, `waybill:gradle-subproject-tier` `cache`, freshness, and either the record or spec 1986's `DependenciesUnread::List` mark when the POM is not cached.
  - **Return value:** whether anything was cached.
  - **`waybill-cli/src/scan_fs/package_db/gradle/ladder.rs::resolve`:** subprocess first, as today; then `try_static`; then, when `discover_cache` succeeds, `augment`. The graph's tier is `Cache` when `augment` returned true, otherwise `Static`. Remove `try_cache`, or keep it only as `augment`'s caller.
  - **Unit tests:** a seed hit; a seed miss; a coordinate already in the static graph is not duplicated; a versionless seed is skipped.
- [X] T013 [US2] The record (research R3), in `cache_reader.rs`. `from` is the POM's path relative to the cache root, joined with `/` on every platform. Add the record through `package_db::add_management_records` with `("gradle-cache", from, "dependencies")`. Unit test: `from` has no leading `/`, drive letter or `..`.
- [X] T014 [US2] In `waybill-cli/src/scan_fs/package_db/gradle/mod.rs`:
  - build the project component whenever the static tier ran (`Static` or `Cache`), with `depends` set to the static tier's direct declarations only, not every graph component;
  - stop stamping `waybill:gradle-subproject-tier` from `graph.tier`; each component carries its own, set by the static parser (`static`) or `augment` (`cache`);
  - set the project's effective tier for C146/C148 from `graph.tier`.

  Then update the expectations of the cache tests from T009 (`gradle_ladder.rs`, `gradle_projects_merge.rs`, `cdx_validity.rs`) to the augmented shape. Explain each with `check.py`, as an addition to the static-tier document.
- [X] T015 [US2] **Checkpoint:** T011 passes. Run the full suite, and record each changed baseline in `measurements/baselines.md`. Predicted: only the T009 tests' expectations.

---

## Phase 5: User Story 3 — a dependency list the scan read reaches the document as edges (P2)

**Goal:** FR-004, FR-006–FR-008. **Independent test:** the three `maven-*` trees, with and without `--maven-host-repository`.

- [X] T016 [US3] Write the tests (red), in `waybill-cli/tests/jvm_host_reads.rs` and as unit tests in `maven.rs` (spec US3 scenarios 1–4).
  - **`maven-tree-pom-no-jar`:** `dep` → `child`, `complete`.
  - **`maven-host` with `HOME=maven-home` and the flag:** `child` emitted. `dep` → `child`. `dep` carries `{"source":"host-repository","from":"org/waybill/fixture/ext/waybill-fixture-dep/1.0.0/waybill-fixture-dep-1.0.0.pom","decided":["dependencies"]}`, and `child` carries its own.
  - **Unchanged:** `maven-host` without the flag (`dep` only, `unknown`) and `maven-tree-with-jar`.
  - **Artifact scope** (research R5), a `maven.rs` unit test: `bfs_transitive_poms` with `include_declared_deps = false` and a host POM does not emit the host coordinate, and the declarer is marked unread. Path scans are always manifest scope (`scan_cmd.rs` near line 4241).
  - **R6:** a declared entry whose POM and JAR are in the tree, with an edge to a coordinate that is not emitted, is marked `DependenciesUnread::List`.
  - *As built:* the artifact-scope test (`bfs_host_only_coords_dont_leak_when_seeded_from_host`) asserts no emission only. Artifact scope emits no declared entries, so there is no declarer to mark there; the mark itself is `s1987_a_walked_list_with_a_dropped_target_is_unread`.
- [X] T017 [US3] The walked index (research R4), in `waybill-cli/src/scan_fs/package_db/maven.rs`.
  - `bfs_transitive_poms` returns `(Vec<PackageDbEntry>, HashMap<String, Walked>)`, where `Walked { edges: Vec<String>, from: PomFrom }` and `enum PomFrom { Tree, Host { pom: String } }`. Each coordinate whose POM the walk read gets one entry.
  - Update both callers: the `pom.xml` loop near line 4321, and the unconditional cache walk near line 4411.
  - In the `pom.xml` loop, a declared entry takes `edges` from the index, replacing `bfs_index`.
  - Emission is unchanged by this task.
- [X] T018 [US3] Host POMs (research R5), in `maven.rs`.
  - **Emission:** in `bfs_transitive_poms`, also emit a coordinate whose POM came from the host when `include_declared_deps` is set, with its edges. It gets `("host-repository", <pom path>, "dependencies")` through `add_management_records`.
  - **The declarer:** a declared entry whose `Walked.from` is `Host` gets the same record.
  - **The path:** take it from the computation spec 1985 uses for `ManagementSource::HostRepository` (near lines 1827 and 1921). Do not build a second one.
- [X] T019 [US3] The read rule (research R6), in `maven.rs`.
  - Remove the `bfs_index`-based mark (near line 4350).
  - Just before `name_unemitted_depends` (near line 4889), mark each entry that took edges from the walked index `DependenciesUnread::List` unless every `depends` target is an emitted package URL. Leave entries with no walked POM to the existing rule (they stay marked).
  - Unit tests for both outcomes.
- [X] T020 [US3] **Checkpoint:** T016 passes. Run the full suite, and record each changed baseline in `measurements/baselines.md`.
  - **R6:** if it moves any committed document beyond the probes (a claim from `complete` to `unknown`), **stop and report the list to Mike** before keeping it (research R6).

---

## Phase 6: Polish, verification and the PR

- [X] T021 Docs (research R9):
  - **`docs/reference/sbom-format-mapping.md`:** C345's row gains `gradle-cache` and `dependencies`; the C148 and C149 rows name the gate;
  - **`docs/ecosystems.md`:** the Gradle and Maven sections;
  - **`CHANGELOG.md`:** under "Changed", a Gradle scan no longer reads the host's cache by default;
  - **`docs/development/spec-notes.md`:** the spec's note at the top of "Recent Changes";
  - **`CLAUDE.md`:** the m235 section's "US2 cache reader (stubs …)" line, which names a gate that now exists.
- [X] T022 Head against base, in `measurements/after.md`:
  - **the probes:** add the `warm` + `--gradle-host-cache` row to `gradle-cache-probe.sh`, and an `--gradle-host-cache` variant to the quickstart;
  - **`synthetic-cache.sh`** on solr and bitwarden: SC-004 (without the flag, the warm document equals the empty one), plus `check.py --subset` for the flag's document;
  - every row of quickstart.md.
- [X] T023 Regenerate the baselines that changed. `git status` must list only predicted files. Verify with `check.py --controls`, then rerun the census.
- [X] T024 Run `scripts/corpus-diff-local.sh 32aabe9`, and record the result in `measurements/corpus-local.md`: whole documents and both logs' `FAILED` lists. Predicted: no Gradle target exists. maven-guice changes only if T020 found R4 or R6 reaching it.
- [X] T025 Run the local quality-corpus harness on **every** target, and the bench fixtures, base against head. Record them in `measurements/quality-bench.md`. Predicted:
  - the two Gradle targets are unchanged (the harness's `HOME` is empty and the gate is off);
  - Maven and image targets change only as T020 found;
  - bench output bytes change only for fixtures T020 named.

  Any band that moves is re-authored in `xtask/corpus/quality-corpus.toml` in this PR.
- [ ] T026 Draft the issue for `cargo.rs::registry_cache_authors` (`measurements/host-reads.md`, class A), with its measurement, in `<scratch>/m1987/issues/cargo-registry.md`, ending with the attribution line. **File it only with Mike's approval**, or add it to #2130 if he prefers. Ask him whether class B is tracked.
- [X] T027 Gate, once: `./scripts/gate.sh --expect '>>> all pre-PR checks passed\.' --expect '^ +Summary \[ *[0-9.]+s\] [1-9][0-9]* tests? run: [1-9][0-9]* passed( \([0-9]+ slow\))?(, [0-9]+ skipped)?$' prepr -- ./scripts/pre-pr.sh`.
- [X] T028 Commit (`Assisted-by: Claude:claude-opus-5-5`) and push.
  - **Before the PR:** dispatch `quality-corpus.yml` and `bench.yml` on the branch.
  - **The PR:** "Spec 1987: JVM host reads (#2120, #2121, #2122)". Its body gives the predictions and their verification, and "Closes" for each issue fixed.
  - **Then:** dispatch `public-corpus.yml` with `regen_goldens` and `-f branch=1987-jvm-host-reads`.
  - **Tell Mike the PR is not ready to land** until T031.
- [X] T029 Mutations, on plan.md's decision points, while the regeneration runs, in `specs/1987-jvm-host-reads/measurements/mutations/` with spec 1986's runner.
  - Run the test filter alone first, as a positive control.
  - Revert each mutation with `cp`.
  - Record them in `measurements/mutations.md`, and add a test for any survivor.
- [X] T030 Close-out, before the final run:
  - verify any regenerated goldens with a masked whole-document diff, and commit them;
  - re-verify each ticked task's claim against the diff, and each SC's evidence;
  - compare T028's CI bench result for `gradle-multi-project-medium` with T025's local prediction. A delta beyond it means CI's runner had a warm Gradle cache (research R7); record which;
  - commit the close-out as the branch's last commit.
- [ ] T031 Dispatch the final read-only corpus run, and check its log's scanned commit against the branch head. Record the result in the PR description. No commits after it.

---

## Dependencies

- **Setup:** T001 first. T002, T003 and T005 run in parallel. T004 needs T001 and T003.
- **Foundational:** T006. It blocks US2 and US3; US1 does not need it.
- **US1:** T007 → T008 → T009 → T010.
- **US2:** after US1, since the augmentation is reached only through the gate, and after T006. T011 → T012 → T013 → T014 → T015 (all in `gradle/`, in sequence).
- **US3:** after T006. It is independent of US1 and US2 (only `maven.rs`), and can run beside them. T016 → T017 → T018 → T019 → T020.
- **Polish:** after all stories, T021 → T031 in order. T021 and T026 may start earlier.

## Parallel example

```text
Setup:        T002 checkers | T003 synthetic-cache.sh | T005 fixtures + helpers
After T006:   US1 → US2 (gradle/)  |  US3 (maven.rs)
```

## Implementation Strategy

- **MVP = US1:** the gate alone makes every default Gradle document host-independent (#2120's harm).
- **Then US2:** the opt-in only adds, and records what it added.
- **Then US3** (or alongside it, since it is a different file): Maven lists read become edges (#2122), host POMs give edges under the flag (#2121), and a list with a dropped target stops claiming `complete`.
- **One PR.** The corpus regeneration is predicted to change nothing, unless T020 finds R4 or R6 reaching maven-guice.
