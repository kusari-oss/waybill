# Implementation Plan: CycloneDX compositions cover every ecosystem and agree with graph completeness

**Branch**: `1677-cdx-compositions` | **Date**: 2026-12-01 | **Spec**: [spec.md](spec.md)
**Input**: Feature specification from `specs/1677-cdx-compositions/spec.md`

## Summary

Compositions cover a hardcoded list of nine ecosystems. A first-party main module counts as evidence that its ecosystem's inventory is whole. That leaves hackage and every other ecosystem silent (#1765), and lets a pyproject's design-tier declarations sit under `assemblies: complete` (#1766).

The plan computes coverage from the components present, and decides `assemblies` with one rule (research R3):
- `complete` only with inventory evidence (main modules excluded) and no inventory-degrading reason code, read from the graph-completeness signal itself;
- otherwise `incomplete` or `unknown`.

`dependencies` keeps milestone 866's rule over the wider coverage. One `Coverage` value feeds:
- CycloneDX `compositions`;
- the SPDX 2.3 and SPDX 3 E1 annotation;
- SPDX 3 dependency-claims.

So the three cannot drift apart (R4, R5).

US1 measures first: a code survey (R1) and a probe over every corpus golden that predicts each change.

## Technical Context

**Language/Version**: Rust stable, pinned by `rust-toolchain.toml` (1.98.1). No nightly; `waybill-ebpf` untouched. No `+toolchain` on the gate (#1189).
**Primary Dependencies**: Existing only:
- `generate/cyclonedx/compositions.rs` (`build_compositions`, `dependency_claims`, `degraded_ecosystems`, `has_complete_record`);
- `generate/graph_completeness` (`ReasonCode`, `classify_transitive_edges_unresolvable`);
- the SPDX E1 annotation sites;
- `serde_json`.

The probe is Python 3 stdlib, run with `-I -B`. **Zero new Cargo dependencies** (FR-012).
**Storage**: N/A. One in-process `Coverage` per document.
**Testing**: cargo-nextest; `--offline` fixtures in three formats with `common::parity::assert_parity`; `common::cdx_schema`; `common::nix_stub` for the closure fixture; mutation tests; corpus invariant I15; goldens through the `public-corpus.yml` dispatch.
**Target Platform**: Linux, macOS, Windows.
**Project Type**: CLI (`waybill sbom scan`).
**Performance Goals**: no measurable change. One pass over the components per document.
**Constraints**: no component, PURL, version, edge or `waybill:*` value changes (FR-008); the reason string is byte-identical; E1 parity holds by construction.
**Scale/Scope**: every ecosystem; the three wire carriers in contracts/wire.md.

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-checked after Phase 1 design.*

| Principle | Verdict | Note |
|---|---|---|
| I. Pure Rust, statically linked | Pass | No dependency change. |
| III. Fail closed | Pass | Without evidence, the answer is `incomplete`/`unknown`, never `complete`. |
| IV. Type-driven correctness | Pass | `Aggregate` is an enum. Reason-code classification is a `match` with no `_` arm (#892). No `.unwrap()` in production. |
| V. Specification compliance | Pass | This is the point: the native CycloneDX field states what the document knows, every aggregate is in the 1.6 enum, and the schema validates (FR-009). |
| VII. Test isolation | Pass | `--offline` fixtures; nix stubbed. |
| VIII. Completeness | Pass | Every component is covered; silence for hackage ends. |
| IX. Accuracy | Pass | `complete` is withdrawn where the document's own reason denies it, and kept where evidence supports it (golang BuildInfo, R1 D5). |
| X. Transparency | Pass | The native field and `waybill:graph-completeness-reason` agree, and I15 enforces it. |
| Strict boundaries | Pass | Emission only; scan behaviour unchanged. |

Post-design re-check: unchanged. One scope amendment, recorded and reported: the SPDX E1 annotation follows the new list (R5; spec FR-008, SC-004).

## Project Structure

### Documentation (this feature)

```text
specs/1677-cdx-compositions/
├── spec.md
├── plan.md              # this file
├── research.md          # R1–R7
├── data-model.md        # Coverage, the assemblies rule, record shapes
├── quickstart.md
├── contracts/wire.md
├── checklists/requirements.md
├── measurements/        # US1: survey.md, compositions.py, compositions.json, compositions.md
└── tasks.md             # /speckit.tasks
```

### Source Code (repository root)

```text
waybill-cli/src/scan_fs/mod.rs                          # evidence: main modules excluded, default rule for other ecosystems; rename to inventory_evidence
waybill-cli/src/generate/graph_completeness/mod.rs      # TransitiveEdgesUnresolvable carries its design-tier subset (wire string unchanged)
waybill-cli/src/generate/graph_completeness/reason_codes.rs
waybill-cli/src/generate/cyclonedx/compositions.rs      # Coverage, ecosystem_coverage, record emission; dependency_claims/has_complete_record as projections
waybill-cli/src/generate/cyclonedx/builder.rs           # pass the GraphCompletenessResult through
waybill-cli/src/generate/spdx/{annotations.rs,v3_annotations.rs,v3_document.rs}   # read Coverage
waybill-cli/src/generate/mod.rs, cli/scan_cmd.rs        # field rename
waybill-cli/tests/cdx_compositions.rs                   # NEW: R7 fixtures, three formats, schema, parity
waybill-cli/tests/corpus_harness_195/invariants/checks/compositions_honesty.rs   # NEW: I15
docs/reference/sbom-invariants.md                       # I15 row
docs/reference/sbom-format-mapping.md                   # E1 row: complete_ecosystems meaning
waybill-cli/tests/fixtures/public_corpus/<documents US1 lists>/   # regenerated via dispatch only
```

**Structure Decision**: one decision function, several readers. That is milestone 1069's pattern for `dependency_claims`, widened to `assemblies` and E1. The scan side keeps only the evidence that needs `source_path`.

## Phases

1. **Measure (US1).** Write the code survey (R1 D1–D5) and the probe. Record the per-golden prediction.
2. **Reproduce.** Write R7's fixtures as failing tests: hpack-only and closure (hackage uncovered); pyproject (pypi `complete`).
3. **Coverage and rule (US2, US3).** Add the `TransitiveEdgesUnresolvable` design subset, `Coverage`, and the record emission. Re-point SPDX E1 and SPDX 3 claims. Make the evidence change in `scan_fs`.
4. **Invariant.** Add I15 and its catalog row, and update E1's row.
5. **Prove.** Controls byte-identical, schema validation, mutations (FR-011), the gate, and the corpus dispatch, with every changed golden line checked against the record.

## Complexity Tracking

No constitution violations to justify.
