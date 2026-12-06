# Tasks: The OS-package readers, maven and go_binary run through the cataloger interface

**Input**: `specs/1696-os-readers-claimed-paths/` (spec.md, plan.md, research.md, data-model.md, contracts/claims.md, quickstart.md)

**Tests**: requested by the spec (baselines as tests, lost reader, three scans, three formats, mutations).

**Rules for every task**: fixture names are `waybill-fixture-*`; never pipe a check through `head`; Python as `python3 -I -B`; a mutation is reverted with `cp` and checked with `cmp`; zero tests run is an error; no nextest name filter together with `--test`; no `+toolchain`. Abbreviations: `PDB` = `waybill-cli/src/scan_fs/package_db`, `CAT` = `waybill-cli/src/scan_fs/catalog`, `M` = `specs/1696-os-readers-claimed-paths/measurements`.

## Phase 1: Setup

- [x] T001 Record the base commit (`git rev-parse HEAD` on the branch point, expected `d3793c98`) and build the release-profile-free debug binary there once; note both at the top of `M/baseline.md`
- [x] T002 Create `waybill-cli/tests/os_readers_on_trait.rs` with the tree-building helpers only (write a tree under a `tempfile::TempDir`, scan it `--offline` in the three formats with `WAYBILL_PLACEHOLDER_VERSION` handling as `tests/root_when_reader_lost.rs` does, mask the scan root, return documents and WARN lines) and no test yet

## Phase 2: Foundational (measure, then the interface; blocks every story)

**Measurements, committed before any production change (FR-001 to FR-005)**

- [x] T003 Write `M/hand-called.md`: every reader `read_all` (`PDB/mod.rs`) still calls directly at the base commit, with arguments, return value, and whether this slice moves it; include the `rpmdb_bdb` stub (R7), Helm, the Yocto image-manifest reader and `pip::collect_record_owners`
- [x] T004 Write `M/os-readers.md`: for dpkg, apk, alpm, brew, opkg, rpm (`PDB/{dpkg,apk,alpm,brew,opkg,rpm}.rs`): inputs, everything returned besides entries, and every path on which output is dropped; for each path build a tree that reaches it and run it, recording the log line and that the document says nothing; record for each reader what an absent database returns (FR-018)
- [x] T005 Write `M/claim-sets.md`: every writer and every reader of `claimed`, `claimed_inodes`, `os_claimed`, `os_claimed_inodes` inside `read_all` and of the four `DbScanResult` fields outside it (`scan_fs/mod.rs`, `scan_fs/test_scope.rs`, `scan_fs/archive/merge.rs`, `repo report`); state whether any reader both writes and reads a set, and whether anything reads `out` or a claim set between the OS readers' call sites and `run_shared_walker_pilot`
- [x] T006 Write `M/order.md`: the order the eight readers and `ipk_file::collect_claimed_paths` run in; reverse the five pre-walk readers in a scratch edit of `PDB/mod.rs`, rebuild, run every baseline and record whether any document changes; revert with `cp` + `cmp` and rebuild. (As run: the reversal contains every adjacent swap among the five; moving them after the walk is what phase 3 does under the baselines; rpm, go_binary and maven keep their relative order. `M/order.md` says which swaps were not run on their own.)
- [x] T007 Add to `waybill-cli/tests/os_readers_on_trait.rs` the tree builders and, at the base commit, save baselines (three formats + `*.warnings.txt`) under `waybill-cli/tests/fixtures/os_readers_on_trait/` for: one tree per OS reader (dpkg, apk, alpm, brew, opkg, rpm sqlite); a tree with dpkg and apk databases; a maven tree with and without a dpkg-owned jar; a go_binary tree with and without a dpkg-owned Go binary; a tree with a hard link to an owned file (Unix); a tree with a gzip tar that holds a dpkg database (spec 1683 merge); a tree with an `.ipk` whose payload claims a jar; a tree with a pip wheel that owns a Go binary (record owners). The sqlite rpm database and the compiled Go binary cannot be written as text: take them from the fixture cache (`WAYBILL_FIXTURES_DIR`), as `tests/scan_rpm_file.rs` and `tests/scan_go.rs` do, copied into the test's tree; name the fixture paths used. Describe each tree in `M/baseline.md`
- [x] T008 Write `M/timing.md`: wall time of the dpkg baseline tree grown to 5,000 packages with 20 files each, median and range of 3 runs, at the base commit
- [x] T009 Write `M/predictions.md` (FR-019): for each tree of T004 that reaches a read error, the exact C255 records (the OS reader's `unreadable-input`, and an `input-unavailable` record naming it for maven and for go_binary, which are registered on every scan whether or not the tree holds a jar or a Go binary), graph-completeness value and reason codes, per-ecosystem completeness (the reader's ecosystem, and maven and golang lowered as spec 1693 defines), root and root-selection record expected after the change; one prediction with `--no-binary-scan=go` (no go_binary record); save the base-commit documents of those trees as `*-before` baselines
- [x] T010 Commit phases 1 and the measurements above as one commit ("Spec 1696: baselines, measurements and predictions at the base commit"); privacy-grep the added lines and file names first

