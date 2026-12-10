# Data model: Licences for installed trees, and the document root for a TheRock install

All state is in process for one scan. Nothing persists beyond the emitted documents.

## Licence file (internal fact `licence_files::FILES`)

| Field | Type | Notes |
|---|---|---|
| `path` | root-relative, `/`-separated | e.g. `share/doc/rocblas/LICENSE.md` |
| `prefix` | root-relative, possibly empty | `<P>` in `<P>/share/doc/<name>/`; `lib/rocm_sysdeps` for `mpfr` |
| `name` | `Option<String>` | `<name>`; `None` for a file directly under `share/doc` |
| `content` | `Result<Vec<u8>, Unread>` | `Unread::{Unreadable, OverSizeLimit}`, capped at 128 KiB (R6) |

**Collected by** the `licence_files` cataloger. Paths in `ctx.os_claims` are never collected (FR-010).

## Licence (what a file gives; R3)

```text
enum FileLicence {
    Stated(Vec<SpdxExpression>),          // SPDX header, or DEP-5 License: values
    Text { reference: String, text: String }, // LicenseRef-<16 base32 of SHA-256(bytes)>, UTF-8 text
    Unread(Reason),                        // not-utf8, unreadable, over-size-limit
}
```

## Attribution (R2)

For each `<P>/share/doc/<name>` directory with at least one licence file:

```text
candidates = package entries (not file-level, not file-tier, not binary tier)
             with name == <name> ignoring ASCII case
             and a source path under <P>/ (any path when <P> is empty)
distinct PURLs among candidates:
  1  -> every entry with that PURL, if its `licenses` is empty, gains the directory's licences
  0  -> unattributed: no-component
  >1 -> unattributed: several-components
```

An entry with non-empty `licenses` is left unchanged (FR-008).

## Entry changes

| Field / annotation | Value | Emitted? |
|---|---|---|
| `licenses` | stated expressions, then `LicenseRef-<id>` per text file, ordered by file path | yes (declared) |
| `waybill:licence-texts` | `{ "LicenseRef-<id>": { "text": …, "path": … } }` | **no**, internal; read by the emitters |
| `waybill:licence-files` (C263) | sorted JSON array of the root-relative paths that gave a licence | SPDX 2.3 and SPDX 3 annotation; CycloneDX through `license.url` |

## Coverage (C264 `waybill:licence-coverage`, document scope)

Illustrative only: the numbers mix two different scans to show every key.

```json
{
  "attached": 35,
  "homebrew": {"absent": 5, "read": 169, "unread": [{"formula": "…", "reason": "unsupported-form"}]},
  "unattributed": [{"path": "share/doc/NOTICES.txt", "reason": "not-in-a-package-directory"},
                   {"path": "share/doc/rocr/LICENSE.md", "reason": "no-component"}]
}
```

- Keys are sorted. `unattributed` is sorted by `path`, `unread` by `formula`.
- `homebrew` is present only when a formula source was read; `unread` only when non-empty.
- The whole row is absent when there is nothing to report (FR-016).

**Reasons**
- Files: `no-component`, `several-components`, `not-in-a-package-directory`, `unreadable`, `over-size-limit`, `not-utf8`, `already-licensed`.
- Homebrew: `unsupported-form`, `invalid-expression`.

## Homebrew formula licence (R8)

```text
value     := string
           | list_form
           | string "=>" "{" "with:" string "}"
list_form := ("any_of:" | "all_of:") "[" item ("," item)* ","? "]"
item      := value | "{" list_form "}" | list_form
```

- `any_of` → `OR`, `all_of` → `AND`; composite operands are parenthesised.
- `with:` → `<id> WITH <exception>`.
- Then `SpdxExpression::try_canonical`.
- Anything else → `unsupported-form`.

The result becomes the formula entry's `licenses`, a declared licence.

## TheRock release root (R9)

Emitted by `therock::read_manifest` only when the manifest's root-relative path is `share/therock/therock_manifest.json` and `rocm_package_version` is present.

| Field | Value |
|---|---|
| PURL | `pkg:generic/rocm@<rocm_package_version>` |
| name | `rocm` |
| C55 `waybill:source-mechanism` | `therock-manifest` |
| C40 `waybill:component-role` | `main-module` |
| `waybill:therock-release-root` | `true`, internal, not emitted |
| `therock::join::SOURCE_VCS_KEY` | `["git+https://github.com/ROCm/TheRock@<the_rock_commit>"]` → a native `vcs` external reference |
| depends | TheRock's PURL |
| source path | the manifest |

**Selection.** `select_root` gets a new rung after `NixEvaluatedPackage`: exactly one tagged component → `RootSelectionHeuristic::TheRockRelease` (`"therock-release"`, 0.95). An operator-named root takes precedence; `rocm` is then demoted to a library (milestone 860).
