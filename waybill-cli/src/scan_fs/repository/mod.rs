//! The scanned repository itself (spec 1977): the hardened git runner
//! shared with the submodule reader, the index-free check of whether a
//! checkout's working tree equals its commit, and the subject that names
//! the repository when no project does (`contracts/repository-subject.md`).

pub(crate) mod clean;
pub(crate) mod git;

use std::path::{Path, PathBuf};

use waybill_common::types::license::SpdxExpression;
use waybill_common::types::purl::Purl;

use clean::Differences;
use git::{run_git, GitError, GIT_BUDGET};

/// Why git could not say whether the tree equals its commit. Closed;
/// serialised only by [`NotVerified::as_wire`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NotVerified {
    GitNotFound,
    Refused,
    TimedOut,
    GitFailed,
    NoCommit,
}

impl NotVerified {
    pub(crate) fn as_wire(self) -> &'static str {
        match self {
            Self::GitNotFound => "git-not-found",
            Self::Refused => "refused",
            Self::TimedOut => "timed-out",
            Self::GitFailed => "git-failed",
            Self::NoCommit => "no-commit",
        }
    }

    fn of(e: &GitError) -> Self {
        match e {
            GitError::Unavailable(_) => Self::GitNotFound,
            GitError::TimedOut => Self::TimedOut,
            GitError::Refused => Self::Refused,
            GitError::Failed(_) => Self::GitFailed,
        }
    }
}

/// What the check found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum CheckoutState {
    Clean { commit: String },
    Modified { commit: String, differences: Differences },
    NotVerified(NotVerified),
}

/// A checkout at the scan root: its state and its chosen remote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Checkout {
    pub(crate) state: CheckoutState,
    pub(crate) remote: Option<String>,
}

/// The top level of the repository containing `dir`, canonicalized; `None`
/// when `dir` is not inside a repository.
pub(crate) fn toplevel(dir: &Path) -> Result<Option<PathBuf>, GitError> {
    match run_git(dir, &["rev-parse", "--show-toplevel"], GIT_BUDGET) {
        Ok(stdout) => {
            let s = String::from_utf8_lossy(&stdout);
            let p = PathBuf::from(s.trim_end_matches(['\n', '\r']));
            Ok(Some(std::fs::canonicalize(&p).unwrap_or(p)))
        }
        Err(GitError::Failed(msg)) if msg.contains("not a git repository") => Ok(None),
        Err(e) => Err(e),
    }
}

/// The remote the scan names the repository by: `origin`, else `upstream`,
/// else the first listed, as the `repo:` identifier is chosen (milestone
/// 073).
fn chosen_remote(root: &Path) -> Option<String> {
    let url = |name: &str| {
        run_git(root, &["config", "--get", &format!("remote.{name}.url")], GIT_BUDGET)
            .ok()
            .map(|o| String::from_utf8_lossy(&o).trim().to_string())
            .filter(|s| !s.is_empty())
    };
    if let Some(u) = url("origin").or_else(|| url("upstream")) {
        return Some(u);
    }
    let listed = run_git(root, &["remote"], GIT_BUDGET).ok()?;
    let listed = String::from_utf8_lossy(&listed);
    let first = listed.lines().map(str::trim).find(|r| !r.is_empty())?;
    url(first)
}