**The interface (no built-in uses it yet; every baseline identical)**

- [x] T011 In `CAT/mod.rs`: add `ClaimKind { None, Os, Other }`; `Cataloger::claims()` (default `None`) and `Cataloger::reads_claims()` (default `false`); split `CatalogOutput.claims` into `os` and `other` with `with_os_claims` beside `with_claims`; add `CatalogContext.claims: &PathClaims` and `CatalogContext.os_id: Option<&str>`; update every construction of `CatalogContext` (`cli/scan_cmd.rs`, `scan_fs/mod.rs`, `scan_fs/archive/`, tests) with `&PathClaims::EMPTY`-style empty value and `None`
- [x] T012 In `CAT/dispatch.rs`: keep running unions `os_claims` and `all_claims` in `finalize_all`, moving each accepted output's claims in; pass `&all_claims` as `ctx.claims` only to a cataloger with `reads_claims()`; discard an output whose non-empty claims do not match `claims()` (one WARN, `Reason::UndeclaredFact`, lost); for a claims reader, add to `without` every earlier listed cataloger with `claims() != None` that is lost or degraded; `take_claims` returns both unions
- [x] T013 In `CAT/inputs.rs::admit`: reject a cataloger with `reads_claims()` if even one cataloger with `claims() != None` is listed after it (contract item 9; WARN, `registration-failed`), with unit tests beside the existing ones: all producers before (admitted), one producer after (rejected), no producer at all (admitted)
- [x] T014 In `CAT/testing.rs` add synthetic claim producers (OS and other) and a synthetic claims reader; in `CAT/dispatch.rs` tests cover contract items 3 to 7, 10, 11 and 12 of `contracts/claims.md` one test each, plus one that a claim on a path outside the scan root is carried unchanged into the unions
- [x] T015 In `PDB/mod.rs::read_all_with`: assign `take_claims()`'s two unions to the four sets where `catalog_claims` is folded today, pass `os_id` into the `with_distro` context copy, and keep the existing tests `os_claimed_paths_hold_os_package_claims_only` and the 4733-line claims test passing unchanged
- [x] T016 Run `cargo clippy --workspace --all-targets`, `./scripts/check-walker-audit.sh` and `cargo nextest run -p waybill --test os_readers_on_trait --color never`; every T007 baseline identical

**Checkpoint**: claims can be produced and read through the interface; no document has changed.

## Phase 3: User Story 1 - A scan of an installed system gives the document it gave before (P1)

**Goal**: the six OS-package readers are catalogers; entries, order and both claim sets unchanged.

**Independent test**: the per-reader and two-database baselines are byte-identical.

