# Local corpus diff (T031)

`scripts/corpus-diff-local.sh` on the branch's working tree (HEAD's run builds the repository as it stands) against the merge base, main `24eb73c`, macOS arm64, 2026-12-23.

- **Result:** `no golden differs between HEAD and 24eb73c88`, as predicted (`predictions.md`: no corpus golden holds an affected shape).
- **NOT COVERED here** (CI checks them): `hpack-hs-opentelemetry`, `hpack-hs-opentelemetry-no-generated-cabal`, `hpack-hs-temporal-sdk`, `nix-closure-openai`, `nix-closure-slack-web`, `nix-closure-slacklinker`.
- **FAILED test sets, head.log against base.log:** identical. Both runs give `37 passed; 8 failed`, the same 8 by name: the six above, plus `corpus_npm_express` and `corpus_nix_closure_moat`, which fail on this host at the base as well (the moat golden is Linux-only; npm-express's local cache holds an untracked lock, spec 1992's `corpus-local.md`).
