# Tasks: The file tier and the archive descent run through the cataloger interface

**Input**: `specs/1700-file-tier-archive-catalogers/` (spec, plan, research, data-model, contracts/file-tier-and-descent.md, quickstart)
**Base commit**: `890c212`. Tests are requested by the spec: baselines, controls, mutations and timing.

**Rules for every task:**

- Fixture names are `waybill-fixture-*`.
- No host path goes in a committed file.
- Never pipe a check through `head`.
- Run Python as `python3 -I -B`.
- Revert a mutation with `cp` and confirm with `cmp`.
- Zero tests run is an error.
- Never combine a nextest name filter with `--test`.
- A single run is not a measurement.

## Phase 1: Setup

- [X] T001 Record the environment (commit, toolchain, OS, nextest version) in `specs/1700-file-tier-archive-catalogers/measurements/environment.md`.
- [X] T002 Build the base-commit binaries: debug for baselines, release for timing. Keep the release one as `target/release/waybill-base-1700` and note it in `measurements/environment.md`.

## Phase 2: Foundational — measure and save baselines at the base commit (blocks every story)

No source file under `waybill-cli/src` changes in this phase.

- [X] T003 FR-001: write `measurements/inputs-outputs.md`.
  - **File tier:** every value it reads at each of its two sites in `waybill-cli/src/cli/scan_cmd.rs` and where each comes from: flags, the components in hand, the skipped test inputs, `--image`, the exclusion set.
  - **Descent:** every value `archive::descend` and the rescan closure read, including the 13 `scan_path` arguments, with the two member differences marked.
  - **Outputs:** every output of each part and every document row it feeds (C91, C93 to C97, C156, C168, C223 as an input, C252), traced from `ScanArtifacts` to the emitters.
  - **Environment:** every environment variable read inside `scan_fs/file_tier/` and `scan_fs/archive/`.
  - **Callers:** whether `repo report` or `--split` reaches either part.
- [X] T004 FR-002: write `measurements/site-differences.md`. For each of research R1's differences D1 to D6, and any other found by diffing the two sites line by line, give either a tree on which it changes a document or the reason no tree can.
  - Pin D6 by measurement: on a tar whose member holds a file a reader claims, count what the member's file tier de-duplicates against, and what it would report against the scan's post-pass set.
  - **Stop and report before any code if D6 does not hold, or if D1, D2 or D5 can change a document.**
- [X] T005 FR-003: write `measurements/losses.md`. Predict each loss path in writing first, then check it:
  - no scratch directory (point `TMPDIR` at a non-writable directory; if that cannot be made to fail, say so and fall back to a unit test of `descend` with no scratch);
  - an extraction that fails;
  - a member rescan that returns an error;
  - an unreadable scan root under each file-inventory mode;
  - an unreadable file inside the tree;
  - `--exclude-path` naming the root;
  - `--file-inventory=off`;
  - a zero archive budget;
  - the depth limit;
  - `--no-binary-scan=all` with a tar;
  - `--no-package-db` with a tar.
  
  For each, give the tree and what the document and log say today. State whether any whole loss exists that the document does not record.
- [X] T006 FR-004: write `measurements/resolved-sets.md`. For each site, list which components the file tier de-duplicates against: the statement it runs after, the passes before it, and the components and accounted paths on one tree with a tar. Confirm or refute research R2's decision. **Stop and report if it is refuted.**
- [X] T007 Search `waybill-cli/tests/fixtures` (format goldens, `public_corpus/`, per-spec baselines) for documents holding file-tier components (C91 `file`) or C252, and list them with counts in `measurements/baseline.md`. Search spec 1683's and milestone 133's tests for a reusable tree of each kind in research R8.
- [X] T008 Write the tree and tar builders and the scan helper in `waybill-cli/tests/file_tier_archive_catalogers.rs`.
  - **The helper captures:** three formats, WARN lines as a sorted set, and the exit status.
  - **Run conditions:** `--offline`, a temporary `HOME`, a fixed timestamp, the placeholder version, and a named root.
  - **Masks:** the scan root and the archive scratch directory.
  - **Saving:** an update switch saves to `waybill-cli/tests/fixtures/file_tier_archive_catalogers/`.
