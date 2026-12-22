//! Spec 1988 (#2130, #2023): the host's cargo home, read only under
//! `--cargo-host-cache` on a directory scan (research R1, R2).
//!
//! Two of its caches are read: the git checkouts (`git_checkout.rs`, spec
//! 1977) and the registry sources, below. Both are outside the scanned tree,
//! so every fact taken from them carries C340.

use std::path::PathBuf;

/// Spec 1988 (research R4): a component's authors, a JSON array of
/// `{"name", "email"?}`, carried to the writers, which emit them as the
/// formats' author fields (CycloneDX `authors[]`, SPDX 2.3 `originator`,
/// SPDX 3 `originatedBy`). Internal: never emitted as a property.
pub(crate) const MANIFEST_AUTHORS_KEY: &str = "waybill:manifest-authors";

/// One author: `Name <email>` gives both; anything else is a name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Author {
    pub(crate) name: String,
    pub(crate) email: Option<String>,
}

impl Author {
    pub(crate) fn parse(s: &str) -> Option<Self> {
        let s = s.trim();
        if s.is_empty() {
            return None;
        }
        if let Some((name, rest)) = s.strip_suffix('>').and_then(|t| t.rsplit_once('<')) {
            let (name, email) = (name.trim(), rest.trim());
            if !name.is_empty() && !email.is_empty() {
                return Some(Author { name: name.to_string(), email: Some(email.to_string()) });
            }
        }
        Some(Author { name: s.to_string(), email: None })
    }

    fn to_json(&self) -> serde_json::Value {
        match &self.email {
            Some(e) => serde_json::json!({"name": self.name, "email": e}),
            None => serde_json::json!({"name": self.name}),
        }
    }
}

/// The authors a component carries under [`MANIFEST_AUTHORS_KEY`], in order.
pub(crate) fn manifest_authors(annotations: &std::collections::BTreeMap<String, serde_json::Value>) -> Vec<Author> {
    annotations
        .get(MANIFEST_AUTHORS_KEY)
        .and_then(|v| v.as_array())
        .into_iter()
        .flatten()
        .filter_map(|a| {
            let name = a.get("name")?.as_str()?.to_string();
            let email = a.get("email").and_then(|e| e.as_str()).map(str::to_string);
            Some(Author { name, email })
        })
        .collect()
}

/// The host's cargo home, found as cargo finds it: `$CARGO_HOME` when set and
/// non-empty, else `$HOME/.cargo`, else `%USERPROFILE%\.cargo`.
pub(crate) fn cargo_home() -> Option<PathBuf> {
    if let Some(h) = std::env::var_os("CARGO_HOME").filter(|h| !h.is_empty()) {
        return Some(PathBuf::from(h));
    }
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"))?;
    Some(PathBuf::from(home).join(".cargo"))
}

/// The registry sources: `<cargo home>/registry/src/<index>/<crate>-<version>/`,
/// unpacked by cargo for each crate a build on this host compiled.
pub(crate) mod registry_src {
    use std::path::{Path, PathBuf};

    use crate::scan_fs::package_db::PackageDbEntry;

    /// crates.io's index directories: the sparse index
    /// (`index.crates.io-<hash>`, cargo 1.70 and later) and its git index.
    /// Another registry's directory can hold a crate of the same name.
    pub(crate) fn is_crates_io_index(dir_name: &str) -> bool {
        dir_name.starts_with("index.crates.io-") || dir_name == "github.com-1ecc6299db9ec823"
    }

    /// The crates.io index directories under `cargo_home`, sorted.
    fn indexes(cargo_home: &Path) -> Vec<PathBuf> {
        let Ok(dirs) = std::fs::read_dir(cargo_home.join("registry").join("src")) else { return Vec::new() };
        let mut out: Vec<PathBuf> = dirs
            .flatten()
            .filter(|d| is_crates_io_index(&d.file_name().to_string_lossy()) && d.path().is_dir())
            .map(|d| d.path())
            .collect();
        out.sort();
        out
    }

    /// `package.authors` from a manifest's text: each string trimmed, empty
    /// ones dropped, in manifest order. Malformed TOML or no `authors` gives
    /// none.
    pub(crate) fn authors_in(text: &str) -> Vec<String> {
        let Ok(parsed) = toml::from_str::<toml::Value>(text) else { return Vec::new() };
        parsed
            .get("package")
            .and_then(|p| p.get("authors"))
            .and_then(|a| a.as_array())
            .into_iter()
            .flatten()
            .filter_map(|v| v.as_str())
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect()
    }

