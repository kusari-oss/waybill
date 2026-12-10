# Contract: what the documents say (FR-008, FR-010)

## C62 `waybill:lifecycle-scope-derivation`, three new values

| Value | Scope | Rule |
|---|---|---|
| `named-by-test` | Test | `contracts/naming-rule.md` step 2 |
| `installed-example-directory` | Development | `contracts/example-directories.md` |
| `named-by-example` | Development | `contracts/naming-rule.md` step 4 |

**In each format.** The scope is stated as the existing rules state it: CycloneDX `scope: excluded` plus `waybill:lifecycle-scope`, the SPDX 2.3 inverted relationship, and SPDX 3's `LifecycleScopedRelationship`.

**SPDX 3 purpose.** `named-by-test` joins `TestRule::ALL` for `scoped_by_this_feature`, so its components carry `software_primaryPurpose: test`, with the role kept as `software_additionalPurpose`. The two Development values do not.

The catalogued value lists (`docs/reference/sbom-format-mapping.md` C62, and the parity extractors if they enumerate C62's values) gain the three.

## C226 `waybill:test-scope-coverage`

**`scoped`** gains a key per new rule (its C62 value), only when its count is non-zero. Counts are of components.

**Two new top-level keys,** each present only when non-empty:

```json
"not-named": ["share/hip/catch_tests/uuidList", "..."],
"kept-runtime": [{"by": "lib/x/runtime-prog", "path": "share/x/kernel.bin"}]
```

- **`not-named`:** sorted root-relative paths (FR-007).
- **`kept-runtime`:** sorted by `path`. `by` is the root-relative path of a runtime namer, or the PURL of a runtime dependent when it has no path.
- **Size:** both are bounded by the components the pass saw, as C227's lists are.

**Byte identity (FR-010).** A tree in which none of the three rules scopes anything, and in which `not-named` and `kept-runtime` are empty, keeps C226 byte-identical. When C226 would otherwise be absent (`wire()` returns `None`), it stays absent unless a new rule scoped something or `kept-runtime` is non-empty.
