# Contract: licences from installed-tree files (US1)

## CycloneDX 1.6 / 1.7

Each licence this feature adds is one `components[].licenses[]` entry with `acknowledgement: "declared"` and `url` set to the licence file's root-relative path, percent-encoded as spec 1712's `iri_path` does.

- **A stated licence** (SPDX header or DEP-5):
  - a single listed id → `{"license": {"id": "MIT", "acknowledgement": "declared", "url": "share/doc/x/LICENSE"}}`;
  - a compound expression → the existing `licenses.rs` rules decide between `expression` and `license`; `url` is set only on `license` entries, because the `expression` choice has no `url`.
- **A text licence** → `{"license": {"name": "LicenseRef-<id>", "acknowledgement": "declared", "text": {"content": "<file text>", "contentType": "text/plain"}, "url": "share/doc/x/LICENSE"}}`.

The document validates against the official 1.6 and 1.7 schemas.

## SPDX 2.3

- `licenseDeclared` holds the expression: several licences are joined with `AND` by the existing rule.
- `licenseConcluded` is unchanged (`NOASSERTION` unless `--conclude-licenses` or enrichment).
- Each `LicenseRef-<id>` this feature adds has one `hasExtractedLicensingInfos[]` entry with `extractedText` = the file's text, not the milestone-153 placeholder.
- C263 `waybill:licence-files` is a package annotation (`MikebomAnnotationCommentV1`): a sorted JSON array of paths.

## SPDX 3.0.1

- `hasDeclaredLicense` → `simplelicensing_LicenseExpression`, as today.
- Each `LicenseRef-<id>` this feature adds has one `expandedlicensing_CustomLicense` with `simplelicensing_licenseText` = the file's text.
- C263 is a component Annotation element, same value.
- `spdx3-validate` passes.

## Parity

C263 is `SymmetricEqual`:
- CycloneDX: the sorted set of `licenses[].license.url` values, percent-decoded, on licences this feature added (those with a `url`);
- SPDX 2.3 and SPDX 3: the annotation.

Licence parity itself is unchanged: existing rows compare declared licence expressions.
