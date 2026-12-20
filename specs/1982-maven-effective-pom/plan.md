# Implementation Plan: A Maven dependency's version and scope are what the effective POM gives it (Maven effective POM)

**Branch**: `1982-maven-effective-pom` | **Date**: 2026-12-20 | **Spec**: [spec.md](spec.md)
**Input**: Feature specification from `/specs/1982-maven-effective-pom/spec.md`

## Summary

The Maven reader builds only part of the effective POM, and it reads `<dependency>` elements Maven would not count. The fixes, all in `maven.rs` (research R1–R5):

- **Parent chain (R1):** in-tree POMs are registered for parent lookup under their effective coordinates. Today a parent that omits its `<groupId>` cannot be found, so its children's managed versions are lost. When a chain still stops at a parent outside the tree, the unresolved reason names it.
- **Managed scope (R2):** the effective POM keeps each managed entry's scope beside its version. A declaration without `<scope>` takes it, as Maven's model builder does.
- **Several declarations (R3):** a coordinate several modules declare takes the merged scope (`merge_lifecycle_scope`), independent of read order. C122 is dropped when the result is not optional.
- **Which dependencies count (R4, R5):**
  - A plugin's dependencies are dropped at parse time.
  - An active-by-default profile is folded into its POM.
  - Any other profile's dependencies are kept with the profile's id, and come out optional with a new C122 value, `maven-profile`. Its managed entries and properties are dropped.
  - The transitive walk skips non-default profile dependencies.

## Technical Context

**Language/Version**: Rust stable, workspace pin (`rust-toolchain.toml`, 1.98.1). No `+toolchain` on the gate.
**Primary Dependencies**: existing only: `quick-xml` (the POM parser), `serde_json`, `tracing`. **Zero new Cargo dependencies.**
**Storage**: N/A (in-process per scan).
**Testing**: `cargo nextest`. A new suite `tests/maven_effective_pom.rs` with one fixture directory per story under `tests/fixtures/maven_effective_pom/` (from `measurements/fixtures/`), plus unit tests in `maven.rs` for the parser routing, the managed scope and the merge. Loop:
- per step: a build-time subset, plus `cargo clippy --workspace --all-targets`;
- per story: one full nextest run;
- `scripts/corpus-diff-local.sh` before the PR;
- the gate once, at the end.

**Target Platform**: the scanner on Linux, macOS and Windows.
**Project Type**: CLI (the `waybill-cli` crate).
**Performance Goals**: no measurable change. R1 registers the same in-tree POMs it already reads, and R2 adds one map beside one that exists.
**Constraints**:
- a scan writes nothing into its root, and this spec adds no read outside it. The local-repository lookup is existing behaviour (A7);
- documents change only as predicted (research M2–M5), verified by a masked diff with controls (spec 1981's `check.py`);
- corpus goldens only through `public-corpus.yml` `regen_goldens`.

**Scale/Scope**: one reader (`maven.rs`, with `maven_sidecar.rs` sharing its parser), one new C122 value, and no new field or reason code.

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.* Constitution 4.2.0, unchanged since spec 1981.

| Principle | Applies? | Status |
|---|---|---|
| I. Pure Rust, statically linked | No new dependency | Pass |
| II/III. Trace mode | Not touched | N/A |
| IV. Type-driven, no production `.unwrap()` | New fields are typed (`Option<String>`, maps); no `unwrap` outside tests | Pass (clippy `unwrap_used`) |
| V. Specification compliance | Scope semantics follow Maven's model builder source (R2) and profiles guide (R4); CycloneDX `scope` and SPDX fields as today | Pass |
| VI. Three-crate architecture | Changes stay in `waybill-cli` | Pass |
| VII. Test isolation | New tests offline, fresh `HOME`, no privileges | Pass |
| VIII. Completeness | A versionless copy no longer stands in for a resolved module, and a chain that stops says where. A5 leaves a plugin's dependencies out, without a record. A Maven build fetches them, but they are the build tool's classpath, not the product's. That is the reading the Gradle reader already applies: its plugin classpath is resolved only with `--gradle-resolve-buildscript`, off by default. Every dependency of the project is still emitted (analyze K1). | Pass |
| IX. Accuracy | Scopes follow the effective POM and not read order; plugin classpaths are no longer claimed as the product's | Pass, strengthened |
| X. Transparency | A profile dependency says why it is optional (C122 `maven-profile`) | Pass |
| XI/XII. Enrichment | Fewer `@unknown` lookups; nothing new is sent | Pass |
| Strict boundaries | None touched | Pass |

Post-design re-check: unchanged.

## Project Structure

### Documentation (this feature)

```text
specs/1982-maven-effective-pom/
├── spec.md, plan.md, research.md (R1–R5, M1–M5), data-model.md, quickstart.md
├── contracts/maven-effective-pom.md
├── measurements/fixtures/ (chain, chain-explicit, chain-group-only, scope, scope-swapped, plugin, profile-mgmt, optional), measurements/scan.sh
└── checklists/requirements.md
```

### Source Code (repository root)

```text
waybill-cli/src/scan_fs/package_db/maven.rs
  parse_pom_xml            # R4: plugin dependencies dropped; profiles routed, folded or tagged
  PomDependency            # R4: `profile: Option<String>`
  EffectivePom             # R2: `managed_scopes`; R1: `missing_parent`
  build_effective_pom      # R2: scopes merged like versions; R1: records the missing parent
  pom_dep_to_entry         # R2: effective scope; R5: profile → Optional + C122 `maven-profile`; FR-003 reason
  read() source-tree loop  # R1: register by effective_self_coord; R2: filter on effective scope; R3: merge scopes
  bfs_transitive_poms      # R4: skip profile-tagged dependencies of upstream POMs
waybill-cli/tests/maven_effective_pom.rs          # NEW
waybill-cli/tests/fixtures/maven_effective_pom/   # NEW
docs/reference/sbom-format-mapping.md (C122 value), CHANGELOG.md, docs/development/spec-notes.md
```

**Structure Decision**: everything stays in the Maven reader. The parser decides which `<dependency>` elements exist, the effective POM decides versions and scopes, and the source-tree loop merges declarations. The deduplicator is not changed: the reader's merge uses its rule.

## Iteration and verification

- **Per user story:** red tests first, from the story's fixture, then the change, then the story's full nextest run.
- **Before the PR:**
  - `scripts/corpus-diff-local.sh`, every difference matched to M4;
  - `quality-corpus.yml` dispatched on the branch (`maven-guice`);
  - powsybl-core and guice, before and after (quickstart);
  - the bench prediction checked against `maven-multi-module-medium`.
- **The PR:** opens with the `public-corpus.yml` `regen_goldens` dispatch, then a final read-only corpus run. No commit after it.

Mutations after the PR opens, decision points only:
- the store key (`effective_self_coord` versus `self_coord`) and the recorded missing parent;
- the managed scope: storage, precedence, and own-scope-wins;
- the scope merge and the C122 drop;
- the parser's plugin and profile routing, the `activeByDefault` fold, and the profile's C122 value;
- the transitive walk's profile skip.

## Complexity Tracking

No constitution violations.
