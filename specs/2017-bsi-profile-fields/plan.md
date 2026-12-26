# Implementation Plan: BSI TR-03183-2 profile fields (#1924, #1907)

**Branch**: `2017-bsi-profile-fields` | **Date**: 2026-12-26 | **Spec**: [spec.md](spec.md)

## Summary

`generate/bsi.rs` grows two functions the three generators call under the profile:

- `derived_version(c, scan_roots) -> Option<String>`: a versionless D2 component's file modification time, read from the file at generation (D3), as an RFC 3339 UTC string.
- `properties(c, contained) -> Option<BsiProperties>`: the executable, archive and structured values by kind (D5).

**CycloneDX** (`cyclonedx/builder.rs`'s component loop, where spec 1712 already pushes `bsi:component:filename`):
- writes the derived version and `waybill:version-derivation: file-mtime`;
- writes the three `bsi:component:*` properties.

**SPDX 3:**
- `v3_document.rs`'s distribution `software_File` gains `software_additionalPurpose` and §8.2's comment.
- A package with no distribution file gets the purposes on itself, appended after any existing ones, since A13's extractor reads the first.
- The derived version goes to `software_packageVersion`.

**SPDX 2.3:** gets the derived version (`versionInfo`) and the marker, so the three formats agree for C350. It gets no BSI properties.

## Technical Context

- **Language/Version:** Rust, pinned.
- **Dependencies:** existing only. The time format is written by hand from `std::time`; no `chrono` is needed if one isn't already a dependency (checked while building).
- **Testing:** the new `waybill-cli/tests/bsi_profile_fields.rs`, plus spec 1712's `bsi_sha512_deployable_hash.rs` goldens, whose `.bsi.` documents gain the properties (predicted).
- **Verification:** `make verify-local`, `make verify-pr`.

## Research (the read-only map, 2026-12-26)

- **R1, threading:** `ScanArtifacts.profile` reaches CycloneDX as `CycloneDxConfig.bsi` (`cyclonedx/mod.rs:91`) and SPDX 3 through `scan.profile` (`v3_document.rs`). `sbom generate` passes `bsi: false`. The promoted subject is skipped by the CycloneDX loop already (§8.1.2's logical component).
- **R2, modification times:** no component carries one.
  - Path scans and image layers still have the file on disk at generation: `scan_roots[0]` plus `evidence.source_file_paths`.
  - Archive members do not (D3 amended).
- **R3, embedded records:**
  - cargo-auditable packages nest under the binary by `parent_purl`.
  - An ELF note's package does only for owned binaries.
  - Go BuildInfo modules share only the binary's path.

  The generator builds the set of binaries some component is contained in (by `parent_purl`, or by a `pkg:golang` component whose source file is the binary's path).
- **R4, interpreted code:** the file tier's `ContentShape::ExecScript` (a `#!` line) is dropped by `into_resolved_component`. It's carried as a new internal annotation, never emitted (`annotation_keys.rs` Internal, `root_selector::is_internal_emission_key`), with D5's extension list as the fallback.
- **R5, C350:** the next free row (the highest is C349). Precedent: spec 2006's C349, commit `0999cde16`:
  - `annotation_keys.rs`;
  - the mapping row;
  - one `*_anno!` line each in `parity/extractors/{cdx,spdx2,spdx3}.rs`;
  - the `EXTRACTORS` entry.

## Constitution Check

Constitution 4.2.0.

| Principle | Status |
|---|---|
| I. Pure Rust | Pass: no new dependency |
| IV. No production `.unwrap()` | Pass |
| V. Specification compliance | Pass: the guideline's own mapping (§8.2); C350 marks what is derived |
| VII. Test isolation | Pass: synthetic trees, `--offline` |
| IX. Accuracy | Pass: a derived version is marked, never presented as assigned, and never written outside the profile |
| X. Transparency | Pass |

## Phases

The research is the probe and the map. The tasks are in [tasks.md](tasks.md).
