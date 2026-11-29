# Implementation Plan: GHC compiler identity reaches the compiler's advisories

**Branch**: `1670-ghc-compiler-identity` | **Date**: 2026-11-28 | **Spec**: [spec.md](spec.md)
**Input**: Feature specification from `/specs/1670-ghc-compiler-identity/spec.md`

## Summary

Measurement settled the spec's open choice (research R2, R3). OSV's `GHC`
ecosystem has no purl type. osv-scanner 2.7.1 reads no purl, CPE or property
that reaches it. grype has no route either, because the three advisories carry
no CVE or GHSA alias (inference). Under FR-006, no field qualifies, so this
feature takes FR-010's fallback: a document-scope statement, C249
`waybill:compiler-advisory-identity`. It names every GHC compiler the closure
built (the bootstrap compiler included), the ecosystem their advisories are
published in, and why no identity in the document reaches it. No component's
purl, CPE or annotations change. User Story 1 and SC-001 are reported as not
met, with research R3 as the reason.

## Technical Context

**Language/Version**: Rust stable, pinned by `rust-toolchain.toml` (1.98.1). No nightly; `waybill-ebpf` untouched. No `+toolchain` on the gate (#1189).
**Primary Dependencies**: Existing only: `serde_json` (C249 value) and `ClosureCompilers` (`scan_fs/package_db/nix/haskell_packages/closure_compilers.rs`), the value C219 is built from. **Zero new Cargo dependencies** (FR-012).
**Storage**: N/A. In-process per scan.
**Testing**: cargo-nextest via `./scripts/gate.sh … prepr -- ./scripts/pre-pr.sh`; a closure-fixture integration test in all three formats with `assert_parity`; parity catalog row with extractors; mutation test on the emitted value.
**Target Platform**: all waybill hosts. The closure tier itself needs `nix`, but the unit and fixture tests use the existing stub-nix closure fixtures.
**Project Type**: CLI (single Rust workspace).
**Performance Goals**: none. One pass over the existing `ClosureCompilers.seen` set.
**Constraints**: documents without a closure, or whose closure names no GHC, stay byte-identical (spec edge case). No scan-time network (FR-011).
**Scale/Scope**: 5 closure corpus goldens × 3 formats gain one document-scope annotation each. No other golden changes.

## Constitution Check

| Principle | Check | Status |
|---|---|---|
| I. Pure Rust, statically linked | no new crate, no C | pass |
| III. Fail closed | the statement is emitted whenever a compiler is seen; the absence of a compiler identity is never silent | pass |
| IV. Type-driven correctness | the reason is a closed enum in code, serialized to one string | pass |
| V. Specification compliance | native constructs examined (R4): CDX `compositions` and SPDX have no construct for it, so a `waybill:*` row is justified; catalog row and extractors land together | pass |
| VIII. Completeness | covers the bootstrap compiler, which has no component | pass |
| IX. Accuracy | the statement claims only what R3 measured; no claim of exposure or of non-exposure | pass |
| X. Transparency | the gap is stated in the document instead of being left as silence | pass |
| XII. External data | OSV is probed at development time only; nothing is fetched at scan time | pass |
| Waybill does no vulnerability work | no advisory IDs, ranges or tables in code or in the emitted value | pass |

Re-checked after Phase 1: unchanged.

## Project Structure

### Documentation (this feature)

```text
specs/1670-ghc-compiler-identity/
├── spec.md
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/c249-compiler-advisory-identity.md
├── measurements/{probe.sh, probe-2026-11-28.txt, corpus-compilers.md}
└── checklists/requirements.md
```

### Source Code (repository root)

```text
waybill-cli/src/scan_fs/package_db/nix/haskell_packages/closure_compilers.rs  # C249 const, reason enum, value builder
waybill-cli/src/cli/scan_cmd.rs                     # build C249 beside C219, same applicability rule
waybill-cli/src/generate/cyclonedx/metadata.rs      # emit metadata.properties entry
waybill-cli/src/generate/spdx/annotations.rs        # SPDX 2.3 document annotation
waybill-cli/src/generate/spdx/v3_annotations.rs     # SPDX 3 document annotation
waybill-cli/src/parity/extractors/{cdx,spdx2,spdx3,mod}.rs  # C249 extractors
docs/reference/sbom-format-mapping.md               # row C249
waybill-cli/tests/compiler_advisory_identity.rs     # fixture test, 3 formats, parity, negative controls
```

**Structure Decision**: follow C219's path exactly. Both rows describe
document-scope facts about the same `ClosureCompilers` value, so they share
the applicability rule and emitter sites.

## Complexity Tracking

None.
