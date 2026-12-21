# Real trees, base against head (T021, 2026-12-20)

Base: main `543f447`. Head: the branch's working tree after US1 to US5 (no
role, `measurements/subject.md`; declarations named by package URL, below).
Both binaries were run by `real-trees.sh` with the same flags (offline, empty
`HOME`/`GOMODCACHE`/`GOPATH`, CycloneDX). `reach.py` counts what the subject
does not reach. The quality rows are the harness itself
(`cargo run -p xtask -- quality --filter 'gradle-*' --waybill-bin <bin> --no-gate`),
which passes `--root-name`/`--root-version`.

## Subjects

No subject changes on any tree.

| Tree | Subject, base and head |
|---|---|
| operatorfabric-core `b5f9068` | `pkg:github/opfab/operatorfabric-core@b5f9068…` (repository) |
| solr `6c6c48a`, no override | `pkg:generic/solr@0.0.0` (placeholder) |
| solr, harness flags | `pkg:generic/gradle-apache-solr@28c1bc1` (operator override) |
| bench `gradle-multi-project-medium` | `pkg:generic/waybill-fixture-gradle-root@0.0.0` |

## operatorfabric-core (SC-002)

| | Base | Head |
|---|---|---|
| Components | 1751 | 1773 (+22 project components) |
| Edges (`dependsOn` entries) | 3746 | 3885 (+139) |
| Maven components declared in a `build.gradle` with an edge from their project | 0 (none cited a build file; they cited project directories) | 42 of 42 |
| C105 `orphaned-components-detected` | 547 | 569 (+22: the project components) |
| Unreachable, by reason | 626: none 121, `dead-lockfile-entry` 105, `hoisted-unused` 399, `unowned-archive` 1 | 648: the same, plus `foreign-build-system` 22 |
| Unexplained (no reason, no C151), Gradle files | 79, 0 | 79, 0 |

The 22 project components are orphans under the repository subject, with
`foreign-build-system` (A3). The 42 declarations hang off them and carry C151,
the classifier's explanation for a design-tier orphan, as on main.

**Found here, fixed before this record:** a project first named its
declarations by `group:artifact`. opfab has two `spring-boot-starter-test`
components, `@4.2.0` (from the root's `ext` map, in five projects) and
versionless (`tests/externalApp`, version managed by the Boot plugin). All six
projects' edges went to the versionless one, so 41 of 42 had an edge. A
project now names each declaration by its package URL, which resolves exactly
(spec 1530); fixture `same-artifact`, test
`us1_each_project_depends_on_its_own_declaration` (red first).

## solr

| | Base | Head |
|---|---|---|
| Components (no override, and harness flags) | 1206 | 1242 (+36 project components) |
| Edges | 1389 | 1523 (+134) |
| Unreachable | 0 | 0 |

The 134 new edges, by kind (harness flags): 131 project to project (include
and `project(':x')` edges), 3 subject to project (the root project and the two
`includeBuild` builds, which nothing else reaches). No edge or component is
gone. solr declares through the version catalog (`libs.…`), which the static
tier does not read, so no project has an edge to a Maven component; its 778
Maven components are `gradle.lockfile` pins the subject reaches, as on main.

## The quality harness (SC-007)

| Target | Binary | pkgs | files | edges | depth | sbomqs |
|---|---|---|---|---|---|---|
| `gradle-apache-solr` | base | 1127 | 79 | 1389 | 8 | 6.72 |
| `gradle-apache-solr` | head | 1163 | 79 | **1523** | 8 | 6.68 |
| `gradle-bitwarden-android` | base | 339 | 6 | 151 | 6 | 6.59 |
| `gradle-bitwarden-android` | head | 339 | 6 | 151 | 6 | 6.59 |

The head run reports one violation: `gradle-apache-solr edges expected
1233..1509, observed 1523`. Every other bound holds (pkgs 997–1219, files
72–88, depth 7–12, sbomqs 6.24–7.24; bitwarden's are unchanged). T024
re-authors solr's edges band from the CI run.

Bitwarden (Kotlin DSL only) records no unread declaration: its first 12, all
`testFixtures(project(…))`, are not external (spec.md, implement-time notes).

## The bench fixture

`gradle-multi-project-medium` is Kotlin DSL with a `gradle.lockfile` per
project, so no project component is emitted.

| | Base | Head |
|---|---|---|
| Components | 46 | 46 |
| Edges | 46 | 46 |
| Output bytes, default mode | 142,285 (= `docs/perf/baseline.json`) | 134,649 (−7,636) |

The only difference is C151 removed from all 46 components. Each is merged
from a `build.gradle.kts` record (design, C151 "Kotlin DSL buildscript
declaration; --include-declared-deps enables emission") and a
`gradle.lockfile` record (source). On main they were source tier with C151,
#2064's contradiction in the Kotlin DSL reader, which US2's rule removes. T024
re-takes the bench baseline.
