# Contract: what documents carry (spec 1962)

## The corpus in use (every document, release builds)

- **CycloneDX (native):** a `metadata.tools.components[]` entry: `{"type": "data", "name": "waybill-fingerprints", "version": "<40-hex commit>", "data": [{"type": "dataset", "name": "waybill identity corpus"}], "externalReferences": [{"type": "vcs", "url": "https://github.com/kusari-sandbox/waybill-fingerprints"}]}`, after waybill's own tool component.
- **All three formats:** document row C332 `waybill:identity-corpus`, the CorpusRecord (data-model.md). CycloneDX writes it as compact JSON in `metadata.properties`; SPDX 2.3 and SPDX 3 as the envelope's value.

## Identifications from a local source

- **CycloneDX (native):** one more `metadata.tools.components[]` entry per local source, `{"type": "data", "bom-ref": "identity-source-<12-hex>", "name": "waybill identity source", "version": "local:<12-hex>", "data": [{"type": "dataset", "name": "local identity entries"}]}`. Each component identified by that source's entry lists the bom-ref in `evidence.identity[].tools`.
- **SPDX 2.3 and SPDX 3:** component row C333 `waybill:identity-source`, `local:<12-hex>`. It is a parity bridge: no SPDX field names what determined an identity.
- **The C333 extractor** reads the CycloneDX side from `evidence.identity[].tools` and the referenced component's version, so the three formats are compared on the same value.

## Test mode (clarify, R11)

With the debug-only placeholder switch (`WAYBILL_PLACEHOLDER_VERSION`, spec 1691's gate), none of these is written: the `data` tool components, the `evidence.identity[].tools` references, C332 or C333. So committed baselines are unchanged. The switch has no effect in a release build. The new suite pins all three, with the switch unset.

## Unchanged

Every identification (library, version, name join, boundary verdict, CPE) is byte-identical with the embedded snapshot (FR-004). Milestone 108's C58 `waybill:fingerprint-corpus-sha` is unchanged.

## Catalog rows

C332 (document) and C333 (component): `docs/reference/sbom-format-mapping.md`, with extractors. C333 goes in `annotation_keys.rs`. C332 is declared as a document fact.
