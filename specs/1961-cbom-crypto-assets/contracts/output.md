# Contract: what a `--cbom` scan writes

## CycloneDX (1.6 and 1.7)

- One `components[]` entry per asset: `type: cryptographic-asset`, `bom-ref` = its id, `name`, `cryptoProperties` (1.7 fields only under `--cyclonedx-version 1.7`), `evidence.occurrences[]` (`location`, `symbol`, `additionalContext` = the level, or the level followed by `, test` for a test-only occurrence), property `waybill:crypto-evidence` (strongest level).
- A test-only asset (every occurrence test-only) has `scope: "excluded"`.
- Each provider's `dependencies[]` entry lists the asset in `provides`; each asset has its own `dependencies[]` entry.
- A composition `{"aggregate": "incomplete", "assemblies": [asset ids]}`.
- `metadata.properties`: `waybill:crypto-coverage`.
- Never: `relatedCryptoMaterialProperties.value`, or any key material.

## SPDX 2.3

- One package per asset: `name`, `SPDXID`, `downloadLocation: NOASSERTION`, `filesAnalyzed: false`, `primaryPackagePurpose: OTHER`, annotations `waybill:crypto-asset` (`{id, cryptoProperties, occurrences}`, each occurrence with its `test_only`) and `waybill:crypto-evidence`.
- `provides`: `OTHER` with comment `provides`, provider → asset package.
- Document annotation `waybill:crypto-coverage`.

## SPDX 3

- `software_Package` per asset with `software_primaryPurpose: other` and the same two annotations; `provides` as `other` with comment `provides`; the coverage annotation on the document.
- Valid under `spdx3-validate`.

## Parity

B6, C329, C330 and C331 agree across the three formats (SC-006). Their extractors key every value by asset id (`<provider purl>-><asset id>`, `<asset id>=<value>`), so agreement is per asset, not per set of values.
