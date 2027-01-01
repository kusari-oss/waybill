//! Milestone 924 (#932): the marker files of ecosystems waybill has no reader
//! for. Spec 2025: moved from `waybill-cli/src/report/ecosystems.rs`, since the
//! scanner's passed-over inputs read it too; attributing a directory stays in
//! the report.

use std::collections::BTreeMap;
use std::sync::OnceLock;

const TABLE: &str = include_str!("unsupported_ecosystems.data");

/// marker filename → ecosystem name, for ecosystems with no reader.
pub fn unsupported_markers() -> &'static BTreeMap<String, String> {
    static T: OnceLock<BTreeMap<String, String>> = OnceLock::new();
    T.get_or_init(|| {
        TABLE
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
            .filter_map(|l| {
                let mut parts = l.split('\t');
                let marker = parts.next()?.trim();
                let eco = parts.next()?.trim();
                (!marker.is_empty() && !eco.is_empty())
                    .then(|| (marker.to_string(), eco.to_string()))
            })
            .collect()
    })
}
