//! C340 `waybill:host-cache-facts`: the facts a component took from a cache
//! on the scanning host (spec 1988), as an array since spec 1991: one element
//! per cache, `{"cache", "fields"[, "fetched"]}`, sorted by `cache`, its
//! `fields` sorted and deduplicated. A component can take facts from two
//! caches, a crates.io crate's authors from the host's registry sources and
//! its licence from a cached deps.dev answer, for instance. C340 has been in
//! no release in its object form (research R2).

use std::collections::BTreeMap;

use serde_json::{json, Value};

/// C340's key.
pub(crate) const KEY: &str = "waybill:host-cache-facts";

/// Records that `fields` came from `cache`, fetched at `fetched` (RFC 3339)
/// when the cache records when its answer was fetched. Merges with what the
/// component already carries: one element per cache, the union of its fields
/// and the earliest `fetched`.
pub(crate) fn add(annotations: &mut BTreeMap<String, Value>, cache: &str, fields: &[&str], fetched: Option<String>) {
    let mut by: BTreeMap<String, (Vec<String>, Option<String>)> = BTreeMap::new();
    let existing = match annotations.get(KEY) {
        Some(Value::Array(a)) => a.clone(),
        Some(v @ Value::Object(_)) => vec![v.clone()],
        _ => Vec::new(),
    };
    for e in existing {
        let Some(c) = e["cache"].as_str() else { continue };
        let entry = by.entry(c.to_string()).or_default();
        entry.0.extend(e["fields"].as_array().into_iter().flatten().filter_map(|f| f.as_str().map(str::to_string)));
        entry.1 = earliest(entry.1.take(), e["fetched"].as_str().map(str::to_string));
    }
    let entry = by.entry(cache.to_string()).or_default();
    entry.0.extend(fields.iter().map(|f| f.to_string()));
    entry.1 = earliest(entry.1.take(), fetched);
    let elements: Vec<Value> = by
        .into_iter()
        .map(|(cache, (mut fields, fetched))| {
            fields.sort();
            fields.dedup();
            let mut e = json!({"cache": cache, "fields": fields});
            if let Some(f) = fetched {
                e["fetched"] = Value::String(f);
            }
            e
        })
        .collect();
    annotations.insert(KEY.to_string(), Value::Array(elements));
}

/// RFC 3339 UTC strings of one form order as they read.
fn earliest(a: Option<String>, b: Option<String>) -> Option<String> {
    match (a, b) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (a, b) => a.or(b),
    }
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;

    #[test]
    fn s1991_one_element_per_cache_sorted() {
        let mut a = BTreeMap::new();
        add(&mut a, "deps-dev", &["licenses", "deps-dev-match"], Some("2026-12-22T10:00:00Z".into()));
        add(&mut a, "cargo-registry-src", &["authors"], None);
        assert_eq!(
            a[KEY],
            json!([
                {"cache": "cargo-registry-src", "fields": ["authors"]},
                {"cache": "deps-dev", "fields": ["deps-dev-match", "licenses"], "fetched": "2026-12-22T10:00:00Z"}
            ])
        );
    }

    #[test]
    fn s1991_one_cache_merges_fields_and_keeps_the_earliest_fetch() {
        let mut a = BTreeMap::new();
        add(&mut a, "deps-dev", &["licenses"], Some("2026-12-22T10:00:00Z".into()));
        add(&mut a, "deps-dev", &["licenses", "external-references"], Some("2026-12-22T09:00:00Z".into()));
        assert_eq!(
            a[KEY],
            json!([{"cache": "deps-dev", "fields": ["external-references", "licenses"], "fetched": "2026-12-22T09:00:00Z"}])
        );
    }

    /// An object written before spec 1991 is read as one element.
    #[test]
    fn s1991_an_object_becomes_an_element() {
        let mut a = BTreeMap::new();
        a.insert(KEY.to_string(), json!({"cache": "cargo-git-checkout", "fields": ["licenses"]}));
        add(&mut a, "deps-dev", &["deps-dev-match"], Some("2026-12-22T10:00:00Z".into()));
        assert_eq!(a[KEY].as_array().unwrap().len(), 2);
        assert_eq!(a[KEY][0], json!({"cache": "cargo-git-checkout", "fields": ["licenses"]}));
    }
}
