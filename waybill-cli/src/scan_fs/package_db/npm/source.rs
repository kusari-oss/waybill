//! Spec 1978 (#2037): a JavaScript lock entry resolved from somewhere other
//! than the npm registry is named without claiming the registry
//! (contracts/js-non-registry.md).
//!
//! Measured on lockfiles npm, yarn, pnpm and bun wrote themselves: all four
//! named a git dependency as a registry package (the lock's version, the
//! codeload URL, or the specifier as its version), with a registry download
//! URL and supplier; pnpm and bun also listed a `file:` dependency twice.
//! Each reader says where an entry came from ([`classify`]); this names it
//! ([`name_entry`]):
//! - **Git:** `pkg:npm/<name>[@<lock version>]?vcs_url=git+<url>@<commit>`;
//! - **Local** (`file:`, `link:`, `portal:`, `workspace:`): the lock's name,
//!   at a version only when the lock records a real one. npm's `finalize`
//!   drops it when a project the scan reads has that name, so dependents'
//!   edges reach the project ([`drop_local_duplicates`]);
//! - **Tarball:** `?download_url=<url>`;
//! - **Patched** (yarn `patch:`): the package it patches, a registry package.
//!
//! A specifier, a URL or yarn's `0.0.0-use.local` is never a version.

use waybill_common::types::purl::Purl;

use crate::scan_fs::package_db::PackageDbEntry;

/// Where a lock entry came from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Source {
    Registry,
    /// A git repository: its URL (no `git+`, no fragment) and the commit.
    Git { url: String, commit: String },
    /// A path on disk (`file:`, `link:`, `portal:`, `workspace:`).
    Local,
    /// An archive at a URL outside any registry.
    Tarball { url: String },
    /// yarn's `patch:`: the package it patches.
    Patched { name: String, version: String },
}

/// What a lock entry is named.
#[derive(Debug)]
pub(crate) struct Named {
    pub(crate) purl: Purl,
    pub(crate) version: String,
    /// C1: `git`, `local` or `url`; `None` for registry packages.
    pub(crate) source_type: Option<&'static str>,
}

/// The C1 values [`Named::source_type`] gives a non-registry entry.
pub(crate) const LOCAL_SOURCE_TYPE: &str = "local";

/// Where a specifier, a resolution or a `resolved` URL says an entry came
/// from. One rule for every reader: bun's and yarn's specifiers, pnpm's key
/// version, `package-lock.json`'s and yarn 1's `resolved`.
pub(crate) fn classify(spec: &str) -> Source {
    let spec = spec.trim();
    for (prefix, host) in [("github:", "github.com"), ("gitlab:", "gitlab.com"), ("bitbucket:", "bitbucket.org")] {
        if let Some(rest) = spec.strip_prefix(prefix) {
            let (repo, commit) = rest.split_once('#').unwrap_or((rest, ""));
            let repo = repo.trim_end_matches(".git");
            return Source::Git { url: format!("https://{host}/{repo}.git"), commit: commit_of(commit) };
        }
    }
    if let Some(rest) = spec.strip_prefix("git+").or_else(|| spec.strip_prefix("git:").map(|_| spec)) {
        let (url, frag) = rest.split_once('#').unwrap_or((rest, ""));
        return Source::Git { url: url.to_string(), commit: commit_of(frag) };
    }
    // codeload.github.com/<owner>/<repo>/tar.gz/<commit>: what yarn 1 and
    // pnpm record for a GitHub dependency.
    if let Some(rest) = spec.strip_prefix("https://codeload.github.com/") {
        let parts: Vec<&str> = rest.split('/').collect();
        if parts.len() >= 4 && parts[2] == "tar.gz" {
            return Source::Git { url: format!("https://github.com/{}/{}.git", parts[0], parts[1]), commit: parts[3].to_string() };
        }
    }
    // yarn Berry writes a git dependency as `https://host/o/r.git#commit=…`.
    if (spec.starts_with("https://") || spec.starts_with("http://")) && spec.contains(".git#") {
        let (url, frag) = spec.split_once('#').unwrap_or((spec, ""));
        return Source::Git { url: url.to_string(), commit: commit_of(frag) };
    }
    if let Some(rest) = spec.strip_prefix("patch:") {
        // `patch:<name>@npm%3A<version>#<patch file>`.
        let descriptor = rest.split('#').next().unwrap_or(rest).replace("%3A", ":");
        let search = usize::from(descriptor.starts_with('@'));
        if let Some(at) = descriptor[search..].find('@').map(|i| i + search) {
            let name = &descriptor[..at];
            let version = descriptor[at + 1..].strip_prefix("npm:").unwrap_or(&descriptor[at + 1..]);
            if !name.is_empty() && real_version(version).is_some() {
                return Source::Patched { name: name.to_string(), version: version.to_string() };
            }
        }
        return Source::Local;
    }
    if ["file:", "link:", "portal:", "workspace:"].iter().any(|p| spec.starts_with(p)) {
        return Source::Local;
    }
    if spec.starts_with("https://") || spec.starts_with("http://") {
        // A registry tarball (`…/<name>/-/<name>-<version>.tgz`, on any
        // host: mirrors and private registries keep the shape) is a
        // registry package; any other URL is an archive somewhere else.
        let path = spec.split(['?', '#']).next().unwrap_or(spec);
        if path.contains("/-/") && path.ends_with(".tgz") {
            return Source::Registry;
        }
        return Source::Tarball { url: spec.to_string() };
    }
    Source::Registry
}

