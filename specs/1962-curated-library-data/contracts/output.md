# Contract: what documents carry (spec 1962)

## The corpus in use (every document, release builds)

- **CycloneDX (native):** a `metadata.tools.components[]` entry: `{"type": "data", "name": "waybill-fingerprints", "version": "<40-hex commit>", "data": [{"type": "dataset", "name": "waybill identity corpus"}], "externalReferences": [{"type": "vcs", "url": "https://github.com/kusari-sandbox/waybill-fingerprints"}]}`, after waybill's own tool component.
- **All three formats:** document row C332 `waybill:identity-corpus`, the CorpusRecord (data-model.md). CycloneDX writes it as compact JSON in `metadata.properties`; SPDX 2.3 and SPDX 3 as the envelope's value.

## Identifications from a local source

Component row C333 `waybill:identity-source`, `local:<12-hex>`, in all three formats.

## Test mode (clarify, R11)

With the debug-only placeholder switch (`WAYBILL_PLACEHOLDER_VERSION`, spec 1691's gate), the `data` tool component, C332 and C333 are not written, so committed baselines are unchanged. The switch has no effect in a release build. The new suite pins all three, with the switch unset.

## Unchanged

Every identification (library, version, name join, boundary verdict, CPE) is byte-identical with the embedded snapshot (FR-004). Milestone 108's C58 `waybill:fingerprint-corpus-sha` is unchanged.

## Catalog rows

C332 (document) and C333 (component): `docs/reference/sbom-format-mapping.md`, with extractors. C333 goes in `annotation_keys.rs`. C332 is declared as a document fact.
