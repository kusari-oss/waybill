# Mutations (T027, 2026-12-20)

`mutations/mutations.py` holds 27 mutations of the plan's decision points, and
`mutations/run.py` (spec 1982's runner) applies each one, runs the selected
tests, and reverts the file with a copy (a new mtime, never `git checkout`).
The selection is an `-E` filterset over the spec's unit tests, its suite, and
the suites its baselines and rules reach (`gradle_options_context`,
`catalog_facts_byte_identity`, `document_facts`, `maven_effective_pom`, and
`truthful_identities`' VCS tests).

**Positive control:** the selection alone, unmutated: 90 tests run, 90 passed.

**Result:** 26 of 27 killed on the first run. P02 survived: `unspecified` from
`gradle.properties` was untested (the unit test set it only in `build.gradle`,
where `assigned`'s own filter catches it). A case was added to
`spec1983_project_coords_from_each_place`, and P02 rerun: killed.

| Id | Mutation | Verdict | Tests failed |
|---|---|---|---|
| P01 | a project with a group and version is pkg:generic | KILLED | 2 of 90 |
| P02 | gradle.properties' `unspecified` is a version | KILLED (first run: SURVIVED) | 1 of 90 |
| P03 | the root takes the subprojects block | KILLED | 1 of 90 |
| P04 | the root's blocks beat the project's own assignment | KILLED | 1 of 90 |
| P05 | the project component is a main-module | KILLED | 12 of 90 |
| P06 | an include path hangs off the root, not its parent | KILLED | 2 of 90 |
| P07 | project(':x') is no edge | KILLED | 1 of 90 |
| P08 | declarations named by group:artifact | KILLED | 9 of 90 |
| P09 | project components for every tier | KILLED | 5 of 90 |
| P10 | a declaration cites its directory | KILLED | 11 of 90 |
| P11 | the subprocess tier cites the subproject directory | KILLED | 5 of 90 |
| P12 | Groovy compileOnly is runtime | KILLED | 2 of 90 |
| P13 | Groovy compileOnly has no C122 | KILLED | 1 of 90 |
| P14 | Kotlin compileOnly is runtime | KILLED | 2 of 90 |
| P15 | Kotlin compileOnly has no C122 | KILLED | 1 of 90 |
| P16 | a project or platform call is recorded | KILLED | 2 of 90 |
| P17 | testFixtures(project(…)) is recorded | KILLED | 2 of 90 |
| P18 | a string that is no coordinate is not recorded | KILLED | 1 of 90 |
| P19 | a call over several lines is not joined | KILLED | 1 of 90 |
| P20 | the records are not threaded to C341 | KILLED | 2 of 90 |
| P21 | the log does not name --gradle-resolve | KILLED | 1 of 90 |
| P22 | C151 survives any merge | KILLED | 5 of 90 |
| P23 | C151 goes unless design (the plain rule) | KILLED | 2 of 90 |
| P24 | C122 survives any merge | KILLED | 4 of 90 |
| P25 | optional outranks test in every ecosystem | KILLED | 1 of 90 |
| P26 | no Maven optional rank in the deduplicator | KILLED | 3 of 90 |
| P27 | the Maven reader keeps its own merge | KILLED | 1 of 90 |