/// A fragment's commit: bare (`<sha>`), or yarn's `commit=<sha>`.
fn commit_of(frag: &str) -> String {
    frag.split('&').find_map(|p| p.strip_prefix("commit=")).unwrap_or(frag).to_string()
}

/// A lock version that is a version: not empty, not yarn's local
/// placeholder, and no specifier or URL.
pub(crate) fn real_version(v: &str) -> Option<&str> {
    let v = v.trim();
    let specifier = v.contains(':') || v.contains('/') || v.contains('#');
    (!v.is_empty() && v != "0.0.0-use.local" && !specifier).then_some(v)
}

/// Name a lock entry. `lock_version` is what the lock records as the
/// package's version (for a registry entry, its version; for a git one, the
/// `version` field npm, yarn 1 and pnpm write). `manifest` names the lockfile
/// in the credential warning.
pub(crate) fn name_entry(name: &str, lock_version: &str, source: &Source, manifest: &str) -> Option<Named> {
    let build = |n: &str, v: &str| super::build_npm_purl(n, v);
    let clean = |url: &str| waybill::identifiers::sanitize::sanitize_declared_url(url, manifest).into_owned();
    match source {
        Source::Registry => {
            Some(Named { purl: build(name, lock_version)?, version: lock_version.to_string(), source_type: None })
        }
        Source::Patched { name, version } => {
            Some(Named { purl: build(name, version)?, version: version.clone(), source_type: None })
        }
        Source::Git { url, commit } => {
            let version = real_version(lock_version).unwrap_or_default();
            let location = if commit.is_empty() { format!("git+{}", clean(url)) } else { format!("git+{}@{commit}", clean(url)) };
            let purl = build(name, version)?.with_qualifier("vcs_url", &location).ok()?;
            Some(Named { purl, version: version.to_string(), source_type: Some("git") })
        }
        Source::Local => {
            let version = real_version(lock_version).unwrap_or_default();
            Some(Named { purl: build(name, version)?, version: version.to_string(), source_type: Some(LOCAL_SOURCE_TYPE) })
        }
        Source::Tarball { url } => {
            let version = real_version(lock_version).unwrap_or_default();
            let purl = build(name, version)?.with_qualifier("download_url", &clean(url)).ok()?;
            Some(Named { purl, version: version.to_string(), source_type: Some("url") })
        }
    }
}

