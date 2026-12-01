# Tasks: Should each GHC compiler's whole boot-library set be components?

**Input**: `specs/1674-whole-boot-set/` (plan.md, spec.md, research.md R1–R6, data-model.md, contracts/probe-record.md, quickstart.md)
**Tests**: requested by the spec (positive and negative controls, mutation test, invariant), under outcome B only.

US1 decides the outcome. Tasks marked **[B only]** run if T009's record names B or C (revised 2026-11-30: C now adds the set scoped by evidence, FR-011). Otherwise write "skipped: outcome (x)" against each one.

## Phase 1: Setup

- [X] T001 Add a branch-only `runtime-capture` job to `.github/workflows/public-corpus.yml`. On x86_64-linux, for each closure target (moat, openai, shellcheck, slack-web, slacklinker) at its corpus pin, it:
  - runs `nix build` on the selected output the reader uses, with `--option allow-import-from-derivation` as the reader passes it;
  - writes `nix path-info -r --json ./result` to `<target>.path-info.json`;
  - writes `nm --defined-only` over every ELF file under every runtime path to `<target>.nm.txt`, prefixing each line with its file path;
  - writes the `id:` line of every `package.conf.d/*.conf` under each GHC output in the closure (both compilers) to `<target>.unit-ids.txt`;
  - uploads all three as `runtime-capture-<target>`.

  Accept a `nostrip` dispatch input that overrides the selected output with `dontStrip = true` (research R3).

  A failed or timed-out build must still upload a `<target>.status` file naming the failure. Use SHA-pinned actions and least permissions (memory `feedback_github_actions_security`).
- [X] T002 Dispatch T001 on this branch. Download each artifact into a fresh empty directory under the scratchpad, and enumerate every file in each artifact rather than trusting job names (memory `feedback_a_green_run_can_report_an_untested_sha`). Record the run id, each file's sha256, and each target's build status for `measurements/whole-set.md`.

## Phase 2: Foundational

- [X] T003 Write `specs/1674-whole-boot-set/measurements/whole_set.py` to the contract in `contracts/probe-record.md`, with Python 3 stdlib only. It:
  - builds the R1 sets per C219 compiler, read from each `nix-closure-*` golden's `cdx.json`;
  - forms the R2 groups, re-walking `ghc_boot_dependencies.tsv` for the spec 1655 group, never classifying from C203, and walking nested components;
  - leaves every existing component's purl, version and edges out of its own output, so it has no way to change them;
  - fills the R3 runtime fields from the captures: the compiler output's basename is in the path-info set, and `linked_into` comes from the z-encoded unit `id` (from `<target>.unit-ids.txt`) plus `_`, matched in the nm lines. This covers unversioned wired-in ids, with no name list. Any field without a capture is `not-measured`;
  - runs the R4 OSV querybatch with paging, the spec 1655 control, and the `base`/`process` positive control. It exits non-zero if the positive control is empty.
