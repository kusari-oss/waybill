# Tasks: BSI TR-03183-2 profile fields

- [X] T001 Predictions before the suite (`measurements/predictions.md`): the probe's trees with and without the profile, spec 1712's `.bsi.` goldens, `installed_tree_licences`'s `.bsi.` documents, and every document without the profile unchanged.
- [X] T002 [US1] `generate/bsi.rs` `derived_version` (D2, D3) and C350 `waybill:version-derivation` (annotation key, mapping row, the three extractors).
- [X] T003 [US2] `generate/bsi.rs` `properties` (D5), the contained-binary set (R3), and the file tier's internal interpreted-code annotation (R4).
- [X] T004 Writers: CycloneDX `builder.rs`, SPDX 3 `v3_document.rs` and `v3_packages.rs` (D6), SPDX 2.3 version only.
- [X] T005 Tests: `waybill-cli/tests/bsi_profile_fields.rs` and its `mod` line in `it.rs`; the predicted goldens regenerated and checked.
- [X] T006 Docs: CHANGELOG, spec notes, the mapping doc's BSI section and C350.
- [ ] T007 `make verify-local`, open the PR, `make verify-pr`.
- [X] T008 Follow-up issue: an archive member's header time (#2203).
