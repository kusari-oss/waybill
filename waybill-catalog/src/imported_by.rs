//! C325, `waybill:imported-by` (spec 1958): the documents an imported
//! component came from. Spec 2025: moved from `waybill-cli`'s
//! `scan_fs/catalog/import.rs`, which re-exports it, because the
//! de-duplicator unions it when it merges components.

/// C325: on every component an import contributed, the documents it came
/// from (FR-014). Unioned when de-duplication merges components.
pub const IMPORTED_BY_KEY: &str = "waybill:imported-by";

/// C325's value after merging two components' values: every document
/// either names, sorted, once each.
pub fn union_imported_by(a: &serde_json::Value, b: &serde_json::Value) -> serde_json::Value {
    let mut all: Vec<serde_json::Value> =
        [a, b].iter().filter_map(|v| v.as_array()).flatten().cloned().collect();
    all.sort_by_key(|v| v.to_string());
    all.dedup();
    serde_json::Value::Array(all)
}
