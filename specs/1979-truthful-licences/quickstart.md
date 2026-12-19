# Quickstart: verify spec 1979

## The four issue fixtures

```
# #2044, online (empty deps.dev cache) and offline: dompurify carries one
# expression, (MPL-2.0 OR Apache-2.0), in all three formats, never with AND.
HOME=$(mktemp -d) waybill sbom scan --path <npm fixture> --format cyclonedx-json,spdx-2.3-json …
HOME=$(mktemp -d) waybill --offline sbom scan --path <npm fixture> …

# #2043: the two composer packages carry MIT and MIT OR Apache-2.0.
# #2056: both Go modules carry Apache-2.0 (exact text), with C263.
# #2046: waybill-fixture-codec@1.2.3, MIT; vcpkg-cmake is the port's build dependency.
waybill --offline sbom scan --path <fixture> …
```

## Real trees (SC-002)

```
specs/1979-truthful-licences/measurements/fetch_trees.sh <trees>
real_trees.sh <new binary> <after> offline go-agent=… kubernetes=… rustdesk=… bookstack=…
real_trees.sh <new binary> <after> pair express=… guice=… (and the others in before.md)
own_data.py <tree> <after>/<name>.off.cdx.json
licence_classes.py <after>/<name>.off.cdx.json <after>/<name>.on.cdx.json
```

Expected:
- `doubled` 0 in every tree, and Guice's 3 `differs` now declared `Apache-2.0` with C343 `package` entries;
- BookStack: 149 licensed;
- go-agent: 60 of 63 licensed; Kubernetes: 34 of 39;
- rustdesk: the overlay-provided dependencies versioned, and licensed where the port states one.

## Documents

- `scripts/corpus-diff-local.sh`: only go-cobra, go-opentelemetry and pants-example-golang differ, each by its root module's licence.
- `measurements/check.py --controls`, then `check.py`: 0 unpredicted differences.
- `spdx3-validate` and the CycloneDX schema on documents carrying C343 and C344.
