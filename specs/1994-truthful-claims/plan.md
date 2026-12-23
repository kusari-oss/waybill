# Implementation Plan: truthful claims and flags (#1339, #1864, #1978, #1982, #1876, #1863)

**Branch**: `1994-truthful-claims` | **Date**: 2026-12-23 | **Spec**: [spec.md](spec.md)
**Input**: Feature specification from `specs/1994-truthful-claims/spec.md`

## Summary

- **US1 (#1864):** a `PartialLoss` outcome beside `KnownGap` (R1). rpm, Homebrew, pacman and helm return their partial losses; each is a C255 record with a reason per kind; C105 `cataloger-input-partial`; C104 `partial`; the compositions lower the root's claim.
- **US2 (#1339):** a partly read hpack manifest marks its project `DependenciesUnread::Declarations` and adds C105 `manifest-partial` (R2).
- **US3:**
  - `--tier=source-and-binary` keeps `analyzed` (R4, #1982);
  - the `--split` fallback writes into `--output-dir` (R5, #1876);
  - `--include-legacy-rpmdb` errors, and its variable warns (R6, #1863).
- **US4 (#1978):** the opkg scan ambiguity becomes a document fact, C347 (R3).

## Technical Context

**Language/Version**: Rust, pinned by `rust-toolchain.toml`
**Primary Dependencies**: existing only. Zero new crates.
**Storage**: N/A
**Testing**: `cargo nextest run --workspace`; a new integration suite `waybill-cli/tests/truthful_claims.rs` over the probe trees (the rpm trees built from the fixtures cache, the tier binary a copy of a system executable), plus unit tests in each reader
**Target Platform**: Linux, macOS and Windows (CI lanes)
**Project Type**: CLI (`waybill-cli`)
**Performance Goals**: none new
**Constraints**: documents change only as predicted, verified by a whole-document masked diff in every format; corpus goldens only through `regen_goldens`
**Scale/Scope**: about 14 source files; four C255 reasons, two C105 codes, one new row (C347); one integration suite

## Code confirmed at plan time (main `ce8275e`)

See research R1–R6 for each location. In brief:

| Concern | Where |
|---|---|
| Known-gap channel | `catalog/mod.rs` 305, 382-385, 407-466; `dispatch.rs` 385-387; `failures.rs` 60-120 |
| C104/C105 from losses | `graph_completeness/mod.rs` 552-600; `reason_codes.rs` 181, 268 |
| Compositions | `compositions.rs` 217, 252-265, 353-358, 376-441, 498-503 |
| rpm partial paths | `rpm.rs` 208-322 |
| Homebrew, pacman skips | `brew.rs` 387-544; `alpm.rs` 436-461 |
| helm partial paths | `helm.rs` 464-480, 627-653, 779-806 |
| hpack partial | `haskell/hpack.rs` 183; `haskell.rs` 1281-1297, 1562-1570 |
| Scan ambiguity | `opkg.rs` 403-461; `package_db/mod.rs` 640-709, 1940-1942 |
| Tier | `scan_cmd.rs` 115-119, 2259-2261, 3465-3472 |
| Split fallback | `split.rs` 1059-1073, 1136-1145; `scan_cmd.rs` 3165-3173, 5373-5495 |
| Legacy flag | `main.rs` 283-293; `scan_cmd.rs` 3893-3901 |

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.* Constitution 4.2.0.

| Principle | Applies? | Status |
|---|---|---|
| I. Pure Rust, statically linked | no new dependencies | Pass |
| II/III. Trace mode | out of scope | N/A |
| IV. Type-driven, no production `.unwrap()` | `PartialLoss` is a closed newtype, as `KnownGap` is; the reason codes are enum variants | Pass |
| V. Specification compliance | the native CycloneDX dependency claim stops contradicting C200 (#1339). The new `waybill:` values extend existing rows (C255, C105). C347 has no native field: no format records a scan's layout ambiguity | Pass, strengthened |
| VI. Three-crate architecture | all in `waybill-cli` | Pass |
| VII. Test isolation | the suite scans synthetic trees `--offline` with a fresh `HOME`; the `--split` fix stops tests writing into the repository (FR-010) | Pass, strengthened |
| VIII. Completeness | nothing read is dropped; each loss is recorded | Pass, strengthened |
| IX. Accuracy | no `complete` claim over a known loss; no flag that does nothing | Pass, strengthened |
| X. Transparency | every partial loss and every partly read manifest is in the document, with C104 lowered | Pass, strengthened |
| XI/XII. Enrichment | unchanged | N/A |

Post-design re-check: unchanged, all pass.

## Project Structure

### Documentation (this feature)

```text
specs/1994-truthful-claims/
├── spec.md, plan.md, research.md, data-model.md, quickstart.md
├── contracts/wire.md
├── checklists/requirements.md
└── measurements/
    ├── probe.sh, trees/, specify-time.md
    ├── baselines.md, predictions.md
    └── after.md, corpus-local.md, quality-bench.md, mutations/
```

### Source Code (repository root)

```text
waybill-cli/src/scan_fs/catalog/{mod.rs, dispatch.rs, failures.rs}   # PartialLoss, Loss::Partial (US1)
waybill-cli/src/scan_fs/package_db/{rpm.rs, brew.rs, alpm.rs, helm.rs} # return partial losses (US1)
waybill-cli/src/generate/graph_completeness/{mod.rs, reason_codes.rs} # cataloger-input-partial, manifest-partial (US1, US2)
waybill-cli/src/generate/cyclonedx/compositions.rs                  # the two codes, explicitly (US1, US2)
waybill-cli/src/scan_fs/package_db/haskell{.rs,/hpack.rs}            # the partial count and mark (US2)
waybill-cli/src/cli/scan_cmd.rs, src/main.rs                         # tier, split fallback, legacy flag (US3)
waybill-cli/src/scan_fs/package_db/{opkg.rs, mod.rs}, catalog/facts.rs  # scan-ambiguity document fact (US4)
waybill-cli/src/parity/extractors/                                   # C347 (US4)
waybill-cli/tests/truthful_claims.rs                                 # NEW
docs/reference/sbom-format-mapping.md (C105, C255, C347), docs/ecosystems.md, docs/user-guide/*, docs/architecture/scanning.md, CHANGELOG.md, docs/development/spec-notes.md
```

**Structure Decision**: the loss is a property of the cataloger outcome, so it lives in `catalog/` beside the known gap; each reader only returns its losses.

## Phases

- **Phase 0, research:** [research.md](research.md), R1–R7.
- **Phase 1, design:**
  - [data-model.md](data-model.md);
  - [contracts/wire.md](contracts/wire.md);
  - [quickstart.md](quickstart.md).
- **Agent context:** `update-agent-context.sh` is not run, per the project's rule.

## Complexity Tracking

None. No principle is violated.
