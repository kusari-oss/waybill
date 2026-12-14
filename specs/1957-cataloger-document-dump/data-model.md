# Data model: the cataloger document

## `CatalogDocument` (`scan_fs/catalog/document.rs`)

```text
{
  "schema": "waybill-cataloger-document/v0",
  "waybill_version": "<version::stated()>",
  "cataloger": "<id>",
  "status": "ran" | "degraded" | "input-deselected" | "lost" | "deselected" | "kept-out",
  "records": [ { "reason": "...", "file"?: "<relative>", "input"?: "<id>" } ],   // its C255 entries
  "entries": [ Entry ],                    // sorted (R6)
  "components": [ ResolvedComponent ],     // serde form; internal keys moved to process_state
  "relationships": [ Relationship ],
  "claims": { "os": ["<relative>"], "other": ["<relative>"] },
  "facts": [ { "id": "<fact id>", "value": <JSON> } ]   // document facts only
}
```

Empty lists and objects are omitted.

## `Entry`

| Group | Fields |
|---|---|
| identity | `purl`, `name`, `version`, `arch`, `raw_version` |
| where found | `source_path`, `extra_source_paths` (relative, R4) |
| declared | `depends` (raw names, sorted, de-duplicated), `depends_ecosystem`, `requirement_ranges`, `lifecycle_scope`, `build_inclusion` |
| about it | `maintainer`, `source_type`, `licenses`, `hashes`, `parent_purl`, `binary_role` |
| evidence | `sbom_tier`, `evidence_kind`, `confidence` (spec 1954 texts) |
| `binary` (only if set) | `binary_class`, `binary_stripped`, `linkage_kind`, `binary_packed`, `buildinfo_status`, `detected_go` |
| `ecosystem` (only if set) | `npm_role`, `co_owned_by`, `shade_relocation` |
| `annotations` | catalogued `waybill:` keys and keys outside the namespace |
| `process_state` | spec 1955's internal keys (clarification 1) |

## Rules

- **Paths** go through `document::relative`:
  - under the root → relative, with `/` separators;
  - a `path+file://` marker → relative inside the marker;
  - anything else → `outside-scan-root:<file name>`.

  Claims lose their inode numbers.
- **Internal facts are omitted.** A fact is written only if it has a JSON form (`Fact::json`).
- **Not captured:** archive member runs (`ScanRequest::for_member` → `dump: None`).

## `DumpSink`

A mutex-guarded collection of documents. It is created by `scan_cmd` when `--dump-catalogers` is given, and reaches the dispatcher through `CatalogContext.dump`.
