# Base (spec 1712, `df5ecc20`)

`waybill sbom scan --path <sdk> --format cyclonedx-json,spdx-2.3-json,spdx-3-json --offline`, exit 0.

| | CycloneDX | SPDX 2.3 | SPDX 3 |
|---|---|---|---|
| size (B) | 18,628,735 | 15,196,675 | 20,907,260 |
| SHA-512 entries | 0 | 0 | 0 |

These sizes are byte-for-byte the same as spec 1711's after-run: `df5ecc20` is that branch, merged.

File components, by C10 class: `elf` 1,668, `ar` 820, `clang-offload-bundle` 109, `llvm-bitcode` 91, `archive` 4 (2,692 with `file-sha256`), plus 104 file-tier. Together they are 11.92 GiB, one copy each (measured when the spec was written).

How each format holds the 104 file-tier components:
- **SPDX 3:** `software_File` elements, named by their bare filename (e.g. `update-web-ari.sh`), with one SHA-256 in `verifiedUsing`.
- **SPDX 2.3:** packages.
