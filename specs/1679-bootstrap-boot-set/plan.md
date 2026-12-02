# Implementation Plan: A bootstrap GHC's boot libraries as build-only components

**Branch**: `1679-bootstrap-boot-set` | **Date**: 2026-12-02 | **Spec**: [spec.md](spec.md)
**Input**: Feature specification from `specs/1679-bootstrap-boot-set/spec.md`. Refs #1759.

## Summary

Under `--nix-closure`, a bootstrap GHC's boot libraries become components only when one is a closure member or a present one reaches it (specs 1671 and 1655). Its `Cabal` is in neither group, so it is absent from the inventory along with 52 other libraries: 56 across the five closure goldens, a `Cabal` among them on four (slack-web already holds its own).

**The change.** One step, `add_bootstrap_sets`, in `resolve::boot_library_edges`, after spec 1674's `add_whole_set`.
- **What it adds:** for each bootstrap compiler C219 names that the table holds, every library of that release with a version for the closure's system, unless a component already holds its purl.
- **How:** it builds each component exactly as spec 1674 does (`closure_identity::compiler_supplied_component`), which gives C218 = the bootstrap compiler's label and tier `build`.
- **What existing passes do:**
  - spec 1653's edge step draws the components' dependency edges and C247;
  - spec 1671's role pass marks them not in the artifact (`excluded`, C203 `bootstrap-compiler`);
  - `type_artifact_absent_edges` types the edges into them as build dependencies.

Nothing else changes.

**Measured basis** (research R1–R4):
- 56 components are added, all bootstrap.
- 53 libraries share a purl with a runtime boot library of the project compiler and are left alone.
- The bootstrap compiler builds the project GHC, hadrian and about twenty Hackage packages, and is never in the runtime closure.
- Its `Cabal` is linked into hadrian, and it runs `configure` for every package it builds. This is derived; nixpkgs' builder was read at nixos-unstable.

**Spec amendment** (research R6): FR-004 is narrowed to "no component that is not build-only gains a dependency on an added one". The earlier "either direction" wording contradicted spec 1655's existing outward edges.

## Technical Context

- **Language/version**: Rust stable, pinned by `rust-toolchain.toml` (1.98.1). No nightly; `waybill-ebpf` untouched. No `+toolchain` on the gate (#1189).
- **Primary dependencies**: existing only.
  - Milestone 966's `boot_table` (versions by release and system).
  - Spec 1653's `boot_dependencies` (the library list and edges).
  - `ClosureCompilers` (`seen`, `project`, `system`).
  - `closure_identity::compiler_supplied_component`.
  - `tracing`.
  - **Zero new Cargo dependencies** (FR-010).
- **Storage**: N/A. Both tables are already embedded. There is no scan-time network, store or package-database read (Assumption 1).
- **Testing**:
  - Unit tests in `boot_library_edges.rs`, beside spec 1674's `add_whole_set` tests, with synthetic `ClosureCompilers`.
  - One end-to-end test in the closure test family, with a stub `nix` serving a synthetic `waybill-fixture-*` closure that has a project and a bootstrap GHC. It checks parity across the three formats through `common::parity::assert_parity`.
  - Mutation tests of the selection.
  - A new corpus invariant, I16.
  - Goldens regenerated only through the `public-corpus.yml` dispatch, against predictions written beforehand.
- **Target platform**: all hosts. The step reads only the closure's `system`. The goldens are `x86_64-linux`.
- **Project type**: CLI (`waybill sbom scan --nix-closure`).
- **Performance**: at most one table lookup per library per bootstrap compiler (35–37 on the corpus). No measurable cost.
- **Constraints**:
  - Documents without `--nix-closure`, or with no bootstrap compiler, are byte-identical (FR-006).
  - No present component changes (FR-003, SC-003).
- **Scale**: one bootstrap compiler per closure on the corpus. The code iterates `seen`, so several are supported.

## Constitution Check

| Principle | Check | Status |
|---|---|---|
| I. Pure Rust, statically linked | No new dependency. | Pass |
| III. Fail closed | A release the table lacks adds nothing (FR-005). A library with no version for the system is skipped. No release or version is guessed. | Pass |
| IV. Type-driven | Uses the existing `GhcRelease`, `ArtifactPresence::NotInArtifact` and `ScopeEvidence::BootstrapCompiler`. No new strings stand in for types. No `.unwrap()` in production. | Pass |
| V. Specification compliance | CycloneDX `excluded`, SPDX 2.3 `BUILD_TOOL_OF`/`BUILD_DEPENDENCY_OF` and SPDX 3 `usesTool`/`scope: build` are the native constructs spec 1671 already emits. No new catalog row: C203, C218 and C247 cover the components. | Pass |
| VII. Test isolation | Synthetic `waybill-fixture-*` closures and a PATH stub `nix`. No network. The corpus runs only in CI. | Pass |
| VIII. Completeness | Closes a gap in the build-time inventory: the bootstrap compiler's full boot set, about 56 components. | Pass |
| IX. Accuracy | Added components are build-only by role, the decision spec 1671 already made with evidence. A purl the project compiler holds at runtime is never demoted (FR-003). Shared-version labelling: research R2. | Pass |
| X. Transparency | Each added component carries C218 (which compiler), C203 (why build-only) and C247 (where its edges came from). The INFO summary gains a `bootstrap_set` count. | Pass |
| XII. External data sources | None at scan time. hadrian's `.cabal` and nixpkgs' builder were read during research only, pinned by sha256. | Pass |

No violations. **Post-design re-check:** unchanged. The design adds one step and reuses three existing passes.

## Project Structure

### Documentation (this feature)

```text
specs/1679-bootstrap-boot-set/
├── spec.md
├── plan.md                  # this file
├── research.md              # R1–R7
├── data-model.md
├── quickstart.md
├── contracts/
│   ├── bootstrap-set.md     # which libraries become components, how they are marked
│   └── invariant-i16.md     # the corpus check
├── checklists/requirements.md
├── measurements/
│   ├── boot_sets.py         # spec 1a probe (python3 -I -B)
│   ├── boot-sets.txt        # its output, inputs pinned by sha256 (R1, R2)
│   ├── closure_inputs.py    # spec 1b probe (python3 -I -B)
│   ├── closure-inputs.txt   # its output (R3, R4)
│   ├── r4-sources.md        # the two fetched files, sha256 and quoted lines (R4)
│   └── (golden predictions and the regenerated diff, during implementation)
└── tasks.md                 # /speckit-tasks
```

### Source Code

```text
waybill-cli/src/resolve/boot_library_edges.rs
    + fn add_bootstrap_sets(...)         after add_whole_set, before edge drawing
    + BootEdgeSummary.bootstrap_set      count for the INFO line
    + unit tests (s1679_*)
waybill-cli/src/cli/scan_cmd.rs
    INFO line gains `bootstrap_set`      (the pass is already closure-only)
waybill-cli/tests/corpus_harness_195/    I16 (invariant code, must-pass registry row)
waybill-cli/tests/<closure test file>    s1679 end-to-end test (stub nix, three formats)
docs/reference/sbom-format-mapping.md    C203 / C218 text: the bootstrap set is complete
CHANGELOG.md, CLAUDE.md (Recent Changes)
waybill-cli/tests/fixtures/public_corpus/nix-closure-*/   regenerated (15 files)
```

**Structure decision**: one new function in the module that already owns spec 1655's and spec 1674's additions. Scope comes from spec 1671's existing pass, not from new code (research R5).

## Complexity Tracking

None.
