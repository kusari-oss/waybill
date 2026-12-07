# Quickstart

```sh
waybill catalogers list                       # what exists
waybill catalogers list --json | jq '.[].id'

waybill sbom scan --path . --catalogers -npm               # everything but npm
waybill sbom scan --path . --catalogers ecosystem:pypi     # only the Python catalogers
waybill sbom scan --path . --catalogers +nope              # refused: unknown cataloger or tag
```

A selected scan's document carries `waybill:catalogers-selected`. Its graph completeness is `partial`, with `cataloger-deselected: …` among the reasons.

Tests:

```sh
cargo nextest run -p waybill --test cataloger_selection --color never
```
