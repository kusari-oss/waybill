# Research: A failed keyless conformance run says why it failed by what it observed

All measurements on 2026-12-19 with sigstore 4.2.0. Local ones on macOS; runner ones on `ubuntu-latest` through a throwaway branch (`1980-runner-probe`, deleted after reading), runs 50485569048 and 50485653119. The probe workflow and both runs' result lines are in `measurements/runner-probe/`. The first run stopped after P5 because GitHub runs `bash -e` and P6 fails on purpose; the second adds `set +e` and ran all eight.

## R1. The trust-root stage is its own command

**Decision**: each verify call first runs `sigstore --staging plumbing update-trust-root` with the call's own `XDG_CACHE_HOME` and `XDG_DATA_HOME`. Its exit status is the stage's outcome.

**Evidence**:
- Runner P1 and P4: exit 0 in both runs; the cache then holds `trusted_root.json` and `signing_config.v0.2.json`.
- Runner P8: with `HTTPS_PROXY` pointing at a dead port, exit 1 in 0 s.
- Locally: the same, exit 1 after retries.

**Alternatives considered**:
- Load the trust root through the Python API (`ClientTrustConfig.staging()`). Rejected: the harness would need the verifier's Python interpreter, and the CLI already exposes the stage.
- Read the verifier's error text. Rejected by FR-008.

## R2. Verification runs offline, after the stage

**Decision**: the verify itself runs `sigstore --staging verify identity --offline` on the cache the stage just filled. The network is confined to the stage, so a verify that fails afterwards failed on the bundle, the document or the identity.

**Evidence**:
- **Code (sigstore 4.2.0):** `--offline` reaches `_get_trust_config` → `ClientTrustConfig.staging(offline=True)`, and `offline` changes only the trust-root refresh (`TrustUpdater`). `Verifier` is built the same way with or without it.
- **Locally:** an online verify on a warm cache still went to the network, requesting `17.root.json` through the dead proxy. So without `--offline`, the verify step would depend on the network a second time.
- **Runner P4:** an offline verify of a real staging bundle exits 0.
- **Runner P5:** the same verify with the network blocked exits 0.
- **Runner P6:** the same bundle against a changed file exits 1.

**Constraint found**: offline mode with an empty cache does not fail. `TrustUpdater` copies the `trusted_root.json` embedded in the wheel into the cache and uses it unverified (code). That root can be stale. So the harness MUST NOT run the verify when the stage failed (FR-002), or it would verify against whatever the wheel shipped.

**Cost (inference, not measured):** each call previously refreshed the trust root inside its online verify. It now refreshes once in the stage and verifies offline: the same network work, plus one process.

## R3. A verifier that cannot run fails the test, and never answers "rejected"

**Decision**:
- `sigstore_verify` keeps its `Option<bool>` contract for its callers:
  - `None`: no verifier is configured (unchanged);
  - `Some(true)`: verified;
  - `Some(false)`: rejected **after the trust-root stage succeeded**.
- When the stage fails, it records could-not-run on the test's verdict and panics. It never returns.

**Why**:
- Two checks expect a rejection: t016's tampered document, and t017's swapped bundle. Today a verifier crash returns `Some(false)` (`out.status.success()` is false), which is exactly what those assertions expect. A crash in either check passes the test (code).
- In run 50458154908 this did not happen: t017's swapped-bundle check failed with `Bundle message digest mismatch`, a genuine rejection. The crash was in t016's first, positive, verify.
- Panicking inside `sigstore_verify` makes the rule structural, so no call site can treat could-not-run as a rejection.

**Alternatives considered**: a three-state return (`Verified` / `Rejected` / `CouldNotRun`) at every call site. Rejected: each of the six call sites would need the same could-not-run arm, and one forgotten arm re-creates the defect.

## R4. Verdicts are files the harness writes, not log lines

**Decision**:
- **Directory:** when `WAYBILL_KEYLESS_VERDICT_DIR` is set, each keyless test writes `<test>.verdict` there (format in `contracts/verdict-record.md`). Unset, as on a developer's machine, nothing is written, and the verdict goes to stderr only.
- **Guard:** the record is written by a guard that the gate returns.
  - On creation, it writes `verdict=started`.
  - On drop, it writes the final verdict. A recorded could-not-run wins; otherwise `std::thread::panicking()` gives `failed`, and a normal return gives `passed`.
  - A gate that skips writes `skipped`.
- **A test whose record still says `started`** after the suite has run counts as failed (FR-007: a test without a verdict counts as having failed after its checks ran).

**Why files:**
- A file per test is read without parsing the test harness's output.
- `--nocapture` interleaves six parallel tests' output.
- A missing or `started` record is itself an outcome: the process died mid-test.

**Alternatives considered**:
- A structured line per test in the log. Rejected: parsing interleaved output is the problem this spec removes.
- libtest's JSON output. Rejected: unstable (`-Z unstable-options`).

## R5. The control uses the suite's services, through a trust config

