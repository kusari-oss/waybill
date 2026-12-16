# Contract: what a symbol identification writes (spec 1966)

## CycloneDX 1.6 and 1.7

A component with symbol evidence (it carries C283 in SPDX). Symbols only:

```json
{
  "purl": "pkg:generic/openssl",
  "evidence": {
    "identity": [
      {
        "field": "purl",
        "confidence": 0.8,
        "concludedValue": "pkg:generic/openssl",
        "methods": [
          {
            "technique": "binary-analysis",
            "confidence": 0.8,
            "value": "defines 356 of the 534 symbols in the libcrypto set of pkg:generic/openssl"
          }
        ]
      }
    ]
  },
  "properties": [
    { "name": "waybill:evidence-kind", "value": "symbol-fingerprint" },
    { "name": "waybill:version-range", "value": "{\"evidence\":\"series 3.5: defines 12 of the 190 symbols it added, and none of the 191 known symbols it lacks\",\"range\":\"vers:generic/>=3.5.0|<3.6.0\"}" }
  ]
}
```

The evidence text and counts above are illustrative; the measured values come from the implementation.

- **Value form:** `defines <matched> of the <total> symbols in the <file> set of pkg:generic/<library>`. `matched` and `total` are the best reached set's, as C283's.
- **Banner:** the one `binary-analysis` method keeps the banner's 0.85 and gains the `value`.
- **Joined record:** the identity entry keeps the record's `manifest-analysis` first; the `binary-analysis` method is 0.8 with the `value`. `concludedValue` is the record's purl, and the value names the library the symbols concluded. When a banner also identified the file, the `binary-analysis` method is the banner's 0.85 (one method per technique, at its strongest evidence); the SDK's zlib, expat, gmp, liblzma and ncurses records are this case.
- **Removed:** the property `waybill:fingerprint-symbols-matched` (C283). Its counts are in the method's `value`.
- **Unchanged:** `waybill:evidence-kind`; every non-symbol component.

## SPDX 2.3 and 3.0.1

- C283 stays an annotation, `"n/m"`.
- The D1 evidence annotation's confidence is 0.8 for symbols-only components.
- C335 is an annotation with the same JSON object.

## C335 `waybill:version-range`

- **Value:** a JSON object, keys sorted on the wire: `{"evidence": "...", "range": "vers:generic/..."}`.
- **Range:** `>=X.Y.0` and/or `<X.Y.0`, lower first, joined by `|`. The first series in the data has no lower bound; the last has no upper bound (research R4).
- **Present** only on a component with no version, identified by a library whose `versions` describe a set file the file reached.
- **Never** on a component with a version.

## Catalog

- **C335** `waybill:version-range`, component scope, all three formats, `SymmetricEqual`. Principle V clause: no format has a field for a version range; CycloneDX 1.7's `versionRange` is for an external component's accepted range.
- **C283**: its CycloneDX cell names `evidence.identity[].methods[].value` (`binary-analysis`). The extractor reads `M/T` from the value.
- **C334** `waybill:identity-candidates`: not added (research R2).

## Census line

`binary tier symbol sets (spec 1965)` gains `ranges=<n> ranges_declined=<n>`.

## CHANGELOG (wire changes)

- **Confidence:** symbol identifications' confidence drops from 0.85 to 0.8, in CycloneDX `evidence.identity[]` and SPDX's D1 annotation.
- **CycloneDX identity:** a symbol identification's identity entry gains `concludedValue`, and its `binary-analysis` method gains `value`.
- **C283:** `waybill:fingerprint-symbols-matched` is no longer a CycloneDX property; SPDX keeps it.
- **New row:** C335 `waybill:version-range`.
