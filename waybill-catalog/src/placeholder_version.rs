//! Spec 2025: moved from `waybill-cli/src/enrich/request_key.rs`, since the
//! scanner's distribution-URL guard reads it too.

/// Milestone 1067 (#1058, US2) — a version string waybill synthesises when
/// it has none, which no registry publishes.
///
/// Used both to skip deps.dev lookups and, since #1119, by the
/// distribution-URL guard in `scan_fs`. `0.0.0` is excluded because it is
/// a real published version of some packages (npm).
pub fn is_placeholder_version(v: &str) -> bool {
    const PLACEHOLDERS: [&str; 7] = [
        "",
        "unknown",
        "0.0.0-unknown",
        "v0.0.0-unknown",
        "noassertion",
        "none",
        "latest",
    ];
    PLACEHOLDERS.iter().any(|p| p.eq_ignore_ascii_case(v))
}
