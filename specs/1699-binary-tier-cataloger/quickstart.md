# Quickstart: checking this feature

```sh
# The baselines and every test of this feature
cargo nextest run -p waybill --no-fail-fast --color never --test binary_tier_cataloger

# No direct call returns
cargo nextest run -p waybill --no-fail-fast --color never --test cataloger_reachability

# The interface's and read_all's unit tests (binary target)
cargo nextest run -p waybill --no-fail-fast --color never --bins s1699

# Timing, base against branch
bash specs/1699-binary-tier-cataloger/measurements/timing.sh

# The full gate
./scripts/gate.sh --expect '>>> all pre-PR checks passed\.' \
  --expect '^ +Summary \[ *[0-9.]+s\] [1-9][0-9]* tests? run: [1-9][0-9]* passed( \([0-9]+ slow\))?(, [0-9]+ skipped)?$' \
  prepr -- ./scripts/pre-pr.sh
```
