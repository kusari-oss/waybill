# Tasks: A Maven dependency graph follows Maven's resolution rules, and a Maven document does not depend on the scanning host (spec 1985)

**Input**: `specs/1985-maven-resolution-rules/`: spec, plan, research R1–R10, data-model, contracts, quickstart, and measurements (`maven2-probe.sh`, `realjar-probe.sh`, `parent-probe.sh`, `specify-time.md`).
**Tests**: included. Each story's tests come first, and fail before its change.

**Loop** (plan "Iteration and verification"; specs 1982–1984's lessons):
- **After each task:** `cargo nextest run -p waybill --no-fail-fast --color never --bins --test maven_resolution_rules <touched test files>`, plus `cargo clippy --workspace --all-targets`. Use `--bins`, not `--lib`: `waybill-cli`'s unit tests are in its binary.
- **After each story:** one full `cargo nextest run --workspace --no-fail-fast --color never`, with nothing else building. It is also the census of byte-compared baselines. Regenerate each failing baseline, explain it with `check.py`, then `git restore` it until T026.
- **Predictions:** from the base binary's output against the head's, not a hand-written census.
- **Before the PR:** `scripts/corpus-diff-local.sh`.
- **The gate:** once, at the end.

Revert any experiment with `cp` (new mtime), never `git checkout` or `cp -p`. Never pipe a check through `head`. Rebuild `target/debug/waybill` (`cargo build -p waybill --bin waybill`) before scanning with it: `--bins` builds only the test binary. Unit-test modules that `.unwrap()` carry `#[cfg_attr(test, allow(clippy::unwrap_used))]`.

## Format: `[ID] [P?] [Story] Description`

## Phase 1: Setup

- [X] T001 Keep main's binary (`2bf8432`) as `<scratch>/m1985/waybill-base` and record its commit in `specs/1985-maven-resolution-rules/measurements/before.md`. With it, offline and with a fresh `HOME`, save these documents in `<scratch>/m1985/base/` for T024:
  - `maven2-probe.sh` and `realjar-probe.sh` output directories;
  - spring-guides/gs-rest-service `complete/` (`<scratch>/m1985/trees/gs-rest-service`, `331517b`), offline and online;
  - the quality corpus's `maven-guice` (`~/.cache/waybill/quality-corpus/maven-guice/b0e1d0fab016`), with the harness's flags;
  - `waybill-cli/tests/fixtures/os_readers_on_trait`'s `maven-unowned` and `maven-owned` trees, with that suite's flags.
- [X] T002 [P] Create `waybill-cli/tests/maven_resolution_rules.rs` and `waybill-cli/tests/fixtures/maven_resolution_rules/`, with synthetic `waybill-fixture-*` names.
  - **From `measurements/maven2-probe.sh`:** `walk/` (plus a `system`-scope child, analyze M1), `walk-test-dep/`, `managed-scope/`, `managed-version/`, `managed-version-none/`, `demo-outside-reactor/`, `two-templates/`, `parent-in-host/` (the tree) and `host-repo/` (its host repository, used as `HOME/.m2/repository` or `M2_REPO`), `parent-both/`, `reactor/`, `collide/`.
  - **New:** `reactor-nested/` (root → `app` → `app/core`, each with a dependency, and an unlisted `tools/pom.xml`); `junit-shaped/` (an in-tree repository holding a synthetic `waybill-fixture-unit` POM that depends on `-core` at compile and `-library` at `test`, as junit 4.13.2 does on hamcrest); `jar-app/` (a JAR outside any repository with `pom.properties`).
  - **JARs** are written at test time into a copy of the tree, with `scan_maven.rs`'s `write_jar` helper (moved to `tests/common/` if both suites need it); no binary fixture is committed.
  - **Helpers,** as `tests/declared_ranges.rs` has: `scan(name, extra_args, env)` in all three formats, `--offline` and a fresh `HOME` by default, with `same_identities_in_all_formats` run on every scan; `components`, `by_purl`, `by_base`, `edges_from(purl)`, `prop`, `doc_prop`.
- [X] T003 [P] Predictions for committed documents (research R9):
  - Scan, with the base binary, every committed fixture directory holding a `pom.xml` (71 files; 24 with `<modules>`) and the trees `scan_maven.rs` and `cdx_regression.rs` write. List, per document:
    - Maven edges whose target's version differs from the requirer's declaration;
    - a dependency's `test`/`provided`/`optional` children;
    - `pkg:generic/…jar` components.
    That list is the prediction.
  - Add spec 1982's C151 text to the prediction: every committed document and test asserting `neither in the scan root nor in the local repository` (`tests/maven_effective_pom.rs` 200-211 at least) changes to FR-013's text.
  - Copy spec 1984's `measurements/check.py` to `specs/1985-maven-resolution-rules/measurements/check.py` with `BASE = "2bf8432"`. The predicted files are masked by component and edge.
  - Save the census as `specs/1985-maven-resolution-rules/measurements/census.sh`.

---

## Phase 2: Foundational (blocks US1 and US2)

- [X] T004 Unit tests (red first) in `waybill-cli/src/scan_fs/package_db/maven.rs` (research R3):
  - a main module's `depends` are the purls of its own `pom.xml`'s declared entries, versioned and versionless;
  - a walked entry's `depends` are its children's purls;
  - a JAR entry's `depends` from `coord_index` are purls.
- [X] T005 Name every Maven `depends` entry by package URL in `waybill-cli/src/scan_fs/package_db/maven.rs`:
  - the pom loop (~3715-3821) records `pom path → declared purls`, and the main-module pass (~4731-4735) uses it;
  - the walk's edges (~3043-3059) and their transplant onto declared entries (~3840-3848) become purls;
  - `coord_index` edges (~3969-3980) become purls;
  - the same-purl union (~4250-4267) still unions.
  T004 passes. **Checkpoint:** the full suite; explain every changed baseline with `check.py` (edges only), then add it to the predictions or fix the cause.

---

## Phase 3: User Story 1 — a dependency's dependencies follow Maven's scope rules (P1) 🎯 MVP

**Goal**: FR-001–FR-003. **Independent test**: `walk`, `junit-shaped`, `managed-scope`, `managed-version`, `managed-version-none`, `walk-test-dep`.

- [X] T006 [US1] Tests (red first) in `waybill-cli/tests/maven_resolution_rules.rs`:
  - `walk`: under `lib`, only `compiled` (not `tested`, `provided`, `optional` or the `system` child);
  - `junit-shaped`: `-core` under the unit, `-library` absent;
  - `managed-scope`: `transitive` test scope;
  - `managed-version`: `lib` → `transitive@2.0.0`; `managed-version-none`: `lib` → `transitive@1.0.0`;
  - `walk-test-dep`: `compiled` test scope (unchanged).
- [X] T007 [US1] The walk's scope rule (research R1) in `bfs_transitive_poms` (`maven.rs` ~2977-3155), for both its edges and its queue, and in the JAR embedded-POM edges (~3969-3980). A child is followed only when its effective scope is absent, `compile` or `runtime`, and it is not optional. `include_dev` no longer gates it.
- [X] T008 [US1] Managed values on transitive dependencies (research R2): the per-project walk (seeded ~3814) receives the project's `EffectivePom`; a queued child the project manages takes the managed version, and its entry the managed scope. The cache-seeded walk (~3906) passes none. T006 passes.
  **Story checkpoint:** the full suite.

---

## Phase 4: User Story 2 — an edge goes to the version that was declared (P1)

**Goal**: FR-004, FR-005. **Independent test**: `demo-outside-reactor`, `two-templates`, `collide`.

- [X] T009 [US2] Tests (red against main, green after T005) in `waybill-cli/tests/maven_resolution_rules.rs`:
  - `demo-outside-reactor`: `demo` → `core@5.1.0`; a module declaring `core` at `${project.version}` → `core@7.0.0`;
  - a module whose parent is not the reactor's version (as guice's `struts2`) → the declared `@…-SNAPSHOT`;
  - `two-templates`: both `junit` versions have an edge from `pkg:maven/helloworld/HelloWorld@1.0`;
  - `collide`: both `util` edges (unchanged).
