# Tasks: spec 2022

- [X] T001 Base: `it` on this branch's base code; `measurements/base-test-times.tsv`, `measurements/base-it.txt`
- [X] T002 [US1] D1 repeat loops: `scan_therock_last_orphans`, `cmake_conditional_scope`, `declared_url_credentials`, `requirements_owner`, `also_detected_via` (D1(a) and (b); `propagation_seeds` unchanged)
- [X] T003 [US1] D2 golden helpers scan once: `file_tier_archive_catalogers`, `os_readers_on_trait`, `binary_tier_cataloger`, `joined_entry_passes`, `post_move_reader_fixes`, `nix_closure_cataloger`, `last_four_readers`, `installed_tree_licences`, `llvm_runtime_ownership`
- [X] T004 [US1] D3 one expensive scan: `nixpkgs_declarations` (four real-nix tests → one three-format scan); `test_payload_scope`, `framework_library_scope` (D2: `compare()` scans once; no test deleted); `dependency_claims` (`every_tree_scans` scans the 2 trees no other test does, plus `every_tree_is_named_by_a_test`). Not done: `sbom_edit_filter::i1454` (needs a merge into another file, not on the approved list)
- [X] T005 [US1] D4 smaller inputs: `repo_report_ambiguity`, `holistic_parity` (mutation before and after)
- [X] T006 [US1] Others: `corpus_harness_self_tests` (`first_passing` loads goldens lazily), `cataloger_reachability` (one pass per line). Not done: `spdx3_conformance` (the validator's multi-file mode was not established: run by hand it exits 1 with no output)
- [X] T007 [US2] The host-path test on the fixtures repository's Rocky rpm database; `#[ignore = "…"]` on the 12 opt-in tests; deleted `compiler_pipeline_stdin`, `go_transitive_edges`, `fingerprints_v2_schema` (+ `fixtures/fingerprints_v2/corpora`), `waybill_version_override`, `design_tier_advisory::t004`; merged `no_binary_scan_us1_registration_skip` into `no_binary_scan_us3_annotation`. Not merged: `file_tier_orphan_emit` (its shape, default-mode and bad-flag checks are not in `file_tier_archive_catalogers`)
- [X] T008 [US3] `scripts/check-test-hygiene.py`, `waybill-cli/tests/test-hygiene.allowlist` (all three rules; 44 entries with reasons), `waybill-cli/tests/test_hygiene.rs` (positive controls), `pre-pr.sh`, CI lint step; 3 more opt-in tests `#[ignore]`d
- [X] T009 [US3] `scripts/verify/test-budget.py` with its tests; `waybill-cli/tests/time-budget.tsv` from three measurements, the gate's included (221 entries); controls in `tests/test_budget.rs`
- [X] T010 [US4] `scripts/verify-local.sh` order and durations; `docs/development/verify.md`; spec 2014 amendment
- [X] T011 [US3] CLAUDE.md "Writing integration tests"
- [X] T012 After: `it` on the head; `measurements/after.md` (SC-001, SC-002); mutations in `measurements/mutations/mutations.py`; CHANGELOG; `docs/development/spec-notes.md`
