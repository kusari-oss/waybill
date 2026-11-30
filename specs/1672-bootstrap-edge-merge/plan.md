# Implementation Plan: A runtime package attributed only to the bootstrap compiler

**Branch**: `1672-bootstrap-edge-merge` | **Date**: 2026-11-29 | **Spec**: [spec.md](spec.md)
**Input**: Feature specification from `/specs/1672-bootstrap-edge-merge/spec.md`

## Summary

`os-string@2.0.10` is unscoped on moat and shellcheck, but every edge it has
goes into `ghc-binary-9.8.4` boot libraries (research R4). Measure first: a
committed probe reads CI-captured Linux closures (`nix derivation show -r`) and
records every `os-string-*` derivation, its compiler, its consumers and their
compilers (FR-001). The fix then follows the hypothesis the record names
(research R6): (a) correct `ClosureCompilers.by_member`, (b) correct the join
from a consumer to the `os-string` its own compiler built, or (c) no code
change, only a documented finding. In every branch a new corpus invariant I13
guards the shape (FR-005).

## Technical Context

**Language/Version**: Rust stable, pinned by `rust-toolchain.toml` (1.98.1). No nightly; `waybill-ebpf` untouched. No `+toolchain` on the gate (#1189).
**Primary Dependencies**: Existing only: `ClosureCompilers` (`haskell_packages/closure_compilers.rs`), `closure/graph.rs::relationships`, `closure_identity::emit_declared_edges`. Probe: Python 3 stdlib, run with `-I -B`. **Zero new Cargo dependencies** (FR-007).
**Storage**: N/A. In-process per scan. Captures are CI artifacts; only their digests and the probe's output are committed.
**Testing**: cargo-nextest via the gate; a stub-nix closure fixture (`waybill-fixture-*`) in all three formats with `assert_parity`; new corpus invariant I13; a mutation test on whatever the fix changes.
**Target Platform**: all waybill hosts. The captures are `x86_64-linux` (the corpus pins are Linux-only).
**Project Type**: CLI (single Rust workspace).
**Performance Goals**: none. At most one extra lookup per edge.
**Constraints**: milestone 966's per-compiler edges and spec 1671's role-based scope unchanged (FR-006); closures with one GHC, non-closure scans and openai byte-identical (SC-005).
**Scale/Scope**: one package on two targets (prediction until FR-001), plus anything I13 finds with the same cause.

## Constitution Check

| Principle | Check | Status |
|---|---|---|
| I. Pure Rust, statically linked | no new crate; probe is dev-time Python stdlib, not shipped | pass |
| IV. Type-driven correctness | the decision reads a derivation's compiler (`GhcRelease`), never a name list (FR-003) | pass |
| V. Specification compliance | no new annotation row; edges and scope use existing native carriers | pass |
| VII. Test isolation | fixture is stub-nix, synthetic names, no network | pass |
| IX. Accuracy | an edge or scope changes only where the closure's `inputs.drvs` says it is wrong | pass |
| Measure before designing (CLAUDE.md) | fix design is conditional on the FR-001 record; no hypothesis is coded first | pass |

No violations. Re-checked after Phase 1: unchanged.

## Phase 0 — Research (see [research.md](research.md) R5–R7)

- **R5, capture.** A branch-only step in `public-corpus.yml` runs, per target
  (moat, shellcheck, openai), the reader's own argv
  `nix derivation show -r --option allow-import-from-derivation <policy> <clone>#packages.x86_64-linux.default`,
  plus `nix path-info -r --json` over the selected outputs where the store can
  answer it, and uploads both. The moat capture's digest is checked against the
  recorded control (`898fcdd3…44ab`). If path-info cannot answer, runtime
  membership is recorded as *not measured*; hypotheses (a) and (b) are decided
  from `inputs.drvs` alone.
- **R6, decision table.** Which code changes for each hypothesis.
- **R7, invariant placement.** A new I13, not an I12 extension: I12's subject is
  the boot libraries themselves, I13's is the non-boot component that reaches
  only them.

## Phase 1 — Design

1. **Probe** `measurements/os-string-builds.py <capture.json> [<path-info.json>]`:
   - finds derivations named `os-string-*`;
   - reads each one's GHC from `inputs.drvs` (the `ghc-*`/`ghc-binary-*` input), the
     way `ClosureCompilers` does;
   - lists every derivation with it in `inputs.drvs`, with that consumer's GHC;
   - reports out-path runtime membership when path-info is given;
   - reports whether the GHC 9.10.3 derivation's name or outputs carry an
     `os-string` (the boot-library table, `ghc_boot_libraries.tsv`, answers the
     version shipped).

   Output goes to `measurements/os-string-builds.md`, dated, with input digests.
2. **FR-002 trace**: the record names, for each incoming edge of `os-string` in
   the moat golden, whether `graph.rs` (closure graph) or `emit_declared_edges`
   (declared) produced it. This comes from running the stub-nix repro with one
   producer disabled at a time, not from reading the code.
3. **Fix**: per R6; see [data-model.md](data-model.md).
4. **I13** `invariants/checks/bootstrap_only_reach.rs`, kind
   `runtime-component-reaches-only-bootstrap-libraries`; see
   [contracts/i13-invariant.md](contracts/i13-invariant.md). Registered in the
   must-pass registry for the five closure targets.
5. **Fixture** `waybill-cli/tests/bootstrap_only_reach.rs`: a stub-nix closure
   reproducing the measured shape with `waybill-fixture-*` names, run in all
   three formats. It must fail on main (SC-004), unless the outcome is branch
   (c), when it pins the documented behaviour instead.
6. **Goldens**: through the `public-corpus.yml` dispatch only, excluding the
   #1738 element (FR-008). The diff is checked against the record (SC-003).

## Project Structure

```text
specs/1672-bootstrap-edge-merge/
├── plan.md  research.md  data-model.md  quickstart.md
├── contracts/i13-invariant.md
└── measurements/
    ├── bootstrap-edges.py  spdx-edge-types.py        (R2, R3)
    ├── os-string-builds.py                           (FR-001 probe)
    └── os-string-builds.md                           (dated record)

waybill-cli/
├── src/scan_fs/package_db/nix/haskell_packages/closure_compilers.rs   (branch a)
├── src/scan_fs/package_db/nix/haskell_packages/closure_identity.rs    (branch b, declared edges)
├── src/scan_fs/package_db/nix/closure/graph.rs                        (branch b, closure edges)
└── tests/
    ├── bootstrap_only_reach.rs
    └── corpus_harness_195/invariants/checks/bootstrap_only_reach.rs   (I13)
.github/workflows/public-corpus.yml                                    (branch-only capture step, removed before merge)
```

## Complexity Tracking

None.
