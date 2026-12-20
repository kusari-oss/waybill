# Tasks: A failed keyless conformance run says why it failed by what it observed (spec 1980)

**Input**: `specs/1980-keyless-failure-attribution/` (spec, plan, research R1–R8, data-model, contracts, quickstart, measurements)

**Tests**: included. The spec requires each decision point to be mutation-testable, and each story's offline tests come first and fail before its implementation.

**Loop** (plan "Iteration and verification"):
- **After each task:** `cargo nextest run -p waybill --no-fail-fast --color never --test cisa_2026_signing --test keyless_attribution` plus `cargo clippy --workspace --all-targets`.
- **After each story:** one full `cargo nextest run --workspace --no-fail-fast --color never`, with nothing else building.
- **The gate:** once, at the end.
- **No corpus run:** no scanner code changes.

Script tasks also run `shellcheck`; workflow tasks also run `actionlint`.

**Fixed names used below**:
- **Keyless tests:** `m779_us1_workload_identity_signs`, `m809_t015_keyless_writes_document_and_sidecar_and_validates`, `m809_t024_signature_reference_is_inside_the_signed_document`, `m809_t016_signature_verifies_and_tamper_is_detected`, `m809_t017_two_formats_produce_two_correctly_associated_artifacts`, `us2b_keyless_fr016_info_log_fields_m222`.
- **Verdict directory variable:** `WAYBILL_KEYLESS_VERDICT_DIR`.
- **Titles:** `contracts/records.md`.

## Format: `[ID] [P?] [Story] Description`

## Phase 1: Setup

- [X] T001 Record the starting point in `specs/1980-keyless-failure-attribution/measurements/before.md`:
  - main's commit (`3a42a460`);
  - the SC-003 grep from `quickstart.md`, with its output (7 harness lines, 1 workflow line);
  - today's keyless job steps by name, and its outputs (`failure_class`).

---

## Phase 2: Foundational (blocks every story)

**Purpose**: the verdict record, the classifier, and the workflow plumbing that carries outcomes to it. Every story's class depends on all three.

### Tests (fail before T004 and T006)

- [X] T002 [P] Guard tests in `waybill-cli/tests/cisa_2026_signing.rs`, not `#[ignore]`d, running on every platform. Each case:
  - makes a `tempfile::tempdir()`;
  - builds `KeylessVerdict::new("<case>", Some(dir))` inside `std::thread::spawn`;
  - joins the thread, then reads `<dir>/<case>.verdict` (format: `contracts/verdict-record.md`).

  Cases:
  - **(a)** the file reads `verdict=started` while the guard is alive (read it from inside the thread before returning);
  - **(b)** a normal return gives `verdict=passed`;
  - **(c)** a `panic!` gives `verdict=failed`;
  - **(d)** `note_could_not_run("trust-root")` then `panic!` gives `verdict=could-not-run` and `stage=trust-root`;
  - **(e)** `KeylessVerdict::skipped("<case>", Some(dir))` gives `verdict=skipped`;
  - **(f)** with `None` for the directory, no file is written and nothing panics.

  Assert whole lines (`test=`, `verdict=`, `stage=`) and that `stage=` is absent unless could-not-run.
