# Tasks: The last readers called directly run through the cataloger interface

**Input**: `specs/1697-last-four-readers/` (spec.md, plan.md, research.md, data-model.md, contracts/remaining-readers.md, quickstart.md)

**Tests**: requested by the spec (baselines as tests, a failing chart, the merged summary, three scans, three formats, mutations).

**Rules for every task**: fixture names are `waybill-fixture-*`; never pipe a check through `head`; Python as `python3 -I -B`; a mutation is reverted with `cp` and checked with `cmp`; zero tests run is an error; no nextest name filter together with `--test`; no `+toolchain`; do not run `update-agent-context.sh`. Abbreviations: `PDB` = `waybill-cli/src/scan_fs/package_db`, `CAT` = `waybill-cli/src/scan_fs/catalog`, `M` = `specs/1697-last-four-readers/measurements`, `T` = `waybill-cli/tests/last_four_readers.rs`.

## Phase 1: Setup

- [x] T001 Record the base commit (expected `18f4e022`) and build the debug binary there; note both at the top of `M/baseline.md`
- [x] T002 Create `T` with the scan-and-compare harness of `waybill-cli/tests/os_readers_on_trait.rs` (three formats, warnings as a sorted set, three scans identical, the three formats hold the same packages, `WAYBILL_UPDATE_LAST_FOUR_BASELINE` to save), scanning with an empty `PATH` so no `helm` is found, and no test yet

## Phase 2: Foundational (measure and predict; blocks every story)

