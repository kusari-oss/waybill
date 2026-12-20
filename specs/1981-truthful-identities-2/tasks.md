# Tasks: A component's identity is what its input resolves (spec 1981)

**Input**: `specs/1981-truthful-identities-2/` (spec, plan, research R1–R8 and M1–M8, data-model, contracts, quickstart, measurements)
**Tests**: included; each story's tests come first and fail before its change.
**Loop** (plan "Iteration and verification"):
- **After each task:** `cargo nextest run -p waybill --no-fail-fast --color never --lib --test truthful_identities_2 <touched test files>` plus `cargo clippy --workspace --all-targets`.
- **After each story:** one full `cargo nextest run --workspace --no-fail-fast --color never`, with nothing else building.
- **Before the PR:** `scripts/corpus-diff-local.sh`.
- **The gate:** once, at the end.

Revert any experiment with `cp`, never `git checkout`.

## Format: `[ID] [P?] [Story] Description`

## Phase 1: Setup

- [X] T001 Build the "before" binary from main's code (`37f369e`) into `<scratch>/m1981/waybill-base`, and record its commit in `specs/1981-truthful-identities-2/measurements/before.md`. Run `measurements/scan.sh` (with `WAYBILL_BIN` set to it) over every `measurements/fixtures/*` directory, and save the output there as the "before" table.
- [X] T002 [P] Create `waybill-cli/tests/truthful_identities_2.rs` and `waybill-cli/tests/fixtures/truthful_identities_2/`:
  - copy `measurements/fixtures/{maven,maven-dedup,vcpkg,conan,gradle,pants,uvgit}` there;
  - add `conan-nolock/` (the recipe alone), `conan-lockonly/` (the lock alone) and `conan-v04/` (the recipe plus a Conan 1 lock: `{"version": "0.4", "graph_lock": {"nodes": {}}}`);
  - helpers: `scan(dir)` (offline, fresh `HOME`, all three formats); `components(cdx)`; `by_purl_prefix`; `prop(c, key)`; `source_files(c)`; `doc_prop(cdx, key)`; `unnamed(cdx)` (C341 records).
- [X] T003 [P] Copy spec 1978's `measurements/check.py` to `specs/1981-truthful-identities-2/measurements/check.py`, with predictions from research R8 (public `pants-example-django`, `haskell-language-server`) and controls (a removed component elsewhere, a changed purl elsewhere, a changed reason elsewhere), each of which must be reported.

## Phase 2: Foundational (blocks every story)

### Tests (fail before T006–T008)

- [X] T004 [P] In `waybill-cli/src/resolve/deduplicator.rs` tests:
  - two `ResolvedComponent`s, `pkg:maven/org.waybill.fixture.alpha/waybill-fixture-common@2.0.0` and `…beta/…@2.0.0`, give 2 after `deduplicate`;
  - two with the same purl still give 1.

  In `resolve/reconciler.rs` tests: a design-tier `pkg:maven/a/x` and a source-tier `pkg:maven/b/x@1` in one directory are not reconciled.
- [X] T005 [P] In `waybill-cli/src/generate/graph_completeness/reason_codes.rs` tests: `DeclarationsUnread { counts: [("gradle",3),("maven",1)] }` renders exactly `declarations-unread: 3 gradle, 1 maven`. In `graph_completeness/mod.rs` tests: a non-empty component set with `unread_declarations = [("gradle", 2)]` gives `partial` with that reason; an empty set gives `unknown`.

### Implementation

- [X] T006 Add `component.purl.namespace()` to the dedup key (`deduplicator.rs:241`) and to `MatchKey` (`reconciler.rs:326`) (R2). T004 passes.
- [X] T007 Add the reason code (R6, contracts/unread-declarations.md):
  - `ReasonCode::DeclarationsUnread` and its rendering in `reason_codes.rs`;
  - an `unread_declarations: &[(&str, usize)]` parameter on `compute_graph_completeness` and `for_document`, pushed after `ManifestUnread`, and used in the empty-set path as `manifest-unread` is;
  - in `generate/cyclonedx/compositions.rs`: `inventory_signal` classifies it (incomplete inventory for those ecosystems), and `degraded_ecosystems` lists it;
  - pass `&[]` at `orphan_reason.rs`.

  T005 passes; the workspace compiles.
- [X] T008 Add the C341 reasons and the count (R6):
  - new `UnnamedReason` values `maven-placeholder-unresolved`, `gradle-notation-unread` and `conan-lock-unsupported` in `waybill-cli/src/scan_fs/package_db/identity_records.rs`;
  - a function counting `UNNAMED_DECLARATIONS_DOC` records per ecosystem, for these and `gradle-variable-unresolved`;
  - call it at the three emitter sites (`cyclonedx/builder.rs:761`, `spdx/document.rs:692`, `spdx/v3_document.rs:676`) and pass the result as `unread_declarations`;
  - add the corpus invariant branch in `waybill-cli/tests/corpus_harness_195/invariants/checks/compositions_honesty.rs` (`inventory_reasons`), with a self-test in `tests/corpus_harness_self_tests/…/compositions_honesty/tests.rs`.

