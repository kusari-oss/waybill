# Inventory (T001; counts after: T017)

All counts are `grep` over `waybill-cli/src` and `waybill-common/src`, and are **approximate** (research R1). The exact site lists come from the compiler when each field's type changes.

## Before, at `7481bc27`

| Field | Lines not `None` | `field: Some(` / `field = Some(` | compared to a quoted literal | `.as_deref()`/`.as_str()` compared |
|---|---|---|---|---|
| `evidence_kind` | 107 | 51 | 2 | 4 |
| `sbom_tier` | 399 | 186 | 34 | 31 |
| `binary_class` | 39 | 9 | 3 | 0 |
| `linkage_kind` | 6 | 0 | 0 | 0 |
| `binary_packed` | 6 | 1 | 0 | 0 |
| `buildinfo_status` | 12 | 3 | 3 | 3 |
| `confidence` | not measurable (numeric confidences share the name) | 7 (`Some("…")` only) | 0 | — |

**Columns:**
- **"Lines not `None`"** excludes `field: None` and the declaration.
- **The comparison columns** are lines where the field is followed, within 60 or 40 characters, by `==` or `!=` and a quoted literal, or by `.as_deref()`/`.as_str()` and a comparison.

**`waybill:source-mechanism`:** 121 lines in 41 files.

## Readers of tier text outside the component

- **`sbom edit`** (`waybill-cli/src/edit/mod.rs:465–470`) aggregates phases from tier strings read from documents, through `aggregate_phases_from_tiers` and `aggregate_spdx3_sbom_types_from_tiers`.
- **`--retier`'s source tier** (`waybill-cli/src/cli/edit.rs`, `EditOp::Retier { from: String, … }`) is matched against document text. Its target is already a typed `SbomType`.
- **`tier_matches`** (`waybill-cli/src/cli/scan_cmd.rs`) compares with `"source"`, `"design"` and `"binary"`; no reader produces `"binary"` (research R9).
