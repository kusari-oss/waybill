# Contract: wire changes (spec 1687)

## Bundled components

- **Every tree in a vendored chain** becomes a bundled component of the binary. Each is versionless `pkg:generic/<name>`, nested under the binary, with `waybill:evidence-kind: embedded-source-path`, as top-level trees are since spec 1534.
- **The name** comes from `BUNDLED_ALIASES` when the directory has an entry (`boringssl-with-bazel` → `boringssl`), otherwise from the directory.

## New row C254 `waybill:bundled-tree-directory`

| | |
|---|---|
| Scope | component |
| Value | the vendored directory name a bundled tree's paths used, when `BUNDLED_ALIASES` renamed it (`"boringssl-with-bazel"`); a JSON array of names, encoded as a string and sorted, when several directory names alias to one component in the same binary |
| CycloneDX | `properties[]` entry |
| SPDX 2.3 | annotation `waybill:bundled-tree-directory` via `MikebomAnnotationCommentV1` |
| SPDX 3 | Annotation element on the package, same envelope |
| Parity | `SymmetricEqual` |
| Principle V | partial native fit only (CycloneDX `evidence.identity[].methods[].value`); no SPDX slot, and D1's parity is presence-only (research R4) |

## C228 `waybill:bundled-source-trees`

The definition text gains: "every vendored directory in a path counts, so a tree nested in another is a bundled tree too (spec 1687)". `components` counts after aliasing.

## Unchanged

- **Binaries whose paths have one vendored level:** their bundled components and C228 contributions are the same, except a top-level `boringssl-with-bazel`, which would be renamed by the alias. None is measured.
- **Documents with no bundled tree:** byte-identical.
