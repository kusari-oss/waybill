# The embedded license lists (T001)

Each file is CycloneDX/specification's `schema/spdx.schema.json`, byte for byte, at the
last commit that changed it on that version's branch (research R5). Fetched with
`gh api repos/CycloneDX/specification/contents/schema/spdx.schema.json?ref=<commit>`.

| File | Commit | Commit date | Bytes | SHA-256 | `enum` |
|---|---|---|---|---|---|
| `waybill-cli/src/generate/cyclonedx/spdx-1.6.schema.json` | `4017ce480224206a00d1bd6969d30d5fc996d2ef` | 2024-04-09 | 14,269 | `baa9d3bd1ed57b6751b0887edead6b5063ff53ff7429cf85d476c6c94af0166e` | 704 |
| `waybill-cli/src/generate/cyclonedx/spdx-1.7.schema.json` | `f33fae5e868cf1b79cfb9e8a9a8537087be5b1b7` | 2025-09-08 | 15,883 | `54a6288292bc6c90b0d3952f5f939f17436fa76704ffe68a46e5b78539c7cc1b` | 778 |

Both are byte-identical to the copies research R5 measured (fetched from the `1.6` and
`1.7` branches).
