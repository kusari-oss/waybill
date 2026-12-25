# Tasks: C115 names only what is missing, for pypi, deb and opkg

**Conventions**: `$M` = `specs/2006-honest-unresolved-deps/measurements`. Each task names the files it changes; at close-out every `[X]` is checked against the diff.

- [X] T001 Probe on the base (`$M/probe.sh`, `$M/base.txt`).
- [X] T002 Readers record what the edge loop needs: `package_db/dpkg.rs` (`waybill:package-provides`, `waybill:depends-alternatives`), `package_db/opkg.rs` and `package_db/ipk_file.rs` (`waybill:package-provides`), `package_db/pants/lockfile.rs` and `package_db/pip/dist_info.rs` (`waybill:marker-gated-depends`), `package_db/pip/extras.rs` (`has_environment_marker`), with unit tests.
- [X] T003 The edge loop: the provides index, provider edges, groups and C349 (`scan_fs/mod.rs`).
- [X] T004 Counted: `UNRESOLVED_COUNTED` (`generate/graph_completeness/mod.rs`) and its doc comment.
- [X] T005 Keys: the three internal keys and C349 in `waybill-common/src/types/annotation_keys.rs` `COMPONENT_KEYS`, and the list in `generate/root_selector.rs`'s test.
- [X] T006 C349 in the parity extractors (`parity/extractors/{cdx,spdx2,spdx3,mod}.rs`) and `docs/reference/sbom-format-mapping.md` (C349 row; C115 and C105 rows).
- [X] T007 Predictions: `$M/predictions.md`, before the full suite: committed documents, corpus goldens and quality targets, each ecosystem separately, from base and head binaries.
- [X] T008 `waybill-cli/tests/honest_unresolved_deps.rs` (its `mod` line in `tests/it.rs`): each probe row's truth, and C349 in all three formats.
- [X] T009 Full suite against T007: one baseline changed, `dedup-deselect-opkg`, as predicted; regenerated alone and read.
- [X] T010 [P] Docs: `CHANGELOG.md`, `docs/development/spec-notes.md`.
- [X] T011 Probe on the head: `$M/after.md`.
- [X] T012 Local corpus diff and quality: `$M/quality.md`, against T007.
- [X] T013 Gate with the SPDX 3 validator required, recorded in `$M/after.md`.
- [X] T014 Close-out: the Constitution Check holds as planned; each `[X]` task's files are in the diff (T005's and T006's wording corrected to the files changed); `swansong pr review --no-push`, fixing what it finds.
- [X] T015 Commit; push; PR #2178 with "Decisions for review"; mutations (`$M/mutations/`): 19 of 19 KILLED after one test fix (L2) and one block removed as unobservable (L8).
- [X] T016 Regen run 51718411587 on `898a920b0`: 12 goldens changed, the four predicted targets in three formats, each only in C115, C349 and `waybill:unresolved-declared-dep-count`; `corpus-regen-matches.sh` OK in the PR.
