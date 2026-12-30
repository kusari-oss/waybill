//! Spec 2013 (#2124): rules_jvm_external's `maven_install.json`, the lock a
//! Bazel workspace pins its Maven artifacts in. Run by the Bazel cataloger.
//!
//! Four shapes (`specs/2013-silent-reader-gaps/plan.md` R5): version 1's
//! `dependency_tree`, versions 2 and 3's `artifacts` map, and version 4's
//! `artifacts` list. Each artifact is a `pkg:maven` component and the
//! `dependencies` lists are its edges. The lock records no scope.

use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use waybill_common::types::hash::ContentHash;
use waybill_common::types::purl::{encode_purl_segment, Purl};

use waybill_catalog::entry::PackageDbEntry;
use waybill_catalog::catalog::losses;
use waybill_catalog::walk_registry::ReaderId;

pub const FILE_NAME: &str = "maven_install.json";

/// Maven Central, under the names rules_jvm_external writes it.
const CENTRAL: &[&str] = &["https://repo1.maven.org/maven2", "https://repo.maven.apache.org/maven2"];

/// An artifact's identity without its version: what the `dependencies` map
/// and the `repositories` lists name it by. `jar` packaging is `None`.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
struct Key {
    group: String,
    artifact: String,
    packaging: Option<String>,
    classifier: Option<String>,
}

impl Key {
    fn new(group: &str, artifact: &str, packaging: Option<&str>, classifier: Option<&str>) -> Self {
        let packaging = packaging.filter(|p| !p.is_empty() && *p != "jar").map(str::to_string);
        let classifier = classifier.filter(|c| !c.is_empty()).map(str::to_string);
        Key { group: group.to_string(), artifact: artifact.to_string(), packaging, classifier }
    }

    /// `g:a`, `g:a:packaging` or `g:a:packaging:classifier`, as the
    /// `dependencies` map writes keys.
    fn parse(s: &str) -> Option<Self> {
        let parts: Vec<&str> = s.split(':').collect();
        let (g, a) = (*parts.first()?, *parts.get(1)?);
        if g.is_empty() || a.is_empty() {
            return None;
        }
        match parts.len() {
            2 => Some(Key::new(g, a, None, None)),
            3 => Some(Key::new(g, a, Some(parts[2]), None)),
            4 => Some(Key::new(g, a, Some(parts[2]), Some(parts[3]))),
            _ => None,
        }
    }

    fn display(&self) -> String {
        match (&self.packaging, &self.classifier) {
            (None, None) => format!("{}:{}", self.group, self.artifact),
            (Some(p), None) => format!("{}:{}:{p}", self.group, self.artifact),
            (p, Some(c)) => format!("{}:{}:{}:{c}", self.group, self.artifact, p.as_deref().unwrap_or("jar")),
        }
    }
}

struct Artifact {
    key: Key,
    version: String,
    sha256: Option<String>,
    /// Version 1 names each artifact's dependencies on the artifact;
    /// resolved by `Key`. `None` for the versions that use a `dependencies` map.
    v1_dependencies: Option<Vec<Key>>,
    /// Version 1 records each artifact's download URL.
    url: Option<String>,
}

/// Read one `maven_install.json`. What it cannot read is recorded (C255,
/// C341) and the rest is returned.
pub fn read(path: &Path) -> Vec<PackageDbEntry> {
    let doc: serde_json::Value = match std::fs::read(path).map_err(|e| e.to_string()).and_then(|b| serde_json::from_slice(&b).map_err(|e| e.to_string())) {
        Ok(doc) => doc,
        Err(e) => {
            tracing::warn!(target: "waybill::scan_fs::package_db::maven_install", path = %path.display(), error = %e, "maven_install.json could not be read");
            losses::unreadable(ReaderId::BAZEL, path);
            return Vec::new();
        }
    };
    let (artifacts, dependencies, repositories) = if let Some(tree) = doc.get("dependency_tree") {
        (v1_artifacts(tree, path), BTreeMap::new(), BTreeMap::new())
    } else {
        let artifacts = match doc.get("version").and_then(|v| v.as_str()) {
            Some("2" | "3") => v23_artifacts(&doc, path),
            Some("4") => v4_artifacts(&doc, path),
            other => {
                tracing::warn!(target: "waybill::scan_fs::package_db::maven_install", path = %path.display(), version = ?other, "maven_install.json version not read");
                losses::lost(ReaderId::BAZEL, path, losses::Lost::UnsupportedVersion);
                return Vec::new();
            }
        };
        (artifacts, key_lists(doc.get("dependencies"), path), key_lists(doc.get("repositories"), path))
    };
    entries(artifacts, &dependencies, &repositories, path)
}

