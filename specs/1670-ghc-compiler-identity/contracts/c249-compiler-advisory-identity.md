# Contract: C249 `waybill:compiler-advisory-identity`

Document-scope JSON object string, sorted keys, on `--nix-closure` scans whose
closure names at least one GHC compiler.

```json
{"compilers":["ghc-9.6.6","ghc-binary-9.2.4"],"ecosystem":"GHC","reason":"no-purl-type","schema":1}
```

| format | carrier |
|---|---|
| CycloneDX | `metadata.properties[]` entry `{name, value}` |
| SPDX 2.3 | document-level annotation, waybill comment envelope (as C219) |
| SPDX 3 | `Annotation` on the `SpdxDocument`, waybill comment envelope (as C219) |

Parity: `SymmetricEqual` across the three formats.

Meaning: the named compilers' advisories are published in OSV's `GHC`
ecosystem, and no identity in this document reaches it. `reason` values:
`no-purl-type` (the only value; a later value needs a spec). Consumers should
query that ecosystem by name `ghc` and the label's version themselves.
