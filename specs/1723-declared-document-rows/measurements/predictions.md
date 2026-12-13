# Predictions (T003), written before any production change

Each is marked held or failed when its run happens.

| # | Prediction | When | Result |
|---|---|---|---|
| P1 | No document changes, in any suite, after any step: every committed baseline, the format goldens, spec 1722's suite and this spec's four cases (saved at `c0b2bb3d`) | after each move (T007–T018), US3, US4 | **held** through US1: the full suite after each of the twelve moves, every baseline unchanged; the gate after T018 (11,187 tests) |
| P2 | The archives INFO line and `summaries_not_merged` (8 in `archive-members`) are unchanged; no log line changes | T020 | **held**: `archive-members` (INFO line, `summaries_not_merged`=8), spec 1722's suite and `tests/archives.rs` pass unchanged |
| P3 | Field counts after: ScanDiagnostics 6, DbScanResult 18, ScanResult 19, ComponentPassState 14, EntryPassState 13, PreJoinState 50, CommandState 39, ScanArtifacts 65, CycloneDxBuilder 50, MetadataExtras 51; 64 moved-fact fields removed | T025 | **held**: every count as predicted (`fields.md`) |
| P4 | Catalog scope counts: from `scope.tsv` (T021), predicted there before the column is written | T023 | **held**: every row parses with its `scope.tsv` scope, the registry agrees, and the behaviour probe reads 250 of the 252 single-key rows only at their scope (C185 and C263 are native fields in CycloneDX: `pedigree.patches`, the licence `url`). Predicted from `scope.tsv` (T021): 188 component, 91 document, 4 relationship; sources 251 `cdx_anno!` arguments (C194's through the `_raw` extractor its projection wraps; C208's call spans lines), 28 by section, 4 read (C23, C185, C263, H1) |
| P5 | The key audit passes for all 19 facts with no catalog change: every key the twelve facts write has a document-scope row (R1); spec 1722's keys are to be checked | T024 | **held**: all 22 keys of the 19 facts have a document-scope row; no catalog change |

## Test changes, named before the code changes

From `sites/all-hits.txt`.

| # | Test | Why |
|---|---|---|
| T1 | `scan_fs::package_db::catalog_tests::the_moved_readers_other_results_reach_the_result` (and any other `package_db` test reading `r.scan_target_coord` or `r.diagnostics.<moved field>`) | reads a removed field; reads the set instead |
| T2 | `package_db` tests asserting `diagnostics.os_release_missing_fields` (the ID and VERSION_ID test, about `mod.rs:3048`) | reads a removed field |
| T3 | CycloneDX `metadata.rs` unit tests constructing `MetadataExtras` with a moved field: C110's (about 2343, 2400, 2432), C112's (2469, 2497, 2548), C22's (2129) | construct the set instead |
| T4 | CycloneDX `builder.rs` tests using a removed `with_*` setter | use the set |
| T5 | the emitters' test helpers constructing `ScanArtifacts` with moved fields (`spdx/{mod,packages,relationships,document}.rs`, `openvex/mod.rs`) | the fields go |
| T6 | `scan_fs/component_passes.rs` tests building a `ComponentPassState` | three fields go, the set arrives |
| T7 | `archive/merge.rs` unit tests building `ScanResult`s | only if they name a moved field |
| T8 | `tests/cataloger_reachability.rs`: unchanged (its hit on the coordinate is a needle copied from the base) | — |
| T9 | No integration test changes: `root_selection_integration.rs`, `helm_reader.rs` and `go_fallback_count.rs` name the facts in comments or doc text only | — |
