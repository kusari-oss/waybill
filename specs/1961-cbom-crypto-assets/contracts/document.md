# Contract: `crypto_assets` in the cataloger document (v1)

Read `docs/reference/cataloger-documents.md#trust` first.

```json
"crypto_assets": [
  {
    "id": "crypto/algorithm/sha-256@2.16.840.1.101.3.4.2.1",
    "asset_type": "algorithm",
    "name": "SHA-256",
    "crypto_properties": {"assetType": "algorithm", "algorithmProperties": {"algorithmFamily": "SHA-2", "primitive": "hash", "cryptoFunctions": ["digest"]}, "oid": "2.16.840.1.101.3.4.2.1"},
    "providers": ["pkg:golang/stdlib@v1.27.3"],
    "occurrences": [{"path": "cmd/app/main.go", "symbol": "crypto/sha256", "level": "imported"}]
  }
]
```

Import checks (each refusal names the file or plugin and `crypto_assets[i]`):
- `id` has the form `crypto/<asset_type>/<name>[@<oid>]`;
- `asset_type` is `algorithm` or `protocol` (certificates and related material are refused until the next spec);
- `crypto_properties` is an object; `relatedCryptoMaterialProperties` and any `value` field are refused (no key material);
- `providers` are valid package URLs;
- occurrence paths follow spec 1958's path rules; `level` is `imported`, `linked` or `used`.

The dump writes the section for `go_crypto` and for imports.
