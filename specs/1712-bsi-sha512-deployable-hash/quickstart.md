# Quickstart: spec 1712

## SHA-512 on file components (default)

```sh
waybill sbom scan --path <tree with an ELF> --format cyclonedx-json,spdx-2.3-json,spdx-3-json
jq -r '[.. | objects | select(has("bom-ref")) | select(.purl? // "" | test("file-sha256=")) | .hashes | map(.alg)] | unique' waybill.cdx.json
# [["SHA-256","SHA-512"]]
sha512sum <the ELF>   # equals the SHA-512 content
```

## The BSI profile

```sh
waybill sbom scan --path <tree> --profile bsi-tr-03183 --format cyclonedx-json,spdx-3-json
jq '.. | objects | select(.type? == "distribution")' waybill.cdx.json
jq '.["@graph"][] | select(.relationshipType? == "hasDistributionArtifact")' waybill.spdx3.json
jq -r '.metadata.properties[] | select(.name == "waybill:profile") | .value' waybill.cdx.json   # bsi-tr-03183
waybill sbom scan --path <tree> --profile nonsense   # refused, exit 2, lists bsi-tr-03183
```

## The cost probe

`specs/1712-bsi-sha512-deployable-hash/measurements/hashbench/README.md`.

## Tests

`cargo nextest run -p waybill --test bsi_sha512_deployable_hash`; baselines regenerate with `WAYBILL_UPDATE_BSI_SHA512_DEPLOYABLE_HASH=1`.
