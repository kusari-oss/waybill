# Tasks: pip reads setuptools metadata and a Pipfile

**Conventions**: `$M` = `specs/2012-setuptools-and-pipfile/measurements`. Each task names the files it changes. At close-out, every `[X]` is checked against the diff.

- [X] T001 The probe on the base (`$M/probe.py`, `$M/base.txt`).
- [X] T002 Setuptools (D1–D3, D5): `pip/setuptools.rs`; `pip/mod.rs` (`manifest_doc` callers, `declared_entry`, `take_constraint`, `manifest_reason`, `registration`, `on_pip_file`, `on_pip_dir`, `has_python_project_marker`, `finalize_with`).
- [X] T003 Pipfile (D4): `pip/pipfile.rs` `pipfile_declared_deps`; `pip/mod.rs` `finalize_with`.
- [X] T004 FR-003a: `scan_fs/declared_attach.rs` `is_flat_lock`.
- [X] T005 D6: `scan_fs/passed_over.rs`, `report/ecosystems.data`.
- [X] T006 Tests: `waybill-cli/tests/setuptools_and_pipfile.rs` and its `mod` line; `tests/passed_over_inputs.rs`; `tests/unresolved_reason_universal.rs` with `specs/236-unresolved-reason/contracts/per-reader-strings.md`.
- [X] T007 Predictions: `$M/predictions.md`, before the full suite.
- [X] T008 Full suite against T007.
- [X] T009 [P] Docs: `CHANGELOG.md`, `docs/development/spec-notes.md`, `docs/ecosystems.md`, `docs/reference/sbom-format-mapping.md` (C122).
- [X] T010 Quality and corpus: `$M/quality.md`; `xtask/corpus/quality-corpus.toml` (uv-meilisearch-python `flat`).
- [X] T011 Probe on the head (`$M/after.md`) and the gate with the SPDX 3 validator required.
- [X] T012 Close-out; `swansong pr review --no-push` on the head.
- [X] T013 Commit; push; PR #2191; mutations (`$M/mutations/`): 16 of 17 KILLED, S2 equivalent.
- [X] T014 Regen run 51888588428: no golden changed, as predicted; `corpus-regen-matches.sh` OK in the PR; quality dispatch 51888591219 on the branch.
