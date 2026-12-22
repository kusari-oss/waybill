//! Spec 1976 (#2020): the manifest section each cargo dependency edge comes
//! from, and which crates are proc-macros (research R4).
//!
//! A `Cargo.lock` member's `dependencies` list mixes normal, build and dev
//! dependencies, so the lockfile alone cannot type an edge. What can:
//! - **A member's own manifest:** `[dependencies]`, `[build-dependencies]`
//!   and `[dev-dependencies]`, plain and under `[target.<cfg>]`.
//! - **`cargo metadata`'s resolve** (milestone 205, online scans only): a
//!   pair whose `dep_kinds` are all `build` is a build edge, wherever it is.
//!   A package whose targets include a `proc-macro` is one.
//!
//! The kinds travel on the entry as the internal annotation
//! [`DEPENDENCY_KINDS_KEY`], keyed by the dependency string exactly as it
//! stands in `depends`, and the edge loop in `scan_fs/mod.rs` reads them.
//! Normal is the default and is not listed.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;

use super::CargoTomlSections;
use crate::scan_fs::package_db::PackageDbEntry;

/// Internal: `{"<dependency string>": "build" | "dev"}` on a cargo entry.
pub(crate) const DEPENDENCY_KINDS_KEY: &str = "waybill:cargo-dependency-kinds";
/// Internal: `true` on a cargo entry that is a proc-macro crate.
pub(crate) const PROC_MACRO_KEY: &str = crate::resolve::cargo_scope::PROC_MACRO_KEY;

pub(crate) const BUILD: &str = "build";
pub(crate) const DEV: &str = "dev";

/// The package name a `depends` string names: `name`, `name version`, or a
/// full `pkg:cargo/` URL (spec 1971's disambiguated form).
pub(crate) fn dependency_name(dep: &str) -> String {
    if dep.starts_with("pkg:") {
        if let Ok(purl) = waybill_common::types::purl::Purl::new(dep) {
            return purl.name().to_string();
        }
    }
    dep.split_whitespace().next().unwrap_or(dep).to_string()
}

/// The version a `depends` string names, when it names one.
fn dependency_version(dep: &str) -> Option<String> {
    if dep.starts_with("pkg:") {
        return waybill_common::types::purl::Purl::new(dep).ok().and_then(|p| p.version().map(str::to_string));
    }
    dep.split_whitespace().nth(1).map(str::to_string)
}

/// Each dependency string's kind from one member's manifest sections:
/// normal beats build beats dev, and normal is left out.
pub(crate) fn member_kinds(sections: &CargoTomlSections, depends: &[String]) -> BTreeMap<String, &'static str> {
    let mut out = BTreeMap::new();
    for dep in depends {
        let name = dependency_name(dep);
        if sections.prod_deps.contains(&name) {
            continue;
        }
        if sections.build_deps.contains(&name) {
            out.insert(dep.clone(), BUILD);
        } else if sections.dev_deps.contains(&name) {
            out.insert(dep.clone(), DEV);
        }
    }
    out
}

/// Writes `kinds` into the entry's annotation. Each listed dependency
/// string replaces an earlier kind for the same string.
pub(crate) fn set_kinds(entry: &mut PackageDbEntry, kinds: &BTreeMap<String, &'static str>) {
    if kinds.is_empty() {
        return;
    }
    let value = entry
        .extra_annotations
        .entry(DEPENDENCY_KINDS_KEY.to_string())
        .or_insert_with(|| serde_json::Value::Object(serde_json::Map::new()));
    if let serde_json::Value::Object(map) = value {
        for (dep, kind) in kinds {
            map.insert(dep.clone(), serde_json::Value::String((*kind).to_string()));
        }
    }
}

/// Whether a manifest declares `[lib] proc-macro = true` (or the old
/// `proc_macro` spelling).
pub(crate) fn manifest_is_proc_macro(path: &Path) -> bool {
    let Ok(text) = std::fs::read_to_string(path) else { return false };
    let Ok(parsed) = toml::from_str::<toml::Value>(&text) else { return false };
    let lib = parsed.get("lib").and_then(|v| v.as_table());
    lib.and_then(|t| t.get("proc-macro").or_else(|| t.get("proc_macro"))).and_then(|v| v.as_bool()) == Some(true)
}

