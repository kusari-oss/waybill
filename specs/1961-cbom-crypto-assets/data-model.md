# Data model: cryptographic assets

## CryptoAsset (beside the components; not a `ResolvedComponent`)

| Field | Type | Notes |
|---|---|---|
| `id` | string | `crypto/<asset_type>/<name lowercased>[@<oid>]`; deterministic; the CycloneDX bom-ref |
| `asset_type` | `AssetType` | `algorithm` or `protocol` in this spec (`certificate`, `related-crypto-material` reserved for the next) |
| `name` | string | canonical name from the table (for example `SHA-256`, `TLS`) |
| `crypto_properties` | object | CycloneDX `cryptoProperties`, 1.7 field set; 1.6 output drops `algorithmFamily`, `ellipticCurve`, maps `key-wrap` → `other` |
| `occurrences` | `[Occurrence]` | union by (path, symbol) |
| `providers` | `[purl]` | resolved by the provider pass; may be empty (counted) |
| `strongest` | `EvidenceLevel` | max of the occurrences' levels |

**Identity:** asset type + canonical name + known parameters (clarification 2). Two findings with the same id are one asset.

**Merge:** occurrences unioned by (path, symbol); providers unioned; strongest level kept; name and `crypto_properties` from the first finding in entry order, so a built-in finding wins over an import's (spec 1960's entries-last order).

**Test-only:** an asset is test-only when every occurrence is `test_only`.

## Occurrence

| Field | Type | Notes |
|---|---|---|
| `path` | relative path | the source file or binary, root-relative (`<archive>!/<member>` inside archives) |
| `symbol` | string | the Go package path (`crypto/sha256`, `golang.org/x/crypto/argon2`) |
| `level` | `EvidenceLevel` | |
| `test_only` | bool | a `_test.go` import |

## EvidenceLevel (ordered, extensible)

`imported` < `linked` < `used`. Waybill's detectors write `imported` (source) and `linked` (binary); `used` arrives only from imports and plugins in this spec.

## Package table row (`go_crypto/packages.tsv`)

| Column | Notes |
|---|---|
| package | Go import path (`crypto/sha512`) |
| asset_type | `algorithm` / `protocol` / `none` (generic packages, by name) |
| name | canonical name |
| family | CycloneDX 1.7 `algorithmFamily` |
| primitive | CycloneDX primitive |
| oid | where defined |
| nist_quantum_level | only where parameter-independent or fixed (R9) |
| source | citation for any security level |

## Coverage record (C331, document)

`{detectors, evidence, binaries_unread, packages_unmapped, providers_unresolved}`, written whenever `--cbom` is given.

## Rows

| Row | Key | Scope |
|---|---|---|
| B6 | crypto `provides` edge | relationship |
| C329 | `waybill:crypto-asset` | component (SPDX carrier; CycloneDX native) |
| C330 | `waybill:crypto-evidence` | component |
| C331 | `waybill:crypto-coverage` | document |

## Flow

`go_binary` (under `--cbom`) → internal fact: linked packages per binary → `go_crypto` (plus its own `*.go` walk) → assets by identity → provider pass → `ScanArtifacts.crypto_assets` → `--split` / archive merge → emitters. Imported documents' `crypto_assets` join at the cataloger output like built-in ones (entries-last order, spec 1960).
