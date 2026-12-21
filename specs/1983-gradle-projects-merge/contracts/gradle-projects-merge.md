# Contract: what a Gradle scan's document says, and what a merged component carries (spec 1983)

What a second component can observe in CycloneDX, SPDX 2.3 and SPDX 3 output, through the existing channels.

## Gradle projects (static tier: `build.gradle`, no `--gradle-resolve`)

- **Each project and subproject** with a `build.gradle` is a component, with no `waybill:component-role`:
  - `pkg:maven/<group>/<name>@<version>` when its build files set `group` and `version`;
  - otherwise `pkg:generic/<name>`, with no version.
- **Its `waybill:source-files`:** its directory (`.` for the root) and its `build.gradle`.
- **Each declaration** in a project's `build.gradle` is a dependency of that project's component. A `project(':x')` declaration is an edge to project `x`'s component.
- **No project component is a candidate for the document's subject,** so no subject changes: a Gradle-only tree's subject stays `pkg:generic/<dir>@0.0.0`, and it reaches the root project.
- **The root project** depends on each subproject `settings.gradle` includes. `include 'a:b'` includes `a` too, so `a:b` hangs off `a`; a project with no `build.gradle` has no component, and its subprojects hang off the nearest project above it that has one.
- **Under another build system's subject** (an npm `package.json` at the root, say), nothing connects the Gradle root project to the subject. Each Gradle component then carries the existing orphan reason `foreign-build-system` (spec 1218), which is counted in C105.

## Declarations

- **`waybill:source-files`** is the declaring build file (`build.gradle`, `svc/build.gradle`), never a host path. Its occurrence is that file, with a hash.
- **`compileOnly`** is optional: `waybill:lifecycle-scope` `optional`, CycloneDX `excluded`, C122 `waybill:optional-derivation` `gradle-compile-only`. `testCompileOnly` is test.

## Kotlin DSL (`--include-declared-deps`)

- **A configuration call** the reader cannot read is a C341 record `{"file", "declaration", "reason": "gradle-notation-unread"}`, counted in C105 `declarations-unread: <n> gradle`. The log names `--gradle-resolve`.

## Merged components (any ecosystem)

- **A merge adds no contradiction.** C151 `waybill:unresolved-reason` stays only if a record carrying it had the merged tier: a design record's C151 goes when the merge is source tier. C122 `waybill:optional-derivation` stays only if the merged scope is optional and a record carrying it was.
- **For `pkg:maven`,** merging an optional record with a build, development or test one gives optional.

## Vocabulary

No new field, property or value. C122 `gradle-compile-only`, C341 `gradle-notation-unread` and the orphan reason `foreign-build-system` all exist.
