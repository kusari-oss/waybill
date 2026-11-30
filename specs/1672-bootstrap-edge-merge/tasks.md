# Tasks: A runtime package attributed only to the bootstrap compiler

**Input**: `specs/1672-bootstrap-edge-merge/` (plan.md, spec.md, research.md R1–R7, data-model.md, contracts/i13-invariant.md, quickstart.md)
**Tests**: requested by the spec (SC-002, SC-004, SC-005).

US1 decides which branch of research R6 (a, b or c) US2 implements. Tasks marked **[branch a]**, **[branch b]** or **[branch c]** apply only when T006's record names that branch. Skip the others, and write "skipped: record names (x)" against each.

## Phase 1: Setup

- [X] T001 Add a branch-only `closure-capture` job to `.github/workflows/public-corpus.yml`. For moat, shellcheck and openai at their corpus pins, it runs the reader's argv `nix derivation show -r --option allow-import-from-derivation <policy> <pinned-clone-copy>#packages.x86_64-linux.default`, then `nix path-info -r --json` over the selected outputs with `|| true`. Each result is uploaded as `closure-capture-<target>` (`<target>.drv.json`, `<target>.path-info.json`). The job follows the SHA-pinned-action and least-permission defaults (memory `feedback_github_actions_security`).
- [X] T002 (recorded in `measurements/os-string-builds.md`, not a separate `captures.md`) Dispatch the T001 job on this branch. Download each artifact into a fresh empty directory under the scratchpad. Check the moat capture's sha256 against the control `898fcdd3…44ab` (memory `reference_stub_nix_closure_repro`). Write the run id, every capture's sha256, and whether path-info answered to `specs/1672-bootstrap-edge-merge/measurements/captures.md`.

## Phase 2: Foundational

- [X] T003 Write `specs/1672-bootstrap-edge-merge/measurements/os-string-builds.py` (Python 3 stdlib only, runs as `python3 -I -B`, argv `<drv.json> [<path-info.json>]`). For every derivation whose name matches `os-string-*`, it emits:
  - the derivation path and version;
  - its GHC: the `inputs.drvs` key whose name matches `ghc-<ver>` or `ghc-binary-<ver>`, with the same rule as `waybill-cli/src/scan_fs/package_db/nix/haskell_packages/closure_compilers.rs`;
  - every derivation listing it in `inputs.drvs`, with that consumer's own GHC;
  - out-path runtime membership, or `not measured`.

  It also prints the GHC 9.10.3 row for `os-string`, from `waybill-cli/src/scan_fs/package_db/nix/haskell_packages/ghc_boot_libraries.tsv`, or `absent`. The probe reads the closure only, never waybill output (FR-001).
- [X] T004 Give the probe a positive control: run it against the darwin stand-in `specs/1423-nix-runtime-scope/measurements/nix-behaviour/q6-out/shellcheck.drv-closure.json` and its `utf8-string` entries, which should show two builds, one per GHC (research R1). If it can't reproduce R1, fix the probe before going further.

## Phase 3: User Story 1 — the cause is measured (P1)

**Independent test**: `measurements/os-string-builds.md` exists, is reproducible from T002's captures and T003's probe, and names (a), (b) or (c) with the rows that decide it.

- [X] T005 [US1] Run T003 over the moat, shellcheck and openai captures. Save the raw outputs, dated and with the input sha256s, in `specs/1672-bootstrap-edge-merge/measurements/os-string-builds.md`.
- [X] T006 [US1] In the same file, name the hypothesis using the research R6 table and quote the deciding rows. openai is the control: say whether its `os-string` builds differ from moat's and shellcheck's, and why its golden is clean.
- [X] T007 [US1] (done by instrumenting `static_link_set`; see os-string-builds.md "Why it read as runtime") FR-002 trace. Run the stub-nix repro (memory `reference_stub_nix_closure_repro`) against the moat capture on main, once as it is. Then run it twice more, each with one producer of edges disabled through a temporary local change, reverted with `copyfile` plus `utime`:
  - `closure/graph.rs::relationships`;
  - `closure_identity::emit_declared_edges`.

  Record which producer emits each incoming and outgoing edge of `os-string@2.0.10` in `measurements/os-string-builds.md`.
- [X] T008 [US1] Update `specs/1672-bootstrap-edge-merge/research.md` R4 with the result, and keep the inference labels on anything not measured.

**Checkpoint**: stop and report the hypothesis to the user before Phase 4.

## Phase 4: User Story 2 — runtime components reach only their own compiler's packages (P1)

**Independent test**: `cargo nextest run -p waybill --test bootstrap_only_reach` passes on the branch and fails on main. I13 passes on all five closure goldens.

