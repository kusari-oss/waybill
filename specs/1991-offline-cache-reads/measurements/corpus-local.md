# T019: the local corpus diff

`scripts/corpus-diff-local.sh 924b71e41`, 2026-12-23, macOS arm64, this machine's warm caches.

- **No golden differs between head and base.** As predicted: the corpus runs under the test environment, with the deps.dev disk cache off (`WAYBILL_DEPS_DEV_NO_CACHE=1`), its own Stack and nixpkgs caches and a project-local identity cache. Its Go targets' documents do not depend on the build cache or `HOME` (T018).
- **NOT COVERED** (could not scan here; CI checks them): `hpack-hs-opentelemetry`, `hpack-hs-opentelemetry-no-generated-cabal`, `hpack-hs-temporal-sdk`, `nix-closure-openai`, `nix-closure-slack-web`, `nix-closure-slacklinker`, the same six as in spec 1990.
- **`FAILED` test sets:** none in either log.
