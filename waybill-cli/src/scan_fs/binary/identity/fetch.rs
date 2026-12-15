//! Spec 1962 (research R6, R7): the identity corpus over the network.
//!
//! - **A commit and its date:** GitHub's commits API
//!   (`GET /repos/kusari-sandbox/waybill-fingerprints/commits/<rev>`,
//!   unauthenticated, 60 requests an hour).
//! - **That commit's `libraries/`:** milestone 108's archive download and
//!   retry policy.
//!
//! Only `waybill corpus update` and `--corpus-rev` call these; no scan
//! fetches by itself (FR-008).

use std::collections::BTreeMap;

use crate::scan_fs::binary::fingerprints::fetch::{build_client, get_with_retry, libraries_from_tarball, FetchError};

const REPOSITORY: &str = "kusari-sandbox/waybill-fingerprints";
const API_BASE: &str = "https://api.github.com";
const ARCHIVE_BASE: &str = "https://github.com";

/// One base URL for both the commits API and the archive, for a mirror or
/// a test server: `<url>/repos/<repo>/commits/<rev>` and
/// `<url>/<repo>/archive/<sha>.tar.gz`.
pub const URL_OVERRIDE: &str = "WAYBILL_IDENTITY_CORPUS_URL";

/// Where the corpus is fetched from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Endpoints {
    api: String,
    archive: String,
}

impl Endpoints {
    pub fn from_env() -> Endpoints {
        match std::env::var(URL_OVERRIDE).ok().filter(|u| !u.is_empty()) {
            Some(u) => {
                let u = u.trim_end_matches('/').to_string();
                Endpoints { api: u.clone(), archive: u }
            }
            None => Endpoints { api: API_BASE.into(), archive: ARCHIVE_BASE.into() },
        }
    }
}

/// A commit the corpus repository has.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Commit {
    pub sha: String,
    pub date: Option<String>,
}

/// Why the corpus could not be fetched.
#[derive(Debug, thiserror::Error)]
pub enum CorpusFetchError {
    #[error("the identity corpus has no commit {0:?}")]
    UnknownCommit(String),
    #[error("{0:?} is not a commit (4 to 40 lowercase hex digits)")]
    NotACommit(String),
    #[error("fetching the identity corpus failed: {0}")]
    Fetch(String),
}

