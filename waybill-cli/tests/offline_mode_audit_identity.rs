//! Milestone 108's FR-014 offline-mode audit, carried over by spec 1965
//! (#1999) to the identity corpus, which replaced the fingerprint corpus:
//! `identity/fetch.rs` is the only file of `waybill-scan/src/binary/identity/`
//! allowed a network primitive. Every other file is filesystem and parsing
//! only, so the corpus's network surface stays one auditable file
//! (`waybill corpus update`, and `--corpus-rev` at an uncached commit).
//!
//! The files are read from the directory, not listed by hand, so a new
//! file is audited without an edit here.

use std::path::PathBuf;

/// The one file allowed network primitives.
const NETWORK_ALLOWLIST: &[&str] = &["fetch.rs"];

const FORBIDDEN_SUBSTRINGS: &[&str] = &[
    "reqwest::",
    "tokio::net::",
    "hyper::",
    "Command::new(\"curl\"",
    "Command::new(\"wget\"",
    "Command::new(\"http\"",
    "TcpStream::",
    "TcpListener::",
    "std::net::TcpStream",
    "std::net::TcpListener",
];

fn identity_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../waybill-scan/src/binary/identity")
}

/// Every `.rs` file of the module, recursively, sorted.
fn rust_files() -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![identity_dir()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).unwrap_or_else(|e| panic!("read {d:?}: {e}")) {
            let p = e.unwrap_or_else(|e| panic!("entry in {d:?}: {e}")).path();
            if p.is_dir() {
                stack.push(p);
            } else if p.extension().is_some_and(|x| x == "rs") {
                out.push(p);
            }
        }
    }
    out.sort();
    out
}

#[test]
fn identity_files_obey_fetch_only_network_allowlist() {
    let files = rust_files();
    // CONTROL: the walk reads the module (cache, decode, fetch, mod,
    // record, symbols at spec 1965).
    assert!(files.len() >= 6, "the identity module's files were not found: {files:?}");
    let mut violations = Vec::new();
    for abs in &files {
        let name = abs.file_name().and_then(|n| n.to_str()).unwrap_or_default();
        if NETWORK_ALLOWLIST.contains(&name) && abs.parent() == Some(identity_dir().as_path()) {
            continue;
        }
        let body = std::fs::read_to_string(abs).unwrap_or_else(|e| panic!("read {abs:?}: {e}"));
        for needle in FORBIDDEN_SUBSTRINGS {
            for (lineno, line) in body.lines().enumerate() {
                // A comment may name the API without using it.
                let trimmed = line.trim_start();
                if trimmed.starts_with("//") || trimmed.starts_with('*') {
                    continue;
                }
                if line.contains(needle) {
                    violations.push(format!("{}:{}: `{needle}` in `{}`", abs.display(), lineno + 1, line.trim()));
                }
            }
        }
    }
    assert!(
        violations.is_empty(),
        "only identity/fetch.rs may contain network primitives. Violations:\n{}",
        violations.join("\n"),
    );
}

/// The allowlist is not stale: the fetcher is still in `fetch.rs`.
#[test]
fn identity_fetch_rs_actually_contains_reqwest() {
    let abs = identity_dir().join("fetch.rs");
    let body = std::fs::read_to_string(&abs).unwrap_or_else(|e| panic!("read {abs:?}: {e}"));
    assert!(
        body.contains("reqwest::"),
        "identity/fetch.rs is the allowlisted network file but has no `reqwest::`; if the fetcher moved, move the allowlist with it"
    );
}
