# Implementation Plan: Wildcard pins and package-note OS, emitted truthfully

**Branch**: `1707-wildcard-pins-note-os` | **Date**: 2026-12-08 | **Spec**: [spec.md](spec.md)
**Input**: Feature specification from `specs/1707-wildcard-pins-note-os/spec.md`

## Summary

Two identity fixes in one PR, each confined to one function:

1. **Wildcard pins (#1898).** `requirements_txt::pinned_version_from` decides, for every caller, what an exact `==` pin is. A `*` in the operand or a leading `=` (from `===`) means "not a pin". #1767's filter at the `pyproject.toml` caller (`pip/mod.rs:1382`) is removed, so one rule remains.
2. **Package-note OS (#1891).** `ElfNotePackage` gains `os` and `osVersion`. `note_package_to_entry` takes the note's OS from `os`, then `distro`, then the scan's `os-release`, then the per-type default. The `distro` qualifier comes from `osVersion`, or from the scan's `VERSION_ID` only when the scan's `ID` names the same OS (Q1, Q2).

No committed document carries either defect (spec Context: 0 of 237), so every golden is predicted byte-identical.

## Technical Context

**Language/Version**: Rust stable, pinned by `rust-toolchain.toml` (1.98.1). No nightly; `waybill-ebpf` untouched. No `+toolchain` on the gate (#1189).
**Primary Dependencies**: Existing only: `serde`/`serde_json` (the note payload), `waybill_common::types::purl`. **Zero new Cargo dependencies** (FR-011).
**Storage**: N/A. In process per scan.
**Testing**: `cargo nextest`. Unit tests beside both functions, plus one integration test file with synthetic fixtures (`waybill-fixture-*`): `requirements.txt`/`pyproject.toml` twins, and ELF files built by the existing `elf_with_section` builder (copied, as other test files do) with a `.note.package` whose keys vary, scanned with and without an `os-release`.
**Target Platform**: All three host OSes, as today.
**Project Type**: CLI (single workspace).
**Performance Goals**: None. Both changes are a string check per declaration or per note.
**Constraints**: Byte-identical documents wherever neither defect occurs (FR-009).
**Scale/Scope**: 2 functions changed, 1 struct widened, 1 caller filter removed.

## Constitution Check

| Principle | Gate | Status |
|---|---|---|
| I. Pure Rust, statically linked | No new dependency | Pass |
| IV. Type-driven correctness | The note's OS source becomes an explicit precedence in one function; no `unwrap` in production code | Pass |
| V. Specification compliance | PEP 440 (`==V.*` is a prefix match; `===` is arbitrary equality), UAPI.8 (`os`, `osVersion`), purl-spec (namespace, `distro` qualifier). **Native-fields audit:** both fixes change values in native fields only (purl version, purl namespace, purl qualifier). No `waybill:*` annotation is added. The range stays in the existing `waybill:requirement-ranges` (C-row unchanged). | Pass |
| VII. Test isolation | Synthetic fixtures only; no network; `os-release` written into each fixture tree | Pass |
| IX. Accuracy | The point of the spec: no version that names no version, no namespace from the wrong OS | Pass |
| X. Transparency | A wildcard component keeps its declared range, so the consumer sees why it is versionless | Pass |

Post-design re-check: unchanged, all pass.

## Project Structure

### Documentation (this feature)

```text
specs/1707-wildcard-pins-note-os/
├── spec.md
├── plan.md            # this file
├── research.md        # R1–R5
├── data-model.md      # exact pin; note OS resolution table
├── quickstart.md      # how to reproduce before/after
├── contracts/
│   └── document.md    # what each formats' purl says, per case
├── measurements/      # baseline (T00x) and after
├── checklists/
│   └── requirements.md
└── tasks.md           # /speckit.tasks
```

### Source Code (repository root)

```text
waybill-cli/src/scan_fs/package_db/pip/requirements_txt.rs   # pinned_version_from: the one rule
waybill-cli/src/scan_fs/package_db/pip/mod.rs                # #1767's caller filter removed
waybill-cli/src/scan_fs/binary/elf.rs                        # ElfNotePackage: os, osVersion
waybill-cli/src/scan_fs/binary/entry.rs                      # note_package_to_entry: OS and qualifier
waybill-cli/tests/wildcard_pins_note_os.rs                   # new integration test, synthetic
waybill-cli/tests/fixtures/wildcard_pins_note_os/            # baselines saved at the base commit
docs/reference/sbom-format-mapping.md                        # no row changes expected; checked
docs/architecture/scanning.md                                # one note on the note's OS precedence
```

**Structure Decision**: Single workspace, as every reader milestone. No new module.

## Complexity Tracking

None.