/// Whether `rev` may name a commit: 4 to 40 lowercase hex digits. Checked
/// before it is put in a URL.
pub fn is_commit_like(rev: &str) -> bool {
    (4..=40).contains(&rev.len()) && rev.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

#[derive(serde::Deserialize)]
struct CommitDoc {
    sha: String,
    commit: CommitBody,
}

#[derive(serde::Deserialize)]
struct CommitBody {
    committer: Option<Person>,
}

#[derive(serde::Deserialize)]
struct Person {
    date: Option<String>,
}

/// Runs `f` on a thread of its own: `reqwest::blocking` panics inside the
/// CLI's tokio runtime otherwise (milestone 108's posture).
fn on_thread<T: Send>(f: impl FnOnce() -> Result<T, CorpusFetchError> + Send) -> Result<T, CorpusFetchError> {
    std::thread::scope(|s| s.spawn(f).join().map_err(|_| CorpusFetchError::Fetch("the fetch thread panicked".into()))?)
}

/// The commit `rev` names (`None`: the default branch's newest), with
/// its date.
pub fn commit(endpoints: &Endpoints, rev: Option<&str>) -> Result<Commit, CorpusFetchError> {
    let rev = match rev {
        Some(r) if !is_commit_like(r) => return Err(CorpusFetchError::NotACommit(r.to_string())),
        Some(r) => r.to_string(),
        None => "main".to_string(),
    };
    let url = format!("{}/repos/{REPOSITORY}/commits/{rev}", endpoints.api);
    on_thread(move || {
        let client = build_client().map_err(|e| CorpusFetchError::Fetch(e.to_string()))?;
        let response = get_with_retry(&client, &url, || FetchError::NotFound { sha: rev.clone() }).map_err(|e| match e {
            // The commits API answers 422 for a SHA it does not have.
            FetchError::NotFound { .. } | FetchError::HttpError { status: 422, .. } => {
                CorpusFetchError::UnknownCommit(rev.clone())
            }
            other => CorpusFetchError::Fetch(other.to_string()),
        })?;
        let doc: CommitDoc = response.json().map_err(|e| CorpusFetchError::Fetch(format!("{url}: {e}")))?;
        if !is_commit_like(&doc.sha) || doc.sha.len() != 40 {
            return Err(CorpusFetchError::Fetch(format!("{url}: {:?} is not a full commit", doc.sha)));
        }
        Ok(Commit { sha: doc.sha, date: doc.commit.committer.and_then(|p| p.date) })
    })
}

/// The `libraries/` files of commit `sha`, by file name.
pub fn libraries(endpoints: &Endpoints, sha: &str) -> Result<BTreeMap<String, Vec<u8>>, CorpusFetchError> {
    let url = format!("{}/{REPOSITORY}/archive/{sha}.tar.gz", endpoints.archive);
    let sha = sha.to_string();
    on_thread(move || {
        let client = build_client().map_err(|e| CorpusFetchError::Fetch(e.to_string()))?;
        let response = get_with_retry(&client, &url, || FetchError::NotFound { sha: sha.clone() }).map_err(|e| match e {
            FetchError::NotFound { .. } => CorpusFetchError::UnknownCommit(sha.clone()),
            other => CorpusFetchError::Fetch(other.to_string()),
        })?;
        let body = response.bytes().map_err(|e| CorpusFetchError::Fetch(e.to_string()))?;
        libraries_from_tarball(&body).map_err(|e| CorpusFetchError::Fetch(format!("{url}: {e}")))
    })
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
pub(crate) mod tests {
    use super::*;
    use wiremock::matchers::{method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    /// A gzipped tar holding `files` under `<wrapper>/libraries/`, plus a
    /// file outside it that must be ignored.
    pub(crate) fn archive(files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut tar = tar::Builder::new(Vec::new());
        let mut add = |path: &str, bytes: &[u8]| {
            let mut h = tar::Header::new_gnu();
            h.set_size(bytes.len() as u64);
            h.set_mode(0o644);
            h.set_cksum();
            tar.append_data(&mut h, path, bytes).unwrap();
        };
        add("waybill-fingerprints-abc/README.md", b"waybill-fixture");
        for (name, bytes) in files {
            add(&format!("waybill-fingerprints-abc/libraries/{name}"), bytes);
        }
        let raw = tar.into_inner().unwrap();
        let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        std::io::Write::write_all(&mut gz, &raw).unwrap();
        gz.finish().unwrap()
    }

    #[test]
    fn s1962_commit_like() {
        assert!(is_commit_like("abcd") && is_commit_like(&"a".repeat(40)));
        assert!(!is_commit_like("abc") && !is_commit_like(&"a".repeat(41)));
        assert!(!is_commit_like("ABCD") && !is_commit_like("main") && !is_commit_like("../x"));
    }

    #[test]
    fn s1962_commit_and_libraries_from_a_server() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        let server = rt.block_on(MockServer::start());
        let sha = "1".repeat(40);
        rt.block_on(
            Mock::given(method("GET"))
                .and(path(format!("/repos/{REPOSITORY}/commits/main")))
                .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                    "sha": sha, "commit": {"committer": {"date": "2026-12-01T00:00:00Z"}}
                })))
                .mount(&server),
        );
        rt.block_on(
            Mock::given(method("GET"))
                .and(path(format!("/repos/{REPOSITORY}/commits/abcd")))
                .respond_with(ResponseTemplate::new(422))
                .mount(&server),
        );
        rt.block_on(
            Mock::given(method("GET"))
                .and(path(format!("/{REPOSITORY}/archive/{sha}.tar.gz")))
                .respond_with(ResponseTemplate::new(200).set_body_bytes(archive(&[("index.json", b"{}")])))
                .mount(&server),
        );
        let ep = Endpoints { api: server.uri(), archive: server.uri() };
        let c = commit(&ep, None).unwrap();
        assert_eq!(c, Commit { sha: sha.clone(), date: Some("2026-12-01T00:00:00Z".into()) });
        assert!(matches!(commit(&ep, Some("abcd")), Err(CorpusFetchError::UnknownCommit(r)) if r == "abcd"));
        assert!(matches!(commit(&ep, Some("../x")), Err(CorpusFetchError::NotACommit(_))));
        let files = libraries(&ep, &sha).unwrap();
        assert_eq!(files.keys().collect::<Vec<_>>(), ["index.json"], "only libraries/ is read");
        assert!(matches!(libraries(&ep, &"2".repeat(40)), Err(CorpusFetchError::UnknownCommit(_))));
    }
}
