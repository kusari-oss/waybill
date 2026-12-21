# Quickstart: verifying Gradle projects and merged annotations (spec 1983)

## The measured fixtures

`measurements/scan.sh DIR` scans one fixture offline with a fresh `HOME`, and prints each component's purl, scope, lifecycle scope, C122, tier, source files and unresolved reason, then every edge. `EXTRA_ARGS=--include-declared-deps` adds the Kotlin DSL flag.

```sh
cargo build -p waybill
M=specs/1983-gradle-projects-merge/measurements
for f in edges edges-npm lock groovy-control dedup; do echo "== $f"; $M/scan.sh $M/fixtures/$f; done
echo "== kts"; EXTRA_ARGS=--include-declared-deps $M/scan.sh $M/fixtures/kts
```

| Fixture | Today (main `543f447`) | After |
|---|---|---|
| `edges` | 4 Maven components, each with an edge from `pkg:generic/edges@0.0.0`; `rootdep` cites the host path; `compileonly` runtime | project components for the root and `svc`; root → `rootdep` and → `svc`; `svc` → `impl`, `testdep`, `compileonly`; declarations cite `build.gradle` or `svc/build.gradle`; `compileonly` optional with C122 `gradle-compile-only` |
| `edges-npm` | the npm subject; 4 Gradle components with no incoming edge and no orphan reason | the same project edges; each Gradle component with the orphan reason `foreign-build-system` |
| `lock` | source tier with C151 | source tier, no C151 |
| `dedup` | runtime with C122 and C151 | runtime, no C122, no C151 |
| `kts` | the literal only, silently | the literal, plus a C341 `gradle-notation-unread` record and `declarations-unread: 1 gradle` |
| `groovy-control` | as Kotlin DSL should be | unchanged |

## Shapes to add as tests

- **Two scans of `edges`** from different directories give identical documents, apart from the serial and timestamp.
- **`group`/`version`:** set in `build.gradle`, in `allprojects { }`, and in `gradle.properties`, giving a `pkg:maven` project component; with none, `pkg:generic/<name>`.
- **Nesting:** `include 'a:b'`, where `a:b` hangs off `a`.
- **`compileOnly` and `implementation`** of one coordinate: runtime.
- **Optional against test for `pkg:maven`** across readers (a Maven `<optional>` and a Gradle `testImplementation`): optional. For `pkg:pypi`, test, as today.

## Real trees

- **operatorfabric-core** (`b5f9068`): each of its 42 Maven components gets an incoming edge (0 today), and C105's orphan count falls from 547 by at least 42.
- **The quality corpus's `gradle-apache-solr` and `gradle-bitwarden-android`**, cloned at their pins: base against head, for the bands (pkgs, edges).
- **The bench's `gradle-multi-project-medium`:** base against head, for the baseline.
