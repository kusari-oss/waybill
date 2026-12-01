# Quickstart: verifying overlay pins

## The measurement (US1)

```sh
python3 -I -B specs/1675-cabal2nix-overlay-versions/measurements/overlay_pins.py \
  --corpus-cache ~/.cache/waybill/corpus \
  --package-set ~/.cache/waybill/nixpkgs/<rev>/hackage-packages.nix \
  --goldens waybill-cli/tests/fixtures/public_corpus \
  > specs/1675-cabal2nix-overlay-versions/measurements/overlay-pins.json
```

The record (`measurements/overlay-pins.md`) quotes the per-pin table and the agreement counts, and names the outcome.

## The fix (US2, US3)

```sh
cargo nextest run -p waybill --color never -E 'test(s1675)'
```

The fixtures, all named `waybill-fixture-*` and all scanned with no network:
- one fixture per form: `cabal2nix-file`, `packages-from-directory`, `call-hackage`, `call-hackage-direct`;
- a git-sourced pin;
- an unreferenced file, which must leave the output byte-identical;
- an interpolated version (W-2);
- two pins for one name (W-2);
- an inline `callHackage` outside any overlay, which must have no effect.

Each runs in all three formats with `assert_parity`.

## The gate and the goldens

```sh
./scripts/gate.sh --expect '>>> all pre-PR checks passed\.' \
  --expect '^ +Summary \[ *[0-9.]+s\] [1-9][0-9]* tests? run: [1-9][0-9]* passed( \([0-9]+ slow\))?(, [0-9]+ skipped)?$' \
  prepr -- ./scripts/pre-pr.sh
gh workflow run public-corpus.yml --ref <branch> -f branch=<branch> -f regen_goldens=true
```

The expected golden change is `nix-closure-slacklinker` only (research R5). Any other changed file is a finding, not a refresh.
