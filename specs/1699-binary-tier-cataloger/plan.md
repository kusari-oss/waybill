# Implementation Plan: The binary tier runs through the cataloger interface

**Branch**: `1699-binary-tier-cataloger` | **Date**: 2026-12-06 | **Spec**: [spec.md](spec.md)
**Input**: #1483 slice 3c-2. Base commit `1593b881`.

## Summary

The binary tier becomes one cataloger, `binary::BinaryTierCataloger`, finalized after every package reader. It declares that it reads path claims and two facts (the Python `RECORD` owners and the installed-library records), computes for itself the three values the outer function computes today, calls the existing `binary::read`, and returns its entries plus four internal facts. `read_all` hands its entries and facts back in named fields, apart from the package readers' entries. `scan_path` stops calling `binary::read` and keeps the three joining steps, now fed from those fields.

Nothing inside `binary::read` changes. The interface changes in one way: a claims reader is handed the OS-only claim set beside the all-claims one.

## Technical Context

**Language/Version**: Rust stable, pinned by `rust-toolchain.toml` (1.98.1). No nightly; `waybill-ebpf` untouched. No `+toolchain` on the gate (#1189).
**Primary Dependencies**: existing only: spec 1689's `scan_fs/catalog`, spec 1693's inputs, spec 1696's claims, `scan_fs/binary`, `package_db::installed_lib::resolve`. **Zero new Cargo dependencies** (FR-017).
**Storage**: N/A. In process per scan.
**Testing**: `cargo nextest` integration tests with baselines saved at the base commit; unit tests in the binary target; a mutation script; a timing script.
**Target Platform**: Linux, macOS, Windows. Claim sets by inode are Unix-only, as today.
**Project Type**: CLI.
**Performance Goals**: scan time within the base commit's run-to-run spread on two trees (FR-013).
**Constraints**: every document byte-identical. No pass sees an entry it did not see before.
**Scale/Scope**: about 8 source files, one new test file. `binary::read` itself is not edited.

## Constitution Check

*GATE: checked before Phase 0 and again after Phase 1.*

| Principle | Status |
|---|---|
| I. Pure Rust, statically linked | Pass. No new dependency. |
| III. Fail closed | Pass. No behaviour of the tier changes; a loss the measurement finds is recorded, not hidden. |
| IV. Type-driven correctness | Pass. The tier's inputs are declared; its outputs are typed facts. |
| V. Specification compliance | Pass. No new row. C255 gains entries only for the tier running without claims, with the existing reason `input-unavailable`. |
| VI. Three-crate architecture | Pass. Everything is in `waybill-cli`. |
| VII. Test isolation | Pass. Trees written by the tests or copied from fixtures in the repository; `--offline`. |
| VIII, IX. Completeness, accuracy | Pass. No component, identification or edge is added or removed (FR-016). |
| X. Transparency | Improved in one case: a scan that lost a claiming reader now says the binary tier ran without those claims. |
| Pre-PR verification | The full gate, default features. |

No violations; Complexity Tracking is empty.

**Post-design re-check.** One point the design adds to the spec's assumptions: `repo report` calls the same central function as a scan and does not run the binary tier today. So the binary cataloger is not added to the list that function uses by default; the scan passes a longer list (research R4). `repo report` is unchanged by construction, and a test says so.

## Project Structure

### Documentation (this feature)

```text
specs/1699-binary-tier-cataloger/
├── spec.md, plan.md, research.md, data-model.md, quickstart.md
├── contracts/binary-tier.md
├── checklists/requirements.md
└── measurements/        # written during implementation
    ├── inputs-outputs.md     # FR-001, FR-003
    ├── losses.md             # FR-002
    ├── timing.md, timing.sh  # FR-004, FR-013
    ├── baseline.md, predictions.md
    ├── scan-path-steps.md    # FR-015
    ├── mutations.md, mutate.py
    └── environment.md
```

### Source Code (repository root)

```text
waybill-cli/src/scan_fs/
├── catalog/mod.rs          # CatalogContext.os_claims; the dispatcher hands a claims reader both sets
├── catalog/dispatch.rs     # passes claims.os; test contexts
├── catalog/context.rs      # include_test_binaries_from_env
├── catalog/builtin.rs      # SCAN_CATALOGERS = BUILTIN_CATALOGERS + the binary tier
├── catalog/facts.rs        # four declarations
├── binary/mod.rs           # BinaryTierCataloger, the four facts; read() unchanged
├── walk_registry/mod.rs    # ReaderId::BINARY_TIER
├── package_db/mod.rs       # read_all_with returns the tier's entries and facts in named fields
└── mod.rs                  # scan_path: passes SCAN_CATALOGERS; no binary::read call; joins fed from the fields
waybill-cli/src/report/mod.rs   # context field only
waybill-cli/tests/
├── binary_tier_cataloger.rs          # new: baselines, the lost-claims case, controls
├── fixtures/binary_tier_cataloger/
└── cataloger_reachability.rs         # the direct-call search and its control
docs/architecture/scanning.md, docs/reference/sbom-format-mapping.md (C255: the tier among those recorded as run without claims)
CHANGELOG.md, CLAUDE.md
```

**Structure Decision**: one cataloger type in `binary/mod.rs`; no new module.

## Phases

1. **Measure and save baselines** at the base commit (FR-001 to FR-006): inputs and outputs, loss paths, timing, committed documents with binary-tier components, baselines, predictions. Re-check the two clarify answers that rest on reading. **Stop and report if either does not hold.** Commit.
2. **Interface**: `os_claims` on the context; `include_test_binaries` on the context.
3. **The cataloger**: declarations, the three computed values, the call, the facts.
4. **`read_all` and `scan_path`**: named fields; remove the direct call; joins fed from the fields.
5. **Tests, mutations, timing on the branch**, docs, CHANGELOG, CLAUDE.md line (by hand; `update-agent-context.sh` is not run).
6. **Gate, PR, corpus regeneration and comparison.**

## Risks

- **A pass sees binary entries it did not see before.** `read_all` runs passes over the readers' entries after the dispatcher (the Go filters, the installed-database de-duplication, the CMake merge). The tier's entries are taken out by identifier before those passes and returned in their own field. A unit test puts a binary-tier entry those passes would change into a synthetic run and checks it comes back untouched.
- **The installed-library records are edited between the dispatcher and today's call.** If `read_all` changes them after the dispatcher, the cataloger would compute from a different value. Phase 1 measures it; if so, the value the cataloger reads is made the one today's call sees, or the spec is narrowed.
- **The tier's own walk moves inside the dispatcher's timing.** It is the same walk, run once, at a different point. FR-013's measurement decides.
- **Order of entries.** The joins splice at the position where binary entries begin. That position is kept: the readers' entries, then the tier's.
- **`--no-package-db`.** Read in the code: the tier runs only inside the block that runs the readers. Phase 1 confirms with a scan.
- **Other callers of the central function.** `repo report` and the unit tests of `read_all` use the default list, which does not hold the binary tier.
- **Environment variables the tier reads itself** (the fingerprint corpus settings, `WAYBILL_WALKER_DEBUG`, `WAYBILL_OFFLINE`): existing, listed by the measurement, not moved here. FR-008 forbids new ones and moves the one the outer function reads.

## Complexity Tracking

None.
