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

## Removed, and why (T007, T009)

| Removed | Batch | Why |
|---|---|---|
| `BINARY_CONFIDENCE_VALUES` (`scan_fs/binary/mod.rs`) | 1 | `Confidence` is the list; a value outside it cannot be built. |
| drift test `every_confidence_in_this_module_is_listed` | 1 | It scanned source for `confidence: Some("…")` literals, and none can exist any more, so it would check nothing. |
| the confidence half of `the_drift_scan_actually_finds_something` | 1 | It was the control for the test above. |
| the builder's `debug_assert!`s on confidence, binary class, linkage, packing | 1 | The types make them true by construction. |
| `PackerKind::as_str` (`scan_fs/binary/packer.rs`) | 1 | It wrote `"upx"` a second time. `PackerKind::vocabulary()` now gives the C15 value, and the text is written once, in `vocab.rs`. |
| `BINARY_EVIDENCE_KINDS` (`scan_fs/binary/mod.rs`) | 2 | `EvidenceKind::is_binary`, an exhaustive match in `vocab.rs`. Its rationale (#759) moved to `is_binary_derived`'s doc. |
| drift test `every_evidence_kind_in_this_module_is_listed`, and `the_drift_scan_actually_finds_something` | 2 | They scanned reader source for `evidence_kind: Some("…")` literals, of which none can exist any more. |
| the builder's evidence-kind `debug_assert!` and its hand list of 31 kinds | 2 | The type replaces both. `rpmdb-bdb` left with it (research R6). |
| kept: `s1648_every_binary_kind_has_a_technique`, `s1648_each_kind_has_its_decided_technique` | 2 | They still check something the type does not: that each binary kind has a technique. They now iterate `EvidenceKind::ALL`. |

**Also in batch 2:**
- **The archive-file categoriser** (`package_db/mod.rs::is_archive_file_evidence_kind`) delegates to a new exhaustive `EvidenceKind::is_archive_file` in `vocab.rs`, so a new kind needs a decision there. Not in the plan; added for FR-005.
- **`binary_kind_technique` takes `EvidenceKind`.** It returns `None` early for non-binary kinds and matches the 8 binary kinds; its `_` arm carries the comment the task rule requires.
- **Not this field:** `"go-buildinfo"` in `go_binary.rs` is a census log label, not an evidence kind, and stays text.

**Also typed in batch 1:**
- `BinaryScan.binary_class` (`binary/entry.rs`), `&'static str` before: its comparisons in `binary/scan.rs` (19) and `binary/mod.rs` (3) are matches or equality on `BinaryClass`.
- `static_lib::CLASS` and `entry::ARCHIVE_CLASS` are `BinaryClass` constants.
- The Go reader's diagnostic takes `BuildinfoStatus`; its log lines keep their text, through `as_str()`.
