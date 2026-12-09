# Contract: C262 `waybill:profile`

- **Scope:** document.
- **Present when:** `sbom scan` ran with `--profile` (or `WAYBILL_PROFILE`). It is absent otherwise.
- **Value:** the profile's name, a string. Today the only one is `bsi-tr-03183`. If more than one profile becomes selectable at once, the value becomes a sorted JSON array, and this row will say so.
- **Meaning:** the profile was requested, so the profile's output is in this document. For `bsi-tr-03183` that output is:
  - CycloneDX: `distribution` external references and `bsi:component:filename`;
  - SPDX 3: `hasDistributionArtifact` files, for file components.

  It does **not** state or imply conformance to BSI TR-03183-2. In particular, delivered executable files that are not components (#1926) are not listed. A document with C262 and no placement had no file component to place.
- **Carriers:** CycloneDX `metadata.properties[]`; SPDX 2.3 document-level annotation envelope; SPDX 3 document `Annotation`. Parity: `SymmetricEqual`.
