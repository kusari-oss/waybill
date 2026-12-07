# Tasks: The Nix closure read runs through the cataloger interface

**Input**: `specs/1701-nix-tiers-catalogers/` (spec, plan, research, data-model, contracts/closure-read.md, quickstart)
**Base commit**: `f61f95c1`. Tests are requested by the spec (baselines, controls, mutations, timing).

**Rules for every task:**
- Fixture names are `waybill-fixture-*`. No host path in a committed file.
- Never pipe a check through `head`. Run Python as `python3 -I -B`.
- A mutation is reverted with `cp` and confirmed with `cmp`, and every mutation's edit must compile (a type the removed use inferred is named).
- Zero tests run is an error, and a nextest name filter is never combined with `--test`.
- A single run is not a measurement.
- Learned in spec 1700, the scan helper:
  - clears `RUST_BACKTRACE` and `RUST_LIB_BACKTRACE` for the scanned process;
  - masks every spelling of the scan root, with and without its leading `/`, real path first.
- Never run a real `nix`: trees that need it use `tests/common/nix_stub.rs`.

## Phase 1: Setup

- [X] T001 Record the environment (commit, toolchain, OS, nextest version, whether a real `nix` is on `PATH`, which must not be used) in `specs/1701-nix-tiers-catalogers/measurements/environment.md`
- [X] T002 Build the base-commit binaries (debug for baselines, release for timing); keep the release one as `target/release/waybill-base-1701` (noted in `measurements/environment.md`)

## Phase 2: Foundational — measure and save baselines at the base commit (blocks every story)

No source file under `waybill-cli/src` changes in this phase.

- [X] T003 [P] FR-001: write `measurements/inputs-outputs.md`.
  - Every input of the closure read (`scan_cmd.rs` 4816–4932) and where each value comes from: `--nix-closure`, `--nix-closure-attr`, `--nix-closure-timeout-secs`, `--nix-allow-ifd`, `--offline`, the host `nix`, `flake.lock`, the nixpkgs cache, and every environment variable read under `scan_fs/package_db/nix/closure/` and `nix/eval/`.
  - Every output, and every later use of `nix_closure`, `closure_policy`, `closure_ifd` and `closure_system` in `scan_cmd.rs`, by line, with the document rows each feeds (C184, C190, C204, C210, C211, C213, C214, C216, C217, C219 and the rest).
  - Whether the scan's `offline` parameter and `WAYBILL_OFFLINE` agree on every path into `execute`.
- [X] T004 [P] FR-002: write `measurements/span-steps.md`, research R1 made exact.
  - Every step from 4816 to 5977, in order, with what it reads from earlier steps, what it writes, and its class (finding, pass, join, copy, configuration).
  - Check research R2 (the evaluation reads the components in hand) and R3 (the closure read reads nothing the scan produced between `scan_path` returning and 4840).
  - **Stop and report before any code if the closure read reads anything the scan produced.**
- [X] T005 [P] FR-003, FR-005: write `measurements/losses.md`.
  - **Predictions first**, then the check, for each closure degradation: not requested, `--offline`, no `nix`, preflight failure, IFD refused (with and without `--nix-allow-ifd`), a timeout, an evaluation error, a non-flake tree, and `--nix-closure-require-root-contents` with the root's contents missing. For each, give a stub tree that reaches it where the stub can, and record C190, the WARN, the exit status, `waybill:graph-completeness` and its reason, the compositions and C255.
  - Say whether any document claims something C190 contradicts. That would be found, not changed; file it.
  - The same table for the evaluation's (C180) and the Haskell pass's (C173) reasons, recorded only, since they do not move.
- [X] T006 [P] Check that `ClassifiedClosure`, `closure::Reason`, `NixEvaluationPolicy` and `IfdPolicyVerified` are `Send + Sync + 'static` (a compile-time assertion in a scratch test, not committed), and record the result in `measurements/inputs-outputs.md`. **Stop and report if one is not.**
- [X] T007 Search the existing closure suites (`waybill-cli/tests/closure_*.rs`, `nix_*`) and `tests/common/nix_stub.rs` for a reusable tree and stub behaviour for each case of T005 and User Story 1. List them in `measurements/baseline.md`, with every committed document that holds C184 or C190.
  - `NixStub` serves the closure (and the licence and meta evaluations) but not the `--nix-eval` package-set query.
  - That query's success path is answered by the hand-written stub in `tests/haskell_compiler_without_closure.rs` (`stub(answer)`, which prints the evaluation's JSON, `_waybill_compiler` included) and the one in `tests/nix_haskell_overlay_pins.rs`.
  - Record which stub serves each tree. For the `eval-and-closure` tree, a `NixStub` whose fallback answers the evaluation's query, or a stub combining both. If no stub can reach a tree, list it with the reason.
