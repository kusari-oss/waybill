//! Spec 1962 (research R6, R7): the identity corpus over the network.
//!
//! - **A commit and its date:** GitHub's commits API
//!   (`GET /repos/kusari-sandbox/waybill-fingerprints/commits/<rev>`,
//!   unauthenticated, 60 requests an hour).
//! - **That commit's `libraries/` and `symbols/`** (spec 1965): milestone
//!   108's archive download and retry policy, kept here since the
//!   version-2 module that held them is retired.
//!
//! Only `waybill corpus update` and `--corpus-rev` call these; no scan
//! fetches by itself (FR-008).

use std::collections::BTreeMap;

use std::io::Read;
use std::time::Duration;

const REPOSITORY: &str = "kusari-sandbox/waybill-fingerprints";
const API_BASE: &str = "https://api.github.com";
const ARCHIVE_BASE: &str = "https://github.com";

const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
const MAX_REDIRECTS: usize = 5;
const MAX_RETRY_ATTEMPTS: u32 = 3;
const RETRY_AFTER_CAP: Duration = Duration::from_secs(60);

/// Why one request failed (milestone 108's fetch errors).
#[derive(Debug, thiserror::Error)]
pub enum FetchError {
    #[error("network error: {0}")]
    Network(String),
    #[error("HTTP 404: {sha} not found in {REPOSITORY}")]
    NotFound { sha: String },
    #[error("HTTP {status}: corpus fetch failed after {attempts} retries")]
    HttpError { status: u16, attempts: u32 },
    #[error("response body decompression failed: {0}")]
    Decompression(String),
    #[error("tar archive extraction failed: {0}")]
    Extraction(String),
}

pub fn build_client() -> Result<reqwest::blocking::Client, FetchError> {
    reqwest::blocking::Client::builder()
        .timeout(REQUEST_TIMEOUT)
        .redirect(reqwest::redirect::Policy::limited(MAX_REDIRECTS))
        .user_agent(format!("waybill/{} (corpus-fetch)", waybill_version::VERSION))
        .build()
        .map_err(|e| FetchError::Network(e.to_string()))
}

/// A GET with milestone 108's retry policy: 3 attempts on 5xx and network
/// errors with backoff (1 s, 2 s, 4 s); `Retry-After` on 429, up to 60 s;
/// 404 is `not_found()` at once; any other 4xx fails at once.
pub fn get_with_retry(
    client: &reqwest::blocking::Client,
    url: &str,
    not_found: impl Fn() -> FetchError,
) -> Result<reqwest::blocking::Response, FetchError> {
    let mut last_status: Option<u16> = None;
    for attempt in 0..MAX_RETRY_ATTEMPTS {
        match client.get(url).send() {
            Ok(response) => {
                let status = response.status();
                if status.is_success() {
                    return Ok(response);
                }
                if status.as_u16() == 404 {
                    return Err(not_found());
                }
                if status.as_u16() == 429 {
                    let retry_after = response
                        .headers()
                        .get(reqwest::header::RETRY_AFTER)
                        .and_then(|v| v.to_str().ok())
                        .and_then(|s| s.parse::<u64>().ok())
                        .map(|secs| Duration::from_secs(secs).min(RETRY_AFTER_CAP))
                        .unwrap_or_else(|| backoff_for(attempt));
                    tracing::warn!(target: "waybill::scan_fs::binary::identity::fetch", attempt = attempt + 1, sleep_secs = retry_after.as_secs(), "corpus fetch rate-limited; sleeping per Retry-After");
                    std::thread::sleep(retry_after);
                    last_status = Some(429);
                    continue;
                }
                if status.is_server_error() {
                    let sleep = backoff_for(attempt);
                    tracing::warn!(target: "waybill::scan_fs::binary::identity::fetch", attempt = attempt + 1, status = status.as_u16(), sleep_secs = sleep.as_secs(), "corpus fetch server error; retrying");
                    std::thread::sleep(sleep);
                    last_status = Some(status.as_u16());
                    continue;
                }
                return Err(FetchError::HttpError { status: status.as_u16(), attempts: attempt + 1 });
            }
            Err(e) => {
                let sleep = backoff_for(attempt);
                tracing::warn!(target: "waybill::scan_fs::binary::identity::fetch", attempt = attempt + 1, error = %e, sleep_secs = sleep.as_secs(), "corpus fetch network error; retrying");
                if attempt + 1 == MAX_RETRY_ATTEMPTS {
                    return Err(FetchError::Network(e.to_string()));
                }
                std::thread::sleep(sleep);
            }
        }
    }
    Err(FetchError::HttpError { status: last_status.unwrap_or(0), attempts: MAX_RETRY_ATTEMPTS })
}

fn backoff_for(attempt: u32) -> Duration {
    Duration::from_secs(1u64 << attempt.min(6))
}

/// A commit's corpus files, by file name within each directory.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CorpusFiles {
    pub libraries: BTreeMap<String, Vec<u8>>,
    /// `None` when the commit has no `symbols/` (before spec 1965's data).
    pub symbols: Option<BTreeMap<String, Vec<u8>>>,
    /// `None` when the commit has no `cpe/` (before spec 1967's data).
    pub cpe: Option<BTreeMap<String, Vec<u8>>>,
}

