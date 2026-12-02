# Implementation Plan: CMake compile edges, the unreproduced #1717 review findings

**Branch**: `1673-cmake-compile-edge-findings` | **Date**: 2026-11-30 | **Spec**: [spec.md](spec.md)
**Input**: Feature specification from `specs/1673-cmake-compile-edge-findings/spec.md`

## Summary

#1734 lists five concerns from the #1717 review that nobody reproduced. Each story
measures its finding first, using a real-CMake fixture and a dated record. Code
changes only when that record shows a defect. Research has narrowed each finding
to a fixture shape most likely to reproduce it:

- **US1:** a search that an installed record absorbs, leaving a compile edge to a
  removed PURL. Predicted to appear as a CycloneDX-only dangling `dependsOn` (R1).
- **US2:** a `<Name>_DIR` whose prefix walk reaches a build root. Fixed by the
  clarified rule: a build root is never a prefix (R2).
- **US3:** an ExternalProject renamed from its archive filename beside a
  `find_package` of that name. R7.1 doesn't pair them, so both survive (R3).
- **US4:** a timing measurement against a threshold fixed before measuring (R4).
- **US5:** CMake 4.5.1 with Unix Makefiles doesn't write the launcher into the
  compilation database (measured). The Windows/Ninja matrix comes from a temporary
  CI probe (R5).

## Technical Context

**Language/Version**: Rust stable, pinned by `rust-toolchain.toml` (1.98.1). No nightly; `waybill-ebpf` untouched. No `+toolchain` on the gate (#1189).
**Primary Dependencies**: Existing only: `serde`/`serde_json`, `tracing`; spec 1653's `build_tree::{compile_db, file_api}` and `cmake_search_pair`. **Zero new Cargo dependencies** (FR-011).
**Storage**: N/A. All state is in process per scan.
**Testing**: `cargo nextest run` plus doctests. Fixtures are reduced real CMake build trees (spec 1653 `reduce.py` pattern), materialised into temp dirs. The Docker probe uses CMake 3.31.6 and 4.4.5 from PyPI. Probes are bash plus Python 3 stdlib, run with `-I -B`.
**Target Platform**: Linux, macOS and Windows hosts. MSVC captures come from a `windows-latest` runner.
**Project Type**: CLI (`waybill sbom scan --cmake-build-tree`).
**Performance Goals**: US4 decision rule (R4): compile-edge cost ≤ 10% of scan wall time and ≤ 2 s on both measured trees. This is policy, set before measuring.
**Constraints**: Scans without `--cmake-build-tree` are byte-identical to `main` (SC-004). No scan-time network access, and no new subprocess.
**Scale/Scope**: Five stories. Code changes are confined to `compile_db.rs`, `cmake.rs` `compile_edges`, `cmake_search_pair.rs`, `cmake_fetch_attach.rs` `attach_compile`, and (US5 only) `file_api.rs`.

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

| Principle / rule | Status | Note |
|---|---|---|
| I. Pure Rust, statically linked | PASS | No dependencies added. |
| Operating modes / Boundary 1 | PASS | Scan mode only; trace mode untouched. |
| III. Fail closed (scan analogue: report, never pad) | PASS | US1 drops and **counts** an edge it can't place (C246 `compile-edges-dropped`), rather than emitting a dangling one. |
| IV. No `unwrap` in production | PASS | Tests use the `cfg_attr(test, allow(clippy::unwrap_used))` convention. |
| VIII. Completeness | PASS | US2 removes false edges only. Its positive control keeps the staged sub-package edge, so no real dependency is lost. |
| Format parity (C-row audit) | PASS | A new C246 key goes in `sbom-format-mapping.md` and `reading-a-mikebom-sbom.md` (FR-009) and is checked by the parity extractor (FR-010). |
| Measure before designing (CLAUDE.md) | PASS | Every verdict comes from a fixture. R4's numbers are labelled as policy, and R5 cites a committed probe. |
| Pre-PR gate (constitution 4.1.0) | PLANNED | `./scripts/gate.sh … prepr -- ./scripts/pre-pr.sh` with both `--expect` signals, default features. |

No violations, so Complexity Tracking is empty.

**Post-design re-check**: unchanged. The design adds one C246 key (only if US1
reproduces) and no CLI flags.

## Project Structure

### Documentation (this feature)

```text
specs/1673-cmake-compile-edge-findings/
├── plan.md
├── research.md          # R1–R6
├── data-model.md
├── quickstart.md
├── contracts/
│   └── compile-edges.md # resolution rules + C246 delta
├── measurements/
│   ├── launcher-probe.sh / .md   # R5, measured 2026-11-30
│   ├── probe/                    # US1–US3 fixture builder (extends spec 1653's)
│   ├── msvc-probe/               # US5 workflow + reducer
│   ├── us1-stale-targets.md      # one record per story
│   ├── us2-build-root-prefix.md
│   ├── us3-ranking.md
│   ├── us4-performance.md
│   └── us5-msvc.md
└── tasks.md             # /speckit.tasks
```

### Source Code (repository root)

```text
waybill-cli/src/scan_fs/
├── cmake_search_pair.rs           # US1: `pair` also returns removed-search → absorbing PURL
├── cmake_fetch_attach.rs          # US1: `attach_compile` rewrites through it; drops + counts the rest
├── mod.rs                         # US1: threads the map; C246 `compile-edges-dropped`
└── package_db/
    ├── cmake.rs                   # US3: `compile_edges` ranking; US2: build-root set into Resolver
    └── cmake/build_tree/
        ├── compile_db.rs          # US2: rule 3 skips build roots; US5: launcher/flag spellings
        └── file_api.rs            # US5: only if fragments show a missed spelling

waybill-cli/tests/
├── cmake_compile_edges.rs         # new: one test group per story
├── cmake_bt_harness/mod.rs        # harness extracted from cmake_build_tree.rs; included via #[path] by the two CMake test files only
└── fixtures/cmake_build_tree/
    ├── c1673-paired-search/       # US1
    ├── c1673-build-root-prefix/   # US2 (#1734 shape)
    ├── c1673-staged-subpackage/   # US2 positive control
    ├── c1673-archive-named-ep/    # US3 (a)
    ├── c1673-github-named/        # US3 (b)
    └── c1673-msvc-*/              # US5, per captured configuration

.github/workflows/msvc-probe-1673.yml  # temporary; deleted before the PR leaves draft (R5)
```

**Structure Decision**: single Rust workspace. Every change sits in the CMake
reader and its two attach passes. Tests follow spec 1653's materialised-fixture
harness, moved into `tests/cmake_bt_harness/` so both test files share it. It
can't go in `tests/common/`, which 196 test files include, because it depends on
`corpus_harness_195`, which only 18 of them do.

## Story order and gates

1. **Measurement first, all stories (no production code):** probes, fixtures and
   five records, each with a verdict. US4 and US5 run in CI in parallel with local
   US1–US3 work.
2. **Then fixes, only for reproduced stories,** in priority order: US1, US2, then
   US4 and US5 (P2), then US3 (P3). Each fix lands with a mutation test (SC-003).
3. **Stories that don't reproduce:** keep the fixture as a regression test, and
   for US3 correct the comment. Their #1734 line links the record.

## Complexity Tracking

None.
