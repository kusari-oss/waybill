# Implementation Plan: The subject of a document and what it reaches (#2022, #1980, #2014)

**Branch**: `1972-subject-and-reach` | **Date**: 2026-12-17 | **Spec**: [spec.md](spec.md)
**Input**: Feature specification from `specs/1972-subject-and-reach/spec.md`

## Summary

Four changes, one per user story:
- **US1 (#2022):** in a directory scan, a JAR is the subject only when its artifactId is the scan's target name, or when it is `<root>/target/<artifactId>-<version>.jar`. An image scan takes no JAR as its subject. Only the chosen JAR leaves the components.
- **US2 (#1980):** a JAR subject is one package in all three formats, named by its package URL.
- **US3 (#2014):**
  - every root reaches the scan's main modules;
  - the flat attach applies when the scan is an image or has no main module, whatever the root's own edges.

  Naming the root then changes nothing.
- **US4:**
  - flake inputs referenced in their lock are `reachable-only-through-unemitted-package`;
  - a `go.mod`'s `// indirect` requirements are `unresolved-indirect-require`;
  - a reachable component carries no orphan reason.

Research: [research.md](research.md).

## Technical Context

**Language/Version**: Rust stable, pinned by `rust-toolchain.toml` (1.98.1). No nightly; `waybill-ebpf` untouched. No `+toolchain` on the gate (#1189).
**Primary Dependencies**: existing only: `serde`/`serde_json`, `tracing`. **Zero new Cargo dependencies.**
**Storage**: N/A. All state is in process per scan.
**Testing**: cargo-nextest (the gate), integration suites under `waybill-cli/tests`, the corpus through `public-corpus.yml`.
**Target Platform**: Linux, macOS, Windows (the gate's three lanes).
**Project Type**: CLI (`waybill sbom scan`).
**Performance Goals**: none new. The root-edge set is computed once per document instead of four times.
**Constraints**: documents change only as predicted (FR-012); corpus goldens only through one `regen_goldens` dispatch.
**Scale/Scope**: 388 committed CycloneDX documents (and their SPDX twins), 28 corpus targets.

## Constitution Check

| Principle | Result |
|---|---|
| I. Pure Rust | Pass. No dependency. |
| III. Fail Closed | Pass. Nothing new can fail. |
| IV. Type-Driven Correctness | Pass. The flat-attach decision becomes one computed boolean on `DocumentGraph`, read by every consumer, instead of four copies of an edge test. The scan mode reaches the Maven reader as `ScanMode`, not a string. |
| V. Specification Compliance | Pass. CycloneDX `dependencies` references resolve to components (FR-005, checked over every committed document); SPDX `documentDescribes` and the SPDX 3 root name a package the document contains. No new `waybill:` key is emitted; the one new key is internal. |
| VII. Test Isolation | Pass. New fixtures use synthetic `waybill-fixture-*` names. |
| VIII. Completeness | Pass, improved. JARs the rules removed are listed again (three in the census Cellar). The 223 project-less documents keep every root target. |
| IX. Accuracy | Pass, improved. The root no longer claims to depend on a scan's stray components when the scan has projects, and a directory is no longer described as one of its JARs. |
| X. Transparency | Pass, improved. Every unreachable non-file component in a scan with projects carries a true reason, and a reachable one carries none. |

Re-checked after Phase 1: no change.

## Design

### US1: the scan-target rules (`scan_fs/package_db/maven.rs`)

- `MavenCataloger::finalize` passes `ctx.scan_mode` to `finalize` (new parameter `scan_mode: ScanMode`).
- `ScanMode::Image`: no rule applies; every primary coordinate is a component, and the fact is never set.
- `ScanMode::Path`: a primary is the scan target when either:
  - `target_name_matches` (unchanged); or
  - it is unclaimed, its file stem is `<artifactId>-<version>`, and its parent is a directory named `target` whose own parent is the scan root (new `jar_is_root_target_output(path, root)`; replaces `jar_is_under_maven_target_dir` at this site).
- Only the first match is removed and recorded; a later match stays a component (DEBUG line in place of today's WARN).
- `is_unclaimed_fat_jar`, `is_executable_unclaimed_jar` and their helpers go, unless something else uses them (check by search at T008).

### US2: the subject in each format

- `graph_completeness/document.rs::target_ref_for`: `ResolvedRootSubject::MavenCoord` gives the coordinate's package URL (from `subject.scan_target_coord`).
- `cyclonedx/metadata.rs`: a coordinate subject's `bom-ref` is its package URL.
- `spdx/document.rs`: the subject match gains a `MavenCoord` arm. It synthesizes a package from the coordinate (`SpdxId::for_purl`, name `<artifact>`, version, package URL) and uses it for `documentDescribes`. `synthesize_root` is generalized, or a sibling is added beside it.
- `spdx/v3_document.rs::pick_root_iri`: the same, for a package element with the IRI the document uses for a package URL. `m158_target_ref` (already `pkg:maven/…`) maps to it.

### US3: what the root reaches

- `graph_completeness/document.rs::for_document` computes, once:
  - `root_main_modules: Vec<String>`. With the override active, it is the retained main modules. Otherwise it is every component with `waybill:component-role = main-module` except the selected subject, in component order.
  - `attaches_graph_tops: bool`: `subject.target_kind == ExplicitImage`, or no component of the *input* (pre-demotion) components is a main module. Computed by `root_edges::attaches_graph_tops`.
- Both go on `DocumentGraph`. `workspace_peer_edges` and `build_workspace_peer_edges` are removed: the root → main-module edges supersede them.
- `root_edges.rs`: `fallback_open` is replaced by the boolean. `synthesized_root_targets` and `root_targets` take `attach: bool`. Graph-tops are computed as today (`parent_purl` none, no relationship targets them).
- **Consumers.** Each takes `root_main_modules` and `attaches_graph_tops` from its `for_document` result and builds root edges with its own root reference through `anchor_retained_mainmod_edges`:
  - the graph-completeness classifier;
  - the orphan classifier, through `for_document`;
  - CycloneDX (`builder.rs`, `dependencies.rs`);
  - SPDX 2.3, whose own root → retained and root → loser pushes are removed;
  - SPDX 3.
- `--split` builds each document through the same builders, so a projected document follows the same rule over its own components.

### US4: labels (`generate/orphan_reason.rs`, Go reader)

- **Step 2a**: a reachable component loses `waybill:orphan-reason` (FR-013).
- **Flake arm**: before `UnreferencedLockNode`, the classifier checks whether a component sourced from a `flake.lock` is referenced. It is referenced if it carries `nix::ROOT_INPUT_KEY`, or if a relationship targets it from a component sourced from the same `flake.lock`. A referenced component gets `ReachableOnlyThroughUnemittedPackage`; an unreferenced one keeps `UnreferencedLockNode`. `classify_orphans` gains the relationships it needs, or a precomputed referenced set.
- **Go arm**: a component carrying the internal `waybill:go-indirect-require` is `UnresolvedIndirectRequire` whatever its siblings, ahead of the `("golang", true)` arm.
- **Go reader** (`golang/legacy.rs`, after `build_entries_from_go_module_with_lookup`): it marks entries whose path and version equal a `doc.requires` entry with `indirect`, after replace. `merge_shared_module_entry` keeps the marker if either side has it.
- The key is registered `Internal` in `waybill-common/src/types/annotation_keys.rs`. No catalog row: internal keys have none (spec 1955).

### Documentation

- `docs/reference/sbom-format-mapping.md`:
  - C45's values `reachable-only-through-unemitted-package` (flake inputs) and `unresolved-indirect-require` (a `go.mod`'s `// indirect` requirement);
  - C69's `maven-scan-target-coord` (directory scans only);
  - the root-edge rule wherever spec 1537's gate is described.
- `docs/ecosystems.md` (Maven scan targets), CHANGELOG, CLAUDE.md "Recent Changes".

## Project Structure

### Documentation (this feature)

```text
specs/1972-subject-and-reach/
├── spec.md
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/
│   ├── subject-and-reach.md
│   └── orphan-labels.md
├── measurements/
│   ├── flat_attach_census.py
│   ├── predict.py          (T002)
│   ├── check_diff.py       (T003)
│   └── check_caliptra.py   (T030)
└── tasks.md
```

### Source Code (repository root)

```text
waybill-cli/src/
├── scan_fs/package_db/maven.rs                 US1
├── scan_fs/package_db/golang/legacy.rs         US4 (marker)
├── generate/root_edges.rs                      US3
├── generate/graph_completeness/{document,mod}.rs   US2, US3
├── generate/cyclonedx/{builder,dependencies,metadata}.rs   US2, US3
├── generate/spdx/{document,v3_document}.rs     US2, US3
├── generate/orphan_reason.rs                   US4
waybill-common/src/types/annotation_keys.rs     US4 (internal key)
waybill-cli/tests/subject_and_reach.rs          new suite (all stories)
waybill-cli/tests/cdx_validity.rs               FR-005 over every document
```

**Structure Decision**: existing modules only. One new integration suite, `subject_and_reach.rs`, with baselines saved at the base commit under `tests/fixtures/subject_and_reach/` (`WAYBILL_UPDATE_SUBJECT_AND_REACH`).

## Complexity Tracking

None.
