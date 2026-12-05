# Implementation Plan: Cataloger errors recorded in the document, and cargo and npm on the interface

**Branch**: `1692-cataloger-errors` | **Date**: 2026-12-05 | **Spec**: [spec.md](spec.md)
**Input**: Feature specification from `specs/1692-cataloger-errors/spec.md`

## Summary

`CatalogError` gains a kind (recoverable, fatal), a reason from a closed enum and an optional file; it can no longer be built without them. The dispatcher returns a fatal error to `read_all`, which ends the scan as cargo's error does today, and collects every recoverable loss (a returned error, an undeclared fact, a registration that failed to build) as a failure record. The records travel to the three emitters as a named field, the way spec 1683's C252 does, and are emitted as new row C255 `waybill:cataloger-failures`. The same records produce one new graph-completeness reason code, from which spec 1677's coverage decision already derives the per-ecosystem claims, and one new input that withholds the root claim. cargo and npm implement `Cataloger`; cargo's error is fatal, npm's is recoverable, and cargo's divergence records become a declared fact.

## Technical Context

**Language/Version**: Rust stable, pinned by `rust-toolchain.toml` (1.98.1). No nightly; `waybill-ebpf` untouched. No `+toolchain` on the gate (#1189).
**Primary Dependencies**: existing only: specs 1689/1690's `scan_fs/catalog`, `generate/graph_completeness`, `generate/cyclonedx/compositions`, `serde_json`, `thiserror`, `tracing`. **Zero new Cargo dependencies** (FR-019).
**Storage**: N/A. In process per scan.
**Testing**: `cargo nextest` (unit tests in `scan_fs/catalog`, `read_all_with` tests, integration tests on the binary), parity extractors, the format and corpus goldens, baselines saved at the base commit, mutation tests.
**Target Platform**: Linux, macOS, Windows.
**Project Type**: CLI (single workspace; change confined to `waybill-cli`).
**Performance Goals**: none new.
**Constraints**: every document byte-identical except from a tree with a v1 `package-lock.json` (FR-018); no flag, variable or existing log line changes (FR-017); the fatal path's stderr and exit status are byte-identical (FR-013).
**Scale/Scope**: 2 readers migrated (20 on the trait); 1 new catalog row; 1 new reason code; about 30 files touched, 13 of them the emitter plumbing C252 touched. `SharedPilotOutput` 20 → 18 fields.

## Constitution Check

*GATE: checked before Phase 0 and again after Phase 1.*

| Principle | Status |
|---|---|
| I. Pure Rust, statically linked | Pass. No new dependency. |
| III. Fail closed | Pass. The fatal kind keeps "no document" for cargo; a recoverable loss is never silent. |
| IV. Type-driven correctness | Pass. Kind and reason are constructor arguments and the reason is an enum, so FR-011's rule is enforced by the compiler; `covers()` and the reason codes are matched exhaustively where they are consumed. |
| V. Specification compliance | Pass. Native fields first: CycloneDX `compositions` and the SPDX completeness constructs carry the claim; the row carries only what no native field can (which reader, why, which file). |
| VI. Three-crate architecture | Pass. Everything is in `waybill-cli`. |
| VII. Test isolation | Pass. Fixtures are written by the tests with `waybill-fixture-*` names; no network. |
| VIII, IX. Completeness, accuracy | Pass. No component is added or removed; a claim of completeness that was false is withdrawn. |
| X. Transparency | **This feature closes a gap**: npm's whole-reader skip on a v1 lockfile leaves no trace in the document today. |
| Pre-PR verification | The full gate, default features. |

No violations; Complexity Tracking is empty.

**Post-design re-check:** unchanged. One addition to watch: `waybill:graph-completeness` changes value on a v1-lockfile tree (a new reason code). It is the same document that already changes, and it is what keeps FR-009 true by construction.

## Project Structure

### Documentation (this feature)

```text
specs/1692-cataloger-errors/
├── plan.md, research.md, data-model.md, quickstart.md
├── contracts/errors.md
├── checklists/requirements.md
├── measurements/          # consumers.md, baseline.md, silent-drops.md, corpus-v1.md, mutations.md, mutate.py
└── tasks.md               # /speckit-tasks
```

### Source Code (repository root)

```text
waybill-cli/src/scan_fs/
├── catalog/
│   ├── mod.rs                 # CatalogError {kind, reason, file}; Reason; Cataloger::covers()
│   ├── failures.rs            # NEW: CatalogFailure, relative-path rule, wire(), ecosystems_of()
│   ├── dispatch.rs            # finalize_all -> Result<CatalogOutputs, CatalogError>; collects failures
│   ├── builtin.rs             # + cargo, npm
│   ├── facts.rs               # DECLARED_FACTS + cargo::DIVERGENCES
│   └── testing.rs             # synthetic recoverable / fatal / registration-failing catalogers
├── package_db/
│   ├── mod.rs                 # PackageDbError::Catalog; pilot loses .cargo/.npm; registration failures recorded; DbScanResult.cataloger_failures
│   ├── cargo.rs               # impl Cataloger (fatal error; DIVERGENCES fact)
│   ├── npm/mod.rs             # impl Cataloger (recoverable error, own warning kept)
│   └── <18 readers>           # one line each: covers()
├── archive/merge.rs           # rule for cataloger_failures (append, path through the mount)
└── mod.rs                     # ScanResult.cataloger_failures
waybill-cli/src/cli/scan_cmd.rs                     # failures -> wire string -> ScanArtifacts
waybill-cli/src/generate/
├── mod.rs                                          # ScanArtifacts.cataloger_failures; coverage() input
├── graph_completeness/{mod.rs,reason_codes.rs}     # ReasonCode::CatalogerFailed
├── cyclonedx/{compositions.rs,metadata.rs,builder.rs,mod.rs}
└── spdx/{annotations.rs,v3_annotations.rs,v3_document.rs,…}   # the C252 call sites
waybill-cli/src/parity/extractors/                  # C255
docs/reference/sbom-format-mapping.md               # C255 row
waybill-cli/tests/cataloger_errors.rs               # NEW: baselines, v1 lockfile + control, fatal cargo, split, edit, archive
waybill-cli/tests/cataloger_reachability.rs         # 20 readers; no kind-less constructor; every Reason documented
waybill-cli/tests/fixtures/cataloger_errors/        # NEW: saved at the base commit
```

**Structure Decision**: failures get their own file in `catalog/`; the emitters receive them as a named field (C252's path), because #1834 has not yet moved emitters onto the fact channel.

## Phases

**Phase A, measure (no code).** FR-001: `consumers.md`, `silent-drops.md`, `corpus-v1.md`. `tests/cataloger_errors.rs` is written first and run at the base commit with an update variable to save `baseline.md`'s documents, warnings, stderr and exit statuses. It also establishes which fixture tree carries the root `complete` claim (the control for SC-001).

**Phase B, the error type.** `Reason`, the kind, `CatalogError::{recoverable, fatal, at}`; `new` removed. `finalize_all` returns a fatal error and collects failures; `failures.rs`. Unit tests with synthetic catalogers. No reader moves; goldens unchanged.

**Phase C, the document.** `DbScanResult` → `ScanResult` → `ScanArtifacts` → three emitters; C255 row and extractor; `ReasonCode::CatalogerFailed`; the root-claim input; `covers()` on the 18. Tested through `read_all_with` and a test-only cataloger list. Goldens unchanged (no built-in fails yet).

**Phase D, migrate.** cargo (fatal, fact), then npm (recoverable), by spec 1689's recipe; both pinned. After each: the saved baselines, then the goldens.

**Phase E, verify.** Reachability test, mutations (SC-010), gate, corpus dispatch, the follow-up issue (npm per-project skip), docs (`sbom-format-mapping.md`, the consumer guide's completeness section if it lists reason codes), CHANGELOG (`### Fixed`: a skipped npm reader is now stated), CLAUDE.md, T030 tick.

## Risks

| Risk | Mitigation |
|---|---|
| The fatal message is rendered twice or differently once it passes through `CatalogError` (#748) | The fatal error stores the source's rendered text and exposes no `source()`; the existing chain test is extended, and stderr is compared with the base-commit baseline |
| cargo's error now surfaces at a different point in `read_all`, changing which warnings precede it | Accepted for order (spec, Edge Cases); the baseline compares the error text and exit status, and the sorted warning set |
| The corpus holds a v1 lockfile, so goldens change | Measured in Phase A with a prediction per file; SC-005 covers it |
| A new reason code is missed by a `_ => {}` arm in `compositions.rs` (the trap its own comment describes) | Both functions get an explicit arm; a test asserts a failed ecosystem is degraded in each; mutation removes each arm |
| npm's own warning is lost or duplicated | Existing tests assert its text; the baseline pins the full warning set plus exactly one new line |
| `--split` documents or `sbom edit` drop the row | Tested in `cataloger_errors.rs` |
| A failure record leaks an absolute path | One function builds the relative path; a record whose file is outside the root carries none; SC-008's test uses a canonicalised temp root |

## Complexity Tracking

None.
