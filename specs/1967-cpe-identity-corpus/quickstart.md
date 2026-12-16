# Quickstart: spec 1967

## See a CPE that comes from a library's other name

A tree with SQLite's pkg-config file and nothing else (`sqlite3.pc`, `Version: 3.54.1`):

```sh
waybill --offline sbom scan --path <tree> --format cyclonedx-json --output cyclonedx-json=out.cdx.json
jq -r '.. | objects | select(.purl? == "pkg:generic/sqlite3@3.54.1") | .cpe' out.cdx.json
# cpe:2.3:a:sqlite:sqlite:3.54.1:*:*:*:*:*:*:*
```

The component keeps its name and package URL. The CPE comes from the library `sqlite`, which lists `sqlite3` among its names in the identity corpus.

## See which corpus commit the CPEs came from

```sh
jq -r '.metadata.properties[] | select(.name == "waybill:identity-corpus") | .value' out.cdx.json
waybill corpus status
```

## Override one library's CPEs locally

A directory with `cpe/index.json` and `cpe/<slug>.json` (the format in `contracts/cpe-data.md`):

```sh
waybill sbom scan --path <tree> --corpus-source <dir> ...
```

C332 lists the directory's digest with the slug under `overrides`. An operator's `--cpe-map` still wins over both.

## Reproduce the gap measurement

```sh
specs/1967-cpe-identity-corpus/measurements/cpe_gap.sh \
  <identity corpus clone> <commit> <out dir> <cyclonedx documents>...
```
