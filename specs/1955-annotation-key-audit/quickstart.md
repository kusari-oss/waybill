# Quickstart: checking the annotation keys

## The boundary (US2, SC-003)

```sh
cargo nextest run -p waybill-common -E 'test(/s1955_/)' --color never
cargo test --release -p waybill-common s1955
```

The cases:
- a component with `waybill:waybill-fixture-unknown` is refused, and the error names it;
- one with an internal key (`waybill:is-workspace-root`) is refused as internal;
- one with only catalogued component keys round-trips;
- `"acme_corp_owner": "Bill"` passes.

## The list and the catalog (US3)

```sh
cargo nextest run -p waybill -E 'test(/s1955_/)' --color never
```

This runs the list-against-catalog test both ways, the internal filter's set, the source scan and the document check, each with its control.

## No document changes (SC-004)

```sh
./scripts/pre-pr.sh
gh workflow run public-corpus.yml --ref 1955-annotation-key-audit -f branch=1955-annotation-key-audit
```

Check that the corpus run's `scanned commit:` line names the branch head.
