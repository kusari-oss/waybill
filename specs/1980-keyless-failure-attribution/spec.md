# Feature Specification: A failed keyless conformance run says why it failed by what it observed (#2080)

**Feature Branch**: `1980-keyless-failure-attribution`
**Created**: 2026-12-19
**Status**: Draft
**Input**: User description: a failed keyless conformance run says why it failed by what it observed, not by words in its log (#2080; m779 FR-014, FR-015a, SC-007). Measured on 2026-12-19 with sigstore 4.2.0, after #2081.

## Context

The scheduled keyless conformance suite (m779 User Story 2) signs with waybill against Sigstore staging and verifies each signature with an independent verifier. When it fails, m779 requires the record to say whether the cause was an external outage or a waybill defect (FR-014, FR-015a, SC-007).

Today that classification is a search of the run's log for network words: `connection refused`, `timeout`, `503` and so on. A failure whose log holds none of them is labelled `waybill-defect`.

On 2026-12-19 (run 50458154908) that label was wrong. The verifier crashed while loading staging's trust root, before it read waybill's signature, and the record (#2080) said **waybill-defect**. The crash's own text (a validation error on an empty trust-root file) contains no network word, so the search could never have called it anything else.

Spec 896 already solved the same problem for the eBPF canary. It attributes a failure by the outcome of a control, never by which step failed or by error text (m896 FR-003a, FR-003b). This spec applies that rule to the keyless suite.

## Measured starting point (2026-12-19, sigstore 4.2.0)

Measured on macOS unless stated. Re-derive at plan time.

| What | Observation |
|---|---|
| Run 50458154908 | The verifier raised a validation error on an empty `trusted_root.json` while loading its trust configuration. The record said `waybill-defect`. |
| Cause | Parallel verifier processes filling one trust-root cache read each other's half-written files. Fixed by #2081 (one cache per verify call). Shared cache: 7 of 60 failed per pass. One cache per process: 0 of 60. |
| A whole-run control | Serial verifies sharing one cache failed 0 of 60. A control run on its own would have passed that morning, so a control alone cannot attribute a failure that happens inside one verify call. |
| The trust-root stage on its own | The verifier's own trust-root refresh can run as a separate step. With staging reachable it exits 0 and fills the call's cache, and a following verify on that cache reaches bundle parsing. With staging unreachable (a dead proxy), it exits 1 after retries. |
| Two classifiers | The test harness prints a verdict into the log (`classify_failure`, `waybill-cli/tests/cisa_2026_signing.rs`). The workflow searches the log again to set the record's label. The two word lists differ: the harness also matches `connection reset` and `tls handshake`. |
| Bare `503`/`502`/`504` | No misfire in the failed run's 913 suite lines or the branch run's 861, once GitHub's line timestamps are removed (`.5031234Z` matches `503`). Not shown impossible. |
| A control on other endpoints | Measured during clarify, with an unsigned test token: the verifier's `--trust-config`, given staging's own configuration with its signing URLs replaced by `127.0.0.1:9`, sent signing to `127.0.0.1:9` (connection refused). With `--staging`, or staging's configuration unchanged, staging's signing service answered `400` (it rejected the test token). So the control can be pointed at the services the dispatch inputs name. Run twice, same result; probe in `measurements/trust-config-endpoints/`. |
| A branch run closed the record | #2080 was closed at 08:34 UTC by a green run of the fix's branch, before the fix landed. Fixed by #2081 (only default-branch runs write to the record). |

## Clarifications

### Session 2026-12-19 (specify)

The input's four questions for clarify have informed defaults, recorded under Assumptions (A1 to A4) for `/speckit-clarify` to confirm or change. One further case the input's rule did not settle is recorded as A5.

### Session 2026-12-19 (clarify)

- Q: A run holds a test that could not run, a test that ran and failed, and a passing control. What class is it? → A: waybill-defect. The ran-and-failed test is evidence about waybill; the summary lists the could-not-run test too (FR-007, A5).
- Q: How do the dispatch inputs that rehearse an outage work with a control? → A: The control uses the same services the inputs name, through a trust configuration with those endpoints, so only waybill differs between the suite and the control, and a rehearsed outage reads could-not-run (FR-015, A3).
- Q: One record with the class in each comment, or one record per class? → A: One per class, under two titles, each deduplicated on its own, as m896 does. Today's title is retired (FR-011, FR-011a, A2).
- Q: One could-not-run class, or one per stage that failed? → A: One class and one record. The summary and each comment name the stage that failed: a test's trust-root load, the control, or a setup step. No cause beyond the stage is claimed, since that would need error text (FR-010, FR-012, A1).
- Q: The control runs minutes after the suite fails, so a brief outage can recover first and the night reads waybill-defect. Accept, or run the control every night alongside the suite? → A: Accept. The control runs only after a failure (FR-005, A4).

### Plan-time correction 2026-12-19

- A run whose keyless tests all skip (no credential) passes the suite step, so it read as green and could close an open record. FR-007 now needs every test to record a pass before a run is green (rule 2); otherwise it is could-not-run (rule 3). Found while writing the data model; flagged for review.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - A verifier that never checked the signature does not accuse waybill (Priority: P1)

A maintainer opens the keyless record after a failed night. On 2026-12-19 the verifier crashed before reading waybill's signature, and the record said waybill was at fault. It must instead say that the check could not run, so that failure did not judge waybill.

**Why this priority**: this is the failure that happened. A false defect label sends a maintainer hunting for a bug that does not exist; repeated, it teaches them to ignore the label, and then a real defect is ignored too.

**Independent Test**: on a branch dispatch, make staging unreachable for the verifier alone and confirm that the run reports could-not-run, naming the verify calls that could not load their trust root.

**Acceptance Scenarios**:

1. **Given** a verify call whose trust root cannot be loaded, **When** the suite runs, **Then** that test fails (never passes, never skips), the verify is not attempted, and the run output records that this call could not run.
2. **Given** a run whose only failures are verify calls that could not load their trust root, **When** it is classified, **Then** the class is could-not-run, whether or not a control passes.
3. **Given** the trust root loads and the verifier then rejects waybill's signature, **When** it is classified, **Then** that failure is evidence about waybill, not could-not-run.

---

### User Story 2 - The verdict comes from a control, not from log words (Priority: P2)

When the suite fails for a reason other than a verify call that could not run, something independent of waybill checks whether staging works at that moment. If it does not, the failure is not waybill's to answer for. If it does, waybill is the remaining explanation.

**Why this priority**: it replaces the word search everywhere. Without it, waybill's own signing failing against an unreachable service still depends on the wording of an error.

**Independent Test**: a branch dispatch with a temporary commit that breaks waybill's signature reports waybill-defect with a passing control. A branch dispatch with the service unreachable for both waybill and the control reports could-not-run.

**Acceptance Scenarios**:

1. **Given** a failed suite, **When** the workflow continues, **Then** a control signs and verifies a small file against the same signing and transparency services the suite used, with the runner's own credential and without waybill.
2. **Given** the control fails, **When** the run is classified, **Then** the class is could-not-run.
3. **Given** the control passes and a test failed after its checks could run, **When** the run is classified, **Then** the class is waybill-defect.
4. **Given** any run, **When** it is classified, **Then** no step reads the wording of an error, in the harness or in the workflow.
5. **Given** the suite passes, **When** the run finishes, **Then** no control runs.

---

### User Story 3 - The record says which kind, and so does the run (Priority: P3)

A maintainer scanning the issue list can tell "the check could not run" from "waybill is broken" without opening either, and a branch dispatch shows its classification in the run summary without writing to any record.

**Why this priority**: the classification is only useful if it reaches the reader. It depends on User Stories 1 and 2 for a correct class.

**Independent Test**: dispatch each class on a branch and read the run summary. On the default branch, confirm that the two kinds open under different titles and that a green run closes both.

**Acceptance Scenarios**:

1. **Given** a could-not-run failure on the default branch, **When** it is reported, **Then** the record's title differs from the waybill-defect title, and it says that the failing tests did not judge waybill.
2. **Given** a waybill-defect record is open, **When** a later run could not run, **Then** the defect record stays open, and the could-not-run kind is recorded separately.
3. **Given** consecutive failures of one kind, **When** each is reported, **Then** one record of that kind exists, with a comment per run.
4. **Given** a green run on the default branch, **When** it finishes, **Then** every open record of either kind is closed.
5. **Given** a run on any branch, **When** it finishes, **Then** its summary page states the class, and for a failure, the evidence it rests on: which tests could not run, which ran and failed, and the control's outcome.

---

### Edge Cases

- **Mixed run:** one test could not load its trust root, another ran and failed, and the control passed. See Assumption A5: the run is waybill-defect, and the summary lists the could-not-run tests too.
- **The suite never started:** the toolchain, the verifier install or the build failed before any test ran. Nothing was learned about waybill, so the class is could-not-run, and the report names the step that failed. A build failure of waybill's own code also shows on the default branch's CI, which judges it.
- **Both the control and waybill fail, and waybill has a real defect:** classified could-not-run for that run, as m896 classifies a failure affecting both builds. The next run with a working service reports the defect.
- **A transient outage that recovers before the control runs:** the control passes, and the failure is labelled waybill-defect. See Assumption A4.
- **The control itself has a defect** (for example, a verifier release that cannot sign): it fails every time and every failure reads could-not-run. The could-not-run record says the failing tests did not judge waybill, and its streak of consecutive comments is visible. Escalation for long streaks is out of scope here (the shared escalation action).
- **No identity can be obtained:** the tests skip (m779 FR-013), so the suite step passes. That is not a green run: nothing was checked, so it reads could-not-run (FR-007 rule 3) and closes no record. Today it reads green and would close an open record. A control that cannot obtain the runner's credential fails, so it also reads could-not-run.
- **A rehearsal:** the dispatch inputs point waybill at a dead signing service. The control uses the same services (Assumption A3), fails, and the run reads could-not-run, which is what a rehearsal exists to show.
- **A verify call whose trust root loads, but which then cannot reach the transparency service** during verification: it ran past the stage this spec separates. The control decides, as for any other failure after the trust root loaded.

## Requirements *(mandatory)*

### Functional Requirements

**Each verify call**

- **FR-001**: Every verify call in the keyless suite MUST load the verifier's trust root as a separate stage, in the call's own cache, before it verifies.
- **FR-002**: When that stage fails, the call MUST record that it could not run, MUST NOT attempt the verify, and the test MUST fail. It MUST NOT pass or skip.
- **FR-003**: Each test's outcome MUST be recorded in the run output in a structured form, as one of: passed, could not run (with the stage that failed), or failed after its checks ran. The form is derived from stage outcomes, never from the wording of an error.

**The control**

- **FR-004**: When the suite fails, the workflow MUST run a control: an independent signer and verifier sign and verify a small file against the same signing and transparency services the suite used, with the runner's own credential, without waybill.
- **FR-005**: The control MUST NOT run when the suite passes.
- **FR-006**: The control's outcome MUST be recorded in the run output.

**Attribution**

- **FR-007**: A run MUST be classified from outcomes only, by the first rule that applies:
  1. a setup or build step failed, so no keyless test could start → could-not-run;
  2. the suite passed and every keyless test recorded that it passed → none;
  3. the suite passed otherwise (a test skipped, or none recorded a verdict) → could-not-run;
  4. the suite was cancelled (a timeout or a manual cancel), or failed with no keyless test recording a verdict → could-not-run;
  5. the control failed → could-not-run;
  6. a failing test did not record could-not-run → waybill-defect;
  7. every failing test recorded could-not-run → could-not-run.

  Only a recorded could-not-run verdict moves a failing test out of rule 6. A test that failed without recording a verdict counts as having failed after its checks ran, the direction A4 accepts. A green run needs a positive record from every test (rule 2), so a run whose tests all skipped cannot close a record.

- **FR-008**: Classification MUST NOT read the wording of an error, in the test harness or in the workflow. The existing word lists are removed.
- **FR-009**: The class written into the run output and the class that labels the record MUST come from one determination, so they cannot disagree.
- **FR-010**: Every run MUST state its class, and for a failure the evidence it rests on, in the run's summary page. This includes branch dispatches that do not write to records.

**Records**

- **FR-011**: The two failure classes MUST be reported under distinct titles, each deduplicated on its own, and both MUST be able to be open at once (as m896 FR-004a, FR-004b).
- **FR-011a**: Today's single title, "[keyless] Sigstore keyless conformance failing", MUST be retired. A record still open under it when this lands MUST be closed, with a comment naming the two titles that replace it.
- **FR-012**: A could-not-run record MUST say that the run's failing tests did not judge waybill (as m896 FR-004c: a report silent on that reads as a verdict on waybill), and each of its comments MUST name the stage that failed (data-model "Stage"): a setup step, the build, the suite (no test started, or cancelled), a test's gate (skipped), a test's trust-root load, the control, or the classifier itself.
- **FR-013**: A green run MUST close every open keyless record of either class. A failed run MUST NOT close a record of the other class.
- **FR-014**: A run on any branch other than the default MUST NOT write to records, and a dry run MUST NOT write to any (as #2081).

**Rehearsal**

- **FR-015**: When the dispatch inputs name other signing or transparency services, the control MUST use those same services, so that a rehearsed outage reads could-not-run.

**Unchanged and amended contracts**

- **FR-016**: The suite MUST stay on its schedule plus dispatch, and pull requests MUST NOT be gated on Sigstore (m779 FR-015, SC-008).
- **FR-017**: m779's FR-014, FR-015a and SC-007 MUST be amended to state the outcome-based classes and to cite this spec.

### Key Entities

- **Stage outcome**: whether one stage of a test succeeded: loading the trust root, signing, verifying.
- **Test verdict**: one per keyless test, derived from its stage outcomes: passed, could not run (and which stage), or failed after its checks ran.
- **Control outcome**: whether the independent sign-and-verify against the same services succeeded. It exists only for a failed suite.
- **Run class**: none, could-not-run, or waybill-defect, derived from the test verdicts, the control outcome and whether any test ran (FR-007).
- **Record**: the persistent, assignable issue for one failure class, opened on the first failure of that class, commented on for later ones, and closed by a green run.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: A verify call that fails before checking waybill's signature is classified could-not-run in 100% of observed cases, and never waybill-defect. Today: 1 of 1 such failures was labelled waybill-defect (run 50458154908).
- **SC-002**: Each class is observed once on a branch dispatch before the pull request opens, and the run summary shows it:
  - a green run (class none, no control run);
  - could-not-run, with staging unreachable for the verifier only;
  - could-not-run, by rehearsal, with the suite and the control pointed at an unreachable service;
  - waybill-defect, from a temporary commit that breaks the signature, dropped before the pull request.
- **SC-003**: Zero error-text patterns remain in the suite's classification, in the harness or the workflow. Today there are two lists, of 9 and 11 patterns.
- **SC-004**: A maintainer scanning the issue list tells a could-not-run record from a waybill-defect record by title alone.
- **SC-005**: Pull requests stay ungated on Sigstore: the suite has no pull-request trigger and no required check depends on it (m779 SC-008 unchanged).
- **SC-006**: A run's class and its evidence are readable from the run's summary page, without opening the log (m779 SC-007, amended).

## Assumptions

Defaults for the input's questions, each confirmed in clarify:

- **A1 (labels, confirmed in clarify):** one could-not-run class, whatever the cause (staging, the verifier, the credential or setup). The report names the stage that failed; the cause behind a stage is not claimed, since telling staging from the verifier would need error text. m896 uses one canary-fault title for every cause.
- **A2 (records, confirmed in clarify):** one record per class, under two titles, as m896 does (FR-011). m779 FR-015a's "consecutive failures of the same kind" reads naturally as one record per kind. Today's title is retired (FR-011a).
- **A3 (rehearsal, confirmed in clarify):** the control uses the services the dispatch inputs name (FR-015). A control is a control only if it differs from the suite in one variable, waybill; pointed at real staging while the suite is pointed elsewhere, it differs in two. The verifier signs against the services a trust configuration names (measured locally; confirm on a runner).
- **A4 (transient outages, confirmed in clarify):** an outage that recovers before the control runs is labelled waybill-defect, and that is accepted. A false defect costs a look; a false could-not-run hides a defect for as long as it repeats. Running the control every night alongside the suite was rejected: it costs a staging signature and a job on every green night.
- **A5 (mixed runs, confirmed in clarify):** a run holding both a test that could not run and a test that failed after its checks ran, with a passing control, is waybill-defect. The input's rule ("any call could not run → could not run") would have labelled it could-not-run and hidden the defect. The summary lists both kinds of test.

Other assumptions:

- The independent verifier can sign with the runner's ambient credential, without a browser or a supplied token. That is documented behaviour; confirm on a runner at plan time.
- The trust-root stage needs no new tool: the pinned verifier (sigstore 4.2.0) can refresh its trust root as its own command (measured locally; confirm on a runner).
- Zero new Cargo dependencies, and the verifier stays pinned at 4.2.0.
- A green run proves both that the check can run and that waybill passes, so it closes both records (FR-013).

## Out of Scope

- Moving the lane to the shared escalation action (`docs/development/scheduled-lane-escalation.md`), including escalation of long could-not-run streaks.
- The eBPF canary.
- waybill's signing itself.
