//! Spec 1992 (#1874, research R2): which project a lockfile-less
//! `package.json` belongs to.
//!
//! A project with no lockfile of its own resolves through another project's
//! lockfile only as a declared workspace member of that project, as each
//! package manager installs it. Anything else contributes its own
//! declarations. The decision reads the file tree only, never the order the
//! projects were read in (FR-002).

use std::collections::BTreeSet;
use std::path::{Component, Path, PathBuf};

/// What a project directory is, decided after every lockfile was read
/// (research R3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum ProjectRole {
    /// Its own lockfile or `node_modules/` was read.
    Locked,
    /// No lockfile of its own; `root`, which has one, declares it.
    Member { root: PathBuf },
    /// Neither: its declarations are its own components.
    Standalone,
}

/// The member directories one project with a lockfile declares, from the
/// lockfile's own record and the `package.json` `workspaces` patterns
/// (data-model.md, WorkspaceDeclaration).
#[derive(Debug, Default)]
pub(super) struct WorkspaceDeclaration {
    /// Member directories relative to the project, `/`-separated.
    recorded: BTreeSet<String>,
    patterns: Option<globset::GlobSet>,
}

impl WorkspaceDeclaration {
    /// Read the declaration of the project at `root`.
    pub(super) fn read(root: &Path) -> Self {
        let mut recorded = BTreeSet::new();
        if let Some(lock) = read_json(&root.join("package-lock.json")) {
            for key in lock.get("packages").and_then(|p| p.as_object()).into_iter().flat_map(|m| m.keys()) {
                if !key.is_empty() && !key.starts_with("node_modules/") && !key.contains("/node_modules/") {
                    recorded.extend(normalise(key));
                }
            }
        }
        if let Some(lock) = std::fs::read_to_string(root.join("pnpm-lock.yaml"))
            .ok()
            .and_then(|t| serde_yaml::from_str::<serde_yaml::Value>(&t).ok())
        {
            for key in lock.get("importers").and_then(|i| i.as_mapping()).into_iter().flat_map(|m| m.keys()) {
                if let Some(k) = key.as_str() {
                    recorded.extend(normalise(k));
                }
            }
        }
        if let Ok(text) = std::fs::read_to_string(root.join("yarn.lock")) {
            recorded.extend(berry_workspace_paths(&text).iter().filter_map(|p| normalise(p)));
        }
        let patterns = read_json(&root.join("package.json"))
            .map(|m| super::yarn_lock::yarn_workspace_patterns(&m))
            .map(|ps| ps.iter().map(|p| p.trim_start_matches("./").to_string()).collect::<Vec<_>>())
            .filter(|ps| !ps.is_empty())
            .and_then(|ps| super::yarn_lock::yarn_member_pattern_set(&ps, &root.join("package.json")));
        Self { recorded, patterns }
    }

    /// Whether the project at `relative` (to this declaration's root) is one
    /// of its members.
    pub(super) fn declares(&self, relative: &Path) -> bool {
        let Some(rel) = normalise(&relative.to_string_lossy()) else {
            return false;
        };
        self.recorded.contains(&rel) || self.patterns.as_ref().is_some_and(|set| set.is_match(&rel))
    }
}

/// The role of `project`, given each project with a lockfile and its
/// declaration. The nearest enclosing project that declares it wins.
pub(super) fn role(project: &Path, locked: &[(PathBuf, WorkspaceDeclaration)]) -> ProjectRole {
    if locked.iter().any(|(root, _)| root == project) {
        return ProjectRole::Locked;
    }
    locked
        .iter()
        .filter_map(|(root, decl)| {
            let rel = project.strip_prefix(root).ok()?;
            decl.declares(rel).then_some((root, rel.components().count()))
        })
        .min_by_key(|(_, depth)| *depth)
        .map_or(ProjectRole::Standalone, |(root, _)| ProjectRole::Member { root: root.clone() })
}

/// Spec 1992 (#1773, FR-006, FR-010; research R6): the version a project's
/// governing lockfile gives each of its dependencies. The lockfile is read
/// in Tier A's order: `package-lock.json`, `pnpm-lock.yaml`, `yarn.lock`.
pub(super) enum LockVersions {
    /// `packages` keys to versions, for the walk-up from the project.
    PackageLock(std::collections::HashMap<String, String>),
    /// The lock document, for its importers.
    Pnpm(serde_yaml::Value),
    /// Descriptors to versions.
    Yarn(super::yarn_lock::DescriptorIndex),
    None,
}

