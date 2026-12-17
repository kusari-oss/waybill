# Quickstart: checking spec 1974

## A tool module under `.citools/`

```sh
# tree: app/{go.mod,go.sum}, .citools/lint/{go.mod,go.sum} requiring a linter's dependencies
waybill sbom scan --path tree --offline --format cyclonedx-json --output o.cdx.json
jq -r '.components[] | select(.purl | startswith("pkg:golang/")) | [.purl, .scope // "required", ([.properties[]? | select(.name=="waybill:lifecycle-scope-derivation") | .value][0] // "")] | @tsv' o.cdx.json
# the linter's dependencies: excluded, hidden-directory
```

## A `go.mod` with no `go.sum`

```sh
# tree: m/go.mod requiring github.com/gorilla/mux v1.8.0, no go.sum
waybill sbom scan --path tree --offline --format cyclonedx-json --output o.cdx.json
jq -r '.components[] | select(.purl | startswith("pkg:golang/github.com/gorilla")) | [.purl, ([.properties[] | select(.name=="waybill:sbom-tier") | .value][0])] | @tsv' o.cdx.json
# pkg:golang/github.com/gorilla/mux@v1.8.0  design
```

## `+incompatible` beside `/v5`

```sh
# go.mod requiring github.com/golang-jwt/jwt v3.2.2+incompatible and .../jwt/v5 v5.4.0, with go.sum
jq -r '.components[].purl' o.cdx.json | grep golang-jwt
# both versions
```
