# Contract: invariant I17

- **Statement:** every component whose PURL carries `file-sha256=<hex>` has exactly one SHA-256 hash, equal to `<hex>`, in every format: CycloneDX `hashes[]` (`alg` `SHA-256`), SPDX 2.3 `checksums[]` (`algorithm` `SHA256`), SPDX 3 `verifiedUsing[]` (`algorithm` `sha256`).
- **Precondition:** the document has at least one such component. Otherwise the cell is n/a, never a vacuous pass.
- **Violation code:** `file-hash-missing` (no SHA-256, or one that differs) and `file-hash-repeated` (more than one SHA-256).
- **Corpus:** applies to `image-postgres16` (one ELF, one archive); n/a elsewhere.
- **Documented in** `docs/reference/sbom-invariants.md`.
