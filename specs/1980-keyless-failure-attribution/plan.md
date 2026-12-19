# Implementation Plan: A failed keyless conformance run says why it failed by what it observed

**Branch**: `1980-keyless-failure-attribution` | **Date**: 2026-12-19 | **Spec**: [spec.md](spec.md)
**Input**: Feature specification from `/specs/1980-keyless-failure-attribution/spec.md`

## Summary

The keyless conformance lane labels a failure by searching its log for network words, so a verifier that crashed before reading waybill's signature was reported as a waybill defect (#2080). This plan replaces the search with outcomes (research R1–R8):

- **Each verify call** runs the verifier's trust-root load as its own command, in the call's own cache. Then it verifies `--offline`, so the network is confined to that first stage. A failed stage records could-not-run and fails the test. It can no longer answer "rejected", which today lets a crash pass the two checks that expect a rejection (R1–R3).
- **Each keyless test** writes a verdict file through a guard that also records panics. A test that dies mid-run is still visible (R4).
- **After a failed suite**, `scripts/keyless-control.sh` signs and verifies a file with the runner's credential, against the suite's own Fulcio and Rekor v1 log, through a `jq`-built trust config. This was measured on a runner: 2 to 4 s; a dead Fulcio fails in 1 s (R5).
- **`scripts/keyless-attribution.sh`** applies FR-007's seven rules to the step outcomes and verdict files. It is the only classifier, and it is tested offline from Rust (R6).
- **The issue jobs** key on the class:
  - two titles, the old one retired;
  - a green run needs every test to record a pass, so a run whose tests all skipped no longer closes a record (R7; spec plan-time correction).

## Technical Context

**Language/Version**:
- Rust stable, the workspace pin (`rust-toolchain.toml`, 1.98.1), for the test harness only;
- bash for the two scripts;
- GitHub Actions YAML, with `actions/github-script` for the issue jobs.

No production code changes.
**Primary Dependencies**:
- existing `tempfile` (dev-dependency) for the per-call caches and atomic verdict writes;
- sigstore 4.2.0, pinned, via `pipx`;
- `jq` on the runner image (control only).

**Zero new Cargo dependencies.**
**Storage**:
- verdict files under `$RUNNER_TEMP` for one run, uploaded with the log as an artifact (14 days, as today);
- issues for records.

**Testing**:
- **Default suite, offline:**
  - new `waybill-cli/tests/keyless_attribution.rs` (`#![cfg(unix)]`) runs the classifier on fixture verdict directories;
  - new tests in `cisa_2026_signing.rs` cover the verdict guard, and the verify call against a fake verifier script (`#[cfg(unix)]` for the fake-verifier tests).
- **The keyless tests** stay `#[ignore]` and run only in the lane.
- **SC-002:** branch dispatches (quickstart).