**Checkpoint**: subset plus clippy, then one full nextest run (the dedup key touches every ecosystem).

---

## Phase 3: User Story 1 — a Maven coordinate is never a placeholder (P1) 🎯 MVP

**Goal**: FR-001–FR-003a. **Independent test**: the `maven` and `maven-dedup` fixtures.

- [X] T009 [US1] Tests in `truthful_identities_2.rs`:
  - **(a)** `maven`: `pkg:maven/org.waybill.fixture/waybill-fixture-core@1.4.0-SNAPSHOT`, one component, role `main-module`, no purl containing `${`;
  - **(b)** `maven-dedup`: both alpha and beta present;
  - **(c)** a new fixture `maven-unresolvable/` (a dependency group `${outside.group}`, defined nowhere in the tree): no component for it; C341 holds `{reason: "maven-placeholder-unresolved"}`; C105 has `declarations-unread: 1 maven`; C104 is `partial`;
  - **(d)** unit test in `maven.rs`: `${project.artifactId}` and a `<properties>` group expand in a dependency.

  Unit test in `waybill-cli/src/enrich/request_key.rs`: a name or namespace containing `${` gives `None`.
- [X] T010 [US1] `maven.rs` (R1):
  - in `pom_dep_to_entry`, resolve `group_id` and `artifact_id` with `resolve_maven_property` and use the resolved values for the purl, the M2 probe and the name;
  - make `resolve_with_properties` fall back to `parent_coord` for `project.groupId`;
  - key `build_effective_pom`'s managed map on resolved group and artifact;
  - resolve the main module's `depends` (4417) and the JAR-embedded keys (3697);
  - a coordinate still holding `${` → no entry, push `UnnamedDeclaration { file, declaration: "<g>:<a>", reason: MavenPlaceholderUnresolved }`, `warn!` with the file;
  - apply the same guard to `pom.properties` group and artifact (1509–1539);
  - attach the records through `finalize`'s `CatalogOutput::with_fact(&UNNAMED_DECLARATIONS, …)`.
- [X] T011 [US1] `waybill-cli/src/enrich/request_key.rs`: refuse a name or namespace containing `${`. T009 passes. Story checkpoint: full nextest.

## Phase 4: User Story 2 — a conan lock gives the versions it pins (P1)

**Goal**: FR-004–FR-008, FR-004a. **Independent test**: `conan`, `conan-nolock`, `conan-v04`.

- [X] T012 [US2] Tests:
  - **(a)** `conan`:
    - `pkg:conan/waybill-fixture-ranged@1.3.1` with `rrev` = `1111…`;
    - `waybill-fixture-transitive@0.2.0` present;
    - `waybill-fixture-direct` cites `conan.lock` and `conanfile.txt`;
    - `waybill-fixture-tool` has build scope;
    - no purl contains `[`;
    - C104 not degraded by conan.
  - **(b)** `conan-nolock`:
    - ranged is versionless, design tier, with `waybill:requirement-ranges` = `[>=1.2 <2]`;
    - every conan component is design tier;
    - C105 contains `transitive-edges-unresolvable: conan`.
  - **(c)** `conan-v04`: the recipe read alone, as (b); C341 holds `conan-lock-unsupported`; C105 has `declarations-unread: 1 conan`.
  - **(d)** unit: `user`/`channel` from `x/1.0@acme/stable#abcd%1.0` become qualifiers; the timestamp is dropped.
  - **(e)** `conan-lockonly/` (the `conan` fixture's lock, no recipe): every lock entry is emitted at its locked version, source tier, citing `conan.lock` (A5).
- [X] T013 [US2] `conan.rs` (R4):
  - add `**/conan.lock` to `registration()`, and route both kinds per directory in `finalize`;
  - parse lock `0.5` (`requires`, `build_requires`, `python_requires`) into source-tier entries built with `Purl::from_parts("conan", name, Some(ver), &[("rrev", …), ("user", …), ("channel", …)])`;
  - merge recipe entries the lock names (lock wins; recipe in `extra_source_paths`); keep and log recipe entries the lock lacks;
  - without a lock: design tier, a range token versionless with `requirement_ranges`;
  - a lock of another version: `warn!`, a C341 record, and read the recipe alone.
- [X] T014 [US2] Update `waybill-cli/tests/scan_conan.rs` and `scan_vcpkg_conan_cross.rs` expectations that assert source tier for lockless recipes, each change cited to FR-007. T012 passes. Story checkpoint: full nextest.

## Phase 5: User Story 3 — a vcpkg floor is a requirement (P2)

**Goal**: FR-009. **Independent test**: `vcpkg`.

- [X] T015 [US3] Tests:
  - `vcpkg`: zlib is `pkg:vcpkg/waybill-fixture-zlib` (versionless), design, ranges `>=1.3`; png is `@1.6.43`.
  - Rename the unit test `detailed_dependency_with_version_ge_emits_version` (`vcpkg.rs:518`) to `…_is_versionless_with_floor_range` and assert the new shape.
  - An overlay-port dependency keeps the port's version (spec 1979's test still passes).
