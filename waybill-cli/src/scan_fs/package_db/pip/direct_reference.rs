//! Spec 1978 (#2049): a requirements line that is a path, a VCS URL or an
//! archive URL, named by what the line says (contracts/requirement-lines.md).
//!
//! Before this, each of those lines with no `#egg=` was named `unknown`, so
//! every such line in a file merged into one invented `pkg:pypi/unknown`; and
//! a named VCS line used its git ref as the version, which is no release.
//! - **Archive URL:** a wheel (PEP 427) or sdist file name states the
//!   distribution's name and version; the URL is a `download_url` qualifier.
//! - **VCS URL:** a named one is `pkg:pypi/<name>?vcs_url=git+<url>@<ref>`,
//!   versionless; an unnamed one is the repository itself, by the forge rule
//!   submodules use (spec 1530), since its distribution name is not in it.
//! - **Path:** resolved against the requirements file by `read_requirements_files`.

use waybill_common::types::purl::{encode_purl_segment, Purl};

use super::normalize_pypi_name_for_purl;
use crate::scan_fs::package_db::forge;
use crate::scan_fs::package_db::git_submodule::identity::host_owner_repo;

/// What a non-registry requirements line refers to, as written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Reference {
    /// A local path (`.`, `./x`, `/x`, `file:x`), extras and fragment removed.
    Path(String),
    /// An `http(s)://` URL, as written.
    Archive(String),
    /// A VCS URL (`git+`, `hg+`, `svn+`, `bzr+`): the URL without its ref or
    /// fragment, and the ref, if any.
    Vcs { url: String, rev: Option<String> },
}

/// The C151 reason an unnamed VCS line carries.
pub(crate) const VCS_UNNAMED_REASON: &str = "distribution name not in the requirement";

/// Classify a requirement's URL or path part (no `name @` prefix).
pub(crate) fn classify(raw: &str) -> Option<Reference> {
    let raw = raw.trim();
    for scheme in ["git+", "hg+", "svn+", "bzr+"] {
        if raw.starts_with(scheme) {
            let (url, rev) = split_vcs(raw);
            return Some(Reference::Vcs { url, rev });
        }
    }
    if raw.starts_with("http://") || raw.starts_with("https://") {
        return Some(Reference::Archive(raw.to_string()));
    }
    let path = raw.strip_prefix("file://").or_else(|| raw.strip_prefix("file:")).unwrap_or(raw);
    if raw.starts_with("file:") || path.starts_with('.') || path.starts_with('/') {
        // `./x[extra]` and `./x#egg=…`: the extras and fragment are not part
        // of the path.
        let path = path.split('#').next().unwrap_or(path);
        let path = path.split('[').next().unwrap_or(path).trim();
        return Some(Reference::Path(path.to_string()));
    }
    None
}

/// `git+https://host/o/r.git@v1.0#egg=x` → (`git+https://host/o/r.git`, `v1.0`).
/// The ref follows the last `@` in the path (not an `ssh` user's `@`).
fn split_vcs(raw: &str) -> (String, Option<String>) {
    let no_frag = raw.split('#').next().unwrap_or(raw);
    let (scheme_end, after) = match no_frag.find("://") {
        Some(i) => (i + 3, &no_frag[i + 3..]),
        None => (0, no_frag),
    };
    let first_slash = after.find('/');
    match (after.rfind('@'), first_slash) {
        (Some(at), Some(slash)) if at > slash => {
            let rev = after[at + 1..].trim();
            let url = &no_frag[..scheme_end + at];
            (url.to_string(), (!rev.is_empty()).then(|| rev.to_string()))
        }
        _ => (no_frag.to_string(), None),
    }
}

/// A wheel's or sdist's (name, version) from a URL's last path segment, the
/// query and fragment removed. `None` for any other file.
pub(crate) fn distribution_filename(url: &str) -> Option<(String, String)> {
    let path = url.split(['?', '#']).next().unwrap_or(url);
    let file = path.rsplit('/').next().unwrap_or(path);
    if let Some(stem) = file.strip_suffix(".whl") {
        // `{name}-{version}(-{build})?-{python}-{abi}-{platform}`.
        let parts: Vec<&str> = stem.split('-').collect();
        if (parts.len() == 5 || parts.len() == 6) && parts.iter().all(|p| !p.is_empty()) {
            return Some((parts[0].to_string(), parts[1].to_string()));
        }
        return None;
    }
    let stem = [".tar.gz", ".zip", ".tar.bz2", ".tar.xz", ".tgz"].iter().find_map(|ext| file.strip_suffix(ext))?;
    // `{name}-{version}`; the name may hold `-` in older sdists, and a
    // version starts with a digit.
    let (name, version) = stem.rsplit_once('-')?;
    (!name.is_empty() && version.starts_with(|c: char| c.is_ascii_digit())).then(|| (name.to_string(), version.to_string()))
}

/// `pkg:pypi/<name>[@<version>]?<key>=<value>`, the name PEP 503-normalised.
pub(crate) fn pypi_with(name: &str, version: Option<&str>, key: &str, value: &str) -> Option<Purl> {
    Purl::from_parts("pypi", &normalize_pypi_name_for_purl(name), version, &[(key, value)]).ok()
}

