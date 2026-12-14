# Contract: what an imported document or plugin may supply (v1)

Spec 1958's rules hold; this adds three sections. Read `docs/reference/cataloger-documents.md#trust` first: a plugin is arbitrary code, and waybill accepts what it supplies as written.

## `relationships`

```json
"relationships": [
  {"from": "pkg:generic/waybill-fixture-app@1.0.0", "to": "pkg:generic/waybill-fixture-lib@2.0.0", "type": "depends_on"},
  {"from": "pkg:generic/waybill-fixture-cryptolib@3.1.0", "to": "pkg:generic/waybill-fixture-crypto-api@1.0", "type": "provides"}
]
```

- **Ends:** `from` and `to` are package URLs. Either may be a component waybill found itself, or one an import supplied.
- **Types:** `type` is `depends_on`, `dev_depends_on`, `build_depends_on`, `test_depends_on`, `optional_depends_on` or `provides`.
- **An end not in the scan:** the edge is dropped, a WARN line names it, and it is listed in `waybill:imported-relationships-dropped`. The scan completes.
- **Kept edges** are listed in `waybill:imported-relationships`, by cataloger.

## `claims`

```json
"claims": {"other": ["lib/libwaybill-fixture-crypto.so.3"]}
```

- **Paths:** relative to the scan root, as for entries. A claimed file is not reported again by waybill's readers of claims: the binary tier, Maven, the Go-binary reader and the licence-file reader.
- **The file tier** does not read claims. A file an import reports as an entry is already not listed by it.
- **`os` claims** are refused.
- **A path that does not exist** is accepted, with a WARN.

## `facts`

```json
"facts": [{"id": "inventory-coverage", "value": {"assets": "libraries-only"}}]
```

- **Rows:** each fact becomes one document-scope property or annotation, keyed `<cataloger>:<id>` (a bare id is prefixed; `<cataloger>:<name>` is kept as written), in all three formats.
- **Keys:** `waybill:` keys, and keys under another prefix, are refused.

## Refusals

Each names the file or plugin and the item (`relationships[i]`, `claims.other[i]`, `facts[i]`), exit 1, nothing written:
- an invalid package URL or relationship type;
- a non-empty `claims.os`;
- a claimed path that is absolute, escapes the root, or is empty;
- a fact key with `waybill:` or another prefix.

## Order

Imports and plugins run before every built-in cataloger, so their claims are seen. Their entries still come after the built-in catalogers' entries, so a built-in finding wins a de-duplication tie.