- [x] T017 [US1] Add `ReaderId::{DPKG, APK, ALPM, BREW, OPKG, RPM}` in `waybill-cli/src/scan_fs/walk_registry/mod.rs` and to its identifier list. Do NOT add them to `PINNED_CATALOGERS` in `PDB/mod.rs`: that list skips a cataloger in the automatic registration loop and they have no hand-written registration, so they would never run. Their entry order is kept by `take_entries` at the old lines
- [x] T018 [US1] In `waybill-cli/tests/os_readers_on_trait.rs` add one test per baseline of T007 that is an OS-reader tree (assert the three documents equal the saved files byte for byte and the warning lines equal the saved ones as a sorted set), plus three-scans-identical and three-formats-hold-the-same-packages on each
- [x] T019 [US1] dpkg: `DpkgCataloger` in `PDB/dpkg.rs` (empty-pattern registration; `finalize` applies the `debian` default to `ctx.os_id`, calls `read` and `collect_claimed_paths`, returns entries `with_os_claims`; `covers` `["deb"]`; `claims` `Os`; a read error is logged at DEBUG and returns empty for now); list it first in `CAT/builtin.rs`; in `read_all` replace the direct call with `take_entries(ReaderId::DPKG)` at the same line and delete its claim call; baselines identical
- [x] T020 [US1] apk: the same in `PDB/apk.rs` (`alpine` default, `covers` `["apk"]`), second in the list
- [x] T021 [US1] alpm: the same in `PDB/alpm.rs` (`arch` default, `covers` `["alpm"]`), third
- [x] T022 [US1] brew: the same in `PDB/brew.rs` (`covers` `["brew"]`, `claims` `None`, no claims returned), fourth
- [x] T023 [US1] opkg: the same in `PDB/opkg.rs` (`covers` `["opkg"]`), fifth; declare internal fact `opkg::SCAN_AMBIGUITY` in `CAT/facts.rs::DECLARED_FACTS`, return it when set, and have `read_all` take it and call `diagnostics.record_scan_ambiguity`
- [x] T024 [US1] rpm: `RpmCataloger` in `PDB/rpm.rs` (`covers` `["rpm"]`), listed after `IpkFileCataloger`; `read_all` takes its entries where `rpm::read` is called
- [x] T025 [US1] ipk_file: move `ipk_file::collect_claimed_paths` from `read_all` into `IpkFileCataloger::finalize` as `with_claims` (`claims` `Other`) in `PDB/ipk_file.rs`; the `.ipk` baseline identical
- [x] T026 [US1] Remove from `read_all` the now-unused `os_claimed`/`claimed` local writes and the three namespace locals the readers now derive; keep the `os-release` diagnostics; make each moved reader's `read` and `collect_claimed_paths` private to its module where nothing else calls them
- [x] T027 [US1] Run the T018 tests, the existing unit tests of the six readers and the T008 timing again (record in `M/timing.md`; pass when the after-median lies within the before-range, otherwise explain the difference there); compare `M/order.md`'s findings with the result and list any reordered log line in `M/baseline.md`

**Checkpoint**: an installed-system scan is unchanged and no OS reader is called directly.

## Phase 4: User Story 2 - A file an OS package owns is still reported once (P1)

**Goal**: maven and go_binary are catalogers that read claims.

**Independent test**: owned jar and Go binary produce no component; unowned ones do; set membership as before.

- [x] T028 [US2] In `waybill-cli/tests/os_readers_on_trait.rs` add tests for the maven and go_binary baselines (with and without owned files), the hard-link tree, the `.ipk`-claims tree and the wheel-owner tree, three-scans-identical on each, and a `PDB/mod.rs` unit test that a path claimed by a synthetic `Other` cataloger is in `claimed_paths` and not in `os_claimed_paths`
- [x] T029 [US2] pip: declare internal fact `pip::RECORD_OWNERS` (`CAT/facts.rs`), return it from `PipCataloger::finalize` in `PDB/pip.rs`, and have `read_all` take it for `DbScanResult.record_owners` in place of the direct `pip::collect_record_owners` call
- [x] T030 [US2] go_binary: `GoBinaryCataloger` in `PDB/go_binary.rs` (`reads_claims`; input `pip::RECORD_OWNERS`, empty owners when not present; `covers` `["golang"]`; returns entries and internal fact `go_binary::MAIN_MODULES`); listed after `RpmCataloger`; add `ReaderId::GO_BINARY` to `PINNED_CATALOGERS` and register it through `pinned(ReaderId::GO_BINARY)` at the position of today's `register("go_binary", ..)`, still only when the binary-scan mode allows; `read_all` takes entries at the old line and resolves the fact; delete `go_binary_candidate_paths` from `SharedPilotOutput`
- [x] T031 [US2] maven: `MavenCataloger` in `PDB/maven.rs` (`reads_claims`; `covers` `["maven"]`; returns entries and internal fact `maven::SCAN_TARGET_COORD`); listed last; add `ReaderId::MAVEN` to `PINNED_CATALOGERS` and register it through `pinned(ReaderId::MAVEN)` at the position of today's `register("maven", ..)`; `read_all` takes entries at the old line and resolves the fact; delete `maven_paths` from `SharedPilotOutput` and the `read_with_claims` fallback branch (keep the function if tests call it)
- [x] T032 [US2] Add a `PDB/mod.rs` unit test that scans the two-database-plus-jar tree and asserts the claim union handed to maven equals `DbScanResult.claimed_paths` (a synthetic claims reader listed last captures it)
- [x] T033 [US2] Run every baseline test; all identical