/// Read the checkout at `root`. `None` when `root` is not a repository's top
/// level, so the rule does not apply.
pub(crate) fn read_checkout(root: &Path) -> Option<Checkout> {
    if !root.join(".git").exists() {
        return None;
    }
    let started = std::time::Instant::now();
    let canonical = std::fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
    let fail = |e: &GitError| Some(Checkout { state: CheckoutState::NotVerified(NotVerified::of(e)), remote: None });
    match toplevel(root) {
        Ok(Some(top)) if top == canonical => {}
        Ok(_) => return None,
        Err(e) => return fail(&e),
    }
    let commit = match run_git(root, &["rev-parse", "--verify", "-q", "HEAD"], GIT_BUDGET) {
        Ok(o) => String::from_utf8_lossy(&o).trim().to_string(),
        Err(GitError::Failed(_)) => String::new(),
        Err(e) => return fail(&e),
    };
    let remote = chosen_remote(root);
    let is_hex = |s: &str| (s.len() == 40 || s.len() == 64) && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
    if !is_hex(&commit) {
        return Some(Checkout { state: CheckoutState::NotVerified(NotVerified::NoCommit), remote });
    }
    let mut differences = Differences::new();
    let mut hashed = 0usize;
    let state = match clean::compare(root, &mut differences, &mut hashed) {
        Err(e) => CheckoutState::NotVerified(NotVerified::of(&e)),
        Ok(()) if differences.is_empty() => CheckoutState::Clean { commit },
        Ok(()) => CheckoutState::Modified { commit, differences },
    };
    let state_name = match &state {
        CheckoutState::Clean { .. } => "clean",
        CheckoutState::Modified { .. } => "modified",
        CheckoutState::NotVerified(r) => r.as_wire(),
    };
    tracing::info!(state = state_name, files_hashed = hashed, ms = started.elapsed().as_millis() as u64, "source checkout");
    Some(Checkout { state, remote })
}

/// The subject that names the repository (data-model `RepositorySubject`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepositorySubject {
    pub purl: Purl,
    pub name: String,
    pub version: String,
    /// SPDX's VCS download location, `git+<url>@<version>`.
    pub download_location: Option<String>,
    pub licences: Vec<SpdxExpression>,
    /// The root licence file the licence came from, root-relative.
    pub licence_file: Option<String>,
    /// `(LicenseRef id, text)` when that file was not identified.
    pub licence_text: Option<(String, String)>,
}

impl RepositorySubject {
    /// The identity of `url` (or, with none, the directory `root`) at
    /// `version`, by spec 1530's submodule rule.
    pub(crate) fn new(url: Option<&str>, root: &Path, version: &str) -> Option<RepositorySubject> {
        let id = crate::scan_fs::package_db::git_submodule::identity::identity(url, None, root, version)?;
        let download_location = id.url.as_deref().and_then(|u| download_location(u, version));
        Some(RepositorySubject {
            purl: id.purl,
            name: id.name,
            version: version.to_string(),
            download_location,
            licences: Vec::new(),
            licence_file: None,
            licence_text: None,
        })
    }
}

/// `git+<url>@<version>` for a forge URL (rewritten to its `https` form) or
/// an `http(s)` URL; `None` otherwise (SPDX 2.3 §7.7's VCS form).
fn download_location(url: &str, version: &str) -> Option<String> {
    use crate::scan_fs::package_db::{forge, git_submodule::identity::host_owner_repo};
    if let Some((host, owner, repo)) = host_owner_repo(url) {
        if forge::forge_type(&host.to_ascii_lowercase()).is_some() {
            return Some(format!("git+https://{}/{owner}/{repo}.git@{version}", host.to_ascii_lowercase()));
        }
    }
    (url.starts_with("https://") || url.starts_with("http://")).then(|| format!("git+{url}@{version}"))
}

/// What `pass:repository-subject` decides from.
pub(crate) struct Inputs<'a> {
    pub(crate) components: &'a [waybill_common::resolution::ResolvedComponent],
    pub(crate) root_override: &'a crate::generate::RootComponentOverride,
    pub(crate) scan_target_coord: Option<&'a crate::scan_fs::package_db::maven::ScanTargetCoord>,
    pub(crate) target_name: &'a str,
    pub(crate) target_kind: crate::generate::root_selector::ScanTargetKind,
    pub(crate) root: &'a Path,
    pub(crate) repo: Option<&'a str>,
    pub(crate) git_ref: Option<&'a str>,
    pub(crate) root_licences: &'a [crate::scan_fs::package_db::licence_files::RootLicenceFile],
}