- [X] T003 [P] Create `waybill-cli/tests/keyless_attribution.rs` with `#![cfg(unix)]` and a module doc citing spec 1980 FR-007 and `contracts/attribution.md`.
  - **Helpers:**
    - `verdicts(&[(&str, &str, Option<&str>)]) -> TempDir` writes one `<test>.verdict` per entry;
    - `classify(setup, build, suite, control, dir) -> (i32, BTreeMap<String, String>, String)` runs `scripts/keyless-attribution.sh` (path from `CARGO_MANIFEST_DIR`'s parent) with `--summary <tmpfile>`, and returns the exit code, the parsed `key=value` stdout and the summary text.
  - **One test per rule,** asserting `class` and `stage`:
    1. build `failure` → could-not-run/`build`; setup `failure` → could-not-run/`setup`;
    2. suite `success`, six `passed` records → `none`, `stage` empty;
    3. suite `success` with one `skipped` → could-not-run/`gate`; suite `success` with no records → could-not-run/`suite`;
    4. suite `failure`, no records → could-not-run/`suite`; suite `cancelled` with a `started` record → could-not-run/`suite` (rule 4 before rule 6);
    5. control `failure` with a `failed` record → could-not-run/`control` (order: 5 before 6), and with `--control-part sign` the `evidence` ends `control: failure (part: sign)`;
    6. control `success` with a `failed` record → waybill-defect; with a `started` record → waybill-defect; with `verdict=bogus` → waybill-defect;
    7. control `success`, every failing record `could-not-run` → could-not-run/`trust-root`.
  - **Mixed run (clarify Q1):** `could-not-run` + `failed`, control `success` → waybill-defect, and `evidence` names both tests.
  - **Usage:** a missing `--suite` → exit 2 and empty stdout.
  - **Evidence:** the `evidence` line lists the tests by verdict and ends with `control: <outcome>`, and the summary contains the class.

### Implementation

- [X] T004 `KeylessVerdict` in `waybill-cli/tests/cisa_2026_signing.rs` (`contracts/verdict-record.md`):
  - **Fields:** `test: &'static str`, `dir: Option<PathBuf>`, `could_not_run: Cell<Option<&'static str>>`.
  - **`new`** writes `started`; **`note_could_not_run(&self, stage)`** sets the cell; **`skipped`** writes `skipped`.
  - **`Drop`** writes the final verdict: noted could-not-run, else `std::thread::panicking()` → `failed`, else `passed`. It then prints `KEYLESS VERDICT <test>: <verdict>[ (stage: <stage>)]` to stderr.
  - **Writes are atomic:** `tempfile::NamedTempFile::new_in(dir)`, write, then `persist(<dir>/<test>.verdict)`. A write error prints to stderr and never panics inside `Drop`.
  - **`keyless_gate(test)`** now returns `Option<KeylessVerdict>`, reading `WAYBILL_KEYLESS_VERDICT_DIR`. On each skip path it writes `skipped` before returning `None`.
  - **The six keyless tests** use `let Some(verdict) = keyless_gate("<full test fn name>") else { return; };`. Today's short names (`m809_t016`) become the full names, so a record's `test` matches its file.

  T002 passes.
- [X] T005 [P] Create `scripts/keyless-attribution.sh` (`#!/usr/bin/env bash`, compatible with bash 3.2, macOS's `/bin/bash`, because the macOS CI lanes run `keyless_attribution.rs`: no associative arrays, `mapfile`/`readarray`, `${v,,}` or `;&`; `set -u`; no `jq`; executable) per `contracts/attribution.md`:
  - **Parse** `--setup --build --suite --control --verdicts [--control-part] [--summary]`; a missing or unknown argument → a message on stderr, exit 2, nothing on stdout.
  - **Read** each `*.verdict` file's `verdict=` and `stage=` with `while IFS='=' read -r k v`.
  - **Apply rules 1–7** in order, then print `class=`, `stage=` and `evidence=` on stdout.
  - **With `--summary`,** append a Markdown block: the class, the stage, one line per verdict group, the control's outcome, and for could-not-run the sentence "The failing tests did not judge waybill in this run."

  Run `shellcheck scripts/keyless-attribution.sh`. T003 passes.
- [X] T006 Workflow plumbing in `.github/workflows/keyless-conformance.yml`, keyless job only:
  - **Checkout:** add `with: persist-credentials: false` (standing rule; today's checkout lacks it).
  - **`id: setup`** on "Install sigstore CLI".
  - **New step "Build keyless suite" (`id: build`):** `cargo test --workspace --test cisa_2026_signing --no-run`.
  - **"Run keyless suite":** add `WAYBILL_KEYLESS_VERDICT_DIR: ${{ runner.temp }}/keyless-verdicts` to its `env:`.
  - **Replace "Classify failure"** with a step (`id: classify`, `if: always()`) whose `env:` binds `SETUP`, `BUILD`, `SUITE` and `CONTROL` to `steps.<id>.outcome`. Bind `CONTROL: skipped` as a literal until T011 adds the control step (actionlint rejects a reference to a step id that does not exist).
    - Its `run:` is `scripts/keyless-attribution.sh --setup "$SETUP" --build "$BUILD" --suite "$SUITE" --control "$CONTROL" --verdicts "$RUNNER_TEMP/keyless-verdicts" --summary "$GITHUB_STEP_SUMMARY" >> "$GITHUB_OUTPUT"`.
    - No `${{ }}` inside `run:`.
  - **Job outputs:** `class`, `stage` and `evidence` from `steps.classify.outputs`. Keep `failure_class: ${{ steps.classify.outputs.class }}` for the old issue jobs until T016.
  - **"Upload log":** add `${{ runner.temp }}/keyless-verdicts/` to `path:`.

  Run `actionlint .github/workflows/keyless-conformance.yml`.

**Checkpoint**: T002 and T003 pass; clippy clean; actionlint and shellcheck clean.

---

## Phase 3: User Story 1 — a verifier that never checked the signature does not accuse waybill (P1) 🎯 MVP

**Goal**: each verify call loads the trust root as its own stage, verifies offline, and on a failed stage records could-not-run and fails (FR-001–FR-003; research R1–R3).
**Independent test**: the fake-verifier tests (T007) and classifier rule 7 (T003).

### Tests (fail before T008)

- [X] T007 [US1] Fake-verifier tests in `waybill-cli/tests/cisa_2026_signing.rs`, each `#[cfg(unix)]`, not ignored. Each writes an executable fake `sigstore` script in a tempdir. The script appends one line per invocation (`$1 $2 …` and `XDG_CACHE_HOME=$XDG_CACHE_HOME XDG_DATA_HOME=$XDG_DATA_HOME`) to a log path baked into it. It exits with the code the case sets for `plumbing` and for `verify`. Each case calls `verify_with(&fake, "id", "iss", &verdict, doc, bundle)` inside `std::thread::spawn`.
  - **(a)** `plumbing` exits 1: the thread panicked; the record says `could-not-run`/`trust-root`; the log has no `verify` line.
  - **(b)** `plumbing` 0, `verify` 1: returns `false`; no panic; the record says `passed` (the call itself does not fail the test).
  - **(c)** both 0: returns `true`. The `verify` line contains `--staging`, `verify identity` and `--offline`. Its `XDG_CACHE_HOME`/`XDG_DATA_HOME` equal the `plumbing` line's. Two calls in one test use different cache directories.

### Implementation

- [X] T008 [US1] In `waybill-cli/tests/cisa_2026_signing.rs`:
  - **Add `verify_with(verifier, identity, issuer, verdict, doc, bundle) -> bool`:**
    - It makes one `tempfile::tempdir()` and runs `<verifier> --staging plumbing update-trust-root` with `XDG_CACHE_HOME=<tmp>/cache` and `XDG_DATA_HOME=<tmp>/data`.
    - On a non-zero exit it calls `verdict.note_could_not_run("trust-root")`, then `panic!`s. The message says the verifier could not load its trust root, so waybill's signature was not checked, and includes the stage's stderr.
    - Otherwise it runs `<verifier> --staging verify identity --offline --bundle … --cert-identity … --cert-oidc-issuer … <doc>` with the same two variables and returns its success. On failure it prints the verifier's stdout and stderr, as today, with no class line.
  - **`sigstore_verify(verdict, doc, bundle) -> Option<bool>`** keeps reading `WAYBILL_SIGSTORE_BIN` and `expected_cert_identity()`, and delegates.
  - **Pass `&verdict`** at all six call sites (t024: 1, t016: 2, t017: 3).
  - **Delete `classify_failure`** and its call. Update the doc comments on `sigstore_verify` and above the removed function to cite spec 1980, and say why a rejection is only ever reported after a successful stage (research R3).

  T007 passes.
- [X] T009 [US1] Story checkpoint: one full `cargo nextest run --workspace --no-fail-fast --color never`, nothing else building. Record the `Summary` line here.
  - 2026-12-19: `Summary [ 570.009s] 11713 tests run: 11713 passed (1 slow), 63 skipped` (exit 0).

---

## Phase 4: User Story 2 — the verdict comes from a control, not from log words (P2)

**Goal**: after a failed suite, a control signs and verifies against the suite's own services; the classifier reads its outcome (FR-004–FR-008, FR-015; research R5).
**Independent test**: classifier rules 5 and 6 (T003); the control's own behaviour on the rehearsal and defect dispatches (T021).

- [X] T010 [P] [US2] Create `scripts/keyless-control.sh` (bash, `set -u`, executable) per `contracts/attribution.md`:
  - **Arguments:** `FULCIO_URL REKOR_URL WORKDIR CERT_IDENTITY CERT_ISSUER`, with `XDG_CACHE_HOME`/`XDG_DATA_HOME` under `WORKDIR`.
  - **Part `trust-root`:** `sigstore --staging plumbing update-trust-root`.
  - **Part `config`:** the `jq` filter from `measurements/runner-probe/probe-workflow.yml` P2, reading the cache's `trusted_root.json` and `signing_config.v0.2.json`. It writes `WORKDIR/config.json` and fails if the result has no `caUrls` or no v1 `rekorTlogUrls` entry.
  - **Part `sign`:** `sigstore --trust-config WORKDIR/config.json sign --bundle WORKDIR/control.sigstore.json WORKDIR/control.txt`. The file holds `waybill-fixture keyless control $GITHUB_RUN_ID`.
  - **Part `verify`:** `sigstore --staging verify identity --offline …` on the `trust-root` cache.
  - **On the first failing part,** print `part=<name>` on stdout and exit 1. Print `services: ca=<url> rekor=<url> (v1) tsa=none` to stderr after `config`, so a dispatch's log shows which services were used.

  Run `shellcheck`.
- [X] T011 [US2] In `.github/workflows/keyless-conformance.yml`:
  - **Add step "Control" (`id: control`)** after the suite step, with `if: always() && steps.run.outcome == 'failure'`.
    - `env:` binds `FULCIO_URL` and `REKOR_URL` with the same expressions as the suite step.
    - `run: scripts/keyless-control.sh "$FULCIO_URL" "$REKOR_URL" "$RUNNER_TEMP/keyless-control" "https://github.com/$GITHUB_WORKFLOW_REF" https://token.actions.githubusercontent.com >> "$GITHUB_OUTPUT"`.
  - **Classify step:** bind `CONTROL` to `steps.control.outcome` (replace T006's literal; a step whose `if:` is false reports `skipped`), and pass `--control-part "$CONTROL_PART"` with `CONTROL_PART: ${{ steps.control.outputs.part }}` bound in `env:`.
  - **Header comment:** cite spec 1980 beside spec 779.

  Run `actionlint`.
- [X] T012 [P] [US2] Wiring test in `waybill-cli/tests/keyless_attribution.rs`. It reads `.github/workflows/keyless-conformance.yml` as text (string containment, as `release_gates.rs` does) and asserts:
  - the classify step calls `scripts/keyless-attribution.sh` with all four outcomes;
  - the control step calls `scripts/keyless-control.sh` under `steps.run.outcome == 'failure'`;
  - no line of the file contains `grep -qiE`;
  - every `checkout` has `persist-credentials: false`.
- [X] T013 [US2] Story checkpoint: full `cargo nextest run --workspace`; record the `Summary` line.
  - 2026-12-19: `Summary [ 528.311s] 11718 tests run: 11718 passed (1 slow), 63 skipped` (exit 0).

---

## Phase 5: User Story 3 — the record says which kind, and so does the run (P3)

**Goal**: two titles, the old one retired, comments that name the stage, and a green run that closes everything (FR-010–FR-014; `contracts/records.md`).
**Independent test**: T015's wiring assertions; the issue path itself only after merge (T026).

- [X] T014 [US3] Rewrite `report-failure` in `.github/workflows/keyless-conformance.yml` per `contracts/records.md`:
  - **Condition:** `if: !cancelled() && needs.keyless.outputs.class != 'none' && !inputs.dry_run && github.ref_name == github.event.repository.default_branch`.
  - **`env:`** `CLASS`, `STAGE` and `EVIDENCE` from `needs.keyless.outputs`.
  - **The script, in order:**
    - an empty `CLASS` → `could-not-run`, with stage `classification` and evidence `the classifier reported no class`;
    - close the retired title with the supersede comment;
    - open or comment on the class's own title, with the run comment and body from the contract;
    - never touch the other class's issue.
- [X] T015 [US3] Rewrite `report-success`:
  - **Condition:** `if: needs.keyless.result == 'success' && needs.keyless.outputs.class == 'none' && !inputs.dry_run && github.ref_name == github.event.repository.default_branch`.
  - **The script** closes any open issue under each of the three titles, with the green comment.
  - **Extend T012's wiring test:** the two live titles and the retired title appear, both issue jobs keep the default-branch guard, and `report-success` requires `class == 'none'`.
- [X] T016 [US3] Remove the `failure_class` job output and any remaining reference to it. Run `actionlint`. Run `git grep -n failure_class -- .github` and expect no output.
- [X] T017 [US3] Story checkpoint: full `cargo nextest run --workspace`; record the `Summary` line.
  - 2026-12-19: `Summary [ 519.896s] 11720 tests run: 11720 passed (1 slow), 63 skipped` (exit 0).

---

## Phase 6: Polish, verification and the PR

- [X] T018 [P] Amend `specs/779-signing-identity-shapes/spec.md` (FR-017):
  - **FR-014:** a failure is classified from outcomes as could-not-run or waybill-defect.
  - **FR-015a:** one record per class.
  - **SC-007:** the class is readable from the run summary.

  Each amended item ends `(Amended by spec 1980.)`, and US2 acceptance scenario 3 points to spec 1980.
- [X] T019 [P] Add spec 1980's note at the top of "Recent Changes" in `docs/development/spec-notes.md`:
  - the files changed, with the functions (`KeylessVerdict`, `verify_with`, `sigstore_verify`, `keyless_gate`);
  - the two scripts;
  - the workflow's new steps;
  - the titles.
- [X] T020 Run the SC-003 grep from `quickstart.md`: expect no output. Also run `git grep -n -E 'classify_failure|OUTAGE_MARKERS|"50[234]"|"timeout"|FAILURE CLASS' -- waybill-cli/tests/cisa_2026_signing.rs .github/workflows/keyless-conformance.yml scripts/` and expect no output (on main it matches 10 lines, all in `classify_failure`). Record both in `measurements/before.md` as "after".
- [X] T021 SC-002, each class once on a branch dispatch (quickstart table). Push the feature branch first.
  - **`none`:** dispatch the feature branch.
  - **`could-not-run` (`control`):** dispatch the feature branch with `-f fulcio_url=http://127.0.0.1:9`.
  - **`could-not-run` (`trust-root`):** create `1980-dispatch-trust-root` from the feature branch, plus one commit that adds `.env("HTTPS_PROXY", "http://127.0.0.1:9")` to `verify_with`'s stage command only, and dispatch it.
  - **`waybill-defect`:** create `1980-dispatch-defect` with one commit that changes the written document after signing in `waybill-cli/src/sbom/signer.rs`, and dispatch it.

  For each, record in `measurements/dispatches.md`:
  - the run id;
  - the summary's class, stage and evidence;
  - for the control runs, the `services:` line.

  Then delete both throwaway branches, remotely and locally.
- [X] T022 Gate, once: `./scripts/gate.sh --expect '>>> all pre-PR checks passed\.' --expect '^ +Summary \[ *[0-9.]+s\] [1-9][0-9]* tests? run: [1-9][0-9]* passed( \([0-9]+ slow\))?(, [0-9]+ skipped)?$' prepr -- ./scripts/pre-pr.sh`. Record `GATE_RESULT` and the `Summary` line.
  - 2026-12-19 on `80846e9d0`: `GATE_RESULT=pass`; `Summary [ 616.539s] 11720 tests run: 11720 passed (2 slow), 63 skipped`; 3 doctest suites `ok`, 0 failed. (A first run failed at `check-held-temp-paths.py` on a test that dropped its temp dir in the statement taking its path; fixed in `80846e9d0`.)
- [X] T023 Commit (with `Assisted-by: Claude:claude-opus-5-5`), push, and open the PR "Spec 1980: a failed keyless run says why it failed by what it observed (#2080)".
  - Its body carries the dispatch table from T021 and the plan-time correction (all-skipped runs are no longer green).
  - It ends with the attribution line.
  - "Refs #2080" (already closed), never "Closes".
- [X] T024 Mutations, after the PR opens, one at a time, reverting with `cp` (plan "Mutations"):
  - the guard's precedence (could-not-run over failed; failed on panic);
  - `verify_with` returning `false` instead of panicking on a failed stage;
  - dropping `--offline`;
  - giving `verify` its own cache;
  - each classifier rule's condition, swapping rules 5 and 6, and swapping rules 2 and 3.

  Each must fail a named test. Record the results in `measurements/mutations.md`.
- [X] T025 Close-out: re-verify each ticked task's claim against the diff (a task can be unimplemented, not unticked), and check that the spec's SC-001 to SC-006 each have their evidence recorded.

  - **2026-12-19, at `c1ce06f4c`.** Each ticked claim was checked against the diff. Where the code differs from the task text:
    - **T006:** the classify step now writes its output through `tee -a "$GITHUB_OUTPUT"` under `pipefail`, not `>>`, so a dispatch's class is in the log (commit `97c557e25`, after the first green run).
    - **T010:** the `jq` call reads the cache files with `--slurpfile` rather than `--argjson "$(cat …)"`; the filter is the same.
    - **T021:** the defect commit made waybill sign its bytes plus one space, rather than change the document after signing; the effect, a signature that cannot verify the written document, is the same.
    - **T022:** the gate ran on `80846e9d0`. The one later code change, a test in `c1ce06f4c`, was checked with clippy and its test file; the PR's CI runs the full suite.
  - **Success criteria:**
    - **SC-001:** run 50490159799 (`could-not-run`, `trust-root`, control passed).
    - **SC-002:** `measurements/dispatches.md`, all four classes.
    - **SC-003:** `measurements/before.md`, "After".
    - **SC-004:** two distinct titles, by construction and `wiring_issue_titles_two_live_and_one_retired`. Observed on the issue list only after merge (T026).
    - **SC-005:** `wiring_no_pull_request_trigger`.
    - **SC-006:** the summary's content is tested offline (`a_could_not_run_summary_says_…`, `evidence_lists_…`), and the step writes it to `$GITHUB_STEP_SUMMARY`. The rendered summary page was not viewed: the API does not expose it, so the dispatch evidence is the same three lines in the log.
## Post-merge (needs Mike's approval; writes issues)

- [X] T026 On main:
  - a rehearsal dispatch, `-f fulcio_url=http://127.0.0.1:9`, opens `[keyless] the keyless conformance check cannot run`, whose comment names stage `control`;
  - a plain dispatch then closes it.

  Record both run ids in `measurements/dispatches.md`.

---

## Dependencies

- **Phase 1** → **Phase 2** (T002–T006) → the stories.
- **US1** (T007–T009) needs T004 (the guard). **US2** (T010–T013) needs T005 and T006. **US3** (T014–T017) needs T006's outputs. US1, US2 and US3 touch different parts and can proceed in that order or interleaved; US2 and US3 both edit the workflow, so T011 and T014–T016 run one at a time.
- **T021** (dispatches) needs every story. **T022** (gate) follows T021 so the gate runs on the final tree. **T024** follows the PR.

## Parallel opportunities

- **T002 and T003** (different files, tests only).
- **T004 and T005** (harness vs script).
- **T010 and T012** (script vs test).
- **T018 and T019** (docs).

## Implementation strategy

- **MVP = Phase 2 + US1:** that alone turns the 2026-12-19 failure into could-not-run (classifier rule 7), and closes the crash-passes-a-negative-check hole.
- **US2** removes the remaining dependence on error text: waybill's own signing failing against a dead service.
- **US3** makes the two classes visible in the issue list.

All three land in one PR.
