# Contract: a serialised component's closed values

This is the boundary a plugin's or an imported document's components cross (#453, #1485, #1836). It is the serde form of `waybill_common::resolution::ResolvedComponent`.

**Stability:** the vocabularies below are the stable promise. The rest of the struct is internal, with no stability promise until #1485 defines a cataloger document.

## Closed values

Each of these is a string from its vocabulary, or absent. Any other string is refused when the component is deserialised, in every build profile. The error names the field's catalog key and the value.

| Field | Catalog key and row | Values |
|---|---|---|
| `evidence_kind` | `waybill:evidence-kind`, C4 | as C4 lists |
| `sbom_tier` | `waybill:sbom-tier`, C5 | `analyzed`, `build`, `declared`, `deployed`, `design`, `image`, `source` |
| `binary_class` | `waybill:binary-class`, C10 | `elf`, `macho`, `pe`, `llvm-bitcode`, `clang-offload-bundle`, `archive`, `ar` |
| `linkage_kind` | `waybill:linkage-kind`, C12 | `dynamic`, `static`, `mixed` |
| `buildinfo_status` | `waybill:buildinfo-status`, C13 | `missing`, `unsupported` |
| `binary_packed` | `waybill:binary-packed`, C15 | `upx`, `none` |
| `confidence` | `waybill:confidence`, C16 | `heuristic`, `high` |
| `extra_annotations["waybill:source-mechanism"]` | C55 | as C55 lists |

`docs/reference/sbom-format-mapping.md` is the source a plugin author reads. A unit test keeps each row's `**Values:**` clause equal to its type.

## Open data

- **Every other key in `extra_annotations` is accepted with any JSON value,** for example `"acme_corp_owner": "Bill"`. Such keys are emitted as today (clarification 1).
- **What a plugin may put there, and whether waybill emits it, is not decided here.** That belongs to the annotation-key audit (#1835 item 2), which must not refuse such keys.
- **A field outside `extra_annotations`** that `ResolvedComponent` does not define is ignored on deserialisation, as today. Plugins carry their own data in the map.

## Not in this contract

- **New values:** adding one is a code change, the variant plus its catalog entry. There is no namespaced escape such as `other:<name>` (clarification 1).
- **`source_type`, `npm_role` and `co_owned_by`:** still free text (clarification 2).
- **Documents:** they are not this boundary. `sbom edit` reads tier text from any producer's documents and treats an unknown tier as having no phase, as today.
