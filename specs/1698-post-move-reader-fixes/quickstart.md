# Quickstart: checking this feature

```sh
# The baselines and every test of this feature
cargo nextest run -p waybill --no-fail-fast --color never --test post_move_reader_fixes

# Spec 1692's and 1695's tests, whose lone-v1 baselines change
cargo nextest run -p waybill --no-fail-fast --color never --test cataloger_errors
cargo nextest run -p waybill --no-fail-fast --color never --test root_when_reader_lost
cargo nextest run -p waybill --no-fail-fast --color never --test polyglot_legacy_lockfile_robustness

# Unit tests of the interface and the two readers (binary target)
cargo nextest run -p waybill --no-fail-fast --color never --bins s1698

# By hand: the status
waybill sbom scan --path <tree with a v1 lockfile> --fail-on-lost-reader --output out.cdx.json; echo $?   # 3, and out.cdx.json exists

# The full gate
./scripts/gate.sh --expect '>>> all pre-PR checks passed\.' \
  --expect '^ +Summary \[ *[0-9.]+s\] [1-9][0-9]* tests? run: [1-9][0-9]* passed( \([0-9]+ slow\))?(, [0-9]+ skipped)?$' \
  prepr -- ./scripts/pre-pr.sh
```
