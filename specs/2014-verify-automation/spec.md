# Feature Specification: `make verify-local` and `make verify-pr` (#2198)

**Feature Branch**: `verify-automation`
**Created**: 2026-12-26
**Status**: Draft
**Input**: The maintainer (2026-12-26): "why like a project like swansong can easily do a make file that automates a lot of the pieces but you seem to not want to do similar."

## The problem, measured

Every spec ran the same checks in the same order, by hand, one command at a time:
- the gate;
- the local corpus diff;
- a fixture diff;
- a quality diff and the bands;
- then, on the PR: a dry-run review, mutations, one corpus regeneration run, one quality run, `corpus-regen-matches` and the PR's checks.

The scripts were copied per spec. The mutation runner's docstring names the 30 specs from 1983 to 2013 it was copied through unchanged, and the quality diff lived outside the repository.

Spec 2013's slips were all in that sequencing:
- **A stale build:** the quality census ran on a build from before the last code change.
- **Predictable gate failures:** two of its three gates failed on tests a pass over the tests near the change would have found in seconds (saved Helm baselines and the measured tag table).

## Clarifications

### Decided by default (agent), for review in the PR

- **D1, scripts only.** No gate, workflow, threshold or waybill behaviour changes. The scripts run what CLAUDE.md, CONTRIBUTING.md and `refreshing-corpus-goldens.md` already require, in their order.
- **D2, stop where later steps would measure the wrong thing.**
  - `verify-local` stops when the tests near the change or the gate fail.
  - `verify-pr` stops on any review finding, any surviving mutation, and a head that moved. A fix is a new commit, and a corpus run is evidence only for the head it scanned.
- **D3, report differences, don't judge them.** A corpus, fixture or quality difference is `DIFFERS`. Whether it was predicted is the spec's question, in its `predictions.md`. A band violation is `FAIL`, and a target this host can't measure is `UNMEASURED` (#2197).
- **D4, dispatch the way the goldens document says:** `-f branch=`, never `--ref`. Main's copy of each workflow runs, and each run is checked against the head by what it scanned.
- **D5, poll GitHub slowly.** Once each 20 to 120 seconds, and `gh run watch --interval 60`. Faster polling met the per-user rate limit (HTTP 403) twice on 2026-12-26.

## Requirements

- **FR-001**: `make verify-local [BASE=]` MUST run, in order:
  1. build the base and the head;
  2. the tests near the change;
  3. the gate;
  4. the local corpus diff;
  5. the fixture diff;
  6. the quality diff;
  7. the bands.

  It MUST write one line per step to `target/verify/summary.txt`.
- **FR-002**: `make verify-pr PR=` MUST run, in order:
  1. the head check;
  2. the dry-run review;
  3. the spec's mutations;
  4. the corpus regeneration run and the quality run;
  5. each run's scanned commit checked against the head;
  6. the PR's checks.

  It MUST write `target/verify-pr/pr-lines.md` with the measured lines.
- **FR-003**: Each step MUST record its tool's own positive signal (D2, D3), never the absence of an error.
- **FR-004**: The shared mutation runner, fixture diff and quality diff MUST replace the per-spec copies for new specs.

- **Amendment (2026-12-26), the linear order:** FR-001 and FR-002 are amended so that each step runs on a tree nothing after it will change (`docs/development/verify.md`, "The order is linear").
  - **FR-001:** `verify-local` runs the spec's mutations as step 4, after the gate. A survivor stops it.
  - **FR-002:** `verify-pr` no longer runs mutations. Its first step also requires `verify-local`'s summary on the same head. The review runs last, and only when every earlier step passed.
  - **Why:** in FR-002's first order, a mutation's new test, or a review's own fix, was a commit made after the review had read the tree. Spec 2017 took three review rounds this way (#2204): a traceback committed as evidence, three surviving mutations, and an unticked task for a step still running.