impl LockVersions {
    pub(super) fn read(root: &Path) -> Self {
        if let Some(lock) = read_json(&root.join("package-lock.json")) {
            let map = lock
                .get("packages")
                .and_then(|p| p.as_object())
                .map(|pkgs| {
                    pkgs.iter()
                        .filter(|(_, v)| v.get("link").and_then(|l| l.as_bool()) != Some(true))
                        .filter_map(|(k, v)| Some((k.clone(), v.get("version")?.as_str()?.to_string())))
                        .collect()
                })
                .unwrap_or_default();
            return Self::PackageLock(map);
        }
        if let Some(doc) = std::fs::read_to_string(root.join("pnpm-lock.yaml"))
            .ok()
            .and_then(|t| serde_yaml::from_str::<serde_yaml::Value>(&t).ok())
        {
            return Self::Pnpm(doc);
        }
        match std::fs::read_to_string(root.join("yarn.lock")) {
            Ok(text) => Self::Yarn(super::yarn_lock::DescriptorIndex::read(&text)),
            Err(_) => Self::None,
        }
    }

    /// The version of `dep` this lock installs for the project at `rel`
    /// (relative to the lock's project, `""` for the project itself), whose
    /// manifest is `manifest`.
    pub(super) fn version_for(&self, rel: &str, manifest: &serde_json::Value, dep: &str) -> Option<String> {
        match self {
            Self::PackageLock(paths) => {
                let own = if rel.is_empty() { format!("node_modules/{dep}") } else { format!("{rel}/node_modules/{dep}") };
                paths.get(&own).or_else(|| paths.get(&format!("node_modules/{dep}"))).cloned()
            }
            Self::Pnpm(doc) => {
                let importer = doc.get("importers")?.get(if rel.is_empty() { "." } else { rel })?;
                let value = ["dependencies", "devDependencies", "optionalDependencies"]
                    .iter()
                    .find_map(|section| importer.get(*section)?.get(dep))?;
                // v6+: `{specifier, version}`; v5: the version itself.
                let version = value.get("version").unwrap_or(value).as_str()?;
                let version = version.split('(').next().unwrap_or(version).trim();
                (!version.is_empty() && !version.contains(':')).then(|| version.to_string())
            }
            Self::Yarn(index) => {
                let range = ["dependencies", "devDependencies", "optionalDependencies"]
                    .iter()
                    .find_map(|section| manifest.get(*section)?.get(dep)?.as_str())?;
                index.resolve_any(dep, range).map(str::to_string)
            }
            Self::None => None,
        }
    }
}

fn read_json(path: &Path) -> Option<serde_json::Value> {
    std::fs::read_to_string(path).ok().and_then(|t| serde_json::from_str(&t).ok())
}

/// `p` as a `/`-separated relative path without `.` segments, or `None` for
/// the project itself, an absolute path, or one leaving it.
fn normalise(p: &str) -> Option<String> {
    let mut parts = Vec::new();
    for c in Path::new(p).components() {
        match c {
            Component::Normal(s) => parts.push(s.to_string_lossy().into_owned()),
            Component::CurDir => {}
            _ => return None,
        }
    }
    (!parts.is_empty()).then(|| parts.join("/"))
}

