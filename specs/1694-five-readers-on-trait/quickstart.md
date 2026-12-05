# Quickstart

```sh
# The mechanism, with a synthetic cataloger that pushes during the walk
cargo nextest run -p waybill --color never -E 'test(/catalog::dispatch::/)'

# The five readers: baselines saved at the base commit
cargo nextest run -p waybill --color never --test five_readers

# 29 on the interface; the pilot carries 3 fields by hand
cargo nextest run -p waybill --color never --test cataloger_reachability

# Mutations
python3 -I -B specs/1694-five-readers-on-trait/measurements/mutate.py <out file>

# The gate
./scripts/gate.sh \
  --expect '>>> all pre-PR checks passed\.' \
  --expect '^ +Summary \[ *[0-9.]+s\] [1-9][0-9]* tests? run: [1-9][0-9]* passed( \([0-9]+ slow\))?(, [0-9]+ skipped)?$' \
  prepr -- ./scripts/pre-pr.sh
```