- [X] T016 [US3] `vcpkg.rs` (R3): in `read_manifest_with`, a `version_ge` with no override → empty version, `requirement_ranges = [">=<floor>"]`, `sbom_tier = Design` in `build_entry`. T015 passes. Story checkpoint.

## Phase 6: User Story 4 — a Pants requirement and its lock entry are one component (P2)

**Goal**: FR-010–FR-012, FR-011a. **Independent test**: `pants`, `uvgit`.

- [X] T017 [US4] Tests:
  - **(a)** `pants`: exactly 2 Python components; `pkg:pypi/waybill-fixture-ranged@1.2.0` and `pkg:pypi/waybill-fixture-gitpkg@0.4.0` with qualifier `vcs_url` = the artifact URL; each cites `requirements.txt` and `3rdparty/python-default.lock`.
  - **(b)** `uvgit`: the git package once, as `pkg:pypi/…@0.4.0?vcs_url=…`.
  - **(c)** a fixture `pants-two-resolves/`, where two resolves both list `waybill-fixture-ranged` as a direct requirement at different versions: the requirement is not merged into either, and both locked components are present.
  - **(d)** a requirement no lock pins: its reason reads `no version specifier in requirements.txt, and no lockfile in the scan pins it`.
  - **(e)** the merged component carries `waybill:source-type` once.
