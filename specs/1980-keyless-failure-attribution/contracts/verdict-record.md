# Contract: the keyless test verdict record

Written by the keyless test harness (`waybill-cli/tests/cisa_2026_signing.rs`). Read by `scripts/keyless-attribution.sh`. Nothing else reads it.

## Where

- When `WAYBILL_KEYLESS_VERDICT_DIR` is set, each keyless test writes `<test>.verdict` in that directory. `<test>` is the test function's name.
- When it is unset, no file is written. The verdict still goes to stderr (below), so a developer running the suite locally sees it.
- Every write replaces the file atomically (a temporary file in the same directory, then a rename). A reader never sees a half-written record.

## Format

UTF-8 `key=value` lines, one key per line, in this order:

```text
test=m809_t016_signature_verifies_and_tamper_is_detected
verdict=could-not-run
stage=trust-root
```

| Key | Values | Present |
|---|---|---|
| `test` | the test function's name, matching the file name | always |
| `verdict` | `started`, `passed`, `failed`, `could-not-run`, `skipped` | always |
| `stage` | `trust-root` | only with `could-not-run` |

Readers MUST treat an unknown `verdict` value as `failed`, and a missing or unreadable file as no record.

## Lifecycle

| When | Written |
|---|---|
| the gate skips the test | `skipped` |
| the gate admits the test | `started` |
| a verify call's trust-root stage fails | the guard notes `could-not-run`, `stage=trust-root`; the call then panics |
| the guard drops, with could-not-run noted | `could-not-run` |
| the guard drops during a panic, nothing noted | `failed` |
| the guard drops on a normal return, nothing noted | `passed` |
| the process dies before the guard drops | nothing more: the file stays `started` |

## stderr line

Each final write also prints one line to stderr:

```text
KEYLESS VERDICT m809_t016_signature_verifies_and_tamper_is_detected: could-not-run (stage: trust-root)
```

The line is for people. The classifier reads the files, never the log.

## Invariants

- A test that records `could-not-run` fails. The verify call panics after noting it, so the test cannot pass (spec FR-002).
- A verify call that returns `Some(false)` ran the trust-root stage successfully first. Rejection is never reported for a call that could not run (research R3).
- No verdict is derived from the wording of any error (FR-008).