- [X] T008 Write the scan helper (rules above) and trees through `NixStub` in `waybill-cli/tests/nix_closure_cataloger.rs`, with an update switch that saves to `waybill-cli/tests/fixtures/nix_closure_cataloger/`. Trees:
  - `no-flags`, `eval-only`, `closure-only`, `eval-and-closure`;
  - `closure-ifd-allowed`, `closure-ifd-refused`;
  - each degradation of T005 the stub reaches;
  - `no-flake`;
  - `offline-closure`;
  - `require-root-contents-missing` (its error and status);
  - `flake-in-tar`: a tar holding a flake and a `flake.lock`, scanned with `--nix-closure`, recording how many times the stub was invoked.
- [X] T009 FR-006: save the baselines at the base commit, re-run without the update switch, and write `measurements/baseline.md` (trees, masks, what each shows). Three scans of each tree must be identical, and the three formats must hold the same packages.
- [X] T010 [P] FR-006: write `measurements/timing.sh` for a full `--nix-closure` scan through a stub `nix` that serves a captured corpus closure.
  - **The capture**: the `nix derivation show -r …#packages.x86_64-linux.default` output of a `nix-closure-*` target, captured in CI by a branch-only `public-corpus` step (as spec 1503's run 43629708718 did; recapture if that artifact has expired). It is kept in the scratch directory, not committed.
  - **The stub**: the pattern of `tests/closure_members.rs::stub_script`:
    - `builtins.currentSystem` answers `x86_64-linux`;
    - `derivation show` answers with the capture;
    - the `#packages` listings answer;
    - `config show` answers for IFD;
    - `path-info` answers from the capture's outputs;
    - everything else exits 1.
  - **The flags**: `--nix-closure --nix-closure-attr default --no-deps-dev --no-clearly-defined`, never `--offline` (it refuses the tier), with `WAYBILL_HACKAGE_URL=http://127.0.0.1:9` and `WAYBILL_NIXPKGS_CACHE` set to a seeded empty cache.
  - **The runs**: base against base, five alternating runs; record minimum, median and maximum in `measurements/timing.md`.
  - **The `nix` calls**: the stub also logs every `nix` invocation; save the base's log, so T032 can show that the branch makes the same `nix` calls.
- [X] T011 Write `measurements/predictions.md` before any code.
  - **Byte-identical:** every baseline, every closure suite's expectation, the format goldens and the corpus goldens.
  - **Changed:** only the order of log lines; the closure's INFO and WARN lines are now printed from inside the scan.
  - **The `flake-in-tar` tree:** the stub is invoked the same number of times as at the base.
- [X] T012 Commit phase 2 (baselines, measurements, predictions) with no source change.

**Checkpoint**: the closure read reads nothing the scan produced; the closure's types can be a fact; every change is predicted.

## Phase 3: User Story 1 — a Nix scan gives the document it gave before (P1)

**Goal**: the closure read runs through the dispatcher; every document is unchanged.
**Independent test**: every baseline byte-identical; every closure suite passes unchanged.

- [X] T013 [US1] Add `ClosureOptions { requested, offline, config }` and `ClosureOptions::OFF` in `waybill-cli/src/scan_fs/package_db/nix/closure/mod.rs`, built by `ClosureOptions::from_flags(..)` with the same `ClosureConfig::from_flags` call as today.
- [X] T014 [US1] Add `CatalogContext.nix_closure: &ClosureOptions` in `waybill-cli/src/scan_fs/catalog/mod.rs` (`OFF` in `for_resolved_phase` and every test context), and `ScanRequest.nix_closure` in `waybill-cli/src/scan_fs/mod.rs`. `ScanRequest::for_member` sets `requested: false`.
- [X] T015 [US1] In `waybill-cli/src/scan_fs/package_db/nix/closure/mod.rs`:
  - add `ClosureRead { result, policy, ifd, system }`;
  - add the internal fact `READ` (listed in `catalog/facts.rs` `DECLARED_FACTS` and its test);
  - add `ReaderId::NIX_CLOSURE` (wire id `nix_closure`, in `walk_registry/mod.rs` and `ALL_READER_IDS`);
  - add `ClosureCataloger`, whose `finalize` runs today's block unchanged and returns the fact when requested;
  - move `nixpkgs_revision_for_licenses` from `scan_cmd.rs` into this module.
- [X] T016 [US1] Append the closure read to `SCAN_CATALOGERS`, after the binary tier, in `waybill-cli/src/scan_fs/catalog/builtin.rs`. Extend the unit test so it asserts the read is in `SCAN_CATALOGERS`, last, and not in `BUILTIN_CATALOGERS`.
- [X] T017 [US1] `ScanResult.nix_closure: Option<ClosureRead>` in `waybill-cli/src/scan_fs/mod.rs`: `scan_path` resolves `READ` from the dispatcher's outputs and puts it there. `archive/merge.rs` gives the field its rule: the parent's is kept, and a member's must be `None` (`debug_assert`).
- [X] T018 [US1] In `waybill-cli/src/cli/scan_cmd.rs`:
  - build `ClosureOptions` from the flags and the scan's `offline` before the scan, and pass it in the `ScanRequest`;
  - replace the block at 4840–4932 with the four locals taken from `scan_result.nix_closure` (destructured with the rest of `ScanResult`);
  - leave everything after it unchanged.
- [X] T019 [US1] Run the baselines, every closure suite and every test T007 named.
  - Every document must be byte-identical. Compare each log-order change with its prediction.
  - Record any mismatch in `measurements/predictions.md` before editing anything to fit.
- [X] T020 [US1] FR-012 and FR-009, in `waybill-cli/tests/cataloger_reachability.rs`. Each search has a control built from the base commit's lines:
  - search `scan_cmd.rs` for `closure::admission(`, `closure::preflight(`, `closure::resolve(` and `attach_licenses(`;
  - search `scan_fs/` outside `nix/closure/` for the same calls;
  - search `scan_fs/package_db/nix/closure/` for `env::var` reads beyond those T003 listed. The control is a fixture line with one added read.
- [X] T021 [US1] In `waybill-cli/tests/nix_closure_cataloger.rs`:
  - `flake-in-tar` invokes the stub as many times as at the base, and the archive member's scan runs no closure;
  - `repo report` on `closure-only` is unchanged (it never ran the closure).

**Checkpoint**: US1 passes alone.

## Phase 4: User Story 2 — the finding steps and the passes are separated (P2)

- [X] T022 [US2] Complete `measurements/span-steps.md` on the branch: the closure read is behind the interface; every other step is in the same order as at the base. Check it call by call against `scan_cmd.rs`.
- [X] T023 [US2] In `waybill-cli/tests/cataloger_reachability.rs`, add a test that the closure's join steps (`emit::components(`, `closure_identity::reclassify(`, `twin_merge::merge(`, `run_closure_contents(`, `closure::graph::relationships(`) and the evaluation (`nhp::enrich(`) keep their relative order in `scan_cmd.rs`. The control is the base commit's order.

## Phase 5: User Story 3 — a Nix tier that cannot run is in the document once (P3)

- [X] T024 [US3] In `waybill-cli/tests/nix_closure_cataloger.rs`, for each degradation baseline:
  - C190 carries the reason, and C255 has no entry for `nix_closure`;
  - the operator's choices (`--offline`, IFD refused by default) are not recorded as failures.
  - Control: a synthetic `CatalogError` from a test cataloger would appear in C255 (spec 1692's unit test, cited).
- [X] T025 [US3] If T005 found a document claim that C190 contradicts, file it (found, not changed) and record the issue number in `measurements/losses.md`. Otherwise record the check and its result.

## Phase 6: User Story 4 — the next slice starts from a list (P3)

- [X] T026 [US4] FR-014: write `measurements/execute-steps.md`, replacing spec 1700's: every step of `scan_cmd::execute` from `scan_fs::scan` returning to the documents being written, in order and classed, with the Nix span split into its passes and joins. Check every call it names, and add a "What this says for #1483 item 5" section.

## Phase 7: Polish

- [X] T027 Mutations in `measurements/mutate.py`, results in `measurements/mutations.md`. Every survivor gets a test or a written reason.
  - the cataloger returns no fact;
  - it returns the result as not requested;
  - it ignores `requested`;
  - `for_member` keeps `requested`;
  - the read is not in `SCAN_CATALOGERS`;
  - it is also in `BUILTIN_CATALOGERS`;
  - `scan_path` does not take the fact;
  - the scan command uses `ClosureOptions::OFF`;
  - `offline` is ignored;
  - the IFD policy is inverted;
  - the attribute is ignored;
  - the licences step is skipped;
  - the policy is not returned;
  - the merge keeps a member's closure;
  - the scan command calls `closure::resolve` directly again.
- [X] T028 [P] Update `docs/architecture/scanning.md` (the closure read is a cataloger; the evaluation and the closure's join are passes) and spec 1689's contract table (no change unless a member is added)
- [X] T029 [P] Add the `CHANGELOG.md` entry under `[Unreleased]`
- [X] T030 [P] Add the `CLAUDE.md` "Recent Changes" line by hand (do not run `update-agent-context.sh`)
- [X] T031 Run `cargo clippy --workspace --all-targets` and `./scripts/check-walker-audit.sh`
- [X] T032 Release timing on the branch: run `measurements/timing.sh` base against branch, judged within one alternating run, with a base-against-base run in the same conditions if the host is loaded (spec 1700's lesson). Diff the branch's logged `nix` calls against the base's; they must be the same calls, in the same multiset. Record both results in `measurements/timing.md`.
- [X] T033 Privacy check of every added line and file name; no host path in a committed file; `git diff f61f95c1 -- Cargo.lock '*Cargo.toml'` must be empty
- [X] T034 Run the gate, `./scripts/gate.sh` with both `--expect` patterns, and read `target/gate/prepr.log`
- [X] T035 Open the PR (Refs #1483) and wait for every CI lane. On a failure, read every failing test's diff before changing anything.
- [X] T036 Corpus: `gh workflow run public-corpus.yml -f branch=1701-nix-tiers-catalogers -f regen_goldens=true`.
  - Check the log's `scanned commit:` is the PR head.
  - Count the `unchanged` lines per target, the `nix-closure-*` targets included.
  - Put the result in the PR body.
- [X] T037 Verify each task's claim against the tree, add an "As done" section here, and confirm `git merge-base --is-ancestor origin/main HEAD`

## Dependencies

**Order:**
- Phase 2 blocks everything. T004 and T006 can stop the work. T011 precedes every source change.
- US1 runs T013 → T014 → T015 → T016 → T017 → T018 → T019. T020 and T021 come after T018.
- US2 to US4 need US1.
- Polish comes after all stories, and T034 after T027 to T033.

**Parallel opportunities:** T003 to T006 and T010 are independent measurements; T028 to T030 are independent edits.

## Implementation strategy

US1 is the whole change; US2 to US4 check and record it. One gate, one PR. If T004 or T006 stops the work, the spec is narrowed again before any code.

## As done

Each task's claim was checked against the tree. Where the work differs from the task's text:

- **T004, T006.** Neither stop condition was met. The closure read reads only flags, `offline`, the root, `flake.lock` and the host `nix`. The four result types are `Send + Sync + 'static` (a temporary assertion compiled, then was reverted with `cp`).
- **T005.** Every prediction matched, except a tree with no `flake.nix`: through the stub the closure is read, because the read does not check for a flake and relies on `nix`'s error. Recorded, not changed.
- **T008, T009.** 15 trees. One was added beyond the list, `no-package-db-closure`, after finding that the package readers' dispatcher does not run under `--no-package-db` but the closure always has. It was saved at the base source by stashing the in-progress source edits. The masks were changed at the base source to tell the root's given and canonical spellings apart (`<root>`, `<root-real>`), after finding that the closure is handed the given one.
- **T010.** No committed closure is larger than 7 KB, and spec 1503's capture is no longer stored, so the timing tree is a synthetic 3,001-derivation closure generated by `timing.sh`.
- **T016.** The read is **not** in `SCAN_CATALOGERS`. It is the one entry of a new `builtin::SCAN_WIDE_CATALOGERS`, which `scan_path` runs with `dispatch::run_unwalked` whether or not the package readers run (research R3, amended). `run_resolved` and `run_unwalked` share `finalize_unwalked`.
- **T017, T018.**
  - `scan_path` became `scan_path_with`, taking the closure's options; `scan_path` is now test-only.
  - `ClosureOptions::project` carries the root as given.
  - The merge counts a member's closure as not merged (`parent_only`) rather than only asserting it in debug builds.
- **T024.** The single-record test first expected `eval-failed`. The real reason code is `evaluation-failed`; the expectation was corrected, not the code.
- **T027.** 17 mutations, all caught on the first run, all compiling.
- **T031.** Clippy found a doc comment left behind by the moved helper. It moved with its function.
- **T035.** CI's first run failed nine of this spec's own tests on Linux, all in the `nix` call logs. On Linux a temporary path is already canonical, so both masks matched it and `<root-real>` won. The canonical spelling now gets its own mask only when it differs. A canonical `TMPDIR` here reproduces the nine failures with the old mask and none with the new one. The documents matched on Linux throughout.
- **T036.** Run 47732514973, `scanned commit: 42057c10`: 84 goldens (28 targets × 3), all `unchanged`, the five `nix-closure-*` targets included.