/// What `cargo metadata`'s output says about edge kinds and proc-macros.
#[derive(Debug, Default, Clone)]
pub(crate) struct MetadataFacts {
    /// `(name, version)` of a package → `(name, version)` of each dependency
    /// whose `dep_kinds` are all `build`.
    pub(crate) build_only: HashMap<(String, String), HashSet<(String, String)>>,
    /// `(name, version)` of every package with a `proc-macro` target.
    pub(crate) proc_macros: HashSet<(String, String)>,
}

impl MetadataFacts {
    /// Reads `packages[].targets[].kind` and `resolve.nodes[].deps[].dep_kinds`.
    pub(crate) fn from_metadata(metadata: &serde_json::Value) -> MetadataFacts {
        let mut identity: HashMap<&str, (String, String)> = HashMap::new();
        let mut facts = MetadataFacts::default();
        for pkg in metadata.get("packages").and_then(|v| v.as_array()).into_iter().flatten() {
            let (Some(id), Some(name), Some(version)) = (
                pkg.get("id").and_then(|v| v.as_str()),
                pkg.get("name").and_then(|v| v.as_str()),
                pkg.get("version").and_then(|v| v.as_str()),
            ) else {
                continue;
            };
            let key = (name.to_string(), version.to_string());
            let is_proc_macro = pkg.get("targets").and_then(|v| v.as_array()).into_iter().flatten().any(|t| {
                t.get("kind").and_then(|k| k.as_array()).into_iter().flatten().any(|k| k.as_str() == Some("proc-macro"))
            });
            if is_proc_macro {
                facts.proc_macros.insert(key.clone());
            }
            identity.insert(id, key);
        }
        for node in metadata.pointer("/resolve/nodes").and_then(|v| v.as_array()).into_iter().flatten() {
            let Some(from) = node.get("id").and_then(|v| v.as_str()).and_then(|id| identity.get(id)) else {
                continue;
            };
            for dep in node.get("deps").and_then(|v| v.as_array()).into_iter().flatten() {
                let Some(to) = dep.get("pkg").and_then(|v| v.as_str()).and_then(|id| identity.get(id)) else {
                    continue;
                };
                let kinds: Vec<Option<&str>> = dep
                    .get("dep_kinds")
                    .and_then(|v| v.as_array())
                    .into_iter()
                    .flatten()
                    .map(|k| k.get("kind").and_then(|v| v.as_str()))
                    .collect();
                if !kinds.is_empty() && kinds.iter().all(|k| *k == Some("build")) {
                    facts.build_only.entry(from.clone()).or_default().insert(to.clone());
                }
            }
        }
        facts
    }

    /// Marks each entry that is a proc-macro, and lists its build-only
    /// dependencies in its kinds annotation.
    pub(crate) fn apply(&self, entries: &mut [PackageDbEntry]) {
        for entry in entries.iter_mut() {
            let key = (entry.name.clone(), entry.version.clone());
            if self.proc_macros.contains(&key) {
                entry.extra_annotations.insert(PROC_MACRO_KEY.to_string(), serde_json::Value::Bool(true));
                tag_metadata_fact(entry, "proc-macro");
            }
            let Some(build) = self.build_only.get(&key) else { continue };
            let kinds: BTreeMap<String, &'static str> = entry
                .depends
                .iter()
                .filter(|d| {
                    let name = dependency_name(d);
                    match dependency_version(d) {
                        Some(v) => build.contains(&(name, v)),
                        None => build.iter().any(|(n, _)| *n == name),
                    }
                })
                .map(|d| (d.clone(), BUILD))
                .collect();
            if !kinds.is_empty() {
                tag_metadata_fact(entry, "build");
            }
            set_kinds(entry, &kinds);
        }
    }
}

