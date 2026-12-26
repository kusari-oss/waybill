# Tasks: pip reads the requirements files and locks it passed over in silence

**Conventions**: `$M` = `specs/2011-pip-unread-inputs/measurements`. Each task names the files it changes. At close-out, every `[X]` is checked against the diff.

- [X] T001 The probe on the base (`$M/probe.py`, `$M/base.txt`).
- [X] T002 #2041 and D5: `pip/requirements_txt.rs` (names, `Unknown`), `pip/mod.rs` (`registration`, `merge_without_override`), `scan_fs/ci_scope.rs`.
- [X] T003 #1583: `pip/requirements_txt.rs` (`plan_includes`, `read_included`), `pip/mod.rs` (`finalize_with`).
- [X] T004 #2039: `pip/pylock.rs`; `pip/mod.rs` (`registration`, `finalize_with`, `has_python_project_marker`).
- [X] T005 `waybill-cli/tests/pip_unread_inputs.rs`, with its `mod` line in `tests/it.rs`.
- [X] T006 Predictions: `$M/predictions.md`, before the full suite, from a census of the quality corpus, the public corpus and the fixtures.
- [X] T007 Full suite against T006; each changed baseline regenerated and read.
- [X] T008 [P] Docs: `CHANGELOG.md`, `docs/development/spec-notes.md`, `docs/reference/sbom-format-mapping.md` (C155, C157), `docs/ecosystems.md`.
- [X] T009 Probe on the head: `$M/after.md`.
- [X] T010 Local corpus diff and quality: `$M/quality.md`, against T006.
- [X] T011 Gate with the SPDX 3 validator required, recorded in `$M/after.md`.
- [X] T012 Close-out: the Constitution Check and each `[X]` task's files against the diff; `swansong pr review --no-push` on the head.
- [X] T013 Commit; push; PR #2189; mutations (`$M/mutations/`): 23 of 23 KILLED (I2 after a test).
- [X] T014 Regen run 51856862153: no golden changed, as predicted; `corpus-regen-matches.sh` OK in the PR.
