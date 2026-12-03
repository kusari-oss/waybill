# Tasks: Archives inside a scanned tree are reported, and tar members are scanned

**Input**: `specs/1683-nested-archives/`: spec, plan, research R1–R9, data-model, `contracts/archives.md`, quickstart.
**Tests**: requested by the spec (synthetic fixtures, `assert_parity`, mutations, SDK and wheel re-measure, corpus dispatch).

Paths are relative to the repository root. `[P]` means a different file with no dependency on an unfinished task.

## Phase 1: Setup (measurement record)

- [X] T001 Record FR-001 in `specs/1683-nested-archives/measurements/census.md`:
  - the step summaries of `census-containers` run 47144434036 (both jobs): inputs table, census tables, extraction table, scan times, join tables;
  - the date and every input and output sha256 from research.md "Inputs".

  Check that `measurements/containers.py` and `measurements/containers_join.py` are byte-identical to the fixture repository's `census/` copies at `2509251`, with `cmp`.
- [X] T002 [P] Add `specs/1683-nested-archives/measurements/corpus/README.md`:
  - how each `corpus/<target>.json` was produced (the probe over each target's tree at its pinned commit; `postgres:16` at its digest via `docker export`);
  - the ownership split for postgres16 (453 dpkg-owned gzip files, 1 unowned xz);
  - R2's prediction table, verbatim.

  Name targets by corpus target name only, never by repository URL.

## Phase 2: Foundational (blocks every story)

- [X] T003 Create `waybill-cli/src/scan_fs/archive/mod.rs` and register it in `waybill-cli/src/scan_fs/mod.rs`. Define these types per data-model.md:
  - `ArchiveCandidate { path, rel, kind, size }`;
  - `NotOpened { path, reason, format, compression }`;
  - `NotOpenedReason`: a closed enum with `as_str()` returning the five wire strings and `ALL`;
  - `Budget { max_bytes, max_members, max_depth }` with `Default` = 8 GiB, 65,536 and 3, and a doc comment citing research R4/R5.
- [X] T004 Create `waybill-cli/src/scan_fs/archive/detect.rs`. Add:
  - `ArchiveKind { Tar, Zip, SevenZip, Compressed(Compression) }` and `Compression { Gzip, Xz, Zstd, Bzip2, Lz4, Lzip }`;
  - `fn kind(head: &[u8]) -> Option<ArchiveKind>`: magic only; `ar` returns `None`; tar is `ustar` at 257;
  - `fn is_ar(head)`;
  - `fn gzip_holds_tar(path) -> Result<bool, io::Error>`: decode up to 512 bytes with `flate2::read::GzDecoder` and check offset 257.

  A gzip that is not a tar is not a candidate (spec Edge Cases). Any other `Compressed` kind is a candidate as a stream (R3).
- [X] T005 [P] Unit tests in `waybill-cli/src/scan_fs/archive/detect.rs` (`#[cfg(test)]` with `#[cfg_attr(test, allow(clippy::unwrap_used))]`), on hand-built bytes:
  - each magic;
  - ustar, GNU and pax headers;
  - `!<arch>` and `!<thin>` give `None`;
  - a 3-byte file;
  - a gzip of a tar → candidate; a gzip of text → not; a truncated gzip → `Err`.
- [X] T006 [P] Add `BinaryRole::Archive` in `waybill-common/src/resolution.rs`, with a doc comment naming spec 1683. Map it:
  - in the CycloneDX builder: `type: file`;
  - in `waybill-cli/src/generate/spdx/packages.rs`: `primaryPackagePurpose: ARCHIVE` (the existing `Archive` variant at line 159);
  - in the SPDX 3 package emitter: `software_primaryPurpose: archive`.

  Make every `match` on `BinaryRole` exhaustive; `cargo build --all-targets` must name each one.
- [X] T007 Extend `waybill-cli/src/scan_fs/binary/discover.rs`:
  - `Discovered` gains `archives: Vec<ArchiveCandidate>`, filled in the same `safe_walk` callback after the claimed-path, in-root-link and test-input checks;
  - `is_supported_binary` reads 1 KiB instead of 24 bytes and returns which it found (binary or `ArchiveKind`);
  - a test-input archive is pushed to a new `skipped_archives` count, never to `TestInputs.skipped`, so C223 is unchanged (research R2);
  - a file the Helm reader opens (`charts/*.tgz`: export the predicate from `package_db/helm.rs:623` as `pub(crate) fn is_chart_archive`) or the ipk reader opens (`ipk_file::is_ipk_candidate`, made `pub(crate)`) is not a candidate (R2a).

  `rel` is the root-relative, `/`-separated path.
- [X] T008 Thread the candidates out:
  - `binary::read` in `waybill-cli/src/scan_fs/binary/mod.rs` returns them;
  - `ScanResult` in `waybill-cli/src/scan_fs/mod.rs` gains `pub archives: ArchiveFindings { candidates, not_opened: Vec<NotOpened>, counters }`;
  - the destructuring at `waybill-cli/src/cli/scan_cmd.rs:3969` binds it.

  A tree with no archive gives an empty value and changes nothing else.

**Checkpoint**: the workspace builds; `cargo nextest run` is green with every document unchanged.

## Phase 3: User Story 1 - An archive the scan did not open is visible, with the reason (P1) 🎯 MVP

**Goal:** every candidate is a file component with its hash. Each one not descended into is in C252 with its reason, and the coverage cap applies.

**Independent Test:** quickstart fixtures `unsupported`, `zip`, `over-budget` (budget 0), `single-gz`, `none`. In all three formats: the archive component, C252 and the capped `compositions`.

### Tests for User Story 1

- [X] T009 [P] [US1] Create `waybill-cli/tests/common/archives.rs`, registered in `tests/common/mod.rs`. Builders (`tar` + `flate2`, `waybill-fixture-*` names, in a `TempDir`):
  - `plain_tar`, `gzip_tar`;
  - `xz_stream`: an xz header followed by bytes; the content does not matter, only the magic;
  - `zip_file` (the `zip` crate, already a dependency);
  - `single_gz`;
  - `nested(depth)`;
  - `escape_tar`;
  - `truncated_tar`.

  The ELF member comes from `tests/common/installed_lib.rs`'s existing ELF builder.
- [X] T010 [US1] Create `waybill-cli/tests/archives.rs` with US1's tests, each in all three formats through `assert_parity`:
  - `unsupported_compression_is_reported`: a component `pkg:generic/<name>?file-sha256=…`, CycloneDX `type: file` + C10 `archive`, SPDX 2.3 `ARCHIVE`, SPDX 3 `archive`; C252 `[{"compression":"xz","format":"stream","path":…,"reason":"unsupported-compression"}]`;
  - `zip_is_not_supported_format`;
  - `over_budget_is_reported`: `--archive-max-bytes 0` on `plain_tar`, giving `over-budget` and no member component;
  - `single_gzip_is_not_reported`;
  - `no_archive_no_change`: `none` has no C252, no component with role `Archive` and no `!/` path. Byte identity with `main` is covered by the existing suite's committed expectations and by T038's corpus prediction (75 of 84 golden files unchanged);
  - `coverage_is_capped`: a tree with a lockfile ecosystem that is `complete` without the archive becomes `incomplete` with it, and the E1 annotation drops it;
  - `os_owned_archive_is_excluded` (spec Edge Cases): a synthetic dpkg database (`var/lib/dpkg/status` plus `var/lib/dpkg/info/waybill-fixture.list`, following the existing dpkg fixtures in `waybill-cli/tests/`) owns a `.tar` and an `.xz` stream; neither is a component or in C252;
  - `handled_archives_are_not_double_reported` (spec Edge Cases, research R2a): a Helm chart's `charts/waybill-fixture-0.1.0.tgz`, an old-format gzip-tar `.ipk`, and a `.jar` the Maven reader claims; none gets an archive component or a C252 entry, and each reader's own output is unchanged.

### Implementation for User Story 1

- [X] T011 [US1] In `waybill-cli/src/scan_fs/binary/entry.rs`, add `make_archive_component(path, rel) -> ResolvedComponent`:
  - built like `make_file_level_component_hashed`: purl `pkg:generic/<encoded name>?file-sha256=<hex>`, no version;
  - `binary_role: Some(Archive)`, `binary_class: Some("archive")`, `sbom_tier: analyzed`, `source_file_paths: [rel]`.

  `scan_path` (`scan_fs/mod.rs`, after `binary::read`) pushes one per candidate into `db_entries`/components.
- [X] T012 [US1] Add `"archive"` to the C10 value set wherever C10 values are enumerated: the CycloneDX builder's debug-assert set in `waybill-cli/src/generate/cyclonedx/builder.rs`, and the C10 row text.
- [X] T013 [US1] Add the reporting pass to `waybill-cli/src/scan_fs/archive/mod.rs`: `fn classify(candidates, budget) -> (Vec<ArchiveCandidate> to open, Vec<NotOpened>)`.
  - `Zip`/`SevenZip` → `not-supported-format`;
  - a non-gzip `Compressed` → `unsupported-compression`, `format: stream`;
  - a tar (plain, or gzip holding a tar) → to open, unless `budget.max_bytes == 0` or its on-disk size alone exceeds `max_bytes` → `over-budget`;
  - a gzip whose peek errors → `unreadable`.

  The result is sorted by `path`.

  Until US2 lands, the "to open" list is reported `over-budget` so that nothing is silent. US2 replaces that.

  *Done:* US2's extraction landed in the same pass, so the interim was never needed. `descend` classifies and opens in one place.
- [X] T014 [US1] Add the CLI flags `--archive-max-bytes`, `--archive-max-members` and `--archive-max-depth` in `waybill-cli/src/cli/scan_cmd.rs`:
  - clap `Args` derive, defaults from `Budget::default()`;
  - the help text names `0` as "open nothing";
  - build `Budget` and pass it to the archive pass.
- [X] T015 [US1] Emit C252 `waybill:archives-not-opened` (document scope, canonical JSON array per `contracts/archives.md`) only when non-empty:
  - CycloneDX `metadata.properties` in `waybill-cli/src/generate/cyclonedx/metadata.rs`;
  - SPDX 2.3 in `waybill-cli/src/generate/spdx/annotations.rs`;
  - SPDX 3 in `waybill-cli/src/generate/spdx/v3_annotations.rs`.

  Thread it through `waybill-cli/src/generate/mod.rs` as C228 (`bundled_source_trees`) is threaded.
- [X] T016 [US1] Catalog rows and extractors, in the same change:
  - `docs/reference/sbom-format-mapping.md`: A13 gains `Archive` (`file` / `ARCHIVE` / `archive`); C10 gains `archive`; new row C252 (document scope, `SymmetricEqual`, justification from research R6);
  - `waybill-cli/src/parity/extractors/{cdx,spdx2,spdx3,mod}.rs`: C252 extractors; A13's extractors read CycloneDX `file` + C10 `archive` as the archive role.

  Run the lib-target catalog gate.
- [X] T017 [US1] The coverage cap in `waybill-cli/src/generate/cyclonedx/compositions.rs::coverage`:
  - a new parameter `opaque: bool` (C252 non-empty);
  - when set, an ecosystem whose `assemblies` would be `Complete` becomes `Incomplete`; `dependencies_complete` is unchanged;
  - update every caller (CycloneDX builder, SPDX E1 sites, SPDX 3 dependency-claims) to pass it;
  - a unit test for both values.
- [X] T018 [US1] In `waybill-cli/src/generate/orphan_reason.rs`, add `OrphanReasonCode::UnownedArchive` (`"unowned-archive"`), with its `OrphanReasonCounts` field and tally. Choose it in the binary branch when `binary_role == Some(Archive)` and not every path is under a test-data directory (research R9). Update the orphan-reason doc row that lists the codes.
- [X] T019 [US1] Run T010's tests; all pass. Run the whole workspace suite and confirm every pre-existing document test is unchanged.

**Checkpoint**: US1 is usable on its own: archives are visible and reported, and nothing is opened.

## Phase 4: User Story 2 - Content inside a tar archive is inventoried as if it were extracted (P1)

**Goal:** tars within the budget are extracted to scratch and scanned by `scan_path`. Their components merge with `<archive>!/<member>` paths.

**Independent Test:** quickstart fixtures `plain`, `gzip`, `beside` and `extracted`.

### Tests for User Story 2

- [X] T020 [P] [US2] Add to `waybill-cli/tests/archives.rs`, all three formats through `assert_parity`:
  - `members_carry_occurrence_paths`: `plain` gives the ELF library, the pkg-config record and the CMake record, each with `waybill-fixture-devel.tar!/lib/...` in C18 and in CycloneDX `evidence.occurrences`;
  - `gzip_tar_matches_plain`: only the archive component's name and hash differ;
  - `extracted_beside_is_one_component`: each file lists both paths;
  - `opened_archive_is_still_a_component`: present, and not in C252;
  - `identical_members_in_two_archives` (spec Edge Cases): two tars holding the same ELF member give one component listing both `<archive>!/<member>` paths;
  - `members_equal_extracted_scan` (SC-002): the component set of `plain`, with `waybill-fixture-devel.tar!/` stripped from every path, equals the set from scanning `extracted`, apart from the archive component.

### Implementation for User Story 2

- [X] T021 [US2] Create `waybill-cli/src/scan_fs/archive/extract.rs`: `fn extract(archive: &Path, kind, dst: &Path, remaining: &mut Budget) -> Result<ExtractReport, ExtractError>`, per research R7.
  - iterate `tar::Archive::entries()` (through `GzDecoder` for gzip);
  - validate each name: relative, no `..`, no root or prefix;
  - regular files: `create_new` and a copy through a counter that fails with `OverBudget` past `remaining.max_bytes` or `remaining.max_members`;
  - directories: `create_dir_all`;
  - links: recorded, then created after the last entry only if the lexically resolved target stays under `dst`;
  - devices and FIFOs: counted;
  - on Windows, links are counted and not created.

  `ExtractReport` holds the counts and `bytes`. A mid-stream error returns `Truncated { report }`, keeping what was written.
- [X] T022 [US2] Create `waybill-cli/src/scan_fs/archive/merge.rs`.
  - **Path rewriting:**
    - `prefix_rel(rel_prefix, &str)` gives `<rel>!/<r>`;
    - `prefix_abs(root, rel_prefix, scratch, &Path)` gives `<root>/<rel>!/<…>`.
  - **`fn merge(parent: &mut ScanResult, child: ScanResult, rel_prefix, root, scratch)`:** destructure `child` exhaustively (no `..`), so a new field fails to compile. Apply research R8's table field by field.
  - **Every component path field is rewritten:**
    - `evidence.source_file_paths`;
    - `occurrences`;
    - the spec 1681 alias paths;
    - any `extra_annotations` key that carries paths: grep `extra_source_paths` and `source-files` writers to list them.
  - **Count-object summaries:** a `sum_counts(a: &str, b: &str) -> String` adds numeric leaves of two JSON objects with the same key set. It falls back to keeping the parent's value and bumping `summaries_not_merged` when the shapes differ.
- [X] T023 [US2] For each count-object field R8 lists, check its wire shape in the producing code (`installed_lib::resolve::Coverage::wire`, the cmake coverage writers, `git_submodule` `wire`, `binary::owned`, C228's JSON, `declared_downloads`). Record the verdict in `specs/1683-nested-archives/research.md` R8 under a "Verified" line. Move any field that is not purely counts to "parent only".
- [X] T024 [US2] Unit tests in `merge.rs` for each R8 rule (append with rewrite, union, sum, count-sum, parent-only), and for the shape-mismatch fallback.
- [X] T025 [US2] Add `pub fn descend(result: &mut ScanResult, root: &Path, budget: &Budget, rescan: &dyn Fn(&Path) -> Result<ScanResult, ScanError>)` in `waybill-cli/src/scan_fs/archive/mod.rs`:
  - create one `TempDir` per call;
  - for each to-open candidate in `rel` order: extract into `<scratch>/<n>`, call `rescan(<scratch>/<n>)`, recurse into the child's own candidates with `depth + 1` and the same shared `remaining` budget, `merge`, then remove `<scratch>/<n>`;
  - an `OverBudget` extraction removes its directory, gives back its bytes and members, and adds `over-budget`;
  - a `Truncated` extraction is scanned as is and adds `unreadable`.

  Replace T013's interim "to open → over-budget".
- [X] T026 [US2] Call `archive::descend` in `waybill-cli/src/cli/scan_cmd.rs` right after `scan_path` returns (≈ line 4030) and before the dedup at ≈ line 4207:
  - `rescan` is a closure calling `scan_fs::scan_path` with the same arguments except `scan_target_name: None` and an empty `ExclusionSet` (R8);
  - the merged `ScanResult` is then destructured as today.

  Move the destructuring below the call if needed.
- [X] T027 [US2] Add the FR-014 INFO line in `waybill::archive` at the end of `descend`:
  - `seen`, `opened`;
  - `not_opened` per reason;
  - `members_scanned`, `bytes_read`;
  - `unsafe_name`, `special`, `link_outside`, `test_input_skipped`, `summaries_not_merged`.

  Emit it only when `seen + test_input_skipped > 0`.
- [X] T028 [US2] Run T020's tests; all pass. Then run the whole suite.

**Checkpoint**: US1 and US2 together. The motivating case works on synthetic input.

## Phase 5: User Story 3 - Nesting and hostile archives are bounded (P2)

**Goal:** depth limit, scan-wide budget accounting, path-escape refusal, link containment, scratch removal and truncation handling, all deterministic.

**Independent Test:** quickstart fixtures `nested`, `over-budget` (second archive), `escape` and `truncated`, plus the `TMPDIR` emptiness check.

- [X] T029 [P] [US3] Add to `waybill-cli/tests/archives.rs`:
  - `nesting_beyond_limit_is_reported`: depth `max_depth + 1`; the innermost path `a.tar!/b.tar!/c.tar!/d.tar` is `nesting-depth`, and the levels above are scanned;
  - `budget_is_scan_wide`: two tars, each under the budget and together over it; the second in path order is `over-budget` with no members, and the first is opened;
  - `escaping_members_are_not_written`: nothing appears outside the per-test `TMPDIR`, and no component has a path from an escaping name. The counts (`unsafe_name 2`, `link_outside 1`) are asserted on `ExtractReport` in T031, not by capturing logs, which would need a new dev-dependency;
  - `truncated_tar_keeps_earlier_members`: members before the cut are components, and the archive is `unreadable`;
  - `scratch_is_removed`: the per-test `TMPDIR` is empty after the scan, including after a scan that hit `unreadable`;
  - `output_is_deterministic` (SC-004): three scans of `plain` and of a tar with the same members in reverse order give identical documents, with the serial number and timestamps masked.
- [X] T030 [US3] Implement the depth check in `descend` (`depth > budget.max_depth` → `nesting-depth`, not extracted) and the scan-wide `remaining` accounting in `waybill-cli/src/scan_fs/archive/mod.rs`. Fix whatever T029 finds in `extract.rs`.
- [X] T031 [US3] Unit tests in `waybill-cli/src/scan_fs/archive/extract.rs` for:
  - name validation: `../x`, `/etc/x`, `a/../../x`, `C:\x` on Windows, an empty name;
  - link-target resolution: in-tree relative, in-tree via `..`, out-of-tree, absolute;
  - the budget counter at the exact boundary (equal is allowed; one more byte or member is over);
  - `ExtractReport` counts on `escape_tar` (from T009): `unsafe_name == 2`, `link_outside == 1`, and nothing written outside `dst`.
- [X] T032 [US3] Run T029 and T031; all pass.

**Checkpoint**: all three stories are complete.

## Phase 6: Polish and cross-cutting

- [X] T033 Mutations (SC-006, quickstart table). Copy each file aside, apply one mutation, run the named test, restore with `cp`, and check with `cmp`. Never use `git checkout`. Record each mutation, the test that failed, and its output line in `specs/1683-nested-archives/measurements/mutations.md`.
- [X] T034 [P] Write `docs/reference/archives.md`:
  - what is opened and what is reported;
  - the five reasons;
  - the three flags, with `--archive-max-bytes 0`;
  - the occurrence-path form;
  - the coverage cap;
  - the known limit (links across the archive boundary, R8);
  - the test-input rule.

  Link it from `docs/reference/sbom-format-mapping.md` C252 and from the docs index.
- [X] T035 [P] Add a `CHANGELOG.md` entry under the unreleased section. Add a "Recent Changes" line for 1683 to `CLAUDE.md` by hand, not with the agent-context script, which truncates the file.
- [X] T036 Run the gate: `./scripts/gate.sh --expect '>>> all pre-PR checks passed\.' --expect '^ +Summary \[ *[0-9.]+s\] [1-9][0-9]* tests? run: [1-9][0-9]* passed( \([0-9]+ slow\))?(, [0-9]+ skipped)?$' prepr -- ./scripts/pre-pr.sh`. Read the log's `GATE_RESULT=` and the Summary line.
- [X] T037 In the fixture repository's `census-containers.yml`, add a step after extraction: scan the extracted largest archive's tree as a directory with the waybill under test, three times, recording times. This gives R4's SC-005 baseline in the same run. Commit with the `Assisted-by` trailer, then dispatch:
  - `census-containers` with `base_ref` set to the pushed branch and `devel_sha256=05ae5a21df8909c37e692dd74477ce58b083a740be8b3d857b43ab0808ef4a1a`;
  - `measure-full` with `waybill_ref` set to the branch.

  Record in `measurements/after.md`:
  - **SC-001:** the tar opened; C252 empty on the wheel.
  - **SC-002:** the wheel's member components equal the extracted-directory scan's.
  - **SC-003:** the SDK's components are unchanged; diff against `measure-full`'s `base`.
  - **SC-005:** the three terms of R4's bound (medians and the directory scan's spread), and whether the wheel's median scan time is within it.
- [X] T038 Regenerate the corpus goldens only through the `public-corpus.yml` dispatch at the branch head, and verify the log's `scanned commit:`. Diff with masking and sorting, per the memory note on golden churn. Confirm 0 mismatches against R2's prediction (`hpack-ogmios` ×2 and `image-postgres16` change; the other 75 files are byte-identical). Commit the regenerated goldens.
- [X] T039 Privacy check on every new or changed file in the branch and in the fixture-repository commits. Grep, counting with `grep -c`, for the private-repository pattern list held outside the repository, and for tool names. Expect 0, apart from known pre-existing hits. Never write the pattern list into a file.
- [X] T040 Close out:
  - verify every task's claim against the code, not only its checkbox;
  - tick `specs/1683-nested-archives/checklists/requirements.md`;
  - open the PR (body ends with the attribution line; `Refs #1530, #1543`).

## Dependencies & Execution Order

- **Setup (T001–T002):** no dependencies.
- **Foundational (T003–T008):** blocks every story. T005 and T006 can run beside T004.
- **US1 (T009–T019):** after Foundational. T009 runs in parallel with T011–T014.
- **US2 (T020–T028):** after US1, because it replaces T013's interim rule and reuses C252. T021, T022 and T024 can run in parallel; T025 needs T021 and T022; T026 needs T025.
- **US3 (T029–T032):** after US2.
- **Polish (T033–T040):** after US3. T034 and T035 run in parallel. T037 and T038 need T036 green and the branch pushed.

### Parallel examples

- **US1:** T009 (fixtures) beside T011 (`entry.rs`) and T014 (`scan_cmd.rs` flags).
- **US2:** T021 (`extract.rs`) beside T022 (`merge.rs`) and T024 (merge tests).
- **US3:** T029 (integration tests) beside T031 (extract unit tests).

## Implementation Strategy

- **MVP = US1:** every archive is visible and the document says what was not opened, with no extraction code at all. It is shippable alone, but this spec is one PR (spec Assumptions).
- **Then US2** fills the gap #1530 found, and **US3** bounds it.
- **Last,** the CI re-measures and the corpus dispatch confirm R2's predictions before the PR is opened.
