# Corpus (local) and quality, on the uncommitted head against `main` (`c0145aa`)

Both as predicted (`predictions.md`).

- **Corpus:** `scripts/corpus-diff-local.sh origin/main` reports that no golden differs (exit 0). Head and base each fail the same 7 targets locally, `38 passed; 7 failed`: the 6 NOT COVERED (`hpack-hs-opentelemetry` and its `-no-generated-cabal`, `hpack-hs-temporal-sdk`, three nix closures), and `nix-closure-moat`, whose golden is Linux-only.
- **Quality:** all 18 targets are identical, comparing whole CycloneDX documents (`serialNumber` and timestamp removed). `main`'s release binary from the base worktree was compared with the head's, using spec 2004's `quality.sh`.
