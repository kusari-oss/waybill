# Quickstart: checking this feature

```sh
# The baselines and every test of this feature
cargo nextest run -p waybill --test os_readers_on_trait --color never

# No moved reader is called directly again
cargo nextest run -p waybill --test cataloger_reachability --color never

# The interface's own tests (claims, admit, lost producers)
cargo nextest run -p waybill --lib --color never -E 'test(/catalog::/)'

# The full gate
./scripts/gate.sh \
  --expect '>>> all pre-PR checks passed\.' \
  --expect '^ +Summary \[ *[0-9.]+s\] [1-9][0-9]* tests? run: [1-9][0-9]* passed( \([0-9]+ slow\))?(, [0-9]+ skipped)?$' \
  prepr -- ./scripts/pre-pr.sh
```

By hand, on a tree with a dpkg database whose status file is not valid UTF-8:

```sh
waybill sbom scan --path <tree> --offline --format cyclonedx-json --output /dev/stdout \
  | jq '.metadata.properties[] | select(.name == "waybill:cataloger-failures")'
```

Expected: one record, `cataloger: dpkg`, `reason: unreadable-input`, `file: var/lib/dpkg/status`.

Corpus: `gh workflow run public-corpus.yml -f branch=1696-os-readers-claimed-paths -f regen_goldens=true`, then compare all 87 files with the committed ones.
