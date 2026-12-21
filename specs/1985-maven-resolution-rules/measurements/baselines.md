# Baselines: predictions and their checks (spec 1985)

## T003: the census (base `2bf8432`)

`census.sh` scans the 33 committed fixture trees that hold a `pom.xml`. Each is the topmost `pom.xml` directory, scanned offline with an empty `HOME`. Together they hold 107 Maven package URLs. None holds a `pkg:generic` JAR, and one holds spec 1982's C151 text (`neither in the scan root nor in the local repository`). `census-diff.py` compares a base run with a head run, tree by tree: Maven components, Maven edges, `pkg:generic` JARs, and C151 texts.

Predicted to change, before any code:
- **spec 1982's C151 text (FR-013):** that tree, and `tests/maven_effective_pom.rs`, which asserts the text;
- **edges by package URL (R3):** the public corpus's maven-guice golden (3 edges redirected); any committed document where a Maven name key reached another version (the census diff at T005 lists them);
- **the JAR claim (R8):** `os_readers_on_trait/maven-unowned` loses `pkg:generic/waybill-fixture-free.jar`;
- **the walk (R1, R2):** only trees with a repository inside them, which `scan_maven.rs` and `cdx_regression.rs` write in code; the full suite finds them.

`check.py` (BASE `2bf84329e`, MASK empty until a checkpoint finds a baseline) runs 6 controls, all reported.

## T005 checkpoint: Maven `depends` by package URL