/// Spec 1990 (#2134, research R5): what `cargo metadata` told the reader
/// about a lockfile entry, so the scope derivation can tell which scopes it
/// decided and record them in C345. Internal, never emitted. A lockfile entry
/// is a registry or git crate (members and path crates have no `source`), so
/// its proc-macro mark and build kinds have no other source.
pub(crate) const METADATA_FACTS_KEY: &str = "waybill:cargo-metadata-facts";

/// Adds `fact` (`proc-macro`, `build` or `activation`) to `entry`'s
/// [`METADATA_FACTS_KEY`].
pub(crate) fn tag_metadata_fact(entry: &mut PackageDbEntry, fact: &str) {
    let value = entry
        .extra_annotations
        .entry(METADATA_FACTS_KEY.to_string())
        .or_insert_with(|| serde_json::Value::Object(serde_json::Map::new()));
    if let serde_json::Value::Object(map) = value {
        map.insert(fact.to_string(), serde_json::Value::Bool(true));
    }
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;

    fn sections(prod: &[&str], build: &[&str], dev: &[&str]) -> CargoTomlSections {
        CargoTomlSections {
            prod_deps: prod.iter().map(|s| s.to_string()).collect(),
            build_deps: build.iter().map(|s| s.to_string()).collect(),
            dev_deps: dev.iter().map(|s| s.to_string()).collect(),
            ..Default::default()
        }
    }

    #[test]
    fn a_dependency_takes_its_strongest_section() {
        let s = sections(&["cfgif", "both"], &["cc", "both"], &["hex", "cc"]);
        let deps: Vec<String> = ["cfgif", "cc 1.0.0", "hex", "both", "unlisted"].iter().map(|s| s.to_string()).collect();
        let kinds = member_kinds(&s, &deps);
        assert_eq!(kinds.get("cc 1.0.0"), Some(&BUILD));
        assert_eq!(kinds.get("hex"), Some(&DEV));
        assert!(!kinds.contains_key("cfgif") && !kinds.contains_key("both") && !kinds.contains_key("unlisted"));
    }

    #[test]
    fn a_dependency_string_names_its_package() {
        assert_eq!(dependency_name("serde"), "serde");
        assert_eq!(dependency_name("serde 1.0.0"), "serde");
        assert_eq!(dependency_name("pkg:cargo/openssl-src@300.6.0%2B3.6.2?vcs_url=x"), "openssl-src");
        assert_eq!(dependency_version("pkg:cargo/openssl-src@300.6.0%2B3.6.2?vcs_url=x").as_deref(), Some("300.6.0+3.6.2"));
        assert_eq!(dependency_version("serde"), None);
    }

    #[test]
    fn metadata_gives_build_only_pairs_and_proc_macros() {
        let md = serde_json::json!({
            "packages": [
                {"id": "a", "name": "ring", "version": "0.17.7", "targets": [{"kind": ["lib"]}]},
                {"id": "b", "name": "cc", "version": "1.0.0", "targets": [{"kind": ["lib"]}]},
                {"id": "c", "name": "derive", "version": "1.0.0", "targets": [{"kind": ["proc-macro"]}]},
                {"id": "d", "name": "libc", "version": "0.2.0", "targets": [{"kind": ["lib"]}]}
            ],
            "resolve": {"nodes": [
                {"id": "a", "deps": [
                    {"pkg": "b", "dep_kinds": [{"kind": "build", "target": null}]},
                    {"pkg": "d", "dep_kinds": [{"kind": null, "target": null}, {"kind": "build", "target": null}]}
                ]}
            ]}
        });
        let facts = MetadataFacts::from_metadata(&md);
        assert!(facts.proc_macros.contains(&("derive".into(), "1.0.0".into())));
        let ring = facts.build_only.get(&("ring".into(), "0.17.7".into())).unwrap();
        assert!(ring.contains(&("cc".into(), "1.0.0".into())));
        assert!(!ring.contains(&("libc".into(), "0.2.0".into())), "normal and build: not build-only");
    }
}
