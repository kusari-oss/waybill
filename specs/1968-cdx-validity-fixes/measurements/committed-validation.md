# Committed CycloneDX documents against their own schema (T005)

`waybill-cli/tests/cdx_validity.rs::s1968_every_committed_cyclonedx_document_validates`,
run at `6a97ce88f` (main `daf77d68` plus the spec) with the new validator (T003)
and no writer change.

**Selection:** every `*.json` under `waybill-cli/tests/fixtures` with
`bomFormat: CycloneDX`, skipping gitignored `*.actual.json`: 388 documents, all
`specVersion` 1.6 or 1.7. Research R6's 417 counted every tracked JSON file in the
repository; the other 29 are outside `tests/fixtures`.

**Masking:** goldens mask per-scan values.
- The `serialNumber` gets a valid UUID, as spec 1708's validation did.
- Every `"timestamp": "<masked>"` gets a valid date-time. 374 documents mask
  `metadata.timestamp`; `pre_join_passes/operator-inputs-valid.cdx.json` also
  masks three annotation timestamps. Without this, those were the only other
  failures (375 errors, every one `"<masked>" is not a "date-time"`).

**Result:** 2 documents fail, both on `licenses` (`oneOf`), and nothing else does.
This is exactly research R6's known answer:

| Document | Errors | Unlisted `license.id` |
|---|---|---|
| `public_corpus/image-postgres16/cdx.json` | 5 (components 10, 81, 120, 121, 122) | `SMAIL-GPL`, `Artistic-dist` |
| `installed_tree_licences/brew_forms.cdx.json` | 1 (component 3) | `HPND-export2-US` |

No exclusion is needed: `EXCLUDED` stays empty and SC-001 stands as written.

**Control:** with `tests/common/cdx_schema.rs` restored to its pre-1968 stub
(`{"type": "string"}` for `spdx.schema.json`):
- `s1968_the_validator_uses_each_versions_own_list` fails ("SMAIL-GPL is not on
  CycloneDX 1.6's list; the 1.6 validator must refuse it");
- `s1968_every_committed_cyclonedx_document_validates` passes, which is the blindness
  #1928 describes.
