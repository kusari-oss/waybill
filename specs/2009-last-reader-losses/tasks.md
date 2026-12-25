# Tasks: the last of #2156's readers say what they skip

**Conventions**: `$M` = `specs/2009-last-reader-losses/measurements`. Each task names the files it changes. At close-out, every `[X]` is checked against the diff.

- [X] T001 The sites and the probe on the base (`$M/probe.py`, `$M/base.txt`).
- [X] T002 scala: `scala.rs` (lock entries with their lockfile, `DeclaredSbtDep::declared_in`, no `unknown` component).
- [X] T003 cmake and opkg: `cmake.rs`, `cmake/fetches.rs`, `opkg.rs`.
- [X] T004 `waybill-cli/tests/last_reader_losses.rs`, with its `mod` line in `tests/it.rs`.
- [X] T005 Predictions: `$M/predictions.md`, before the full suite.
- [X] T006 Full suite against T005; regenerate and read each changed baseline.
- [X] T007 [P] Docs: `CHANGELOG.md`, `docs/development/spec-notes.md`, `docs/reference/sbom-format-mapping.md`.
- [X] T008 Probe on the head: `$M/after.md`.
- [X] T009 Local corpus diff and quality: `$M/quality.md`, against T005.
- [X] T010 Gate with the SPDX 3 validator required, recorded in `$M/after.md`.
- [X] T011 Close-out: the Constitution Check and each `[X]` task's files against the diff (no new dependency, no production `.unwrap()`, one production `expect` removed); `swansong pr review --no-push` on the head, recorded in the PR.
- [X] T012 Commit; push; PR #2183 with "Decisions for review"; mutations (`$M/mutations/`): 9 of 9 KILLED after one test moved (C1).
- [X] T013 Regen run 51820525528 on `31f875cbf`: no golden changed, as predicted; `corpus-regen-matches.sh` OK in the PR.
