# Quickstart: checking spec 1972

## A directory of applications

```sh
mkdir -p /tmp/s1972/cellar/appA/lib /tmp/s1972/cellar/appB/lib
# put an executable JAR in appA/lib and a fat JAR in appB/lib (the suite builds them)
waybill sbom scan --path /tmp/s1972/cellar --format cyclonedx-json --output a.cdx.json
jq -r '.metadata.component.purl' a.cdx.json             # pkg:generic/cellar@0.0.0
jq -r '[.. | .purl? // empty | select(startswith("pkg:maven/"))] | length' a.cdx.json   # 2
```

## One subject in three formats

```sh
waybill sbom scan --path <tree with only target/waybill-fixture-app-1.0.0.jar> \
  --format cyclonedx-json,spdx-2.3-json,spdx-3-json --output out
jq -r '.metadata.component["bom-ref"], .dependencies[0].ref' out.cdx.json   # both the pkg:maven URL
```

## Naming the root changes nothing

```sh
waybill sbom scan --path tree --output a.cdx.json
waybill sbom scan --path tree --root-name waybill-fixture-root --output b.cdx.json
# same unreachable set, same reasons:
jq -S '[.components[] | {purl, r: ([.properties[]? | select(.name=="waybill:orphan-reason") | .value][0])}] | sort_by(.purl)' a.cdx.json > a.r
jq -S '[.components[] | {purl, r: ([.properties[]? | select(.name=="waybill:orphan-reason") | .value][0])}] | sort_by(.purl)' b.cdx.json > b.r
diff a.r b.r
```

## caliptra-sw

`measurements/check_caliptra.py <no-flag.cdx.json> <root-purl.cdx.json>` checks:
- that both documents reach the same set and give the same reasons;
- that no unreachable non-file component lacks a reason;
- that the flake inputs and the four Go modules carry their corrected labels.
