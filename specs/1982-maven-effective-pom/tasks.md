# Tasks: A Maven dependency's version and scope are what the effective POM gives it (spec 1982)

**Input**: `specs/1982-maven-effective-pom/` (spec, plan, research R1–R5 and M1–M5, data-model, contracts, quickstart, measurements)
**Tests**: included. Each story's tests come first, and fail before its change.
**Loop** (plan "Iteration and verification"):
- **After each task:** `cargo nextest run -p waybill --no-fail-fast --color never --lib --test maven_effective_pom <touched test files>` plus `cargo clippy --workspace --all-targets`.
- **After each story:** one full `cargo nextest run --workspace --no-fail-fast --color never`, with nothing else building.
- **Before the PR:** `scripts/corpus-diff-local.sh`.
- **The gate:** once, at the end.

Revert any experiment with `cp` (new mtime), never `git checkout` or `cp -p`. All paths are repository-relative. `maven.rs` is `waybill-cli/src/scan_fs/package_db/maven.rs`.

## Format: `[ID] [P?] [Story] Description`

## Phase 1: Setup

- [X] T001 Build the "before" binary from main's code (`ce6aa7f`, the same readers as `743cc95`) and copy it to `<scratch>/m1982/waybill-base` with `cp`. Record its commit in `specs/1982-maven-effective-pom/measurements/before.md`. Run `measurements/scan.sh` (with `WAYBILL_BIN` set to it) over every `measurements/fixtures/*` directory, and save the output there as the "before" table. Scan powsybl-core (`<scratch>/m1981/trees/powsybl-core`) and guice (the corpus cache at `b0e1d0fa`) with it, offline, with a fresh `HOME`, and keep the three documents of each in `<scratch>/m1982/base/` for T016.
- [X] T002 [P] Create `waybill-cli/tests/maven_effective_pom.rs` and `waybill-cli/tests/fixtures/maven_effective_pom/`:
  - copy `measurements/fixtures/{chain,chain-explicit,chain-group-only,scope,scope-swapped,plugin,profile-mgmt,optional}` there;
  - add these, with synthetic `waybill-fixture-*` names:
    - `chain4/`: the `chain` tree with one more inheriting level between `mid` and the leaf;
    - `chain-external/`: the `chain` tree whose root has `<parent>` `org.waybill.fixture:waybill-fixture-external-parent:1.0`, absent from the tree, and whose leaf declares `org.waybill.fixture.ext:waybill-fixture-unmanaged` with no `<version>`;
    - `scope-chain/`: a managed `test` scope two in-tree parents above the declaring module;
    - `scope-bom/`: an in-tree BOM (`<packaging>pom`) imported with `<scope>import</scope>`, managing `waybill-fixture-testlib` with `test`, and a module declaring it without a scope;
    - `scope-own/`: a module declaring `waybill-fixture-testlib` with `<scope>compile</scope>` under a managed `test`;
    - `optional-merge/`: module `a` declares `waybill-fixture-shared` with `<optional>true</optional>`, module `b` plainly;
    - `profile-default/`: a profile with `<activation><activeByDefault>true</activeByDefault></activation>` holding a dependency, a managed version for a versionless project dependency, and a property used in a version;
    - `profile-mixed/`: a non-default profile holding a test-scoped dependency, and one also declared in `<dependencies>`;
    - `profile-parent/`: a parent POM whose active-by-default profile manages `waybill-fixture-ext` at a version, and a child module declaring it without one;
  - helpers: `scan(dir)` (offline, fresh `HOME`, all three formats, as `maven_declaring_files.rs` does for one); `components(cdx)` (recursive); `by_name`; `prop(c, key)`; `source_files(c)`; `lifecycle(c)`; `edges_from(cdx, purl)`.
- [X] T003 [P] Copy spec 1981's `measurements/check.py` to `specs/1982-maven-effective-pom/measurements/check.py`.
  - **Predictions** (research M4): in `maven-guice`'s three documents, `pkg:maven/com.google.truth/truth@1.1.3` loses test scope (CycloneDX `excluded`, `waybill:lifecycle-scope=test`, and the SPDX equivalents), and nothing else changes.
  - **Controls:** a scope change on another component, a removed component and an added edge, each of which must be reported.

## Phase 2: Foundational

None. Each story's types are its own (data-model): `missing_parent` is US1's, `managed_scopes` is US2's, and `PomDependency.profile` is US3's. US3's profile dependency relies on US2's C122 drop when it merges with a runtime declaration, so US2 comes before US3.

---

## Phase 3: User Story 1: a managed version is found through every in-tree parent (P1) 🎯 MVP

