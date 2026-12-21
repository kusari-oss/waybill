# Data model: Gradle projects and merged annotations (spec 1983)

No type in `waybill-common` changes. The changes are in `waybill-cli`: `scan_fs/package_db/gradle/{mod,static_parser}.rs`, `scan_fs/package_db/kotlin_dsl/build_script.rs` and `resolve/deduplicator.rs`.

## Gradle project component (new, a `PackageDbEntry`)

| Field | Value |
|---|---|
| `purl` | `pkg:maven/<group>/<name>@<version>` when both resolve, else `pkg:generic/<name>` with no version (R1) |
| `name` | `rootProject.name` (root, else its directory's name), or the subproject's directory name |
| `version` | the resolved `version`, or empty |
| `source_path` | `path+file://<absolute project dir>`: rewritten to `.` or `svc` in documents (#1084) |
| `extra_source_paths` | the project's `build.gradle` |
| `depends` | by package URL, which resolves exactly (spec 1530): each declaration's, each included subproject's component (from its nearest ancestor with a component only, R2; `include 'a:b'` includes `a`), and each `project(':x')` it declares. (First by `group:artifact`: opfab's two `spring-boot-starter-test` components, `@4.2.0` and versionless, then took one project's edges for both.) |
| `waybill:component-role` | none: no subject candidate (`measurements/subject.md`) |
| tier | `source`. The project's own build file is its source, as for a Maven module (confirmed against the Maven module's tier at implement time). |

## Static-tier declaration (`PackageDbEntry`, changed)

| Field | Before | After |
|---|---|---|
| `source_path` | the project directory, absolute (the root's stayed absolute in documents) | `<project dir>/build.gradle` (R5) |
| `lifecycle_scope` for `compileOnly` | `Runtime` | `Optional`, with C122 `gradle-compile-only` (R4) |
| occurrence | the directory, `sha256: ""` | the build file, hashed |

## Kotlin DSL unread declaration (new records)

An `UnnamedDeclaration { file, declaration, reason: GradleNotationUnread }`, one per configuration call the extractor does not match and whose argument is not a non-external call (R6). It is counted per ecosystem by spec 1981's `declarations-unread`.

## Merged component (`ResolvedComponent`, rules changed)

| Rule | Before | After |
|---|---|---|
| tier | raised to source by a source record (spec 1968) | unchanged |
| scope | `merge_lifecycle_scope` | the same, except that for `pkg:maven` optional beats build, development and test (A8) |
| C151 `waybill:unresolved-reason` | kept from whichever record had it | kept only when a record carrying it had the merged tier (a design record's goes on a `source` merge) |
| C122 `waybill:optional-derivation` | kept from whichever record had it | kept only when a record carrying it had the merged scope (`Optional`) |
