# Tasks: The binary tier runs through the cataloger interface

**Input**: `specs/1699-binary-tier-cataloger/` (spec, plan, research, data-model, contracts/binary-tier.md, quickstart)
**Base commit**: `1593b881`. Tests are requested by the spec (baselines, controls, mutations, timing).

Rules for every task: fixture names are `waybill-fixture-*`; no host path in a committed file; never pipe a check through `head`; Python as `python3 -I -B`; a mutation is reverted with `cp` and confirmed with `cmp`; zero tests run is an error; a nextest name filter is never combined with `--test`; a single run is not a measurement.

## Phase 1: Setup

- [X] T001 Record the environment (commit, toolchain, OS, nextest version) in `specs/1699-binary-tier-cataloger/measurements/environment.md`
- [X] T002 Build the base-commit binaries, debug for baselines and release for timing, and keep the release one as `target/release/waybill-base-1699` (noted in `measurements/environment.md`)

## Phase 2: Foundational — measure and save baselines at the base commit (blocks every story)

No source file under `waybill-cli/src` changes in this phase.

- [X] T003 FR-001: write `measurements/inputs-outputs.md`: every argument of `binary::read` and where `scan_path` gets it; every value it returns or writes into; every later step, diagnostics field and document row each feeds; every environment variable read inside `waybill-cli/src/scan_fs/binary/`; and for each of the four result types whether it can be carried as a fact (shareable across threads, owned), with how it is carried if not
- [X] T004 Re-check the clarify answers that rest on reading, in `measurements/inputs-outputs.md`: (a) does anything between the dispatcher and the `binary::read` call change the claim sets, the `RECORD` owners or the installed-library records (read `read_all_with` after `finalize_all`, and `scan_path` up to the call); (b) do the three joining steps edit entries other readers produced (name the entries); (c) does the tier run only when the readers run (scan a tree with a binary with `--no-package-db`). **If (a) is yes or (b) is no, stop and report before any code**
- [X] T005 FR-003: for each input, state in `measurements/inputs-outputs.md` the channel it will use (claims, declared input, context field) and confirm each producer is listed before the tier's place in the list
- [X] T006 FR-002: write `measurements/losses.md`: every path on which the tier is skipped or output dropped, whole or per binary (`--no-binary-scan` modes, an unreadable file, a truncated or corrupt binary, an unreadable directory, a panic), with a tree that reaches each and what the document and log say today. State whether any whole-tier loss exists other than `--no-binary-scan=all`
- [X] T007 FR-005: search `waybill-cli/tests/fixtures` (format goldens, `public_corpus/`, per-spec baselines) for documents holding binary-tier components and list them with counts in `measurements/baseline.md`; search existing tests and fixtures for a reusable tree of each kind in research R8. Also list every committed document that records `input-unavailable` (`tests/fixtures/os_readers_on_trait/`, `last_four_readers/`, `post_move_reader_fixes/`, `cataloger_inputs/` and any other): each gains an entry for the binary tier
- [X] T008 Write the tree builders and scan helper (three formats, WARN lines as a sorted set, exit status; `--offline`, temporary `HOME`, fixed timestamp, placeholder version, named root; masks for the scan root and archive scratch) in `waybill-cli/tests/binary_tier_cataloger.rs`, with an update switch that saves to `waybill-cli/tests/fixtures/binary_tier_cataloger/`
- [X] T009 Trees (research R8) in `waybill-cli/tests/binary_tier_cataloger.rs`: `elf`, `elf-dpkg-owned`, `go-binary`, `rust-binary`, `python-record-owned`, `installed-c-library`, `tar-with-binary`, `no-binary-scan-go`, `no-binary-scan-all`, `no-package-db`, `symlinked-binary`, `test-input-dir` (with and without `--include-test-binaries`), `no-binary`, `hard-linked-owned` (a binary an OS package owns through a hard link; Unix only), `lost-claimer` (an OS database that cannot be read beside a binary), `lost-claimer-no-binary` and `lost-claimer-no-binary-scan-all`. Also save the output of `repo report` on the `elf` tree
- [X] T010 FR-006: save the baselines at the base commit, re-run without the update switch, and write `measurements/baseline.md` (trees, masks, what each shows; three scans identical; three formats hold the same packages)
- [X] T011 FR-004, research R7: write `measurements/timing.sh` (alternating runs, five each, on the largest cached corpus checkout with binaries, chosen by counting, and on a synthetic tree of ELF files it writes); run it base against base to get the run-to-run spread; record minimum, median, maximum in `measurements/timing.md`
- [X] T012 Write `measurements/predictions.md` before any code. Byte-identical: every baseline with no lost claiming reader. Changed, in exactly two values each: the three `lost-claimer*` trees and every committed document T007 listed, where C255 gains one entry for the binary tier (`input-unavailable`, the lost reader as input, in the row's sort order) and `waybill:graph-completeness-reason` gains the tier's name in its `cataloger-input-unavailable` list. Predicted unchanged in those documents: the verdict and every composition (the tier covers no ecosystem; confirm on one tree at the base commit how an empty `covers()` is treated before relying on it). Any whole-tier loss T006 found, with its predicted document
- [X] T013 Commit phase 2 (baselines, measurements, predictions) with no source change

**Checkpoint**: the clarify answers hold, every number is measured, every change is predicted.

## Phase 3: User Story 1 — a scan that finds binaries gives the document it gave before (P1)

**Goal**: the tier runs through the dispatcher; every document is unchanged.
**Independent test**: every baseline with no lost claiming reader is byte-identical.

- [X] T014 [US1] Add `CatalogContext.os_claims` (filled from `ClaimUnions.os` for a cataloger that declares `reads_claims`, `PathClaims::none()` otherwise) in `waybill-cli/src/scan_fs/catalog/mod.rs` and `dispatch.rs`; update every place a context is built (`scan_fs/mod.rs`, `report/mod.rs`, `package_db/mod.rs` tests, `catalog/dispatch.rs` tests)
- [X] T015 [US1] Unit tests `s1699_*` in `waybill-cli/src/scan_fs/catalog/dispatch.rs`: a claims reader after an OS claimer and another claimer sees the OS claim in `os_claims` and both in `claims`; a cataloger that does not read claims sees neither
- [X] T016 [US1] Add `catalog::context::include_test_binaries_from_env` and `CatalogContext.include_test_binaries` in `waybill-cli/src/scan_fs/catalog/context.rs` and `mod.rs`, with a table test of the accepted spellings (`1`, `true` in any case; anything else off), matching what `scan_path` accepts today
- [X] T017 [US1] Add `ReaderId::BINARY_TIER` in `waybill-cli/src/scan_fs/walk_registry/mod.rs` and the four internal fact declarations (`binary::OWNED`, `ARCHIVES`, `EMBEDDED_FINDINGS`, `TEST_INPUTS`) in `waybill-cli/src/scan_fs/binary/mod.rs`, listed in `catalog/facts.rs` `DECLARED_FACTS`
- [X] T018 [US1] `BinaryTierCataloger` in `waybill-cli/src/scan_fs/binary/mod.rs`: `no_walk` registration, `reads_claims`, inputs `pip::RECORD_OWNERS` and `installed_lib::RECORDS`, `ClaimKind::None`, `covers()` empty; `finalize` computes `installed_tree`, `skip_test_inputs`, `installed_prefixes` and `embedded_names` with the functions `scan_path` uses, calls `binary::read` unchanged, and returns entries and the four facts. An input that is not present is the empty value
- [X] T019 [US1] `builtin::SCAN_CATALOGERS` (the 40 plus the binary tier, last) in `waybill-cli/src/scan_fs/catalog/builtin.rs`; a unit test that `BUILTIN_CATALOGERS` does not hold the tier, that `SCAN_CATALOGERS` holds it last, and that `inputs::admit` accepts the list
- [X] T020 [US1] `DbScanResult` gains `binary_entries`, `owned_binaries`, `archive_findings`, `embedded_findings`, `binary_test_inputs`; `read_all_with` takes the tier's entries by identifier **before** its passes over `entries` and resolves the four facts, in `waybill-cli/src/scan_fs/package_db/mod.rs`
- [X] T021 [US1] Unit test `s1699_*` in `waybill-cli/src/scan_fs/package_db/mod.rs`: with a synthetic cataloger standing in for the tier that returns an entry each `read_all` pass would change (a Go module the linked filter drops; a package the installed-database de-duplication drops), the entry comes back in `binary_entries` untouched and is not in `entries`. Control: the same entry from an ordinary cataloger is changed
- [X] T022 [US1] `scan_path` in `waybill-cli/src/scan_fs/mod.rs`: call `read_all_with(ctx, SCAN_CATALOGERS)`; remove the `binary::read` call, the environment read and the three computed values (the `--include-test-binaries` value `test_scope` needs afterwards comes from the context `scan_path` built); feed C228, the INFO line, installed-library resolution, the reconciles, `owned::attach`, `test_scope` and the archive components from the result's fields, in today's order and at today's splice position
- [X] T023 [US1] Run the baselines and the earlier specs' tests T007 named; every document with no lost claiming reader byte-identical, and each changed one compared with its prediction before it is regenerated. Record any mismatch in `measurements/predictions.md` before editing anything to fit
- [X] T024 [US1] FR-014: in `waybill-cli/tests/cataloger_reachability.rs`, a search for a call path to `binary::read` outside `scan_fs/binary/`, and for `WAYBILL_INCLUDE_TEST_BINARIES` in `scan_fs/mod.rs`, each with a control built from the base commit's line
- [X] T025 [US1] A test in `waybill-cli/tests/binary_tier_cataloger.rs` that `repo report` on the `elf` tree gives the output it gave at the base commit (saved as a baseline in T010)
- [X] T026 [US1] FR-015: write `measurements/scan-path-steps.md`: every step `scan_path` still performs between `read_all` returning and its own return, classed as a join, a pass over all entries, the file tier, or other

**Checkpoint**: US1 passes alone.

## Phase 4: User Story 2 — a scan is no slower (P2)

- [X] T027 [US2] Build the branch in release and run `measurements/timing.sh` base against branch on both trees; record in `measurements/timing.md`; the branch's median is within the base's minimum-to-maximum range. On a miss, repeat with ten runs each before looking for a cause; a miss on ten is investigated before going on

## Phase 5: User Story 3 — a lost binary tier is in the document (P3)

- [X] T028 [US3] Test in `waybill-cli/tests/binary_tier_cataloger.rs`: `lost-claimer` records the binary tier with `input-unavailable` and the lost reader as input, in three formats, and differs from its base baseline in nothing else (compared with the prediction); control: the same tree with a readable database has no such entry. The same for `lost-claimer-no-binary`. `lost-claimer-no-binary-scan-all` has no such entry and is byte-identical to its base baseline
- [X] T029 [US3] For each whole-tier loss T006 found: the recorded entry, its test and its predicted document. If none was found, state in `measurements/losses.md` the search and its result, and that no document changes
- [X] T030 [US3] `docs/reference/sbom-format-mapping.md` (C255: the binary tier is among the catalogers recorded as having run without claims) and `docs/architecture/scanning.md` (the tier is a cataloger; what `scan_path` still does)

## Phase 6: Polish

- [X] T031 Baselines as tests for every tree, with `lost-claimer`'s saved again after the change; three scans identical; three formats hold the same packages, in `waybill-cli/tests/binary_tier_cataloger.rs`
- [X] T032 Mutations in `measurements/mutate.py`, results in `measurements/mutations.md`: the cataloger returns no entries; returns each fact empty (four); `read_all` does not take the tier's entries apart; `scan_path` does not append them; each join not fed (three); `os_claims` empty for the tier; `claims` empty for the tier; `RECORD` owners not read; installed-library records not read; each of the three computed values wrong; `include_test_binaries` ignored and always on; the tier added to `BUILTIN_CATALOGERS`; the tier not listed in `SCAN_CATALOGERS`; `--no-binary-scan=all` ignored. Every survivor gets a test or a written reason
- [X] T033 [P] `CHANGELOG.md` entry under `[Unreleased]`
- [X] T034 [P] `CLAUDE.md` "Recent Changes" line, by hand (do not run `update-agent-context.sh`)
- [X] T035 `cargo clippy --workspace --all-targets` and `./scripts/check-walker-audit.sh`
- [X] T036 Privacy check of every added line and file name; no host path in a committed file; `git diff 1593b881 -- Cargo.lock '*Cargo.toml'` is empty (FR-017)
- [X] T037 The gate: `./scripts/gate.sh` with both `--expect` patterns (quickstart.md); read `target/gate/prepr.log`
- [X] T038 Open the PR (Refs #1483); wait for every CI lane
- [X] T039 Corpus: `gh workflow run public-corpus.yml -f branch=1699-binary-tier-cataloger -f regen_goldens=true`; verify `Scanned commit:`; `cmp` all 87 goldens; post the result on the PR
- [X] T040 Verify each task's claim against the tree, add an "As done" section here, and confirm `git merge-base --is-ancestor origin/main origin/1699-binary-tier-cataloger`

## Dependencies

- Phase 2 blocks everything; T004 can stop the work. T012 precedes every source change.
- US1: T014 → T015; T016; T017 → T018 → T019 → T020 → T021 → T022 → T023; T024 to T026 after T022.
- US2 needs US1 complete (it times the branch).
- US3's T028 needs US1 (the entry exists only once the tier is a cataloger).
- T031 and T032 after all stories. T037 after T032 to T036.

## Parallel opportunities

T003, T006, T007 and T011 are independent measurements. T014 and T016 touch different parts of the context. T033 and T034.

## Implementation strategy

US1 is the whole change; US2 and US3 check it. One gate, one PR. If T004 fails, nothing after it starts.

## As done

Each task's claim was checked against the tree. Where the work differs from the task's text:

- **T002.** The release base binary is `target/release/waybill-base-1699`, not committed.
- **T004.** Both checks held, so the work did not stop. One thing reading found changed the spec: under `--no-binary-scan=all` a cataloger the mode switches off is not registered and so is not recorded (`inputs-outputs.md`, last section). FR-011, the contract and T028 were corrected before any code.
- **T009.** 19 trees; `test-input-dir` is two (with and without the flag). The Python tree first used a site-packages path the pip reader does not recognise and was corrected before baselines were relied on.
- **T011.** No cached corpus checkout holds many compiled files, so the first timing tree measures the tier's probe of every file, not its analysis (`timing.md` says so). The second tree is 2,000 binaries.
- **T012, T023.** As predicted: 33 documents changed, each in the record and the reason string and nothing else. No mismatch was recorded. Spec 1696's test also asserted exact record lists and the reason string; those assertions were updated.
- **T017, T020.** The four facts and the tier's entries come back in one field, `DbScanResult::binary_tier` (`binary::TierResult`), not five fields.
- **T019.** `SCAN_CATALOGERS` is built once at first use, because a list cannot be appended to at compile time.
- **T021.** The test shows the tier's entries are returned apart and are absent from the readers' entries, with a control under another identifier. It does not construct an entry each later pass would change; "absent from the list those passes run over" is the property checked.
- **T022.** `scan_path` calls `package_db::read_all_for_scan`. When the tier did not run it computes what the tree is itself, with the same function, for the test-scope pass.
- **T026.** 20 steps. The file tier and the test-scope pass are called from the scan command, not from `scan_path`; a first draft of the list had them in the wrong function and was corrected after searching for each call.
- **T027.** Five runs sufficed.
- **T029.** No whole-tier loss was found; no new kind of entry.
- **T032.** 28 mutations, not the 22 or so the task lists. Seven survived the first run (`mutations.md`): six needed the right test files named, one needed a new test.
- **T035.** Clippy needed three fixes: an `unwrap` in a test, two unused test helpers, and an allowance on three fields of `read_all`'s result that only tests read now.
- **T037.** The gate passed on its first run: `10170 tests run: 10170 passed (1 slow), 56 skipped`.
- **T039.** Run 47684073400 at `e12890d7`: 87 goldens compared, 0 differing.
