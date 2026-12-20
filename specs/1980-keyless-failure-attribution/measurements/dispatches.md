# SC-002: each class on a branch dispatch (T021)

2026-12-19, `ubuntu-latest`, sigstore 4.2.0.
- **Feature-branch runs:** commit `97c557e25`.
- **Temporary commits:** each sat on top of it, on a throwaway branch, deleted after reading.

Branch dispatches write no issues (#2081): every run below skipped both issue jobs. The class lines are the classifier's own output, which the `Classify` step also writes to the log.

| Class | Run | How | Control | Verdicts | Classifier output |
|---|---|---|---|---|---|
| `none` | 50489929288 | plain dispatch | skipped (suite passed) | 6 passed | `class=none`, `stage=` |
| `could-not-run` (`control`) | 50489941521 | `-f fulcio_url=http://127.0.0.1:9` | failure, `part=sign`; `services: ca=http://127.0.0.1:9 rekor=https://rekor.sigstage.dev (v1) tsa=none` | 6 failed (waybill could not reach the dead Fulcio) | `class=could-not-run`, `stage=control`, evidence ends `control: failure (part: sign)` |
| `could-not-run` (`trust-root`) | 50490159799 | `1980-dispatch-trust-root` (`d345df333`): `HTTPS_PROXY=http://127.0.0.1:9` on `verify_with`'s trust-root command only | success (signed and verified against staging) | t016, t017, t024 could-not-run (`trust-root`); m779_us1, t015, us2b passed | `class=could-not-run`, `stage=trust-root` |
| `waybill-defect` | 50490398975 | `1980-dispatch-defect` (`13370a8c8`): waybill signs its bytes plus one space, so the written document cannot verify | success | t016, t017, t024 failed; the other three passed | `class=waybill-defect`, `stage=` |

## What each run shows

- **none:** the trust-root command and `verify --offline` work on a runner for all six verify calls (t024: 1, t016: 2, t017: 3), including the two that expect a rejection.
- **could-not-run (control):** a rehearsal reads could-not-run because the control is pointed at the same dead Fulcio (FR-015, A3), and the summary names the control's failing part.
- **could-not-run (trust-root), SC-001:** the 2026-12-19 failure's shape. A verify call fails before checking waybill's signature, while the control passes. Only the per-call stage can attribute it: a whole-run control would have said the services worked.
- **waybill-defect:** a real signature defect, with a working control, reads waybill-defect.
- **The control, in the last two runs:** a full pass through `scripts/keyless-control.sh` (trust root, `jq` config, ambient-credential sign, offline verify) on a runner.

## Superseded runs

- **50489491823:** green, on `65fbd81cd`, before the classifier's output went to the log. Its steps were as above, but its class was readable only from the summary page.
- **50489503837:** the first rehearsal. Cancelled while pending, so it could be rerun with the class in the log.

# SC-004: the issue path on main (T026)

2026-12-19, main `37f369eb0` (#2082), `ubuntu-latest`. Unlike the branch dispatches above, runs on main may write issues.

| Run | How | Result |
|---|---|---|
| 50496625953 | rehearsal: `-f fulcio_url=http://127.0.0.1:9` | `class=could-not-run`, `stage=control`; control `services: ca=http://127.0.0.1:9 …`, `control: part sign failed`. Opened #2083, `[keyless] the keyless conformance check cannot run`, at 14:07:54Z; its run entry reads "Class: **could-not-run** (stage: control)". |
| 50496989543 | plain dispatch | green. Commented on #2083 ("Keyless conformance green as of 2026-12-19T14:11:50.315Z", with this run's link) and closed it at 14:11:51Z. |

The rehearsal's first entry is in the issue body, not a comment: the workflow opens a new issue with its run, and comments only when one is already open (see the issue's own footer). That is the path T026 exercised; a second could-not-run run would have commented instead.
