# Implementation Plan: `--no-binary-scan` is a cataloger deselection (#1484 part 2)

**Branch**: `1956-no-binary-scan-selection` | **Date**: 2026-12-14 | **Spec**: [spec.md](spec.md)
**Input**: Feature specification from `specs/1956-no-binary-scan-selection/spec.md`

## Summary

`--no-binary-scan` stops keeping the binary catalogers out of the default set. Instead it removes them from the selection, after the operator's own terms (research R3). Everything downstream already handles a deselection: registration, C255, C256, the verdict, the compositions, `--fail-on-lost-reader` and root containment. They were built by spec 1703 and are exercised by `--catalogers`. So the change is confined to how `Selection` computes its set, plus one registration branch.

**What stays as it was:**
- refusing a selection that adds a removed cataloger back, and its message;
- tag expansion skipping those catalogers;
- C153;
- the flag's syntax and its variable.

**The rest:**
- **Documents:** the 51 committed documents scanned with the flag change in predicted fields (R6). Under `--no-package-db` the flag's documents stay the same (R4).
- **C153's row:** gains a values clause, which a test holds equal to the flag (R8).
- **Item 3 is dropped** (spec measurement 4).

## Technical Context

**Language/Version**: Rust stable, pinned by `rust-toolchain.toml` (1.98.1). No nightly; `waybill-ebpf` untouched. No `+toolchain` on the gate.
**Primary Dependencies**: existing only: `clap` (`BinaryScanMode`'s `ValueEnum`), `serde_json`, spec 1703's `scan_fs/catalog/selection.rs`, spec 1954's `parity::catalog::catalog_values`. **Zero new Cargo dependencies.**
**Storage**: none.
**Testing**: `cargo nextest`, with a subset selected at build time per step (R10); the gate; the corpus; unit tests in `selection.rs`; the six document suites and `no_binary_scan_*`; a checker for the 51 documents' diffs.
**Target Platform**: every host waybill builds on.
**Project Type**: CLI.
**Performance Goals**: none. The same catalogers are skipped as before.
**Constraints**: documents change only for flagged scans, in predicted fields. The corpus goldens are unchanged.
**Scale/Scope**: one module (`selection.rs`), one registration branch, 51 documents, the docs listed in R9.

## Constitution Check

| Principle | Status |
|---|---|
| III. Fail closed | Pass. Contradicting selections are still refused before the scan. |
| V. Specification compliance | Pass. No new fields; the records are spec 1703's. |
| X. Transparency | Pass, and the point: a scan that skipped binaries no longer says `complete`. |
| Pre-PR verification | The gate, then the corpus on the branch head. |

**After design:** no violation. The behaviour change for existing flag users is deliberate (decided 2026-12-14), predicted per document, and stated in the CHANGELOG.

## Project Structure

### Documentation

```text
specs/1956-no-binary-scan-selection/
├── spec.md, plan.md, research.md, data-model.md, quickstart.md
├── contracts/cli.md
├── checklists/requirements.md
└── measurements/
    ├── documents.tsv      # the 51 documents: mode, other flags, predicted fields
    ├── check_diff.py      # regenerated against base, with the predicted fields masked
    └── mutate.py, mutations.md
```

### Source code

```text
waybill-cli/src/scan_fs/catalog/selection.rs   # FlagState::removes; keeps_out without the binary branches; Selection applies removals
waybill-cli/src/scan_fs/package_db/mod.rs      # the go_binary registration branch keyed on keeps_out, removed
waybill-cli/src/cli/scan_cmd.rs                # the flag's help text
waybill-cli/src/parity/catalog.rs              # C153 values test
docs/reference/sbom-format-mapping.md          # C153's values clause
docs/architecture/scanning.md, docs/user-guide/cli-reference.md, CHANGELOG.md
```

## Order of work

1. **Predict** (`documents.tsv`): each of the 51 documents, with its mode, its other flags and its predicted fields. Also every test that asserts the old record (R7).
2. **Tests first:** the unit tests in `selection.rs`:
   - each mode's removals are deselected;
   - removals are applied after bare and `+`/`-` terms;
   - `+` and bare additions are refused, with the same message;
   - a tag skips them;
   - `--no-package-db` leaves nothing to deselect.
3. **The fold:** `FlagState::removes`; `keeps_out` without the binary branches; `Selection` applying removals; the `go_binary` branch removed. Run the subset.
4. **Documents:** regenerate the six suites' baselines. `check_diff.py` compares whole documents with only the predicted fields masked: the root, components and edges must be unchanged, and every predicted document must have changed. Update the tests from R7 to the new record.
5. **C153:** the values clause, and its test.
6. **Docs:** the help text, `cli-reference.md`, `scanning.md`, the CHANGELOG, and `CLAUDE.md` by hand.
7. **Mutations** of new logic only: the removal rule, application order, the refusal, tag expansion, the registration branch, the C153 test.
8. **Gate,** then push, dispatch the corpus and open the PR together. After the land: the item 3 comment on #1484, then close it if nothing remains.

## Complexity Tracking

None.
