# Tasks: C115 names only what is missing, for pypi, deb and opkg

**Conventions**: `$M` = `specs/2006-honest-unresolved-deps/measurements`. Each task names the files it changes; at close-out every `[X]` is checked against the diff.

- [X] T001 Probe on the base (`$M/probe.sh`, `$M/base.txt`).
- [ ] T002 Readers record what the edge loop needs: `package_db/dpkg.rs` (`waybill:package-provides`, `waybill:depends-alternatives`), `package_db/opkg.rs` and `package_db/ipk_file.rs` (`waybill:package-provides`), `package_db/pants/lockfile.rs` and `package_db/pip/dist_info.rs` (`waybill:marker-gated-depends`), `package_db/pip/extras.rs` (`has_environment_marker`), with unit tests.
- [ ] T003 The edge loop: the provides index, provider edges, groups and C349 (`scan_fs/mod.rs`).
- [ ] T004 Counted: `UNRESOLVED_COUNTED` (`generate/graph_completeness/mod.rs`) and its doc comment.
- [ ] T005 Keys: the three internal keys and C349 in `generate/root_selector.rs` `COMPONENT_KEYS`, and its test's list.
- [ ] T006 C349 in the parity extractors (`parity/extractors/{cdx,spdx2,spdx3,mod}.rs`) and `docs/reference/sbom-format-mapping.md` (C349 row; C115 and C104 rows).
- [ ] T007 Predictions: `$M/predictions.md`, before the full suite: committed documents, corpus goldens and quality targets, each ecosystem separately, from base and head binaries.
- [ ] T008 `waybill-cli/tests/honest_unresolved_deps.rs` (its `mod` line in `tests/it.rs`): each probe row's truth, and C349 in all three formats.
- [ ] T009 Full suite against T007; regenerate and read each changed baseline.
- [ ] T010 [P] Docs: `CHANGELOG.md`, `docs/development/spec-notes.md`.
- [ ] T011 Probe on the head: `$M/after.md`.
- [ ] T012 Local corpus diff and quality: `$M/quality.md`, against T007.
- [ ] T013 Gate with the SPDX 3 validator required, recorded in `$M/after.md`.
- [ ] T014 Close-out: the Constitution Check and each `[X]` task's files against the diff; `swansong pr review --no-push`, fixing what it finds.
- [ ] T015 Commit; mutations (`$M/mutations/`); push; PR with "Decisions for review".
- [ ] T016 One regen corpus run; install its goldens; `corpus-regen-matches.sh` OK in the PR.