/// Spec 1978 (FR-014): a local dependency named as a project the scan reads
/// is that project. Its entry is dropped; dependents' `depends` name it, and
/// the edge pass reaches the project's main module by that name.
///
/// A lock entry can itself be the project's main module (npm keeps the first
/// entry of a package URL, so yarn's `file:` entry at the project's version
/// was given the main-module role). It stays, as the project, with no local
/// source type: the spec leaves a project's own fields as they were.
pub(crate) fn drop_local_duplicates(entries: &mut Vec<PackageDbEntry>) {
    let is_main = |e: &PackageDbEntry| {
        e.extra_annotations.get("waybill:component-role").and_then(|v| v.as_str()) == Some("main-module")
    };
    let is_local = |e: &PackageDbEntry| e.source_type.as_deref() == Some(LOCAL_SOURCE_TYPE);
    let projects: std::collections::HashSet<String> = entries.iter().filter(|e| is_main(e)).map(|e| e.name.clone()).collect();
    for e in entries.iter_mut() {
        if is_main(e) && is_local(e) {
            e.source_type = None;
        }
    }
    entries.retain(|e| !(is_local(e) && projects.contains(&e.name)));
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;

    const SHA: &str = "ba9a4473850cb367936417e97f1f2191b7cc67dd";

    #[test]
    fn s1978_git_specs_from_each_tool() {
        let want = |commit: &str| Source::Git { url: "https://github.com/waybill-fixture-org/waybill-fixture-gitdep.git".into(), commit: commit.into() };
        assert_eq!(classify("github:waybill-fixture-org/waybill-fixture-gitdep#ba9a447"), want("ba9a447"));
        assert_eq!(classify(&format!("https://codeload.github.com/waybill-fixture-org/waybill-fixture-gitdep/tar.gz/{SHA}")), want(SHA));
        assert_eq!(
            classify(&format!("git+ssh://git@github.com/waybill-fixture-org/waybill-fixture-gitdep.git#{SHA}")),
            Source::Git { url: "ssh://git@github.com/waybill-fixture-org/waybill-fixture-gitdep.git".into(), commit: SHA.into() }
        );
        assert_eq!(
            classify(&format!("https://github.com/waybill-fixture-org/waybill-fixture-gitdep.git#commit={SHA}")),
            Source::Git { url: "https://github.com/waybill-fixture-org/waybill-fixture-gitdep.git".into(), commit: SHA.into() }
        );
    }

    #[test]
    fn s1978_local_tarball_patch_and_registry() {
        for s in ["file:local-thing", "file:../tarballs/x-1.0.0.tgz", "link:../x", "portal:../x", "workspace:packages/x"] {
            assert_eq!(classify(s), Source::Local, "{s}");
        }
        assert_eq!(classify("https://example.invalid/archives/x.tgz"), Source::Tarball { url: "https://example.invalid/archives/x.tgz".into() });
        // A mirror keeps the registry's tarball shape: still a registry package.
        assert_eq!(classify("https://mirror.example.invalid/npm/x/-/x-1.0.0.tgz"), Source::Registry);
        assert_eq!(classify("7.0.0"), Source::Registry);
        assert_eq!(
            classify("patch:waybill-fixture-patched@npm%3A1.0.0#./.yarn/patches/x.patch::version=1.0.0&hash=abc"),
            Source::Patched { name: "waybill-fixture-patched".into(), version: "1.0.0".into() }
        );
    }

    #[test]
    fn s1978_names() {
        let git = Source::Git { url: "https://github.com/o/waybill-fixture-g.git".into(), commit: "abc".into() };
        let n = name_entry("waybill-fixture-g", "5.0.0", &git, "package-lock.json").unwrap();
        assert_eq!(n.purl.as_str(), "pkg:npm/waybill-fixture-g@5.0.0?vcs_url=git+https://github.com/o/waybill-fixture-g.git%40abc");
        assert_eq!(n.source_type, Some("git"));
        let n = name_entry("waybill-fixture-g", "github:o/r#abc", &git, "bun.lock").unwrap();
        assert!(n.purl.version().is_none(), "a specifier is no version: {}", n.purl.as_str());
        let n = name_entry("waybill-fixture-l", "0.0.0-use.local", &Source::Local, "yarn.lock").unwrap();
        assert_eq!(n.purl.as_str(), "pkg:npm/waybill-fixture-l");
        let n = name_entry("@s/waybill-fixture-t", "1.0.0", &Source::Tarball { url: "https://e.invalid/t.tgz".into() }, "x").unwrap();
        assert!(n.purl.as_str().starts_with("pkg:npm/%40s/waybill-fixture-t@1.0.0?download_url="), "{}", n.purl.as_str());
    }
}
