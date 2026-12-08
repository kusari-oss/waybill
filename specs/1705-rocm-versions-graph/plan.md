# Implementation Plan: ROCm's shipped components have versions, and the graph reaches them

**Branch**: `1705-rocm-versions-graph` | **Date**: 2026-12-08 | **Spec**: [spec.md](spec.md)
**Input**: #1541, #1894, #1820, #1893. Base commit `0328ccb0`.

## Summary

Five changes, each measured in the fixture repository's CI before and after:

1. **A `therock` cataloger** reads `share/therock/therock_manifest.json`. It gives each of its ten submodules a commit-pinned forge identity. Its submodule paths let spec 1534's embedded-path attribution attach binaries built from them (mostly `rocm-libraries` and `rocm-systems`). Where an installed record is the same project, the record keeps its version and gains the pin as its source (Clarification 1).
2. **Renamed system libraries:** mostly delivered by (3), because their exported targets and pkg-config already name and version them (research R2). A rule specific to the renamed libraries only for those phase 1 finds unreached.
3. **File → package edges:** an attributed file's component depends on its single attributing package (Clarification 2).
4. **Bundled trees** join a same-named record only on evidence beyond the name, which phase 1 decides; otherwise a candidate is recorded.
5. **Nested components inherit** their container's non-runtime scope, with an `inherited` derivation.

## Technical Context

**Language/Version**: Rust stable, pinned by `rust-toolchain.toml` (1.98.1). No nightly; `waybill-ebpf` untouched. No `+toolchain` on the gate (#1189).
**Primary Dependencies**: existing only:
- `serde_json` (the manifest);
- the git-submodule reader's forge-PURL construction;
- `installed_lib::resolve`;
- `binary::embedded_paths`, `library_identity`;
- the spec 1533 test-scope pass;
- the parity extractors.

**Zero new Cargo dependencies** (FR-015).
**Storage**: N/A.
**Testing**: synthetic `waybill-fixture-*` trees for each story (#1893's and #1894's fixtures reproduce today); baselines at the base source; mutations; fixture-repository CI for every ROCm count.
**Target Platform**: Linux, macOS, Windows (the ROCm trees are Linux; the rules are platform-independent).
**Project Type**: CLI.
**Performance Goals**: no measurable change on non-TheRock trees. On the SDK, within the existing scan time's noise (measure-full's median of 3).
**Constraints**:
- byte-identical on trees without the manifest, renamed libraries, attributed files or scoped nests (SC-006);
- golden changes only where predicted (FR-014).

**Scale/Scope**: a new cataloger module, three joins or passes, two to four new or extended rows, measurement workflows in the fixture repository.

## Constitution Check

| Principle | Status |
|---|---|
| I/III. No guesses, fail closed | Pass. No version is inferred: the ROCm release is never a component version (Clarification 3), and renamed libraries get versions only from records. Joins happen only on measured evidence. |
| V. Native first | **Gate.** Research R4 lists the candidates. Phase 1 picks and cites them before any new row. |
| IX. Accuracy | Pass. Every identity, attribution, join and inherited scope records its derivation. |
| X. Transparency | Pass. Non-joins are recorded as candidates, and unattributed binaries are counted. |
| Pre-PR verification | The full gate, default features, plus the corpus run and the fixture repository's `measure-full` and `measure-wheels` at the branch. |

No violations.

## Project Structure

```text
specs/1705-rocm-versions-graph/
├── spec.md, plan.md, research.md, data-model.md, quickstart.md, tasks.md
├── contracts/document.md
└── measurements/
    ├── environment.md
    ├── baseline.md        # FR-001 counts on the SDK and three wheels, predicted then measured, at 0328ccb0
    ├── manifest.md        # FR-002: structure, the build-path to submodule mapping, record matches
    ├── sysdeps.md         # FR-003: per renamed library, what reaches it
    ├── bundled.md         # FR-004: per bundled tree, evidence beyond the name
    ├── native-audit.md    # FR-005
    ├── split.md           # FR-006
    ├── goldens.md         # FR-014: format and corpus goldens predicted to change, each with its reason
    ├── after.md           # SC-001 to SC-005, at the branch
    └── mutations.md
waybill-cli/src/scan_fs/package_db/therock/    # the cataloger: manifest → components, facts
waybill-cli/src/scan_fs/package_db/installed_lib/resolve.rs   # file → package edges
waybill-cli/src/scan_fs/binary/embedded_paths.rs (+ entry.rs) # submodule paths in attribution; bundled join or candidate
waybill-cli/src/scan_fs/mod.rs                 # the merge join (manifest ↔ record), after installed-library resolution
waybill-cli/src/cli/scan_cmd.rs                # the inherited-scope pass, after the CI/test-scope passes
waybill-cli/src/generate/…, parity/extractors/ # any new row
waybill-cli/tests/rocm_versions_graph.rs
docs/reference/sbom-format-mapping.md, docs/architecture/scanning.md, CHANGELOG.md, CLAUDE.md
(fixture repository) .github/workflows/census-1705.yml, census/rocm_1705.py
```

## Phases

1. **Measure**, in the fixture repository's CI at `0328ccb0`, on the SDK and the three wheels: FR-001 to FR-005, each count predicted first. Then the split (FR-006). **Stop and report if the split changes.** Baselines for the synthetic trees.
2. **US3 (and US2):** the file → package edge, then any renamed-library rule phase 1 requires.
3. **US1:** the `therock` cataloger, the record merge, and submodule paths in attribution.
4. **US5:** the inherited-scope pass.
5. **US4:** the bundled join or candidate.
6. **After:** fixture CI at the branch (SC-001 to SC-005), mutations, docs, gate, PR, corpus, golden changes listed.

## Risks

- **Monorepo attribution is coarse.** `rocm-libraries@<sha>` identifies the source exactly, but not as the project a vulnerability database keys on. Where a library has an installed record, the record's version stays primary (Clarification 1). The commit pin is provenance, and the spec says so.
- **Wheel layout.** The manifest's location in a wheel (`_rocm_sdk_core/share/therock/…`) is measured, not assumed.
- **Golden churn.** Corpus targets have no TheRock manifest and few attributed files. Predicted changes: format goldens with exported targets (#1894's shape) and any with scoped nests. Listed in phase 1.
- **Scope inheritance order.** It must run after every pass that scopes a container: after the CI- and test-scope passes and the propagation. A test pins it.

## Complexity Tracking

None.