/// The repository rule (`contracts/repository-subject.md`). `None` when it
/// does not apply: not a `--path` scan, or the scan root is not a checkout's
/// top and no `--repo`/`--git-ref` was given.
///
/// Spec 2010 (#2073): the checkout is read whatever the subject, so C339
/// says what was scanned. The repository becomes the subject only where the
/// subject would be the placeholder, as before; elsewhere the record has no
/// subject and lists no root licence file.
pub(crate) fn decide(i: &Inputs<'_>) -> Option<RepositoryRecord> {
    use crate::generate::root_selector::{select_root, ResolvedRootSubject, ScanTargetKind};
    if i.target_kind != ScanTargetKind::Path {
        return None;
    }
    let placeholder = !i.root_override.is_active() && {
        let selection = select_root(i.components, i.root_override, i.scan_target_coord, i.target_name, "0.0.0", i.target_kind, None);
        matches!(selection.subject, ResolvedRootSubject::SyntheticPlaceholder { .. })
    };
    let (subject, checkout, checkout_location) = match (i.repo, i.git_ref) {
        (Some(url), Some(reference)) => {
            (placeholder.then(|| RepositorySubject::new(Some(url), i.root, reference)).flatten(), SourceCheckout::Operator, None)
        }
        _ => {
            let read = read_checkout(i.root)?;
            match read.state {
                CheckoutState::Clean { commit } => {
                    let url = i.repo.map(str::to_string).or(read.remote);
                    let clean_url = url.as_deref().map(|u| waybill::identifiers::sanitize::sanitize_userinfo(u).into_owned());
                    let location = clean_url.as_deref().and_then(|u| download_location(u, &commit));
                    let subject = placeholder.then(|| RepositorySubject::new(url.as_deref(), i.root, &commit)).flatten();
                    (subject, SourceCheckout::Clean { commit }, location)
                }
                CheckoutState::Modified { commit, differences } => (None, SourceCheckout::Modified { commit, differences }, None),
                CheckoutState::NotVerified(reason) => (None, SourceCheckout::Unverified(reason), None),
            }
        }
    };
    let licence_files: Vec<(String, String)> = if placeholder {
        i.root_licences.iter().map(|f| (f.path.clone(), f.licence.describe())).collect()
    } else {
        Vec::new()
    };
    let subject = subject.map(|mut s| {
        // One root licence file is the repository's declared licence; with
        // several there is no evidence how they combine.
        if let [only] = i.root_licences {
            attach_licence(&mut s, only);
        }
        s
    });
    Some(RepositoryRecord { subject, checkout, licence_files, checkout_location })
}

/// The repository subject's declared licence from its one root licence
/// file (research R3): the stated expression, or the text's `LicenseRef`
/// with the text. An unread file gives nothing.
fn attach_licence(s: &mut RepositorySubject, file: &crate::scan_fs::package_db::licence_files::RootLicenceFile) {
    use crate::scan_fs::package_db::licence_files::text::FileLicence;
    match &file.licence {
        FileLicence::Stated(v) if !v.is_empty() => {
            s.licences = v.clone();
            s.licence_file = Some(file.path.clone());
        }
        FileLicence::Text { reference, text } => {
            if let Ok(expr) = SpdxExpression::try_canonical(reference) {
                s.licences = vec![expr];
                s.licence_file = Some(file.path.clone());
                s.licence_text = Some((reference.clone(), text.clone()));
            }
        }
        FileLicence::Stated(_) | FileLicence::Unread(_) => {}
    }
}

/// C339's key.
pub(crate) const SOURCE_CHECKOUT_KEY: &str = "waybill:source-checkout";

/// What the repository rule found (C339's `state`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SourceCheckout {
    Clean { commit: String },
    Modified { commit: String, differences: Differences },
    Unverified(NotVerified),
    /// `--repo` and `--git-ref` named the subject; nothing was checked.
    Operator,
}

/// `pass:repository-subject`'s result: the subject when the repository is
/// it, and C339's value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepositoryRecord {
    pub subject: Option<RepositorySubject>,
    pub checkout: SourceCheckout,
    /// Each root licence file and what it gave (`contracts/repository-subject.md`).
    pub licence_files: Vec<(String, String)>,
    /// Spec 2010 (#2073): where the scanned commit can be fetched,
    /// `git+<url>@<commit>`, for a clean checkout with a remote. Not part of
    /// C339's value: the subject carries it natively when the repository is
    /// not the subject.
    pub checkout_location: Option<String>,
}

