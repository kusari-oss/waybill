# Tasks: Should each GHC compiler's whole boot-library set be components?

**Input**: `specs/1674-whole-boot-set/` (plan.md, spec.md, research.md R1–R6, data-model.md, contracts/probe-record.md, quickstart.md)
**Tests**: requested by the spec (positive and negative controls, mutation test, invariant), under outcome B only.

US1 decides the outcome. Tasks marked **[B only]** run only if T009's record names B. Otherwise write "skipped: outcome (x)" against each one.

## Phase 1: Setup

- [ ] T001 Add a branch-only `runtime-capture` job to `.github/workflows/public-corpus.yml`. On x86_64-linux, for each closure target (moat, openai, shellcheck, slack-web, slacklinker) at its corpus pin, it:
  - runs `nix build` on the selected output the reader uses, with `--option allow-import-from-derivation` as the reader passes it;
  - writes `nix path-info -r --json ./result` to `<target>.path-info.json`;
  - writes `nm --defined-only` over every ELF file under every runtime path to `<target>.nm.txt`, prefixing each line with its file path;
  - writes the `id:` line of every `package.conf.d/*.conf` under each GHC output in the closure (both compilers) to `<target>.unit-ids.txt`;
  - uploads all three as `runtime-capture-<target>`.

  Accept a `nostrip` dispatch input that overrides the selected output with `dontStrip = true` (research R3).

  A failed or timed-out build must still upload a `<target>.status` file naming the failure. Use SHA-pinned actions and least permissions (memory `feedback_github_actions_security`).
- [ ] T002 Dispatch T001 on this branch. Download each artifact into a fresh empty directory under the scratchpad, and enumerate every file in each artifact rather than trusting job names (memory `feedback_a_green_run_can_report_an_untested_sha`). Record the run id, each file's sha256, and each target's build status for `measurements/whole-set.md`.

## Phase 2: Foundational

- [ ] T003 Write `specs/1674-whole-boot-set/measurements/whole_set.py` to the contract in `contracts/probe-record.md`, with Python 3 stdlib only. It:
  - builds the R1 sets per C219 compiler, read from each `nix-closure-*` golden's `cdx.json`;
  - forms the R2 groups, re-walking `ghc_boot_dependencies.tsv` for the spec 1655 group, never classifying from C203, and walking nested components;
  - leaves every existing component's purl, version and edges out of its own output, so it has no way to change them;
  - fills the R3 runtime fields from the captures: the compiler output's basename is in the path-info set, and `linked_into` comes from the z-encoded unit `id` (from `<target>.unit-ids.txt`) plus `_`, matched in the nm lines. This covers unversioned wired-in ids, with no name list. Any field without a capture is `not-measured`;
  - runs the R4 OSV querybatch with paging, the spec 1655 control, and the `base`/`process` positive control. It exits non-zero if the positive control is empty.
