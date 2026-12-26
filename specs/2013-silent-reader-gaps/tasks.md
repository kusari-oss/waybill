# Tasks: Helm charts below the root, `.deps.json` targets and `maven_install.json`

- [X] T001 Commit the census as `measurements/maven-install-census.py` (it fetches; the third-party files are not committed) and its result.
- [X] T002 Predict before the suite (`measurements/predictions.md`): the probe trees, the 8 Helm fixture directories, cpp-mongo's quality bands, and every other quality target unchanged.
- [X] T003 [US1] Helm: `chart_dirs` under D1; `read` per chart with its origin; nested errors as C255; extraction mode worst-wins, in `waybill-cli/src/scan_fs/package_db/helm.rs`.
- [X] T004 [US1] Helm: chart `depends` on its dependencies, subcharts and images (D2, R3), in `waybill-cli/src/scan_fs/package_db/helm.rs`.
- [X] T005 [US2] `.deps.json` targets under D4, in `waybill-cli/src/scan_fs/package_db/nuget/deps_json.rs`.
- [X] T006 [US3] `maven_install.json` under D5 and D6, in a new `waybill-cli/src/scan_fs/package_db/maven_install.rs`, run by the Bazel cataloger in `waybill-cli/src/scan_fs/package_db/bazel.rs`.
- [ ] T007 Tests: `waybill-cli/tests/silent_reader_gaps.rs` with its `mod` line in `waybill-cli/tests/it.rs`, plus any existing test whose document changes as predicted.
- [ ] T008 Measure after: probe (`after.md`), fixture diff, quality census against the bands, local corpus diff.
- [X] T009 Docs: CHANGELOG, `docs/development/spec-notes.md`, `docs/ecosystems.md` (Helm, NuGet, Bazel).
- [ ] T010 Gate, open the PR, dry-run review, mutations, then the corpus regeneration run.
- [X] T011 Follow-up issue: `maven_install.json` under a custom `lock_file` name (#2194).
