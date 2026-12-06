# Implementation Plan: The last readers called directly run through the cataloger interface

**Branch**: `1697-last-four-readers` | **Date**: 2026-12-06 | **Spec**: [spec.md](spec.md)
**Input**: Feature specification from `specs/1697-last-four-readers/spec.md`

## Summary

The Yocto image-manifest, pants and Helm readers become catalogers; the Berkeley DB rpm stub and its call are deleted. After this the scan's central function (`read_all`) calls no reader by name: it runs the dispatcher, takes each cataloger's entries at the place they always joined the result, and copies facts into the fields that carried them.

- **Yocto image manifest**: entries only, from a fixed path.
- **pants**: entries and its part of the resolve summary, returned as the existing `pants::RESOLVE_PART` fact. It is listed before the other producers of that fact, so its part still leads the merge.
- **Helm**: entries and how the chart was extracted, as a new internal fact. Its options (whether to render, the render timeout) come from the context. A chart that cannot be read is a recorded failure, `unreadable-input`, with the file the error names. A failed render stays a warning with the unrendered result.
- **`--include-legacy-rpmdb`**: accepted, documented as having no effect, one warning when passed. The value is no longer threaded into the scan.

## Technical Context

**Language/Version**: Rust stable, pinned by `rust-toolchain.toml` (1.98.1). No nightly; `waybill-ebpf` untouched. No `+toolchain` on the gate (#1189).
**Primary Dependencies**: existing only: `scan_fs/catalog` (trait, dispatcher, facts, context), `serde_yaml` (Helm, already used), `tracing`, `clap` (help text). **Zero new Cargo dependencies** (FR-017).
**Storage**: N/A. In process per scan.
**Testing**: `cargo nextest` (unit tests in `catalog/` and `package_db/`, integration tests on the binary), baselines saved at the base commit, `cataloger_reachability`, format and corpus goldens, mutation tests.
**Target Platform**: Linux, macOS, Windows.
**Project Type**: CLI (single workspace; change confined to `waybill-cli`).
**Performance Goals**: none. No reader's work changes; three more registrations that match nothing in the walk (or, for pants, whatever R2 finds it walks itself).
**Constraints**: with every reader healthy, documents, exit status and the set of warnings are unchanged (FR-015); entry order unchanged (FR-008); the merged pants summary unchanged (FR-009).
**Scale/Scope**: 3 readers moved, 1 stub and its module deleted, 3 new reader identifiers, 1 new internal fact, 1 options value on the context, 1 context field and 1 `scan_path` parameter removed, help text and one warning for a flag. `read_all` loses its last 4 direct reader calls.

## Constitution Check

*GATE: checked before Phase 0 and again after Phase 1.*

| Principle | Status |
|---|---|
| I. Pure Rust, statically linked | Pass. No new dependency. |
| III. Fail closed | Pass. A chart that cannot be read is no longer a silent empty result. |
| IV. Type-driven correctness | Pass. Helm's options are one typed value; its error is a `CatalogError` with a reason from the closed set. |
| V. Specification compliance | Pass. No new row and no new reason: C255 gains a record for Helm under `unreadable-input`. |
| VI. Three-crate architecture | Pass. Everything is in `waybill-cli`. |
| VII. Test isolation | Pass. Fixtures written by the tests, `waybill-fixture-*` names, `--offline`, no `helm` on `PATH`. |
| VIII, IX. Completeness, accuracy | Pass. No component is added or removed on a healthy scan. |
| X. Transparency | **Improved.** The last whole-reader loss known to be a log line only is recorded. `--help` stops describing a reader that does not exist. |
| Pre-PR verification | The full gate, default features. |

No violations; Complexity Tracking is empty.

**Post-design re-check.** One addition to the spec from the design (edited in spec.md): removing the stub leaves `--include-legacy-rpmdb`'s value with no reader to reach, so it is no longer passed into the scan; the flag is handled, with its warning, where the scan command starts (R5).

## Project Structure

### Documentation (this feature)

```text
specs/1697-last-four-readers/
├── plan.md, research.md, data-model.md, quickstart.md
├── contracts/remaining-readers.md
├── checklists/requirements.md
├── measurements/     # readers.md, helm-errors.md, pants-merge.md, environment.md, read-all-steps.md,
│                     # baseline.md, predictions.md, mutations.md, mutate.py
└── tasks.md          # /speckit-tasks
```

### Source Code (repository root)

```text
waybill-cli/src/
├── scan_fs/
│   ├── catalog/
│   │   ├── mod.rs         # CatalogContext: + helm options, − include_legacy_rpmdb
│   │   ├── context.rs     # helm_options_from_env (render setting + timeout, the old defaults and clamp)
│   │   ├── facts.rs       # DECLARED_FACTS: + the Helm extraction mode
│   │   └── builtin.rs     # + yocto manifest, pants, helm at their old finalize places
│   ├── walk_registry/mod.rs   # ReaderId::{YOCTO_MANIFEST, PANTS, HELM}
│   ├── package_db/
│   │   ├── yocto/manifest.rs  # YoctoManifestCataloger
│   │   ├── pants/…            # PantsCataloger (returns RESOLVE_PART)
│   │   ├── helm.rs            # HelmCataloger; takes HelmOptions; EXTRACTION_MODE fact; names no variable
│   │   ├── rpmdb_bdb.rs       # deleted
│   │   └── mod.rs             # read_all: the 4 calls removed; entries taken at the old places; facts copied
│   └── mod.rs             # scan_path: the legacy-rpmdb parameter removed
├── cli/scan_cmd.rs        # one warning when --include-legacy-rpmdb is set; the value is not passed on
└── main.rs                # the flag's help text
waybill-cli/tests/
├── last_four_readers.rs               # NEW: baselines, Helm errors, the flag, three formats, three scans
├── fixtures/last_four_readers/        # NEW: baselines saved at the base commit
└── cataloger_reachability.rs          # the 3 readers and the deleted stub, with a control from the base commit
docs/reference/sbom-format-mapping.md  # C255: Helm among the readers that record unreadable-input
docs/architecture/scanning.md, docs (CLI reference for the flag), CHANGELOG.md, CLAUDE.md (one line, by hand)
```

**Structure Decision**: each cataloger lives in its reader's module, as every earlier one does. No new module.

## Phases

1. **Measure** (FR-001 to FR-006): each reader's inputs, returns, diagnostics writes and drop paths; the Helm inputs that error, each run; whether part order changes the merged summary; where each Helm variable is read; baselines. Committed before any production change.
2. **Predict** (FR-013): for each tree that makes the Helm reader fail, the document after the change. Search the committed goldens and fixtures for such trees first (SC-002).
3. **Yocto manifest and pants**: catalogers; entries and the summary part where they were. Baselines identical.
4. **Helm**: options on the context; the cataloger; the extraction-mode fact. Baselines identical; the reader still swallows its error at this step.
5. **Helm errors**: `unreadable-input`. The predicted documents are compared.
6. **The stub and the flag**: delete; help text; warning; remove the threaded value.
7. **What is left**: write `measurements/read-all-steps.md` from the code as it then stands (FR-005).
8. **Verify**: reachability with its control, mutations, the full gate, the corpus run on the branch.

Phases 3, 4 and 7 change no document. Phase 5 changes the predicted trees only. Phase 6 adds one warning, only when the flag is passed.

## Risks

| Risk | Mitigation |
|---|---|
| The pants part no longer leads the merge and the summary changes | The cataloger is listed before every other producer of the fact, and facts are taken in list order. FR-003 measures whether order matters at all; a test holds the merged summary with parts from two producers either way. |
| A committed golden is a tree that now records a Helm failure | Phase 2 searches the fixtures and goldens for charts and runs each at the base commit for the reader's warning, before the gate. |
| A Helm error variant carries a path outside the scan root (a `--helm-chart` tarball) | The record's file is given only when the path is under the root (the dispatcher already drops others). Phase 1 lists each variant and its path. |
| The Helm timeout's parse-and-clamp behaviour changes when it moves | The function moves unchanged into `catalog/context.rs`; its existing unit tests move with it. |
| The pants reader walks the tree itself, and as a cataloger that walk runs at a different point | It reads only the file system; phase 1 records what it reads and that nothing it reads is written by a scan. |
| Removing a `scan_path` parameter misses a caller in a feature-gated build | The parameter is positional and typed, so every caller fails to compile; the gate runs default features and CI runs the `ebpf-tracing` lane. Callers are listed in phase 1. |
| A script passes `--include-legacy-rpmdb` and now sees a warning | Intended (clarify). The exit status and documents are unchanged; a test holds that. |
| Log lines of the three readers move relative to others | Allowed (FR-015); warning baselines compare as sorted sets. |

## Complexity Tracking

None.