- [X] T010 [US2] Fix anything T009 finds beyond T005 in `waybill-cli/src/scan_fs/package_db/maven.rs`. Then scan maven-guice's checkout with the head and confirm its 3 unreached Maven components each have an edge from their declarer (research R9).
  **Story checkpoint:** the full suite.

---

## Phase 5: User Story 3 — a path scan's document does not depend on the host (P2)

**Goal**: FR-006, FR-007. **Independent test**: `parent-in-host` with and without the opt-in, `parent-both`.

- [X] T011 [US3] Tests (red first) in `waybill-cli/tests/maven_resolution_rules.rs`:
  - without `--maven-host-repository`, `parent-in-host` scanned with `HOME` holding `host-repo/`, and again with `M2_REPO` pointing at it, is byte-identical to a scan with an empty `HOME`;
  - without the flag, offline, the C151 reads `… (the parent POM is not in the scan root; deps.dev was not asked)` (FR-013);
  - with the flag, `managed@5.5.5`, test scope, C345 `{"source":"host-repository","from":"org/waybill/fixture/waybill-fixture-corp-parent/3.0.0/waybill-fixture-corp-parent-3.0.0.pom"}`, and no document string contains the temp `HOME` path;
  - `parent-both`: `@1.1.1` with and without the flag, no C345.
