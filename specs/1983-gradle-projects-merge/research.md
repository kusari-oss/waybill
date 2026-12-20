# Research: Gradle projects and merged annotations (spec 1983)

Measured 2026-12-20 on main `543f447`, `--offline`, a fresh `HOME`. Fixtures are in `measurements/fixtures/`; `measurements/scan.sh DIR` prints what each yields (`EXTRA_ARGS=--include-declared-deps` for Kotlin DSL).

## Decisions

### R1. A component per Gradle project the static reader reads

- **Decision:**
  - `gradle/mod.rs`'s per-project loop emits one project component for each project directory with a Groovy `build.gradle`, the directories `resolve_via_static_parse_in` reads.
  - **Identity** (clarify A1):
    - `pkg:maven/<group>/<name>@<version>` when `group` and `version` resolve. Sources: an assignment in the project's `build.gradle`, an `allprojects`/`subprojects` block of the root's, or `gradle.properties`, through the variable layers `gradle/variables.rs` already builds (spec 1978).
    - Otherwise a versionless `pkg:generic/<name>`.
    - `<name>` is `rootProject.name` from `settings.gradle` for the root, else the directory's name; for a subproject, its directory's name.
  - **Role** `main-module`.
  - **Source:** a `path+file://<absolute dir>` marker, as Maven, pip, npm, gem, cargo and NuGet main modules record theirs. It is rewritten to `.` or `svc` where `waybill:source-files` is written (#1084). The build file goes in `extra_source_paths`.
  - **Depends:** each declaration's `group:artifact`, the key the edge index already resolves for Maven names. A `pkg:generic` project sets `depends_ecosystem: Some("maven")`, as the bundler reader's `pkg:generic/<dir>` application sets `gem` (`package_db/mod.rs:136`).
- **Rationale:** the marker gives `.` for the root, where a plain path equal to the root is left absolute (R5). The build file in the sources is what lets the orphan classifier name the project's build system (R3).
- **Tiers:** project components are emitted for the static tier only, which is FR-001's scope. The subprocess tier (`--gradle-resolve`) and lockfile-only projects are unchanged. Five committed `--gradle-resolve` documents are predicted unchanged.
- **Kotlin DSL** (A1's reconciliation): the static reader reads only `build.gradle` (`static_parser.rs:451`, `NoSourceFiles` otherwise). A Kotlin DSL project's component stays the `kotlin_dsl` reader's existing workspace root (`pkg:generic/<rootProject.name>@0.0.0`). One directory has one build file, so the two never stand for the same project. The `@0.0.0` there predates this spec, and is left as a follow-up.

### R2. Edges from a project to its subprojects

- **Decision:** the root project component's `depends` also lists the package URL of each included subproject's component.
  - **How:** `depends` takes a full package URL and resolves it exactly to an emitted component (spec 1530, `scan_fs/mod.rs:256`, `resolve_exact_purl_dep`). That works whatever the two components' types, and one `depends_ecosystem` could not serve both a `pkg:maven` declaration and a `pkg:generic` subproject.
  - **Which subprojects:** `enumerate_subprojects_static` (`static_parser.rs:379`) already lists the included directories.
  - **Nesting:** an `include 'a:b'` hangs off `a`, measured at implement time.
- **Precedent:** the Maven reader's reactor root depends on its modules (spec 1982's `chain` fixture: the parent → core, leaf, mid).

### R3. A Gradle root under another build system's subject gets `foreign-build-system`

- **Decision:** no new mechanism. The orphan classifier (`generate/orphan_reason.rs:734`) gives `foreign-build-system` to an unreachable component sourced from a file named in `MANIFEST_NAMES`, which includes `build.gradle`, when nothing in its ecosystem is reachable. R1 puts `build.gradle` in each project component's sources, and R5 puts it in each declaration's, so every Gradle component under an npm subject qualifies.
- **Today:** the four components in `edges-npm` cite directories, so the manifest arm cannot match them.
- **Risk, measured at implement time:** a `pkg:generic` project component is classified by the `generic` ecosystem. If any `pkg:generic` component is reachable from the subject, the second condition fails.

### R4. `compileOnly` is optional, with C122 `gradle-compile-only`

- **Decision:**
  - `config_to_scope` (`static_parser.rs:304`) maps `compileOnly` to `EdgeScope::Optional`, which already maps to `LifecycleScope::Optional` (`ladder.rs:83`).
  - `build_entry_with` adds C122 `gradle-compile-only` when the scope is `Optional`, as `gradle/lockfile.rs:159` does.
  - `testCompileOnly` stays test.
- **Rationale:** clarify A4. Two Gradle readers then give one compile-only dependency the same scope and derivation.

### R5. A declaration cites its build file; no host path, no empty hash

- **Cause of #1843:** `static_parser.rs:458` cites the project directory. `normalize_sbom_path_relative` (`scan_fs/sbom_path.rs:63`) strips `<root>/` as a prefix, so a path equal to the root does not match: only its leading `/` goes, and the rest of the absolute path stays. A subproject's directory does match, so it comes out as `svc`.
- **Cause of the empty hash:** the occurrence's hash is `sha256_file_hex(source_path)`, falling back to `""` (`scan_fs/mod.rs:2020`). A directory cannot be hashed.
- **Decision:**
  - The static parser cites `<project_dir>/build.gradle`, a file under the root. It normalizes to `build.gradle` or `svc/build.gradle`, and its occurrence is hashed.
  - The project component cites its directory through the marker (R1), as Maven modules do, and gets no directory occurrence. guice's modules' occurrences are their poms only.
- **Changes beyond the fix:** every static-tier declaration's `waybill:source-files` goes from the directory to the build file, and so do derived properties (`waybill:workspace-member`, `waybill:workspaces-detected`). Measured at implement time.

### R6. A Kotlin DSL notation the extractor does not match is recorded

- **Today:** `kotlin_dsl/build_script.rs:85`, `extract_deps`, matches three shapes per line: a quoted coordinate (`GAV_RE`), a catalog alias (`CATALOG_RE`), and named arguments (`NAMED_ARGS_RE`). A configuration call that matches none is skipped silently.
- **Decision:**
  - A line that starts with one of those configurations followed by `(`, matches none of the three, and whose argument does not begin with a non-external call becomes a C341 `gradle-notation-unread` record. The non-external calls are Groovy's `NOT_EXTERNAL` list (`static_parser.rs:191`: `project(`, `files(`, `fileTree(`, `platform(`, `enforcedPlatform(`, `gradleApi(`, `localGroovy(`, `gradleTestKit(`).
  - The record goes through the existing `unnamed` channel (`kotlin_dsl/mod.rs:114`). The reason is the one the Groovy reader uses (spec 1981), so spec 1981's per-ecosystem count includes it.
  - One log line per scan names `--gradle-resolve`, as `gradle/mod.rs` does.
- **Rationale:** clarify A6, mirroring Groovy. `kotlin("stdlib")` is an external dependency the extractor does not read, so under this rule it is recorded, which is true. Its count on real trees is measured at implement time.

### R7. After a merge, C151 and C122 follow the merged tier and scope

- **Refined at implement time:** each annotation stays only if a record carrying it had the merged tier (or scope); spec.md's FR-009 note has the pip VCS case that required it.

- **Decision:** in `resolve/deduplicator.rs`, after the annotation fold (the `entry(key).or_insert(value)` default branch, `:571`):
  - remove `waybill:unresolved-reason` unless the merged component's tier is `design`;
  - remove `waybill:optional-derivation` unless its lifecycle scope is `Optional`.

  The rank used where scopes merge (`:343`) becomes `pkg:maven`-aware: for a Maven coordinate, optional beats build, development and test (clarify A8). That is the same function the Maven reader's `merge_declared_scope` uses since spec 1982, which then calls it. Every other ecosystem keeps `merge_lifecycle_scope` as it is.
- **Rationale:** FR-009 to FR-011. #2064's own diagnosis says the fix belongs where the merged tier is known, not in which record wins.

### R8. A project component is a candidate for the document's subject (analyze G1, Mike's decision; superseded)

- **Superseded at implement time (2026-12-20):** no role. Measured on solr and operatorfabric-core, `main-module` made the root project the subject and left most of the tree unreachable; `measurements/subject.md` has the table. The analysis below is kept as it was decided.
- **Decision (at analyze):** role `main-module`. `select_root_without_repository` (`generate/root_selector.rs:300`) collects every `main-module` as a subject candidate.
- **What follows:**
  - **A single candidate** is the subject (the count==1 fast path). A Gradle-only tree's subject becomes its root project, where today it is `pkg:generic/<dir>@0.0.0`.
  - **Several candidates:** the repo-root, ecosystem-priority (`ECOSYSTEM_PRIORITY`: golang, cargo, maven, npm, pip, gem, generic) and longest-prefix rules decide. So a `pkg:maven` Gradle root beats an npm root, as a Maven reactor root does today, and a `pkg:generic` one loses to it.
  - **A repository document's subject** (spec 1977) is unchanged.
- **Rejected:** Kotlin DSL's `workspace-root` role, which wins outright on a path scan (`workspace_root_at_scan_root`) and would displace other roots in a polyglot tree; and no candidate role, which would keep a directory placeholder as a Gradle project's subject.
- **Predicted:** the base and head binaries at T021 and T022 list every changed subject.

## Measurements

### M1. Fixtures, today (`543f447`)

| Fixture | Today |
|---|---|
| `edges` | 4 design-tier Maven components, each with an edge from `pkg:generic/edges@0.0.0`. No component for `svc` or the root project. `rootdep` cites the scan root's absolute path; the others cite `svc`. `compileonly` is runtime. |
| `edges-npm` | The npm project is the subject. The 4 Gradle components have no incoming edge. |
| `lock` | `waybill-fixture-lib@1.2.3`, source tier, with C151 "declared in build.gradle; US2 cache reader had no matching seed". Sources: `jvmapp`, `jvmapp/gradle.lockfile`. |
| `kts` (with `--include-declared-deps`) | The literal only. No C341, no `declarations-unread`, no log line naming `--gradle-resolve`. |
| `groovy-control` | The literal, a C341 `gradle-notation-unread` record, `declarations-unread: 1 gradle`, and a log line naming `--gradle-resolve`. |
| `dedup` | `waybill-fixture-shared@2.0.0`, runtime, with C122 `maven-optional-element` and C151, at source tier. |

### M2. Invariant census over every committed CycloneDX document

All 434 committed CycloneDX documents, read with `jq`, which reports any component with C151 while not design tier, or with C122 while not optional.
- **Result:** 2 violations, both C151 on a source-tier component, and both #2064's `jvmapp` fixture:
  - `catalog_facts/gradle.cdx.json`;
  - `catalog_facts/merged-archive.cdx.json`, which holds the same tree inside an archive.
- **Controls:**
  - C151: the known #2064 case is found.
  - C122: the `dedup` fixture's output gives one violation, `c122=true` on a runtime component.

### M3. Committed documents with Gradle components

By `waybill:gradle-subproject-tier`:

| Document | Gradle components | Predicted |
|---|---|---|
| `catalog_facts/gradle.cdx.json` | 1 static | changes: R1, R5, R7 (C151 removed) |
| `catalog_facts/merged-archive.cdx.json` | 1 static | changes: R1, R5, R7 |
| `catalog_facts/gradle_options/none.cdx.json` | 2 static | changes: R1, R5 |
| `catalog_facts/gradle_options/{daemon,extra-configurations,resolve,resolve-buildscript,timeout}.cdx.json` | 3 subprocess each | unchanged (R1's scope) |
| `document_facts/archive-members/o.cdx.json` | 1 lockfile-only | unchanged |

No committed document holds Kotlin DSL components, and the public corpus has no Gradle target. To be confirmed at implement time with the base binary's output against the head's, per spec 1982's lesson.

### M4. Real trees and nightly

- **operatorfabric-core** (`b5f9068`): 42 Maven components, 0 with an incoming edge; C105 `orphaned-components-detected: 547`.
- **The quality corpus's `gradle-apache-solr`:** bands pkgs 997–1219 and edges 1233–1509; the 2026-12-20 run measured 1127 and 1389.
  - **Expected:** a component per subproject adds packages, and declaration edges add edges, so a band likely moves.
  - **Not cached locally:** clone it at its pin at implement time and measure base against head.
- **`gradle-bitwarden-android`:** Kotlin DSL. Without `--include-declared-deps` the Kotlin reader does not run, so it is expected to be unchanged. Measure.
- **The bench's `gradle-multi-project-medium`:** 46 components, 142,285 bytes (`docs/perf/baseline.json`). Project components add components and bytes. Measure base against head.
