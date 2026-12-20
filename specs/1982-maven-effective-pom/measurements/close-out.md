# Close-out (T023)

2026-12-20, at `2136bba47`, before the final read-only corpus run. Each ticked task's claim was checked against the diff from `ce6aa7f`, not against the tick. Each success criterion's evidence was checked against its record.

## Tasks

| Task | Claim | In the diff |
|---|---|---|
| T001 | the before binary, `before.md`, base scans | `measurements/before.md` (8 fixtures); base documents kept outside the repo for T016 |
| T002 | suite, fixtures, helpers | `tests/maven_effective_pom.rs`, 19 fixture trees (the 17 listed, plus the two `optional-test-merge*` added later) |
| T003 | `check.py`, predictions, controls | `measurements/check.py`; 6 controls reported |
| T004 | US1 tests (a)–(e) | `us1_*` (4 tests); unit `spec1982_a_parent_that_omits_its_group_is_found_by_its_effective_coordinates` |
| T005 | store key | `in_tree_store_key` used by the store loop; its comment rewritten |
| T006 | missing parent and reason | `EffectivePom.missing_parent`, set and inherited in `build_effective_pom`; the reason in `pom_dep_to_entry`. The reason is written for a declaration with no `<version>` only: a `${…}` version keeps the old text (FR-003's case is a managed version). |
| T007 | US2 tests (a)–(g) | `us2_*` (7 tests, the ranking test included); `maven_declaring_files.rs::a_coordinate_declared_twice_takes_the_merged_scope`; unit `spec1982_managed_scopes_follow_the_chain_and_boms` |
| T008 | managed scopes | `EffectivePom.managed_scopes`, filled from own entries, parents and BOMs |
| T009 | effective scope | `effective_scope`, used in `pom_dep_to_entry` (filter and scope) and the source-tree loop's filter; the transitive walk is untouched |
| T010 | the merge | `merge_declared_scope` at the duplicate branch, with the optional ranking decided at T016 |
| T011 | US3 tests (a)–(g) | `us3_*` (5 tests); unit `spec1982_parse_pom_keeps_only_the_projects_dependencies`, `spec1982_bfs_skips_an_upstream_profile_dependency` |
| T012 | `profile` field, parser routing | `PomDependency.profile`, `PomProfile`, the routing, and the fold after the loop |
| T013 | profile → optional, C122 `maven-profile` | `pom_dep_to_entry`'s `conditional` and derivation |
| T014 | walk and JAR edges skip profile dependencies | the BFS enqueue and its edge filter, and the JAR scan's edge filter; JAR edges are tested since the mutation round (`spec1982_jar_edges_skip_a_profile_dependency`) |
| T015 | docs | C122 row, `CHANGELOG.md`, `docs/ecosystems.md` (Maven section, and its wrong "ignored" limitations corrected), spec notes |
| T016 | real trees | `measurements/real-trees.md` |
| T017 | local corpus diff | `measurements/corpus-local.md` |
| T018 | quality corpus, bench | `measurements/nightly.md` |
| T019 | gate | passed at `9d7e1c8e1`: 11,774 tests. A full suite at `2136bba47` before its commit: 11,775 tests passed, doctests ok. |
| T020 | PR, regen, Mike told it is not ready | #2097; regen 50660998967; told in chat |
| T021 | mutations | `measurements/mutations.md`: 26 of 27 killed, 1 equivalent |
| T022 | goldens verified and committed | `measurements/goldens.md`; `maven-guice` goldens in `2136bba47`. The final read-only run follows this close-out's commit, which is the branch's last. |

## Success criteria

| SC | Evidence | Met |
|---|---|---|
| SC-001 | `us1_a_version_managed_two_parents_up_resolves`, `us1_four_levels_resolve` | yes |
| SC-002 | `us2_a_managed_scope_applies_and_declarations_merge`, `us2_read_order_does_not_decide` | yes |
| SC-003 | `us3_plugin_dependencies_are_not_the_projects`, `us3_a_version_managed_only_by_an_inactive_profile_is_not_applied` | yes |
| SC-004 | `real-trees.md` | **yes, with one correction to its wording.** No module twice, and no `@unknown` left, so there is nothing to explain. guice's `junit` stays test. "Declared only at test scope": seven of the nine still `excluded` also have a `provided` declaration (from `distribution-core`), which merges to build. None has a compile, runtime or scope-less declaration. |
| SC-005 | `check.py` on the regenerated goldens; quality corpus; bench | **partly.** The committed changes are exactly `maven-guice`'s, and the bands and the bench are unchanged, as predicted. But `error_prone_annotations` in guice was not predicted before the change. It was found by the head scan at T016, explained, and added to `check.py` before the PR. Two powsybl-core predictions (not committed documents) were also wrong in their cause; `real-trees.md` gives each. |

## Follow-ups, drafted for approval (not filed)

1. **The deduplicator's merge and C122.**
   - **The problem:** its default annotation branch keeps a merged-away component's annotations (`deduplicator.rs:571`, `entry(key).or_insert(value)`). So a runtime component merged with an optional one would carry C122 (`waybill:optional-derivation`) though it is not optional.
   - **A related difference:** its ranking puts optional below test, which this spec's Maven merge no longer does. A Maven coordinate that another reader (Gradle) also emits is merged by the deduplicator's rule.
   - **Status:** inference from the code, not measured. Build a fixture before filing.
2. **Managed scope for transitive dependencies.**
   - **The gap:** a dependency read from the local repository by the transitive walk is still scoped by its declaring POM alone.
   - **Maven's rule:** "dependency management takes precedence over dependency mediation for transitive dependencies", and the managed scope applies to them (dependency-mechanism guide, research R2).
   - Out of scope here.
3. **The Maven reader reads the host's local repository on a path scan.**
   - It looks up parent POMs and BOMs in `$HOME/.m2/repository`, `$M2_REPO` and `$MAVEN_HOME` (`maven.rs:347`). That is outside the scan root, against the rule that a scan reads nothing outside it.
   - This spec kept it and added no other read (A7).
   - Whether to remove it, or gate it behind a flag, is a decision for Mike.
