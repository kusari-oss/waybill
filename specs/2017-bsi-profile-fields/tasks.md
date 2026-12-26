# Tasks: BSI TR-03183-2 profile fields

- [X] T001 Predictions before the suite (`measurements/predictions.md`): the probe's trees with and without the profile, spec 1712's `.bsi.` goldens, `installed_tree_licences`'s `.bsi.` documents, and every document without the profile unchanged.
- [X] T002 [US1] `generate/bsi.rs` `derived_version` (D2, D3) and C350 `waybill:version-derivation` (annotation key, mapping row, the three extractors).
- [X] T003 [US2] `generate/bsi.rs` `properties` (D5), the contained-binary set (R3), and the file tier's internal interpreted-code annotation (R4).
- [X] T004 Writers: CycloneDX `builder.rs`, SPDX 3 `v3_document.rs` and `v3_packages.rs` (D6), SPDX 2.3 version only.
- [X] T005 Tests: `waybill-cli/tests/bsi_profile_fields.rs` and its `mod` line in `it.rs`; the predicted goldens regenerated and checked.
- [X] T006 Docs: CHANGELOG, spec notes, the mapping doc's BSI section and C350.
- [X] T007 The pre-PR gate: `make verify-local` on `5045e4912`, every step PASS except the bands, UNMEASURED on this Mac (#2197), with 0 violations. The gate's `Summary [ 229.722s] 11834 tests run: 11834 passed, 63 skipped` is in the PR body.
- [X] T007a Open the PR (#2204).
- [ ] T007b `make verify-pr` on the PR's head (dry-run review, mutations, corpus regeneration, quality, checks). It runs after the PR opens, by design (spec 2014), and its results go in the PR body.
- [X] T008 Follow-up issue: an archive member's header time (#2203).
