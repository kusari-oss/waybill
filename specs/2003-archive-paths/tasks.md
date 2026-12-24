# Tasks: archives and paths

**Conventions**: `$M` = `specs/2003-archive-paths/measurements`.

- [X] T001 Probe on the base: `$M/specify-time.md`.
- [X] T002 #1856, #1977 (`yocto/recipe.rs`; `tag_components_with_workspace_member`'s `also_root`).
- [X] T003 #1881 (`ExclusionSet::patterns_only`, `member_exclude_set`).
- [X] T004 #1880 (`WalkerStats::add_skips`, `member_file_inventory`, `archive_file_inventory`).
- [X] T005 #1979 (`sum_find_coverage`; no build-tree read in a member).
- [X] T006 Census and `$M/predictions.md` before the full suite.
- [X] T007 `waybill-cli/tests/archive_paths.rs`; the two inverted tests; the new `declared_document_rows` test.
- [X] T008 Full suite against T006; regenerate only the predicted baselines.
- [X] T009 [P] Docs: `CHANGELOG.md`, `docs/development/spec-notes.md`, `docs/architecture/scanning.md`, C168's mapping row.
- [X] T010 Probe on the head: `$M/after.md`.
- [X] T011 Local corpus diff, quality: `$M/quality.md`.
- [X] T012 Gate.
- [ ] T013 Commit; mutations (`$M/mutations/`); push; PR with "Decisions for review".
- [ ] T014 Regen run, goldens installed, `corpus-regen-matches.sh` OK in the PR.
