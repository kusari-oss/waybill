# Quickstart

```sh
# The rule and the ladder
cargo nextest run -p waybill --color never -E 'test(/root_selector::/)'

# Baselines: reproduction, one tree per inferring rule, the stray-lockfile cases
cargo nextest run -p waybill --color never --test root_when_reader_lost

# The census: which rule fires on each cached corpus target with no named root
bash specs/1695-root-when-reader-lost/measurements/census.sh

# Mutations
python3 -I -B specs/1695-root-when-reader-lost/measurements/mutate.py <out file>

# The gate
./scripts/gate.sh \
  --expect '>>> all pre-PR checks passed\.' \
  --expect '^ +Summary \[ *[0-9.]+s\] [1-9][0-9]* tests? run: [1-9][0-9]* passed( \([0-9]+ slow\))?(, [0-9]+ skipped)?$' \
  prepr -- ./scripts/pre-pr.sh
```
