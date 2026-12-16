# Quickstart: spec 1964

```sh
# 1. Predict, on the base's committed documents
python3 -I -B specs/1964-file-hash-technique/measurements/predict.py

# 2. After the change and regeneration: everything else unchanged
python3 -I -B specs/1964-file-hash-technique/measurements/check_diff.py

# 3. The focused suite
cargo nextest run --test file_hash_technique --no-fail-fast --color never
```

A scan of any binary then shows, in CycloneDX:

```sh
jq '.components[] | select(.purl | test("file-sha256=")) | .evidence.identity[0]' sbom.cdx.json
# {"confidence": 1.0, "field": "purl", "methods": [{"confidence": 1.0, "technique": "hash-comparison"}]}
```
