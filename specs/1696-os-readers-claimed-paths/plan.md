# Implementation Plan: The OS-package readers, maven and go_binary run through the cataloger interface

**Branch**: `1696-os-readers-claimed-paths` | **Date**: 2026-12-05 | **Spec**: [spec.md](spec.md)
**Input**: Feature specification from `specs/1696-os-readers-claimed-paths/spec.md`

## Summary

Six OS-package readers (dpkg, apk, pacman, Homebrew, opkg, the sqlite rpm database) and the two readers that consume their file ownership (maven, go_binary) become catalogers. Path claims become something a cataloger declares it produces and something a cataloger declares it reads: the dispatcher hands a reading cataloger the union of the claims of every cataloger listed before it, and records `input-unavailable` for each lost cataloger that declared claims. A claim is OS-owned or not; OS-owned claims reach both claim sets, the others the shared set only.

An OS-package database that exists and cannot be read becomes a recorded failure (a new C255 reason). An absent database stays silent.

The legacy rpm database reader is a stub that returns nothing (R7) and is not moved.

## Technical Context

**Language/Version**: Rust stable, pinned by `rust-toolchain.toml` (1.98.1). No nightly; `waybill-ebpf` untouched. No `+toolchain` on the gate (#1189).
**Primary Dependencies**: existing only: spec 1689's `scan_fs/catalog` (trait, dispatcher, `PathClaims`), spec 1692's failures, spec 1693's `admit` and facts, `serde_json`, `tracing`. **Zero new Cargo dependencies** (FR-016).
**Storage**: N/A. In process per scan.
**Testing**: `cargo nextest` (unit tests in `catalog/` and each reader, integration tests on the binary), baselines saved at the base commit, `cataloger_reachability`, format and corpus goldens, mutation tests.
**Target Platform**: Linux, macOS, Windows (no file-identity claim set on Windows).
**Project Type**: CLI (single workspace; change confined to `waybill-cli`).
**Performance Goals**: none. One measurement: wall time of an image-shaped baseline scan before and after, median of 3, because the running claim union replaces sets built in place (R2).
**Constraints**: with every reader healthy, every document, warning and exit status is unchanged (FR-014); entry order unchanged (FR-012); both claim sets hold what they held (FR-013).
**Scale/Scope**: 8 readers moved, 6 new reader identifiers, 2 trait methods, 1 output kind split in two, 1 context field for claims and 1 for the `os-release` identifier, 4 internal facts, 1 new C255 reason. `read_all` loses 8 direct reader calls and 6 claim-collection calls.

## Constitution Check

*GATE: checked before Phase 0 and again after Phase 1.*

| Principle | Status |
|---|---|
| I. Pure Rust, statically linked | Pass. No new dependency. |
| III. Fail closed | Pass. A reader of claims that cannot be given a producer's claims still runs (spec 1693's rule, confirmed at clarify) and the document says so. |
| IV. Type-driven correctness | Pass. Claim kind is an enum; the new reason joins the closed `Reason` enum and its exhaustive matches. |
| V. Specification compliance | Pass. No new row. C255's value gains one reason string; completeness uses the existing reason code. |
| VI. Three-crate architecture | Pass. Everything is in `waybill-cli`. |
| VII. Test isolation | Pass. Fixtures written by the tests, `waybill-fixture-*` names, `--offline`. |
| VIII, IX. Completeness, accuracy | Pass. No component is added or removed on a healthy scan. |
| X. Transparency | **Improved.** An unreadable package database was a DEBUG line and nothing in the document; it becomes a recorded failure with lowered completeness. |
| Pre-PR verification | The full gate, default features. |

No violations; Complexity Tracking is empty.

**Post-design re-check.** Two spec statements are corrected by the design (both edited in spec.md):

1. FR-008 and User Story 3 said maven and go_binary declare the claimed paths "using spec 1693's declaration", one producer at a time. A spec 1693 input names one fact from one producer and a fact may be named once; claims come from many producers, and a new OS-package reader would then need an edit in maven and go_binary (against User Story 4). Claims get their own declaration instead (R1). The observable behaviour is what the spec describes.
2. go_binary also takes the pip reader's record of which wheel owns which file, computed by hand in the central function. The spec did not list it. It becomes an input from the pip cataloger (R5).

## Project Structure

### Documentation (this feature)

```text
specs/1696-os-readers-claimed-paths/
├── plan.md, research.md, data-model.md, quickstart.md
├── contracts/claims.md
├── checklists/requirements.md
├── measurements/     # hand-called.md, os-readers.md, claim-sets.md, order.md, baseline.md, predictions.md, timing.md, mutations.md, mutate.py
└── tasks.md          # /speckit-tasks
```

### Source Code (repository root)

