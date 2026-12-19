# Data Model: keyless failure attribution

Nothing here is persisted beyond one workflow run, except the issues (Record).

## Stage

The parts of a keyless test or the control whose outcome is observed on its own.

| Stage | Where | Outcome source |
|---|---|---|
| `setup` | workflow step: install the verifier | step outcome |
| `build` | workflow step: `cargo test --no-run` for the keyless suite | step outcome |
| `suite` | the suite step failed but wrote no verdict record: no keyless test started | record count |
| `gate` | a keyless test's gate skipped it (no keyless opt-in, or no credential) | `skipped` record |
| `trust-root` | inside each verify call: `plumbing update-trust-root` in the call's cache | exit status |
| `control` | workflow step: `scripts/keyless-control.sh` | step outcome (it fails if any of its own four parts fails) |
| `classification` | the classifier never reported | empty `class` output |

Signing and the offline verify are not separate stages. A failure there is a test failure after its checks ran (rule 6), unless the control fails (rule 5).

## Test verdict

One per keyless test, written by the harness's guard (format: `contracts/verdict-record.md`).

| Field | Values | Rule |
|---|---|---|
| `test` | the test function's name | — |
| `verdict` | `started`, `passed`, `failed`, `could-not-run`, `skipped` | see transitions |
| `stage` | `trust-root` | present only with `could-not-run` |

Transitions (written by the guard):

```text
gate skips ───────────────────────────────▶ skipped
gate passes ─▶ started ─┬─ a verify call's trust-root stage fails ─▶ could-not-run (stage=trust-root); the test then panics
                        ├─ the test panics ─▶ failed
                        ├─ the test returns ─▶ passed
                        └─ the process dies ─▶ (stays started) ── read as failed
```

A recorded could-not-run wins over `failed` when the test then panics, which it always does (R3).

## Control outcome

`success`, `failure`, or `skipped` (the suite step did not fail, so no control ran). It exists only after a failed suite step (FR-004, FR-005).

## Run class

Derived once, by `scripts/keyless-attribution.sh`, using the first rule that applies (FR-007):

| # | Condition | Class | Evidence stage |
|---|---|---|---|
| 1 | setup or build step not `success` | `could-not-run` | `setup` / `build` |
| 2 | suite step `success`, at least one record, every record `passed` | `none` | — |
| 3 | suite step `success` otherwise (a record `skipped`, or no record) | `could-not-run` | `gate` / `suite` |
| 4 | suite step cancelled, or failed with no record | `could-not-run` | `suite` |
| 5 | control `failure` | `could-not-run` | `control` |
| 6 | a record `failed` or `started` | `waybill-defect` | — |
| 7 | otherwise (every failing record `could-not-run`) | `could-not-run` | `trust-root`; `suite` if no record failed at all |

The evidence always lists every record by verdict, so a mixed run's could-not-run tests appear beside the failure that set the class.

## Record (issue)

| Class | Title | Opened | Commented | Closed |
|---|---|---|---|---|
| `waybill-defect` | `[keyless] waybill keyless signing failed conformance` | first defect run | later defect runs | a green run |
| `could-not-run` | `[keyless] the keyless conformance check cannot run` | first could-not-run run | later could-not-run runs | a green run |
| retired | `[keyless] Sigstore keyless conformance failing` | never | never | any default-branch run |

Only default-branch runs, without `dry_run`, read or write records (FR-014).
