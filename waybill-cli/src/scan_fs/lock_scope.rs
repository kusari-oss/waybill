//! Spec 1676 (#1761) — the lockfile a dependency name is declared in.
//!
//! A lock entry names its dependencies by bare name (`"waybill-fixture-shared"`
//! in a `Cargo.lock` holding one version of it; every npm lockfile format). The
//! scan-wide `(ecosystem, name)` index lets the last entry inserted win, so with
//! two lockfiles pinning a shared name differently, an edge landed on the other
//! lockfile's version (measured: hpack-ogmios's two `yarn.lock`, 95 edges,
//! `specs/1676-per-lockfile-edges/measurements/lock-scope.md`).
//!
//! The lock scope is the entry's own `source_path` when that names a lockfile
//! (`measurements/survey.md`: every lock reader records the lockfile there).
//! A main module records its project directory as `path+file://<dir>`; it takes
//! the single lockfile of its ecosystem in that directory, or none when there
//! are zero or several (research R3). Manifest- and artifact-sourced entries
//! have no lock scope, so their lookups are unchanged.

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};

/// Lockfile basenames: the files the lock readers record as `source_path`
/// (`measurements/survey.md`).
const LOCKFILE_NAMES: &[&str] = &[
    "Cargo.lock",
    "package-lock.json",
    "npm-shrinkwrap.json",
    "yarn.lock",
    "pnpm-lock.yaml",
    "bun.lock",
    "uv.lock",
    "poetry.lock",
    "Pipfile.lock",
    "Gemfile.lock",
    "composer.lock",
    "pubspec.lock",
    "Podfile.lock",
    "mix.lock",
    "rebar.lock",
    "gradle.lockfile",
    "Package.resolved",
    "packages.lock.json",
];

pub(crate) fn is_lockfile(source_path: &str) -> bool {
    Path::new(source_path)
        .file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| LOCKFILE_NAMES.contains(&n))
}

/// Spec 1676 (#1761) — the key a reader deduplicates its entries by: one entry
/// per PURL **per lockfile**. Keyed by PURL alone, a second lockfile's entry
/// for a shared package was dropped whole, so its dependency names (resolved
/// within its own lockfile) and its lockfile never reached the document, and
/// the lockfile's dependents fell back to the scan-wide index. The scan-level
/// dedup, which runs after edges are emitted, merges same-PURL entries and
/// unions their sources. An entry not from a lockfile keeps the PURL-only key.
pub(crate) fn reader_dedup_key(purl: &str, source_path: &str) -> String {
    match LockScopes::own(source_path) {
        Some(lock) => format!("{purl}\u{0}{lock}"),
        None => purl.to_string(),
    }
}

/// Spec 1676 — record a reader entry in its `seen` set and say whether it is
/// the first from its lockfile. Both keys go in: the per-lockfile key decides,
/// and the bare PURL is still marked, so a later non-lock source of the same
/// package (composer's `installed.json`, an installed tree) is deduplicated
/// against it in the reader as before, instead of being emitted and merged by
/// the scan-level dedup. Nothing observable depends on that (mutation M4c
/// survives): it keeps each reader's own output as close to before as it can.
///
/// Callers keep their bare-PURL variable for any other use. Composer feeds it
/// into the set of lockfile-pinned PURLs its `installed.json` orphan check
/// reads, and a composite key there marked every installed package an orphan
/// (`composer_tier_fallbacks::lockfile_orphan_drift_detection`, caught by the
/// gate).
pub(crate) fn first_in_lockfile(seen: &mut std::collections::HashSet<String>, purl: &str, source_path: &str) -> bool {
    let fresh = seen.insert(reader_dedup_key(purl, source_path));
    seen.insert(purl.to_string());
    fresh
}

/// Every entry's lock scope, computed once per scan.
pub(crate) struct LockScopes {
    /// `(ecosystem, directory)` → the lockfiles whose entries came from it.
    governing: HashMap<(String, PathBuf), BTreeSet<String>>,
}

impl LockScopes {
    /// From every entry's `(ecosystem, source_path)`.
    pub(crate) fn new<'a>(entries: impl IntoIterator<Item = (&'a str, &'a str)>) -> Self {
        let mut governing: HashMap<(String, PathBuf), BTreeSet<String>> = HashMap::new();
        for (ecosystem, source_path) in entries.into_iter().filter(|(_, sp)| is_lockfile(sp)) {
            if let Some(dir) = Path::new(source_path).parent() {
                governing
                    .entry((ecosystem.to_string(), dir.to_path_buf()))
                    .or_default()
                    .insert(source_path.to_string());
            }
        }
        Self { governing }
    }

    /// The lockfile an entry's own records belong to: its `source_path` when
    /// that is a lockfile. This is the key the entry is indexed under.
    pub(crate) fn own(source_path: &str) -> Option<&str> {
        is_lockfile(source_path).then_some(source_path)
    }

    /// The lockfile an entry's dependency names resolve within: its own, or
    /// for a main module (`path+file://<dir>`), the one lockfile of its
    /// ecosystem in that directory.
    pub(crate) fn of<'a>(&'a self, ecosystem: &str, source_path: &'a str) -> Option<&'a str> {
        if let Some(own) = Self::own(source_path) {
            return Some(own);
        }
        let dir = source_path.strip_prefix("path+file://")?;
        let lockfiles = self.governing.get(&(ecosystem.to_string(), PathBuf::from(dir)))?;
        match lockfiles.len() {
            1 => lockfiles.first().map(String::as_str),
            // Zero or several: which one the package manager reads is not
            // something to guess (Principle IX). Resolve as before.
            _ => None,
        }
    }
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;

    #[test]
    fn s1676_a_lock_entry_is_scoped_by_its_lockfile_and_a_manifest_entry_is_not() {
        assert_eq!(LockScopes::own("/r/Cargo.lock"), Some("/r/Cargo.lock"));
        assert_eq!(LockScopes::own("/r/a.cabal"), None);
        assert_eq!(LockScopes::own(""), None);
    }

    #[test]
    fn s1676_a_main_module_takes_the_single_lockfile_of_its_ecosystem_in_its_directory() {
        let s = LockScopes::new([
            ("cargo", "/r/Cargo.lock"),
            ("npm", "/r/package-lock.json"),
            ("npm", "/r/w/yarn.lock"),
            ("npm", "/r/w/package-lock.json"),
        ]);
        assert_eq!(s.of("cargo", "path+file:///r"), Some("/r/Cargo.lock"));
        assert_eq!(s.of("npm", "path+file:///r"), Some("/r/package-lock.json"));
        assert_eq!(s.of("npm", "path+file:///r/w"), None, "two lockfiles: no guess");
        assert_eq!(s.of("npm", "path+file:///elsewhere"), None);
        assert_eq!(s.of("npm", "/r/w/yarn.lock"), Some("/r/w/yarn.lock"), "a lock entry keeps its own");
    }
}