- [X] T018 [P] [US4] `pants/lockfile.rs` (R7): `ArtifactSourceType::Git` builds `pkg:pypi/<normalised>@<ver>` with qualifier `vcs_url` = the artifact URL, keeping the source annotations; update the doc comment at 147.
- [X] T019 [P] [US4] `pip/uv_lock.rs` (R7): `UvSourceShape::Git` builds `pkg:pypi/<normalised>@<ver>?vcs_url=git+<url>@<rev>`; the `purl_of` edge map uses the same function.
- [X] T020 [US4] `resolve/reconciler.rs` (R7):
  - for `pypi`, match on the normalised name;
  - accept either the same directory, or a source entry that is a direct requirement of exactly one Pants resolve anchor (anchor components' `depends`);
  - skip a name direct in more than one resolve, and log it;
  - for `pypi`, add the design entry's source files to the survivor's evidence.
- [X] T021 [US4] `pip/requirements_txt.rs`: the corrected reason string (FR-012). Update `tests/unresolved_reason_universal.rs` and `specs/236-unresolved-reason/contracts/per-reader-strings.md:16`.
- [X] T022 [US4] Update `tests/pants_pex_reader.rs` (`non_pypi_entries_emit_pkg_generic_with_source_annotations`), `tests/pants_private_index_pypi.rs` (`git_and_local_sources_stay_generic`, renamed so a local source stays generic and a git one is pypi), and `tests/scan_uv_lock_m674.rs` (`multi_source_variants_emit_correctly`). Regenerate `tests/fixtures/declared_url_credentials/ctl-golden/*` and `tests/fixtures/wildcard_pins_note_os/pins.*` and `cataloger_documents/pip.json` with their documented update variables, diffing each and matching R8. T017 passes. Story checkpoint.

## Phase 7: User Story 5 — a Gradle `ext` map declaration is read, or recorded (P3)

**Goal**: FR-013, FR-014 (Gradle). **Independent test**: `gradle`, plus an unread-notation fixture.

- [X] T023 [US5] Tests:
  - **(a)** `gradle`: 4 Maven components, `waybill-fixture-web@3.2.1`, `-test` and `-assert` with test scope;
  - **(b)** `gradle-unread/` (`implementation 'com.example:x:' + rootProject.v`, `implementation project(':svc')`, `implementation files('a.jar')`):
    - exactly one C341 `gradle-notation-unread` record, whose declaration text is the concatenation;
    - C105 `declarations-unread: 1 gradle`;
    - the log names `--gradle-resolve`;
  - **(c)** `implementation("org.waybill.fixture:waybill-fixture-paren:1.0")` is read;
  - **(d)** unit tests in `variables.rs`: map literal parsing (single and double quotes, `$` in values, multi-line, trailing comma); `name.k` and `name['k']` lookups; a subproject map shadowing the root's.
- [X] T024 [US5] `gradle/variables.rs` (R5): parse map literals inside `ext { }` into `name.k` definitions, and resolve `name.k` and `name['k']` references through the layers.
- [X] T025 [US5] `gradle/static_parser.rs` (R5):
  - match `config(...)` and `config` followed by a comma list;
  - per argument: a quoted coordinate, or a map reference resolved to its string, then the existing split-and-expand path;
  - `project(`, `files(`, `fileTree(`, `platform(`, `enforcedPlatform(` are ignored;
  - anything else becomes `UnnamedDeclaration { reason: GradleNotationUnread }`, with a `warn!` giving file:line, and one log line naming `--gradle-resolve`.

  T023 passes. Story checkpoint: full nextest.

## Phase 8: Polish, verification and the PR

- [X] T026 [P] Docs:
  - `docs/reference/sbom-format-mapping.md`: the C105 row (new code, its template) and the C341 row (three reason values);
  - `docs/reference/reading-a-mikebom-sbom.md`: the reason and the pypi git identity;
  - `CHANGELOG.md`, following the `project-discovery-scope` precedent;
  - `docs/ecosystems.md`: conan reads `conan.lock` (0.5), and the vcpkg floor rule;
  - spec 1981's note at the top of `docs/development/spec-notes.md`.
- [X] T027 Run `scripts/corpus-diff-local.sh`. Every difference must match R8. Explain any `image-postgres16` (dedup key) difference individually, in `measurements/corpus-local.md`.
- [X] T028 Dispatch `quality-corpus.yml` on the branch. Record the `python-pytorch` `declarations-unread` count and the `pants-backend-ai` merges. Re-author any band in `xtask/corpus/quality-corpus.toml` that moves, with the measurement.
- [X] T029 Real trees (quickstart), with the base and head binaries, recorded in `measurements/real-trees.md` (SC-005). Each "after" target:
  - **powsybl-core:** 0 purls containing `${`, and, in an online run, 0 deps.dev lookups naming `${`;
  - **operatorfabric-core:** read Maven declarations plus `declarations-unread` gradle equal the dependency declarations counted in its `build.gradle` files by hand;
  - **example-django and st2:** 0 names emitted both versioned and unversioned within one resolve, except names direct in two or more resolves, each listed;
  - **`conan-project-medium`:** every lock entry (35 + 3) present at its locked version, with `conan.lock` cited.

  Any tree that misses its target is a finding recorded before the PR, not a silent pass.
- [X] T030 Gate, once: `./scripts/gate.sh --expect '>>> all pre-PR checks passed\.' --expect '^ +Summary \[ *[0-9.]+s\] [1-9][0-9]* tests? run: [1-9][0-9]* passed( \([0-9]+ slow\))?(, [0-9]+ skipped)?$' prepr -- ./scripts/pre-pr.sh`.
- [X] T031 Commit (`Assisted-by: Claude:claude-opus-5-5`), push, and open the PR "Spec 1981: truthful identities II". Its body: the predictions and their verification, the folded-in dedup fix, the follow-ups, and "Closes #2070, #2079, #2047, #2072, #2069". Dispatch `public-corpus.yml` with `regen_goldens`, verify the regenerated goldens with `check.py`, then the final read-only corpus run. No commits after it.
  - **Done as:** #2084 opened at `b1f118403` and was landed there (merge `be28cfd`); the regen run (50563797802) and the mutation round finished after, so the 9 goldens, the 5 tests and the records follow in a second PR (`measurements/goldens.md`).
- [X] T032 Mutations after the PR opens (plan list), each reverted with `cp`. Record them in `measurements/mutations.md`.
- [ ] T033 Close-out: re-verify each ticked task's claim against the diff, and each SC's evidence. Draft the follow-up issues (the Maven `@unknown` sibling, plugin and profile dependencies, composer/dart ranges in purls, `conanfile.py` list ranges, Kotlin DSL unread declarations, pip C341 reasons and completeness) for Mike to approve before filing.

---

## Dependencies

- **Phase 1** → **Phase 2** → the stories.
- **US1, US2 and US5** need T007–T008 (the count channel).
- **US4** needs T006 (the reconciler key).
- **US3** needs nothing beyond Phase 2.
- **Order:** the stories touch disjoint readers. `reconciler.rs` is shared by T006 and T020, so those run in that order.
- **Phase 8** follows all stories. T031's regen comes after T030's gate; T032 follows the PR.

## Parallel opportunities

- T002 and T003.
- T004 and T005.
- T018 and T019 (different readers).
- US3 can run beside US1 or US2 (different files).
- T026 beside T027–T029.

## Implementation strategy

- **MVP = Phase 2 + US1:** placeholder purls and cross-group merges are the widest false identities.
- **Then US2** (conan: false identity and missing packages), **US3**, **US4** (doubling and git identity), **US5** (silent Gradle gaps).

All five land in one PR, with one corpus regeneration.
