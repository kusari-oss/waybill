# Implementation Plan: Licences for installed trees, and the document root for a TheRock install

**Branch**: `1713-installed-tree-licences` | **Date**: 2026-12-09 | **Spec**: [spec.md](spec.md)
**Input**: Feature specification from `specs/1713-installed-tree-licences/spec.md`

## Summary

**US1.** A new cataloger, `licence_files`, collects licence files under `<P>/share/doc/<name>/`, skipping OS-claimed paths. After installed-library resolution in `scan_path`, a join attaches each directory's licences to the one package component of that name with files under `<P>`, as declared licences:
- an SPDX header or a Debian machine-readable copyright file gives SPDX ids;
- any other file gives a `LicenseRef-<hash>` carrying its text, which the emitters write in place of today's placeholder.

The source file is CycloneDX's native `license.url`, and new row C263 bridges it to SPDX. New row C264 reports what wasn't attached (R1–R7).

**US2.** The Homebrew reader reads the formula's `license` stanza with a small tokenizer, and evaluates nothing (R8).

**US3.** The TheRock reader also emits `pkg:generic/rocm@<release>` when the manifest is at the scan root, and a new `select_root` rung picks it (R9).

**US4.** A documentation subsection on the BSI licence mapping (R10).

## Technical Context

**Language/Version**: Rust stable, pinned by `rust-toolchain.toml` (1.98.1). No nightly; `waybill-ebpf` untouched. No `+toolchain` on the gate (#1189).
**Primary Dependencies**: Existing only.
- **Reused:** `copyright.rs`'s DEP-5 path (exposed as `dep5_licenses`), `golang::legacy::extract_spdx_header` (moved to a shared module), `SpdxExpression::try_canonical`, `data_encoding::BASE32_NOPAD` and `sha2` for the `LicenseRef` id, spec 1712's `generate::bsi::iri_path`, `globset` walker patterns, and `serde_json`.
- **Zero new Cargo dependencies.** The `spdx` crate's `text` feature stays off (FR-017).

**Storage**: N/A; in process per scan.
**Testing**:
- New test `tests/installed_tree_licences.rs`: synthetic `waybill-fixture-*` trees, baselines saved at the base (`WAYBILL_UPDATE_INSTALLED_TREE_LICENCES`).
- Unit tests for the Homebrew tokenizer, attribution, the `LicenseRef` id, and the coverage record.
- Parity extractors for C263 and C264, and mutations.
- CycloneDX 1.6/1.7 schema validation with the real `spdx.schema.json`, and `spdx3-validate`.

**Target Platform**: Linux, macOS, Windows hosts.
**Project Type**: CLI.
**Performance Goals**: The licence-file read is bounded: 54 files and 109 KB on the SDK. Wall time measured base against branch (3 alternating runs) and reported; no ceiling beyond noise.
**Constraints**:
- FR-016: byte-identical output without inputs. Predicted: 0 corpus goldens and 0 committed baselines change (R11).
- FR-018: every count predicted before its run.

**Scale/Scope**: SDK 54 licence-bearing directories, 35 predicted attachments; Homebrew host 174 kegs; corpus 0 predicted changes.

## Constitution Check

| Principle | Assessment |
|---|---|
| I. Pure Rust, statically linked | Pass. No new crate. Homebrew's Ruby is tokenized, never evaluated. |
| III. Fail closed | Pass. An unreadable, oversized or non-UTF-8 file, an unknown Homebrew form, or an ambiguous attribution attaches nothing and is reported (C264). |
| IV. Type-driven correctness | Pass. `FileLicence` and the reason enums are closed. Matches are exhaustive, so no enum allowlist can fall out of date. |
| V. Specification compliance | Pass. Native fields first: CycloneDX licence `text`/`url`, SPDX 2.3 `extractedText`, SPDX 3 `simplelicensing_licenseText`, and native `vcs` references. C263 is a documented parity bridge, since SPDX has no per-package licence source field. C264 is document metadata with no native home. |
| VII. Test isolation | Pass. Synthetic `waybill-fixture-*` trees only. |
| IX. Accuracy | Pass. No licence is named from text (the probe shows misidentification). Exact-name attribution only, with fuzzy matching measured to be wrong. Added licences are declared, never concluded (clarification 2). |
| X. Transparency | Pass. C263 gives each licence's file; C264 gives every file not attached and why. |
| II, VI, VIII, XI, XII | N/A or unchanged. |

Re-check after Phase 1: unchanged.

## Project Structure

### Documentation

```text
specs/1713-installed-tree-licences/
├── spec.md, plan.md, research.md, data-model.md, quickstart.md
├── contracts/{licence-output.md, c263-c264-rows.md, homebrew-licence.md, therock-root.md}
├── checklists/requirements.md
├── measurements/
│   ├── base.md                       # SDK, Homebrew, TR facts at the base
│   ├── licence_probe.py, licence_probe.txt       # why text is not classified
│   ├── homebrew_census.py, homebrew_census.txt   # Homebrew license forms
│   └── attribution_predict.py        # (T00x) per-directory prediction
└── tasks.md                          # /speckit-tasks
```

### Source code

```text
waybill-cli/src/scan_fs/package_db/licence_files/
├── mod.rs        # cataloger: registration (share/doc patterns), reads_claims, FILES fact
├── attach.rs     # join: attribution (R2), FileLicence (R3), Coverage (R7)
└── text.rs       # SPDX header (moved from golang/legacy.rs), LicenseRef id (R5), size/UTF-8
waybill-cli/src/scan_fs/package_db/copyright.rs   # pub(crate) dep5_licenses
waybill-cli/src/scan_fs/package_db/brew.rs        # .brew/<formula>.rb license stanza (R8)
waybill-cli/src/scan_fs/package_db/therock/mod.rs # rocm release root component (R9)
waybill-cli/src/scan_fs/catalog/builtin.rs        # register licence_files after the claiming readers
waybill-cli/src/scan_fs/mod.rs                    # call attach after owned::attach; carry C264
waybill-cli/src/generate/root_selector.rs         # TheRockRelease rung; internal keys
waybill-cli/src/generate/cyclonedx/licenses.rs    # text + url on added licences
waybill-cli/src/generate/spdx/document.rs         # m153 sweep: carried text
waybill-cli/src/generate/spdx/v3_licenses.rs      # m154 sweep: carried text
waybill-cli/src/generate/{cyclonedx/metadata.rs, spdx/annotations.rs, spdx/v3_annotations.rs}  # C264
waybill-cli/src/generate/spdx/{annotations.rs, v3_annotations.rs}   # C263
waybill-cli/src/parity/extractors/{cdx,spdx2,spdx3,mod}.rs          # C263, C264
docs/reference/sbom-format-mapping.md   # C263, C264 rows; BSI licence subsection; therock-release heuristic
docs/cisa-2026-coverage.md              # licence row: SDK share
waybill-cli/tests/installed_tree_licences.rs (+ fixtures/installed_tree_licences/)
```

**Structure Decision**: These are new modules beside the existing readers. Attribution is a join in `scan_path`, like the other installed-tree joins, because the CMake records it attaches to exist only after installed-library resolution (R2).

## Complexity Tracking

None. No constitution violation to justify.
