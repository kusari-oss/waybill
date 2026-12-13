# Predictions (T003), written before any production change

Each prediction is marked **held** or **failed** at its run.

## Documents and output

| # | Prediction | Checked at | Result |
|---|---|---|---|
| P1 | After T006 (the empty set carried end to end), no document, log line or baseline changes | T006 | **held**: the whole suite passed, 11,155 tests |
| P2 | After each move (T008–T013), no document, log line or baseline changes, `tests/document_facts.rs`' three cases included | T008–T013 | **held**: the whole suite after C229, after C222 and Gradle, and after Pants, divergences and Haskell, 11,155–11,156 tests, every baseline unchanged |
| P3 | `archive-members`: the archives INFO line unchanged, `summaries_not_merged=4` | T015 | **held**: the archive baseline (documents and INFO line) unchanged through every move |
| P4 | After the anchors move (T017), no document changes, `anchors-with-supplement` included | T017 | **held**: the whole suite, 11,156 tests, every baseline unchanged |
| P5 | The corpus goldens are unchanged | T021 | |
| P6 | Field counts after (research R8): `ScanDiagnostics` 17, `ScanResult` 31, `ScanArtifacts` 77; `CycloneDxBuilder` 61 and `MetadataExtras` 63 (five fields become one); `PreJoinState` 51 (`haskell_parse_summary` becomes `document_facts`; `reader_anchor_guard` goes) | T018 | **held**: every count as predicted (`fields.md`) |

## Test changes (from T001's search, `sites/test-code-hits.txt`)

| # | Prediction | Checked at | Result |
|---|---|---|---|
| T1 | The five test helpers that set the five `ScanArtifacts` fields to `None` (`generate/spdx/{mod,packages,relationships,document}.rs`, `generate/openvex/mod.rs`) lose those lines, one per fact as it moves, and set `document_facts` from T006 | T006, T008–T013 | **held** |
| T2 | `cli/pre_join_passes.rs`' `empty()` loses `haskell_parse_summary` (T013) and `reader_anchor_guard` (T017), and gains `document_facts` (T006) | T006, T013, T017 | **held** |
| T3 | `scan_fs/package_db/mod.rs`' spec 1690 tests (`migrated_facts_reach_the_diagnostics_fields` and the two that compare summaries, 4660–4872) read the set instead of the diagnostics fields. T007 extends the first to C222, C229 and divergences | T007–T013 | **held**, the test renamed `migrated_facts_reach_the_document_facts` |
| T4 | spec 1720's guard test (`pre_join_passes.rs` 2431–2437) and the supplement's reader-cell tests (`supplement/mod.rs` 172–188) are replaced by T016's | T016, T017 | **held** |
| T5 | `graph_completeness/mod.rs`' test that installs reader anchors (1373) puts them in a set instead | T017 | **held** |
| T6 | `tests/cataloger_reachability.rs`: unchanged (its hits are a needle and a base line) | T017 | **held** |
| T7 | No other test changes | T013, T017 | **held**. *Not predicted:* a fifth anchor reader, the orphan classifier, whose tests did not need to change |

## Found in CI after the PR opened

The archive case failed on Linux, and passed on macOS. The macOS baseline lacked the twin crate's `waybill:workspace-member`; the Linux document had it. Cause, measured on a base build (`ef567b5b`):
- **Root given through a link:** the test's root was under macOS's temp directory, `/var`, a link to `/private/var`.
- **Two spellings of the root:** the archive merge moves a member's `path+file://` marker under the root as given, while `pass:workspace-member` strips the canonical root. So through a link the row is lost. `/tmp` is canonical on Linux.

This predates this spec and is filed as #1977. The archive case now scans the canonical root, and its three documents were re-saved at the base. Predicted before re-saving, held:
- each document gains only that row (CycloneDX property, SPDX 2.3 and SPDX 3 annotations), and the INFO line is unchanged;
- the new CycloneDX baseline equals the Linux CI document (21,975 bytes) byte for byte.
