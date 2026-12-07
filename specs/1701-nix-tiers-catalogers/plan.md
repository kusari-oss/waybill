# Implementation Plan: The Nix closure read runs through the cataloger interface

**Branch**: `1701-nix-tiers-catalogers` | **Date**: 2026-12-06 | **Spec**: [spec.md](spec.md)
**Input**: #1483 slice 3d. Base commit `f61f95c1`.

## Summary

Reading the span narrowed the slice (FR-016):
- **The `--nix-eval` evaluation is a pass.** It sends the names of the Haskell components in hand to `nix` and replaces their versions; it adds nothing. It stays where it is (research R2).
- **Of the closure, one step finds without reading the components in hand: the read.** That is admission, preflight, the `nix` subprocess that resolves the closure, and its licences (R1).

That read becomes a tree-phase cataloger, `nix::closure::ClosureCataloger`.
- It runs at the end of `scan_path`, through its own list (`builtin::SCAN_WIDE_CATALOGERS`, `dispatch::run_unwalked`), so it runs under `--no-package-db` as it always has (amended at implementation, research R3).
- It returns the classified closure, its policy, IFD verdict and system as one internal fact.
- `scan_path` hands the fact out in `ScanResult.nix_closure`, and the scan command reads it where it now calls `closure::resolve`.
- Everything that turns the closure into components (emission and merge, identity, twin merge, store contents, graph, the scope passes) stays in place, in order (R5).
- An archive member's scan never runs the closure (`ScanRequest::for_member`, R4).
- A degradation stays recorded in C190 only (R6).

## Technical Context

