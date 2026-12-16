# Quickstart: spec 1965

## See a fork identified

```sh
# A LibreSSL tool today is called OpenSSL; after this change, LibreSSL.
waybill sbom scan --path /opt/homebrew/Cellar/libressl --format cyclonedx-json --output o.json --offline
jq '[.. | objects | select(.properties? and any(.properties[]; .name == "waybill:evidence-kind" and .value == "symbol-fingerprint")) | .purl] | unique' o.json
```

## See where the data came from

```sh
waybill corpus status            # the commit in use (embedded, cached or --corpus-rev)
jq '.metadata.properties[] | select(.name == "waybill:identity-corpus") | .value | fromjson' o.json
```

## Add a private set

```sh
mkdir -p mysets/symbols
# mysets/symbols/index.json: {"version": 1, "entries": [{"slug": "waybill-fixture-lib", "path": "waybill-fixture-lib.json"}]}
# mysets/symbols/waybill-fixture-lib.json: {"slug": "waybill-fixture-lib", "names": ["waybill-fixture-lib"],
#   "symbols": [{"file": "libwaybill-fixture", "defined": ["wf_a", "wf_b", "wf_c", "wf_d"], "min_share": 0.75,
#                "curated": {"record": "local", "waybill_file": "n/a", "waybill_file_sha256": "<64 hex>", "required": 3}}]}
waybill sbom scan --path ./tree --corpus-source ./mysets ...
```

## Old flags

```sh
waybill sbom scan --path ./tree --fingerprints-rev <SHA> ...   # one WARN, then exactly --corpus-rev <SHA>
waybill fingerprints fetch                                      # one WARN, then exactly `waybill corpus update`
```

## Checks this spec runs

- `cargo nextest run -p waybill --test fingerprint_symbol_sets`
- `python3 -I -B specs/1965-fingerprint-symbol-engine/measurements/check_diff.py --self-test` then without it
- `bash scripts/check-identity-snapshot.sh` (both `libraries/` and `symbols/`)
