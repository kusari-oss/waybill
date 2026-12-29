//! Post-merge enrichment: backfill author fields from installed package.json files.

use std::path::Path;

use waybill_catalog::authors::{set, Author, MANIFEST_AUTHORS_KEY};
use waybill_catalog::entry::PackageDbEntry;

pub(super) fn enrich_entries_with_installed_authors(
    project_root: &Path,
    entries: &mut [PackageDbEntry],
) {
    let nm_root = project_root.join("node_modules");
    if !nm_root.is_dir() {
        return;
    }
    for entry in entries.iter_mut() {
        // Spec 1989: an entry whose authors are already known keeps them.
        if entry.extra_annotations.contains_key(MANIFEST_AUTHORS_KEY) {
            continue;
        }
        // `name` may be scoped (`@babel/core`) — that maps to the
        // on-disk directory `node_modules/@babel/core/package.json`.
        let pkg_json_path = nm_root.join(&entry.name).join("package.json");
        let Ok(bytes) = std::fs::read(&pkg_json_path) else {
            continue;
        };
        let Ok(parsed): Result<serde_json::Value, _> =
            serde_json::from_slice(&bytes)
        else {
            continue;
        };
        if let Some(author) = extract_author(&parsed) {
            set(&mut entry.extra_annotations, &[author]);
        }
    }
}

/// Spec 1989 (#2136, research R2): an installed `package.json`'s `author`,
/// which is the package's author, never its supplier. npm's `author` is a
/// string (`"Alice <a@x> (https://alice.dev)"`) or an object (`{"name":
/// "Alice", "email": "a@x", "url": "https://alice.dev"}`); its URL is
/// dropped. `maintainers`, the registry accounts that may publish the
/// package, are not read (A2). `None` when `author` gives nothing usable.
pub(super) fn extract_author(pkg_json: &serde_json::Value) -> Option<Author> {
    match pkg_json.get("author")? {
        serde_json::Value::String(s) => Author::parse(s),
        serde_json::Value::Object(obj) => {
            let name = obj.get("name").and_then(|v| v.as_str());
            let email = obj.get("email").and_then(|v| v.as_str());
            Author::from_parts(name, email).filter(|_| name.is_some_and(|n| !n.trim().is_empty()))
        }
        _ => None,
    }
}

// -----------------------------------------------------------------------
// Tier C: root package.json fallback (FR-007a)

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;

    fn author(n: &str, e: Option<&str>) -> Option<Author> {
        Some(Author { name: n.into(), email: e.map(Into::into) })
    }

    #[test]
    fn extract_author_from_bare_string() {
        let pkg = serde_json::json!({
            "name": "logrus-ish",
            "author": "Alice Maintainer <alice@example.com>"
        });
        assert_eq!(extract_author(&pkg), author("Alice Maintainer", Some("alice@example.com")));
    }

    #[test]
    fn s1989_extract_author_from_a_string_with_a_url() {
        let pkg = serde_json::json!({"author": "Barney Rubble <b@rubble.example> (http://barnyrubble.example/)"});
        assert_eq!(extract_author(&pkg), author("Barney Rubble", Some("b@rubble.example")));
    }

    #[test]
    fn extract_author_from_object_with_email() {
        let pkg = serde_json::json!({
            "author": { "name": "Alice", "email": "alice@example.com", "url": "https://alice.dev" }
        });
        assert_eq!(extract_author(&pkg), author("Alice", Some("alice@example.com")));
    }

    #[test]
    fn extract_author_from_object_name_only() {
        let pkg = serde_json::json!({
            "author": { "name": "Alice" }
        });
        assert_eq!(extract_author(&pkg), author("Alice", None));
    }

    /// Spec 1989 (A2): `maintainers` are registry accounts, not authors.
    #[test]
    fn s1989_maintainers_are_not_an_author() {
        let pkg = serde_json::json!({
            "maintainers": [
                { "name": "Alice", "email": "alice@example.com" },
                { "name": "Bob" }
            ]
        });
        assert_eq!(extract_author(&pkg), None);
    }

    #[test]
    fn extract_author_returns_none_when_both_missing() {
        let pkg = serde_json::json!({ "name": "anonymous" });
        assert!(extract_author(&pkg).is_none());
    }

    #[test]
    fn extract_author_ignores_empty_string() {
        let pkg = serde_json::json!({ "author": "   " });
        assert!(extract_author(&pkg).is_none());
        let obj = serde_json::json!({ "author": { "name": " ", "email": "x@example.com" } });
        assert!(extract_author(&obj).is_none(), "an object needs a name");
    }
}
