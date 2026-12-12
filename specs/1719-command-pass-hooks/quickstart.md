# Spec 1719 quickstart: checking the change

**The list and its admission:** `cargo nextest run -p waybill -E 'test(/command_passes::/)'`. This covers the unit tests in `cli/command_passes.rs`: the list admits in base order; no pass is `may_fail`; a fatal error stops the list (with a `may_fail` recoverable error as the control); a synthetic fatal resolved-phase cataloger ends the list.

**Nothing calls a moved pass by name:** `cargo nextest run -p waybill --test cataloger_reachability`. Its control is the base commit's call lines, which the search finds.

**Byte identity.**
- The new suite: `cargo nextest run -p waybill --test command_passes`. Its baselines were saved at `d94b93ab`; regenerate only after a predicted change, with `WAYBILL_UPDATE_COMMAND_PASSES=1`.
- The full gate, which includes every committed baseline suite:

  ```sh
  ./scripts/gate.sh \
    --expect '>>> all pre-PR checks passed\.' \
    --expect '^ +Summary \[ *[0-9.]+s\] [1-9][0-9]* tests? run: [1-9][0-9]* passed( \([0-9]+ slow\))?(, [0-9]+ skipped)?$' \
    prepr -- ./scripts/pre-pr.sh
  ```
- The corpus: dispatch `public-corpus.yml` on the branch. Record the result in the PR body, not in a commit.

**Scan-ending cases by hand,** against the base binary and this branch's:

```sh
waybill sbom scan --path <dpkg tree> --root-cpe 'cpe:2.3:a:waybill-fixture:x:1:*:*:*:*:*:*:*' --output o.cdx.json; echo "exit $?"; ls o.cdx.json
```

Expected on both: `Error: --root-cpe: this scan has no named subject …`, `exit 1`, and no `o.cdx.json`.

**Mutations:** `python3 -I -B specs/1719-command-pass-hooks/measurements/mutate.py`. It makes each pass a no-op in turn and runs only the subset of suites research R9 names for it.
