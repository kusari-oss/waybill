//! Spec 2006 (#2157): what a reader tells the edge loop (`scan_fs/mod.rs`)
//! so that C115 names only declared dependencies that are missing.
//!
//! Each travels on the entry as an internal annotation, never emitted
//! (`waybill-scan/src/root_selector.rs` `COMPONENT_KEYS`):
//! - [`PROVIDES_KEY`]: the names a deb or opkg package `Provides:`, so a
//!   dependency on one resolves to its providers;
//! - [`ALTERNATIVES_KEY`]: dpkg's `a | b` groups, so a group is one
//!   dependency. opkg's groups are C116 (`waybill:dep-alternative-alternates`);
//! - [`MARKER_GATED_KEY`]: pypi requirements behind an environment marker,
//!   so one the resolution left out goes to C349, not C115.

use std::collections::BTreeMap;
use std::sync::OnceLock;

/// Internal: a JSON array of the names this package provides, sorted.
pub const PROVIDES_KEY: &str = "waybill:package-provides";
/// Internal: a JSON array of dpkg alternative groups, each an array of two or
/// more names in declared order, as they stand in `depends`.
pub const ALTERNATIVES_KEY: &str = "waybill:depends-alternatives";
/// Internal: `{"<depends name>": "<requirement as written>"}`.
pub const MARKER_GATED_KEY: &str = "waybill:marker-gated-depends";
/// C349: the marker-gated requirements that resolved to no component.
pub const MARKER_EXCLUDED_KEY: &str = "waybill:marker-excluded-deps";

/// The package name of one `Depends:`/`Provides:` item: the version
/// constraint (`(>= 1.0)`) and the multiarch qualifier (`:any`) dropped.
pub fn control_name(item: &str) -> &str {
    let name = item.trim();
    let name = name.split_once('(').map_or(name, |(before, _)| before.trim());
    name.split_once(':').map_or(name, |(before, _)| before.trim())
}

/// Records a `Provides:` field's names on `annotations`, when it has any.
pub fn set_provides(annotations: &mut BTreeMap<String, serde_json::Value>, raw: Option<&str>) {
    let Some(raw) = raw else { return };
    let mut names: Vec<String> = raw
        .split(',')
        .map(control_name)
        .filter(|n| !n.is_empty())
        .map(str::to_string)
        .collect();
    names.sort();
    names.dedup();
    if !names.is_empty() {
        annotations.insert(PROVIDES_KEY.to_string(), serde_json::json!(names));
    }
}

/// The names an entry provides.
pub fn provides(annotations: &BTreeMap<String, serde_json::Value>) -> Vec<&str> {
    annotations
        .get(PROVIDES_KEY)
        .and_then(|v| v.as_array())
        .map(|a| a.iter().filter_map(|n| n.as_str()).collect())
        .unwrap_or_default()
}

/// An entry's alternative groups: dpkg's [`ALTERNATIVES_KEY`], or opkg's C116
/// map of a group's first member to the rest. Each group in declared order.
pub fn alternative_groups(annotations: &BTreeMap<String, serde_json::Value>) -> Vec<Vec<String>> {
    let names = |v: &serde_json::Value| -> Vec<String> {
        v.as_array()
            .map(|a| a.iter().filter_map(|n| n.as_str().map(str::to_string)).collect())
            .unwrap_or_default()
    };
    if let Some(groups) = annotations.get(ALTERNATIVES_KEY).and_then(|v| v.as_array()) {
        return groups.iter().map(names).filter(|g| g.len() > 1).collect();
    }
    let Some(map) = annotations.get("waybill:dep-alternative-alternates").and_then(|v| v.as_object()) else {
        return Vec::new();
    };
    map.iter()
        .map(|(first, rest)| std::iter::once(first.clone()).chain(names(rest)).collect::<Vec<_>>())
        .filter(|g| g.len() > 1)
        .collect()
}

/// The requirement as written behind a marker-gated `depends` name.
pub fn marker_gated<'a>(annotations: &'a BTreeMap<String, serde_json::Value>, name: &str) -> Option<&'a str> {
    annotations.get(MARKER_GATED_KEY)?.as_object()?.get(name)?.as_str()
}

/// Records the marker-gated requirements among `kept`, as (`depends` name,
/// requirement as written), when there are any.
pub fn set_marker_gated<'a>(
    annotations: &mut BTreeMap<String, serde_json::Value>,
    kept: impl IntoIterator<Item = (String, &'a str)>,
) {
    let map: serde_json::Map<String, serde_json::Value> = kept
        .into_iter()
        .filter(|(_, req)| has_environment_marker(req))
        .map(|(name, req)| (name, serde_json::Value::String(req.trim().to_string())))
        .collect();
    if !map.is_empty() {
        annotations.insert(MARKER_GATED_KEY.to_string(), serde_json::Value::Object(map));
    }
}

/// Spec 2006 (#2157, D1): whether a PEP 508 requirement's marker has a
/// clause other than `extra == …`, which only the resolution's environment
/// decides. Markers are not evaluated.
/// Should the pattern not compile, no requirement is marker-gated, so a miss
/// stays in C115, where it is seen.
pub fn has_environment_marker(req: &str) -> bool {
    static EXTRA: OnceLock<Option<regex::Regex>> = OnceLock::new();
    let Some(re) = EXTRA
        .get_or_init(|| regex::Regex::new(r#"extra\s*==\s*["'][^"']+["']|\band\b|\bor\b|[()\s]"#).ok())
        .as_ref()
    else {
        return false;
    };
    req.split_once(';').is_some_and(|(_, marker)| !re.replace_all(marker, "").is_empty())
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;

    #[test]
    fn s2006_provides_drop_versions_and_architectures() {
        let mut a = BTreeMap::new();
        set_provides(&mut a, Some("debconf-2.0, perlapi-5.40.0 (= 5.40.0), libfoo:any, debconf-2.0"));
        assert_eq!(provides(&a), ["debconf-2.0", "libfoo", "perlapi-5.40.0"]);
        let mut none = BTreeMap::new();
        set_provides(&mut none, Some(" , "));
        assert!(none.is_empty());
    }

    #[test]
    fn s2006_groups_come_from_dpkg_or_from_c116() {
        let mut dpkg = BTreeMap::new();
        dpkg.insert(ALTERNATIVES_KEY.to_string(), serde_json::json!([["a", "b"], ["c"]]));
        assert_eq!(alternative_groups(&dpkg), [vec!["a".to_string(), "b".to_string()]]);
        let mut opkg = BTreeMap::new();
        opkg.insert("waybill:dep-alternative-alternates".to_string(), serde_json::json!({"x": ["y", "z"]}));
        assert_eq!(alternative_groups(&opkg), [vec!["x".to_string(), "y".to_string(), "z".to_string()]]);
    }

    #[test]
    fn s2006_only_environment_markers_are_marker_gated() {
        let mut a = BTreeMap::new();
        set_marker_gated(
            &mut a,
            [
                ("plain".to_string(), "plain>=1"),
                ("extra".to_string(), "extra; extra == \"dev\""),
                ("win".to_string(), "win; platform_system == \"Windows\""),
            ],
        );
        assert_eq!(marker_gated(&a, "win"), Some("win; platform_system == \"Windows\""));
        assert_eq!(marker_gated(&a, "plain"), None);
        assert_eq!(marker_gated(&a, "extra"), None);
    }
}