- [ ] T004 Positive control for the probe, run offline: its spec 1655 group must reproduce the reachable counts moat 11, openai 8, shellcheck 10, slack-web 12, slacklinker 9 (spec 1655's `shared-purls-before.txt`/`reach-before.txt`). If it doesn't, fix the probe before going further.
- [ ] T005 Positive control for symbol matching: on one capture, confirm that `base`'s unit-id prefix is found in the main executable's nm output, since every Haskell executable links `base`. If no symbols are found (the binary is stripped), re-dispatch T001 with `nostrip` and repeat. If the control still fails, record `linked_into` as `not-measured`.

## Phase 3: User Story 1 — the question is answered by measurement (P1)

**Independent test**: re-running quickstart.md over the recorded inputs reproduces `measurements/whole-set.md`, and its positive control lists at least one advisory.

- [ ] T006 [US1] Run the probe offline over main's goldens and the T002 captures. Save the raw output, dated and with the input sha256s, in `specs/1674-whole-boot-set/measurements/whole-set.md`.
- [ ] T007 [US1] Run the probe with `--osv`. Append the raw output, the OSV page counts and the positive-control IDs to `measurements/whole-set.md`. If the positive control comes back empty, re-run; never record a void run.
- [ ] T008 [US1] Resolve each advisory ID with `GET /v1/vulns/<id>`, and record whether the exact version in the row is in its affected ranges (spec assumption: a match on another version doesn't count). Advisory IDs appear only in the record, never in code or goldens (FR-007).
- [ ] T009 [US1] Name the outcome in `measurements/whole-set.md` using the research R6 table, and quote the deciding rows. If any target is `not-measured`, the outcome is `undecided`.
- [ ] T010 [US1] Update `specs/1674-whole-boot-set/research.md` R3 with the result: is the compiler output ever in the runtime closure, and are boot libraries linked statically? Turn each inference label into "measured" or keep it, as the evidence supports.

**Checkpoint**: stop and report the outcome to the user before Phase 4. Under C, draft the defect issue for approval, with the drafting line and no tool comparisons, and skip to Phase 5.

## Phase 4: User Story 2 — build-only boot libraries appear (P2) [B only]

**Independent test**: `cargo nextest run -p waybill --test whole_boot_set` passes on the branch and fails on main, and I14 passes on all five closure goldens.

- [ ] T011 [P] [US2] [B only] Implement I14 per `contracts/probe-record.md` in `waybill-cli/tests/corpus_harness_195/invariants/checks/whole_boot_set.rs`, and register it where I12/I13 are registered (grep `bootstrap_only_build`). It identifies the subjects from C219 and the tables, not from C203. It checks the CycloneDX marker, that SPDX 2.3 has no `DEPENDS_ON` into the subject, and that SPDX 3 has no runtime-scoped `dependsOn` into it.
- [ ] T012 [P] [US2] [B only] Write `waybill-cli/tests/whole_boot_set.rs` with the fixture `waybill-cli/tests/fixtures/nix_closure_whole_boot_set/`, following the `NixStub` pattern from `tests/bootstrap_only_reach.rs`. The fixture uses `waybill-fixture-*` libraries and one project compiler whose table set includes a library nothing reaches. The test asserts the post-fix shape in all three formats, with `assert_parity`. Run it before the fix and confirm it fails.
- [ ] T013 [US2] [B only] Widen spec 1655's reachable-boot-library producer in `waybill-cli/src/scan_fs/package_db/nix/haskell_packages/` (grep `boot_dependencies`) to emit every library of the C219 project compiler's set, selected by compiler role (FR-005), with the R5 markers and a new C203 value. Bootstrap compilers stay unchanged unless T009 recorded a match only there. Add the C203 value to the catalog doc together with its extractor (memory `feedback_sbom_format_mapping_extractor_gate`). Add unit tests.
- [ ] T014 [US2] [B only] Negative controls in `waybill-cli/tests/whole_boot_set.rs`: a closure with no GHC, and a non-closure Haskell scan. Each must be byte-identical to the same scan with the widening bypassed (SC-005).
- [ ] T015 [US2] [B only] Mutation test: restore the pre-change selection with `copyfile`, confirm T012 and the unit tests fail, then revert with `copyfile` plus `utime` and rebuild. Record the result in `measurements/whole-set.md`.

## Phase 5: Polish & close-out

- [ ] T016 Remove the T001 job, and confirm `git diff main -- .github/workflows/public-corpus.yml` is empty.
- [ ] T017 Run the gate:
  `./scripts/gate.sh --expect '>>> all pre-PR checks passed\.' --expect '^ +Summary \[ *[0-9.]+s\] [1-9][0-9]* tests? run: [1-9][0-9]* passed( \([0-9]+ slow\))?(, [0-9]+ skipped)?$' prepr -- ./scripts/pre-pr.sh`
  Quote `GATE_RESULT`, the Summary line, and the doctest result lines.
- [ ] T018 [B only] Regenerate goldens through the `public-corpus.yml` dispatch only. Verify with a masked, `LC_ALL=C sort`ed diff that churn is confined to the five `nix-closure-*` targets, that every other file is byte-identical (enumerate all of the artifact's files), and that every changed line is explained by the record. Also confirm that, on the masked diff, no existing component's purl, version or edge changed (FR-006). Then run I14, I12 and I13 over the regenerated goldens.
- [ ] T019 Add a 1674 line by hand to `CLAUDE.md` Recent Changes, naming the outcome and its counts. Don't run `update-agent-context.sh`.
- [ ] T020 Close-out: verify each task's claim against the tree (memory `feedback_a_task_can_be_unimplemented_not_unticked`). Commit with only an `Assisted-by: Claude:claude-opus-5-5` trailer and open one PR. Its body says `Refs #1709, #1708, #1696` (or `Fixes #1709` under A or B), has no session links or tool comparisons, and ends with the drafting line. Under A, the PR holds the probe, the record, the research update and the CLAUDE.md line.

## Dependencies

- T001 → T002. T003 → T004 → T005. T002 and T005 must both finish before T006 → T007 → T008 → T009 → T010, followed by the user checkpoint.
- Phase 4 runs only under B: T011 and T012 in parallel, then T013, then T014 and T015.
- Phase 5 comes after the checkpoint (A or C) or after Phase 4 (B).

## Parallel examples

- Setup and foundational: write the probe (T003) while the capture job (T001/T002) runs in CI.
- US2: write I14 (T011) and the fixture (T012) at the same time; they're different files.

## Implementation strategy

The MVP is US1, the record. Under A or C it is the whole deliverable, and the CI build in T001 is the main risk. If a target can't be built in CI, the outcome is `undecided` and I report it to you rather than guessing.
