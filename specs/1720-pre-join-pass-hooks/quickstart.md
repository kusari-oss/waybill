# Spec 1720 quickstart: checking the change

**The interface and the list:** `cargo nextest run -p waybill -E 'test(/pre_join_passes::|catalog::passes::/)'`. It covers:
- the list admits in base order;
- an async pass is refused in a sync state;
- an async pass's `run` is never called;
- `run_passes_async` stops on a fatal error, with `run_passes` as the control;
- `into_anyhow` returns the original chain;
- every pass id is unique across the five lists;
- each network pass's switches name real `sbom scan` options;
- the network passes against mock servers (enabled, disabled, offline, graph added or not).

**Nothing calls a moved pass by name:** `cargo nextest run -p waybill --test cataloger_reachability`. Its control is the base commit's call lines, which the search finds.

**Byte identity:**
- **The new suite:** `cargo nextest run -p waybill --test pre_join_passes`. Its baselines were saved at `9620aa56`. Regenerate only after a predicted change, with `WAYBILL_UPDATE_PRE_JOIN_PASSES=1`.
- **The full gate:**

  ```sh
  ./scripts/gate.sh \
    --expect '>>> all pre-PR checks passed\.' \
    --expect '^ +Summary \[ *[0-9.]+s\] [1-9][0-9]* tests? run: [1-9][0-9]* passed( \([0-9]+ slow\))?(, [0-9]+ skipped)?$' \
    prepr -- ./scripts/pre-pr.sh
  ```
- **The corpus:** dispatch `public-corpus.yml` on the branch, and record the result in the PR body, not in a commit.

**The scan-ending sites by hand,** against the base binary and this branch's:

```sh
printf '{"bomFormat":"CycloneDX"' > broken.cdx.json   # truncated JSON
waybill sbom scan --path <tree> --offline --supplement-cdx broken.cdx.json --output o.cdx.json; echo "exit $?"; ls o.cdx.json
```

Expected on both:
- `Error: loading supplement file `broken.cdx.json` (see --supplement-cdx)`;
- a `Caused by:` section with the same lines;
- `exit 1`;
- no `o.cdx.json`.

`specs/1720-pre-join-pass-hooks/measurements/scan_ending.sh` runs all eight sites and the control against both release binaries.
