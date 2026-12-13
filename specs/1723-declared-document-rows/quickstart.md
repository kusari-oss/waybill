# Quickstart: checking spec 1723

```sh
# The new suite (baselines saved at c0b2bb3d):
cargo nextest run -p waybill --test declared_document_rows --color never

# The fact set's unit tests, the key audit and the declared-list check:
cargo nextest run -p waybill --lib catalog::facts --color never

# The catalog's scope against the registry and the extractors' behaviour:
cargo nextest run -p waybill --lib parity --color never

# Spec 1722's suite, unchanged:
cargo nextest run -p waybill --test document_facts --color never

# Re-save this suite's baselines (only on the base commit, T002):
WAYBILL_UPDATE_DECLARED_DOCUMENT_ROWS=1 cargo nextest run -p waybill --test declared_document_rows

# The carriers' field counts (SC-001):
python3 -I -B specs/1723-declared-document-rows/measurements/count_fields.py

# The gate:
./scripts/gate.sh \
  --expect '>>> all pre-PR checks passed\.' \
  --expect '^ +Summary \[ *[0-9.]+s\] [1-9][0-9]* tests? run: [1-9][0-9]* passed( \([0-9]+ slow\))?(, [0-9]+ skipped)?$' \
  prepr-1723 -- ./scripts/pre-pr.sh
```

**What to expect:**
- **Documents:** byte-identical to the base on every baseline and golden.
- **The archives INFO line:** unchanged.
- **The key audit fails:**
  - if a declared key is renamed to one with no catalog row;
  - if the catalog row of a declared key gets component scope;
  - if a new `DocumentFact` is not listed.
- **The scope tests fail** if any one row's catalog scope is changed alone.