**Language/Version**: Rust stable, pinned by `rust-toolchain.toml` (1.98.1). No nightly; `waybill-ebpf` untouched. No `+toolchain` on the gate (#1189).
**Primary Dependencies**: existing only:
- spec 1689's `scan_fs/catalog`, spec 1699's `SCAN_CATALOGERS`, spec 1700's `ScanRequest`;
- `scan_fs/package_db/nix/closure` and `nix/eval`;
- the stub `nix` in `tests/common/nix_stub.rs`.

**Zero new Cargo dependencies** (FR-017).
**Storage**: the existing per-revision nixpkgs cache, unchanged.
**Testing**: `cargo nextest` integration tests through the stub `nix`, with baselines saved at the base commit; the existing closure suites (about 20 files); unit tests; a mutation script; a timing script.
**Target Platform**: Linux, macOS, Windows. The stub is Unix-only, as today.
**Project Type**: CLI.
**Performance Goals**: scan time within the base's spread on a stub closure scan (FR-013).
**Constraints**:
- every document byte-identical;
- no pass moves (FR-008);
- an archive member never runs `nix`.

**Scale/Scope**: about 7 source files and one new test file. The read's code moves from the scan command into `nix::closure`, unchanged.

## Constitution Check

*GATE: checked before Phase 0 and again after Phase 1.*

| Principle | Status |
|---|---|
| I. Pure Rust, statically linked | Pass. No new dependency. |
| III. Fail closed | Pass. Degradations keep their C190 record; `closure_root_contents_verdict` still ends the scan when required. |
| IV. Type-driven correctness | Pass. The closure's options and result are typed (`ClosureOptions`, `ClosureRead`); the member difference is one method. |
| V. Specification compliance | Pass. No new row; C190, C184, C217 and the rest unchanged. |
| VI. Three-crate architecture | Pass. Everything is in `waybill-cli`. |
| VII. Test isolation | Pass. A stub `nix`, `--offline` where the case allows, no real Nix in CI. |
| VIII, IX. Completeness, accuracy | Pass. Nothing found changes (FR-015). |
| X. Transparency | Unchanged. A degradation is recorded once, in its own row (R6). |
| II. eBPF-only observation | Not applicable (scan mode). |
| Pre-PR verification | The full gate, default features. |

No violations; Complexity Tracking is empty.

**Post-design re-check.** The design narrows the spec in two ways, recorded in the spec's Assumptions:
- The evaluation is a pass and does not move (R2).
- Of the closure, only its read moves; its join stays in the scan command (R5).

The spec's FR-016 anticipated a split; this is that narrowing, decided before code.

## Project Structure

### Documentation (this feature)

```text
specs/1701-nix-tiers-catalogers/
├── spec.md, plan.md, research.md, data-model.md, quickstart.md
├── contracts/closure-read.md
├── checklists/requirements.md
└── measurements/
    ├── inputs-outputs.md   # FR-001
    ├── span-steps.md       # FR-002 (R1 made exact, with what each step reads and writes)
    ├── losses.md           # FR-003, FR-005
    ├── timing.md, timing.sh
    ├── baseline.md, predictions.md
    ├── execute-steps.md    # FR-014
    ├── mutations.md, mutate.py
    └── environment.md
```

### Source Code (repository root)

```text
waybill-cli/src/scan_fs/
├── package_db/nix/closure/mod.rs  # ClosureOptions, ClosureRead, READ fact, ClosureCataloger, read(); nixpkgs_revision_for_licenses moved here
├── catalog/mod.rs                 # CatalogContext.nix_closure
├── catalog/builtin.rs             # SCAN_CATALOGERS gains the closure read after the binary tier
├── catalog/facts.rs               # READ declared
├── walk_registry/mod.rs           # ReaderId::NIX_CLOSURE
├── archive/merge.rs               # ScanResult.nix_closure: parent kept, member None
└── mod.rs                         # ScanRequest.nix_closure, for_member turns it off; scan_path takes the fact
waybill-cli/src/cli/scan_cmd.rs    # ClosureOptions built from the flags; step 2's block replaced by reading ScanResult.nix_closure
waybill-cli/src/report/mod.rs      # context field only
waybill-cli/tests/
├── nix_closure_cataloger.rs       # new: baselines through the stub, controls
└── cataloger_reachability.rs      # no call to closure::resolve / preflight / admission from scan_cmd
docs/architecture/scanning.md, CHANGELOG.md, CLAUDE.md
```

## Phases

1. **Measure and save baselines** at the base commit (FR-001 to FR-006):
   - inputs and outputs;
   - the exact step table;
   - degradation paths, predicted first;
   - what graph completeness says for a degraded closure;
   - whether the scan's `offline` and `WAYBILL_OFFLINE` agree;
   - whether `ClassifiedClosure` and the policy types are `Send + Sync`;
   - that nothing between `scan_path` returning and step 2 is read by step 2;
   - baselines, timing and predictions.

   **Stop and report** if step 2 reads anything the scan produced, or the closure's types cannot be a fact. Commit.
2. **Interface**: `ClosureOptions` in the context and in `ScanRequest`; `for_member` turns it off; `ScanResult.nix_closure` and its merge rule.
3. **The cataloger**: the read moved unchanged into `nix::closure`, returning `READ`.
4. **The scan command**: build `ClosureOptions`; replace step 2's block with the fact; nothing after it changes.
5. **Tests, mutations and timing**; the FR-014 list; docs, CHANGELOG and the CLAUDE.md line (by hand).
6. **Gate, PR, corpus regeneration** (the `nix-closure-*` targets included).

## Risks

- **The read runs earlier.** It now runs inside `scan_path`, before the scan command's enrichment and filters. It reads none of their outputs (phase 1 checks). Only the order of log lines changes.
- **An archive holding a flake.** Without `for_member`, each member's scan would run `nix`. A test pins one run per scan.
- **`ScanResult` gains a field.** `archive::merge` destructures it with no `..`, so the compiler forces a rule.
- **Fact types.** `ClassifiedClosure` may hold non-`Send` data. If it does, phase 1 stops and the plan carries it in an owned, `Send` form, or the spec is narrowed again.
- **`closure_root_contents_verdict`** can end the scan. It stays after the read, as today. Its relative order with other errors is unchanged, because both are in the scan command after the scan returns.
- **The corpus closure goldens are Linux-only.** They are regenerated through the corpus workflow; the local proxy is the stub suites.

## Complexity Tracking

None.