    /// Give each crates.io entry the `authors` of its manifest in the host's
    /// registry sources, as its authors (never its supplier), marked with
    /// C340. Returns how many entries gained them.
    pub(crate) fn apply(entries: &mut [PackageDbEntry]) -> usize {
        let Some(home) = super::cargo_home() else { return 0 };
        let indexes = indexes(&home);
        if indexes.is_empty() {
            return 0;
        }
        let mut gained = 0;
        for e in entries.iter_mut() {
            if !super::super::from_crates_io(&e.purl, e.source_type.as_deref()) {
                continue;
            }
            let dir = format!("{}-{}", e.name, e.version);
            let found = indexes
                .iter()
                .filter_map(|i| std::fs::read_to_string(i.join(&dir).join("Cargo.toml")).ok())
                .map(|text| authors_in(&text))
                .find(|a| !a.is_empty());
            let Some(authors) = found else { continue };
            let authors: Vec<serde_json::Value> =
                authors.iter().filter_map(|a| super::Author::parse(a)).map(|a| a.to_json()).collect();
            if authors.is_empty() {
                continue;
            }
            e.extra_annotations.insert(super::MANIFEST_AUTHORS_KEY.to_string(), serde_json::Value::Array(authors));
            e.extra_annotations.insert(
                super::super::git_checkout::HOST_CACHE_FACTS_KEY.to_string(),
                serde_json::json!({"cache": "cargo-registry-src", "fields": ["authors"]}),
            );
            gained += 1;
        }
        if gained > 0 {
            tracing::info!(gained, "cargo: crate authors read from the host's registry sources");
        }
        gained
    }
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;
    use crate::testing::EnvGuard;

    /// Spec 1988 (FR-003): `$CARGO_HOME`, else `$HOME/.cargo`, else
    /// `%USERPROFILE%\.cargo`; an empty `CARGO_HOME` counts as unset.
    #[test]
    fn s1988_cargo_home_is_found_as_cargo_finds_it() {
        let mut env = EnvGuard::acquire();
        env.set("CARGO_HOME", "/c");
        env.set("HOME", "/h");
        assert_eq!(cargo_home(), Some(PathBuf::from("/c")));
        env.set("CARGO_HOME", "");
        assert_eq!(cargo_home(), Some(PathBuf::from("/h").join(".cargo")));
        env.remove("CARGO_HOME");
        assert_eq!(cargo_home(), Some(PathBuf::from("/h").join(".cargo")));
        env.remove("HOME");
        env.set("USERPROFILE", "/u");
        assert_eq!(cargo_home(), Some(PathBuf::from("/u").join(".cargo")));
        env.remove("USERPROFILE");
        assert_eq!(cargo_home(), None);
    }

    /// Spec 1988 (research R3): only crates.io's index directories.
    #[test]
    fn s1988_only_crates_io_indexes_are_read() {
        assert!(registry_src::is_crates_io_index("index.crates.io-1949cf8c6b5b557f"));
        assert!(registry_src::is_crates_io_index("github.com-1ecc6299db9ec823"));
        assert!(!registry_src::is_crates_io_index("example.com-0000000000000000"));
        assert!(!registry_src::is_crates_io_index("github.com-0000000000000000"));
    }

    /// The `authors` parse, moved from `cargo.rs` with its cases.
    #[test]
    fn s1988_authors_in_a_manifest() {
        let two = "[package]\nname = \"serde\"\nauthors = [\"Erick Tryzelaar <erick.tryzelaar@gmail.com>\", \" David Tolnay <dtolnay@gmail.com> \"]\n";
        assert_eq!(registry_src::authors_in(two), ["Erick Tryzelaar <erick.tryzelaar@gmail.com>", "David Tolnay <dtolnay@gmail.com>"]);
        assert_eq!(registry_src::authors_in("[package]\nauthors = [\"Solo Dev\", \"  \"]\n"), ["Solo Dev"]);
        assert!(registry_src::authors_in("[package]\nname = \"noauth\"\n").is_empty());
        assert!(registry_src::authors_in("[package]\nauthors = []\n").is_empty());
        assert!(registry_src::authors_in("not valid =@ toml").is_empty());
    }

    /// Spec 1988 (research R4): `Name <email>` gives both; anything else is
    /// a name; an empty string is nothing.
    #[test]
    fn s1988_an_author_string() {
        let both = Author { name: "A B".into(), email: Some("a@b.example".into()) };
        assert_eq!(Author::parse("A B <a@b.example>"), Some(both.clone()));
        assert_eq!(Author::parse("  A B   < a@b.example >  "), Some(both));
        assert_eq!(Author::parse("bluss"), Some(Author { name: "bluss".into(), email: None }));
        assert_eq!(Author::parse("<only@email.example>"), Some(Author { name: "<only@email.example>".into(), email: None }));
        assert_eq!(Author::parse("   "), None);
        let mut ann = std::collections::BTreeMap::new();
        ann.insert(MANIFEST_AUTHORS_KEY.to_string(), serde_json::json!([{"name": "A", "email": "a@x.example"}, {"name": "B"}]));
        assert_eq!(
            manifest_authors(&ann),
            [Author { name: "A".into(), email: Some("a@x.example".into()) }, Author { name: "B".into(), email: None }]
        );
        assert!(manifest_authors(&std::collections::BTreeMap::new()).is_empty());
    }

    /// The key never reaches a document as a property.
    #[test]
    fn s1988_the_authors_key_is_internal() {
        use waybill_common::types::annotation_keys::{key_kind, KeyKind};
        assert_eq!(key_kind(MANIFEST_AUTHORS_KEY), Some(KeyKind::Internal));
    }
}
