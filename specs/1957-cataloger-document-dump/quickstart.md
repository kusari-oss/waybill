# Quickstart: the cataloger documents

```sh
target/debug/waybill sbom scan --path <tree> --offline --dump-catalogers /tmp/docs --output /tmp/out.cdx.json
ls /tmp/docs                               # one <cataloger>.json per cataloger
jq '{cataloger, status, n: (.entries | length)}' /tmp/docs/*.json
```

## Tests

```sh
cargo nextest run --workspace --no-fail-fast --color never --lib --bins --test cataloger_documents
WAYBILL_UPDATE_CATALOGER_DOCUMENTS=1 cargo nextest run --test cataloger_documents   # regenerate the reader goldens
```

## Unchanged SBOMs (SC-004)

```sh
./scripts/pre-pr.sh
gh workflow run public-corpus.yml --ref 1957-cataloger-document-dump -f branch=1957-cataloger-document-dump
```
