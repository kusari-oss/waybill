# Quickstart: checking a component's closed values

## The refusal (US1, SC-003)

```sh
cargo nextest run -p waybill-common -E 'test(/vocab/)' --color never
cargo test --release -p waybill-common vocab
```

What to expect:
- **Unknown values:** for each of the eight vocabularies, one case refuses a component carrying an unknown value, with the vocabulary's key in the error.
- **Known values:** one case round-trips a component with known values to identical text.
- **Custom keys:** one case keeps `"acme_corp_owner": "Bill"`.

The second command runs the same tests in a release build.

## Documents unchanged (US2, SC-002)

```sh
./scripts/pre-pr.sh
```

Every committed document holding these rows passes unchanged: from 4 files (`waybill:buildinfo-status`) to 368 (`waybill:sbom-tier`).

The corpus runs on the branch head. Use the branch input, or the run scans `main`:

```sh
gh workflow run public-corpus.yml --ref 1954-component-value-types -f branch=1954-component-value-types
```

Check that its `scanned commit:` line names the branch head.

## The catalog (US3, SC-004)

```sh
cargo nextest run -p waybill -E 'test(/s1954_.*catalog/)' --color never
```

Two ways to see it fail:
- Add a value to one type without its catalog entry: the test fails, naming the row and the value.
- Delete a value from a row's `**Values:**` clause: it fails the other way.

## Exhaustive matches (US4, SC-001)

`measurements/inventory.md` records the grep counts of free-text sets and comparisons, before and after.
