# Contract: authors and suppliers

What a second component can observe: the documents in all three formats, the `--creator` / `--metadata-file` input forms, and the cataloger dump.

## Invariants

1. **Authors are not suppliers (FR-001, FR-004).** A gem, npm or pip component's supplier is what `supplier_from_purl` gives (a registry or an npm `@scope`), whether or not installed metadata was present. Its declared authors appear only in the formats' author fields.
2. **One author per declared author (FR-002).**
   - CycloneDX `authors[]` lists each.
   - SPDX 3 `originatedBy` lists one `Person` per distinct name.
   - SPDX 2.3 `originator` names the first.
   - An email is in the email slot (CycloneDX `email`, SPDX 2.3 `(email)`, SPDX 3 `externalIdentifier` of type `email`), never in a name.
3. **Maintainers are neither (FR-003).** npm `maintainers`, pip `Maintainer`/`Maintainer-email` and pyproject `[project].maintainers` appear nowhere in the document.
4. **The project's own package (FR-005, FR-006).**
   - A component with `waybill:component-role` `main-module` from its reader, including one later demoted (`waybill:demoted-from-main-module`), has no registry supplier.
   - A namespace supplier (maven group, golang host/owner, npm `@scope`) is kept.
   - Its manifest's authors are its authors.
5. **Creators (FR-007).**
   - `Person:` and `Organization:` accept `Name <email>` and `Name (email)`; `Organization:` also accepts a URL in either bracket.
   - The email and URL go to each format's own slots; SPDX 2.3 omits a URL.
   - SPDX 3 creator IRIs and every annotator are unchanged.
6. **Parity (FR-010).** Rows A5 (first author, name and email) and G5 (operator creators, name and email) agree across the three formats.

## Documents

**An installed npm package with `"author": {"name": "Waybill Fixture Author", "email": "author@example.invalid"}`:**

```json
{"type": "library", "name": "waybill-fixture-npm", "version": "1.0.0",
 "purl": "pkg:npm/waybill-fixture-npm@1.0.0",
 "supplier": {"name": "npmjs.com"},
 "authors": [{"name": "Waybill Fixture Author", "email": "author@example.invalid"}]}
```

- **SPDX 2.3:** `"supplier": "Organization: npmjs.com"`, `"originator": "Person: Waybill Fixture Author (author@example.invalid)"`.
- **SPDX 3:** `suppliedBy` the `npmjs.com` `Organization`, and `originatedBy` a `Person`:

```json
{"type": "Person", "name": "Waybill Fixture Author",
 "externalIdentifier": [{"type": "ExternalIdentifier", "externalIdentifierType": "email", "identifier": "author@example.invalid"}]}
```

**The project's own npm package, `"author": "App Author <app@example.invalid>"`:** no `supplier`, and `"authors": [{"name": "App Author", "email": "app@example.invalid"}]`. SPDX 2.3 has no `supplier` field, as for the cargo own package today (the probe's `main-cargo` row). SPDX 3 gives no `suppliedBy`.

**`--creator "Person: Ada <ada@example.invalid>" --creator "Organization: Acme (https://acme.example)"`:**
- **CycloneDX:** `metadata.authors` gains `{"name": "Ada", "email": "ada@example.invalid"}`, and `metadata.manufacturer` is `{"name": "Acme", "url": ["https://acme.example"]}`.
- **SPDX 2.3:** `creators` gains `"Person: Ada (ada@example.invalid)"` and `"Organization: Acme"`.
- **SPDX 3:** the `Person` named `Ada` with an `email` identifier, and the `Organization` named `Acme` with a `urlScheme` identifier. The IRIs are as before the change.

## Cataloger dump (`--dump-catalogers`, unstable)

A gem, npm or pip entry no longer has `maintainer`. Its authors are in `process_state` under `waybill:manifest-authors`, as a cargo crate's have been since spec 1988. Imports are unchanged: a document's `maintainer` is still the supplier.