- [X] T004 Positive control for the probe, run offline: its spec 1655 group must reproduce the reachable counts moat 11, openai 8, shellcheck 10, slack-web 12, slacklinker 9 (spec 1655's `shared-purls-before.txt`/`reach-before.txt`). If it doesn't, fix the probe before going further.
- [X] T005 Positive control for symbol matching: on one capture, confirm that `base`'s unit-id prefix is found in the main executable's nm output, since every Haskell executable links `base`. If no symbols are found (the binary is stripped), re-dispatch T001 with `nostrip` and repeat. If the control still fails, record `linked_into` as `not-measured`.

## Phase 3: User Story 1 — the question is answered by measurement (P1)

**Independent test**: re-running quickstart.md over the recorded inputs reproduces `measurements/whole-set.md`, and its positive control lists at least one advisory.

- [X] T006 [US1] Run the probe offline over main's goldens and the T002 captures. Save the raw output, dated and with the input sha256s, in `specs/1674-whole-boot-set/measurements/whole-set.md`.
- [X] T007 [US1] Run the probe with `--osv`. Append the raw output, the OSV page counts and the positive-control IDs to `measurements/whole-set.md`. If the positive control comes back empty, re-run; never record a void run.
- [X] T008 [US1] Resolve each advisory ID with `GET /v1/vulns/<id>`, and record whether the exact version in the row is in its affected ranges (spec assumption: a match on another version doesn't count). Advisory IDs appear only in the record, never in code or goldens (FR-007).
- [X] T009 [US1] Name the outcome in `measurements/whole-set.md` using the research R6 table, and quote the deciding rows. If any target is `not-measured`, the outcome is `undecided`.
- [X] T010 [US1] Update `specs/1674-whole-boot-set/research.md` R3 with the result: is the compiler output ever in the runtime closure, and are boot libraries linked statically? Turn each inference label into "measured" or keep it, as the evidence supports.

- [X] T010a [US1] Extend the probe to read `<target>.links.txt` (from the revised capture, run 46524391950): per neither-group library, `needed_by` and `imported_by` from files outside any compiler output, and `defined_in` from the `nostrip` nm lines (also excluding compiler outputs). Control: `base` must show evidence on every built target, or the field is `not-measured`. Classify each as linked / present-only / absent per R7.

**Checkpoint**: report the per-library evidence classes to the user before Phase 4. Draft the bootstrap-only Cabal follow-up issue for approval. Done 2026-11-30: filed as #1759; the user chose the `required` + C203 shape (FR-011 as revised), so the producer reads no ELF and T012's fixture has two shapes, not three (contract table).

## Phase 4: User Story 2 — build-only boot libraries appear (P2) [B only]

**Independent test**: `cargo nextest run -p waybill --test whole_boot_set` passes on the branch and fails on main, and I14 passes on all five closure goldens. The fixture covers all three evidence shapes in `contracts/probe-record.md`.

- [X] T011 [P] [US2] [B only] Implement I14 per `contracts/probe-record.md` in `waybill-cli/tests/corpus_harness_195/invariants/checks/whole_boot_set.rs`, and register it where I12/I13 are registered (grep `bootstrap_only_build`). It identifies the subjects from C219 and the tables, not from C203. It checks each added library's scope against its evidence shape (contracts/probe-record.md table) in all three formats, including CycloneDX `evidence.identity.methods[].confidence`.
- [X] T012 [P] [US2] [B only] Write `waybill-cli/tests/whole_boot_set.rs` with the fixture `waybill-cli/tests/fixtures/nix_closure_whole_boot_set/`, following the `NixStub` pattern from `tests/bootstrap_only_reach.rs`. The fixture uses `waybill-fixture-*` libraries and one project compiler whose table set includes a library nothing reaches, a stub runtime closure holding the compiler output, and one stub ELF that `NEEDED`s one library, so all three shapes appear. The test asserts the post-fix shape in all three formats, with `assert_parity`. Run it before the fix and confirm it fails.
- [X] T013 [US2] [B only] Widen spec 1655's reachable-boot-library producer in `waybill-cli/src/scan_fs/package_db/nix/haskell_packages/` (grep `boot_dependencies`) to emit every library of the C219 project compiler's set, selected by compiler role and runtime-closure membership (FR-005), scoped per FR-011 with the C203 values from the contract. Link evidence comes from the closure tier's existing binary read; if it has none, that is a design question for the user before coding. Bootstrap compilers stay unchanged unless T009 recorded a match only there. Add the C203 value to the catalog doc together with its extractor (memory `feedback_sbom_format_mapping_extractor_gate`). Add unit tests.
- [X] T014 [US2] [B only] Negative controls in `waybill-cli/tests/whole_boot_set.rs`: a closure with no GHC, and a non-closure Haskell scan. Each must be byte-identical to the same scan with the widening bypassed (SC-005).
- [X] T015 [US2] [B only] Mutation test: restore the pre-change selection with `copyfile`, confirm T012 and the unit tests fail, then revert with `copyfile` plus `utime` and rebuild. Record the result in `measurements/whole-set.md`.

## Phase 5: Polish & close-out

- [X] T016 Remove the T001 job, and confirm `git diff main -- .github/workflows/public-corpus.yml` is empty.
- [X] T017 Run the gate:
  `./scripts/gate.sh --expect '>>> all pre-PR checks passed\.' --expect '^ +Summary \[ *[0-9.]+s\] [1-9][0-9]* tests? run: [1-9][0-9]* passed( \([0-9]+ slow\))?(, [0-9]+ skipped)?$' prepr -- ./scripts/pre-pr.sh`
  Quote `GATE_RESULT`, the Summary line, and the doctest result lines.
- [X] T018 [B only] Regenerate goldens through the `public-corpus.yml` dispatch only. Verify with a masked, `LC_ALL=C sort`ed diff that churn is confined to the five `nix-closure-*` targets, that every other file is byte-identical (enumerate all of the artifact's files), and that every changed line is explained by the record. Also confirm that, on the masked diff, no existing component's purl, version or edge changed (FR-006). Then run I14, I12 and I13 over the regenerated goldens.
- [X] T019 Add a 1674 line by hand to `CLAUDE.md` Recent Changes, naming the outcome and its counts. Don't run `update-agent-context.sh`.
- [X] T020 Close-out: verify each task's claim against the tree (memory `feedback_a_task_can_be_unimplemented_not_unticked`). Commit with only an `Assisted-by: Claude:claude-opus-5-5` trailer and open one PR. Its body says `Refs #1709, #1708, #1696` (or `Fixes #1709` under A or B), has no session links or tool comparisons, and ends with the drafting line. Under A, the PR holds the probe, the record, the research update and the CLAUDE.md line.

## Dependencies

- T001 → T002. T003 → T004 → T005. T002 and T005 must both finish before T006 → T007 → T008 → T009 → T010, followed by the user checkpoint.
- Phase 4 runs only under B: T011 and T012 in parallel, then T013, then T014 and T015.
- Phase 5 comes after the checkpoint (A or C) or after Phase 4 (B).

## Parallel examples

- Setup and foundational: write the probe (T003) while the capture job (T001/T002) runs in CI.
- US2: write I14 (T011) and the fixture (T012) at the same time; they're different files.

## Implementation strategy

The MVP is US1, the record. Under A or C it is the whole deliverable, and the CI build in T001 is the main risk. If a target can't be built in CI, the outcome is `undecided` and I report it to you rather than guessing.

## Close-out notes (2026-11-30)

- T012: "fails before the fix" was shown by mutation (selection disabled, T015) rather than by checking out main, since the fixture's runtime listing needs the stub-nix harness at the branch.
- T014: the non-closure negative control is the golden diff, not a test: 79 of 88 regenerated golden files are byte-identical, including every non-closure target and nix-closure-shellcheck/-slacklinker.
- T018: run 46539876129 (regen, branch head 0e3cea57), artifact `corpus-goldens-regen`, 88 files enumerated; 9 differ, all under nix-closure-moat/-openai/-slack-web. CycloneDX: +8/+6/+7 components (exactly the probe's neither lists), 0 removed, 0 existing components changed, +30/+23/+26 edges each touching an added component; document changes are `waybill:cpe-coverage` and `waybill:graph-completeness-reason` counts only. I12, I13 and I14 pass on all five closure goldens. The I7 self-test's copy of `is_explained` lacked milestone 966's C218 arm and failed on the refreshed moat golden; the arm was added to the copy.
- T017: `GATE_RESULT=pass`, `Summary [ 132.322s] 9470 tests run: 9470 passed (1 slow), 56 skipped`.
