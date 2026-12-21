# Local corpus diff (T025, 2026-12-21)

`scripts/corpus-diff-local.sh 383eecbe2` on macOS (arm64), warm corpus caches: the working tree (US1–US3, T022–T024) against main `383eecb`, 6 min 20 s.

- **Result:** no golden differs (exit 0), as predicted. The 28 committed goldens hold no range, dynamic or placeholder version in the eleven readers' ecosystems (`before.md` M4; the two `@unknown` are bazel `WORKSPACE` components) and no pip C341 reason.
- **NOT COVERED** (CI checks them): `hpack-hs-opentelemetry`, `hpack-hs-opentelemetry-no-generated-cabal`, `hpack-hs-temporal-sdk`, `nix-closure-openai`, `nix-closure-slack-web`, `nix-closure-slacklinker`.