**Checkpoint**: the central function calls none of the eight readers; documents unchanged.

## Phase 5: User Story 3 - A lost OS-package reader is visible to the readers that depend on it (P2)

**Goal**: lost claim producers are recorded; an unreadable database is a recorded failure.

**Independent test**: with a failing OS cataloger, C255 names maven and go_binary with `input-unavailable`; an unreadable dpkg status file gives the predicted document.

- [x] T034 [US3] In `PDB/mod.rs` tests (the `read_all_with` harness): a list where a synthetic OS claim producer fails, with jars and Go binaries in the tree; assert maven and go_binary keep their entries and C255 holds `{maven, input: <producer>, input-unavailable}` and the same for go_binary; a list with maven before every claim producer is rejected with `registration-failed` and the others run; a healthy list records nothing; `--no-binary-scan=go` records nothing
- [x] T035 [US3] Add `Reason::UnreadableInput` (`unreadable-input`, not a known gap) and `Reason::UnsupportedDatabaseFormat` (`unsupported-database-format`, a known gap; FR-017a) in `CAT/mod.rs` with every exhaustive match updated (`is_known_gap`, `wire`, `failures::Loss::of`), and the C255 row and reason list in `docs/reference/sbom-format-mapping.md`; update the `undeclared-fact` description there (R9)
- [x] T036 [US3] In each of `PDB/{dpkg,apk,alpm,brew,opkg,rpm}.rs`: return `CatalogError::recoverable(Reason::UnreadableInput, ..).at(<database path>)` on each read-error path T004 found reachable or possible; correct any reader T004 found returning an error for an absent database (FR-018); remove the DEBUG "expected" lines
- [x] T037 [US3] In `waybill-cli/tests/os_readers_on_trait.rs`: one test per tree of `M/predictions.md` asserting every predicted field in the three formats, including the maven and go_binary `input-unavailable` records and that both kept their entries on a tree with a jar and a Go binary (SC-004), and that an absent database records nothing for each of the six readers; regenerate the `*-after` baselines and record any mismatch with the prediction in `M/predictions.md` before changing either
- [ ] T038 [US3] Check spec 1692's and spec 1695's tests still pass (`tests/cataloger_errors.rs`, `tests/root_when_reader_lost.rs`) and that the root in each predicted tree is the one predicted

**Checkpoint**: every loss this slice can produce is in the document.

## Phase 6: User Story 4 - Adding an OS-package reader no longer means editing the central function (P3)

**Goal**: a new claiming cataloger needs its module and one list line.

**Independent test**: a synthetic OS cataloger's claim suppresses a jar with no other edit.

- [x] T039 [US4] In `PDB/mod.rs` tests: add a synthetic cataloger that returns one entry and one OS claim on a jar's path, appended before maven in a test list; assert the path is in both claim sets and maven reports no component for the jar
- [x] T040 [US4] Extend `waybill-cli/tests/cataloger_reachability.rs` to the eight readers, searching each reader's real call paths (`dpkg::read(`, `apk::read(`, `alpm::read(`, `brew::read(`, `opkg::read(`, `rpm::read(`, `go_binary::finalize(`, `maven::finalize(`, `maven::read_with_claims(`, each `collect_claimed_paths(`, `pip::collect_record_owners(`), with a control built from the base commit's `PDB/mod.rs` that must report every one of them
- [x] T041 [US4] Add to `CAT/builtin.rs` tests: every built-in whose module can return claims declares a kind (construct each over a tree that makes it claim and assert the output was not discarded), and the list has claim producers before both claims readers; update the "adding a reader" comment at the top of the file for claims, saying that a reader that claims paths is listed before `GoBinaryCataloger` and that one listed after it rejects go_binary and maven

