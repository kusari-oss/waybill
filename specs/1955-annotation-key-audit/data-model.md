# Data model: every `waybill:` annotation key is catalogued

## `waybill-common/src/types/annotation_keys.rs`

| Item | Meaning |
|---|---|
| `enum KeyKind { Component, Internal }` | `Component`: a catalogued key a component may carry and every format emits. `Internal`: a marker passes read, withheld from emission, never deserialised. |
| `const COMPONENT_KEYS: &[(&str, KeyKind)]` | Every `waybill:` component annotation key, sorted by key (a test checks the order). |
| `fn key_kind(key: &str) -> Option<KeyKind>` | A binary search over the list; `None` for a key not on it. |
| `struct UnknownKey { key: String, internal: bool }` | The refusal. thiserror; the message names the key and says whether it is unknown or internal. |

**Invariants:**
1. **Catalogued, both ways:** the `Component` keys equal the catalog's component-scope `waybill:` rows (`docs/reference/sbom-format-mapping.md`, spec 1723's `Scope`). A test fails in either direction.
2. **Internal keys never appear in any committed document** (the document check).
3. **No duplicates,** and the list is sorted.

## Deserialisation (`vocab::deserialize_annotations`, extended)

For each key in a component's annotation map:

| Key | Result |
|---|---|
| does not start with `waybill:` | accepted unchanged (spec 1954 FR-011) |
| `key_kind == Some(Component)` | accepted; for `waybill:source-mechanism`, the value is checked as in spec 1954 |
| `key_kind == Some(Internal)` | refused: `UnknownKey { internal: true }` |
| `key_kind == None` | refused: `UnknownKey { internal: false }` |

## The emitters' internal filter

`generate/root_selector.rs::is_internal_emission_key(key)` is `key_kind(key) == Some(KeyKind::Internal)`. `is_field_owned_annotation_key` is unchanged: field-owned keys are `Component`.

## The audits (`waybill-cli`, test-only)

**Source scan.** Every `"waybill:[a-z0-9-]+"` literal in the production part of a file is one of:
- on the list (`Component` or `Internal`);
- a catalogued document- or relationship-scope key.

**Document check.** For every committed document waybill wrote (the goldens and the baselines; input documents are excluded by a named list), every `waybill:` key it carries:
- is catalogued, at the scope where it appears (CycloneDX and SPDX 2.3; SPDX 3 at any scope);
- is not `Internal`.

`waybill:enrichment-patch[<digits>]` counts as its patterned document row (research R7).

## Catalog

**New rows:** one for each emitted key without a row (`keys.tsv`), each with:
- its scope;
- its location in each format;
- a `ParityExtractor` entry and three extractor lines (research R8).