/// The `libraries/*.json`, `symbols/*.json` and `cpe/*.json` files of a
/// corpus archive. Nothing outside those directories, nothing nested deeper.
pub fn corpus_from_tarball(body: &[u8]) -> Result<CorpusFiles, FetchError> {
    let mut archive = tar::Archive::new(flate2::read::GzDecoder::new(body));
    let entries = archive.entries().map_err(|e| FetchError::Decompression(e.to_string()))?;
    let mut out = CorpusFiles::default();
    for entry in entries {
        let mut entry = entry.map_err(|e| FetchError::Extraction(e.to_string()))?;
        let path = entry.path().map_err(|e| FetchError::Extraction(e.to_string()))?.into_owned();
        let mut parts = path.components();
        let (Some(_), Some(dir), Some(file), None) = (parts.next(), parts.next(), parts.next(), parts.next()) else {
            continue;
        };
        let Some(name) = file.as_os_str().to_str().filter(|n| n.ends_with(".json")) else { continue };
        let target = match dir.as_os_str().to_str() {
            Some("libraries") => &mut out.libraries,
            Some("symbols") => out.symbols.get_or_insert_with(BTreeMap::new),
            Some("cpe") => out.cpe.get_or_insert_with(BTreeMap::new),
            _ => continue,
        };
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).map_err(|e| FetchError::Extraction(e.to_string()))?;
        target.insert(name.to_string(), bytes);
    }
    if out.libraries.is_empty() {
        return Err(FetchError::Extraction("the archive holds no libraries/*.json entries".to_string()));
    }
    Ok(out)
}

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

/// The `libraries/` and `symbols/` files of commit `sha`.
pub fn corpus_files(endpoints: &Endpoints, sha: &str) -> Result<CorpusFiles, CorpusFetchError> {
    let url = format!("{}/{REPOSITORY}/archive/{sha}.tar.gz", endpoints.archive);
    let sha = sha.to_string();
    on_thread(move || {
        let client = build_client().map_err(|e| CorpusFetchError::Fetch(e.to_string()))?;
        let response = get_with_retry(&client, &url, || FetchError::NotFound { sha: sha.clone() }).map_err(|e| match e {
            FetchError::NotFound { .. } => CorpusFetchError::UnknownCommit(sha.clone()),
            other => CorpusFetchError::Fetch(other.to_string()),
        })?;
        let body = response.bytes().map_err(|e| CorpusFetchError::Fetch(e.to_string()))?;
        corpus_from_tarball(&body).map_err(|e| CorpusFetchError::Fetch(format!("{url}: {e}")))
    })
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
pub mod tests {
    use super::*;
    use wiremock::matchers::{method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    /// A gzipped tar holding `files` under `<wrapper>/libraries/`, plus a
    /// file outside it that must be ignored.
    pub fn archive(files: &[(&str, &[u8])]) -> Vec<u8> {
        archive_dirs(&[("libraries", files)])
    }

    /// One directory of an archive: its name and its `(file, bytes)`.
    pub type ArchiveDir<'a> = (&'a str, &'a [(&'a str, &'a [u8])]);

    /// A gzipped tar holding each directory's files under `<wrapper>/<dir>/`,
    /// plus a file outside them that must be ignored.
    pub fn archive_dirs(dirs: &[ArchiveDir<'_>]) -> Vec<u8> {
        let mut tar = tar::Builder::new(Vec::new());
        let mut add = |path: &str, bytes: &[u8]| {
            let mut h = tar::Header::new_gnu();
            h.set_size(bytes.len() as u64);
            h.set_mode(0o644);
            h.set_cksum();
            tar.append_data(&mut h, path, bytes).unwrap();
        };
        add("waybill-fingerprints-abc/README.md", b"waybill-fixture");
        add("waybill-fingerprints-abc/observations/index.json", b"{}");
        for (dir, files) in dirs {
            for (name, bytes) in *files {
                add(&format!("waybill-fingerprints-abc/{dir}/{name}"), bytes);
            }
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
        let files = corpus_files(&ep, &sha).unwrap();
        assert_eq!(files.libraries.keys().collect::<Vec<_>>(), ["index.json"], "only libraries/ is read");
        assert_eq!(files.symbols, None, "a commit with no symbols/");
        assert!(matches!(corpus_files(&ep, &"2".repeat(40)), Err(CorpusFetchError::UnknownCommit(_))));
    }

    /// Spec 1967: an archive's `cpe/` is taken with `libraries/` and `symbols/`;
    /// a commit without it has `cpe: None`.
    #[test]
    fn s1967_cpe_comes_with_the_archive() {
        let body = archive_dirs(&[("libraries", &[("index.json", b"{}")]), ("cpe", &[("index.json", b"{}"), ("zlib.json", b"{}")])]);
        let files = corpus_from_tarball(&body).unwrap();
        assert_eq!(files.cpe.unwrap().keys().collect::<Vec<_>>(), ["index.json", "zlib.json"]);
        let without = corpus_from_tarball(&archive(&[("index.json", b"{}")])).unwrap();
        assert_eq!(without.cpe, None);
    }

    #[test]
    fn s1965_symbols_come_with_libraries_and_observations_never() {
        let body = archive_dirs(&[
            ("libraries", &[("index.json", b"{}")]),
            ("symbols", &[("index.json", b"{}"), ("zlib.json", b"{}")]),
        ]);
        let files = corpus_from_tarball(&body).unwrap();
        assert_eq!(files.libraries.keys().collect::<Vec<_>>(), ["index.json"]);
        assert_eq!(files.symbols.unwrap().keys().collect::<Vec<_>>(), ["index.json", "zlib.json"]);
    }
}
