# Starting point (T001)

Main at `3a42a460d` (#2081), 2026-12-19.

## SC-003 greps

The word-list grep from `quickstart.md` matches 8 lines: 7 in the harness, 1 in the workflow.

```text
.github/workflows/keyless-conformance.yml:103:          if grep -qiE 'connection refused|dns error|timed out|timeout|503|502|504|could not resolve|network is unreachable' /tmp/keyless.log; then
waybill-cli/tests/cisa_2026_signing.rs:256:        "connection refused",
waybill-cli/tests/cisa_2026_signing.rs:257:        "dns error",
waybill-cli/tests/cisa_2026_signing.rs:258:        "timed out",
waybill-cli/tests/cisa_2026_signing.rs:260:        "could not resolve",
waybill-cli/tests/cisa_2026_signing.rs:261:        "network is unreachable",
waybill-cli/tests/cisa_2026_signing.rs:265:        "connection reset",
waybill-cli/tests/cisa_2026_signing.rs:266:        "tls handshake",
```

The classifier grep (`classify_failure|OUTAGE_MARKERS|"50[234]"|"timeout"|FAILURE CLASS`) matches 10 lines, all in `classify_failure` and its one call.

## The keyless job today

- **Steps:** checkout (no `persist-credentials: false`), rust-toolchain, rust-cache, "Install sigstore CLI", "Run keyless suite" (build and run in one step), "Classify failure" (log `grep`), "Upload log".
- **Outputs:** `failure_class` (`none`, `external-outage`, `waybill-defect`).
- **Issue jobs:** `report-failure` and `report-success`, one title, `[keyless] Sigstore keyless conformance failing`.

## After (T020, branch `1980-keyless-failure-attribution`, before commit)

- The word-list grep over the harness, the workflow and `scripts/keyless-*.sh`: no output (exit 1).
- The classifier grep (`classify_failure|OUTAGE_MARKERS|"50[234]"|"timeout"|FAILURE CLASS`): no output (exit 1), both with `git grep` on the tracked files and with `grep` on the two new, still untracked scripts.