/// The `<path>` of each `resolution: "<name>@workspace:<path>"` in a yarn
/// Berry lockfile. A v1 lockfile has none.
fn berry_workspace_paths(text: &str) -> Vec<String> {
    text.lines()
        .filter_map(|l| l.trim().strip_prefix("resolution:"))
        .map(|v| v.trim().trim_matches('"'))
        .filter_map(|v| v.rsplit_once("@workspace:").map(|(_, path)| path.to_string()))
        .collect()
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;

    fn write(root: &Path, rel: &str, body: &str) {
        let p = root.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, body).unwrap();
    }

    fn declares(root: &Path, rel: &str) -> bool {
        WorkspaceDeclaration::read(root).declares(Path::new(rel))
    }

    /// Each source of data-model.md's WorkspaceDeclaration table.
    #[test]
    fn s1992_each_record_declares_its_members() {
        let d = tempfile::tempdir().unwrap();
        let npm = d.path().join("npm");
        write(&npm, "package-lock.json", r#"{"lockfileVersion":3,"packages":{"":{},"node_modules/x":{},"packages/a":{},"packages/a/node_modules/y":{}}}"#);
        assert!(declares(&npm, "packages/a"));
        assert!(!declares(&npm, "node_modules/x"), "an installed package is no member");
        assert!(!declares(&npm, "packages/a/node_modules/y"));

        let pnpm = d.path().join("pnpm");
        write(&pnpm, "pnpm-lock.yaml", "lockfileVersion: '9.0'\nimporters:\n  .: {}\n  packages/b: {}\n");
        assert!(declares(&pnpm, "packages/b"));
        assert!(!declares(&pnpm, "packages/c"));

        let berry = d.path().join("berry");
        write(&berry, "yarn.lock", "__metadata:\n  version: 8\n\n\"m@workspace:tools/m\":\n  version: 0.0.0-use.local\n  resolution: \"m@workspace:tools/m\"\n\n\"r@workspace:.\":\n  resolution: \"r@workspace:.\"\n");
        assert!(declares(&berry, "tools/m"));
        assert!(!declares(&berry, "tools"));

        let patterns = d.path().join("patterns");
        write(&patterns, "package.json", r#"{"workspaces":["./packages/*"]}"#);
        assert!(declares(&patterns, "packages/c"));
        assert!(!declares(&patterns, "packages/c/deep"), "`*` names direct children only");
        let object = d.path().join("object");
        write(&object, "package.json", r#"{"workspaces":{"packages":["apps/**"]}}"#);
        assert!(declares(&object, "apps/x/y"));
        assert!(!declares(&object, "tools/x"));

        let none = d.path().join("none");
        write(&none, "package.json", r#"{"name":"n"}"#);
        assert!(!declares(&none, "anything"));
    }

    /// FR-003: a sibling of a lockfile project is standalone; a declared
    /// member belongs to the nearest enclosing project that declares it.
    #[test]
    fn s1992_role_is_the_nearest_declaring_root() {
        let d = tempfile::tempdir().unwrap();
        let outer = d.path().join("outer");
        let inner = outer.join("packages/inner");
        write(&outer, "package.json", r#"{"workspaces":["packages/**"]}"#);
        write(&inner, "package.json", r#"{"workspaces":["sub/*"]}"#);
        let locked = vec![(outer.clone(), WorkspaceDeclaration::read(&outer)), (inner.clone(), WorkspaceDeclaration::read(&inner))];
        assert_eq!(role(&outer, &locked), ProjectRole::Locked);
        assert_eq!(role(&inner.join("sub/a"), &locked), ProjectRole::Member { root: inner.clone() });
        assert_eq!(role(&outer.join("packages/b"), &locked), ProjectRole::Member { root: outer.clone() });
        assert_eq!(role(&outer.join("tools/c"), &locked), ProjectRole::Standalone);
        assert_eq!(role(&d.path().join("sibling"), &locked), ProjectRole::Standalone);
    }

    /// Research R6: a pnpm importer's version, without its peer suffix; a
    /// `link:` is no version; package-lock walks up from the member.
    #[test]
    fn s1992_lock_versions_per_project() {
        let d = tempfile::tempdir().unwrap();
        let pnpm = d.path().join("pnpm");
        write(&pnpm, "pnpm-lock.yaml", "lockfileVersion: '9.0'\nimporters:\n  .:\n    dependencies:\n      a:\n        specifier: ^1.0.0\n        version: 1.2.0(react@18.0.0)\n      b:\n        specifier: workspace:*\n        version: link:packages/b\n  packages/m:\n    devDependencies:\n      a:\n        specifier: 2.0.0\n        version: 2.0.0\n");
        let v = LockVersions::read(&pnpm);
        let none = serde_json::Value::Null;
        assert_eq!(v.version_for("", &none, "a").as_deref(), Some("1.2.0"));
        assert_eq!(v.version_for("", &none, "b"), None);
        assert_eq!(v.version_for("packages/m", &none, "a").as_deref(), Some("2.0.0"));
        assert_eq!(v.version_for("packages/x", &none, "a"), None);

        let npm = d.path().join("npm");
        write(&npm, "package-lock.json", r#"{"lockfileVersion":3,"packages":{"":{},"node_modules/s":{"version":"2.0.0"},"packages/m/node_modules/s":{"version":"1.0.0"},"node_modules/l":{"link":true,"resolved":"packages/m"}}}"#);
        let v = LockVersions::read(&npm);
        assert_eq!(v.version_for("", &none, "s").as_deref(), Some("2.0.0"));
        assert_eq!(v.version_for("packages/m", &none, "s").as_deref(), Some("1.0.0"));
        assert_eq!(v.version_for("packages/n", &none, "s").as_deref(), Some("2.0.0"), "the walk-up reaches the root's");
        assert_eq!(v.version_for("", &none, "l"), None, "a workspace link is no version");

        let yarn = d.path().join("yarn");
        write(&yarn, "yarn.lock", "# yarn lockfile v1\n\ns@1.0.0:\n  version \"1.0.0\"\n\n\"s@^2.0.0\", s@^2.1.0:\n  version \"2.1.0\"\n");
        let v = LockVersions::read(&yarn);
        let manifest = serde_json::json!({"dependencies": {"s": "^2.1.0"}});
        assert_eq!(v.version_for("", &manifest, "s").as_deref(), Some("2.1.0"));
    }

    #[test]
    fn s1992_paths_are_normalised() {
        assert_eq!(normalise("./packages/a/"), Some("packages/a".to_string()));
        assert_eq!(normalise("."), None);
        assert_eq!(normalise("../x"), None);
        assert_eq!(normalise("/abs"), None);
    }
}
