# Data model: spec 1670

## CompilerAdvisoryIdentity (C249, document-scope)

Built from `ClosureCompilers.seen` (the compilers C219 also keys on).

| field | type | rule |
|---|---|---|
| `compilers` | sorted array of strings | every `GhcRelease.label` in `seen`: `ghc-9.6.6`, `ghc-binary-9.2.4`. Bootstrap compilers included (spec edge case) |
| `ecosystem` | string | `GHC`, the OSV ecosystem the advisories are published in |
| `reason` | closed enum string | `no-purl-type`: no purl type, CPE or property a probed scanner reads addresses the ecosystem (research R3) |
| `schema` | integer | `1` |

Encoded as a JSON object string with sorted keys, like C219.

**Applicability:** emitted iff the closure tier ran and `seen` is non-empty.
Otherwise absent, so the document is byte-identical to main.

**Invariants:**
- Every label matches C218's pattern `^ghc(-binary)?-[0-9]+(\.[0-9]+)+$`.
- `compilers` equals C219's `compilers` key set for the same document.
- No advisory identifiers, ranges or counts (waybill does no vulnerability work).

## Unchanged

`pkg:hackage/ghc@V` (boot library, C218) and `pkg:generic/ghc@V` (compiler
derivation, `closure-identity=not-in-package-set`) keep their purls,
CPEs (none) and annotations (FR-008).
