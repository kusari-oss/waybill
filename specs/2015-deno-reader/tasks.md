# Tasks: a reader for Deno

- [X] T001 Predictions before the suite (`measurements/predictions.md`): the probe's 19 trees, the goldens whose C256 `ran` gains `deno`, the passed-over and repository-report tests, the selection test, and the quality and public corpora.
- [X] T002 [US1] `waybill-cli/src/scan_fs/package_db/deno.rs`: the config (with jsonc), the lock (versions 2 to 5, by shape), the import map, the project and its members, and the losses (D1 to D5, D7).
- [X] T003 [US2] Remote modules (D6), in `deno.rs`.
- [X] T004 Registration (R1, R2) across `walk_registry/mod.rs`, `catalog/builtin.rs`, `package_db/mod.rs` and `specs/1703-cataloger-selection/measurements/tags.tsv`.
- [X] T005 [US3] Retire the `deno` kind (R3) and stop Pants claiming `deno.lock` (R4).
- [X] T006 Identity tables (R5) and reason strings (R6).
- [X] T007 Tests: `waybill-cli/tests/deno_reader.rs` and its `mod` line in `it.rs`, the counting tests, and the goldens (C256 `ran`, walker logs) regenerated and checked.
- [X] T008 Docs: CHANGELOG, spec notes, `docs/ecosystems.md` (matrices and a `## deno` section), README, mapping rows C105, C255, C341 and C348.
- [ ] T009 `make verify-local`, open the PR, `make verify-pr` (mutations first).
- [X] T010 Follow-up issues: the remote modules' per-file hashes (#2200); the Pants `*.lock` claim (#2201).
