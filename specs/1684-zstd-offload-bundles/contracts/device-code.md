# Contract: compressed offload bundles on the wire (spec 1684)

This amends spec 1682's `contracts/device-code.md` for C250 `waybill:device-code` and C251 `waybill:embedded-device-code`.

- **Encoding:** unchanged: canonical JSON with sorted keys, carried as a CycloneDX property or an SPDX annotation.
- **Parity:** `SymmetricEqual`.
- **Catalog:** the rows in `docs/reference/sbom-format-mapping.md` gain the new fields, and the extractors compare the whole value, so they need no change.

## A single compressed bundle whose entry table was read

```json
{"compressed":{"method":"zstd","size":75913,"uncompressed-size":412160,"version":3},"entries":["host-x86_64-unknown-linux-gnu-","hipv4-amdgcn-amd-amdhsa--gfx1150"],"kind":"offload-bundle","targets":["gfx1150"]}
```

- `entries` and `targets` follow the uncompressed-bundle rules of spec 1682.
- `compressed` stays.
- **`entries-read` is absent.** It appears, as `false`, only on a record whose entries were not read.

## A single compressed bundle whose entry table was not read

The record is unchanged from today:

```json
{"compressed":{"method":"zstd","size":1000,"uncompressed-size":5000,"version":3},"entries-read":false,"kind":"offload-bundle"}
```

## A byte range (file or section) holding more than one bundle

```json
{"bundles":3,"compressed-bundles":2,"entries":["host-x86_64-unknown-linux-gnu-","hipv4-amdgcn-amd-amdhsa--gfx1150","hipv4-amdgcn-amd-amdhsa--gfx942"],"section":".hip_fatbin","size":152000,"targets":["gfx1150","gfx942"],"unread-bundles":1}
```

| Field | Rule |
|---|---|
| `bundles` | present only when the range holds more than one bundle |
| `entries` | every bundle's entry IDs, in first-seen order, each once |
| `targets` | the sorted union |
| `compressed` | absent: it describes one bundle |
| `compressed-bundles` | present when at least one bundle is compressed |
| `unread-bundles` | present when at least one compressed bundle kept a header-only record |
| `entries-read: false` | present only when no bundle's entries were read |

C251 keeps `section` and `size` (the whole section). C250 keeps `kind`.

## Absent when

- **No compressed bundle and no multi-bundle range:** byte-identical to today (FR-009).
- **The corpus:** it holds neither (research R2), so all 84 golden files are unchanged.

## Counters

The binary pass's INFO line gains:
- `compressed_bundles_read`;
- `compressed_bundles_unread`, by reason (research R8);
- `multi_bundle_sections`.
