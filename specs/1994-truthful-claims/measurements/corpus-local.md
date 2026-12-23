# Local corpus diff (T028)

`scripts/corpus-diff-local.sh`, macOS arm64, 2026-12-23. The HEAD run is the working tree, with this spec's changes uncommitted at the time (the script's banner names the commit, `4bef438`, because nothing was committed yet). The base run is the merge base, `4bef438`, in a temporary worktree.

- **Result:** `no golden differs between HEAD and 4bef4384a`, exit 0. Predicted: none changes (`specify-time.md`, the corpus census).
- **NOT COVERED** (could not scan here; CI checks them): `hpack-hs-opentelemetry`, `hpack-hs-opentelemetry-no-generated-cabal`, `hpack-hs-temporal-sdk`, `nix-closure-openai`, `nix-closure-slack-web`, `nix-closure-slacklinker`.
- **The runs' failing tests** are the same set of 8 in both (`37 passed; 8 failed` each): the six above, `corpus_nix_closure_moat` (its golden is Linux-only) and `corpus_npm_express`. Each is a host effect present on the base too. The branch adds none.