- [x] T003 Write `M/readers.md` (FR-001): for `yocto::manifest::read`, `pants::read_with_summary`, `helm::read` and `rpmdb_bdb::read`: inputs, everything returned besides entries, every `ScanDiagnostics` field written, whether the reader walks the tree itself and what it reads, and every path that drops its output, each with a tree that reaches it, run on the base binary, and what the document says
- [x] T004 Write `M/helm-errors.md` (FR-002): build one chart per `HelmParseError` variant (`ChartYamlRead`, `ChartYamlParse`, `ChartLockParse`, `SubchartTarballFailed`, `HelmChartTarballInvalid`) and per `HelmRenderError` variant reachable with no `helm` on `PATH`; run each on the base binary; record where each is raised (the reader, or the scan command's `resolve_helm_chart_input` before any reader runs), which reach `read_all`'s warning, the log line, the path the error carries and whether it is under the scan root, and the document's C255 and graph completeness
- [x] T005 Write `M/pants-merge.md` (FR-003): read `PantsResolveSummary::merge`; build a Pants repository with a Pex lockfile and a JVM lockfile; in a scratch edit of `PDB/mod.rs` put the pants reader's part last instead of first, rebuild, compare the three documents; revert with `cp` + `cmp` and rebuild; record whether order changes the merged summary and what was tried
- [x] T006 Write `M/environment.md` (FR-004): every place `WAYBILL_HELM_RENDER`, `WAYBILL_HELM_RENDER_TIMEOUT_SECS` and `WAYBILL_INCLUDE_LEGACY_RPMDB` are read or set, every caller of `scan_path` (the callers of the parameter R5 removes), and every caller of `helm::read` (its signature changes in T016)
- [x] T007 Add tree builders to `T` and, at the base commit, save baselines under `waybill-cli/tests/fixtures/last_four_readers/` for: a Yocto image manifest; the same with an opkg database; a Pants repository with a Pex lockfile; the same with a JVM lockfile; a Helm chart scanned without `--helm-render`; the same chart with `--helm-render`; a chart with a subchart directory and a `Chart.lock`; a tree with none of the four; a gzip tar holding a Helm chart (spec 1683); a packaged chart given with `--helm-chart <path>` (the scan command resolves it before the reader runs). Describe each and its control assertion in `M/baseline.md`
- [x] T008 Search for committed inputs that reach a Helm chart-reading error (SC-002): list every `Chart.yaml` under `waybill-cli/tests/fixtures/` and in the fixture cache that a golden or corpus target scans, run each on the base binary, and record in `M/predictions.md` which log `helm reader failed`; name any committed golden that will change
- [x] T009 Write the predictions in `M/predictions.md` (FR-013): for each tree of T004 that reaches `read_all`'s warning, the exact C255 record (`{cataloger: helm, reason: unreadable-input, file: …}`), graph completeness and reason, per-ecosystem completeness (the Helm reader covers `helm`, `docker` and `oci`, so all three are `unknown`), the root, and that maven and go_binary are not recorded (Helm claims nothing); the file each variant's record names (for a subchart tarball: the tarball's own path under the scan root, `charts/<name>.tgz`, never a path in the temporary extraction directory); one tree inside a tar (`<archive>!/Chart.yaml`); and that a failed render records nothing
- [x] T010 Commit phases 1 and 2 as one commit ("Spec 1697: baselines, measurements and predictions at the base commit") after a privacy grep of added lines and file names

**Checkpoint**: what each reader does, and what will change, is written down before any production change.

## Phase 3: User Story 1 - A scan that uses one of these readers gives the document it gave before (P1)

**Goal**: the three readers are catalogers; entries, order, the merged summary and the Helm diagnostics value unchanged.

**Independent test**: every T007 baseline byte-identical.

- [x] T011 [US1] In `T` add one test per baseline of T007 with its control assertion (the manifest's `pkg:opkg/` packages; the Pex lockfile's `pkg:pypi/` packages and the resolve-summary annotation; the chart's components and the extraction-mode annotation `unrendered`, with the fallback warning under `--helm-render`)
- [x] T012 [US1] Add `ReaderId::{YOCTO_MANIFEST, PANTS, HELM}` to `waybill-cli/src/scan_fs/walk_registry/mod.rs` and `ALL_READER_IDS`
- [x] T013 [US1] `YoctoManifestCataloger` in `PDB/yocto/manifest.rs` (`no_walk`; covers `opkg`; `finalize` returns `read(ctx.root)`); listed after `OpkgCataloger` in `CAT/builtin.rs`; in `PDB/mod.rs::read_all_with` replace the direct call with `take_entries(ReaderId::YOCTO_MANIFEST)` on the same line
- [x] T014 [US1] `PantsCataloger` in `PDB/pants/mod.rs` (`no_walk`; covers `pypi`; `finalize` returns the entries of `read_with_summary(ctx.root)` and, when there is a part, `with_fact(&RESOLVE_PART, part)`); listed before `PantsJvmCataloger` in `CAT/builtin.rs`; in `read_all_with` take its entries where the call was and build the summary from `take_fact(&pants::RESOLVE_PART)` alone
- [x] T015 [US1] In `CAT/mod.rs` add `helm: &HelmOptions` to `CatalogContext`; define `HelmOptions { render, timeout }` and `HELM_OPTIONS_OFF` in `PDB/helm.rs`; add `helm_options_from_env` to `CAT/context.rs`, moving `resolve_render_timeout`'s parse-and-clamp and its unit tests there unchanged; set the field at every construction of the context (`cli/scan_cmd.rs`, `scan_fs/mod.rs`, `report/mod.rs`, tests)
- [x] T016 [US1] `HelmCataloger` in `PDB/helm.rs` (`no_walk`; `covers` is `["helm", "docker", "oci"]`, the three PURL types its entries carry; `finalize` calls the reader with `ctx.helm`, returns the entries and the internal fact `helm::EXTRACTION_MODE` (declared in `CAT/facts.rs::DECLARED_FACTS`); a chart-reading error is, for this task only, logged with today's WARN text and returns empty); `helm::read` takes `&HelmOptions` and no `&mut ScanDiagnostics`; listed after `GoBinaryCataloger` in `CAT/builtin.rs`; in `read_all_with` take its entries where the call was, copy the fact to `diagnostics.helm_extraction_mode`, and delete the `WAYBILL_HELM_RENDER` read
- [x] T017 [US1] Update the list tests in `PDB/mod.rs` (`the_builtin_list_is_in_the_old_finalize_order`, `pinned_positions_are_exactly_the_builtin_catalogers` with the three as unpinned) and `CAT/facts.rs`'s declared-facts test; add a `PDB/mod.rs` unit test that the merged resolve summary of a tree with a Pex and a JVM lockfile has the pants part first
- [x] T018 [US1] Run `cargo clippy --workspace --all-targets`, `./scripts/check-walker-audit.sh`, the `scan_fs::` unit tests and `--test last_four_readers`; every baseline identical

**Checkpoint**: the three readers are behind the interface and no document changed.

## Phase 4: User Story 2 - A Helm chart that cannot be read is in the document (P1)

**Goal**: a chart-reading error is a recorded failure.

**Independent test**: an unparsable `Chart.yaml` gives the predicted document in three formats.

- [x] T019 [US2] In `PDB/helm.rs` return `CatalogError::recoverable(Reason::UnreadableInput, …)` for each chart-reading error T004 found reaching the caller, with `.at(<path>)`: the variant's path when it is under the scan root, and for an error inside an extracted subchart the subchart tarball's path under the root; leave every render failure as it is
- [x] T020 [US2] In `T` add one test per prediction of T009 asserting every predicted field in the three formats (C255 parsed, completeness and reason, the root, no maven or go_binary record), a readable chart recording nothing, a tree with no `Chart.yaml` recording nothing, a failed render recording nothing and keeping its warning and `unrendered`; save the `*-after` baselines; record any mismatch in `M/predictions.md` before changing the prediction or the code
- [x] T021 [US2] Add `helm` to the readers the C255 row of `docs/reference/sbom-format-mapping.md` lists under `unreadable-input`

**Checkpoint**: #1865's case is in the document.

## Phase 5: User Story 3 - The central function calls no reader (P2)

**Goal**: the stub is gone, no reader is called by name, and what is left is listed.

**Independent test**: the reachability test with its control; the committed list.

- [x] T022 [US3] Delete `PDB/rpmdb_bdb.rs`, its `mod` line and its call in `read_all_with`; remove `include_legacy_rpmdb` from `CatalogContext` (`CAT/mod.rs`) and the matching parameter of `scan_fs::scan_path`, updating every caller T006 listed
- [x] T023 [US3] Extend `waybill-cli/tests/cataloger_reachability.rs`: the migrated list (40 names); call paths `yocto::manifest::read(`, `pants::read_with_summary(`, `pants::read(`, `helm::read(`, `rpmdb_bdb::read(`; a control built from the base commit's four lines in `PDB/mod.rs`; a test that no file under `PDB/helm.rs` names `WAYBILL_HELM_` in an `env::var` call, with a control that finds both names in `CAT/context.rs`; a test that `rpmdb_bdb` is named nowhere under `waybill-cli/src`
- [x] T024 [US3] Write `M/read-all-steps.md` (FR-005) from `read_all_with` as it now stands: each remaining step in order, with its line, classed as reading `os-release`, running the dispatcher, taking entries, copying a fact to a diagnostics field, a pass across readers' entries, or building the result; state the count of direct reader calls (4 at the base commit, 0 now) and how the count was taken

**Checkpoint**: #1484's starting point is committed.

## Phase 6: User Story 4 - The Berkeley DB flag says what it does (P3)

**Goal**: the help text is true and the flag warns.

**Independent test**: `--help`; a scan with the flag.

- [x] T025 [US4] In `waybill-cli/src/main.rs` rewrite the flag's help: it currently has no effect; a Berkeley DB rpm database (`/var/lib/rpm/Packages`) is not read and is recorded in the document as a known gap. In `waybill-cli/src/cli/scan_cmd.rs` log one WARN with the same statement when the flag or `WAYBILL_INCLUDE_LEGACY_RPMDB` is set, and do not pass the value on (`sbom_cmd.rs` included)
- [x] T026 [US4] In `T`: `--help` output contains the new statement and not "Enable reading"; a scan with `--include-legacy-rpmdb`, and one with the variable, exits 0, logs the warning once, and writes the same three documents as the same scan without it; a command that does not scan (`sbom edit`) given the flag logs no such warning; a Berkeley-DB-only tree with the flag still carries spec 1696's `unsupported-database-format` record
- [x] T027 [US4] Update the flag's entry wherever the docs describe it (`grep -rn 'include-legacy-rpmdb' docs README.md`) to the same statement

## Phase 7: Polish and verification

- [x] T028 Write `M/mutate.py` (as spec 1696's) and run mutations on: each of the three catalogers returning no entries; the pants part not returned; the pants cataloger listed after `PantsJvmCataloger`; the Helm extraction-mode fact not returned; `read_all` not copying it; the render setting ignored (always off, always on); the timeout ignored; each chart-reading error swallowed; the record's file dropped; a failed render returned as an error; the flag's warning removed; entries of each of the three taken at another place. Record results in `M/mutations.md`; a survivor gets a test or a written reason
- [x] T029 [P] Docs: `docs/architecture/scanning.md` (no reader is called directly; Helm's options and error; the flag), `CHANGELOG.md` (`### Fixed` for the Helm record and the flag's help, `### Changed` for the move), one `CLAUDE.md` line by hand
- [x] T030 Confirm `git diff 18f4e022 -- Cargo.lock Cargo.toml waybill-cli/Cargo.toml` is empty (FR-017); run `cargo clippy --workspace --all-targets`, `./scripts/check-walker-audit.sh`, then the gate (`quickstart.md`); read `target/gate/prepr.log` for the pass line and the nextest summary; a golden that fails and was not named in T008 is recorded in `M/predictions.md` before it is regenerated
- [x] T031 Privacy-grep every added line and file name; commit; push; open the PR (Refs #1483, #1865, #1863; AI-drafting line; no @-mentions)
- [ ] T032 Dispatch `public-corpus.yml` on the branch with `regen_goldens=true`, confirm `Scanned commit:` is the branch head, `cmp` all 87 goldens against the committed ones, and post the result on the PR
- [ ] T033 Check every CI lane's conclusion and `git merge-base --is-ancestor origin/main origin/1697-last-four-readers`; tick every task whose claim was verified and list differences from the task text at the end of this file

## Dependencies

- Phase 2 blocks everything; T003 to T009 precede T010.
- US1: T012 before T013, T014, T016; T015 before T016; T013, T014 and T016 are sequential (all edit `PDB/mod.rs` and `CAT/builtin.rs`).
- US2 needs US1 (T016 leaves the error swallowed for T019 to replace).
- US3 needs US1; T024 is written after T022 and T025, from the code as it then stands.
- US4 is independent of US2; T025 follows T022 (the value's path is removed there).
- Phase 7 last; T032 after T031.

## Parallel opportunities

T003, T004 and T006 can be written together (measurement documents, read-only on source). T021, T027 and T029 are documentation and independent of the code tasks around them.

## Implementation strategy

MVP is phases 1 to 3: the three readers behind the interface with no document changed. US2 is the one deliberate document change and is predicted in phase 2. US3 and US4 finish the removal. One PR at the end, after one gate run.

## As done (differences from the task text)

- **T004**: only two error kinds reach the caller, both about the root `Chart.yaml`. A lock file or packaged subchart that cannot be read is handled inside the reader. So the question of which file to name for a subchart (T009, T019) did not arise; the cataloger still maps every variant's path, and the dispatcher drops one outside the root.
- **T007**: the Yocto and pants trees are copies of fixtures already in this repository. The baselines mask the temporary directory a packaged subchart is unpacked into, which is in the document at the base commit (found; `measurements/readers.md`).
- **T013, T014, T016, T019, T022, T025**: done in two edits and compared after each, not task by task.
- **T015**: the timeout's five unit tests became one table test in `catalog/context.rs`, with the same five values and two more.
- **T016**: `helm::read` returns `Option<(entries, mode)>` and its typed error, so the cataloger can name the file.
- **T017**: the merged-summary check is the `pants-pex-and-jvm` baseline and `the_last_readers_entries_keep_their_places`; no separate unit test of part order was added, because the merge does not depend on it (`measurements/pants-merge.md`).
- **T023**: the migrated list has 40 entries of 39 module names (`yocto` holds two catalogers).
- **T027**: six documentation passages said the flag enables a reader; all were corrected (`docs/ecosystems.md`, `docs/user-guide/cli-reference.md` twice, `docs/user-guide/configuration.md` twice, `README.md`, `docs/architecture/scanning.md`).
