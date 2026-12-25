# Tasks: every checkout scan says what was scanned, and same-named projects keep both projects' evidence

**Conventions**: `$M` = `specs/2010-checkout-and-same-names/measurements`. Each task names the files it changes. At close-out, every `[X]` is checked against the diff.

- [X] T001 The probe on the base (`$M/probe.py`, `$M/base.txt`) and the code reading (`$M/classify.md`).
- [X] T002 #2073: `scan_fs/repository/mod.rs` (`decide`, `checkout_location`, `checkout_location_of`); `generate/cyclonedx/metadata.rs`, `generate/spdx/document.rs`, `generate/spdx/v3_document.rs`.
- [X] T003 #2150: `scan_fs/package_db/mod.rs` (`fold_same_purl_project`), `npm/mod.rs`, `npm/walk.rs`, `gem.rs`, `cargo.rs`, `golang/legacy.rs`.
- [X] T004 `waybill-cli/tests/checkout_and_same_names.rs`, with its `mod` line in `tests/it.rs`.
- [X] T005 Cost: `$M/cost.md`.
- [X] T006 Predictions: `$M/predictions.md`, before the full suite.
- [X] T007 Full suite against T006; each changed baseline regenerated and read; `tests/repository_document.rs` updated to the new rule.
- [X] T008 [P] Docs: `CHANGELOG.md`, `docs/development/spec-notes.md`, `docs/reference/sbom-format-mapping.md` (C339).
- [X] T009 Probe on the head: `$M/after.md`.
- [X] T010 Local corpus diff and quality: `$M/quality.md`, against T006.
- [X] T011 Gate with the SPDX 3 validator required, recorded in `$M/after.md`.
- [X] T012 Close-out: the Constitution Check and each `[X]` task's files against the diff (no new dependency, no production `.unwrap()`); `swansong pr review --no-push` on the head, recorded in the PR.
- [X] T013 Commit; push; PR #2184 with "Decisions for review"; mutations (`$M/mutations/`): 18 of 20 KILLED; N2, C1 not reached.
- [X] T014 Regen run 51836353427 with `-f nix_closures=always`: 66 golden files, as predicted; `corpus-regen-matches.sh` OK in the PR.