- [X] T012 [US3] `ManagementSource` and `EffectivePom.management_sources` (data-model) in `waybill-cli/src/scan_fs/package_db/maven.rs`, merged in `build_effective_pom` (~1427-1588) with the precedence `dependency_management` and `managed_scopes` use.
- [X] T013 [US3] Host roots only with the opt-in: `MavenRepoCache::discover` (~363-424) adds them only when `WAYBILL_MAVEN_HOST_REPOSITORY` is set; `read_artifact_hash` (~531-560) tries rootfs roots first. `--maven-host-repository` in `waybill-cli/src/cli/scan_cmd.rs` exports the env var, as `--project-discovery` does (~3720).
- [X] T014 [US3] The record (research R6):
  - `pom_dep_to_entry` and the walk copy a used managed value's source into `extra_annotations` as C345;
  - `waybill-cli/src/generate/cyclonedx/evidence.rs` adds the `evidence.identity[]` version entry when the version came from outside;
  - check SPDX 2.3 and 3 carry the annotation;
  - add the C345 row to `docs/reference/sbom-format-mapping.md`, and its extractors to `waybill-cli/src/parity/extractors/{cdx,spdx2,spdx3}.rs`.
  T011 passes. **Story checkpoint:** the full suite.

---

## Phase 6: User Story 4 — an absent parent is resolved online (P2)

**Goal**: FR-008, FR-009. **Independent test**: a wiremock deps.dev through `WAYBILL_DEPS_DEV_URL`. Depends on T012 and T014.

- [X] T015 [US4] Unit tests (red first) in `waybill-cli/src/scan_fs/package_db/maven_requirements.rs`, over a trimmed copy of the measured answer (`tests/fixtures/maven_resolution_rules/deps-dev/starter-parent-4.0.10.json`, the entries the tests use):
  - managed versions and scopes parsed;
  - `import` entries excluded;
  - a 404 is "unknown";
  - the URL encodes `group%3Aartifact`.
- [X] T016 [US4] Integration tests (red first) in `waybill-cli/tests/maven_resolution_rules.rs`, with wiremock 0.6 serving `:requirements` for a synthetic parent `org.waybill.fixture:waybill-fixture-boot-parent:4.0.0`:
  - online: the starters get the managed versions, with C345 `deps.dev` and the CycloneDX evidence entry; one request per distinct parent;
  - `--offline` and `--no-deps-dev`: no request (`received_requests` empty), C151 `deps.dev was not asked`; `--no-deps-dev-graph` and `--no-deps-dev-license`: the request is still made;
  - 404: versionless, C151 `deps.dev does not know it`; 500: versionless, C151 `the deps.dev lookup failed`, the scan succeeds, one warning;
  - two absent parents, the first answered 500: the second is not requested, and its C151 says the lookup failed;
  - the parent in the opted-in host repository: no request;
  - the parent in the tree: no request (precedence);
  - an imported BOM absent from the tree: resolved as a parent.