**Target Platform**:
- the lane runs on `ubuntu-latest`;
- the default-suite tests run on Linux and macOS (unix), and Windows compiles them out;
- `scripts/keyless-attribution.sh` must run under bash 3.2 (macOS's `/bin/bash`), since the default suite runs it on macOS.

**Project Type**: CI lane plus test harness, in the existing workspace.
**Performance Goals**:
- **The control** adds 2 to 4 s to a failed run (runner P3), and nothing to a green one.
- **Each verify call** moves its trust-root refresh from inside verify to a preceding command. The network work is the same (inference, R2).

**Constraints**:
- no pull-request trigger (FR-016);
- no error-text matching (FR-008);
- `${{ }}` never interpolated into `run:` or `script:`;
- `persist-credentials: false` on checkout;
- only default-branch runs write issues.

**Scale/Scope**:
- six keyless tests and six verify calls (t024: 1, t016: 2, t017: 3);
- two scripts, one workflow, one test file changed, one test file added;
- m779's spec amended.

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

| Principle | Applies? | Status |
|---|---|---|
| I. Pure Rust, statically linked | The released binary is unchanged. The two bash scripts are CI tooling, like the 17 shell scripts already in `scripts/`. | Pass |
| II. eBPF-only observation, III. Fail closed | Trace mode is not touched. | N/A |
| IV. Type-driven correctness, no `.unwrap()` in production | No production code. Test code may unwrap (Strict Boundary 4). | Pass |
| V. Specification compliance | No SBOM output changes. | N/A |
| VI. Three-crate architecture | No crate is added or moved. | Pass |
| VII. Test isolation | The new default-suite tests run unprivileged and offline. Network tests stay `#[ignore]`. | Pass |
| VIII–XII. Completeness, accuracy, transparency, enrichment | No scanner, emitter or enrichment change. | N/A |
| Strict boundaries 1–5 | None touched. | Pass |
| Pre-PR verification (4.1.0) | The full gate (clippy, nextest, doctests) runs once, at the end. | Planned |

Post-design re-check: unchanged. The design adds no production code, no dependency and no network access to the default suite.

## Project Structure

### Documentation (this feature)

```text
specs/1980-keyless-failure-attribution/
├── spec.md
├── plan.md                 # this file
├── research.md             # R1–R8
├── data-model.md           # stages, verdicts, run class, records
├── quickstart.md           # local checks, SC-002 dispatches, post-merge issue check
├── contracts/
│   ├── verdict-record.md   # the harness's per-test file
│   ├── attribution.md      # keyless-control.sh and keyless-attribution.sh
│   └── records.md          # issue titles, bodies, comments, who writes
├── measurements/
│   ├── trust-config-endpoints/   # local: sign follows a trust config's URLs
│   └── runner-probe/             # runner: P1–P8, runs 50485569048, 50485653119
└── checklists/requirements.md
```

### Source Code (repository root)

```text
waybill-cli/tests/
├── cisa_2026_signing.rs      # keyless_gate returns a verdict guard; sigstore_verify
│                             # runs the trust-root stage then verify --offline,
│                             # panics on a failed stage; classify_failure removed;
│                             # new offline tests: guard, fake-verifier stages
└── keyless_attribution.rs    # NEW (#![cfg(unix)]): the classifier's seven rules

scripts/
├── keyless-control.sh        # NEW: the control (trust-root, config, sign, verify)
└── keyless-attribution.sh    # NEW: FR-007 classifier, outcomes + verdict files in, class out

.github/workflows/keyless-conformance.yml
                              # build step split from the suite step; verdict dir;
                              # control step; classify step calls the script;
                              # issue jobs keyed on class, two titles, retired title

specs/779-signing-identity-shapes/spec.md   # FR-014, FR-015a, SC-007 amended (FR-017)
docs/development/spec-notes.md              # spec 1980's note, top of Recent Changes
```

**Structure Decision**: everything lives where its kind already lives:
- test helpers in the keyless test file;
- tested CI scripts in `scripts/`, with Rust tests beside `release_gates.rs`'s pattern;
- the lane's workflow in place.

There is no shared test module: only `cisa_2026_signing.rs` uses the harness helpers.

## Iteration and verification

Revised loop (memory: subset per step, full suite per story):
- **Per step:** `cargo nextest run -p waybill-cli --test cisa_2026_signing --test keyless_attribution` plus `cargo clippy --workspace --all-targets`.
- **Per user story:** one full `cargo nextest run --workspace --no-fail-fast`.
- **Before the PR:**
  - the SC-002 branch dispatches, each class once, with the temporary commits dropped afterwards;
  - the SC-003 grep.
- **At the end:** the gate, once (`scripts/gate.sh … prepr -- ./scripts/pre-pr.sh`).
- **Corpus:** not run. No reader, emitter or enrichment code changes, so no golden can move; `scripts/corpus-diff-local.sh` would compare identical scanners.

Mutations, after the PR opens, on the decision points only:
- **The guard's verdict precedence:** could-not-run over failed; failed on panic.
- **`sigstore_verify`:** panicking on a failed stage rather than returning `Some(false)`; passing `--offline`; sharing the stage's cache with the verify.
- **The classifier:** each rule's condition, and the order of rules 5 and 6 (control before defect) and rules 2 and 3 (a skip is not green).
- **The control's trust config:** the Rekor v1 selector and the empty TSA list. These are checked by reading the config the control writes, since no offline test signs.

## Complexity Tracking

No constitution violations.