**Goal**: FR-001–FR-003. **Independent test**: the `chain`, `chain4` and `chain-external` fixtures.

- [X] T004 [US1] Tests (red first) in `waybill-cli/tests/maven_effective_pom.rs`:
  - **(a) `chain`:** exactly one `waybill-fixture-core` component, `@7.6.0-SNAPSHOT`, citing `waybill-fixture-core` and `waybill-fixture-mid/waybill-fixture-leaf/pom.xml`; no component ends `@unknown`; the same in SPDX 2.3 and SPDX 3.
  - **(b) `chain4`:** the same.
  - **(c) `chain-external`:**
    - `waybill-fixture-unmanaged@unknown`, design tier;
    - its C151 names `org.waybill.fixture:waybill-fixture-external-parent:1.0`, with the contract's text;
    - `waybill-fixture-core` still resolves through the in-tree part of the chain.
  - **(d) controls:** `chain-explicit` and `chain-group-only` give one `waybill-fixture-core@7.6.0-SNAPSHOT`, as on main.
  - **(e)** A unit test in `maven.rs`'s tests: `build_effective_pom` over a `PomStore` holding a root (managing `x` at `1.0`), a middle POM that omits its `<groupId>`, and a leaf. The leaf's `resolve_dep_version` for `x` is `1.0` once the middle POM is stored under `effective_self_coord`. With the root absent, `missing_parent` is the root's coordinates.
- [X] T005 [US1] In `maven.rs`, the in-tree store loop (`:3557`): register each POM under `effective_self_coord(&doc)` instead of `doc.self_coord`, keeping `or_insert_with` (first registered wins, research R1). Update the comment above the loop: it says children that inherit their coordinates "do not need" a key; they do when they are parents. T004 (a), (b), (d) and (e)'s first half pass.
- [X] T006 [US1] In `maven.rs`:
  - `EffectivePom.missing_parent: Option<(String, String, String)>`. `build_effective_pom` sets it to the parent's coordinates when `fetch_pom_bytes` finds nothing, and otherwise inherits the parent's own `missing_parent`;
  - `pom_dep_to_entry`'s design-tier branch writes C151 `no <version> in pom.xml; managed versions beyond <g>:<a>:<v> are unknown (the parent POM is neither in the scan root nor in the local repository)` when it is set, and the existing text otherwise (contracts/maven-effective-pom.md).

  T004 passes. **Story checkpoint:** full nextest.

---

## Phase 4: User Story 2: a dependency's scope is the effective POM's, whatever order the files are read in (P1)

**Goal**: FR-004–FR-006. **Independent test**: the `scope` and `scope-swapped` fixtures.

- [X] T007 [US2] Tests (red first) in `waybill-cli/tests/maven_effective_pom.rs`:
  - **(a) `scope`:** `waybill-fixture-testlib` is CycloneDX `excluded` with `waybill:lifecycle-scope=test`; `waybill-fixture-shared` has no scope (runtime) and cites both modules' `pom.xml`.
  - **(b) `scope-swapped`:** `waybill-fixture-shared` is runtime.
  - **(c) `scope-chain` and `scope-bom`:** the declaration is test.
  - **(d) `scope-own`:** runtime; its own `compile` wins.
  - **(e) `optional-merge`:** runtime, with no `waybill:optional-derivation`.
  - **(f)** In `waybill-cli/tests/maven_declaring_files.rs`, assert that `waybill-fixture-ext` is runtime (research M5).
  - **(g)** Unit tests in `maven.rs`:
    - `managed_scopes`: a child's managed scope beats its parent's;
    - a managed entry with `<scope>` and no `<version>` records its scope;
    - an `import` entry never appears;
    - a scope from an imported BOM appears.
- [X] T008 [US2] In `maven.rs`, `EffectivePom.managed_scopes: HashMap<(String, String), String>`, filled in `build_effective_pom`: own entries (key `resolved_dep_coord`, falling back to the raw coordinate, as versions do), then the parent chain (`entry().or_insert`), then imported BOMs. A scope is recorded whether or not the entry has a version (`:1365` skips versionless entries for versions only). `import` is skipped (R2). T007 (g) passes.
- [X] T009 [US2] In `maven.rs`, add a helper returning a declaration's effective scope: its own `<scope>`, else `managed_scopes` under its expanded coordinate. Use it:
  - in `pom_dep_to_entry`: the `include_dev` test filter (`:2655`) and `lifecycle_scope_from_maven` (`:2708`);
  - in the source-tree loop's filter (`:3616`).

  Leave `bfs_transitive_poms` (`:2908`, `:2987`) on declared scopes (transitive scope is out of scope). T007 (a), (c) and (d) pass.