- [X] T017 [US4] Implement (research R5):
  - `maven_requirements.rs`: `reqwest::blocking` on its own thread, 5 s timeout, base URL from `WAYBILL_DEPS_DEV_URL`, a per-scan memo;
  - the hooks at `build_effective_pom`'s two absence points (~1489, ~1549), with `ManagementSource::DepsDev`;
  - enabled when `!ctx.offline` and no `--no-deps-dev` (a bridge env var set in `scan_cmd.rs`, as `WAYBILL_NO_GO_PROXY_FETCH` is);
  - the breaker: the first failure turns the lookup off for the rest of the scan;
  - C151's text per case (FR-013, contract) in `pom_dep_to_entry` (~2872-2887), and `tests/maven_effective_pom.rs`'s expected text updated;
  - `ParentLookup` threaded through `finalize_with_unread`.
  T015 and T016 pass. **Story checkpoint:** the full suite.

---

## Phase 7: User Story 5 — root-only keeps a reactor's modules (P3)

**Goal**: FR-010. **Independent test**: `reactor`, `reactor-nested`.

- [X] T018 [US5] Tests (red first) in `waybill-cli/tests/maven_resolution_rules.rs`:
  - `reactor` under `--project-discovery=root-only`: the module and `x` kept, no `project-discovery-scope` drop;
  - `reactor-nested`: `app`, `app/core` and their dependencies kept; `tools` dropped and recorded;
  - `strict`: `app` dropped, as today.
- [X] T019 [US5] In `waybill-cli/src/scan_fs/package_db/maven.rs`, compute `ROOT_MODULE_DIRS` from the scan-root `pom.xml`'s `<modules>`, recursively through `MavenInheritanceContext.by_path` (~4460-4495), and publish it as a document fact (as `SCAN_TARGET_COORD`, ~76-95). In `waybill-cli/src/cli/pre_join_passes.rs`, `PROJECT_DISCOVERY` (~951-1012) passes the union of Haskell's and Maven's directories. T018 passes. **Story checkpoint:** the full suite.

---

## Phase 8: User Story 6 — a JAR is one component (P3)

**Goal**: FR-011. **Independent test**: `junit-shaped`, `jar-app`, `os_readers_on_trait`'s `maven-unowned`.

- [X] T020 [US6] Measure first (research R8 risk): what the binary tier emits from inside JARs today, on `scan_maven_executable_jar.rs`'s trees and the junit tree (`realjar-probe.sh`), base binary. Record it in `measurements/jar-contents.md`.
  - If it emits nothing from a JAR's inside that the Maven reader does not, claim (T022).
  - Otherwise narrow to a listing-only exclusion predicate, as Helm's (spec 1683 R2a), and record why.
- [X] T021 [US6] Tests (red first) in `waybill-cli/tests/maven_resolution_rules.rs`:
  - `junit-shaped`: one component per repository JAR, citing it, and no `pkg:generic` JAR;
  - `jar-app`: one `pkg:maven` component;
  - a repository JAR no component identifies: still a file component.
- [X] T022 [US6] Implement in `waybill-cli/src/scan_fs/package_db/maven.rs`:
  - `MavenCataloger::claims()` is `ClaimKind::Other`, and its output claims each identified JAR's path and inode;
  - `MavenRepoCache::rootfs_jar_path`, and the repository JAR in `extra_source_paths`;
  - in `waybill-cli/src/scan_fs/catalog/builtin.rs`, `maven` moves above `go_binary` and the pinned test is updated (`Other` gains `maven`; readers `["maven", "go_binary"]`).
  T021 passes. **Story checkpoint:** the full suite; `os_readers_on_trait/maven-unowned` changes as predicted.

---

## Phase 9: Polish, verification and the PR

- [X] T023 Docs:
  - `docs/ecosystems.md` (Maven): the walk rule, managed values, edges by coordinate, `--maven-host-repository`, online parents and their limit (inherited properties), the JAR claim;
  - `docs/reference/sbom-format-mapping.md` (C345, if not done at T014);
  - `docs/user-guide/cli-reference.md` (the flag);
  - `docs/reference/project-discovery.md`: confirm the Maven row is now true;
  - `CHANGELOG.md`;
  - spec 1985's note at the top of `docs/development/spec-notes.md` "Recent Changes".
