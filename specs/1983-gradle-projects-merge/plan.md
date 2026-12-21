# Implementation Plan: A Gradle declaration is a dependency of the project that declares it, and a merged component's annotations agree with what was merged

**Branch**: `1983-gradle-projects-merge` | **Date**: 2026-12-20 | **Spec**: [spec.md](spec.md)
**Input**: Feature specification from `/specs/1983-gradle-projects-merge/spec.md`

## Summary

Four Gradle fixes and one merge fix (research R1–R7):

- **Projects (R1, R2):** `gradle/mod.rs` emits a component for each project the static reader reads, with no role (R8, superseded):
  - `pkg:maven/<group>/<name>@<version>` when the build gives them, else `pkg:generic/<name>`;
  - it cites its directory (through the `path+file://` marker) and its `build.gradle`;
  - it depends on its declarations, and the root depends on each included subproject by package URL.
- **Subject (R8):** decided at analyze as role `main-module`; superseded at implement time by no role, so no subject changes (`measurements/subject.md`).
- **Another subject (R3):** no new mechanism. Under another build system's subject, the existing orphan reason `foreign-build-system` applies once Gradle components cite `build.gradle`.
- **`compileOnly` (R4):** optional, with C122 `gradle-compile-only`.
- **Paths (R5):** a declaration cites its `build.gradle`. That removes the scan root's host path (#1843) and the directory occurrence with an empty hash.
- **Kotlin DSL (R6):** a configuration call that matches none of the extractor's three shapes, and is not a non-external call, becomes a C341 `gradle-notation-unread` record, and the log names `--gradle-resolve`.
- **Merge (R7):** after the deduplicator's annotation fold, C151 stays only on a design-tier component and C122 only on an optional one. For `pkg:maven`, optional ranks just below runtime, in the deduplicator and in the Maven reader's merge (one shared rule).

## Technical Context

**Language/Version**: Rust stable, workspace pin (`rust-toolchain.toml`, 1.98.1). No `+toolchain` on the gate.
**Primary Dependencies**: existing only: `regex`, `serde_json`, `tracing`, and `packageurl` through `Purl`. **Zero new Cargo dependencies.**
**Storage**: N/A (in-process per scan).
**Testing**: `cargo nextest`. A new suite `tests/gradle_projects_merge.rs` over `tests/fixtures/gradle_projects_merge/` (from `measurements/fixtures/`), and unit tests in `static_parser.rs`, `kotlin_dsl/build_script.rs` and `deduplicator.rs`. Loop:
- per step: a build-time subset (`--bins` plus the suite, as spec 1982 learned) and `cargo clippy --workspace --all-targets`;
- per story: one full nextest run;
- `scripts/corpus-diff-local.sh` before the PR;
- the gate once, at the end.

**Target Platform**: the scanner on Linux, macOS and Windows.
**Project Type**: CLI (the `waybill-cli` crate).
**Performance Goals**: no measurable change. Project components come from files the reader already reads, and the merge rule is per component.
**Constraints**:
- a scan writes nothing into its tree and reads nothing new outside it;
- documents change only as predicted, from the base binary's output against the head's (spec 1982's lesson), verified by a masked diff with controls;
- corpus goldens only through `public-corpus.yml` `regen_goldens`.

**Scale/Scope**: two readers (Gradle static, Kotlin DSL) and the deduplicator. No new field, property or value: C122 `gradle-compile-only`, C341 `gradle-notation-unread`, and `foreign-build-system` all exist.

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.* Constitution 4.2.0.

| Principle | Applies? | Status |
|---|---|---|
| I. Pure Rust, statically linked | No new dependency | Pass |
| II/III. Trace mode | Not touched | N/A |
| IV. Type-driven, no production `.unwrap()` | New code builds purls through `Purl`, without `unwrap` outside tests | Pass (clippy `unwrap_used`) |
| V. Specification compliance | purl-spec's `maven` type requires a namespace, so a project without a group is `pkg:generic` (A1); CycloneDX scope and SPDX relationships as today | Pass |
| VI. Three-crate architecture | Changes stay in `waybill-cli` | Pass |
| VII. Test isolation | New tests offline, with a fresh `HOME` | Pass |
| VIII. Completeness | Declarations become reachable through their project (#2089); unread Kotlin declarations are recorded (#2092) | Pass, strengthened |
| IX. Accuracy | No annotation contradicts its component (#2064, #2098); `compileOnly` is no longer runtime | Pass, strengthened |
| X. Transparency | An unreachable Gradle tree under another subject says why (`foreign-build-system`); no host path is written (#1843) | Pass |
| XI/XII. Enrichment | Not touched | N/A |

Post-design re-check: unchanged.

## Project Structure

### Documentation (this feature)

```text
specs/1983-gradle-projects-merge/
├── spec.md, plan.md, research.md (R1–R7, M1–M4), data-model.md, quickstart.md
├── contracts/gradle-projects-merge.md
├── measurements/fixtures/ (edges, edges-npm, lock, kts, groovy-control, dedup), measurements/scan.sh
└── checklists/requirements.md
```

### Source Code (repository root)

```text
waybill-cli/src/scan_fs/package_db/gradle/
├── mod.rs              # R1/R2: emit a project component per static-tier project; root → subprojects
└── static_parser.rs    # R4: compileOnly → Optional + C122; R5: cite <dir>/build.gradle; R1: group/version/name
waybill-cli/src/scan_fs/package_db/kotlin_dsl/
├── build_script.rs     # R6: unmatched configuration calls → C341 gradle-notation-unread
└── mod.rs              # R6: the log line naming --gradle-resolve
waybill-cli/src/resolve/deduplicator.rs   # R7: post-fold C151/C122 rule; pkg:maven optional rank
waybill-cli/src/scan_fs/package_db/maven.rs  # R7: merge_declared_scope calls the shared rank
waybill-cli/tests/gradle_projects_merge.rs   # NEW
waybill-cli/tests/fixtures/gradle_projects_merge/   # NEW
docs/ecosystems.md (Gradle, Kotlin DSL), docs/reference/sbom-format-mapping.md (C122/C151 merge notes), CHANGELOG.md, docs/development/spec-notes.md
```

**Structure Decision**: each reader fixes its own output (projects, paths, scope, unread records). The merge rule lives once, in the deduplicator, and the Maven reader reuses it rather than keeping its own ranking.

## Iteration and verification

- **Per user story:** red tests first, from the story's fixture; then the change; then a full nextest run.
- **Before the PR:**
  - base and head binaries over every committed Gradle document (research M3), operatorfabric-core, the quality corpus's two Gradle targets cloned at their pins, and the bench's `gradle-multi-project-medium`; every difference predicted or explained before the PR;
  - `scripts/corpus-diff-local.sh` (no Gradle target, so only merge-rule effects can appear);
  - `quality-corpus.yml` dispatched on the branch, with any moved band re-authored with its measurement.
- **The PR:** opens with the `public-corpus.yml` `regen_goldens` dispatch. Mutations run while it regenerates. Then the close-out, then a final read-only corpus run. No commit after it.

Mutations, decision points only:
- the project component's emission, identity (maven or generic), `depends` and `depends_ecosystem`;
- the root → subproject edges;
- `compileOnly` → optional, and its C122;
- the build-file citation;
- the Kotlin DSL unread rule and its non-external list;
- the post-fold C151 and C122 rules;
- the `pkg:maven` optional rank.

## Complexity Tracking

No constitution violations.