/// A `{name: [key, …]}` map: `dependencies` (key → its dependencies) or
/// `repositories` (URL → the keys fetched from it).
fn key_lists(value: Option<&serde_json::Value>, path: &Path) -> BTreeMap<String, Vec<Key>> {
    let mut out = BTreeMap::new();
    for (name, list) in value.and_then(|v| v.as_object()).into_iter().flatten() {
        let keys = list
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|k| {
                let s = k.as_str()?;
                let key = Key::parse(s);
                if key.is_none() {
                    losses::unnamed(ReaderId::BAZEL, s, path);
                }
                key
            })
            .collect();
        out.insert(name.clone(), keys);
    }
    out
}

/// Versions 2 and 3: `{"g:a[:packaging]": {"shasums": {"jar" | <classifier>: sha256}, "version": v}}`.
/// `sources` and `javadoc` jars are the same package's, not components.
fn v23_artifacts(doc: &serde_json::Value, path: &Path) -> Vec<Artifact> {
    let mut out = Vec::new();
    for (name, entry) in doc.get("artifacts").and_then(|a| a.as_object()).into_iter().flatten() {
        let (Some(base), Some(version)) = (Key::parse(name).filter(|k| k.classifier.is_none()), entry.get("version").and_then(|v| v.as_str())) else {
            losses::unnamed(ReaderId::BAZEL, name, path);
            continue;
        };
        let shasums = entry.get("shasums").and_then(|s| s.as_object());
        let mut wrote = false;
        for (kind, sha) in shasums.into_iter().flatten() {
            if kind == "sources" || kind == "javadoc" {
                continue;
            }
            let classifier = (kind != "jar").then_some(kind.as_str());
            let key = Key::new(&base.group, &base.artifact, base.packaging.as_deref(), classifier);
            out.push(Artifact { key, version: version.to_string(), sha256: sha.as_str().map(str::to_string), v1_dependencies: None, url: None });
            wrote = true;
        }
        if !wrote {
            out.push(Artifact { key: base, version: version.to_string(), sha256: None, v1_dependencies: None, url: None });
        }
    }
    out
}

/// Version 4: `[["g:a:v[:classifier]", sha256, …], …]`.
fn v4_artifacts(doc: &serde_json::Value, path: &Path) -> Vec<Artifact> {
    let mut out = Vec::new();
    for row in doc.get("artifacts").and_then(|a| a.as_array()).into_iter().flatten() {
        let Some(coordinate) = row.get(0).and_then(|c| c.as_str()) else {
            losses::unnamed(ReaderId::BAZEL, &row.to_string(), path);
            continue;
        };
        let parts: Vec<&str> = coordinate.split(':').collect();
        let parsed = match parts.as_slice() {
            [g, a, v] => Some((Key::new(g, a, None, None), *v)),
            [g, a, v, c] => Some((Key::new(g, a, None, Some(c)), *v)),
            _ => None,
        };
        let Some((key, version)) = parsed.filter(|(k, v)| !k.group.is_empty() && !k.artifact.is_empty() && !v.is_empty()) else {
            losses::unnamed(ReaderId::BAZEL, coordinate, path);
            continue;
        };
        let sha256 = row.get(1).and_then(|s| s.as_str()).map(str::to_string);
        out.push(Artifact { key, version: version.to_string(), sha256, v1_dependencies: None, url: None });
    }
    out
}

