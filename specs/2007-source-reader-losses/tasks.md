# Tasks: a reader that skips part of an input says so, for the source and lock readers

**Conventions**: `$M` = `specs/2007-source-reader-losses/measurements`. Each task names the files it changes; at close-out every `[X]` is checked against the diff.

- [X] T001 Census (`$M/sites.txt`), classification (`$M/classify-*.md`) and the probe on the base (`$M/probe.py`, `$M/base.txt`).
- [X] T002 The sink's reasons: `scan_fs/catalog/losses.rs`, `catalog/dispatch.rs` (`attach`), `catalog/mod.rs` (`Reason::LimitReached`, `PartialLoss::LIMIT_REACHED`), `catalog/failures.rs` (`Loss::of`), `package_db/identity_records.rs` (`UnnamedReason::FormNotRead`), with unit tests.
- [X] T003 The pants sites: `pants/{mod,lockfile}.rs`, `pants_jvm/{mod,lockfile}.rs`, `pants_go/mod.rs`, `pants_shell/{mod,component_emit,target_resolver}.rs`, including D3 and FR-006.
- [X] T004 The other sites: `bazel.rs`, `elixir.rs`, `erlang.rs`, `haskell.rs`, `kotlin_dsl/{mod,build_script}.rs`, `scala.rs`, `swift/{mod,lockfile}.rs`, `vcpkg.rs`, `helm.rs`, `maven.rs`.
- [X] T005 Predictions: `$M/predictions.md`, before the full suite.
- [X] T006 `waybill-cli/tests/source_reader_losses.rs` (its `mod` line in `tests/it.rs`): each class, for each reader that has it.
- [X] T007 Full suite against T005; regenerate and read each changed baseline.
- [X] T008 [P] Docs: `CHANGELOG.md`, `docs/development/spec-notes.md`, `docs/reference/sbom-format-mapping.md` (C255 `limit-reached` and the readers of `unreadable-entry`; C341 `form-not-read`).
- [X] T009 Probe on the head: `$M/after.md`.
- [X] T010 Local corpus diff and quality: `$M/quality.md`, against T005.
- [X] T011 Gate with the SPDX 3 validator required, recorded in `$M/after.md`.
- [ ] T012 Close-out: the Constitution Check and each `[X]` task's files against the diff; `swansong pr review --no-push`, fixing what it finds.
- [X] T013 Commit; push; PR #2179 with "Decisions for review"; mutations (`$M/mutations/`): 27 of 27 KILLED after two tests added (P6, V1).
- [X] T014 Regen run 51737031364 on `ce9d18d29`: 6 goldens changed, `hpack-lootbox` and its variant in three formats, each only in C105 and C341; the `hpack-hs-opentelemetry` targets are unchanged; `corpus-regen-matches.sh` OK in the PR.
- [X] T015 File the D5 follow-up (scala 1245, 1459 and the fake component): #2180.
