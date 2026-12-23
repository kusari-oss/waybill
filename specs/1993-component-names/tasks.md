# Tasks: component names (#2109, #2107, #1211, #1781, #1829)

**Input**: [spec.md](spec.md), [plan.md](plan.md), [research.md](research.md), [data-model.md](data-model.md), [contracts/wire.md](contracts/wire.md), [quickstart.md](quickstart.md)

**Tests**: the spec asks for them. SC-001–SC-006 are each a test, and the probe trees become fixtures.

**Iteration:**
- **Per step:** the build-time subset, `cargo nextest run -p waybill --bins --test component_names` plus the story's own suites (named per task), and `cargo clippy --workspace --all-targets`.
- **Per story:** one full `cargo nextest run --workspace --no-fail-fast --color never`, compared with T001's census and T005's predictions; diff the `FAILED` test sets, not only the counts.
- **No builds while a suite runs.** Revert experiments with `cp`.

`M` = `specs/1993-component-names/measurements`; `S` = the session scratchpad; `B` = `$S/m1993/waybill-main` (main `24eb73c`, built at specify time).

## Phase 1: Setup (baselines and predictions, on main)

- [X] T001 Check main's CI at `24eb73c` (every job's conclusion). Run the full suite once with `B`'s source (main) and record the `Summary` line and the set of passing test names in `$M/baselines.md`.
- [X] T002 [P] Run `$M/probe.sh $B $S/m1993/base` and keep the documents (all three formats); confirm the rows equal `$M/specify-time.md`.
- [X] T003 [P] Census of the committed documents under `waybill-cli/tests/**` (goldens and fixtures), recorded in `$M/baselines.md` (the quality targets and the 14 bench fixtures were censused at plan and analyze time: `$M/baselines.md`), per file: components with `__PLACEHOLDER_`, `waybill:image-ref-raw` or the helm reason string; helm dependencies with `source-files` `[""]`; gem versions with a platform after `-`; pypi package URLs with `.`, `_` or upper case; numbered `pkg:generic/<n>@` modules. Read the base binary's documents, not the project data, and run the same filter over the probe's documents as a positive control.
- [X] T004 [P] List the tests that pin each changed behaviour, from research R1–R6, with file:line: the helm goldens in `tests/fixtures/last_four_readers/` and `tests/helm_reader.rs`; `tests/unresolved_reason_universal.rs`; `pip/mod.rs` 2085-2105 and `scan_fs/mod.rs` 3787-3788; `tests/package_archives.rs` (spec 1970), `tests/archives.rs:530`; the external `transitive_parity/pip_poetry` fixture. Record in `$M/baselines.md`.
- [X] T005 Write `$M/predictions.md` before any source change, from T002–T004, `$M/baselines.md`'s quality reach and the base binary: per test, per committed golden, per corpus golden (predicted: none), per quality target (ruby-rails, pants-backend-ai, python-pytorch, cpp-mongo; the other 14 unchanged) and per bench fixture (predicted: identical, since none of the 14 holds an affected shape: `$M/baselines.md`), with the expected change in each format.

## Phase 2: Foundational

- [X] T006 Copy `$M/trees/*` (including `pip-unlocked`, added at analyze time for FR-007) into `waybill-cli/tests/fixtures/component_names/`. Create `waybill-cli/tests/component_names.rs` with helpers: build the archive trees into a temp dir with the same layout as `$M/mkarchives.py` (deterministic gzip, `mtime` 0), in Rust with the crates the tests already use; scan a tree `--offline` with a fresh `HOME` into all three formats; return C104, C105, C341, the components (package URL, name, properties) and the edges; mask (serials, timestamps, content-addressed IDs, given directory names) and compare two documents whole. Test code uses `#[cfg_attr(test, allow(clippy::unwrap_used))]`.

**Checkpoint:** the helpers compile, and one control (`gem-plain`) passes on main.

## Phase 3: User Story 1 — a chart is read, whatever its templates and dependencies hold (P1)

**Goal:** FR-001, FR-002, FR-003, FR-010; SC-001.
**Independent test:** `helm-nover`, `helm-placeholder`, against `helm-withver`, `helm-literal`.