```text
waybill-cli/src/scan_fs/
├── catalog/
│   ├── mod.rs         # ClaimKind; Cataloger::claims(), ::reads_claims(); CatalogOutput::with_os_claims;
│   │                  # CatalogContext.claims, .os_id; Reason::UnreadableInput
│   ├── dispatch.rs    # running claim unions (os, all); hands them to readers; records lost claim producers;
│   │                  # discards an output that claims without declaring; take_claims returns both unions
│   ├── inputs.rs      # admit: a claims reader listed before a claims producer is rejected
│   ├── builtin.rs     # dpkg, apk, alpm, brew, opkg first; rpm, go_binary, maven last
│   └── testing.rs     # synthetic claim producers and readers
├── walk_registry/mod.rs   # ReaderId::{DPKG, APK, ALPM, BREW, OPKG, RPM}
├── package_db/
│   ├── {dpkg,apk,alpm,brew,opkg,rpm}.rs   # XCataloger; read errors become CatalogError (FR-017)
│   ├── ipk_file.rs    # its claims move from a direct call into the cataloger's output
│   ├── pip.rs         # internal fact RECORD_OWNERS
│   ├── maven.rs       # MavenCataloger; internal fact SCAN_TARGET_COORD
│   ├── go_binary.rs   # GoBinaryCataloger; internal fact MAIN_MODULES
│   └── mod.rs         # read_all: direct calls removed, entries taken at their old places, facts and claims taken;
│                      # SharedPilotOutput loses maven_paths and go_binary_candidate_paths
waybill-cli/tests/
├── os_readers_on_trait.rs            # NEW: baselines, claims, lost reader, unreadable database, three formats, three scans
├── fixtures/os_readers_on_trait/     # NEW: baselines saved at the base commit
└── cataloger_reachability.rs         # the 8 readers, with a control from the base commit's direct calls
docs/reference/sbom-format-mapping.md   # C255: the new reason
docs/architecture/scanning.md, CHANGELOG.md, CLAUDE.md (one line, by hand)
```

**Structure Decision**: claims stay a kind of cataloger output in `catalog/`, with the reading side beside it. No new module.

## Phases

1. **Measure** (FR-001 to FR-005): the hand-called list; each OS reader's inputs, returns and drop paths with a tree per reachable path; writers and readers of each claim set; order and pairwise swaps; baselines; timing. Committed before any production change.
2. **Predict** (FR-019): for each tree that reaches a read error, the document after the change, written before the code.
3. **Claims in the interface**: `ClaimKind`, the two trait methods, the dispatcher's unions, `admit`'s rule, `take_claims`. Unit tests with synthetic catalogers. No built-in uses it yet; documents identical.
4. **OS readers**, one at a time in today's order (dpkg, apk, alpm, brew, opkg, rpm), each: identifier, cataloger, entries taken at the old place, the direct call and its claim call deleted, baselines identical. ipk_file's claims move in the same phase.
5. **maven and go_binary**: catalogers reading claims; the three internal facts; `SharedPilotOutput` shrinks.
6. **Read errors** (FR-017, FR-018): the new reason; each reader returns it; the predicted documents are compared.
7. **Verify**: reachability with its control, mutations, timing again, the full gate, the corpus run on the branch.

Phases 3 to 5 change no document. Phase 6 is the only one that does, and only for the predicted trees.

## Risks

| Risk | Mitigation |
|---|---|
| OS readers ran before the tree walk and now finalize after it; something in the walk read their output | Phase 1 lists every read of `out` and of both claim sets between the old call sites and the walk (read at plan time: none, the walk takes neither). FR-004's swaps are run, not reasoned. |
| Log lines of OS readers move after the walk's | Spec 1694 accepted that different readers' lines may reorder (spec FR-014). Warning baselines are compared as sets of lines; a reorder is listed in `baseline.md`, a lost or new line fails. |
| maven or go_binary sees a different claim set from today's | Today both see OS claims plus ipk claims plus every cataloger's claims. Listed last, they see the same union. A test compares the set each is handed with the base commit's on the two-database baseline. |
| The OS claim set gains ipk or cataloger claims, or loses a reader's | `take_claims` returns the two unions separately; the existing test `os_claimed_paths_hold_os_package_claims_only` stays, and a mutation swaps the kinds. |
| Cloning large claim sets (a full distribution image claims on the order of 10^5 paths) | The dispatcher keeps two running unions and moves each accepted output's claims into them; a reader borrows the union. No per-reader copy. Timing measured before and after. |
| A reader that today returns an error for an absent database starts recording failures on ordinary scans | FR-018, measured first. Read at plan time: dpkg, apk and pacman return nothing when the database is absent; Homebrew and rpm are measured in phase 1. |
| The new failure withdraws an inferred root (spec 1695: a failure could be anywhere) | Intended and predicted: an unreadable database means the scan did not see what was installed. A root at the scan root, an image, or a named root is unaffected. Each prediction states the root. The same scan records maven and go_binary as `input-unavailable` and lowers maven and golang completeness, on every such tree (analysis C1, confirmed by the maintainer). |
| `--no-binary-scan=go` leaves go_binary unregistered and the dispatcher counts it lost | Nothing reads go_binary. A test scans with the flag and asserts C255 is absent. |
| A cataloger returns claims it did not declare, so a lost producer would go unrecorded | The dispatcher discards such an output whole, as it does one with an undeclared fact; a test over the built-ins asserts every one that can claim declares it. |
| The archive merge and `repo report` read the claim sets or count entries at the old sites | Phase 1's reader list covers both; baselines include a tree with an archive holding a package database. |

## Complexity Tracking

None.
