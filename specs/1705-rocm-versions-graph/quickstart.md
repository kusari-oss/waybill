# Quickstart

ROCm is never fetched or scanned locally. The ROCm measurements run in `kusari-sandbox/waybill-fixture-therock-sdk`:

```sh
gh workflow run census-1705.yml -R kusari-sandbox/waybill-fixture-therock-sdk -f waybill_ref=<ref> -f base_ref=main
gh workflow run measure-wheels.yml -R kusari-sandbox/waybill-fixture-therock-sdk -f waybill_ref=<ref>
```

Local tests use synthetic `waybill-fixture-*` trees:

```sh
cargo nextest run -p waybill --test rocm_versions_graph --color never
```
