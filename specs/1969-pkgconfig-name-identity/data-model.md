# Data model: pkg-config `Name:` as identity evidence

## pkg-config record (existing, extended)

| Field | Meaning |
|---|---|
| `name` | the file stem, declared case (unchanged; module identity for `Requires:`, link and binary matching) |
| `module_name` | **new**: the `Name:` line, expanded; `None` when absent |
| `version`, `requires`, `requires_private`, `link_names`, … | unchanged |

## Library resolution

- `library_of(name) -> Option<slug>`: the corpus library whose slug equals `name`, else the one library listing it (`IdentityCatalog::only_library_named_ignoring_case`, new; spec 1967's `only_library_named` is exact case). A name two libraries list resolves to none (`shares_name`). Case is ignored.
- `named_library(module_name) -> Option<slug>`: `library_of(whole value)`, else `library_of(part before the first "-")`.

## The rule

A record is **identified by its `Name:`** when `named_library(module_name)` is some library `L`, and either:
- `library_of(stem)` is a different library; or
- the stem is a name more than one library lists.

When it is:

| Field | Value |
|---|---|
| purl | `pkg:generic/<L>@<version>` |
| entry `name` | `L` |
| `waybill:pkg-config-name` (C336) | `[{"file", "name"}]`, the record's `.pc` path (root-relative) and `Name:` value |

Every other record is unchanged: no `Name:`, a `Name:` naming nothing, or the stem's own library.

## C336 `waybill:pkg-config-name`

| Format | Where |
|---|---|
| CycloneDX | the `value` of the component's `manifest-analysis` identity method, as `Name: <value> (<file>)` per entry, joined with `; `; no property |
| SPDX 2.3, SPDX 3 | an annotation, the JSON array |
| Merge | unioned and sorted, like C325 |

Component scope, a catalog row with three extractors, and a key in `COMPONENT_KEYS`.