impl RepositoryRecord {
    /// C339's value: one object, keys sorted.
    pub(crate) fn to_json(&self) -> serde_json::Value {
        let mut o = serde_json::Map::new();
        match &self.checkout {
            SourceCheckout::Clean { commit } => {
                o.insert("commit".into(), commit.clone().into());
                o.insert("state".into(), "clean".into());
            }
            SourceCheckout::Modified { commit, differences } => {
                o.insert("commit".into(), commit.clone().into());
                let d: serde_json::Map<String, serde_json::Value> =
                    differences.iter().map(|(k, n)| (k.as_wire().to_string(), (*n).into())).collect();
                o.insert("differences".into(), d.into());
                o.insert("state".into(), "modified".into());
            }
            SourceCheckout::Unverified(r) => {
                o.insert("reason".into(), r.as_wire().into());
                o.insert("state".into(), "unverified".into());
            }
            SourceCheckout::Operator => {
                o.insert("state".into(), "operator".into());
            }
        }
        if !self.licence_files.is_empty() {
            let files: Vec<serde_json::Value> = self
                .licence_files
                .iter()
                .map(|(path, licence)| serde_json::json!({"licence": licence, "path": path}))
                .collect();
            o.insert("licence-files".into(), files.into());
        }
        // serde_json's map is sorted (no `preserve_order` feature here), so
        // the keys come out sorted; the inserts above are in that order too.
        serde_json::Value::Object(o)
    }
}

/// Spec 1977: written by `pass:repository-subject` when the rule was
/// consulted; read by every `select_root` caller through [`subject_of`].
/// Its rows are C339. A split document drops it: each has its own subject.
pub(crate) static REPOSITORY_SUBJECT_DOC: crate::scan_fs::catalog::facts::DocumentFact<RepositoryRecord> =
    crate::scan_fs::catalog::facts::DocumentFact {
        id: "repository-subject",
        keys: &[SOURCE_CHECKOUT_KEY],
        rows: |v| vec![crate::scan_fs::catalog::facts::Row::new(SOURCE_CHECKOUT_KEY, v.to_json())],
        across: crate::scan_fs::catalog::facts::Across::ParentOnly,
        rebase: None,
    };

/// The repository subject recorded in `facts`, if the rule made one.
pub(crate) fn subject_of(facts: &crate::scan_fs::catalog::facts::DocumentFacts) -> Option<&RepositorySubject> {
    facts.get(&REPOSITORY_SUBJECT_DOC).and_then(|r| r.subject.as_ref())
}

/// Spec 2010 (#2073): where the scanned commit can be fetched, when the
/// checkout is clean and the repository is not the subject. The repository
/// subject carries its own (`RepositorySubject::download_location`).
pub(crate) fn checkout_location_of(facts: &crate::scan_fs::catalog::facts::DocumentFacts) -> Option<&str> {
    facts.get(&REPOSITORY_SUBJECT_DOC).filter(|r| r.subject.is_none()).and_then(|r| r.checkout_location.as_deref())
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;

    #[test]
    fn s1977_download_locations() {
        let v = "8a529ebc85635c440c617d2bdcf4b31d4f5c8eb7";
        for u in ["https://github.com/O/r.git", "https://github.com/O/r", "git@github.com:O/r.git", "ssh://git@github.com/O/r"] {
            assert_eq!(download_location(u, v).unwrap(), format!("git+https://github.com/O/r.git@{v}"), "{u}");
        }
        assert_eq!(download_location("https://git.example.com/x.git", v).unwrap(), format!("git+https://git.example.com/x.git@{v}"));
        assert_eq!(download_location("git@git.example.com:x.git", v), None);
    }

    #[test]
    fn s1977_the_subject_follows_the_submodule_rule() {
        let v = "8a529ebc85635c440c617d2bdcf4b31d4f5c8eb7";
        let s = RepositorySubject::new(Some("https://github.com/ChipsAlliance/Caliptra-SW.git"), Path::new("/x/src"), v).unwrap();
        assert_eq!(s.purl.as_str(), format!("pkg:github/chipsalliance/caliptra-sw@{v}"));
        let s = RepositorySubject::new(None, Path::new("/x/src"), v).unwrap();
        assert_eq!(s.purl.as_str(), format!("pkg:generic/src@{v}"));
        assert_eq!(s.download_location, None);
    }
}