/// Version 1: `dependency_tree.dependencies[]` of `{coord, dependencies, sha256, url}`,
/// a coordinate being `g:a:v`, `g:a:packaging:v` or `g:a:packaging:classifier:v`.
fn v1_artifacts(tree: &serde_json::Value, path: &Path) -> Vec<Artifact> {
    let coordinate = |s: &str| -> Option<(Key, String)> {
        let parts: Vec<&str> = s.split(':').collect();
        let (key, version) = match parts.as_slice() {
            [g, a, v] => (Key::new(g, a, None, None), v),
            [g, a, p, v] => (Key::new(g, a, Some(p), None), v),
            [g, a, p, c, v] => (Key::new(g, a, Some(p), Some(c)), v),
            _ => return None,
        };
        (!key.group.is_empty() && !key.artifact.is_empty() && !version.is_empty()).then(|| (key, version.to_string()))
    };
    let mut out = Vec::new();
    for entry in tree.get("dependencies").and_then(|d| d.as_array()).into_iter().flatten() {
        let raw = entry.get("coord").and_then(|c| c.as_str()).unwrap_or_default();
        let Some((key, version)) = coordinate(raw) else {
            losses::unnamed(ReaderId::BAZEL, raw, path);
            continue;
        };
        let v1_dependencies = entry
            .get("dependencies")
            .and_then(|d| d.as_array())
            .into_iter()
            .flatten()
            .filter_map(|d| coordinate(d.as_str()?).map(|(k, _)| k))
            .collect::<Vec<_>>();
        out.push(Artifact {
            key,
            version,
            sha256: entry.get("sha256").and_then(|s| s.as_str()).map(str::to_string),
            v1_dependencies: Some(v1_dependencies),
            url: entry.get("url").and_then(|u| u.as_str()).map(str::to_string),
        });
    }
    out
}

fn is_central(url: &str) -> bool {
    CENTRAL.contains(&url.trim_end_matches('/'))
}

/// The repository an artifact came from when that is not Maven Central:
/// its only repository (versions 2 to 4), or its URL's base (version 1).
fn repository_url(artifact: &Artifact, repositories: &BTreeMap<String, Vec<Key>>) -> Option<String> {
    if let Some(url) = &artifact.url {
        let tail = format!("/{}/{}/", artifact.key.group.replace('.', "/"), artifact.key.artifact);
        let base = &url[..url.find(&tail)?];
        return (!is_central(base)).then(|| base.trim_end_matches('/').to_string());
    }
    let from: Vec<&String> = repositories.iter().filter(|(_, keys)| keys.contains(&artifact.key)).map(|(url, _)| url).collect();
    match from.as_slice() {
        [only] if !is_central(only) => Some(only.trim_end_matches('/').to_string()),
        _ => None,
    }
}

fn purl(artifact: &Artifact, repository: Option<&str>) -> Option<Purl> {
    let k = &artifact.key;
    let mut qualifiers = Vec::new();
    if let Some(c) = &k.classifier {
        qualifiers.push(format!("classifier={}", encode_purl_segment(c)));
    }
    if let Some(r) = repository {
        qualifiers.push(format!("repository_url={}", encode_purl_segment(r)));
    }
    if let Some(p) = &k.packaging {
        qualifiers.push(format!("type={}", encode_purl_segment(p)));
    }
    let mut s = format!("pkg:maven/{}/{}@{}", encode_purl_segment(&k.group), encode_purl_segment(&k.artifact), encode_purl_segment(&artifact.version));
    if !qualifiers.is_empty() {
        s.push('?');
        s.push_str(&qualifiers.join("&"));
    }
    Purl::new(&s).ok()
}

