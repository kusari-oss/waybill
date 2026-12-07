# Quickstart

Run the closure suites through the stub `nix`, then this spec's baselines and reachability check:

```sh
cargo nextest run -p waybill --test nix_closure_cataloger --color never
cargo nextest run -p waybill --test cataloger_reachability --color never
```

A tree that needs `nix` uses `tests/common/nix_stub.rs`. No real Nix is needed.

Then run the full gate (`./scripts/gate.sh … prepr -- ./scripts/pre-pr.sh`) with default features. The `nix-closure-*` corpus goldens are Linux-only: regenerate them through `public-corpus.yml`.
