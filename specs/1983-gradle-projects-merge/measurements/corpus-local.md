# Local corpus diff (T023, 2026-12-20)

`scripts/corpus-diff-local.sh 543f44708` on macOS (arm64), warm corpus caches:
the working tree (US1 to US5, T020 to T022) against main `543f44708`, 5 min 38 s.

- **Result:** no golden differs (exit 0). Predicted: the public corpus has no
  Gradle target, so only the merge rules (R7) or the Maven optional rank
  could move one, and none did.
- **NOT COVERED** (could not scan here; CI checks them): `hpack-hs-opentelemetry`,
  `hpack-hs-opentelemetry-no-generated-cabal`, `hpack-hs-temporal-sdk`,
  `nix-closure-openai`, `nix-closure-slack-web`, `nix-closure-slacklinker`.
