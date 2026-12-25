# Tasks: a reader that skips part of an input says so, for the installed, image and repository readers

**Conventions**: `$M` = `specs/2008-installed-reader-losses/measurements`. Each task names the files it changes. At close-out, every `[X]` is checked against the diff.

- [X] T001 Census (`$M/warns.txt`), classification (`$M/classify.md`) and the probe on the base (`$M/probe.py`, `$M/base.txt`).
- [X] T002 The sink's mapping as a function: `scan_fs/catalog/dispatch.rs` (`sink_records`, used by `attach`).
- [X] T003 installed-lib: `installed_lib/resolve.rs` (362), `joined_entry_passes.rs` (`INSTALLED_LIB_RESOLVE` and the stage's sink), `scan_fs/mod.rs` (attach after `run_passes`).
- [X] T004 git-submodule: `git_submodule/{gitmodules,mod}.rs`.
- [X] T005 ipk, therock and yocto: `ipk_file.rs`, `therock/mod.rs`, `yocto/{layer_conf,manifest,recipe,recipe_body}.rs`.
- [X] T006 Predictions: `$M/predictions.md`, before the full suite.
- [X] T007 `waybill-cli/tests/installed_reader_losses.rs`, with its `mod` line in `tests/it.rs`: each class, for each reader that has it, and the C trees.
- [X] T008 Full suite against T006; regenerate and read each changed baseline.
- [X] T009 [P] Docs: `CHANGELOG.md`, `docs/development/spec-notes.md`, `docs/reference/sbom-format-mapping.md` (the readers of C255 `unreadable-entry` and `limit-reached`, and of C341).
- [X] T010 Probe on the head: `$M/after.md`.
- [X] T011 Local corpus diff and quality: `$M/quality.md`, against T006.
- [X] T012 Gate with the SPDX 3 validator required, recorded in `$M/after.md`.
- [X] T013 Close-out: the Constitution Check and each `[X]` task's files against the diff (no new dependency, no production `.unwrap()`); `swansong pr review --no-push`: 0 findings over `99e64e2ec`.
- [X] T014 Commit; push; PR #2182 with "Decisions for review"; mutations (`$M/mutations/`): 26 of 26 KILLED.
- [X] T015 Regen run 51810927347 on `d4755c23d`: no golden changed, as predicted; `corpus-regen-matches.sh` OK in the PR.
