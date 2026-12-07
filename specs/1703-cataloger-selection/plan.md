# Implementation Plan: Let operators select which catalogers run (part 1)

**Branch**: `1703-cataloger-selection` | **Date**: 2026-12-07 | **Spec**: [spec.md](spec.md)
**Input**: #1484. Base commit `8c850bf8`.

## Summary

**What an operator gets:**
- `waybill catalogers list [--json]` names every cataloger, with its phase, tags, inputs and whether it is in the default set.
- `sbom scan --catalogers <terms>` replaces the default set, or adds to and removes from it, by identifier or `key:value` tag. An unknown term, a mix of bare and prefixed terms, or a contradiction with an existing flag is refused before anything runs.

**How a deselection is applied and recorded** (research R2):
- A deselected cataloger is not registered.
- It is recorded in C255 with a new class, `Loss::Chosen`:
  - its own entry, `deselected`, makes graph completeness `partial` and each ecosystem it covers `incomplete`, never `unknown`;
  - its consumers get `input-deselected`, which lowers nothing;
  - root containment ignores the class, so the root is still inferred from what ran.

**The document record:** a new row `waybill:catalogers-selected` (`ran`, `deselected`, `added`), present only when the set differs from the default.

**Part 2** (research R6): per-target defaults as tags, and folding `--no-binary-scan` into selection. Folding changes what `--no-binary-scan` documents say, so it is decided on its own.

## Technical Context

**Language/Version**: Rust stable, pinned by `rust-toolchain.toml` (1.98.1). No nightly. No `+toolchain` on the gate (#1189).
**Primary Dependencies**: existing only:
- `clap` (the option and the new noun);
- `serde_json` (`--json`, the row);
- the catalog machinery: `inputs::admit`, `finalize_all`, `failures`, `graph_completeness`, `compositions`;
- the parity extractors.

**Zero new Cargo dependencies** (FR-014).
**Storage**: N/A.
**Testing**: integration tests on a multi-ecosystem tree; unit tests of term parsing, resolution and the new C255 classes; a listing test against the registry; parity tests for the new row; mutations.
**Target Platform**: Linux, macOS, Windows.
**Project Type**: CLI.
**Performance Goals**: no measurable change without a selection; a selection only removes work.
**Constraints**:
- no selection means byte-identical documents (FR-012);
- `--no-binary-scan` is unchanged (FR-011, part 1).

**Scale/Scope**: about 12 source files, one new CLI module, one new row, two new C255 reasons.

## Constitution Check

| Principle | Status |
|---|---|
| III. Fail closed | Pass. Unknown terms, mixed forms and contradictions are refused before anything runs. |
| IV. Type-driven correctness | Pass. `Selection`, `Tag` and `Loss::Chosen` are typed. The new loss class is matched exhaustively everywhere `Loss` is. |
| V. Specification compliance | **Gate.** FR-004 audits CycloneDX and SPDX for a native construct before the new row is added. The row lands with its mapping entry and extractors in one change, as the lib-target gate requires. |
| VIII, IX. Completeness, accuracy | Pass. A deselection is stated (`partial`, `incomplete`, the record), never hidden. |
| X. Transparency | Pass. Both the operator's view (the row) and the consumer's view (C255) say what was not looked for. |
| Pre-PR verification | The full gate, default features. |

No violations.

## Project Structure

```text
specs/1703-cataloger-selection/
├── spec.md, plan.md, research.md, data-model.md, quickstart.md, tasks.md
├── contracts/cli.md
├── checklists/requirements.md
└── measurements/
    ├── emissions.md        # FR-001: per cataloger, ecosystems / tiers / evidence on fixtures and corpus
    ├── dependencies.md     # FR-002: every producer→consumer edge and what a consumer does without it
    ├── flags.md            # FR-003: every existing flag, a selection or a sub-feature, predicted then checked
    ├── native-audit.md     # FR-004
    ├── split.md            # FR-013: the split confirmed or revised
    └── mutations.md
waybill-cli/src/scan_fs/catalog/
├── mod.rs           # Tag, Cataloger::tags(), CatalogContext.selection
├── selection.rs     # Selection: parse, resolve, refuse; deselected set
├── dispatch.rs      # finalize_all records deselected / input-deselected
├── failures.rs      # Reason::{Deselected, InputDeselected}, Loss::Chosen
└── builtin.rs       # the list of all catalogers for resolution and listing
waybill-cli/src/generate/graph_completeness/   # ReasonCode::CatalogerDeselected
waybill-cli/src/generate/cyclonedx/compositions.rs (and the SPDX equivalents)  # covered ecosystems incomplete
waybill-cli/src/generate/root_selector.rs      # Loss::Chosen is no loss
waybill-cli/src/cli/catalogers_cmd.rs          # `waybill catalogers list`
waybill-cli/src/cli/scan_cmd.rs                # --catalogers, contradiction checks
waybill-cli/src/main.rs                        # the new noun
waybill-cli/src/parity/extractors/…            # the new row
waybill-cli/tests/cataloger_selection.rs
docs/reference/sbom-format-mapping.md, docs/architecture/scanning.md, docs/user-guide (the option and the listing), CHANGELOG.md, CLAUDE.md
```

## Phases

1. **Measure** (FR-001 to FR-004, FR-013): emissions per cataloger, the dependency graph, the flags (predicted, then checked), the native audit, and the split confirmed. **Stop and report if the split changes.** Commit.
2. **Tags and the listing**: `Tag`, every cataloger's tags from the measurement, the consistency test; `waybill catalogers list`.
3. **Selection**: parse, resolve and refuse; filter the four lists; inherit into archive members.
4. **Records**: the C255 reasons and class, the reason code, compositions, root containment; the row, with its mapping entry and extractors.
5. **Tests, mutations, docs, gate, PR, corpus.**

## Risks

- **`Loss` is matched exhaustively** in several places (graph completeness, root containment, the exit status of `--fail-on-lost-reader`). The new variant forces each to decide, which is intended. Phase 4 lists each decision:
  - `--fail-on-lost-reader` is **not** triggered by a deselection, since nothing was lost.
- **Pinned positions.** Deselecting a pinned reader must not shift other readers' entries. A test deselects one and compares the rest of the document with the default scan's.
- **`repo report`** uses `read_all` without a selection, and is unchanged.
- **Root inference after a deselection.** With `Loss::Chosen` ignored by containment, the root is inferred from what ran. A test pins it.

## Complexity Tracking

None.
