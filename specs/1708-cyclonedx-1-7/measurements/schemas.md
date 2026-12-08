# Vendored schemas (T001)

Fetched from `https://raw.githubusercontent.com/CycloneDX/specification/1.7/schema/` on 2026-12-08.

| Vendored as | Upstream file | sha256 |
|---|---|---|
| `cyclonedx-1.7.json` | `bom-1.7.schema.json` | `df472ef4aaf593904c479293723a1a5c191d6672715c93b3c0b5c318f3914221` |
| `cryptography-defs.schema.json` | `cryptography-defs.schema.json` | `018ea7f78b5208ec647cfd10f669cc9c26aba6aceb79c4da7f9c0ef4c99b60de` |
| `jsf-0.82.schema.json` | `jsf-0.82.schema.json` | `2faf5eb3651f2ae5f46091a131770d8d847bbd121139d19c85fc7051bfa58c46` |

`jsf-0.82.schema.json` was already vendored for 1.6 (spec 777, commit `cf50e0e0`), and is kept as it is. It is **not** byte-identical to the tag's copy, because the vendored file is minified. Its content is identical (`jq -S` of both: no difference), and the 1.6 and 1.7 tags ship the same file (`cmp`). The checksum above is the vendored, minified file's.

The SPDX reference stays a stub in tests, as for 1.6 (`tests/common/cdx_schema.rs`).
