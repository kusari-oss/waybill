# Feature Specification: the three formats agree on datasets, optional edges and supplement services (#1653, #1854, #1984)

**Feature Branch**: `2002-format-parity` (stacked on #2169 → #2168 → #2167)
**Created**: 2026-12-24
**Status**: Draft
**Input**: Batch 8 of the `agent-queue` (goal mode, overnight stack). Re-verified first:
- #1844 and #1775 were fixed by spec 1992 and are closed with measurements.
- #1788 reproduces (A7 fails) but is left for its own spec: it changes how "no licence" is written in all three formats, SPDX 3's licensing model included.

## Measured on the base (spec 2001's `693a7ed`)

`measurements/probe.sh` and `waybill sbom parity-check` (`measurements/specify-time.md`).

| Issue | Tree | Today |
|---|---|---|
| #1653, #1854 | a CMake dataset list and a guarded fetch (`cataloger_inputs.rs`'s shapes) | A1, A2: cdx 6, spdx23 6, **spdx3 3**; A6: spdx3 absent. The SPDX 3 walker skips `dataset_DatasetPackage` |
| #1854 | the same | B1: cdx 1, spdx23 1, **spdx3 2**; B2: cdx 1, **spdx23 absent, spdx3 absent**. The guarded fetch is `scope: excluded` (CycloneDX), `OPTIONAL_DEPENDENCY_OF` (SPDX 2.3), a plain `dependsOn` (SPDX 3). All three carry `waybill:lifecycle-scope: optional` |
| #1984 | `pre_join_passes/operator-inputs-valid.*` | `waybill:service-endpoints` once in SPDX 2.3, 0 in SPDX 3 |

## Clarifications

### Session 2026-12-24 (goal mode, overnight)

Decided by default (agent), for review in the PR:
- **D1 (#1653, #1854):** the parity readers count `dataset_DatasetPackage` as an SPDX 3 package, in the shared walker and in the edge extractors' maps (FR-001).
- **D2 (#1854):** B2 is every non-runtime edge, an optional dependency included, in all three formats:
  - CycloneDX already counts it, by its target's `scope: excluded`;
  - SPDX 2.3 adds `OPTIONAL_DEPENDENCY_OF`;
  - SPDX 3, which has no optional scope, moves each target annotated `waybill:lifecycle-scope: optional` from B1 to B2.

  Extractor only; no document changes (FR-002).
- **D3 (#1984):** SPDX 3 writes `waybill:service-endpoints` on a supplement service's package, as SPDX 2.3 does, beside its native `software_homePage`, which holds one endpoint (FR-003). Principle V audit: SPDX 3 has no slot for several endpoints, so the annotation carries what the format cannot; it has a native `description`, so the description is written there only and not as `waybill:description`. SPDX 2.3's service writer keeps its `waybill:description` (unchanged here). Revised after the review of #2168, which raised Principle V for that spec's key. The rows' move to `SymmetricEqual` needs the CycloneDX extractors to read `services[]`, and is filed as #2170.

## Requirements

- **FR-001**: Every parity row that walks SPDX 3 packages MUST count datasets.
- **FR-002**: An optional dependency edge MUST be B2, and MUST NOT be B1, in every format.
- **FR-003**: A supplement service's endpoints and description MUST be in SPDX 3. Principle V audit (D3): SPDX 3's native `description` holds the description, so no `waybill:description` is written; its native `software_homePage` holds one endpoint and nothing holds several, so the existing `waybill:service-endpoints` (C310) carries the list, as in SPDX 2.3.
- **FR-004**: No other document MAY change, except as predicted.

## Success Criteria

- **SC-001**: The probe's `cmake-data` reports 0 failing rows, where it reports 5.
- **SC-002**: The `operator-inputs-valid` SPDX 3 baseline carries its service's endpoint.
- **SC-003**: Every committed document, corpus golden and quality target changes only as predicted.
- **SC-004**: Each decision point fails a test when mutated.