- **Amendment (2026-12-27), the target guard:** FR-001 gains a step 0, before the build. `verify-local` measures `target/` and the disk, and runs `cargo clean` when `target/` is over `WAYBILL_TARGET_MAX_GB` (default 40) or the disk is over `WAYBILL_DISK_MAX_PCT` (default 85%). The summary line is `target PASS` or `target CLEANED`, with both numbers. FR-002's `verify-local` check accepts `CLEANED`.
  - **Why:** after six specs in one session, `target/` reached 129 GB, with the disk at 99% (2026-12-26). The rule to clean at each spec boundary was written down, and it wasn't followed. A large `target/` slows every build and test, and a full disk breaks them.
  - **Measured:** `measurements/target-guard-check.sh`, the step's three cases in a scratch repo with a stub `cargo` (`target-guard-check.txt`).

- **Amendment (2026-12-28), cheapest first (spec 2022):** FR-001's order becomes target guard → static checks (`static`) → build → near tests → mutations → gate → scan budget (`budget`) → corpus diff, fixtures and quality diff → bands. A step that fails in seconds is no longer found after a build and the gate, and a surviving mutation is found before the gate. Each summary line gains a fourth field, the step's duration; FR-002 reads fields 1 to 3 and is unchanged.

- **Amendment (2026-12-29), fewer repeated steps (#2230):** FR-001's order becomes target guard → static checks → build → mutations → gate → scan budget → corpus diff, fixtures and quality diff → bands.
  - **FR-001, near tests removed:** the gate that follows runs every test.
  - **FR-001, static checks once:** `verify-local` hands the gate `WAYBILL_PREPR_STATIC_CHECKED`, the fingerprint of the tree they passed on (`scripts/verify/tree-fingerprint.sh`: HEAD, `git status --porcelain`, `git diff`). `pre-pr.sh` skips them only while the tree still has it, and logs `not run again`; called any other way, it runs them.
  - **D1 amended, for this amendment only:** the maintainer decided on 2026-12-29 to change one gate and one workflow, both listed below. The documents D1 points to now require both: CLAUDE.md, CONTRIBUTING.md's "Pre-PR gate" and `refreshing-corpus-goldens.md` are updated in the same PR. The scripts again run only what those documents require. No threshold and no waybill behaviour changes.
  - **D2 amended:** `verify-local` stops at the first failing step before the measurements (target guard, static checks, either build, mutations, gate, scan budget); the near tests are gone.
  - **FR-002:** the corpus dispatch passes `nix_closures` from `WAYBILL_NIX_CLOSURES` (`auto` or `always`). `public-corpus.yml` runs its three heavy nix-closure targets only on the nightly schedule or with `always`, no longer when a branch changes Nix or Haskell paths.
  - **Why:**
    - The near tests took 64–134 s. The gate's full run took 45–60 s after #2227.
    - The static checks took 22–24 s, and ran twice.
    - Over the 60 days to 2026-12-28, 30 of openai's 31 golden changes came with moat or shellcheck, which every run scans. So did 36 of slack-web's 37, counting slacklinker too.
    - A slacklinker `nix-realise` timeout caused 6 of the month's 27 failed corpus runs.
  - **Measured:** `verify-local` took 313–335 s over #2230's five rounds, against 387–598 s before. Test: `release_gates::pre_pr_skips_the_static_checks_only_for_this_trees_fingerprint`. A mutation that always skips fails it, and so does one that never skips.

- **Amendment (2026-12-29), the doc-impact report:** FR-001's step 0b runs the static checks, then `scripts/verify/doc-impact.py`, before the build. Its summary line is `doc-impact PASS` with its counts, and the report is `target/verify/doc-impact.txt`.
  - **What it lists:** each document line, under its section heading, that names something the branch changes: a changed file (path, basename or stem), an environment variable, workflow input or CLI flag a changed line adds or drops, a workflow input whose definition the branch edits, or a name removed from all code (`gone`). Lines the branch already edits, and history (`specs/`, `CHANGELOG.md`, `docs/development/spec-notes.md`, `docs/audits/`, `docs/design/`, `docs/research/`, `docs/migration/`, `.claude/`, `.specify/templates/`, and any path containing `/fixtures/` (`HISTORY` in the script)), are left out. It notes a code change with no `spec-notes.md` entry, and a change to this spec's scripts (`scripts/verify-local.sh`, `scripts/verify-pr.sh`, `scripts/verify/`, `scripts/pre-pr.sh`) without an edit to this spec.
  - **D1 holds:** a script change only. No gate, workflow, threshold or waybill behaviour changes. Its two notes check rules already written: CLAUDE.md's spec-notes entry for each spec, and this spec's dated amendments. The lines it lists are a report and require nothing.
  - **D2 amended:** `verify-local` also stops when the report does not run (a script error). Nothing the report lists stops it.
  - **D3 holds:** it lists names and lines. Whether a line is stale is the reader's question.
  - **FR-003:** its line counts the documents and names it searched, so a report that searched nothing reads `of 0 document(s)`.
  - **Why:** #2230 took seven rounds, and each review finding restarted verification. Rounds 1 to 3 each found one stale record: no spec-notes entry, CONTRIBUTING.md's pre-PR step list, then the goldens guide's dispatch commands. Round 5 found no amendment here, and round 6 found that amendment at odds with D1 and D2.
  - **Measured:** predicted before the run, on #2230's first commit (faf0094e2 against a5c878799): it lists CONTRIBUTING.md's "Pre-PR gate" and the goldens guide's quickstart dispatch line, and notes both missing records. All four held, in 43 lines in 13 of 79 documents. On round 5's head (2371cbf01) it notes the missing amendment. A conflict with a decision (round 6) is beyond it; its note says to read every decision first. It took 0.46–0.48 s on this branch and 2.88–3.05 s on #2230's first commit (3 runs each). Tests: `doc_impact::doc_impact_lists_lines_naming_changes_and_notes_the_missing_records` and `doc_impact::doc_impact_leaves_out_lines_the_branch_edits_and_records_it_kept`. Mutations: `measurements/mutations/mutations.py`, 7 of 7 killed by `make mutate SPEC=2014-verify-automation`. verify-local's step 2 finds that file only on a branch named `verify-automation`, so this branch ran it that way.

- **Amendment (2026-12-29), the review beside the runs:** FR-002's dry-run review starts once step 1 (the head and `verify-local`'s summary) passed, runs beside the corpus run, the quality run and the PR's checks, and is read after them. This replaces the 2026-12-26 amendment's "The review runs last, and only when every earlier step passed."
  - **The linear order holds:** the review still reads a head that `verify-local`, mutations included, passed, and nothing in `verify-pr` commits. A head that moves still stops the run. Goldens a regeneration run changed are a new commit, and so a new round.
  - **D2 holds:** `verify-pr` still fails on any review finding, a failed step and a head that moved. When a step fails, the summary also gives the review's result, so one round answers both.
  - **Why:** the maintainer decided on 2026-12-29 to stop re-reviewing after the checks. On #2233 the review took 230 s after the last check, of the 1,292 s from push to ready, and it read a head an early dry review had already read.
  - **Measured:** test `release_gates::verify_pr_reviews_beside_the_runs_and_reads_the_review_last`. The first PR verified with it measures the saving.

## Success criteria

- **SC-001**: `make verify-local` on this branch reports every step (`measurements/verify-local-first-run.txt`).
- **SC-002**: `make verify-pr` on this PR reports every step, or stops at the first that fails with its reason (`measurements/verify-pr.md`).
- **SC-003**: Spec 2015, the next spec, verifies with the two commands.

## Out of scope

- Landing. That is the maintainer's (kusari-sandbox/swansong#1341 proposes a delegated lane).
- The `xtask quality` tag-pin bug (#2197).