## Phase 7: Polish and verification

- [x] T042 Write `M/mutate.py` (as spec 1695's) and run mutations on: `reads_claims` returning false for maven and for go_binary; `admit`'s claims rule removed; OS claims routed to `other` and the reverse; the lost-producer record skipped; the undeclared-claims discard removed; each of the six readers returning no claims; `os_claims` not folded into `all_claims`; `UnreadableInput` made a known gap; each reader's error swallowed. Record caught/survived in `M/mutations.md`; a survivor gets a test or a written reason it is equivalent
- [x] T043 [P] Docs: `docs/architecture/scanning.md` (claims between catalogers, the read-error rule), `CHANGELOG.md` (`### Changed` for the move, `### Fixed` for the recorded read errors), one `CLAUDE.md` line by hand (do not run the agent-context script)
- [x] T044 Count for SC-003: direct reader calls in `read_all` and fields of `SharedPilotOutput` before and after, in `M/hand-called.md`
- [ ] T045 Confirm `git diff d3793c98 -- Cargo.lock Cargo.toml waybill-cli/Cargo.toml` is empty (FR-016); run `cargo clippy --workspace --all-targets`, `./scripts/check-walker-audit.sh`, then the gate (`quickstart.md`); read `target/gate/prepr.log` for the pass line and the nextest summary
- [ ] T046 Privacy-grep every added line and file name; commit; push; open the PR (Refs #1483; AI-drafting line; no @-mentions)
- [ ] T047 Dispatch `public-corpus.yml` on the branch with `regen_goldens=true`, confirm `scanned commit:` is the branch head, `cmp` all 87 goldens against the committed ones, and post the result on the PR
- [ ] T048 Check every CI lane's conclusion (the Windows lane is the check that the build has no file-identity claim set there) and `git merge-base --is-ancestor origin/main origin/1696-os-readers-claimed-paths`; tick every task whose claim was verified

## Dependencies

- Phase 2 blocks everything. Within it T003 to T009 precede T010; T011 → T012 → T013/T014 → T015 → T016.
- US1 (T017 to T027) needs phase 2. T019 to T024 are sequential: they edit `PDB/mod.rs` and `CAT/builtin.rs`.
- US2 needs US1 (the claims maven and go_binary read are produced by US1's catalogers). T029 before T030.
- US3 needs US2. T035 before T036 before T037.
- US4 needs US2; T040 needs US3 only for the final list of call paths.
- Phase 7 last; T047 after T046.

## Parallel opportunities

Few: most tasks edit `PDB/mod.rs`. T003, T004 and T005 can be written together (different files, read-only on source). T043 is independent of T042 and T044.

## Implementation strategy

MVP is phases 1 to 3: the interface carries claims and the OS readers use it, with no document changed. US2 completes the move. US3 is the one deliberate document change and is predicted in phase 2, before any code. One PR at the end, after one gate run.

## As done (differences from the task text)

- **T011**: an empty claim set is `PathClaims::none()` (a lazily built static), not a constant.
- **T012**: `take_claims` returns a `ClaimUnions { os, all }`.
- **T017**: besides the six identifiers, `ReaderRegistration::no_walk`. The registry refuses a registration with no callback, so it carries one that is never called.
- **T019 to T024**: done in one edit and compared once, not reader by reader. All 14 baselines were identical.
- **T026**: `opkg::read` and `rpm::read` are test-only. The other readers' `read` and `collect_claimed_paths` stay `pub`: their unit tests and the deep-hash passes use them. The reachability test is what keeps them from being called around the interface.
- **T032**: the capturing reader is listed after maven, and its view equals the result's claim set.
- **T035, T036**: two new reasons, not one: `unsupported-database-format` for a Berkeley DB rpm database (spec FR-017a, from the measurement).
- **T036**: also records every cataloger when the walker registry cannot be built (found in T017).
- **T041**: the claim declarations are pinned by name in a `builtin.rs` test; the trees that make each reader claim are the integration baselines.
