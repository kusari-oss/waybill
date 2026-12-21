# Local public corpus (T024), 2026-12-21

`scripts/corpus-diff-local.sh 32aabe999`: the working tree (built `release`, the uncommitted change included) against main `32aabe9`, on this Mac.

- **Goldens:** no golden differs between the two runs.
- **Not covered here (CI checks them):** `hpack-hs-opentelemetry`, `hpack-hs-opentelemetry-no-generated-cabal`, `hpack-hs-temporal-sdk`, `nix-closure-openai`, `nix-closure-slack-web`, `nix-closure-slacklinker`.
- **Failing tests:** both runs fail the same 10 tests (35 passed, 10 failed), from this host against the Linux goldens. The sets are identical:

```text
corpus_go_cobra
corpus_hpack_hs_opentelemetry
corpus_hpack_hs_opentelemetry_no_generated_cabal
corpus_hpack_hs_temporal_sdk
corpus_nix_closure_moat
corpus_nix_closure_openai
corpus_nix_closure_slack_web
corpus_nix_closure_slacklinker
corpus_npm_express
corpus_pants_example_golang
```

**Predicted:** no change. The corpus has no Gradle target, and the census (`baselines.md`) found R4 and R6 changing only trees with POMs whose JARs are absent; whether maven-guice holds any was not checked before the run. **Found:** nothing changed.
