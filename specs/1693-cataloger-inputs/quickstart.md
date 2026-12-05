# Quickstart

```sh
# The mechanism, with synthetic catalogers
cargo nextest run -p waybill --color never -E 'test(/catalog::(inputs|dispatch)::/)'

# The four readers: baselines saved at the base commit
cargo nextest run -p waybill --color never --test cataloger_inputs

# 24 on the interface; every built-in's producers are listed before it
cargo nextest run -p waybill --color never --test cataloger_reachability

# Mutations
python3 -I -B specs/1693-cataloger-inputs/measurements/mutate.py

# The gate
./scripts/gate.sh \
  --expect '>>> all pre-PR checks passed\.' \
  --expect '^ +Summary \[ *[0-9.]+s\] [1-9][0-9]* tests? run: [1-9][0-9]* passed( \([0-9]+ slow\))?(, [0-9]+ skipped)?$' \
  prepr -- ./scripts/pre-pr.sh
```
