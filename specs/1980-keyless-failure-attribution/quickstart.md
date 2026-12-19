# Quickstart: verifying keyless failure attribution

## Locally, offline (the default suite)

These run in `cargo nextest run --workspace`, with no network and no credential:

```sh
# FR-007's rules, one case each, plus a mixed run (unix only).
cargo nextest run -p waybill --test keyless_attribution

# The verdict guard and the verify call's stages, against a fake verifier.
cargo nextest run -p waybill --test cisa_2026_signing
```

What they prove:
- **The guard:**
  - a noted could-not-run survives the panic that follows it;
  - a panic without one records `failed`;
  - a normal return records `passed`.
- **The verify call, against a fake verifier:**
  - when the trust-root stage exits 1, the call records could-not-run and panics, and never returns `Some(false)`;
  - when the stage exits 0 and verify exits 1, the call returns `Some(false)`;
  - verify gets `--offline` and the stage's own cache directories.
- **The classifier:** each of the seven rules decides its case, and rule order holds (for example, a failed control beats a failed test).

## SC-003: no word lists remain

```sh
grep -n -E 'connection refused|dns error|timed out|could not resolve|network is unreachable|tls handshake|connection reset' \
  waybill-cli/tests/cisa_2026_signing.rs .github/workflows/keyless-conformance.yml scripts/keyless-*.sh
```

Expect no output (exit 1). On main at `3a42a460` it matches 7 lines in the harness and 1 in the workflow. The bare `timeout` and `503`/`502`/`504` entries are left out of the pattern because they also match unrelated text; removing both lists removes them too. They are checked by a second command:

```sh
git grep -n -E 'classify_failure|OUTAGE_MARKERS|"50[234]"|"timeout"|FAILURE CLASS' -- \
  waybill-cli/tests/cisa_2026_signing.rs .github/workflows/keyless-conformance.yml scripts/
```

Expect no output. On main it matches 10 lines, all in `classify_failure`.

## SC-002: each class on a branch dispatch

Branch dispatches write no issues (#2081). Read each run's summary page.

```sh
gh workflow run keyless-conformance.yml --ref 1980-keyless-failure-attribution
gh run list --workflow keyless-conformance.yml --branch 1980-keyless-failure-attribution --limit 1
```

| Class | How | Summary should say |
|---|---|---|
| `none` | plain dispatch | `class: none`; all six tests `passed`; no control step |
| `could-not-run` (`trust-root`) | temporary commit: the harness sets `HTTPS_PROXY=http://127.0.0.1:9` on the trust-root stage only | `could-not-run`, stage `trust-root`; the verify-calling tests (t016, t017, t024) could not run; the others passed; control `success` |
| `could-not-run` (`control`) | `gh workflow run keyless-conformance.yml --ref <branch> -f fulcio_url=http://127.0.0.1:9` | `could-not-run`, stage `control`, control part `sign` |
| `waybill-defect` | temporary commit: waybill's signer changes the document after signing | `waybill-defect`; tests failed after their checks ran; control `success` |

Drop both temporary commits before the pull request opens (`git rebase --onto`, never `git checkout` over uncommitted work).

## After merge: the issue path (needs Mike)

This is the only check that writes issues, so it waits for approval:

1. `gh workflow run keyless-conformance.yml --ref main -f fulcio_url=http://127.0.0.1:9` opens `[keyless] the keyless conformance check cannot run`.
2. `gh workflow run keyless-conformance.yml --ref main` (green) closes it with a comment.