- [X] T009 Write the trees (research R8) in `waybill-cli/tests/file_tier_archive_catalogers.rs`:
  - `inventory-off`, `inventory-orphan`, `inventory-full`, `inventory-source-tree`, `inventory-source-tree-restricted`;
  - `tar-members` and `tar-members-orphan`, each holding a manifest, a binary, an unclaimed file, and a file a reader claims;
  - `tar-over-bytes`, `tar-over-members`, `tar-nested-too-deep`, `tar-budget-zero`;
  - `root-excluded-orphan`;
  - `test-inputs-orphan` and `test-inputs-full`;
  - `rootfs-orphan`: an `--image` scan of a `docker save` tarball built with the pattern of `tests/scan_image.rs::build_synthetic_image` (as `tests/binary_test_inputs.rs` does), whose layer holds a `build/` directory with an unclaimed file. This is the only setting with `skip_build_dirs` false;
  - `no-binary-scan-all-tar` and `no-package-db-tar`;
  - `no-scratch`, if T005 found a way to reach it.
  
  Also save `repo report` output on `tar-members`, and the error text and exit status of an invalid flag pair (`--file-inventory-source-shapes` with `orphan`).
- [X] T010 FR-006: save the baselines at the base commit, then re-run without the update switch. Write `measurements/baseline.md`: the trees, the masks, and what each tree shows. Confirm three scans give identical output and the three formats hold the same packages and files.
- [X] T011 FR-005, research R8: write `measurements/timing.sh`. It alternates five runs each on two trees: the largest cached corpus checkout under `--file-inventory=full` (chosen by counting files), and a synthetic tree it writes with one tar of many members, under `orphan`. Run it base against base to get the run-to-run spread, and record the minimum, median and maximum in `measurements/timing.md`.
- [X] T012 Write `measurements/predictions.md` before any code.
  - **Byte-identical:** every baseline document and every committed golden.
  - **Changed:**
    - one more INFO line per opened archive with a file inventory (D4), not in the warning sets;
    - the invalid flag pair fails before the scan, with the same message and status, and no WARN lines from a scan before it (D5).
  - **Any whole loss T005 found,** with its predicted document.
- [X] T013 Commit phase 2 (baselines, measurements, predictions) with no source change.

**Checkpoint**: D6 holds, every number is measured, and every change is predicted.

## Phase 3: User Story 1 — a scan gives the document it gave before (P1)

**Goal**: both parts run behind the interface, and every document is unchanged.
**Independent test**: every baseline is byte-identical.

- [X] T014 [US1] Add `Phase { Tree, Resolved }` and `Cataloger::phase()` (default `Tree`) in `waybill-cli/src/scan_fs/catalog/mod.rs`. Add `ResolvedSet { components, accounted }` with `ResolvedSet::EMPTY`, and the context fields `resolved` and `file_tier`. Update every place a context is built: `scan_fs/mod.rs`, `report/mod.rs`, the `package_db/mod.rs` tests and the `catalog/dispatch.rs` tests.
- [X] T015 [US1] Add `CatalogContext::for_resolved_phase(root, exclude_set, file_tier, resolved)` in `waybill-cli/src/scan_fs/catalog/mod.rs`. The tree-phase fields take their defaults. Add a unit test that destructures the context and names each defaulted field.
- [X] T016 [US1] Phase check in `waybill-cli/src/scan_fs/catalog/inputs.rs`: `admit` takes the phase it admits for and rejects a cataloger of the other phase with `registration-failed`. Add unit tests `s1700_*` for both directions.
- [X] T017 [US1] Add `dispatch::run_resolved(catalogers, ctx) -> Result<CatalogOutputs, CatalogError>` in `waybill-cli/src/scan_fs/catalog/dispatch.rs`. It runs `admit` for `Resolved`, builds the registry with no walk, and calls `finalize_all`. Decide, and record in the contract, what an output carrying entries does in this phase. Add unit tests `s1700_*` covering:
  - a synthetic resolved-phase cataloger that sees `ctx.resolved`;
  - one that fails recoverably, which is recorded in C255;
  - one that returns entries, handled as decided;
  - one that returns a component with a main-module marker: the component is dropped and C255 records `undeclared-fact` (research R5);
  - a scan-site failure beside an inferred root: the root stays, and no main module gains `waybill:root-uncontained-losses`. Control: the same failure from a tree-phase cataloger withdraws the root.
