# Contract: document records C341 and C342

Both are document-scope `DocumentFact`s (spec 1722), written in all three formats:
- **CycloneDX:** a `metadata.properties[]` entry, value = compact JSON array.
- **SPDX 2.3:** a document annotation.
- **SPDX 3:** an `Annotation` on the `SpdxDocument`.

Each is absent when its list is empty. Catalog rows with `cdx_anno!`/`spdx23_anno!`/`spdx3_anno!` extractors, `SymmetricEqual`, scope `document`.

## C341 `waybill:unnamed-declarations`

`[{"declaration": <as written>, "file": <root-relative>, "reason": <vocab>}]`, sorted by (file, declaration), de-duplicated.

`reason` ∈ `path-not-a-project`, `path-outside-scan-root`, `url-not-a-distribution`, `gradle-variable-unresolved`.

**Producers:** the pip reader (requirement lines), the Gradle and Kotlin DSL readers (coordinates). They return the internal fact `UNNAMED_DECLARATIONS`, which `read_all` inserts as `UNNAMED_DECLARATIONS_DOC`.

**Archive members:** `Across::Union` with `Rebase` (`<archive>!/<file>`).

## C342 `waybill:template-manifests`

`[{"file": <root-relative>, "lockfiles": [<root-relative>…], "marker": "{{" | "<%"}]`, sorted by file.

**Producers:** `pass:template-manifests`, plus pip's `REJECTED_TEMPLATES` fact.

**Archive members:** as C341.
