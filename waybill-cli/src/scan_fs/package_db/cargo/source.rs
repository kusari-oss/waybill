//! Spec 1971 (#2013): where a crate came from, and whether it is a crates.io
//! crate.
//!
//! A `Cargo.lock` package's `source` decides its package URL. Every fact
//! waybill states because crates.io publishes a crate of that name and version
//! (a download URL, a page, supplier `crates.io`, deps.dev and ClearlyDefined
//! answers, authors from the local registry cache) is given only to a
//! component [`from_crates_io`] accepts.

use waybill_common::types::purl::Purl;

use crate::scan_fs::package_db::nix::closure::emit::VcsSource;

/// crates.io's index as a lockfile records it. cargo 1.98.1, whose default
/// protocol is sparse, writes this spelling (measured: 513 entries in this
/// repository's `Cargo.lock`).
const CRATES_IO_GIT_INDEX: &str = "registry+https://github.com/rust-lang/crates.io-index";
/// crates.io's sparse index, accepted in case a lockfile records it.
const CRATES_IO_SPARSE_INDEX: &str = "sparse+https://index.crates.io/";

/// A `Cargo.lock` package entry's `source`, classified once.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum LockSource {
    CratesIo,
    /// Another registry, or a scheme cargo does not use: `index` is the
    /// index URL without its `registry+`/`sparse+` prefix, or the source as
    /// written. Userinfo removed.
    Registry { index: String },
    /// `url` without `git+`, query and fragment, userinfo removed; `commit`
    /// from the fragment, which cargo writes for every git source.
    Git { url: String, commit: Option<String> },
    Path,
    /// No `source`: the workspace's own crate.
    Workspace,
}

impl LockSource {
    /// `manifest` names the lockfile, for the credential-removal warning.
    pub(crate) fn classify(source: Option<&str>, manifest: &str) -> Self {
        let Some(s) = source else {
            return Self::Workspace;
        };
        if s == CRATES_IO_GIT_INDEX || s == CRATES_IO_SPARSE_INDEX {
            return Self::CratesIo;
        }
        if let Some(rest) = s.strip_prefix("git+") {
            let (location, commit) = match rest.split_once('#') {
                Some((l, c)) if !c.is_empty() => (l, Some(c.to_string())),
                Some((l, _)) => (l, None),
                None => (rest, None),
            };
            let url = location.split_once('?').map_or(location, |(u, _)| u);
            let url = waybill::identifiers::sanitize::sanitize_declared_url(url, manifest).into_owned();
            return Self::Git { url, commit };
        }
        if s.starts_with("path+") {
            return Self::Path;
        }
        let index = s.strip_prefix("registry+").or_else(|| s.strip_prefix("sparse+")).unwrap_or(s);
        Self::Registry { index: waybill::identifiers::sanitize::sanitize_declared_url(index, manifest).into_owned() }
    }

    /// C1 `waybill:source-type`, unchanged by spec 1971.
    pub(crate) fn source_type(&self) -> Option<&'static str> {
        match self {
            Self::CratesIo | Self::Registry { .. } => None,
            Self::Git { .. } => Some("git"),
            Self::Path => Some("path"),
            Self::Workspace => Some("workspace"),
        }
    }

    /// The package URL of the crate `name`@`version` from this source: bare
    /// for crates.io, path and workspace crates, `vcs_url` for a git crate,
    /// `repository_url` for another registry. Qualifier values are encoded by
    /// the reference serializer (#1046).
    pub(crate) fn purl(&self, name: &str, version: &str) -> Option<Purl> {
        let qualifier = match self {
            Self::Git { url, commit } => Some((
                "vcs_url",
                match commit {
                    Some(rev) => VcsSource { url: url.clone(), rev: rev.clone() }.location(),
                    None => format!("git+{url}"),
                },
            )),
            Self::Registry { index } => Some(("repository_url", index.clone())),
            Self::CratesIo | Self::Path | Self::Workspace => None,
        };
        let bare = super::build_cargo_purl(name, version)?;
        match qualifier {
            None => Some(bare),
            Some((key, value)) => Purl::new(&format!("{}?{}", bare.as_str(), qualifier_pair(key, &value))).ok(),
        }
    }
}

/// `key=value` with the value encoded as the reference serializer encodes it,
/// so the name and version keep `build_cargo_purl`'s encoding.
fn qualifier_pair(key: &str, value: &str) -> String {
    let p = Purl::from_parts("generic", "x", None, &[(key, value)]).ok();
    p.and_then(|p| p.as_str().split_once('?').map(|(_, q)| q.to_string()))
        .unwrap_or_else(|| format!("{key}={value}"))
}

