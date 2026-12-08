# Quickstart

```sh
# CycloneDX 1.7
waybill sbom scan --path . --format cyclonedx-json --cyclonedx-version 1.7 --output sbom.cdx.json
jq -r .specVersion sbom.cdx.json        # 1.7

# the same, from the environment
WAYBILL_CYCLONEDX_VERSION=1.7 waybill sbom scan --path . --format cyclonedx-json --output sbom.cdx.json

# compare with 1.6: only specVersion differs
waybill sbom scan --path . --format cyclonedx-json --output a.json
waybill sbom scan --path . --format cyclonedx-json --cyclonedx-version 1.7 --output b.json
diff <(jq 'del(.specVersion, .serialNumber, .metadata.timestamp)' a.json) \
     <(jq 'del(.specVersion, .serialNumber, .metadata.timestamp)' b.json)   # empty

# a 1.7 document round-trips through waybill
waybill sbom edit … b.json             # stays 1.7
```

Re-run the pre-spec probe with `measurements/validate.py` (see `measurements/probe.md`).
