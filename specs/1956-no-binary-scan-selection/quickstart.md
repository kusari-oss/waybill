# Quickstart: checking the fold

## The two forms agree (SC-001)

```sh
mkdir -p /tmp/nbs && printf '[package]\nname = "waybill-fixture-nbs"\nversion = "0.1.0"\n' > /tmp/nbs/Cargo.toml
for v in --no-binary-scan=all --catalogers=-binary,-go_binary; do
  target/debug/waybill sbom scan --path /tmp/nbs --offline --format cyclonedx-json --output /tmp/nbs-$v.cdx.json "$v"
  jq -r '.metadata.properties[] | select(.name|test("graph-completeness|catalogers-selected|cataloger-failures")) | "\(.name)=\(.value)"' "/tmp/nbs-$v.cdx.json"
done
```

Both print `partial` with the same reason, C255 and C256; only the first also has C153.

## Tests

```sh
cargo nextest run --workspace --no-fail-fast --color never --lib --bins \
  --test cataloger_selection --test no_binary_scan_us3_annotation --test binary_tier_cataloger
```

## No other document changes (SC-002)

```sh
./scripts/pre-pr.sh
gh workflow run public-corpus.yml --ref 1956-no-binary-scan-selection -f branch=1956-no-binary-scan-selection
```
