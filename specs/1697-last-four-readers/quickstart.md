# Quickstart: checking this feature

```sh
# The baselines and every test of this feature
cargo nextest run -p waybill --test last_four_readers --color never

# No reader is called directly
cargo nextest run -p waybill --test cataloger_reachability --color never

# The interface's and read_all's unit tests (binary target)
cargo nextest run -p waybill --color never -E 'test(/scan_fs::catalog::/) | test(/package_db::catalog_tests::/)'

# The full gate
./scripts/gate.sh \
  --expect '>>> all pre-PR checks passed\.' \
  --expect '^ +Summary \[ *[0-9.]+s\] [1-9][0-9]* tests? run: [1-9][0-9]* passed( \([0-9]+ slow\))?(, [0-9]+ skipped)?$' \
  prepr -- ./scripts/pre-pr.sh
```

By hand, on a directory whose `Chart.yaml` is not valid YAML:

```sh
waybill sbom scan --path <chart> --offline --format cyclonedx-json --output /dev/stdout \
  | jq '.metadata.properties[] | select(.name == "waybill:cataloger-failures")'
```

Expected: one record, `cataloger: helm`, `reason: unreadable-input`, `file: Chart.yaml`.

```sh
waybill --include-legacy-rpmdb sbom scan --path <tree> --offline --format cyclonedx-json --output /dev/null
```

Expected: one warning that the flag has no effect; exit status 0.

Corpus: `gh workflow run public-corpus.yml -f branch=1697-last-four-readers -f regen_goldens=true`, then compare all 87 files with the committed ones.