fn entries(
    artifacts: Vec<Artifact>,
    dependencies: &BTreeMap<String, Vec<Key>>,
    repositories: &BTreeMap<String, Vec<Key>>,
    path: &Path,
) -> Vec<PackageDbEntry> {
    let mut purls: HashMap<Key, String> = HashMap::new();
    let mut built = Vec::new();
    // A classifier jar of an artifact the lock also lists without one is that
    // artifact: the deduplicator merges Maven variants that differ only by a
    // qualifier, so a separate component would leave its edges dangling.
    let plain: std::collections::HashSet<(Key, String)> =
        artifacts.iter().filter(|a| a.key.classifier.is_none()).map(|a| (a.key.clone(), a.version.clone())).collect();
    let mut aliases: Vec<(Key, Key)> = Vec::new();
    let mut kept = Vec::new();
    for artifact in artifacts {
        let base = Key { classifier: None, ..artifact.key.clone() };
        if artifact.key.classifier.is_some() && plain.contains(&(base.clone(), artifact.version.clone())) {
            aliases.push((artifact.key, base));
        } else {
            kept.push(artifact);
        }
    }
    for artifact in kept {
        let repository = repository_url(&artifact, repositories);
        let Some(p) = purl(&artifact, repository.as_deref()) else {
            losses::unnamed(ReaderId::BAZEL, &format!("{}:{}", artifact.key.display(), artifact.version), path);
            continue;
        };
        purls.insert(artifact.key.clone(), p.as_str().to_string());
        built.push((artifact, p));
    }
    for (alias, base) in aliases {
        if let Some(p) = purls.get(&base).cloned() {
            purls.insert(alias, p);
        }
    }
    let by_name: HashMap<String, &Vec<Key>> = dependencies.iter().map(|(name, keys)| (Key::parse(name).map(|k| k.display()).unwrap_or_else(|| name.clone()), keys)).collect();
    built
        .into_iter()
        .map(|(artifact, purl)| {
            let wanted: &[Key] = match &artifact.v1_dependencies {
                Some(own) => own,
                None => by_name.get(&artifact.key.display()).map(|v| v.as_slice()).unwrap_or(&[]),
            };
            let mut depends: Vec<String> = Vec::new();
            let mut unresolved = false;
            for key in wanted {
                match purls.get(key) {
                    Some(p) if !depends.contains(p) => depends.push(p.clone()),
                    Some(_) => {}
                    None => unresolved = true,
                }
            }
            let mut extra_annotations: BTreeMap<String, serde_json::Value> = BTreeMap::new();
            if unresolved {
                // A dependency the lock names and does not list as an artifact.
                waybill_catalog::entry::DependenciesUnread::List.mark(&mut extra_annotations);
            }
            let hashes = artifact.sha256.as_deref().and_then(|h| ContentHash::sha256(h).ok()).map(|h| vec![h]).unwrap_or_default();
            PackageDbEntry {
                extra_source_paths: Vec::new(),
                depends_ecosystem: None,
                build_inclusion: None,
                purl,
                name: artifact.key.artifact.clone(),
                version: artifact.version.clone(),
                arch: None,
                source_path: path.to_string_lossy().into_owned(),
                depends,
                maintainer: None,
                licenses: Vec::new(),
                lifecycle_scope: None,
                requirement_ranges: Vec::new(),
                source_type: None,
                buildinfo_status: None,
                evidence_kind: None,
                binary_class: None,
                binary_stripped: None,
                linkage_kind: None,
                detected_go: None,
                confidence: None,
                binary_packed: None,
                raw_version: None,
                parent_purl: None,
                npm_role: None,
                co_owned_by: None,
                hashes,
                sbom_tier: Some(waybill_common::types::vocab::SbomTier::Source),
                shade_relocation: None,
                extra_annotations,
                binary_role: None,
            }
        })
        .collect()
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;

    #[test]
    fn keys_normalise_jar_packaging() {
        assert_eq!(Key::parse("g:a:jar:linux"), Some(Key::new("g", "a", None, Some("linux"))));
        assert_eq!(Key::parse("g:a:jar"), Some(Key::new("g", "a", None, None)));
        assert_eq!(Key::parse("g:a:aar").unwrap().display(), "g:a:aar");
        assert_eq!(Key::parse("g"), None);
        assert_eq!(Key::parse("g:a:b:c:d"), None);
    }

    #[test]
    fn central_is_not_a_repository_url() {
        assert!(is_central("https://repo1.maven.org/maven2/"));
        assert!(!is_central("https://maven.example.invalid/repo/"));
    }
}