- [X] T007 [P] [US1] Integration tests in `waybill-cli/tests/component_names.rs`: `helm-nover` gives the chart, `waybill-fixture-withver@2.0.0`, `pkg:helm/example.invalid/waybill-fixture-nover` (no `@`, no `waybill:requirement-ranges`) and the literal image, with C104 not `unknown`; a dependency entry without `name` gives a `helm-dependency-unreadable` C341 record and the rest of the chart; `helm-placeholder` has no `__PLACEHOLDER_` component, three `helm-image-templated` records and `declarations-unread: 3 helm`, with the helm and docker compositions not `complete`; the helm dependency's `source-files` is `["Chart.yaml"]`. All three formats. They fail on main.
- [X] T008 [P] [US1] Unit tests in `waybill-cli/src/scan_fs/package_db/helm.rs` for per-entry dependency parsing (a missing `version`, a missing `name`, a non-mapping entry) and for the reason per entry kind.
- [X] T009 [US1] Add `UnnamedReason::HelmImageTemplated` (`helm-image-templated`) and `UnnamedReason::HelmDependencyUnreadable` (`helm-dependency-unreadable`), both `unread_reader` `helm`, in `waybill-cli/src/scan_fs/package_db/identity_records.rs`. In `generate/cyclonedx/compositions.rs`'s reader-to-ecosystem map (~366), map the reader `helm` to `helm`, `docker` and `oci` (the cataloger's `covers()`), per research R1.
- [X] T010 [US1] In `waybill-cli/src/scan_fs/package_db/helm.rs`, per research R2: read `ChartMetadata.dependencies` as `Vec<serde_yaml::Value>` and deserialize each into `ChartDep` (`version: Option<String>`); record an unreadable entry as C341; thread `Option` through `resolve_chart_dep` and `HelmComponent::ChartDep`; an absent version gives an empty purl version and no requirement range (not `[""]`). Keep chart-level `name` and `version` required. Check `ChartLock` with the optional field: a lock entry without `version` no longer fails the lock; record the behaviour in research R2.
- [X] T011 [US1] In `waybill-cli/src/scan_fs/package_db/helm.rs`, per research R1: a `TemplatePlaceholder` reference builds no entry; it becomes a C341 `helm-image-templated` record with the template's scan-root-relative path, on both the unrendered and the rendered path. Remove the code that builds `pkg:generic/<slug>` and C289/C290; keep the annotation-key constants only if something else reads them.
- [X] T012 [US1] In `waybill-cli/src/scan_fs/package_db/helm.rs`, per research R6: give `HelmComponent::ChartDep` its source file (`Chart.yaml`, or `Chart.lock` when the lock gave the version), and set `waybill:unresolved-reason` per entry kind (chart dependency, chart, template image, rendered image). Update the pinned strings in `waybill-cli/tests/unresolved_reason_universal.rs`.
- [X] T013 [US1] Regenerate the helm goldens that T005 predicted (`tests/fixtures/last_four_readers/helm-*`, `declared_document_rows/archive-members/o.*`, `post_move_reader_fixes/failing-reader.*`) with their env var, and update `tests/helm_reader.rs`'s placeholder assertions (us2 ~305-339 and the others T004 listed) to the C341 record. Check every changed line against T005 with a normalised, sorted diff.
- [X] T014 [US1] Story run: the full suite; every failure is predicted in T005 or recorded as a miss in `$M/predictions.md` with its cause.

## Phase 4: User Story 2 — a platform-specific gem keeps its upstream version (P1)

**Goal:** FR-004, FR-005; SC-002.
**Independent test:** `gem-platform`, against `gem-plain`.