- [X] T010 [US2] In `maven.rs`'s direct-entry loop (`:3702`), when the purl is already emitted:
  - set `existing.lifecycle_scope = merge_lifecycle_scope(existing.lifecycle_scope, entry.lifecycle_scope)` (`crate::resolve::deduplicator`);
  - remove `waybill:optional-derivation` from `existing.extra_annotations` unless the merged scope is `Optional`;
  - keep `cite_source_paths`;
  - replace the #2086 comment that explains why scope was not merged.

  T007 passes. **Story checkpoint:** full nextest.
  - **Refined at T016** (spec, implement session): optional ranks just below runtime in this merge; fixture `optional-test-merge`, test `us2_an_optional_declaration_outranks_a_test_one`.

---

## Phase 5: User Story 3: only the project's own dependencies are its dependencies (P2)

**Goal**: FR-007–FR-010. **Independent test**: the `plugin` and `profile-mgmt` fixtures.

- [X] T011 [US3] Tests (red first) in `waybill-cli/tests/maven_effective_pom.rs`:
  - **(a) `plugin`:**
    - `waybill-fixture-runtime` is unchanged;
    - `waybill-fixture-plugin-dep` and `waybill-fixture-managed-plugin-dep` are absent, with no edge from the app;
    - `waybill-fixture-profile-dep` is CycloneDX `excluded`, `waybill:lifecycle-scope=optional`, C122 `maven-profile`, cites `pom.xml`, and keeps its edge from the app;
    - the same in SPDX 2.3 and SPDX 3.
  - **(b) `profile-mgmt`:** `waybill-fixture-managed@unknown`, design.
  - **(c) `profile-default`:** the profile's dependency is runtime, the managed version applies, and the property expands.
  - **(d) `profile-mixed`:** the test-scoped profile dependency is test, with no C122; the dependency also in `<dependencies>` is runtime, with no C122.
  - **(e)** Unit tests on `parse_pom_xml`:
    - plugin dependencies under `<build><plugins>`, `<build><pluginManagement>` and a profile's `<build>` are in neither `dependencies` nor `dependency_management`;
    - a non-default profile's dependencies carry its id;
    - an `activeByDefault` profile's dependencies, managed entries and properties are folded in, and a profile property overrides a project property of the same name;
    - a non-default profile's `<dependencyManagement>` and `<properties>` are dropped.
  - **(f)** A unit test, beside the existing BFS tests (`bfs_resolution_uses_host_parent_pom_but_doesnt_emit_it`): an upstream POM in the in-memory cache with a non-default-profile dependency is not walked, and that dependency gets no edge.
  - **(g) `profile-parent`:** the child's dependency takes the version managed by the parent's active-by-default profile.
