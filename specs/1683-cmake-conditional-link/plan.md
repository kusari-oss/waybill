# Implementation Plan: A CMake link under a condition that holds by default does not make a library optional

**Branch**: `1683-cmake-conditional-link` | **Date**: 2026-12-03 | **Spec**: [spec.md](spec.md)
**Input**: Feature specification from `specs/1683-cmake-conditional-link/spec.md`
**Base**: `main` at `bb8dc224` (#1758 and #1783 merged)

## Summary

Spec 1543's link half marks an installed-library record Optional
(C122 `cmake-conditional-link`) when every link to it sits inside any block. Spec 1641
narrowed the same rule for fetches and searches to "Optional only when the
chain does not hold by default". The link half never got that change.
`measurements/control.md` reproduces the defect for every block-enclosed
link-only case at the branch base.

Approach (research R1–R6): the link reader evaluates each link's chain with
spec 1641's `Defaults::chain` while it reads the file, as `fetches.rs` does for
searches. It uses the `ReachMap` defaults already computed for the scan, the
include-site branches carried through `include()`, and grouping-preserving
tokens. `LinkDeclaration` carries `runs`. `cmake_link_attach::attach` then splits
the records whose links are all in blocks into `conditional` (none runs:
Optional, as today) and a new `conditions_only` (one runs: C235, no scope).
Because the combined rule in `cmake_search_pair::record_scopes` reads only
`conditional`, FR-005 needs no change there. A log-only commit comes first,
carrying the evaluation and two census events, so SC-001 is measured before
the rule changes. The census informs priority and doesn't gate the fix
(Clarifications).

## Technical Context

**Language/Version**: Rust stable, pinned by `rust-toolchain.toml` (1.98.1). No nightly; `waybill-ebpf` untouched. No `+toolchain` on the gate (#1189).
**Primary Dependencies**: Existing only: spec 1641's `cmake/conditions.rs` (`Defaults::chain`, `Eval`, `category`, `with_parens`), spec 1614's `cmake/reach.rs` (`ReachMap::defaults_for`), spec 1653's `BuildEvidence::overlay_for`, `tracing`, `serde_json`. **Zero new Cargo dependencies** (FR-010).
**Storage**: N/A. In process per scan.
**Testing**: `cargo nextest` (unit tests in `links.rs` and `cmake_link_attach.rs`; integration in `waybill-cli/tests/installed_record_scope.rs`), the probe in `measurements/probe/`, the public-corpus harness, and TheRock via the SDK fixture repository's `census-conditions.yml` and `measure-source`.
**Target Platform**: every host waybill builds on; scan mode only.
**Project Type**: CLI (`waybill sbom scan`).
**Performance Goals**: TheRock source-tree scan ≤ 1.05× the branch base, median of ≥3 (SC-006).
**Constraints**: FR-006 (edges, owners, anchors unchanged); FR-008 (byte-identical without block-enclosed links); C235 strings byte-identical.
**Scale/Scope**: about 4 source files and 1 doc; the reach on corpora is unmeasured until SC-001.

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

| Principle / rule | Status | Note |
|---|---|---|
| I. Pure Rust, statically linked | PASS | No dependencies added. |
| Operating modes / Boundary 1 | PASS | Scan mode only. |
| III. Fail closed (scan analogue) | PASS | *Unknown* keeps a record in scope, spec 1269's safe direction; C235 still records what gates it (FR-004). |
| IV. No `unwrap` in production | PASS | Tests use `cfg_attr(test, allow(clippy::unwrap_used))`. |
| V. Specification compliance | PASS | Scope stays native (CycloneDX `scope`, SPDX 2.3 `OPTIONAL_DEPENDENCY_OF`); C235's no-native-carrier audit is unchanged. |
| VIII. Completeness | PASS | No component or edge is dropped (FR-006, L4). |
| IX. Accuracy | PASS | The point of the spec: a library the default build links stops being reported as optional. |
| X. Transparency | PASS | No new C-row; C235 now also appears on in-scope records, documented under FR-009. |
| Format parity | PASS | Parity-check and schema validation on every fixture (SC-007, L5). |
| Measure before designing (CLAUDE.md) | PASS | Defect measured on fixtures (`measurements/control.md`); reach measured by the census before the rule changes (SC-001, R7). No corpus figure is predicted. |
| Pre-PR gate (constitution 4.1.0) | PLANNED | `./scripts/gate.sh … prepr -- ./scripts/pre-pr.sh` with both `--expect` signals, default features. |

No violations, so Complexity Tracking is empty.

**Post-design re-check**: unchanged. The design adds two fields to an internal
struct, one map to `LinkAttachment` and one field to `Declarations`, and no CLI
flag, annotation key or catalog row.

## Project Structure

### Documentation (this feature)

```text
specs/1683-cmake-conditional-link/
├── spec.md
├── plan.md              # this file
├── research.md          # R1–R8
├── data-model.md
├── quickstart.md
├── contracts/
│   └── link-scope.md    # outputs table, invariants L1–L5
├── checklists/requirements.md
├── measurements/
│   ├── control.md       # branch-base fixture control (done)
│   ├── probe/probe.sh
│   ├── census.md        # SC-001 (log-only commit)
│   ├── therock.md       # SC-004, SC-006
│   └── corpus.md        # SC-004
└── tasks.md             # /speckit-tasks
```

### Source Code (repository root)

```text
waybill-cli/src/scan_fs/
├── package_db/cmake.rs                 # pass &decls.reach and build_tree to read_links
├── package_db/cmake/fetches.rs         # Declarations.reach; census() made pub(super)
├── package_db/cmake/links.rs           # with_parens tokens; seed branches; per-link eval, runs, category; census "link"
├── cmake_link_attach.rs                # aggregate on runs; conditions_only; apply_conditions(); census "link-record"
└── mod.rs                              # write C235 for conditions_only after record_scopes
waybill-cli/tests/installed_record_scope.rs   # Background table + US2/US3 fixtures (s1683_*)
docs/reference/sbom-format-mapping.md         # C122 / C235 rows (FR-009)
```

**Structure Decision**: the existing `scan_fs` layout. No new module; the rule
sits beside the reader and the aggregation it changes.

## Phasing

1. **Log-only commit** (SC-001): R3 tokens, R2 seed branches, R4 defaults
   handoff, per-link `eval`/`runs`/`category`, both census events. Scope
   unchanged, so every golden and test is byte-identical. Run the census (R7) and
   write `measurements/census.md`. A record whose links are all in function
   bodies triggers FR-003's follow-up issue.
2. **Rule** (US2–US3): `attach` aggregates on `runs`; `conditions_only` and
   `apply_conditions`; the `mod.rs` call. Fixtures for every Background row and
   US2/US3 scenario, with the branch-base control (SC-002). Mutations for
   SC-005.
3. **Nothing else changes** (US4): existing tests (SC-003), public-corpus
   regeneration (SC-004), TheRock and the quality corpus against a branch-base
   control (SC-004, SC-006), repeat scans (SC-007).
4. **Docs and gate**: FR-009 rows, CLAUDE.md Recent Changes entry, pre-PR gate.

## Follow-ups (not in scope)

- Whether a link's file reach (`add_subdirectory()` under a condition) should
  join its chain, as it does for searches (R2). Deciding it here would make
  records Optional that are required today. File an issue, with the census's
  count of links in conditionally reached files if one is cheap to add.
- FR-003's issue on function-body links, if the census finds any.

## Complexity Tracking

None.
