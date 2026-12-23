# Implementation Plan: completeness claims II (#2146, #1207, #1584, #2126)

**Branch**: `1995-completeness-claims` | **Date**: 2026-12-23 | **Spec**: [spec.md](spec.md)
**Input**: Feature specification from `specs/1995-completeness-claims/spec.md`

## Summary

- **US1 (#2146):** gem joins npm in `UNRESOLVED_COUNTED` (R1). Other ecosystems' C115 is not a reliable miss yet; follow-up.
- **US2 (#1207):** the classifier counts file-tier components with no edge and reports them as `file-components-unattached`, lowering `complete` (R2).
- **US3 (#1584):** vcpkg and Conan declarations join the owner rule CMake fetches use (R3).
- **US4 (#2126):** the reader-to-ecosystem table moves to `waybill-common` and the corpus check reads it (R4).

## Technical Context

**Language/Version**: Rust, pinned by `rust-toolchain.toml`
**Primary Dependencies**: existing only. Zero new crates.
**Storage**: N/A
**Testing**: `cargo nextest run --workspace`; a new integration suite `waybill-cli/tests/completeness_claims.rs` over the probe trees (the gem tree from the fixtures cache), unit tests in `graph_completeness`, `cmake_fetch_attach` and the corpus check
**Target Platform**: Linux, macOS and Windows (CI lanes)
**Project Type**: CLI (`waybill-cli`)
**Performance Goals**: none new
**Constraints**: documents change only as predicted, verified by a whole-document masked diff in every format; corpus goldens only through `regen_goldens`
**Scale/Scope**: about 8 source files; one new C105 code, one widened; one integration suite

## Code confirmed at plan time (main `7168698`)

| Concern | Where |
|---|---|
| C115 counting | `graph_completeness/mod.rs` 650-690 |
| File-tier exclusion | `graph_completeness/mod.rs` 227-246 |
| Reason codes | `graph_completeness/reason_codes.rs` |
| Compositions arms | `cyclonedx/compositions.rs` 183-200, 400-430 |
| Owner rule | `scan_fs/component_passes.rs` 177-200; `scan_fs/cmake_fetch_attach.rs` 20-70; `scan_fs/declared_attach.rs` |
| Reader table | `cyclonedx/compositions.rs` 373; `tests/corpus_harness_195/invariants/checks/compositions_honesty.rs` 89 |

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.* Constitution 4.2.0.

| Principle | Applies? | Status |
|---|---|---|
| I. Pure Rust, statically linked | no new dependencies | Pass |
| II/III. Trace mode | out of scope | N/A |
| IV. Type-driven, no production `.unwrap()` | the new code is an enum variant; the table is a `match` | Pass |
| V. Specification compliance | no new `waybill:*` field; C105 gains a value; the lowered claims are carried by `compositions` and the SPDX 3 completeness fields (audit cited in spec FR-008's note) | Pass |
| VI. Three-crate architecture | one function moves to `waybill-common`, which both binaries' tests already use | Pass |
| VII. Test isolation | the suite scans synthetic trees `--offline` with a fresh `HOME` | Pass |
| VIII. Completeness | vcpkg and Conan dependencies reach their project | Pass, strengthened |
| IX. Accuracy | no `complete` over an unresolved gem dependency or an unattached file; D1 is kept to where C115 is a real miss | Pass, strengthened |
| X. Transparency | the classifier's exclusion is counted in the document | Pass, strengthened |
| XI/XII. Enrichment | unchanged | N/A |

Post-design re-check: unchanged, all pass.

## Project Structure

### Documentation (this feature)

```text
specs/1995-completeness-claims/
├── spec.md, plan.md, research.md, data-model.md, quickstart.md
├── contracts/wire.md
├── checklists/requirements.md
└── measurements/
    ├── probe.sh, specify-time.md
    ├── baselines.md, predictions.md
    └── after.md, corpus-local.md, quality-bench.md, mutations/
```

### Source Code (repository root)

```text
waybill-cli/src/generate/graph_completeness/{mod.rs, reason_codes.rs}   # gem counted; file-components-unattached (US1, US2)
waybill-cli/src/generate/cyclonedx/compositions.rs                    # explicit arms; reads the moved table (US2, US4)
waybill-cli/src/scan_fs/cmake_fetch_attach.rs                         # is_native_declaration (US3)
waybill-common/src/types/vocab.rs                                     # reader_ecosystem (US4)
waybill-cli/tests/corpus_harness_195/invariants/checks/compositions_honesty.rs  # reads it (US4)
waybill-cli/tests/completeness_claims.rs                              # NEW
docs/reference/sbom-format-mapping.md (C105), docs/ecosystems.md (vcpkg, Conan), CHANGELOG.md, docs/development/spec-notes.md
```

**Structure Decision**: each change sits where its rule already lives; no new module.

## Phases

- **Phase 0, research:** [research.md](research.md), R1–R5.
- **Phase 1, design:** [data-model.md](data-model.md); [contracts/wire.md](contracts/wire.md); [quickstart.md](quickstart.md).
- **Agent context:** `update-agent-context.sh` is not run, per the project's rule.

## Complexity Tracking

None.
