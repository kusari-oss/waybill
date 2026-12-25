# Tasks: a reader that skips part of an input says so

**Conventions**: `$M` = `specs/2005-reader-partial-losses/measurements`. Each task names the files it changes; at close-out every `[X]` is checked against the diff.

- [X] T001 Probe on the base (`$M/probe.sh`, `$M/base.txt`) and the site census (`$M/sites.txt`).
- [X] T002 The sink: `scan_fs/catalog/losses.rs` (and `catalog/mod.rs`'s `mod` line), with its unit tests.
- [X] T003 The scope and attach: `package_db/mod.rs` (`run_shared_walker_pilot`), `catalog/dispatch.rs` (`attach`), `catalog/mod.rs` (`append_unnamed`).
- [X] T004 C341's `UnnamedReason::NameNotAPurl` (`package_db/identity_records.rs`).
- [X] T005 The sites (spec's table): `cocoapods.rs`, `composer.rs`, `dart.rs`, `gradle/lockfile.rs`, `npm/{alias_mapping,bun_lock,pnpm_lock,yarn_lock,workspace_members}.rs`, `nuget/{csproj,deps_json,directory_packages_props,mod,msbuild_properties,packages_lock,pe_clr}.rs`, `pip/{mod,uv_lock}.rs`. Also `walk_registry/mod.rs`: `PASSED_OVER` joins `ALL_READER_IDS` (spec 2004's miss).
- [X] T006 Predictions: `$M/predictions.md`, before the full suite.
- [X] T007 `waybill-cli/tests/reader_partial_losses.rs` (its `mod` line in `tests/it.rs`): each class, for each reader that has it.
- [X] T008 Full suite against T006: 2 baselines changed, both of the malformed trees, regenerated and read (`$M/predictions.md`).
- [X] T009 [P] Docs: `CHANGELOG.md`, `docs/development/spec-notes.md`, `docs/reference/sbom-format-mapping.md` C255 (`unreadable-entry`'s readers) and C341 (`name-not-a-purl`).
- [X] T010 Probe on the head: `$M/after.md`.
- [X] T011 Local corpus diff and quality: `$M/quality.md`, against T006.
- [X] T012 Gate with the SPDX 3 validator required, recorded in `$M/after.md`.
- [X] T013 Close-out: the Constitution Check and each `[X]` task's files against the diff; `swansong pr review --no-push`, fixing what it finds.
- [X] T014 Commit; mutations (`$M/mutations/`); push; PR with "Decisions for review".
- [X] T015 Regen run 51677878830 on `6111524`: no golden changed, as predicted; `corpus-regen-matches.sh` OK in the PR.
