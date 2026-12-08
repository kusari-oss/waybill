# Quickstart

All real trees (ROCm, other projects, controls) are fetched and scanned only in `kusari-sandbox/waybill-fixture-therock-sdk`:

```sh
gh workflow run census-1706.yml -R kusari-sandbox/waybill-fixture-therock-sdk -f waybill_ref=<ref> -f base_ref=<base>
```

Locally, synthetic trees only:

```sh
cargo nextest run -p waybill --test test_runner_evidence --color never
```