- [X] T015 [P] [US2] Integration tests in `waybill-cli/tests/component_names.rs`: `gem-platform` gives one `pkg:gem/waybill-fixture-native@1.17.2` with `waybill:gem-platforms` `["ruby","arm64-darwin","x86_64-linux"]`, `user -> native@1.17.2`, no `dead-lockfile-entry`, and C104 equal to `gem-plain`'s; `gem-plain` is unchanged as a whole document; `s1970_us1_a_platform_gem_is_the_same_package` still passes. All three formats.
- [X] T016 [P] [US2] Unit tests in `waybill-cli/src/scan_fs/package_db/gem.rs` for the split (every row of `$M/bundler-split.md`, the platform kept as written) and for folding variants (children unioned; a gem with only platform lines; `ruby` written only alongside others).
- [X] T017 [US2] In `waybill-cli/src/scan_fs/package_db/gem.rs`: `parse_spec_line` returns `(name, version, platform)`, split at the first `-` (Bundler's `[^-]*`); `parse_gemfile_lock` folds specs of one name and version in one lockfile into one spec with its platforms in lock order and its children unioned; `spec_to_entry` writes `waybill:gem-platforms` when a platform other than `ruby` is present. The package URL takes no qualifier.
- [X] T018 [US2] Add the `waybill:gem-platforms` row to `docs/reference/sbom-format-mapping.md` and its extractors in `waybill-cli/src/parity/extractors/` (CycloneDX, SPDX 2.3, SPDX 3), as the mapping gate in the lib target requires.
- [X] T019 [US2] Story run: the full suite, against T005.

## Phase 5: User Story 3 — a pip name spelled differently from its lock entry is one component (P1)

**Goal:** FR-006, FR-007; SC-003.
**Independent test:** `pip-pyproject`, `pip-requirements`, against `pip-plain`.

- [X] T020 [P] [US3] Integration tests in `waybill-cli/tests/component_names.rs`: `pip-pyproject` and `pip-requirements` give `pip-plain`'s package URLs, no `@unresolved` and no package URL with `.`, `_` or upper case; the root's edge in `pip-requirements` goes to `pkg:pypi/waybill-fixture-dotted@5.0`; in `pip-unlocked`, `waybill-fixture-unlocked@unresolved` carries `declared in pyproject.toml; not in uv.lock`. All three formats.
- [X] T021 [US3] In `waybill-cli/src/scan_fs/package_db/pip/mod.rs`: `normalize_pypi_name_for_purl` becomes PEP 503 (lowercase; each run of `-`, `_`, `.` one `-`); `covered_names` and `covered_only_by_scoped_requirements` compare PEP 503 names; the unresolved reason names the lockfile when one is beside the manifest. Update the unit tests at ~2085-2105 (dots) and `waybill-cli/tests/unresolved_reason_universal.rs` (the new string).
- [X] T022 [US3] Check each pypi package-URL builder outside `pip/` that research R4 lists (`resolve/resolvers/cache_probe/pypi.rs` 25, `resolve/resolvers/pypi.rs` 111, `resolve/url_resolver.rs` 118, `nix/closure/ecosystem_identity.rs` 382, `enrich/deps_dev_graph.rs` 374, `resolve/hash_resolver.rs` 156): where it builds a package URL, use `normalize_pypi_name_for_purl`; where it builds a file or index name, leave it. Record each site's verdict in research R4.
- [X] T023 [US3] Update `docs/reference/purl-casing.md` (pypi now follows the type definition; spec 002's SC-004 superseded for names) and the deduplicator comment that cites spec 1613 R10 (`deduplicator.rs` ~298).
- [X] T024 [US3] Story run: the full suite, against T005; confirm the external `transitive_parity/pip_poetry` still gives 100 edges.

## Phase 6: User Story 4 — a module inside an archive is named after the archive (P2)

**Goal:** FR-008; SC-004.
**Independent test:** `archive-gem-bare`, `archive-two`, `archive-three`, against `archive-gem-meta`.

- [X] T025 [P] [US4] Integration tests in `waybill-cli/tests/component_names.rs`: `archive-gem-bare` gives `pkg:generic/waybill-fixture-app@0.0.0-unknown`; `archive-two` and `archive-three` both give `pkg:generic/waybill-fixture-a@1.0.0` and `pkg:generic/waybill-fixture-b@2.0.0`; the version split's cases (`-0-0.1.0`, `x-1.0-rc1`, a stem with no digit-led part, a `.gem` not split) as unit tests of the split; no document has a `pkg:generic/<n>@` module; `archive-gem-meta`, `archive-requirements` and `archive-npm-noname` are unchanged as whole documents. Add a nameless-`package.json`-with-lockfile case and an sbt case inside a tarball, for the other readers.
- [X] T026 [US4] In `waybill-cli/src/scan_fs/mod.rs` and `waybill-cli/src/scan_fs/archive/mod.rs`: `ScanRequest::for_member` carries the outermost archive's name (file name without archive extensions) and, for a source tarball, the trailing `-<version>`; nested levels inherit the outermost name. Add `project_dir_name(dir, scan_root, request)` returning it when `dir` is the member scan's root, else the basename.
- [X] T027 [US4] Use `project_dir_name` in each directory-named module: `gem.rs` (`build_gem_application_main_module_entry`, with the tarball version when the reader has none), cocoapods, elixir, erlang, kotlin_dsl, gradle `static_parser.rs` `project_coords`, `npm/mod.rs` (nameless `package.json`) and `scala.rs` (the sbt root), each per research R5.
- [X] T028 [US4] Story run: the full suite, against T005.

## Phase 7: Polish and verification

- [X] T029 Run the probe on the head and diff it against T002's documents, whole and masked, in every format; record the result in `$M/after.md`: every changed line maps to `contracts/wire.md`; the controls are unchanged (SC-005).
- [X] T030 [P] Update the docs: `docs/reference/sbom-format-mapping.md` (C341's two reasons, C105, C289/C290 not written since spec 1993, the helm reason strings); `docs/ecosystems.md` (helm, gem, pypi, archives); `CHANGELOG.md`; `docs/development/spec-notes.md` (a 1993 note at the top of "Recent Changes").
- [X] T031 Run `scripts/corpus-diff-local.sh` and every quality-corpus target, base against head. Record the results in `$M/corpus-local.md` and `$M/quality-bench.md`, each against `$M/predictions.md`; diff the `FAILED` test sets of head.log against base.log; move any quality band only with its cause recorded. Run the bench with the local harness against T005.
- [X] T032 Draft follow-up issues in `$S/m1993/followups.md` for Mike's approval (none filed without it), including the npm `workspace member; no lockfile-resolved version` reason on standalone projects found at specify time, and same-named projects merging into one component with the second's `source-files` lost (spec edge case, measured at analyze time).
- [X] T033 Run the gate once: `./scripts/gate.sh --expect '>>> all pre-PR checks passed\.' --expect '<nextest Summary regex from CLAUDE.md>' prepr -- ./scripts/pre-pr.sh`.
- [X] T034 Commit with `Assisted-by: Claude:claude-opus-5-5` and push. Then: dispatch `public-corpus.yml` `regen_goldens` with `-f branch=1993-component-names` and check every changed golden against `$M/predictions.md` (predicted: none); dispatch `quality-corpus.yml` and `bench.yml` on the branch; open the PR with "Closes #2109", "Closes #2107", "Closes #1211", "Closes #1781", "Closes #1829" and the footer.
- [X] T035 After the PR opens, mutate the decision points in `$M/mutations/`, revert each with `cp`, run only the tests that cover it, and record `results.tsv`: the templated-reference rule; the optional dependency version and per-entry tolerance; the gem split and the fold; the PEP 503 name (runs, dots, case) and the coverage key; the lockfile-aware reason; `project_dir_name` (root vs nested directory; the tarball version split).
- [ ] T036 Run the final read-only corpus run on the PR's head and record its result in the PR description. No commit follows it, so this task stays unticked in the repository.

## Dependencies

- **Setup:** T001–T005 before any source change; T002, T003, T004 in parallel; the suite runs alone.
- **T006** blocks every story's tests.
- **US1–US4** are independent in code (helm, gem, pip, archive and the directory-named readers). They run in order US1, US2, US3, US4, sequentially, because each story's full suite is measured against the predictions. US4 touches `gem.rs` after US2.
- **Phase 7** follows all stories: T033 before T034, then T035 and T036.

## Parallel examples

- **US1:** T007 and T008 together; then T009 → T010 → T011 → T012 (one file); then T013.
- **US2:** T015 and T016 together; then T017; T018 beside it (different files).
- **US3:** T020; then T021 and T022 (different files) together; T023 after.
- **US4:** T025; then T026 → T027.

## Implementation strategy

No partial delivery: the PR closes all five issues. The order runs from the reader whose change is most contained to the one that touches most readers: helm (one file and one enum), gem (one file and one row), pip (every pypi package URL), archives (eight readers through one helper). Each story's suite run is checked against the predictions before the next starts.
