# After: the head against main `2bf8432` (T024, 2026-12-21)

Same flags as `before.md` (offline with an empty `HOME`, unless online is named). Base documents are T001's.

## The probes (`maven2-probe.sh`, `realjar-probe.sh`)

| Case | Base | Head |
|---|---|---|
| `twalk`: `lib`'s compile, test, provided, optional (and system, in the suite's fixture) | all under `lib`, runtime | `compiled` only; `complete` |
| junit 4.13.2 from Maven Central, in the tree's repository | `junit`, `hamcrest-core`, `hamcrest-library` (test scope in junit's POM), and `pkg:generic/junit-4.13.2.jar` (`unowned-archive`) | `junit` and `hamcrest-core`; no `pkg:generic` JAR |
| `t2099`: managed `test` scope on a transitive | runtime | `excluded`, `lifecycle-scope` `test`; `complete` |
| `t2099vj` / `t2099vn`: managed version, and the management removed | `lib` → `@2.0.0` both times | `lib` → `@2.0.0`, then `@1.0.0` |
| `tversion` (#1235) | `demo` → `core@7.0.0`; `core@5.1.0` unreached; `partial` | `demo` → `core@5.1.0`; `complete` |
| `t2028` | `junit@4.13.1` unreached; `partial` | both `junit` reached; `complete` |
| `t2100-m2`, `t2100-m2repo` (host parent, no flag) | `@5.5.5`, test, `complete` | as `t2100-empty`: versionless, C151 `… (the parent POM is not in the scan root; deps.dev was not asked)` |
| `t2100-tree`, `t2100-both` | `@1.1.1` | `@1.1.1` |
| `t1777-rootonly` | module and `x` dropped, `project-discovery-scope: 1` | module and `x` kept; `complete` |
| `tcollide` | both edges | both edges |

## Real trees

| Tree | Base | Head |
|---|---|---|
| #1776's own case: `spring-boot-starter-parent` 3.2.2 with `spring-boot-starter-web` and `commons-text` 1.9, no local repository | offline 2 Maven components, online 3; the starter versionless | offline 2 (unchanged), online **36**: `spring-boot-starter-web@3.2.2` (C345 `deps.dev`, `spring-boot-starter-parent:3.2.2`) and the graph deps.dev's `:dependencies` gives for it |
| spring-guides/gs-rest-service `complete/` (`331517b`, parent 4.0.10) | 3 Maven components offline and online; starters versionless | offline unchanged; online the two starters are `@4.0.10`, with C345 `deps.dev` and licences, but still 3 components: deps.dev answers 404 on `:dependencies` for `spring-boot-starter-webmvc@4.0.10` (no graph yet for that release) |
| quality corpus `maven-guice` (`b0e1d0fab016`, harness flags) | 48 components, 62 edges, 3 unreached Maven components, `orphaned-components-detected: 5` | 48, 62, 0 unreached, `orphaned-components-detected: 2`; the three edges go to `guice@5.1.0`, `guice-testlib@5.1.0`, `guice-servlet@7.0.1-SNAPSHOT` |
| `os_readers_on_trait` `maven-unowned` | `pkg:maven/…/waybill-fixture-free@1.0.0` and `pkg:generic/waybill-fixture-free.jar` | the Maven component only (`baselines.md`, US6) |

**Prediction miss:** research R9 predicted that the Spring Boot guide would gain the starters' graph online. It gains their versions and licences, but deps.dev has no `:dependencies` answer for the 4.0.10 starters, so the graph comes only where deps.dev has one (#1776's 3.2.2 case: 36 components).
