# Spec 1721 quickstart: checking the change

**The list, the input and the network passes:** `cargo nextest run -p waybill --bin waybill -E 'test(/pre_join_passes::|catalog::/)'`. It covers:
- the list order and its end at the point;
- one declared input, on `closure-compilers`;
- the async set;
- each join pass's switches and their effects;
- each join pass listed before its data predecessor is refused or moved back;
- the deps.dev mock-server tests for the ecosystem-identity and contents passes;
- the dispatcher recording a deselected unwalked cataloger's status.

**Nothing calls a join step by name:** `cargo nextest run -p waybill --test cataloger_reachability`. Its control is the base commit's join call lines.

**Byte identity:**
- **The suite and its new cases:** `cargo nextest run -p waybill --test pre_join_passes`. The new cases' baselines were saved at `7aa8cc3`. `closure-deselected` changes by the predicted C255 entry only (`measurements/predictions.md`).
- **The full gate:**

  ```sh
  ./scripts/gate.sh \
    --expect '>>> all pre-PR checks passed\.' \
    --expect '^ +Summary \[ *[0-9.]+s\] [1-9][0-9]* tests? run: [1-9][0-9]* passed( \([0-9]+ slow\))?(, [0-9]+ skipped)?$' \
    prepr -- ./scripts/pre-pr.sh
  ```
- **The corpus,** with its five nix-closure targets: dispatch `public-corpus.yml` on the branch. If a target's own `nix build` times out (`corpus-infra`, `nix-realise`), dispatch again rather than read it as a result.

**The deselected closure by hand,** against the base binary and this branch's, with a stub `nix` on `PATH`:

```sh
waybill sbom scan --path <flake project> --nix-closure --catalogers=-nix_closure --root-name x --root-version 1 \
  --no-deps-dev --no-clearly-defined --output o.cdx.json
jq '.metadata.properties[] | select(.name=="waybill:cataloger-failures") | .value' o.cdx.json
```

Expected:
- **The branch:** the base's entries plus `{"cataloger":"pass:closure-compilers","input":"nix_closure","reason":"input-deselected"}`.
- **Both binaries:** every other field identical.
