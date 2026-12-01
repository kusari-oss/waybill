# Implementation Plan: CMake compile edges, rank a fetch/search tie by resolution rule

**Branch**: `1677-compile-edge-rule-rank` | **Date**: 2026-12-01 | **Spec**: [spec.md](spec.md)
**Input**: Feature specification from `specs/1677-compile-edge-rule-rank/spec.md`

## Summary

#1757 says `compile_edges` picks between a fetch and a search of one name by PURL
sort order, not by the rule that resolved the include. Reading the code (R1) narrows
where this can go wrong:

- A search's PURL is `pkg:generic/<name>` with no version, so it wins every rank-1
  tie with an ExternalProject. The one exception is a fetch whose name differs only
  in case.
- FetchContent ranks 0 and beats a search outright.
- The issue's `pkg:bitbucket` example can't occur, because fetches are only
  `pkg:github` or `pkg:generic`.

So US1 builds real CMake trees for:
- (b) a wrapper-named FetchContent beside `find_package` of that name, the primary
  candidate;
- (c) a case-differing archive-named ExternalProject.

Each is built in a same-owner and a split-owner layout (R3), so that a wrong target
shows up as an edge. Code changes (R4: rule kind carried on `Target::Name`, per-kind
lookup with today's choice as the fallback) only if a record shows a visible
difference.

## Technical Context

**Language/Version**: Rust stable, pinned by `rust-toolchain.toml` (1.98.1). No nightly; `waybill-ebpf` untouched. No `+toolchain` on the gate (#1189).
**Primary Dependencies**: Existing only: `serde_json`, `tracing`; spec 1653's `build_tree::compile_db::{Resolver, Target}`, spec 1539's wrapper binding and `name_from_archive`, spec 1673's test harness. **Zero new Cargo dependencies** (FR-008).
**Storage**: N/A. All state is in process per scan.
**Testing**: `cargo nextest run` plus doctests. Fixtures are reduced real CMake build trees (`@SRC@`/`@BUILD@`/`@PREFIX@`/`@DEPS@`), materialised by `tests/cmake_bt_harness`. The probe is a copy of spec 1673's Docker probe (pinned Debian digest, CMake 3.31.6 and 4.4.5 from PyPI, Ninja).
**Target Platform**: Linux, macOS and Windows hosts. The fixtures are built on Linux.
**Project Type**: CLI (`waybill sbom scan --cmake-build-tree`).
**Performance Goals**: none new. Any lookup change is O(1) per resolved include, against spec 1673's US4 numbers.
**Constraints**: FR-006 byte-identity on every existing fixture and corpus golden. No scan-time network, no new subprocess.
**Scale/Scope**: three stories. A code change (conditional) is confined to `compile_db.rs` (`Target`) and `cmake.rs` `compile_edges`.

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

| Principle / rule | Status | Note |
|---|---|---|
| I. Pure Rust, statically linked | PASS | No dependencies added. |
| Operating modes / Boundary 1 | PASS | Scan mode only. |
| III. Fail closed (scan analogue) | PASS | No edge is invented. FR-005 keeps today's choice where the rule's kind has no candidate. |
| IV. No `unwrap` in production | PASS | Tests use the `cfg_attr(test, allow(clippy::unwrap_used))` convention. |
| VIII. Completeness | PASS | R4 retargets edges and drops none. |
| IX. Accuracy | PASS | This is the point of the spec: an edge names the component the build compiled against. |
| X. Transparency | PASS | No new C-row. The C245 `basis` follows the chosen entry, as now. |
| Format parity | PASS | Edge parity (row B1) is asserted on every new fixture. |
| Measure before designing (CLAUDE.md) | PASS | R1–R3 only choose fixture shapes. Verdicts come from fixtures (FR-002/003). |
| Pre-PR gate (constitution 4.1.0) | PLANNED | `./scripts/gate.sh … prepr -- ./scripts/pre-pr.sh` with both `--expect` signals, default features. |

No violations, so Complexity Tracking is empty.

**Post-design re-check**: unchanged. R4 adds no CLI flag, no annotation key and no
C-row.

## Project Structure

### Documentation (this feature)

```text
specs/1677-compile-edge-rule-rank/
├── plan.md
├── research.md            # R1–R5
├── data-model.md
├── quickstart.md
├── contracts/
│   └── compile-edges.md   # C6: rule-kind ranking (conditional)
├── measurements/
│   ├── probe/             # copy of spec 1673's probe + the new configurations (R5)
│   │   └── project/{fc-wrapper-same,fc-wrapper-split,ep-case-same,ep-case-split}/
│   └── us1-tie.md         # the verdict record, one row per shape × layout
├── checklists/requirements.md
└── tasks.md               # /speckit.tasks
```

### Source Code (repository root)

```text
waybill-cli/src/scan_fs/package_db/
├── cmake.rs                        # compile_edges: per-kind lookup (conditional, R4); comment (US3, always)
└── cmake/build_tree/compile_db.rs  # Target::Name carries the rule kind (conditional, R4)

waybill-cli/tests/
├── cmake_compile_edges.rs          # spec 1673's file; adds a 1677 section
└── fixtures/cmake_build_tree/
    ├── c1677-fc-wrapper-same/
    ├── c1677-fc-wrapper-split/
    ├── c1677-ep-case-same/
    └── c1677-ep-case-split/

specs/1673-cmake-compile-edge-findings/measurements/us3-ranking.md  # "Latent risk" points here (US3)
```

**Structure Decision**: single Rust workspace. Any change stays inside the CMake
reader's compile-edge resolution. The fixtures follow spec 1673's naming and harness.
A configuration whose build fails or can't produce the tie is kept in the probe and
recorded (FR-002 "unreachable") but gets no test fixture.

## Story order and gates

1. **US1, measurement only:** copy the probe; build the four configurations under
   both CMake versions; reduce; scan with the current binary and with an R4 variant
   binary; write `us1-tie.md`. Gate: every shape × layout has a verdict.
2. **US2, only if a row is "reproduced":** implement R4; the reproducing fixture(s)
   become tests; mutation check (revert R4, test fails); FR-006 via the full gate.
3. **US3, always:** correct the comment; point spec 1673's `us3-ranking.md` here;
   answer #1757; add a CLAUDE.md Recent Changes line, by hand (do **not** rerun
   `update-agent-context.sh`, which deleted entries during spec 1673).

## Complexity Tracking

None.
