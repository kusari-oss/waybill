# Implementation Plan: CycloneDX 1.7 on request

**Branch**: `1708-cyclonedx-1-7` | **Date**: 2026-12-08 | **Spec**: [spec.md](spec.md)
**Input**: Feature specification from `specs/1708-cyclonedx-1-7/spec.md`

## Summary

A `CycloneDxVersion` setting (`1.6` default, `1.7`) flows from the CLI into the one CycloneDX builder, and decides `specVersion`. The two readers that check the version learn 1.7:
- `--supplement-cdx`;
- `sbom edit`, which keeps its input's version and records it.

Tests vendor the 1.7 schema and its references, then check two things on the format goldens' trees: the 1.7 document is valid, and the 1.6 and 1.7 documents differ only in `specVersion`. The constitution names 1.7.

The probe (`measurements/probe.md`) found every current document already valid as 1.7, so no emitted content changes.

## Technical Context

**Language/Version**: Rust stable, pinned by `rust-toolchain.toml` (1.98.1). No nightly; `waybill-ebpf` untouched. No `+toolchain` on the gate (#1189).
**Primary Dependencies**: Existing only: `clap` (`ValueEnum` and `env`, as 14 other flags use), `serde_json`, and dev `jsonschema` (already validates 1.6). **Zero new Cargo dependencies** (FR-011).
**Storage**: Two new vendored schema files under `waybill-cli/tests/fixtures/schemas/` (`cyclonedx-1.7.json`, `cryptography-defs.schema.json`), plus the existing `jsf-0.82.schema.json`, which is shared. The SPDX reference stays a stub, as for 1.6.
**Testing**: `cargo nextest`. A new `tests/cyclonedx_1_7.rs` covers the format goldens' trees in both versions, split, generate, supplement, edit, signing and flag errors. The existing goldens are the byte-identity check for 1.6.
**Target Platform**: All three host OSes, as today.
**Project Type**: CLI.
**Performance Goals**: None. One string per document.
**Constraints**: Byte-identical documents at 1.6 (FR-003).
**Scale/Scope**: About 6 source files and 1 test file. One constitution amendment.

## Constitution Check

| Principle | Gate | Status |
|---|---|---|
| I. Pure Rust | No new dependency | Pass |
| IV. Type-driven | The version is an enum, matched exhaustively wherever it is written or read; no string compares outside parsing | Pass |
| V. Specification compliance | **Amended for this spec:** "CycloneDX 1.6" becomes "CycloneDX 1.6 (default) or 1.7, on request". Both outputs are schema-valid (probe; tests FR-008). Native-fields audit: no field is added; only `specVersion`'s value changes (FR-012). | Pass, with the amendment (4.1.0 → 4.2.0, MINOR: a principle's scope is widened, none removed). Per the Governance amendment procedure, the amendment is its own dedicated PR (T012), landed before this feature's PR. |
| VII. Test isolation | Schemas vendored; no network in tests | Pass |
| X. Transparency | The document's own `specVersion` says which spec it follows; `sbom edit`'s derivation record names `cyclonedx-1.7` for a 1.7 input | Pass |

Post-design re-check: unchanged.

## Project Structure

### Documentation (this feature)

```text
specs/1708-cyclonedx-1-7/
├── spec.md, plan.md, research.md, data-model.md, quickstart.md
├── contracts/cli.md
├── measurements/        # probe.md, validate.py (pre-spec); after.md
├── checklists/requirements.md
└── tasks.md
```

### Source Code (repository root)

```text
waybill-cli/src/generate/cyclonedx/mod.rs        # CycloneDxVersion (enum, as_str, ValueEnum)
waybill-cli/src/generate/cyclonedx/builder.rs    # CycloneDxConfig.version → specVersion
waybill-cli/src/generate/mod.rs                  # ScanArtifacts.cyclonedx_version (narrow() copies it)
waybill-cli/src/cli/scan_cmd.rs                  # --cyclonedx-version / WAYBILL_CYCLONEDX_VERSION
waybill-cli/src/cli/generate.rs                  # the same flag for `sbom generate`
waybill-cli/src/supplement/parser.rs             # accept 1.7
waybill-cli/src/edit/mod.rs, cli/edit.rs, edit/derivation.rs   # Format::CycloneDx17; is_cyclonedx()
waybill-cli/tests/common/cdx_schema.rs           # cdx17_validator()
waybill-cli/tests/fixtures/schemas/              # cyclonedx-1.7.json, cryptography-defs.schema.json
waybill-cli/tests/cyclonedx_1_7.rs               # new
.specify/memory/constitution.md                  # Principle V, 4.2.0
docs/                                            # flag; CISA/BSI notes
```

**Structure Decision**: Single workspace. The version enum lives with the CycloneDX emitter in `waybill-cli`; no other crate reads it.

## Complexity Tracking

None.
