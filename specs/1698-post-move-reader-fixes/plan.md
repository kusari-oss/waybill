# Implementation Plan: Three fixes after the reader moves

**Branch**: `1698-post-move-reader-fixes` | **Date**: 2026-12-06 | **Spec**: [spec.md](spec.md)
**Input**: #1848, #1850, #1866. Base commit `5da4d0a5`.

## Summary

Three independent changes, each measured before its code.

1. **npm (#1848).** The npm reader stops returning one error for the scan when it meets a version 1 `package-lock.json`. It reads that project as if the file were absent, reads every other project as before, and returns its entries together with one record per skipped lockfile. The interface gains the one thing this needs: a cataloger can return output *and* name a file it could not read. The dispatcher turns each into the C255 entry the document already has.
2. **Exit status (#1850).** `sbom scan` gains `--fail-on-lost-reader` (`WAYBILL_FAIL_ON_LOST_READER`). With it, a scan whose final list of lost readers holds a failure or a known gap writes its documents and exits 3. Without it nothing changes.
3. **Erlang (#1866).** An Erlang main module read from `<p>/src/<name>.app.src` carries the internal directory hint cargo main modules already carry, naming `<p>`. Only root inference reads that hint.

## Technical Context

**Language/Version**: Rust stable, pinned by `rust-toolchain.toml` (1.98.1). No nightly; `waybill-ebpf` untouched. No `+toolchain` on the gate (#1189).
**Primary Dependencies**: existing only: spec 1689's `scan_fs/catalog`, spec 1692's `catalog/failures`, spec 1695's `root_selector::{own_directory, MANIFEST_DIR_KEY}`, `clap`, `tracing`. **Zero new Cargo dependencies** (FR-018).
**Storage**: N/A. In process per scan.
**Testing**: `cargo nextest` integration tests that write their own trees (`waybill-fixture-*` names), baselines saved at the base commit, unit tests in the binary target, a mutation script.
**Target Platform**: Linux, macOS, Windows.
**Project Type**: CLI.
**Performance Goals**: none; no new walk or read. The npm reader reads the same files.
**Constraints**: every document not predicted to change is byte-identical. `tests/polyglot_legacy_lockfile_robustness.rs` passes unchanged.
**Scale/Scope**: about 6 source files, one new test file, one new flag.

## Constitution Check

*GATE: checked before Phase 0 and again after Phase 1.*

| Principle | Status |
|---|---|
| I. Pure Rust, statically linked | Pass. No new dependency. |
| III. Fail closed | Pass, with a stated change. The npm reader's "fail closed before emitting anything partial" becomes "skip the unreadable project and say so". The document names every skipped lockfile and withholds the completeness claim, so nothing partial is presented as whole. |
| IV. Type-driven correctness | Pass. The per-file record uses the closed `Reason` set; the exit decision is an exhaustive match on `failures::Loss`. |
| V. Specification compliance | Pass. No new row, reason or field (clarify). C255's definition gains one sentence. |
| VI. Three-crate architecture | Pass. Everything is in `waybill-cli`. |
| VII. Test isolation | Pass. Trees written by the tests, `--offline`, temporary `HOME`. |
| VIII, IX. Completeness, accuracy | **Improved.** Readable npm projects are no longer dropped. |
| X. Transparency | Pass. Every skip is in the document; the exit status makes the same fact reachable without parsing. |
| Pre-PR verification | The full gate, default features. |

No violations; Complexity Tracking is empty.

**Post-design re-check.** One edit to the spec from the design: FR-015 said "wherever a project's directory is derived". Three other places derive a directory from the same recorded path (the detected-workspaces list, declared-dependency attachment, `--split`), and changing them would change documents of trees with no lost reader, against User Story 3 scenario 4. FR-015 is narrowed to root inference, which is the effect #1866 reports, and FR-001 measures the other three for a report. No other gate changes.

## Project Structure

### Documentation (this feature)

```text
specs/1698-post-move-reader-fixes/
├── spec.md, plan.md, research.md, data-model.md, quickstart.md
├── contracts/fixes.md
├── checklists/requirements.md
└── measurements/        # written during implementation
    ├── erlang-directories.md   # FR-001
    ├── npm-v1.md               # FR-002, FR-003, FR-004
    ├── exit-statuses.md        # FR-005
    ├── baseline.md, predictions.md   # FR-006, FR-007, FR-017
    ├── mutations.md, mutate.py
    └── environment.md
```

### Source Code (repository root)

```text
waybill-cli/src/
├── scan_fs/catalog/mod.rs            # KnownGap, CatalogOutput::with_known_gap(gap, file)
├── scan_fs/catalog/dispatch.rs       # records each as a CatalogFailure; output kept; cataloger not marked lost
├── scan_fs/package_db/npm/mod.rs     # no early return; per-project skip; NpmError removed
├── scan_fs/package_db/erlang.rs      # main module carries MANIFEST_DIR_KEY when under src/
├── cli/scan_cmd.rs                   # --fail-on-lost-reader; execute returns the status
├── cli/sbom_cmd.rs                   # passes the status through
└── main.rs                           # help text only if the flag is global (it is not; see R3)
waybill-cli/tests/
├── post_move_reader_fixes.rs         # new: baselines, the three behaviours, controls
├── fixtures/post_move_reader_fixes/  # baselines saved at the base commit
├── cataloger_errors.rs               # spec 1692's v1 test: baseline and assertions updated (predicted first)
└── root_when_reader_lost.rs          # spec 1695's lost-project helper writes the lockfile alone
docs/
├── reference/sbom-format-mapping.md  # C255: one sentence
├── user-guide/cli-reference.md, configuration.md   # the flag, the variable, exit statuses
└── ecosystems.md                     # npm v1 wording
CHANGELOG.md, CLAUDE.md
```

**Structure Decision**: no new module. The interface change is one builder method and one loop in the dispatcher.

## Phases

1. **Measure and save baselines** at the base commit (FR-001 to FR-007). Write `predictions.md`. Commit.
2. **npm**: `with_known_gap`, dispatcher, reader. Compare with predictions.
3. **Exit status**: flag, variable, status. Docs.
4. **Erlang**: the hint.
5. **Tests and mutations**, docs, CHANGELOG, CLAUDE.md line (by hand; `update-agent-context.sh` is not run, as in spec 1697 R7).
6. **Gate, PR, corpus regeneration and comparison.**

## Risks

- **The lone version 1 tree changes.** Clarify chose "what the project contributes with no lockfile", so a tree whose only npm project is version 1 gains whatever that is. Spec 1692's baseline for exactly that tree (and spec 1695's three) will change. Each is predicted in phase 1 from the same tree with the lockfile removed; `polyglot_legacy_lockfile_robustness.rs` is read for what it asserts beyond the exit status.
- **A consumer assumes a C255 entry means the cataloger's output is absent.** Searched in research R1: the reason-code text, the completeness lowering, root inference and `repo report`. Each is checked against a tree where npm has both entries and a record.
- **Tier C of the npm reader depends on what earlier projects produced.** Removing the early return changes nothing for projects before the version 1 one; for those after, the result must equal the tree with the lockfile removed. FR-009's test compares the two trees directly.
- **The warning text changes.** It says "skipping npm reader for this scan", which becomes false. The new text names the project. Warning sets in baselines change; predicted.
- **Exit status under `repo report` and other commands that scan**: they do not take the flag and are unchanged (stated in the contract).

## Complexity Tracking

None.