- [X] T024 Head against base, in `measurements/after.md`:
  - every probe row (quickstart table);
  - gs-rest-service offline and online;
  - maven-guice (the 3 components reached, counts);
  - the junit tree;
  - `os_readers_on_trait`.
- [X] T025 Regenerate the baselines that changed (`git status` lists only predicted files). Verify with `check.py` and `--controls`, then rerun T003's census.
- [X] T026 Run `scripts/corpus-diff-local.sh 2bf8432`. Predicted: maven-guice's golden differs, and only in the three edges and the reachability that follows; nothing else. Record in `measurements/corpus-local.md`.
- [X] T027 Push the branch.
  - Dispatch `quality-corpus.yml` (full) and `bench.yml`. Predicted: no band moves. The bench is unchanged unless the runner's `~/.m2` fed `maven-multi-module-medium` (research R4); compare with a local run of both binaries without a host repository.
  - Re-author any band that moves, with the measurement; replace only bench rows whose output changed.
  - Record in `measurements/nightly.md`.
- [X] T028 Gate, once: `./scripts/gate.sh --expect '>>> all pre-PR checks passed\.' --expect '^ +Summary \[ *[0-9.]+s\] [1-9][0-9]* tests? run: [1-9][0-9]* passed( \([0-9]+ slow\))?(, [0-9]+ skipped)?$' prepr -- ./scripts/pre-pr.sh`.
- [ ] T029 Commit (`Assisted-by: Claude:claude-opus-5-5`) and open the PR "Spec 1985: Maven resolution rules (#2099, #2100, #1776, #1235, #2028, #1777)". Its body gives the predictions and their verification, and "Closes" for each issue fixed. Dispatch `public-corpus.yml` with `regen_goldens`.
  - **Tell Mike the PR is not ready to land** until T032's final run.
- [ ] T030 Mutations, on the plan's decision points, while the regeneration runs (`specs/1985-maven-resolution-rules/measurements/mutations/`, spec 1984's runner).
  - Select tests with an `-E` filterset: `test(/spec1985/) | binary_id(waybill::maven_resolution_rules)`, plus each baseline suite T025 touched.
  - First run the filter alone, as a positive control. Revert each mutation with `cp`.
  - Record them in `measurements/mutations.md`, and add a test for any survivor.
- [ ] T031 Close-out (before the final run):
  - verify the regenerated goldens (predicted: maven-guice only) with a masked diff, and commit them;
  - re-verify each ticked task's claim against the diff, and each SC's evidence;
  - draft follow-ups for Mike: research R10 (an absent BOM offline leaves no record; the host JAR hash under the opt-in), and anything T020 found;
  - commit the close-out as the branch's last commit.
- [ ] T032 Dispatch the final read-only corpus run, and check its log's scanned commit against the branch head. No commits after it.

---

## Dependencies

- **Setup:** T001–T003 have no dependencies; T002 and T003 run in parallel.
- **Foundational:** T004 → T005, which blocks US1 (its version control needs purl edges) and US2.
- **US1:** T006 → T007 → T008 (one function, in order).
- **US2:** T009 can be written beside T006; T010 after T005.
- **US3:** T011 → T012 → T013 → T014.
- **US4:** after T012 and T014; T015 → T016 → T017.
- **US5 and US6:** depend only on Setup and can run beside US1–US4. T020 comes before T021–T022.
- **Polish:** after all stories, T023 → T032 in order (T023 may start earlier).

## Parallel example

```text
After T005:  T006–T008 (US1, the walk)     T009–T010 (US2, edges)
Any time:    T018–T019 (US5, project discovery)   T020 (US6 measurement)
```

## Implementation Strategy

- **MVP = Phase 2 + US1 + US2:** the graph says what Maven resolves. No test, provided or optional dependency of a dependency is listed, managed values apply, and edges go to the declared version. This fixes the corpus's 3 unreached components.
- **Then US3 and US4 together:** one decides what the host may contribute, the other what the network may. Both record it with C345.
- **Then US5 and US6:** small, independent, each with its own checkpoint.
- **One PR,** with the corpus regeneration predicted to change maven-guice only.
