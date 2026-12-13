# Implementation Plan: Every reader document row is declared (#1834, and #1835's catalog half)

**Branch**: `1723-declared-document-rows` | **Date**: 2026-12-13 | **Spec**: [spec.md](spec.md)
**Input**: Feature specification from `specs/1723-declared-document-rows/spec.md`

## Summary

**The twelve remaining reader-origin facts move into spec 1722's `DocumentFacts` set** (research R1):
- the CMake fetch, build-tree and find coverages;
- five Go signals and `go mod why`'s status;
- the os-release missing fields;
- Helm's extraction mode;
- the Maven scan-target coordinate, which has no row.

Their per-fact fields go from every carrier. Each emitter writes their rows where it writes them today, so documents are byte-identical.

**The interface grows by five pieces:**
- `Across::Drop` (clarified);
- a `rebase` step, so the Go toolchains' paths are moved under an archive's mount before their union (R4);
- `rows_keyed`, for cache warming's two positions (R3);
- `remove`, for the coordinate's suppression (R5);
- declared `keys` (R7).

**Two catalog checks are added** (#1835's catalog half):
- **Scope:** the catalog gets a `Scope` column, the extractor registry a `scope` field, and two tests tie them to each other and to what each extractor reads (R8).
- **Keys:** every declared document fact is listed, and each of its keys must have a catalog row of document scope (R7).

#1834 closes.

## Technical Context

- **Language/Version:** Rust stable, pinned by `rust-toolchain.toml` (1.98.1). No nightly; `waybill-ebpf` untouched. No `+toolchain` on the gate (#1189).
- **Primary dependencies:** existing only:
  - spec 1722's `catalog/facts.rs` (`DocumentFact`, `Across`, `DocumentFacts`);
  - spec 1683's archive merge (`Mount::path`, `sum_counts`);
  - specs 1717 and 1704's pass states (`ComponentPassState`, `EntryPassState`);
  - milestone 013's catalog parser and milestone 071's extractor registry;
  - `serde_json`.

  **Zero new Cargo dependencies** (FR-011).
- **Storage:** none; in process per scan.
- **Testing:**
  - `cargo nextest` (the gate);
  - a new `tests/declared_document_rows.rs`, with three cases whose baselines are saved at `c0b2bb3d` (R10);
  - unit tests in `catalog/facts.rs` (the set, the key audit, the declared list, one constructed-value test per fact) and in `parity` (scope);
  - the committed baselines that pin each row;
  - the corpus through `public-corpus.yml`.
- **Target platform:** every host waybill builds on. The `go-signals` case runs with no `go` on `PATH`, so it is host-independent. Archive roots are canonicalized (#1977).
- **Project type:** CLI.
- **Performance goals:** none.
- **Constraints:**
  - byte-identical documents;
  - `summaries_not_merged` and the archives INFO line unchanged;
  - log lines unchanged.
- **Scale:**
  - twelve facts moved; 19 declared document facts in all;
  - 41 carrier fields removed (`ScanDiagnostics` 11, `DbScanResult` 1, `ScanResult` 12, `ScanArtifacts` 12, the component pass state 3, the pre-join and command states 1 each), plus eleven CycloneDX setters, builder fields and `MetadataExtras` fields (data model; measured in `fields.md`);
  - 283 catalog rows gain a scope.

## Constitution Check

Constitution 4.2.0.

| Principle | Status |
|---|---|
| III. Fail closed | Pass. A catalog row without a valid scope fails parsing; a declared key without a catalog row fails a test. |
| IV. Type-driven correctness | Pass. Facts are read by their typed declarations. The find coverage stays typed, and its sum is typed and tested against the wire sum. Scope is an enum. |
| V. Specification compliance | Pass. No row is added, removed or reordered; byte identity by construction. |
| VII. Test isolation | Pass. No eBPF, and no privileges. *(Project practice, not VII:* synthetic `waybill-fixture-*` trees built in the test; no network; no host `go`, since the Go case removes it from `PATH`.) |
| VIII. Completeness, IX. Accuracy | Pass. No component, edge or annotation changes (SC-002). |
| X. Transparency | Pass. Every row keeps its text and condition, and every catalog key now states its scope. |
| Pre-PR verification | The full gate with default features, plus the corpus dispatch. |

**After design:** no violation; no complexity entry needed.

## Project Structure

### Documentation (this feature)

```text
specs/1723-declared-document-rows/
├── spec.md, plan.md, research.md, data-model.md, quickstart.md
├── contracts/document-facts.md
├── checklists/requirements.md
└── measurements/
    ├── paths.md          # each fact's path at the base; the coordinate's dependants; the archive case's counted fields
    ├── fields.md         # carrier field counts before and after (SC-001), from count_fields.py
    ├── scope.tsv         # each catalog row's scope and its source (macro argument, section, or read)
    ├── predictions.md    # every expected change, before the code changes
    ├── mutate.py, mutations.md
```

### Source code

```text
docs/reference/sbom-format-mapping.md          # a Scope column on every catalog table
waybill-cli/src/
├── parity/
│   ├── catalog.rs                    # Scope; CatalogRow.scope; parse fails without one
│   └── extractors/mod.rs             # ParityExtractor.scope; scope tests (catalog, behaviour)
├── scan_fs/
│   ├── catalog/facts.rs              # keys, rebase, Across::Drop, rows_keyed, remove,
│   │                                 #   merge_member(rebase); DECLARED_DOCUMENT_FACTS; audits
│   ├── package_db/
│   │   ├── mod.rs                    # read_all inserts; ScanDiagnostics and DbScanResult lose fields
│   │   ├── entry_passes.rs           # the state carries the set; pass:go-mod-why inserts
│   │   ├── cmake/{fetches,build_tree,searches}.rs, golang/…, helm.rs, maven.rs   # declarations
│   │   └── (spec 1722's seven declarations gain keys)
│   ├── component_passes.rs           # the state carries the set; the CMake edits and the coordinate's removal through it
│   ├── mod.rs                        # ScanResult loses twelve fields
│   └── archive/merge.rs              # merge_member(&|p| mount.path(p)); twelve per-field rules go
├── cli/
│   ├── pre_join_passes.rs, command_passes.rs   # the coordinate from the set
│   └── scan_cmd.rs                   # the advisory log and root selection from the set; ScanArtifacts
└── generate/
    ├── mod.rs                        # ScanArtifacts loses twelve fields
    ├── cyclonedx/{mod,builder,metadata}.rs     # rows at today's positions; setters and fields go
    ├── spdx/{annotations,v3_annotations}.rs    # rows at today's positions
    ├── root_selector.rs, orphan_reason.rs, openvex/mod.rs   # the coordinate from the set
waybill-cli/tests/
└── declared_document_rows.rs         # go-signals, cmake-coverages, archive-members (base baselines)
```

**Structure decision:** each `DocumentFact` lives beside its value's type, as spec 1722's do. Scope lives in the catalog, and in the extractor registry that tests it.

## Order of work

**Steps 1 to 3 run on the base commit's production code.**

1. **Inventory (`measurements/paths.md`):**
   - Re-derive R1 at `c0b2bb3d`: each fact's writer, hops, emitter positions per format, archive rule and readers.
   - Record the field counts (`fields.md`, "before").
   - Run R11's measurements:
     - the coordinate's dependants (drop it once, run a Maven subset);
     - that each planned value appears in the cases' trees;
     - the archive case's counted fields.
2. **Baselines.** Write `tests/declared_document_rows.rs`'s three cases (R10), and save their documents and the archives INFO line at the base. Grep each baseline for host paths before committing.
3. **Predictions (`predictions.md`):**
   - no document or INFO line changes;
   - the tests that change, found by searching every moved name: the emitters' test helpers, the `MetadataExtras` unit tests (C110, C112, C22), the builder's setter tests, and `package_db` tests reading the moved diagnostics fields (the coordinate's, os-release's).
4. **The interface:**
   - `keys`, `rebase`, `Drop`, `rows_keyed`, `remove`, and `merge_member` with a path mapping;
   - spec 1722's seven declarations gain keys;
   - `DECLARED_DOCUMENT_FACTS`, with its two unit tests.

   Write the unit tests first. Nothing moves yet. Commit.
5. **The move,** one fact at a time, running the gate's suite after each:
   - Order: os-release (`Drop`), Helm, the five Go signals (toolchains with `rebase`; cache warming with `rows_keyed`), `go mod why` (the entry-pass state carries the set), the three CMake coverages (the component-pass state carries the set; the find coverage's typed sum), the Maven coordinate (last: the most readers, and `remove`).
   - For each fact: declare it (keys, rows, rule), list it, insert it, remove its fields, and read it from the set in the merge, the passes, the scan command and each emitter.

   **Every baseline must be identical after each fact.** Commit in groups (non-Go, Go, CMake, the coordinate).
6. **The catalog scope:**
   - `measurements/scope.tsv` first: each of the 283 rows, its scope, and its source (macro argument, section, or read: C23, C185, C208, C263, H1).
   - Then the `Scope` column, `CatalogRow.scope`, `ParityExtractor.scope`, the catalog-against-registry test and the behaviour probe.
   - The key audit (R7) runs here for the first time against the real catalog.

   Commit.
7. **Checks:**
   - `fields.md`, "after" (SC-001).
   - Mutations (SC-006):
     - each moved fact's rows call removed per format;
     - each `Across` rule swapped (`Drop` → `ParentOnly` must change the INFO line);
     - `rebase` dropped;
     - `rows_keyed` given the wrong key;
     - each pass write or edit dropped (`go mod why`, C246's edit, the find pairing's edit, the coordinate's removal);
     - for the audits: a declared key renamed, a declared fact unlisted, one catalog scope changed, one registry scope changed.
   - The corpus dispatch (on a `corpus-infra` failure, dispatch again).
   - The CHANGELOG entry, and the CLAUDE.md "Recent Changes" entry by hand (`update-agent-context.sh` is not run).
   - The scan-ambiguity issue (clarification 2), filed with a scan showing the row absent.
   - The gate, then the PR. After it lands, #1834 is closed with its comment (FR-012).

## Complexity Tracking

None.