/// Whether a component is a crates.io crate, so may carry crates.io's facts: a
/// `pkg:cargo` URL with no qualifier, from no git, path or workspace source.
/// Spec 1978: the qualifier and source checks are the shared registry gate's,
/// plus "no qualifier at all", which spec 1971's alternate-registry crates rely
/// on (`?repository_url=` is one of the gate's qualifiers; a crate with any
/// other qualifier is not a plain crates.io crate either).
pub(crate) fn from_crates_io(purl: &Purl, source_type: Option<&str>) -> bool {
    purl.ecosystem() == "cargo"
        && !purl.has_qualifiers()
        && crate::scan_fs::registry::from_public_registry(purl, source_type)
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;

    const COMMIT: &str = "0123456789abcdef0123456789abcdef01234567";

    fn c(s: &str) -> LockSource {
        LockSource::classify(Some(s), "Cargo.lock")
    }

    #[test]
    fn s1971_crates_io_in_both_spellings() {
        assert_eq!(c("registry+https://github.com/rust-lang/crates.io-index"), LockSource::CratesIo);
        assert_eq!(c("sparse+https://index.crates.io/"), LockSource::CratesIo);
        assert_eq!(LockSource::classify(None, "Cargo.lock"), LockSource::Workspace);
        assert_eq!(c("path+file:///waybill-fixture"), LockSource::Path);
    }

    #[test]
    fn s1971_other_registries_name_their_index() {
        assert_eq!(c("registry+https://waybill-fixture.example/index"), LockSource::Registry { index: "https://waybill-fixture.example/index".into() });
        assert_eq!(c("sparse+https://waybill-fixture.example/index/"), LockSource::Registry { index: "https://waybill-fixture.example/index/".into() });
        assert_eq!(c("waybill-fixture+https://example.invalid/x"), LockSource::Registry { index: "waybill-fixture+https://example.invalid/x".into() });
        assert_eq!(
            c("registry+https://user:token@waybill-fixture.example/index"),
            LockSource::Registry { index: "https://waybill-fixture.example/index".into() }
        );
    }

    #[test]
    fn s1971_git_names_the_resolved_commit() {
        let want = |url: &str| LockSource::Git { url: url.into(), commit: Some(COMMIT.into()) };
        let u = "https://github.com/waybill-fixture/fork.git";
        assert_eq!(c(&format!("git+{u}?rev={COMMIT}#{COMMIT}")), want(u));
        assert_eq!(c(&format!("git+{u}?branch=main#{COMMIT}")), want(u));
        assert_eq!(c(&format!("git+{u}?tag=v1.0.0#{COMMIT}")), want(u));
        assert_eq!(c(&format!("git+{u}#{COMMIT}")), want(u));
        assert_eq!(c(&format!("git+{u}")), LockSource::Git { url: u.into(), commit: None });
    }

    #[test]
    fn s1971_git_userinfo_is_removed() {
        let LockSource::Git { url, .. } = c(&format!("git+https://user:token@github.com/waybill-fixture/fork.git?rev={COMMIT}#{COMMIT}")) else {
            panic!("not git")
        };
        assert_eq!(url, "https://github.com/waybill-fixture/fork.git");
        let LockSource::Git { url, .. } = c(&format!("git+ssh://git@github.com/waybill-fixture/fork.git#{COMMIT}")) else {
            panic!("not git")
        };
        assert_eq!(url, "ssh://github.com/waybill-fixture/fork.git");
    }

    #[test]
    fn s1971_package_urls_by_source() {
        let git = c(&format!("git+https://github.com/waybill-fixture/fork.git?branch=main#{COMMIT}"));
        let p = git.purl("waybill-fixture-fork", "0.1.0").unwrap();
        assert_eq!(p.qualifier("vcs_url").as_deref(), Some(format!("git+https://github.com/waybill-fixture/fork.git@{COMMIT}").as_str()));
        assert!(p.as_str().starts_with("pkg:cargo/waybill-fixture-fork@0.1.0?vcs_url="), "{p}");

        let reg = c("registry+https://waybill-fixture.example/index");
        let p = reg.purl("waybill-fixture-dep", "1.0.0").unwrap();
        assert_eq!(p.qualifier("repository_url").as_deref(), Some("https://waybill-fixture.example/index"));

        for s in [LockSource::CratesIo, LockSource::Path, LockSource::Workspace] {
            assert_eq!(s.purl("waybill-fixture-dep", "1.0.0+build.1").unwrap().as_str(), "pkg:cargo/waybill-fixture-dep@1.0.0%2Bbuild.1");
        }
        // The name and version keep `build_cargo_purl`'s encoding under a qualifier.
        let p = git.purl("waybill-fixture-fork", "1.0.0+build.1").unwrap();
        assert!(p.as_str().starts_with("pkg:cargo/waybill-fixture-fork@1.0.0%2Bbuild.1?vcs_url="), "{p}");
    }

    #[test]
    fn s1971_only_crates_io_crates_carry_its_facts() {
        let p = |s: &str| Purl::new(s).unwrap();
        assert!(from_crates_io(&p("pkg:cargo/waybill-fixture-dep@1.0.0"), None));
        assert!(from_crates_io(&p("pkg:cargo/waybill-fixture-dep@1.0.0"), Some("declared-not-cached")));
        for st in ["workspace", "path", "git"] {
            assert!(!from_crates_io(&p("pkg:cargo/waybill-fixture-dep@1.0.0"), Some(st)), "{st}");
        }
        for q in ["vcs_url=git%2Bhttps://example.invalid/x%40abc", "repository_url=https://example.invalid/i", "source=local", "source=crates.io"] {
            assert!(!from_crates_io(&p(&format!("pkg:cargo/waybill-fixture-dep@1.0.0?{q}")), None), "{q}");
        }
        assert!(!from_crates_io(&p("pkg:npm/waybill-fixture-dep@1.0.0"), None));
    }
}
