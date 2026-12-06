# Implementation Plan: The root does not change because a reader was lost

**Branch**: `1695-root-when-reader-lost` | **Date**: 2026-12-05 | **Spec**: [spec.md](spec.md)
**Input**: Feature specification from `specs/1695-root-when-reader-lost/spec.md`

## Summary

One pass, run once per scan after the archive merge and before the first root selection, compares each main module's own directory with the unseen projects the scan's lost-reader records stand for, and marks every main module that does not contain them all with an internal, never-emitted annotation naming the lost readers. The rule ladder reads that mark as it already reads the internal scan-root flag: a marked module is not a candidate for any rule that infers from what the scan found, and is listed among the projects not chosen. When the ladder falls back because of a mark, the existing root-selection record gains the lost readers' names.

Because the decision travels on the components, the 11 places that consult the ladder need no new argument and cannot disagree.

## Technical Context

**Language/Version**: Rust stable, pinned by `rust-toolchain.toml` (1.98.1). No nightly; `waybill-ebpf` untouched. No `+toolchain` on the gate (#1189).
**Primary Dependencies**: existing only: `generate::root_selector`, spec 1692's `scan_fs::catalog::failures`, `serde_json`, `tracing`. **Zero new Cargo dependencies** (FR-015).
**Storage**: N/A. In process per scan.
**Testing**: `cargo nextest` (unit tests in `root_selector`, integration tests on the binary), parity extractors, the format and corpus goldens, baselines saved at the base commit, a corpus census without a named root, mutation tests.
**Target Platform**: Linux, macOS, Windows.
**Project Type**: CLI (single workspace; change confined to `waybill-cli`).
**Performance Goals**: none. The pass is linear in main modules times lost-reader records, and does nothing when no reader was lost.
**Constraints**: a scan with no lost reader is byte-identical (FR-014); no flag, variable or log line changes (FR-015).
**Scale/Scope**: 1 new pass, 1 internal annotation key, 1 optional field on the root-selection record, the ladder's candidate filter, and (R3) an internal location hint from the cargo reader.

## Constitution Check

*GATE: checked before Phase 0 and again after Phase 1.*

| Principle | Status |
|---|---|
| I. Pure Rust, statically linked | Pass. No new dependency. |
| III. Fail closed | Pass. When the scan cannot tell whether a survivor is the subject, it does not guess: the placeholder is the existing "no confident subject" answer. |
| IV. Type-driven correctness | Pass. Known gap, failure and ran-without-input are told apart through spec 1693's `Loss`, matched exhaustively. |
| V. Specification compliance | Pass. The root is the native `metadata.component` / `DESCRIBES` / root element in each format; the reason rides the existing root-selection record. No new row. |
| VI. Three-crate architecture | Pass. Everything is in `waybill-cli`. |
| VII. Test isolation | Pass. Fixtures written by the tests, `waybill-fixture-*` names, `--offline`. |
| VIII, IX. Completeness, accuracy | **This feature fixes an accuracy defect**: a document whose subject depended on which reader failed. No component is added or removed. |
| X. Transparency | Pass. The document says the root was not inferred and why. The new annotation is internal and stripped at every emission site, as the scan-root flag is. |
| Pre-PR verification | The full gate, default features. |

No violations; Complexity Tracking is empty.

**Post-design re-check:** one spec edit (R3): FR-010 said this change alters nothing a reader records. The cargo reader gains an internal hint that never reaches a document; without it a Rust project at the scan root could not be recognised as being there, and User Story 2's first scenario would fail for cargo. The spec's wording is corrected to "no document from a scan with no lost reader changes".

## Project Structure

### Documentation (this feature)

```text
specs/1695-root-when-reader-lost/
├── plan.md, research.md, data-model.md, quickstart.md
├── contracts/root-selection.md
├── checklists/requirements.md
├── measurements/          # locations.md, census.md (+ census.sh), baseline.md, callers.md, mutations.md, mutate.py
└── tasks.md               # /speckit-tasks
```

### Source Code (repository root)

```text
waybill-cli/src/
├── generate/root_selector.rs    # own_directory(); mark_uncontained(); the ladder skips marked modules;
│                                # RootSelectionResult.lost_catalogers; the internal key is stripped
├── scan_fs/package_db/cargo.rs  # internal manifest-directory hint on cargo main modules (R3)
├── cli/scan_cmd.rs              # one call to mark_uncontained, after archive::descend, before the first selection
└── generate/{cyclonedx/metadata.rs, spdx/annotations.rs, spdx/v3_annotations.rs}
                                 # the root-selection record gains `lost-catalogers` when set
waybill-cli/tests/
├── root_when_reader_lost.rs     # NEW: baselines, controls, three formats agree, three scans identical
└── fixtures/root_when_reader_lost/   # NEW: baselines saved at the base commit
docs/reference/sbom-format-mapping.md   # the root-selection row: the new field
docs/architecture/scanning.md, CHANGELOG.md (### Fixed), CLAUDE.md (one line, by hand)
```

**Structure Decision**: the rule lives beside the ladder it guards, in `root_selector.rs`. No new module.

## Phases

1. **Measure** (FR-001 to FR-005, SC-000): what each main-module reader records as a location; the census of rules and roots on the corpus without a named root; one baseline pair per inferring rule plus the reproduction and the stray-lockfile cases; which reasons carry a file; whether the 11 consumers can disagree today. Committed before any production change.
2. **Location**: `own_directory()` and the cargo hint. Nothing observable changes; baselines and census identical.
3. **The rule**: the marking pass and the ladder's filter, with unit tests. Then the one call in the scan command. The baselines for trees with a lost reader change here, each to a root predicted before the run.
4. **The record**: `lost-catalogers` in three formats, the mapping doc.
5. **Verify**: mutations, the census again, the full gate, the corpus run on the branch.

## Risks

| Risk | Mitigation |
|---|---|
| A consumer selects a root from components the pass never marked | The pass runs once on the scan's component list before the first selection; every later consumer reads that list. A test asserts the call's place in `scan_cmd.rs`; the three-formats-agree check runs on every test tree. |
| `--project-discovery` and `sbom edit` rebuild or filter the component list | Phase 1 (FR-005) lists what each does to main modules; marks are annotations on the components and survive filtering. |
| The archive merge adds failures after an inner scan chose its marks | Marks are computed once, on the outer scan, after the merge; inner scans' marks are not used (the inner scan's root is not a document root). |
| A project's directory is derived wrongly and it keeps a root it should lose | `own_directory` returns "unknown" unless the reader's record is one the measurement classified as reliable; unknown contains nothing. |
| The corpus goldens pass while an inferring rule changed | They cannot show it (every corpus scan names its root). SC-003's census is the control, saved in phase 1. |
| Documents are also produced by entry points other than `sbom scan` (from an attestation or a trace) | They carry no lost-reader records, so nothing is marked and nothing changes. |
| `--split` gives a subproject the placeholder as its own document's root | A split document's root is unchanged by this feature (spec FR-009). Phase 1 measures how split chooses it; if it goes through the ladder's inferring rules, split's selection ignores the mark. A baseline covers `--split` on a lost-reader tree. |
| The cargo hint of a crate inside an opened archive is read as a path in the outer tree | The location function ignores the hint on a component whose recorded source path is inside an archive (`!/`); such a project's directory is derived from its rewritten source path as for any other reader. Unit-tested. |
| The record's new field breaks a consumer parsing the root-selection value | The field is added only when a reader was lost, which today already changes the document (C255). |

## Complexity Tracking

None.