- [X] T018 [US1] Add `FileTierOptions` in `waybill-cli/src/scan_fs/file_tier/mod.rs`, built and validated once by a function that `waybill-cli/src/cli/scan_cmd.rs` calls before the scan. It keeps the error text of today's two validation errors byte for byte, with a unit test pinning both.
- [X] T019 [US1] In `waybill-cli/src/scan_fs/file_tier/mod.rs` and `walk_registry/mod.rs`, add `ReaderId::FILE_TIER` (wire id `file`), `FileTierCataloger` and the internal fact `WALKER_STATS`, listed in `catalog/facts.rs` `DECLARED_FACTS`. `finalize` follows research R4 step by step; `walk_file_tier` is not edited.
- [X] T020 [US1] Add `builtin::RESOLVED_CATALOGERS = [&FileTierCataloger]` in `waybill-cli/src/scan_fs/catalog/builtin.rs`, with a unit test that it is not in `BUILTIN_CATALOGERS` or `SCAN_CATALOGERS` and that `admit` for `Resolved` accepts the list.
- [X] T021 [US1] Add `ScanRequest` (named fields for `scan_path`'s 13 arguments, `budget`, `file_tier`) and `ScanRequest::for_member()` in `waybill-cli/src/scan_fs/mod.rs`. Add `scan_fs::scan(&ScanRequest)`, which runs `scan_path` then `archive::descend` with `Rescan` = `scan_member`. Add `scan_member`, which runs `scan_path(for_member())`, then `run_resolved` over the member result, appends the components, takes `WALKER_STATS` and drops it with the D3 comment, and appends failures to the member's `cataloger_failures`. `scan_path`'s signature does not change.
- [X] T022 [US1] In `waybill-cli/src/cli/scan_cmd.rs`:
  - replace the `scan_path` call, the closure and the `descend` call with one `scan_fs::scan` call;
  - replace the file tier at the old point with `run_resolved` over `ResolvedSet { &components, &binary_test_inputs_skipped }`, taking `WALKER_STATS` into `file_inventory_stats` and appending failures to `cataloger_failures`;
  - move `lost_reader_status` after it;
  - delete the second copy of the mode parsing and settings.
- [X] T023 [US1] Run the baselines and every test T007 named. Every document must be byte-identical. Compare each change in logs or error text with its prediction. Record any mismatch in `measurements/predictions.md` before editing anything to fit.
- [X] T024 [US1] FR-014 and FR-010, in `waybill-cli/tests/cataloger_reachability.rs`. Each search has a control built from the base commit's lines:
  - search `scan_cmd.rs` for a call to `walk_file_tier`, `archive::descend` or `scan_fs::scan_path`;
  - search `scan_fs/` outside `archive/` for `descend(`;
  - search `scan_fs/file_tier/` and `scan_fs/archive/` for `env::var` reads beyond those T003 listed. The control is a fixture line with one added read.
- [X] T025 [US1] Tests in `waybill-cli/tests/file_tier_archive_catalogers.rs`:
  - `repo report` on `tar-members` gives the saved output;
  - the invalid flag pair gives the saved message and status;
  - a tar whose member holds a reader-claimed file reports that file in neither the member's file tier nor the scan's (D6 in miniature).
- [X] T026 [US1] FR-016: write `measurements/execute-steps.md`. List every step `scan_cmd::execute` performs between `scan_fs::scan` returning and the documents being written, in order, each classed as a pass, a copy, a resolved-phase run or other. Check each call named by searching for it.

**Checkpoint**: US1 passes alone.

## Phase 4: User Story 2 — the file tier is defined once (P2)

- [X] T027 [US2] In `waybill-cli/tests/cataloger_reachability.rs`, assert that `WalkerConfig {` is built in exactly one non-test place (`file_tier/mod.rs`), and that `build_orphan_exclusion_globs(` and `DedupeIndex::build(` each have one non-test caller. Include a control that counts two of each at the base commit.
- [X] T028 [US2] In `measurements/site-differences.md`, mark each of D1 to D6 with how the one definition carries it: a context value, the caller's choice, or a predicted change. Cite the test that pins each.

## Phase 5: User Story 3 — a lost file tier or descent is in the document (P3)

- [X] T029 [US3] In `waybill-cli/tests/file_tier_archive_catalogers.rs`: `no-scratch` (or the unit test T005 fell back to) lists every tar in C252 as `unreadable` and is byte-identical to its base baseline.
- [X] T030 [US3] For each whole loss T005 found, add the recorded entry, its test and its predicted document. If none was found, state in `measurements/losses.md` the search and its result, and that no document changes.
- [X] T031 [US3] A test that `no-binary-scan-all-tar` and `no-package-db-tar` are byte-identical to their base baselines.

## Phase 6: User Story 4 — the next slice starts from a list (P3)

- [X] T032 [US4] Check `measurements/execute-steps.md` (T026) against the code: every call named exists, and every call in that stretch is named. Add a "What this says for #1484" section, as spec 1699's list has.

## Phase 7: Polish

- [X] T033 Turn every tree into a baseline test, with three scans identical and the three formats holding the same packages and files, in `waybill-cli/tests/file_tier_archive_catalogers.rs`.
- [X] T034 Write the mutations in `measurements/mutate.py` and record the results in `measurements/mutations.md`. Every survivor gets a test or a written reason. Mutations:
  - **Phase and dispatch:** the phase check removed; `run_resolved` returns nothing; `RESOLVED_CATALOGERS` empty; the file tier listed in `SCAN_CATALOGERS`.
  - **File tier output:** `FileTierCataloger` returns no components; returns no stats; the scan site does not take the stats; the scan site uses an empty resolved set.
  - **File tier inputs:** the member site uses the scan's exclusions; `accounted` ignored; `Full` builds the index anyway; the restriction ignored; `skip_build_dirs` inverted; the root-excluded check removed.
  - **Descent:** `scan_member` skips the resolved phase; `for_member` keeps the scan-target name; `for_member` keeps the exclusions; `scan` skips `descend`.
  - **Failures and status:** `lost_reader_status` moved back before the resolved phase; resolved-phase failures not appended (scan site and member site); `run_resolved` keeps a main-module component.
- [X] T035 Update `docs/architecture/scanning.md` (the resolved phase; the scan's entry point; what `scan_cmd` still does) and the contract's link from `specs/1689-cataloger-trait/contracts/cataloger.md`, if that file lists the phases.
- [X] T036 [P] Add a `CHANGELOG.md` entry under `[Unreleased]`.
- [X] T037 [P] Add the `CLAUDE.md` "Recent Changes" line by hand. Do not run `update-agent-context.sh`.
- [X] T038 Run `cargo clippy --workspace --all-targets` and `./scripts/check-walker-audit.sh`.
- [X] T039 Release timing on the branch: run `measurements/timing.sh` base against branch on both trees and record the result in `measurements/timing.md`. The branch's median must fall within the base's minimum-to-maximum range. On a miss, repeat with ten runs each before looking for a cause.
- [X] T040 Privacy check of every added line and file name. No host path goes in a committed file, and `git diff 890c212 -- Cargo.lock '*Cargo.toml'` must be empty (FR-018).
- [X] T041 Run the gate: `./scripts/gate.sh` with both `--expect` patterns (quickstart.md), then read `target/gate/prepr.log`.
- [X] T042 Open the PR (Refs #1483) and wait for every CI lane.
- [X] T043 Corpus: run `gh workflow run public-corpus.yml -f branch=1700-file-tier-archive-catalogers -f regen_goldens=true`. Verify `Scanned commit:`, `cmp` all corpus goldens, and post the result on the PR.
- [X] T044 File the found-not-changed issues the measurement confirmed (research R7: D3's counters, the rescan's exclusions), with synthetic repros and the attribution line.
- [X] T045 Verify each task's claim against the tree, add an "As done" section here, and confirm `git merge-base --is-ancestor origin/main origin/1700-file-tier-archive-catalogers`.

## Dependencies

**Ordering:**

- Phase 2 blocks everything. T004 and T006 can stop the work. T012 precedes every source change.
- US1: T014 → T015 → T016 → T017; then T018 → T019 → T020 → T021 → T022 → T023. T024 to T026 come after T022.
- US2 needs US1 (it counts what US1 left).
- US3 needs US1 (it runs the branch). US4 needs T026.
- Polish comes after all stories. T041 comes after T033 to T040.

**Parallel opportunities:**

- T003, T005, T007 and T011 are independent measurements.
- T018 (`file_tier/mod.rs`) can start beside T014 to T017 (`catalog/`).
- T036 and T037 are independent of each other.

## Implementation strategy

US1 is the whole change; US2 to US4 check and record it. One gate, one PR. If T004 or T006 stops the work, nothing after it starts, and the spec is narrowed.

## As done

Each task's claim was checked against the tree. Where the work differs from the task's text:

- **T004, T006.** Neither stop condition was met: D6 holds structurally (an archive's scratch directory is deleted before the scan's own file tier runs), and D1, D2 and D5 cannot change a document.
- **T005.** Four of five predictions matched. The fifth did not: a scan of an unreadable root exits 0 and claims `complete` with no record. That loss is not either tier's, so it is filed (#1879), not recorded here. The no-scratch path was reachable with a read-only `TMPDIR` and leaves only the descent's warning, so it is a real baseline (`no-scratch`), not the unit-test fallback.
- **T009.** 22 scanned trees. Two were added beyond the list: `tar-top-orphan` and `no-binary-scan-all-tar-top`, after the first baselines showed that a tar under `dist/` (a build directory) is not walked by the file tier at all. `tar-nested` was added beside `tar-nested-too-deep`. The image tree uses `tests/common/synthetic_image.rs`.
- **T011.** The largest cached corpus checkout gives the file tier 226 files (`node_modules/` is excluded), so both timing trees are synthetic: 20,000 files under `full`, and one tar of 4,000 members.
- **T014, T015.** Four default option values (`rpm_file::CONFIG_DEFAULT`, `golang::GO_OPTIONS_OFF`, `gradle::OPTIONS_OFF`, `helm::HELM_OPTIONS_OFF`) were `#[cfg(test)]`; the resolved-phase context uses them, so they are no longer test-only.
- **T017.** Decided: an output with package entries or a main module is discarded whole, as `undeclared-fact`, as an undeclared fact or claim is. The contract and research R5 were corrected from "drops the component".
- **T021.** `ScanRequest` is `Copy`. `scan_path`'s signature is unchanged, so its unit-test callers are untouched.
- **T024.** The reachability tests also check the statement order in the scan command (mark, resolved phase, status) and that both sites append the resolved phase's failures (mutations M18 to M20).
- **T025.** Two more tests were added after mutations M9 and M16 survived: an archive member's scan has no exclusions, and no scan-target name. Both pin today's behaviour (#1881 is about the first).
- **T034.** 23 mutations, all caught. M5's and M23's first edits did not compile and were rewritten; M9 and M16 survived the first run and gained the tests above.
- **T039.** The host was under load (load average about 10) and the base itself ran about 60% slower than in phase 2. So each comparison is within one alternating run, with a base-against-base run in the same conditions. The branch's median is inside the base's range every time.
- **T041.** `10213 tests run: 10213 passed, 56 skipped`.
- **T042.** CI's first run failed two tests in this spec's file, both in the harness:
  - CI sets `RUST_BACKTRACE`, which appends a backtrace to the error text. The base would do the same. The test now clears it for the scan.
  - The `waybill:exclude-path` value stores the root without its leading `/`, which the mask only half-caught on macOS and missed on Linux. The mask now covers that spelling, and the three `root-excluded-orphan` baselines change only in that masked value (`private<root>` became `<root>`).
- **T043.** Run 47707880683, `scanned commit: c6d4e9b6`. 28 targets × 3 formats, 84 goldens, each `unchanged`. The other 3 JSON files under `public_corpus/` are `recall-truth.json` inputs, not scan output.
- **T044.** Filed #1879 (an unreadable root claims complete), #1880 (counters omit skips inside archives) and #1881 (`--exclude-path` does not reach inside archives).
- **T045.** `git merge-base --is-ancestor origin/main HEAD` holds.
