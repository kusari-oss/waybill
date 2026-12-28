# Tasks: spec 2022

- [X] T001 Base: `it` on this branch's base code; `measurements/base-test-times.tsv.gz`, `measurements/base-it.txt`
- [X] T002 [US1] D1 repeat loops: `scan_therock_last_orphans`, `cmake_conditional_scope`, `declared_url_credentials`, `requirements_owner`, `also_detected_via` (D1(a) and (b); `propagation_seeds` unchanged here, cut to 3 scans in T013)
- [X] T003 [US1] D2 golden helpers scan once: `file_tier_archive_catalogers`, `os_readers_on_trait`, `binary_tier_cataloger`, `joined_entry_passes`, `post_move_reader_fixes`, `nix_closure_cataloger`, `last_four_readers`, `installed_tree_licences`, `llvm_runtime_ownership`
- [X] T004 [US1] D3 one expensive scan: `nixpkgs_declarations` (four real-nix tests → one three-format scan); `test_payload_scope`, `framework_library_scope` (D2: `compare()` scans once; no test deleted); `dependency_claims` (`every_tree_scans` scans the 2 trees no other test does, plus `every_tree_is_named_by_a_test`). Not done: `sbom_edit_filter::i1454` (needs a merge into another file, not on the approved list)
- [X] T005 [US1] D4 smaller inputs: `repo_report_ambiguity`, `holistic_parity` (mutation before and after)
- [X] T006 [US1] Others: `corpus_harness_self_tests` (`first_passing` loads goldens lazily), `cataloger_reachability` (one pass per line). Not done: `spdx3_conformance` (the validator's multi-file mode was not established: run by hand it exits 1 with no output)
- [X] T007 [US2] The host-path test on the fixtures repository's Rocky rpm database; `#[ignore = "…"]` on the 12 opt-in tests; deleted `compiler_pipeline_stdin`, `go_transitive_edges`, `fingerprints_v2_schema` (+ `fixtures/fingerprints_v2/corpora`), `waybill_version_override`, `design_tier_advisory::t004`; merged `no_binary_scan_us1_registration_skip` into `no_binary_scan_us3_annotation`. Not merged: `file_tier_orphan_emit` (its shape, default-mode and bad-flag checks are not in `file_tier_archive_catalogers`)
- [X] T008 [US3] `scripts/check-test-hygiene.py`, `waybill-cli/tests/test-hygiene.allowlist` (all three rules; 44 entries with reasons), `waybill-cli/tests/test_hygiene.rs` (positive controls), `pre-pr.sh`, CI lint step; 3 more opt-in tests `#[ignore]`d
- [X] T009 [US3] (FR-006 as amended) `record_invocation` and `WAYBILL_INVOCATION_COUNT_DIR`; `scripts/verify/scan-budget.py`; `waybill-cli/tests/scan-budget.tsv` (81 tests over 6 runs, seeded from one full run); controls in `waybill-cli/tests/scan_budget.rs`. A wall-time budget was built and dropped (`after.md`) (was: 221 timed entries); controls in `tests/test_budget.rs`
- [X] T010 [US4] `scripts/verify-local.sh` order and durations; `docs/development/verify.md`; spec 2014 amendment
- [X] T011 [US3] CLAUDE.md "Writing integration tests"
- [X] T012 After: `it` on the head; `measurements/after.md` (SC-001, SC-002); mutations in `measurements/mutations/mutations.py`; CHANGELOG; `docs/development/spec-notes.md`
- [X] T013 Value review of 591 tests (`measurements/value-review/`); 115 DROPs applied, 8 empty files deleted; about 255 tests combined into about 50 (`common/checks.rs`); D2 in 21 more helpers; remaining per-feature repeat loops cut to 3
- [X] T014 Independent coverage-loss review of every removal; six gaps restored, one control added, two recorded as not restored (`after.md`); orphaned `five_readers/other.*` fixtures removed
- [X] T015 [FR-011] Real-`nix` tests (`nixpkgs_declarations`, `nix_config_closure` ×3) and `scan_determinism` d1–d7 `#[ignore]`d; two steps in `.github/workflows/public-corpus.yml` with exact pass counts; mutations D1 and D3 run ignored tests (`ITI`)
- [X] T016 Test map and PR replay (`measurements/test-map/`); CI failure history (`measurements/ci-history/`)
- [X] T017 [FR-012] `scripts/verify/record-failures.py`, called by `scripts/verify-local.sh` after the near tests and the gate; controls in `waybill-cli/tests/test_ledger.rs`; mutation L1