- [X] T012 [US3] In `maven.rs`, `PomDependency.profile: Option<String>` (default `None`; update every constructor, tests included), and `parse_pom_xml` routing (R4):
  - track the current profile's id, its `activeByDefault`, and its pending dependencies, managed entries and properties;
  - on closing a `<dependency>`: under a `plugin` element, drop it; under a `profile`, route it to the profile's lists (managed when inside its `dependencyManagement`); otherwise as today;
  - read `profile/properties/<key>` into the profile;
  - on closing a `<profile>`: fold it in if active by default (its properties override the project's), else append its dependencies with `profile = Some(id)` and drop the rest.

  `maven_sidecar.rs` shares the parser, so check its tests. T011 (e) passes.
- [X] T013 [US3] In `maven.rs`'s `pom_dep_to_entry`, treat `dep.profile.is_some()` as `optional = true` in the scope matrix. When that yields `Optional`, write C122 `maven-profile`, not `maven-optional-element` (R5). T011 (a)–(d) and (g) pass.
- [X] T014 [US3] In `maven.rs`, `bfs_transitive_poms` and its edge collection (`:2908`, `:2987`), and the JAR scan's edges from an embedded POM, skip dependencies with `profile.is_some()` (R4). T011 (f) passes. **Story checkpoint:** full nextest.

---

## Phase 6: Polish, verification and the PR

- [X] T015 [P] Docs:
  - `docs/reference/sbom-format-mapping.md`: add `maven-profile` to row C122's value list, with its meaning;
  - `CHANGELOG.md`: one entry for the three issues;
  - `docs/ecosystems.md`: the Maven row or notes. Managed versions come from the whole in-tree parent chain, a scope from the effective POM, and plugin and profile dependencies follow FR-007–FR-010;
  - spec 1982's note at the top of `docs/development/spec-notes.md`'s "Recent Changes".
- [X] T016 Real trees (quickstart, SC-004): rescan powsybl-core and guice with the head binary and compare with T001's base documents. Record in `specs/1982-maven-effective-pom/measurements/real-trees.md`:
  - powsybl-core's `@unknown` count, with each remaining one named and its cause (predicted 7, managed outside the tree);
  - whether any `com.powsybl` module still appears twice (predicted none);
  - the `excluded` `com.powsybl` names (predicted 10 of 19 become runtime, each with its compile declaration);
  - the four test libraries (predicted to stay `excluded`);
  - guice's `truth`, `junit` and `truth-java8-extension`.

  Any tree that misses a prediction is a finding, recorded before the PR, not a silent pass.
- [X] T017 Run `scripts/corpus-diff-local.sh`. Every difference must match research M4: only `maven-guice`, `truth`'s scope. Verify with `check.py` and its controls, and record the result in `measurements/corpus-local.md`.
- [X] T018 Dispatch `quality-corpus.yml` on the branch, and confirm `maven-guice`'s band. Scan the bench fixture `maven-multi-module-medium` (`~/.cache/waybill/fixtures/891f6342…/benchmark/*/maven-multi-module-medium`) with the base and head binaries, in the bench's default mode (`--offline`, CycloneDX only), and compare output bytes and component count against `docs/perf/baseline.json`. Re-author any band or baseline number that moves, with the measurement, in this PR. Record it in `measurements/nightly.md`.
- [X] T019 Gate, once: `./scripts/gate.sh --expect '>>> all pre-PR checks passed\.' --expect '^ +Summary \[ *[0-9.]+s\] [1-9][0-9]* tests? run: [1-9][0-9]* passed( \([0-9]+ slow\))?(, [0-9]+ skipped)?$' prepr -- ./scripts/pre-pr.sh`.
- [ ] T020 Commit (`Assisted-by: Claude:claude-opus-5-5`), push, and open the PR "Spec 1982: Maven effective POM (#2087, #2095, #2088)". Its body gives the predictions and their verification, and "Closes #2087, #2095, #2088". Dispatch `public-corpus.yml` with `regen_goldens`.
  - **Tell Mike the PR is not ready to land** until T022's final run. #2084 landed before its regen and mutations finished, and needed a second PR.
- [ ] T021 Mutations, on the plan's decision points, while the regen runs (never building during a suite). Revert each with `cp`, then `touch`. Record them in `measurements/mutations.md`.
- [ ] T022 Verify the regenerated goldens with `check.py`, then commit them with the mutation and measurement records (`measurements/goldens.md`). Dispatch the final read-only corpus run, and check its log's checkout SHA against the branch head. No commits after it.
- [ ] T023 Close-out:
  - re-verify each ticked task's claim against the diff, not the tick, and each SC's evidence;
  - draft follow-ups for Mike to approve before filing:
    - the deduplicator keeps C122 when a merge makes a component runtime (`deduplicator.rs:479`);
    - managed scope for transitive dependencies from the local repository;
    - the Maven reader's existing host local-repository read (A7), against the scan-root rule.

---

## Dependencies

- **Phase 1** → the stories. Phase 2 is empty.
- **US1** (T004–T006) is independent.
- **US2** (T007–T010) is independent of US1. Its powsybl-core effect is larger after US1, since the `@unknown` copies merge into modules.
- **US3** (T011–T014) after US2: T013's profile scope relies on T010's C122 drop when a profile dependency merges with a runtime declaration (T011 (d)).
- **All three edit `maven.rs`.** Tasks in it run one at a time. Tests in `maven_effective_pom.rs` are added per story, in story order.
- **Phase 6** follows all stories:
  - T016–T018 can run in any order, but not during a suite;
  - T019 comes before T020;
  - T021 follows the PR;
  - T022 follows T021;
  - T023 comes last.

## Parallel opportunities

- T002 and T003 (different files).
- T015 beside T016–T018.
- Within a story, the fixture writing in its test task can proceed beside reading the code it targets. The `maven.rs` edits themselves are sequential.

## Implementation strategy

- **MVP = US1:** the stray `@unknown` copies are a false count on every reactor with a group-inheriting parent (82 of powsybl-core's 89 `@unknown`).
- **Then US2:** scope wrong in both directions, and order-dependent.
- **Then US3:** plugin and profile dependencies. Their reach on measured trees is nil (research M2), so fixtures carry the proof.

All three land in one PR, with one corpus regeneration.
