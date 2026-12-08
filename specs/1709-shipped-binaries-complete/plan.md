# Implementation Plan: Shipped binaries and libraries, present, linked and listed once

**Branch**: `1709-shipped-binaries-complete` | **Date**: 2026-12-08 | **Spec**: [spec.md](spec.md)
**Input**: Feature specification from `specs/1709-shipped-binaries-complete/spec.md`

## Summary

Three changes in the binary tier, in this order within a scan:

1. **Copies fold** (R4): binary file components with identical bytes in one directory become one component, as symlink aliases do.
2. **Archives are present** (R2, R3): an `ar` file becomes a file component with a new `BinaryRole::StaticLibrary`, recognised by content. It is not opened. A listed one gets spec 1705's file → package edge.
3. **Links resolve by `DT_SONAME`** (R1): a `DT_NEEDED` entry that the standard directories and RUNPATH miss resolves to the one distinct shipped content declaring that `DT_SONAME`. An ambiguous soname keeps its stand-in, annotated (R5).

## Technical Context

**Language/Version**: Rust stable, pinned by `rust-toolchain.toml` (1.98.1). No nightly; `waybill-ebpf` untouched. No `+toolchain` on the gate (#1189).
**Primary Dependencies**: Existing only: `object` 0.36 (ELF dynamic section for `DT_SONAME`), `sha2` (already hashing every binary), `serde_json`, `tracing`. **Zero new Cargo dependencies.**
**Storage**: N/A. In process per scan.
**Testing**: `cargo nextest`. A new `tests/shipped_binaries_complete.rs` with synthetic ELF (the existing `common::installed_lib` builders, extended with a `DT_SONAME`) and synthetic `ar` files; baselines saved at the base commit. The SDK measurement runs in the fixture repository's CI only.
**Target Platform**: All three host OSes, as today.
**Project Type**: CLI.
**Performance Goals**: The soname index reads one dynamic section per ELF file already read. Predicted negligible; measured on the SDK (spec 1684's timing line).
**Constraints**: Byte-identical on trees with none of the three shapes (FR-008). No golden with an external-library stand-in changes (R5).
**Scale/Scope**: `binary/{scan,mod,linkage,discover}.rs`, `waybill-common` `BinaryRole`, three emitters' role mapping, the orphan-reason pass, one annotation row.

## Constitution Check

| Principle | Gate | Status |
|---|---|---|
| I. Pure Rust | No new dependency | Pass |
| IV. Type-driven | `BinaryRole::StaticLibrary`, `Route::Soname` and the resolution reason are enums matched exhaustively | Pass |
| V. Specification compliance | **Native-fields audit:** a static archive uses native fields (CycloneDX `library` type, hashes; SPDX `LIBRARY` / `library` purpose). Edges are native dependency relationships. Only the ambiguity reason is a `waybill:` annotation (no native field records why a dependency is unresolved), with a C-row and extractors in all three formats. | Pass |
| VII. Test isolation | Synthetic `waybill-fixture-*` ELF and archives; the SDK only in fixture CI | Pass |
| VIII/IX. Completeness, accuracy | Removes duplicates (stand-ins, copies) and adds missing shipped code (archives), each measured | Pass |
| X. Transparency | Ambiguous sonames say so per component; counts in the INFO summary | Pass |

Post-design re-check: unchanged.

## Project Structure

### Documentation (this feature)

```text
specs/1709-shipped-binaries-complete/
├── spec.md, plan.md, research.md, data-model.md, quickstart.md
├── contracts/document.md
├── measurements/        # environment, predictions, SDK before/after (fixture CI), probe/
├── checklists/requirements.md
└── tasks.md
```

### Source Code (repository root)

```text
waybill-common/src/resolution.rs                  # BinaryRole::StaticLibrary
waybill-cli/src/scan_fs/binary/scan.rs            # DT_SONAME on BinaryScan; ar recognised by content
waybill-cli/src/scan_fs/binary/mod.rs             # ar → file component (not dropped); copy fold by (dir, sha256)
waybill-cli/src/scan_fs/binary/linkage.rs         # Route::Soname; soname index; ambiguity
waybill-cli/src/scan_fs/binary/entry.rs           # static-library file component
waybill-cli/src/generate/{cyclonedx,spdx}/…       # StaticLibrary → library / LIBRARY / library
waybill-cli/src/generate/orphan_reason.rs         # an unowned static library's reason
docs/reference/sbom-format-mapping.md             # new row: waybill:soname-resolution; C10 gains `ar`
waybill-cli/tests/shipped_binaries_complete.rs    # new
```

**Structure Decision**: Single workspace. All three changes live in the binary tier, which already owns discovery, hashing, aliases and linkage.

## Complexity Tracking

None.
