# Implementation Plan: Document facts reach the emitters through the channel (#1834, emitter side, part 1)

**Branch**: `1722-document-facts-to-emitters` | **Date**: 2026-12-13 | **Spec**: [spec.md](spec.md)
**Input**: Feature specification from `specs/1722-document-facts-to-emitters/spec.md`

## Summary

The six document facts stop being per-fact fields between `read_all` and the emitters:
- C222 and C229;
- the Gradle, Haskell and Pants summaries;
- cargo divergences.

They travel as one `DocumentFacts` set: on `DbScanResult`, then `ScanResult`, the pre-join state, `ScanArtifacts` and the CycloneDX builder.

**What each fact declares** (`DocumentFact<T>`, beside the channel's `FactDecl<T>`):
- **its rows:** keys and JSON values, one declaration for all three formats (R2);
- **its archive rule:** `ParentOnly`, `Sum` or `Union`, each as the merge behaves today (R6).

**What changes around them:**
- Each emitter calls a fact's rows where they are written today, so documents are byte-identical by construction (FR-003).
- The archive merge uses the declared rules.
- The reader root anchors move from thread-local state into the set (R9).

**Documents:** byte-identical everywhere. `summaries_not_merged` is unchanged.

## Technical Context

- **Language/Version:** Rust stable, pinned by `rust-toolchain.toml` (1.98.1). No nightly; `waybill-ebpf` untouched. No `+toolchain` on the gate (#1189).
- **Primary dependencies:** existing only:
  - spec 1690's channel (`scan_fs/catalog/facts.rs`, `dispatch.rs`);
  - spec 1683's archive merge (`sum_counts`);
  - spec 1720's `PreJoinState`;
  - `serde_json`; `std::sync::Arc`, `std::any::Any`.

  **Zero new Cargo dependencies** (FR-011).
- **Storage:** none; in process per scan.
- **Testing:**
  - `cargo nextest` (the gate);
  - a new `tests/document_facts.rs` with three cases, whose baselines are saved at `ef567b5b` (R10);
  - unit tests in `catalog/facts.rs`;
  - the committed baselines that pin each row in single scans;
  - the corpus through `public-corpus.yml`.
- **Target platform:** every host waybill builds on. The new baselines mask the temp directory and byte counts, as spec 1720's do.
- **Project type:** CLI.
- **Performance goals:** none. One lookup per fact per format replaces field copies (R10).
- **Constraints:** byte-identical documents; `summaries_not_merged` and the archives INFO line unchanged; log lines unchanged.
- **Scale:**
  - six facts moved;
  - seven `DocumentFact` declarations (including the derived Pants summary and the anchors);
  - 17 fields removed from the three structs (R8); in CycloneDX, 5 setters, 5 builder fields and 5 metadata fields become one each;
  - one thread-local removed.

## Constitution Check

Constitution 4.2.0.

| Principle | Status |
|---|---|
| IV. Type-driven correctness | Pass. A fact is read by its typed declaration. The archive rule is an enum declared with the fact, not a per-field `match` in the merge. |
| V. Specification compliance | Pass. No row is added, removed or reordered; byte identity by construction (FR-003). |
| VII. Test isolation | Pass. Synthetic `waybill-fixture-*` trees, built in the test. No network. |
| VIII. Completeness, IX. Accuracy | Pass. No component, edge or annotation changes (SC-002). |
| X. Transparency | Pass. Every row keeps its text and condition, and `summaries_not_merged` still counts each dropped value. |
| Pre-PR verification | The full gate with default features, plus the corpus dispatch. |

**After design:** no violation; no complexity entry needed.

## Project Structure

### Documentation (this feature)

```text
specs/1722-document-facts-to-emitters/
├── spec.md, plan.md, research.md, data-model.md, quickstart.md
├── contracts/document-facts.md
├── checklists/requirements.md
└── measurements/
    ├── paths.md          # each fact's path at the base: fields, hops, emitter positions, readers
    ├── fields.md         # struct field counts before and after (SC-001)
    ├── predictions.md    # every expected change, before the code changes
    ├── mutate.py, mutations.md
```

### Source code

```text
waybill-cli/src/
├── scan_fs/
│   ├── catalog/facts.rs          # DocumentFact, Row, Across, DocumentFacts; tests
│   ├── package_db/
│   │   ├── mod.rs                # read_all inserts the six; ScanDiagnostics loses six fields; DbScanResult.document_facts
│   │   ├── git_submodule/mod.rs, cmake_download.rs, gradle/mod.rs,
│   │   │   haskell.rs, pants/mod.rs, cargo.rs   # one DocumentFact each (rows, Across)
│   ├── mod.rs                    # ScanResult.document_facts in place of six fields
│   └── archive/merge.rs          # merge_member in place of six per-field rules
├── supplement/mod.rs             # READER_ROOT_ANCHORS_DOC; root_anchors(&DocumentFacts); the reader cell goes
├── cli/
│   ├── pre_join_passes.rs        # document_facts in the state; project-discovery and reader-root-anchors through it
│   └── scan_cmd.rs               # collision check and ScanArtifacts from the set
└── generate/
    ├── mod.rs                    # ScanArtifacts.document_facts in place of five fields
    ├── cyclonedx/{mod,builder,metadata,dependencies}.rs   # one setter, field and extra; rows at today's positions
    ├── spdx/{annotations,v3_annotations,document,v3_document}.rs   # rows at today's positions; anchors and hpack_unread from the set
    └── graph_completeness/mod.rs # anchors from the set
waybill-cli/tests/
└── document_facts.rs             # archive members, --split, anchors with a supplement (base baselines)
```

**Structure decision:** each `DocumentFact` lives beside its value's type, as each `FactDecl` does. The set lives with the channel in `catalog/facts.rs`.

## Order of work

**Steps 1 to 3 run on the base commit's production code.**

1. **Inventory (`measurements/paths.md`).** Re-derive R1 and R3 from `ef567b5b`:
   - each fact's fields, hops, emitter positions per format, and readers;
   - the field counts (`fields.md`, "before").

   Confirm R2 against the baselines: the Pants row is an object in SPDX and a string in CycloneDX, and every other row is a string.
2. **Baselines.** Write `tests/document_facts.rs`'s three cases (R10). Save their documents, and the archives INFO line, at the base.
3. **Predictions (`predictions.md`):**
   - no document or INFO line changes;
   - the tests that change: every test constructing `ScanArtifacts` or `ScanResult` with the moved fields (five test helpers in `generate/spdx`, `generate/openvex`), and the CycloneDX builder's setter tests;
   - spec 1720's guard test, `s1720_the_guards_live_in_the_state`, and the supplement's and graph completeness's reader-anchor tests.

   Search for each by every moved name.
4. **The fact set.** `DocumentFact`, `Row`, `Across`, `DocumentFacts`, with unit tests first, including C222's sum against `sum_counts`. Nothing uses it yet. Commit.
5. **The move,** one fact at a time, running the gate's suite after each:
   - C229, C222, Gradle, Pants, cargo divergences, Haskell (last, since it is the one a pass edits and the emitters also read);
   - for each: declare it, insert it in `read_all`, remove its fields, read it from the set in the merge, the passes, the collision check and each emitter.

   **Every baseline must be identical after each fact.** Commit when all six are moved.
6. **The anchors.** `READER_ROOT_ANCHORS_DOC`, the pass writing it, `root_anchors(&DocumentFacts)` at the four readers, and the thread-local removed. Every baseline identical, `anchors-with-supplement` included. Commit.
7. **Checks:**
   - `fields.md`, "after" (SC-001);
   - mutations (SC-006): each fact's rows call removed per format, each `Across` rule swapped, each read from the set dropped, the presence rule broken (inserting an empty divergence list), the anchors' union dropped;
   - the corpus dispatch (on a `corpus-infra` failure, dispatch again);
   - the CHANGELOG entry and the CLAUDE.md "Recent Changes" entry, by hand (`update-agent-context.sh` is not run);
   - the gate, then the PR.

## Complexity Tracking

None.
