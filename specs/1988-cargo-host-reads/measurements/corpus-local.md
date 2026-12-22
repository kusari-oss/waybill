# Local corpus run (T022), 2026-12-21

`scripts/corpus-diff-local.sh 32bbb97`: the public corpus in regeneration mode with the base (`32bbb97`) and with the branch's working tree, on this machine, then the goldens compared run against run. The public corpus pins `rust-ripgrep` at `0e8390a66fbc`, the quality corpus's clone measured at plan time.

## Goldens

- **Differ:** `rust-ripgrep/cdx.json`, `spdx-2.3.json`, `spdx-3.json`, and nothing else.
- **`check.py --pair`, base against head, each of the three:** equal outside the predicted kind, with 14 authorship notes in each format. Every note is a cargo supplier that the base run took from this machine's registry sources becoming `crates.io` (`Organization: crates.io` in SPDX 2.3). The plan-time prediction was these 14 (`plan-time.md`).
- **Not covered here** (CI checks them): `hpack-hs-opentelemetry`, `hpack-hs-opentelemetry-no-generated-cabal`, `hpack-hs-temporal-sdk`, `nix-closure-openai`, `nix-closure-slack-web`, `nix-closure-slacklinker`.

## Failing tests

Both logs: `35 passed; 10 failed`. The summary lists are identical: `corpus_go_cobra`, the three `hpack_*`, the four `nix_closure_*`, `corpus_npm_express`, `corpus_pants_example_golang`. These compare against the Linux CI goldens and fail on this Mac on main too. (In `head.log`, `corpus_go_cobra`'s `... FAILED` line is interleaved with another thread's panic message; its summary line is present.)

## For CI

The corpus test scans with the runner's `HOME` after the workflow builds waybill. Predicted for the `regen_goldens` run: the `rust-ripgrep` goldens change in `shlex@1.3.0`'s supplier only, to `crates.io`, in all three formats; on CI only `shlex` held a host author.

## CI: the `regen_goldens` run (T028)

Run 50969402128, scanned commit `4a7b0a8` (the branch head), every target ran.
- **87 goldens (28 targets), byte-compared with the committed ones:** 84 identical, 3 differ: `rust-ripgrep/cdx.json`, `spdx-2.3.json`, `spdx-3.json`. The artifact and the committed directory hold the same file list (one non-JSON file, `pants-example-javascript/README.md`, identical).
- **`check.py --pair`, committed against regenerated, each of the three:** equal outside the predicted kind, with one authorship note each: `shlex@1.3.0`'s supplier, six authors' names → `crates.io` (`Organization: crates.io` in SPDX 2.3). Exactly the prediction.
- The three regenerated goldens are committed with the close-out.