- **Census** (`census-diff.py`, base against head over the 33 committed trees): 0 trees differ.
- **Full suite:** 11,821 tests passed, 63 skipped; no committed baseline changed.
- **Unit tests updated for the intended change** (an artifactId edge becomes a package URL): `bfs_walks_three_deep_chain`, `bfs_cache_miss_stops_branch_gracefully`, `bfs_parent_pom_consulted_for_resolution_doesnt_emit_without_jar`, `bfs_resolution_uses_host_parent_pom_but_doesnt_emit_it`, `jar_scan_builds_edges_from_disk_observed_coord_index`, `jar_scan_uses_on_disk_version_even_when_pom_xml_declares_different`, `spec1982_jar_edges_skip_a_profile_dependency`. `bfs_handles_placeholder_groups_by_skipping` now asserts no edge (see spec, implement session).
- **Probe, head:**
  - `tversion` (#1235): `demo` → `core@5.1.0`, completeness `complete` (base: `core@7.0.0`, `partial`);
  - `t2028` (#2028): both `junit` reached, `complete` (base: `partial`);
  - `t2099vn` (A8): `lib` → `transitive@1.0.0` (base: `@2.0.0`);
  - `tcollide` unchanged.

## US1 checkpoint (T006–T008)

- **Census:** 0 of 33 trees differ. Full suite: 11,826 passed, 63 skipped; no committed baseline changed.
- **Unit test restated for the intended change:** `bfs_test_scope_filter_prunes_transitive_tree` no longer expects a test-scope dependency to be walked under `include_dev`; the walk's `include_dev` parameter became the project's management (R2).
- **Real junit 4.13.2 (`realjar-probe.sh`), head:** `hamcrest-library@1.3` is gone and `hamcrest-core@1.3` stays. The `pkg:generic/junit-4.13.2.jar` duplicate remains until US6.

## US2 checkpoint (T009–T010)

- **No product code since US1's full run;** the suite (9 tests) passes, and clippy is clean.
- **`demo-outside-reactor`,** main against head: `demo` → `core@7.0.1-SNAPSHOT` on main, `core@5.1.0` on head; `api` (`${project.version}`) → `core@7.0.1-SNAPSHOT` on main, `core@7.0.0` on head; `extra` → `core@7.0.1-SNAPSHOT` on both. On main the last `core` written takes every edge.
- **maven-guice** (quality-corpus checkout, the harness's flags):
  - components 48 → 48, edges 62 → 62;
  - unreached Maven components 3 → 0;
  - `orphaned-components-detected` 5 → 2;
  - the three edges change from `guice@7.0.0`, `guice-testlib@7.0.0` and `guice-servlet@7.0.0` to `guice@5.1.0`, `guice-testlib@5.1.0` and `guice-servlet@7.0.1-SNAPSHOT`, as predicted (research R9).
- **A fixture bug, fixed:** `api` and `extra` were first written with `${{project.version}}` (a Python f-string's escaped brace), which no binary resolves.

## US3 checkpoint (T011–T014)

- **Census:** 1 of 33 trees differs, as predicted (T003): `maven_effective_pom/chain-external`'s C151 now reads `… (the parent POM is not in the scan root; deps.dev was not asked)` (FR-013). Nothing else.
- **Full suite:** 11,830 of 11,832 passed. The 2 failures were `s1955` catalogue checks that every `waybill:` key is listed. `waybill:management-source` is now in `waybill-common/src/types/annotation_keys.rs`, and both pass. Clippy's 4 `map_entry` warnings were fixed with the entry API. The remaining dead-code warnings (`DepsDev`, `Unknown`, `Failed`) are constructed in US4.
- **Byte-compared baselines:** none changed (`check.py`: 0 changed files). The C151 change reaches `tests/maven_effective_pom.rs`, which asserts the text and was updated.
- **The documents without the opt-in:** equal to an empty-`HOME` scan except the CycloneDX `serialNumber`, a fresh UUID per run. The test ignores it.
- **C345:** the mapping row (KEEP-PARITY-BRIDGE), the extractors in all three formats, and the key catalogue. Its value gained `decided` (`version`, `scope`); the contract is updated.

## US4 checkpoint (T015–T017)

- **Census:** 1 of 33 trees differs, the same C151 text as at US3. Offline, the census asks deps.dev nothing.
- **Full suite:** 11,842 passed, 63 skipped. Clippy is clean, with no warnings left.
- **The lookup:** `maven_requirements.rs` (4 unit tests over a trimmed copy of the measured 4.0.10 answer). Six integration tests against a wiremock deps.dev, with every proxy pointed at a closed port and the stub exempt through `NO_PROXY`:
  - one request per distinct parent;
  - none offline or with `--no-deps-dev`;
  - one with the graph and licence switches;
  - 404 and 500 named in C151, and one warning for 500;
  - the first failure stops further lookups;
  - none for a parent in the tree or the opted-in host repository;
  - an absent BOM resolved.

## US5 checkpoint (T018–T019)

- **Census:** unchanged (1 tree, the C151 text); the census does not use `root-only`.
- **Full suite:** 11,844 of 11,845 passed. The one failure was `every_builtin_declaration_is_listed_and_serialises`, which lists every declared fact; `maven-root-module-dirs` is now listed, and the 13 facts tests pass.
- **An undeclared fact discards a cataloger's whole output:** the first run of the new fact, before its id was declared, emptied the Maven reader's output (0 components; root-only then fell back to full scope). Declaring the id fixed it.

## US6 checkpoint (T020–T022)

- **Full suite:** 11,847 passed, 63 skipped, after the baselines below were regenerated and the tests that pin catalogue wiring were updated. Clippy is clean.
- **Committed baselines:** 66 changed files (22 trees in three formats). `check.py` gives 0 unpredicted differences, and its positive checks find no JAR listed twice and no spec 1982 C151 text. Two classes:
  - **The JAR claim (9 trees):** `pkg:generic/<jar>` components are gone where a `pkg:maven` component identifies the JAR. These are `os_readers_on_trait` (`database-in-tar`, `ipk-claims`, `maven-owned`, `maven-unowned`, `unreadable-dpkg-after`) and `subject_and_reach` (`cellar`, `image-one-jar`, `image-two-jars`, `target-name`). The consequences follow: `archives-not-opened`, `cpe-coverage` (`unaddressable` down) and the completeness reason (`generic` leaves `transitive-edges-unresolvable`). No subject changed.
  - **Degraded-producer records (13 trees):** Maven now produces claims, so when a producer it reads is lost or deselected, Maven runs degraded. `binary`, `go_binary` and `licence_files` record that in C255 `cataloger-failures`, as Maven already did for its own input (the `Degraded → Readable, Unavailable` rule, `catalog/inputs.rs`). These are the `binary_tier_cataloger` lost-claimer trees, `cataloger_pass_hooks` deselect-opkg and deselect-ipk_file, the rpm golden, and seven `os_readers_on_trait` failure trees.
- **Tests updated for the intended change:**
  - `os_readers_on_trait`: the `lost()` helper adds the three records, sorted by cataloger then input; `an_owned_jar_is_tagged_and_an_unowned_one_is_not` asserts the free JAR is its Maven component only.
  - `cataloger_selection::s1703…` adds the records, and a case deselecting Maven itself.
  - `catalog_tests`: `before_the_claims_readers` inserts before the first claims reader; the old-order list moves `maven` ahead of `go_binary`; the lost-producer count goes from 3 to 4.
  - `catalog/builtin.rs` asserts the dispatcher's own rule, that no claimer comes after a reader.

## T025: the regenerated baselines, checked

The baselines changed at the US6 checkpoint are the only changed committed documents. `git status` lists the 66 predicted files under `waybill-cli/tests/fixtures`, besides this spec's new fixtures. `check.py`: 66 changed files, 0 with unpredicted differences, 0 predicted but unchanged; `--controls`: 6 reported. Census: 1 of 33 trees differs, the predicted C151 text.