**Decision**: after a failed suite step, `scripts/keyless-control.sh`:
1. runs the trust-root stage in its own cache;
2. builds a client trust config from that cache with `jq`: staging's trusted root, and its signing config with one CA (the suite's Fulcio URL), one Rekor v1 log (the suite's Rekor URL) and no TSA;
3. signs a small file with the runner's ambient credential;
4. verifies it offline with the workflow's own identity.

The control passes only if all four exit 0.

**Evidence**:
- **Runner P2 and P3:** the `jq` config built from the stage's cache signs with the ambient credential, passing no token (exit 0, 2 to 4 s). The bundle is `v0.3` with one `hashedrekord` entry in the Rekor v1 log, with an inclusion proof and a promise, and no TSA timestamp.
- **Runner P4 and P5:** the control's bundle verifies offline.
- **Runner P7:** with the config's CA set to a dead port, sign exits 1 in 1 s (a rehearsal's shape).
- **Locally:** the same config sent signing to `fulcio.sigstage.dev`, which returned `400` for the unsigned test token. A config with dead URLs sent it to `127.0.0.1:9` (connection refused). Probe: `measurements/trust-config-endpoints/`.

**Why these choices**:
- **One Rekor v1 log:** staging's signing config lists a v2 log (`global.rekor.sigstage.dev`) and a v1 log. sigstore uses "the highest available version" by default (`sign --help`), so `--staging` alone would sign to a different log than waybill does.
- **No TSA:** waybill's signer uses none. Its keyless mode carries only `fulcio_url`, `rekor_url` and `rekor_timeout` (`waybill-cli/src/sbom/signer.rs`), and `waybill-cli/src` has no RFC 3161 or TSA code.

One variable, waybill, is all that differs between the suite and the control (A3).

**Alternatives considered**: `--staging` for the control. Rejected: it uses Rekor v2 and a TSA, two services the suite never touched, and ignores the dispatch inputs (FR-015).

## R6. One classifier, a script with tests

**Decision**:
- `scripts/keyless-attribution.sh` (bash, no `jq`) applies FR-007's ordered rules. It takes:
  - the outcomes of the setup, build, suite and control steps;
  - the verdict directory.
- It writes `class=` and the evidence to `$GITHUB_OUTPUT`, and a Markdown summary to `$GITHUB_STEP_SUMMARY`.
- The harness no longer prints any class (FR-009).
- `waybill-cli/tests/keyless_attribution.rs` (`#![cfg(unix)]`) runs the script against fixture verdict directories, one case per rule plus the mixed run, in the default suite, offline.

**Why**: the precedent is `scripts/check-tag-matches-manifest.sh` and `scripts/gate.sh`, tested from `release_gates.rs`. m896's attribution is inline in `ebpf-canary.yml`, so mutating it costs a CI run per mutation; a script costs a local test run.
- **No `jq`:** the tests run on macOS too. Verdict files are `key=value` lines, which `bash` reads without `jq`.
- **Build as its own step:** `cargo test --no-run` before the suite. A build failure then has its own outcome and stage name (rule 2) instead of looking like a suite failure with no records.

## R7. Records: two titles, one legacy title closed

**Decision**:

| Class | Title |
|---|---|
| waybill-defect | `[keyless] waybill keyless signing failed conformance` |
| could-not-run | `[keyless] the keyless conformance check cannot run` |
| retired | `[keyless] Sigstore keyless conformance failing` |

- Each is deduplicated on its own, by exact title and the `keyless,conformance` labels, as today.
- A green default-branch run closes all three.
- A failed default-branch run closes the retired title with a comment naming the two that replace it, and never closes the other live class (FR-011a, FR-013).
- **The issue jobs key on the class output,** not on the job's result:
  - `report-failure` runs for `could-not-run` or `waybill-defect`, or for an empty class (the classifier never reported), which it reports as could-not-run with stage `classification`;
  - `report-success` runs only for class `none` with a successful job.

**Today:** #2080, the only issue under the retired title, is closed, so FR-011a has nothing to close unless a scheduled run fails before this lands.

## R8. Producing each class on a branch dispatch (SC-002)

| Class | How | Dropped before the PR |
|---|---|---|
| none | plain dispatch | — |
| could-not-run (trust-root stage) | temporary commit: the harness points the stage's `HTTPS_PROXY` at a dead port | yes |
| could-not-run (control) | dispatch with `fulcio_url=http://127.0.0.1:9` | — |
| waybill-defect | temporary commit: waybill's signer changes the document after signing | yes |

Blocking the network for the whole suite step would not produce could-not-run. waybill's signing would fail too, while the control, a separate step, passes. From outcomes alone that is a waybill failure against a working service: waybill-defect. That is correct by design, and it is why the first could-not-run case targets the verifier's stage alone.

Branch dispatches write no issues (#2081). The issue path itself can be checked only on the default branch, after merge: a rehearsal dispatch with `dry_run=false` opens a could-not-run issue, and the next green run closes it. That step needs Mike's approval (quickstart).