/// A named VCS requirement: `pkg:pypi/<name>?vcs_url=<url>[@<ref>]`.
pub(crate) fn named_vcs(name: &str, url: &str, rev: Option<&str>) -> Option<Purl> {
    let location = match rev {
        Some(r) => format!("{url}@{r}"),
        None => url.to_string(),
    };
    pypi_with(name, None, "vcs_url", &location)
}

/// An unnamed VCS requirement: the repository, by the forge rule submodule
/// components use (`pkg:github/<owner>/<repo>@<ref>`), else
/// `pkg:generic/<repo>[@<ref>]?vcs_url=<url>`. Versionless without a ref.
/// Returns the identity and the name to give the component.
pub(crate) fn repository(url: &str, rev: Option<&str>) -> Option<(Purl, String)> {
    let plain = url.split_once('+').map(|(_, rest)| rest).unwrap_or(url);
    let version = rev.map(|r| format!("@{}", encode_purl_segment(r))).unwrap_or_default();
    if let Some((host, owner, repo)) = host_owner_repo(plain) {
        if let Some(kind) = forge::forge_type(&host.to_ascii_lowercase()) {
            let fold = forge::lowercases_owner_and_name(kind);
            let case = |s: &str| if fold { s.to_lowercase() } else { s.to_string() };
            let purl =
                Purl::new(&format!("pkg:{kind}/{}/{}{version}", encode_purl_segment(&case(&owner)), encode_purl_segment(&case(&repo))))
                    .ok()?;
            return Some((purl, case(&repo)));
        }
    }
    let name = plain.trim_end_matches('/').rsplit('/').next()?.trim_end_matches(".git").to_string();
    if name.is_empty() {
        return None;
    }
    let location = match rev {
        Some(r) => format!("{url}@{r}"),
        None => url.to_string(),
    };
    let purl = Purl::from_parts("generic", &name, rev, &[("vcs_url", &location)]).ok()?;
    Some((purl, name))
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;

    #[test]
    fn s1978_wheel_names() {
        for (f, n, v) in [
            ("https://e.invalid/d/waybill_fixture_wheel-2.1.0-py3-none-any.whl", "waybill_fixture_wheel", "2.1.0"),
            ("https://e.invalid/d/waybill_fixture_w-1.0-1-cp312-cp312-manylinux_2_17_x86_64.whl", "waybill_fixture_w", "1.0"),
            ("https://e.invalid/d/waybill_fixture_w-1.0-py3-none-any.whl?sha=1#frag", "waybill_fixture_w", "1.0"),
        ] {
            assert_eq!(distribution_filename(f), Some((n.to_string(), v.to_string())), "{f}");
        }
        assert_eq!(distribution_filename("https://e.invalid/d/not-a-wheel.whl"), None);
    }

    #[test]
    fn s1978_sdist_names() {
        for (f, n, v) in [
            ("https://e.invalid/waybill_fixture_s-3.0.0.tar.gz", "waybill_fixture_s", "3.0.0"),
            ("https://e.invalid/waybill-fixture-s-3.0.0.zip", "waybill-fixture-s", "3.0.0"),
        ] {
            assert_eq!(distribution_filename(f), Some((n.to_string(), v.to_string())), "{f}");
        }
        for f in ["https://e.invalid/README.txt", "https://e.invalid/archive.tar.gz", "https://e.invalid/x-latest.tar.gz"] {
            assert_eq!(distribution_filename(f), None, "{f}");
        }
    }

    #[test]
    fn s1978_vcs_refs_and_fragments() {
        assert_eq!(
            classify("git+https://h.invalid/o/r.git@v1.0#egg=x&subdirectory=sub"),
            Some(Reference::Vcs { url: "git+https://h.invalid/o/r.git".into(), rev: Some("v1.0".into()) })
        );
        assert_eq!(
            classify("git+ssh://git@h.invalid/o/r.git"),
            Some(Reference::Vcs { url: "git+ssh://git@h.invalid/o/r.git".into(), rev: None })
        );
        assert_eq!(classify("./libs/alpha[dev]"), Some(Reference::Path("./libs/alpha".into())));
        assert_eq!(classify("file:../x#egg=y"), Some(Reference::Path("../x".into())));
        assert_eq!(classify("waybill-fixture-x==1.0"), None);
    }

    #[test]
    fn s1978_identities() {
        let (p, name) = repository("git+https://github.com/example/waybill-fixture-r.git", Some("v1.0")).unwrap();
        assert_eq!(p.as_str(), "pkg:github/example/waybill-fixture-r@v1.0");
        assert_eq!(name, "waybill-fixture-r");
        let (p, _) = repository("git+https://github.com/example/waybill-fixture-r.git", None).unwrap();
        assert_eq!(p.as_str(), "pkg:github/example/waybill-fixture-r");
        let (p, _) = repository("git+https://git.example.invalid/x/waybill-fixture-r.git", Some("abc")).unwrap();
        assert!(p.as_str().starts_with("pkg:generic/waybill-fixture-r@abc?vcs_url="), "{}", p.as_str());
        let p = named_vcs("Waybill_Fixture_N", "git+https://github.com/example/n.git", Some("v2")).unwrap();
        assert!(p.as_str().starts_with("pkg:pypi/waybill-fixture-n?vcs_url="), "{}", p.as_str());
        assert!(p.version().is_none());
        assert_eq!(p.qualifier("vcs_url").as_deref(), Some("git+https://github.com/example/n.git@v2"));
    }
}
