# Probe: do today's documents validate as CycloneDX 1.7? (before the spec)

**Setup**
- `main` at `56d7a784`.
- **Schemas:** fetched from `https://raw.githubusercontent.com/CycloneDX/specification/1.7/schema/`: `bom-1.7.schema.json` (315,607 bytes), `spdx.schema.json`, `jsf-0.82.schema.json`, `cryptography-defs.schema.json`.
- **Validator:** Python `jsonschema` 4.26.0 with a `referencing` registry (`.venv/spdx3-validate`), run as `python -I -B validate.py <schema dir> <main schema> <version> <file list>`.
- **Documents:** every `*cdx*` JSON under `waybill-cli/tests/fixtures`, plus the two ROCm SBOMs (SDK, TheRock source): 246 files, 245 of them CycloneDX.
- **Version:** each document's `specVersion` is set to the version under test.
- **Serial number:** where the goldens mask `serialNumber` as `<masked>`, it is replaced by a valid UUID.

**Results**

| Run | Documents | Invalid |
|---|---|---|
| vendored 1.6 schema, as 1.6, before the serial number was replaced (control) | 245 | 227, all `serialNumber` pattern (the goldens' mask) |
| vendored 1.6 schema, as 1.6 | 245 | 0 |
| **1.7 schema, as 1.7** | **245** | **0** |
| 1.7 schema, three documents broken on purpose (unknown component type; unknown hash algorithm and short digest; unknown lifecycle phase) | 3 | 3 |