- [X] T009 [P] [US2] Implement I13 per `contracts/i13-invariant.md` in `waybill-cli/tests/corpus_harness_195/invariants/checks/bootstrap_only_reach.rs`, with kind `runtime-component-reaches-only-bootstrap-libraries`. Reuse `is_bootstrap_boot_library` and `cdx_carries_non_runtime_marker`, and evaluate SPDX 2.3 and SPDX 3 the way `bootstrap_boot_scope.rs` (I12) does.
- [X] T010 [US2] Register I13 in `waybill-cli/tests/corpus_harness_195/invariants/checks/mod.rs` (or wherever I12 is registered; grep `bootstrap_boot_scope`). Then run it against the five current goldens and confirm it **fails** on moat and shellcheck with `os-string@2.0.10`. That's the positive control; record the output in `measurements/os-string-builds.md`.
- [X] T011 [P] [US2] Write `waybill-cli/tests/bootstrap_only_reach.rs`: a stub-nix closure fixture shaped like the T006 record, with `waybill-fixture-*` package names, two GHCs (`ghc-9.10.3`, `ghc-binary-9.8.4`), and scans in CycloneDX, SPDX 2.3 and SPDX 3 with `assert_parity`. It asserts the post-fix shape for the chosen branch. Use the stub pattern from `waybill-cli/tests/closure_members.rs::stub_script`. Run it on this branch before the fix and confirm it fails (SC-004).
- [X] T012 [US2] (skipped: record names (b), traced in R8) **[branch a]** Fix how `ClosureCompilers.by_member` is filled in `waybill-cli/src/scan_fs/package_db/nix/haskell_packages/closure_compilers.rs`, so each member records the compiler of every derivation that builds it, read from `inputs.drvs`. Add unit tests in the same file.
- [X] T013 [US2] **[branch b]** Fix the producer T007 named (`waybill-cli/src/scan_fs/package_db/nix/closure/graph.rs` or `waybill-cli/src/scan_fs/package_db/nix/haskell_packages/closure_identity.rs`). The consumer's edge should target the `(name, version)` that its own compiler built or shipped. When that compiler has none, leave the edge and log at debug level. Decide by `GhcRelease`, never by name (FR-003). Add unit tests.
- [X] T014 [US2] (skipped: record names (b), traced in R8) **[branch c]** Declare the moat and shellcheck I13 cells in `waybill-cli/tests/corpus_harness_195/invariant-declarations.toml`, with `measurements/os-string-builds.md` as the reason. The T011 fixture pins the current behaviour instead of a fix.
- [X] T015 [US2] Mutation test: restore the pre-fix line(s) from T012 or T013 by `copyfile`, confirm T011 and the unit tests fail, then revert with `copyfile` plus `utime` and rebuild. Record the result in `measurements/os-string-builds.md`. Skip this for branch c.

## Phase 5: User Story 3 — nothing else moves (P1)

**Independent test**: the golden diff is confined to what the record explains, and the negative controls are byte-identical.

- [X] T016 [P] [US3] (done via the regenerated goldens: openai, slack-web, slacklinker and every non-closure target byte-identical; 7 of 88 files differ, 6 of them installed) Negative controls in `waybill-cli/tests/bootstrap_only_reach.rs`: a closure with one GHC, and a non-closure Haskell scan. Each one's output is compared with the same scan with the fix bypassed, or with a committed expectation, and must be byte-identical (SC-005).
- [X] T017 [US3] Run the gate:
  `./scripts/gate.sh --expect '>>> all pre-PR checks passed\.' --expect '^ +Summary \[ *[0-9.]+s\] [1-9][0-9]* tests? run: [1-9][0-9]* passed( \([0-9]+ slow\))?(, [0-9]+ skipped)?$' prepr -- ./scripts/pre-pr.sh`
  Quote `GATE_RESULT`, the Summary line, and the doctest result lines.
- [X] T018 [US3] Regenerate goldens through the `public-corpus.yml` dispatch only, leaving out the #1738 element in `waybill-cli/tests/fixtures/public_corpus/hpack-hs-temporal-sdk/spdx-3.json`. Verify with a masked, `LC_ALL=C sort`ed diff (memory `feedback_verify_golden_churn_normalized`) that churn is confined to moat and shellcheck, that openai, slack-web and slacklinker are byte-identical, and that every changed line is explained in `measurements/os-string-builds.md` (SC-003). Enumerate all the artifact's files and don't rely on the job name.
- [X] T019 [US3] Run I13 and I12 over the regenerated goldens and confirm both pass on all five closure targets (SC-002). For branch c, confirm the declared cells instead.

## Phase 6: Polish

- [X] T020 Remove the T001 capture job from `.github/workflows/public-corpus.yml` and confirm `git diff main -- .github/workflows/public-corpus.yml` is empty.
- [X] T021 Add a 1672 line by hand to `CLAUDE.md` Recent Changes, stating the measured cause and the counts. Don't run `update-agent-context.sh`, which truncates that section.
- [X] T022 Close-out: verify each task's claim against the tree (memory `feedback_a_task_can_be_unimplemented_not_unticked`). Then commit with only an `Assisted-by: Claude:claude-opus-5-5` trailer, and open the PR. The PR body says `Refs #1751, #1708`, has no session links or tool comparisons, and ends with the drafting line.

## Dependencies

- T001 → T002 → T005. T003 → T004 → T005.
- T005 → T006 → T007 → T008, and there is a user checkpoint before Phase 4.
- Phase 4: T009 and T011 can run in parallel. T010 depends on T009. Run T012, T013 or T014 for the chosen branch, after T011 has failed. T015 comes after the fix.
- Phase 5: T016 can run alongside T015. Then T017 → T018 → T019.
- Phase 6 comes after T019.

## Parallel examples

- US2: write I13 (T009) and the fixture (T011) at the same time; they're different files.
- US3: write the negative controls (T016) during the mutation run (T015).

## Implementation strategy

The MVP is US1: the record and its hypothesis. It's a deliverable in its own right, and it decides how much of US2 exists. Branch c ends US2 at T014, with no production code change.
