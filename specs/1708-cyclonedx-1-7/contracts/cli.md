# Contract: CLI and documents

## Flag

```
waybill sbom scan     … [--cyclonedx-version <1.6|1.7>]
waybill sbom generate … [--cyclonedx-version <1.6|1.7>]
```

- **Environment variable:** `WAYBILL_CYCLONEDX_VERSION=1.6|1.7`. The flag wins when both are set.
- **Default:** `1.6`.
- **Errors:** any other value is refused by argument parsing, before any scan, with a message listing `1.6` and `1.7` and a non-zero exit status.

## Documents

- **At 1.6 (or with no setting):** every document is byte-identical to today's.
- **At 1.7:** the CycloneDX document has `"specVersion": "1.7"` and otherwise equals the 1.6 document of the same scan, and it validates against the CycloneDX 1.7 JSON schema.
- **SPDX:** unchanged at either setting.

## Inputs

- **`--supplement-cdx <file>`:** a document with `specVersion` `1.7` is accepted. The refusal for other versions lists `1.4` / `1.5` / `1.6` / `1.7`.
- **`sbom edit`:**
  - a 1.7 document is edited and written back as 1.7, and its derivation record says `"format": "cyclonedx-1.7"`;
  - a 1.6 document behaves exactly as today;
  - other versions are refused with a message listing `1.6` and `1.7`.
