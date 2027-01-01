//! Spec 1962 (#1667): the curated libraries as data.
//!
//! - **US1** (`s1962_us1_*`): a library, or a name for one, taught by a
//!   `--corpus-source` entry alone, and every refusal.
//! - **US3** (`s1962_us3_*`): what a document records about the data it used.
//!
//! Each case writes a synthetic tree and, where it needs one, a local source
//! of entries into temporary directories, and scans in all three formats
//! with the placeholder switch unset, so the records are written. Library
//! names are `waybill-fixture-*` except where an existing library's own
//! entry is what is under test (`zlib`).

#![allow(clippy::unwrap_used)]

use crate::common;

use std::path::{Path, PathBuf};
use std::process::Command;

use common::installed_lib::{elf_shared_lib, elf_shared_lib_with_dynsym, row_all_formats, Docs};
use serde_json::{json, Value};

/// The banner of the contrived library (SC-001).
const FIXTURE_BANNER: &[u8] = b"WaybillFixtureLib 4.5.6\0";
const ZLIB: &[u8] = b" deflate 1.3.1 Copyright 1995-2024 Jean-loup Gailly and Mark Adler \0";

/// `.rodata` bytes: a leading string, then `banner`, NUL-preceded.
fn lib(banner: &[u8]) -> Vec<u8> {
    let mut r = b"waybill-fixture-leading\0".to_vec();
    r.extend_from_slice(banner);
    elf_shared_lib(&r)
}

fn tree(files: &[(&str, Vec<u8>)]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    for (rel, bytes) in files {
        let p = dir.path().join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, bytes).unwrap();
    }
    dir
}

/// A local source: `index.json` and one file per entry.
fn source(entries: &[Value]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let index: Vec<Value> = entries
        .iter()
        .map(|e| json!({"slug": e["slug"], "path": format!("{}.json", e["slug"].as_str().unwrap())}))
        .collect();
    std::fs::write(dir.path().join("index.json"), json!({"version": 1, "entries": index}).to_string()).unwrap();
    for e in entries {
        std::fs::write(dir.path().join(format!("{}.json", e["slug"].as_str().unwrap())), e.to_string()).unwrap();
    }
    dir
}

/// The contrived library's entry.
fn fixture_entry() -> Value {
    json!({
        "slug": "waybill-fixture-lib",
        "names": ["waybill-fixture-lib"],
        "banner": {"prefix": "WaybillFixtureLib ", "grammar": "dotted-triple", "boundary": "nul-only"},
        "evidence": {
            "provenance": ["spec 1962 test fixture"],
            "samples": [{"text": "WaybillFixtureLib 1.2.3", "version": "1.2.3"}],
        },
    })
}

/// zlib's entry with one more name, for the new-name case.
fn zlib_with_alias() -> Value {
    json!({
        "slug": "zlib",
        "names": ["zlib", "waybill-fixture-zlib"],
        "banner": {"prefix": "deflate ", "grammar": "zlib", "boundary": "anchored", "leading_space": true},
        "evidence": {
            "provenance": ["spec 1962 test fixture"],
            "samples": [{"text": " deflate 1.3.1 Copyright 1995-2024 Jean-loup Gailly and Mark Adler ", "version": "1.3.1"}],
            "alias_sources": {"waybill-fixture-zlib": "spec 1962 test fixture"},
        },
    })
}

struct Run {
    status: Option<i32>,
    stderr: String,
    outputs: [PathBuf; 3],
    _out: tempfile::TempDir,
}

/// One scan of `root` in all three formats, with `extra` arguments and
/// `env` set (after the defaults, so it overrides them); the placeholder
/// switch is never set here unless `env` sets it. Offline.
fn run(root: &Path, extra: &[&str], env: &[(&str, &str)]) -> Run {
    run_scan(root, extra, env, true)
}

/// Environment every child gets: isolated from the developer's own.
fn isolate(cmd: &mut Command, home: &Path) {
    cmd.env("HOME", home)
        .env("WAYBILL_IDENTITY_CACHE_DIR", home.join("identity-cache"))
        .env("NO_COLOR", "1")
        .env_remove("XDG_CACHE_HOME")
        .env_remove("WAYBILL_PLACEHOLDER_VERSION")
        .env_remove("WAYBILL_CORPUS_SOURCES")
        .env_remove("WAYBILL_CORPUS_REV")
        .env_remove("WAYBILL_IDENTITY_CORPUS_URL");
}

fn run_scan(root: &Path, extra: &[&str], env: &[(&str, &str)], offline: bool) -> Run {
    let out = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let outputs = [out.path().join("waybill.cdx.json"), out.path().join("waybill.spdx.json"), out.path().join("waybill.spdx3.json")];
    let mut cmd = Command::new(common::bin());
    isolate(&mut cmd, home.path());
    cmd.env("WAYBILL_FIXED_TIMESTAMP", "2026-01-01T00:00:00Z");
    if offline {
        cmd.arg("--offline");
    }
    cmd.args(["sbom", "scan", "--path"])
        .arg(root)
        .args(["--no-deep-hash", "--format", "cyclonedx-json,spdx-2.3-json,spdx-3-json"])
        .arg("--output")
        .arg(format!("cyclonedx-json={}", outputs[0].display()))
        .arg("--output")
        .arg(format!("spdx-2.3-json={}", outputs[1].display()))
        .arg("--output")
        .arg(format!("spdx-3-json={}", outputs[2].display()))
        .args(extra);
    for (k, v) in env {
        cmd.env(k, v);
    }
    let o = cmd.output().unwrap();
    Run { status: o.status.code(), stderr: String::from_utf8_lossy(&o.stderr).into_owned(), outputs, _out: out }
}

impl Run {
    fn docs(&self) -> Docs {
        assert_eq!(self.status, Some(0), "scan failed: {}", self.stderr);
        let read = |p: &Path| -> Value { serde_json::from_slice(&std::fs::read(p).unwrap()).unwrap() };
        common::parity::assert_parity(self.outputs[0].parent().unwrap());
        Docs {
            cdx: read(&self.outputs[0]),
            spdx23: read(&self.outputs[1]),
            spdx3: read(&self.outputs[2]),
            stderr: self.stderr.clone(),
        }
    }

    fn refused(&self) -> &str {
        assert_eq!(self.status, Some(1), "expected a refusal: {}", self.stderr);
        for p in &self.outputs {
            assert!(!p.exists(), "a refused scan wrote {}", p.display());
        }
        &self.stderr
    }
}

/// Every CycloneDX component, nested ones included.
fn cdx_components(cdx: &Value) -> Vec<&Value> {
    let mut out = Vec::new();
    let mut stack: Vec<&Value> = cdx["components"].as_array().into_iter().flatten().collect();
    while let Some(c) = stack.pop() {
        out.push(c);
        stack.extend(c["components"].as_array().into_iter().flatten());
    }
    out
}

/// Sorted PURLs (qualifiers dropped) of the CycloneDX components named `name`.
fn named(cdx: &Value, name: &str) -> Vec<String> {
    let mut v: Vec<String> = cdx_components(cdx)
        .into_iter()
        .filter(|c| c["name"] == name)
        .filter_map(|c| c["purl"].as_str().map(|p| p.split('?').next().unwrap_or(p).to_string()))
        .collect();
    v.sort();
    v.dedup();
    v
}

/// C332 from CycloneDX, parsed; the extractors check the formats agree.
fn corpus_record(docs: &Docs) -> Value {
    assert_eq!(row_all_formats(docs, "C332").len(), 1, "C332 in every format");
    let v = docs.cdx["metadata"]["properties"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["name"] == "waybill:identity-corpus")
        .unwrap()["value"]
        .as_str()
        .unwrap();
    serde_json::from_str(v).unwrap()
}

// ---------------------------------------------------------------------
// US1: teach waybill a library with data alone
// ---------------------------------------------------------------------

/// SC-001: a library waybill's code has never named, identified from a
/// local entry alone, and the identification names that source.
#[test]
fn s1962_us1_a_new_library_from_data_alone() {
    let root = tree(&[("lib/libwaybill-fixture.so.4", lib(FIXTURE_BANNER))]);
    // Control: without the entry, nothing is identified.
    let before = run(root.path(), &[], &[]).docs();
    assert!(named(&before.cdx, "waybill-fixture-lib").is_empty());

    let src = source(&[fixture_entry()]);
    let docs = run(root.path(), &["--corpus-source", src.path().to_str().unwrap()], &[]).docs();
    assert_eq!(named(&docs.cdx, "waybill-fixture-lib"), ["pkg:generic/waybill-fixture-lib@4.5.6"]);

    // C332 records the source by digest, with what it added.
    let record = corpus_record(&docs);
    let digest = record["sources"][0]["digest"].as_str().unwrap().to_string();
    assert!(digest.len() == 12 && digest.bytes().all(|b| b.is_ascii_hexdigit()), "{digest}");
    assert_eq!(record["sources"][0]["added"], json!(["waybill-fixture-lib"]));
    assert_eq!(record["sources"][0]["overrides"], json!([]));
    assert!(!docs.cdx.to_string().contains(src.path().to_str().unwrap()), "a source path reached the document");

    // C333: CycloneDX natively, through the source's data tool component;
    // the SPDX formats by annotation. The extractors compare the three.
    let source = format!("local:{digest}");
    assert_eq!(row_all_formats(&docs, "C333"), [serde_json::to_string(&source).unwrap()].into_iter().collect());
    let c = cdx_components(&docs.cdx).into_iter().find(|c| c["name"] == "waybill-fixture-lib").unwrap();
    assert_eq!(c["evidence"]["identity"][0]["tools"], json!([format!("identity-source-{digest}")]));
    let tool = docs.cdx["metadata"]["tools"]["components"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["bom-ref"] == format!("identity-source-{digest}"))
        .unwrap();
    assert_eq!((tool["type"].as_str(), tool["version"].as_str()), (Some("data"), Some(source.as_str())));
    assert!(
        c["properties"].as_array().into_iter().flatten().all(|p| p["name"] != "waybill:identity-source"),
        "CycloneDX carries the source natively, not as a property"
    );

    // The environment variable is the flag's equal.
    let by_env = run(root.path(), &[], &[("WAYBILL_CORPUS_SOURCES", src.path().to_str().unwrap())]).docs();
    assert_eq!(named(&by_env.cdx, "waybill-fixture-lib"), ["pkg:generic/waybill-fixture-lib@4.5.6"]);
}

/// A new name for a library waybill knows: an override of zlib's entry adds
/// a name, and a pkg-config record under it beside a binary with zlib's
/// banner joins the banner as one library (spec 1645's merge).
#[test]
fn s1962_us1_a_new_name_joins_its_record() {
    let root = tree(&[
        ("lib/libwaybill-fixture-zlib.so.1", lib(ZLIB)),
        ("lib/pkgconfig/waybill-fixture-zlib.pc", b"Version: 1.3.1\n".to_vec()),
    ]);
    // Control: under the embedded names the record is another library.
    let before = run(root.path(), &[], &[]).docs();
    assert_eq!(named(&before.cdx, "zlib"), ["pkg:generic/zlib@1.3.1"]);
    assert_eq!(named(&before.cdx, "waybill-fixture-zlib"), ["pkg:generic/waybill-fixture-zlib@1.3.1"]);

    let src = source(&[zlib_with_alias()]);
    let docs = run(root.path(), &["--corpus-source", src.path().to_str().unwrap()], &[]).docs();
    assert_eq!(named(&docs.cdx, "zlib"), ["pkg:generic/zlib@1.3.1"]);
    assert!(named(&docs.cdx, "waybill-fixture-zlib").is_empty(), "{:?}", named(&docs.cdx, "waybill-fixture-zlib"));
    let record = corpus_record(&docs);
    assert_eq!(record["sources"][0]["overrides"], json!(["zlib"]));
    assert_eq!(record["sources"][0]["added"], json!([]));
}

/// FR-015: a source is checked before the scan reads anything. Each
/// refusal exits 1, writes no document, and names the source and the entry.
#[test]
fn s1962_us1_refusals_name_the_source_and_the_entry() {
    let root = tree(&[("lib/libwaybill-fixture.so.4", lib(FIXTURE_BANNER))]);
    let refuse = |entries: &[Value]| -> (String, String) {
        let src = source(entries);
        let r = run(root.path(), &["--corpus-source", src.path().to_str().unwrap()], &[]);
        (r.refused().to_string(), src.path().display().to_string())
    };

    // A sample that does not match its own banner.
    let mut own = fixture_entry();
    own["evidence"]["samples"] = json!([{"text": "WaybillFixtureLib 1.2.3", "version": "9.9.9"}]);
    let (err, dir) = refuse(&[own]);
    assert!(err.contains(&format!("--corpus-source {dir}")), "{err}");
    assert!(err.contains("entry \"waybill-fixture-lib\"") && err.contains("does not identify version \"9.9.9\""), "{err}");

    // A sample that another entry's banner matches.
    let mut other = fixture_entry();
    other["evidence"]["samples"] = json!([{"text": "OpenSSL 3.0.11 19 Sep 2023", "version": "3.0.11"}]);
    let (err, dir) = refuse(&[other]);
    assert!(err.contains(&format!("--corpus-source {dir}")) && err.contains("also identifies \"openssl\""), "{err}");

    // A prefix that begins another entry's.
    let mut overlap = fixture_entry();
    overlap["banner"]["prefix"] = json!("OpenSSL 9");
    let (err, _) = refuse(&[overlap]);
    assert!(err.contains("overlaps entry \"openssl\""), "{err}");

    // A slug twice in one source.
    let (err, _) = refuse(&[fixture_entry(), fixture_entry()]);
    assert!(err.contains("entry \"waybill-fixture-lib\" appears twice"), "{err}");

    // A field the format does not have.
    let mut unknown = fixture_entry();
    unknown["banner"]["priority"] = json!(1);
    let (err, dir) = refuse(&[unknown]);
    assert!(err.contains(&format!("--corpus-source {dir}: waybill-fixture-lib.json")) && err.contains("unknown field"), "{err}");

    // A directory that is not a source.
    let empty = tempfile::tempdir().unwrap();
    let r = run(root.path(), &["--corpus-source", empty.path().to_str().unwrap()], &[]);
    assert!(r.refused().contains("index.json: missing"), "{}", r.stderr);
}

// ---------------------------------------------------------------------
// A corpus repository served by a mock (research R6, R7)
// ---------------------------------------------------------------------

const REPO: &str = "kusari-sandbox/waybill-fingerprints";

/// A gzipped tar of a corpus repository at one commit: `libraries/` with
/// `entries` and their index, and a README outside it.
fn corpus_archive(entries: &[Value], format_version: u32) -> Vec<u8> {
    let mut tar = tar::Builder::new(Vec::new());
    let mut add = |path: &str, bytes: &[u8]| {
        let mut h = tar::Header::new_gnu();
        h.set_size(bytes.len() as u64);
        h.set_mode(0o644);
        h.set_cksum();
        tar.append_data(&mut h, path, bytes).unwrap();
    };
    add("waybill-fingerprints-fixture/README.md", b"waybill-fixture");
    let index: Vec<Value> = entries
        .iter()
        .map(|e| json!({"slug": e["slug"], "path": format!("{}.json", e["slug"].as_str().unwrap())}))
        .collect();
    add(
        "waybill-fingerprints-fixture/libraries/index.json",
        json!({"version": format_version, "entries": index}).to_string().as_bytes(),
    );
    for e in entries {
        add(
            &format!("waybill-fingerprints-fixture/libraries/{}.json", e["slug"].as_str().unwrap()),
            e.to_string().as_bytes(),
        );
    }
    // Spec 1967: every corpus commit waybill accepts has CPE data.
    add("waybill-fingerprints-fixture/cpe/index.json", json!({"version": 1, "entries": []}).to_string().as_bytes());
    let raw = tar.into_inner().unwrap();
    let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    std::io::Write::write_all(&mut gz, &raw).unwrap();
    gz.finish().unwrap()
}

/// A mock of the corpus repository: the commits API and the archives.
struct Server {
    rt: tokio::runtime::Runtime,
    server: wiremock::MockServer,
}

impl Server {
    fn start() -> Server {
        let rt = tokio::runtime::Runtime::new().unwrap();
        let server = rt.block_on(wiremock::MockServer::start());
        Server { rt, server }
    }

    fn url(&self) -> String {
        self.server.uri()
    }

    /// `rev` (a branch, or a SHA prefix) resolves to `sha`, dated `date`.
    fn commit(&self, rev: &str, sha: &str, date: &str) {
        use wiremock::matchers::{method, path};
        self.rt.block_on(
            wiremock::Mock::given(method("GET"))
                .and(path(format!("/repos/{REPO}/commits/{rev}")))
                .respond_with(wiremock::ResponseTemplate::new(200).set_body_json(json!({
                    "sha": sha, "commit": {"committer": {"date": date}}
                })))
                .mount(&self.server),
        );
    }

    /// The commits API's answer to a SHA it does not have.
    fn unknown(&self, rev: &str) {
        use wiremock::matchers::{method, path};
        self.rt.block_on(
            wiremock::Mock::given(method("GET"))
                .and(path(format!("/repos/{REPO}/commits/{rev}")))
                .respond_with(wiremock::ResponseTemplate::new(422))
                .mount(&self.server),
        );
    }

    /// Commit `sha`'s archive, served at most `times` times.
    fn archive(&self, sha: &str, body: Vec<u8>, times: u64) {
        use wiremock::matchers::{method, path};
        self.rt.block_on(
            wiremock::Mock::given(method("GET"))
                .and(path(format!("/{REPO}/archive/{sha}.tar.gz")))
                .respond_with(wiremock::ResponseTemplate::new(200).set_body_bytes(body))
                .expect(..=times)
                .mount(&self.server),
        );
    }

    fn verify(&self) {
        self.rt.block_on(self.server.verify());
    }
}

/// `waybill [--offline] corpus <args>` with `env`.
fn corpus(args: &[&str], env: &[(&str, &str)], offline: bool) -> std::process::Output {
    let home = tempfile::tempdir().unwrap();
    let mut cmd = Command::new(common::bin());
    isolate(&mut cmd, home.path());
    if offline {
        cmd.arg("--offline");
    }
    cmd.arg("corpus").args(args);
    for (k, v) in env {
        cmd.env(k, v);
    }
    cmd.output().unwrap()
}

/// The embedded snapshot's commit, from the file the build embeds.
fn embedded_commit() -> String {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../waybill-scan/src/binary/identity/snapshot/snapshot.json");
    let v: Value = serde_json::from_slice(&std::fs::read(p).unwrap()).unwrap();
    v["commit"].as_str().unwrap().to_string()
}

// ---------------------------------------------------------------------
// US3: a document says which data produced it
// ---------------------------------------------------------------------

/// FR-012: C332 and CycloneDX's `data` component in every document, and
/// none of it under the placeholder switch (research R11).
#[test]
fn s1962_us3_every_document_records_the_corpus_it_used() {
    let root = tree(&[("lib/libwaybill-fixture-z.so.1", lib(ZLIB))]);
    let docs = run(root.path(), &[], &[]).docs();
    let record = corpus_record(&docs);
    assert_eq!(record["commit"], json!(embedded_commit()));
    assert_eq!(record["origin"], "embedded");
    assert!(record.get("sources").is_none() && record.get("skipped").is_none(), "{record}");
    let data: Vec<&Value> = docs.cdx["metadata"]["tools"]["components"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|t| t["type"] == "data")
        .collect();
    assert_eq!(data.len(), 1, "{data:?}");
    assert_eq!((data[0]["name"].as_str(), data[0]["version"].as_str()), (Some("waybill-fingerprints"), Some(embedded_commit().as_str())));
    assert_eq!(docs.cdx["metadata"]["tools"]["components"][0]["name"], "waybill", "waybill's own entry stays first");

    // Under the switch: nothing of it, in any format (a debug build).
    let quiet = run(root.path(), &[], &[("WAYBILL_PLACEHOLDER_VERSION", "1")]).docs();
    assert!(row_all_formats(&quiet, "C332").is_empty());
    for doc in [&quiet.cdx, &quiet.spdx23, &quiet.spdx3] {
        assert!(!doc.to_string().contains("waybill:identity-corpus") && !doc.to_string().contains("waybill-fingerprints"));
    }
    // The identifications are the same either way.
    assert_eq!(named(&docs.cdx, "zlib"), named(&quiet.cdx, "zlib"));
}

/// FR-010, SC-003: `--corpus-rev` scans with that commit's entries,
/// fetching it once; the document names it, and repeating the scan,
/// offline, gives the same identifications.
#[test]
fn s1962_us3_corpus_rev_reproduces_a_scan() {
    let server = Server::start();
    let sha = "2".repeat(40);
    server.commit("2222", &sha, "2026-11-01T00:00:00Z");
    server.archive(&sha, corpus_archive(&[fixture_entry()], 1), 1);
    let cache = tempfile::tempdir().unwrap();
    let cache_dir = cache.path().to_str().unwrap();
    let url = server.url();
    let env = [("WAYBILL_IDENTITY_CACHE_DIR", cache_dir), ("WAYBILL_IDENTITY_CORPUS_URL", url.as_str())];
    let root = tree(&[("lib/libwaybill-fixture.so.4", lib(FIXTURE_BANNER))]);

    let first = run_scan(root.path(), &["--corpus-rev", "2222"], &env, false).docs();
    assert_eq!(named(&first.cdx, "waybill-fixture-lib"), ["pkg:generic/waybill-fixture-lib@4.5.6"]);
    let record = corpus_record(&first);
    assert_eq!(record, json!({"commit": sha, "date": "2026-11-01T00:00:00Z", "origin": "rev"}));

    // Repeated offline, from the cache: the same identifications.
    let again = run_scan(root.path(), &["--corpus-rev", &sha], &env, true).docs();
    assert_eq!(cdx_components(&again.cdx).len(), cdx_components(&first.cdx).len());
    assert_eq!(named(&again.cdx, "waybill-fixture-lib"), ["pkg:generic/waybill-fixture-lib@4.5.6"]);
    assert_eq!(corpus_record(&again), record);
    // `--corpus-rev` never changes what `update` took.
    assert!(!cache.path().join("current.json").exists());
    // Without it, the embedded data: the fixture library is unknown.
    let plain = run_scan(root.path(), &[], &env, true).docs();
    assert!(named(&plain.cdx, "waybill-fixture-lib").is_empty());
    server.verify();
}

/// FR-010: what `--corpus-rev` refuses, before anything is read.
#[test]
fn s1962_us3_corpus_rev_refusals() {
    let server = Server::start();
    server.unknown("abcdef");
    let cache = tempfile::tempdir().unwrap();
    let url = server.url();
    let env = [("WAYBILL_IDENTITY_CACHE_DIR", cache.path().to_str().unwrap()), ("WAYBILL_IDENTITY_CORPUS_URL", url.as_str())];
    let root = tree(&[("lib/libwaybill-fixture.so.4", lib(FIXTURE_BANNER))]);

    let offline = run_scan(root.path(), &["--corpus-rev", "abcdef"], &env, true);
    let err = offline.refused();
    assert!(err.contains("--corpus-rev abcdef") && err.contains("waybill corpus update --rev abcdef"), "{err}");

    let unknown = run_scan(root.path(), &["--corpus-rev", "abcdef"], &env, false);
    assert!(unknown.refused().contains("the identity corpus has no commit \"abcdef\""), "{}", unknown.stderr);

    let not_a_commit = run_scan(root.path(), &["--corpus-rev", "main"], &env, false);
    assert!(not_a_commit.refused().contains("not a commit"), "{}", not_a_commit.stderr);
}

// ---------------------------------------------------------------------
// US4: taking newer data on purpose
// ---------------------------------------------------------------------

/// FR-008, FR-009: `update` takes the newest commit and scans use it;
/// a second `update` finds it current; `status` reports it.
#[test]
fn s1962_us4_update_status_and_the_scan_that_follows() {
    let server = Server::start();
    let sha = "3".repeat(40);
    server.commit("main", &sha, "2026-12-01T00:00:00Z");
    server.archive(&sha, corpus_archive(&[fixture_entry()], 1), 1);
    let cache = tempfile::tempdir().unwrap();
    let url = server.url();
    let env = [("WAYBILL_IDENTITY_CACHE_DIR", cache.path().to_str().unwrap()), ("WAYBILL_IDENTITY_CORPUS_URL", url.as_str())];

    let before = corpus(&["status", "--json"], &env, true);
    let before: Value = serde_json::from_slice(&before.stdout).unwrap();
    assert_eq!((before["origin"].as_str(), before["commit"].as_str()), (Some("embedded"), Some(embedded_commit().as_str())));

    let up = corpus(&["update"], &env, false);
    let out = String::from_utf8_lossy(&up.stdout);
    assert!(up.status.success(), "{}", String::from_utf8_lossy(&up.stderr));
    let old = embedded_commit();
    assert_eq!(out.trim(), format!("identity corpus: {} → {} (2026-12-01T00:00:00Z)", &old[..old.len().min(12)], &sha[..12]));

    let after: Value = serde_json::from_slice(&corpus(&["status", "--json"], &env, true).stdout).unwrap();
    assert_eq!((after["origin"].as_str(), after["commit"].as_str()), (Some("cache"), Some(sha.as_str())));
    assert_eq!(after["cache_dir"], json!(cache.path().to_str().unwrap()));

    // A scan now uses it, offline.
    let root = tree(&[("lib/libwaybill-fixture.so.4", lib(FIXTURE_BANNER))]);
    let docs = run(root.path(), &[], &env).docs();
    assert_eq!(named(&docs.cdx, "waybill-fixture-lib"), ["pkg:generic/waybill-fixture-lib@4.5.6"]);
    assert_eq!(corpus_record(&docs)["origin"], "cache");

    // Again: current, and nothing written.
    let current = std::fs::read(cache.path().join("current.json")).unwrap();
    let again = corpus(&["update"], &env, false);
    assert_eq!(String::from_utf8_lossy(&again.stdout).trim(), format!("identity corpus: {} is current (2026-12-01T00:00:00Z)", &sha[..12]));
    assert_eq!(std::fs::read(cache.path().join("current.json")).unwrap(), current);
    server.verify();
}

/// FR-008: every refusal leaves the data in use unchanged.
#[test]
fn s1962_us4_update_refusals_change_nothing() {
    let server = Server::start();
    let newer = "4".repeat(40);
    server.commit("main", &newer, "2026-12-02T00:00:00Z");
    server.archive(&newer, corpus_archive(&[fixture_entry()], 2), 1);
    server.unknown("abcdef");
    let cache = tempfile::tempdir().unwrap();
    let url = server.url();
    let env = [("WAYBILL_IDENTITY_CACHE_DIR", cache.path().to_str().unwrap()), ("WAYBILL_IDENTITY_CORPUS_URL", url.as_str())];
    let refused = |args: &[&str], offline: bool, needle: &str| {
        let o = corpus(args, &env, offline);
        let err = String::from_utf8_lossy(&o.stderr);
        assert_eq!(o.status.code(), Some(1), "{err}");
        assert!(err.contains(needle), "{needle:?} not in {err}");
        assert!(!cache.path().join("current.json").exists(), "a refused update wrote current.json");
    };
    refused(&["update"], true, "--offline forbids it");
    refused(&["update"], false, "format version 2; this waybill reads version 1");
    refused(&["update", "--rev", "abcdef"], false, "has no commit \"abcdef\"");
    // The network down: nothing listens there.
    let o = corpus(&["update"], &[("WAYBILL_IDENTITY_CACHE_DIR", cache.path().to_str().unwrap()), ("WAYBILL_IDENTITY_CORPUS_URL", "http://127.0.0.1:9")], false);
    assert_eq!(o.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&o.stderr).contains("fetching the identity corpus failed"));
    assert!(!cache.path().join("current.json").exists());
}

// ---------------------------------------------------------------------
// US5: private and local sources
// ---------------------------------------------------------------------

/// A fixture entry with its own slug, prefix and sample version.
fn entry(slug: &str, prefix: &str, sample: &str) -> Value {
    json!({
        "slug": slug,
        "names": [slug],
        "banner": {"prefix": prefix, "grammar": "dotted-triple", "boundary": "nul-only"},
        "evidence": {
            "provenance": ["spec 1962 test fixture"],
            "samples": [{"text": format!("{prefix}{sample}"), "version": sample}],
        },
    })
}

/// FR-016: sources layer in order; the later one wins a shared slug, and
/// C332 says which added and which overrode, by digest.
#[test]
fn s1962_us5_sources_layer_in_order() {
    let root = tree(&[("lib/libwaybill-fixture.so.7", lib(b"WaybillFixtureLibrary 7.8.9\0"))]);
    let a = source(&[entry("waybill-fixture-lib", "WaybillFixtureLib ", "1.2.3")]);
    let b = source(&[entry("waybill-fixture-lib", "WaybillFixtureLibrary ", "1.2.3")]);
    let (a_path, b_path) = (a.path().to_str().unwrap(), b.path().to_str().unwrap());

    let docs = run(root.path(), &["--corpus-source", a_path, "--corpus-source", b_path], &[]).docs();
    assert_eq!(named(&docs.cdx, "waybill-fixture-lib"), ["pkg:generic/waybill-fixture-lib@7.8.9"]);
    let sources = corpus_record(&docs)["sources"].clone();
    assert_eq!(sources.as_array().unwrap().len(), 2);
    assert_eq!((&sources[0]["added"], &sources[0]["overrides"]), (&json!(["waybill-fixture-lib"]), &json!([])));
    assert_eq!((&sources[1]["added"], &sources[1]["overrides"]), (&json!([]), &json!(["waybill-fixture-lib"])));
    let b_digest = sources[1]["digest"].as_str().unwrap();
    assert_eq!(row_all_formats(&docs, "C333"), [format!("\"local:{b_digest}\"")].into_iter().collect(), "the winning source");

    // Reversed, A wins, and its prefix does not match this banner.
    let reversed = run(root.path(), &["--corpus-source", b_path, "--corpus-source", a_path], &[]).docs();
    assert!(named(&reversed.cdx, "waybill-fixture-lib").is_empty());
}

/// FR-016: a source may override a library waybill ships, and the
/// identification follows the override and names its source.
#[test]
fn s1962_us5_overriding_a_built_in() {
    // Behind a space: the embedded zlib entry (leading space) identifies
    // `a`; the override (NUL only, no leading space) does not.
    let root = tree(&[
        ("lib/libwaybill-fixture-a.so.1", lib(b" deflate 1.3.1 Copyright 1995-2024 Jean-loup Gailly and Mark Adler \0")),
        ("lib/libwaybill-fixture-b.so.1", lib(b"deflate 1.2.13 Copyright 1995-2022 Jean-loup Gailly and Mark Adler \0")),
    ]);
    let before = run(root.path(), &[], &[]).docs();
    assert_eq!(named(&before.cdx, "zlib"), ["pkg:generic/zlib@1.2.13", "pkg:generic/zlib@1.3.1"]);

    let narrow = json!({
        "slug": "zlib",
        "names": ["zlib"],
        "banner": {"prefix": "deflate ", "grammar": "zlib", "boundary": "nul-only"},
        "evidence": {
            "provenance": ["spec 1962 test fixture"],
            "samples": [{"text": "deflate 1.2.13 Copyright 1995-2022", "version": "1.2.13"}],
        },
    });
    let src = source(&[narrow]);
    let docs = run(root.path(), &["--corpus-source", src.path().to_str().unwrap()], &[]).docs();
    assert_eq!(named(&docs.cdx, "zlib"), ["pkg:generic/zlib@1.2.13"]);
    let digest = corpus_record(&docs)["sources"][0]["digest"].as_str().unwrap().to_string();
    assert_eq!(corpus_record(&docs)["sources"][0]["overrides"], json!(["zlib"]));
    assert_eq!(row_all_formats(&docs, "C333"), [format!("\"local:{digest}\"")].into_iter().collect());
}

/// FR-015, FR-018: refusals across sources, and an entry this waybill
/// cannot use skipped while the rest of its source is used.
#[test]
fn s1962_us5_refusals_and_skipped_entries() {
    let root = tree(&[("lib/libwaybill-fixture.so.4", lib(FIXTURE_BANNER))]);

    // A prefix overlap across two sources names the later one's entry.
    let first = source(&[entry("waybill-fixture-a", "WaybillFixtureA ", "1.2.3")]);
    let second = source(&[entry("waybill-fixture-b", "WaybillFixtureA 9", "1.2.3")]);
    let r = run(root.path(), &["--corpus-source", first.path().to_str().unwrap(), "--corpus-source", second.path().to_str().unwrap()], &[]);
    let err = r.refused();
    assert!(err.contains(&format!("--corpus-source {}", second.path().display())), "{err}");
    assert!(err.contains("entry \"waybill-fixture-b\"") && err.contains("overlaps entry \"waybill-fixture-a\""), "{err}");

    // A file that is not JSON, named with its source.
    let broken = tempfile::tempdir().unwrap();
    std::fs::write(broken.path().join("index.json"), b"{\"version\": 1, \"entries\": [{\"slug\": \"x\", \"path\": \"x.json\"}]}").unwrap();
    std::fs::write(broken.path().join("x.json"), b"{not json").unwrap();
    let r = run(root.path(), &["--corpus-source", broken.path().to_str().unwrap()], &[]);
    assert!(r.refused().contains(&format!("--corpus-source {}: x.json", broken.path().display())), "{}", r.stderr);

    // A format version this waybill cannot read.
    let newer = tempfile::tempdir().unwrap();
    std::fs::write(newer.path().join("index.json"), b"{\"version\": 2, \"entries\": []}").unwrap();
    let r = run(root.path(), &["--corpus-source", newer.path().to_str().unwrap()], &[]);
    assert!(r.refused().contains("format version 2; this waybill reads version 1"), "{}", r.stderr);

    // An unknown grammar: that entry is skipped and recorded; the source's
    // other entry still identifies.
    let mut next = entry("waybill-fixture-next", "WaybillFixtureNext ", "1.2.3");
    next["banner"]["grammar"] = json!("waybill-fixture-grammar");
    let mixed = source(&[fixture_entry(), next]);
    let docs = run(root.path(), &["--corpus-source", mixed.path().to_str().unwrap()], &[]).docs();
    assert_eq!(named(&docs.cdx, "waybill-fixture-lib"), ["pkg:generic/waybill-fixture-lib@4.5.6"]);
    let record = corpus_record(&docs);
    let digest = record["sources"][0]["digest"].as_str().unwrap();
    assert_eq!(record["skipped"], json!([{"slug": "waybill-fixture-next", "source": digest, "reason": "unknown-grammar"}]));
    assert_eq!(record["sources"][0]["added"], json!(["waybill-fixture-lib"]));
}

/// An archive member's scan uses its parent's catalog.
#[test]
fn s1962_us5_archive_members_share_the_catalog() {
    let mut tar = tar::Builder::new(Vec::new());
    let body = lib(FIXTURE_BANNER);
    let mut h = tar::Header::new_gnu();
    h.set_size(body.len() as u64);
    h.set_mode(0o755);
    h.set_cksum();
    tar.append_data(&mut h, "lib/libwaybill-fixture.so.4", body.as_slice()).unwrap();
    let root = tree(&[("bundle/waybill-fixture.tar", tar.into_inner().unwrap())]);
    let src = source(&[fixture_entry()]);
    let docs = run(root.path(), &["--corpus-source", src.path().to_str().unwrap()], &[]).docs();
    let found: Vec<&Value> = cdx_components(&docs.cdx).into_iter().filter(|c| c["name"] == "waybill-fixture-lib").collect();
    assert_eq!(found.len(), 1, "{}", docs.cdx);
    let paths = found[0].to_string();
    assert!(paths.contains("waybill-fixture.tar!/lib/libwaybill-fixture.so.4"), "identified inside the archive: {paths}");
    assert!(row_all_formats(&docs, "C333").len() == 1);
}

/// FR-019: an unusable cache falls back to the embedded snapshot, with a
/// WARN and `origin: embedded`.
#[test]
fn s1962_us4_an_unusable_cache_falls_back() {
    let cache = tempfile::tempdir().unwrap();
    std::fs::write(cache.path().join("current.json"), b"{").unwrap();
    let root = tree(&[("lib/libwaybill-fixture-z.so.1", lib(ZLIB))]);
    let env = [("WAYBILL_IDENTITY_CACHE_DIR", cache.path().to_str().unwrap())];
    let r = run(root.path(), &[], &env);
    let docs = r.docs();
    assert_eq!(corpus_record(&docs)["origin"], "embedded");
    assert!(docs.stderr.contains("identity corpus cache at") && docs.stderr.contains("is unusable"), "{}", docs.stderr);
    assert_eq!(named(&docs.cdx, "zlib"), ["pkg:generic/zlib@1.3.1"]);

    // A current.json naming a commit that is not cached: the same.
    std::fs::write(
        cache.path().join("current.json"),
        json!({"commit": "5".repeat(40), "date": null, "fetched_at": "2026-12-15T00:00:00Z"}).to_string(),
    )
    .unwrap();
    let docs = run(root.path(), &[], &env).docs();
    assert_eq!(corpus_record(&docs)["origin"], "embedded");
    assert!(docs.stderr.contains("is unusable"), "{}", docs.stderr);
    // `status` reports the fallback too.
    let status: Value = serde_json::from_slice(&corpus(&["status", "--json"], &env, true).stdout).unwrap();
    assert_eq!(status["origin"], "embedded");
}

/// SC-004: with every network path refused, a scan that is not
/// `--offline` succeeds with the embedded data; no scan fetches the corpus
/// by itself.
#[test]
fn s1962_us4_a_scan_needs_no_network() {
    const REFUSED_PROXY: &str = "http://127.0.0.1:9";
    let root = tree(&[("lib/libwaybill-fixture-z.so.1", lib(ZLIB))]);
    let mut env: Vec<(&str, &str)> =
        ["HTTPS_PROXY", "HTTP_PROXY", "ALL_PROXY", "https_proxy", "http_proxy", "all_proxy"].iter().map(|k| (*k, REFUSED_PROXY)).collect();
    // Even a corpus URL that refuses: a scan never asks it.
    env.push(("WAYBILL_IDENTITY_CORPUS_URL", REFUSED_PROXY));
    let docs = run_scan(root.path(), &["--no-deps-dev", "--no-clearly-defined", "--no-go-proxy-fetch"], &env, false).docs();
    assert_eq!(corpus_record(&docs)["origin"], "embedded");
    assert_eq!(named(&docs.cdx, "zlib"), ["pkg:generic/zlib@1.3.1"]);
}

/// FR-020: one INFO note when the data in use is older than the
/// threshold; `0` turns it off; data with no date never notes.
#[test]
fn s1962_us4_the_staleness_note() {
    let server = Server::start();
    let old = "6".repeat(40);
    server.commit("main", &old, "2020-01-01T00:00:00Z");
    server.archive(&old, corpus_archive(&[fixture_entry()], 1), 1);
    let cache = tempfile::tempdir().unwrap();
    let url = server.url();
    let env = [("WAYBILL_IDENTITY_CACHE_DIR", cache.path().to_str().unwrap()), ("WAYBILL_IDENTITY_CORPUS_URL", url.as_str())];
    assert!(corpus(&["update"], &env, false).status.success());
    let root = tree(&[("lib/libwaybill-fixture.so.4", lib(FIXTURE_BANNER))]);
    let note = format!("identity corpus {} is ", &old[..12]);

    let default = [env[0], env[1], ("WAYBILL_CORPUS_STALE_DAYS", "90")];
    let noted = run(root.path(), &[], &default).docs();
    assert_eq!(noted.stderr.matches(&note).count(), 1, "{}", noted.stderr);
    assert!(noted.stderr.contains("days old; `waybill corpus update` fetches newer data"), "{}", noted.stderr);

    let off = [env[0], env[1], ("WAYBILL_CORPUS_STALE_DAYS", "0")];
    assert!(!run(root.path(), &[], &off).docs().stderr.contains(&note));
    let wide = [env[0], env[1], ("WAYBILL_CORPUS_STALE_DAYS", "100000")];
    assert!(!run(root.path(), &[], &wide).docs().stderr.contains(&note));
}

// ---------------------------------------------------------------------
// US6: the corpus repository's format
// ---------------------------------------------------------------------

fn schema(name: &str) -> jsonschema::Validator {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/schemas").join(name);
    let v: Value = serde_json::from_slice(&std::fs::read(p).unwrap()).unwrap();
    jsonschema::options().build(&v).unwrap()
}

fn errors(v: &jsonschema::Validator, doc: &Value) -> Vec<String> {
    v.iter_errors(doc).map(|e| format!("{}: {e}", e.instance_path())).collect()
}

/// FR-014: the embedded snapshot's index and every entry it lists are valid
/// against the corpus repository's schemas; each control fails.
#[test]
fn s1962_us6_the_snapshot_is_valid_against_the_schemas() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../waybill-scan/src/binary/identity/snapshot/libraries");
    let (entry_schema, index_schema) = (schema("library-entry.v1.json"), schema("library-index.v1.json"));
    let index: Value = serde_json::from_slice(&std::fs::read(dir.join("index.json")).unwrap()).unwrap();
    assert_eq!(errors(&index_schema, &index), Vec::<String>::new());
    let listed = index["entries"].as_array().unwrap();
    assert_eq!(listed.len(), 18);
    let on_disk = std::fs::read_dir(&dir).unwrap().filter(|e| e.as_ref().unwrap().file_name() != "index.json").count();
    assert_eq!(on_disk, listed.len(), "the index lists every entry file");
    for item in listed {
        let e: Value = serde_json::from_slice(&std::fs::read(dir.join(item["path"].as_str().unwrap())).unwrap()).unwrap();
        assert_eq!(errors(&entry_schema, &e), Vec::<String>::new(), "{}", item["path"]);
        assert_eq!(e["slug"], item["slug"]);
    }

    // Controls: each change must be refused.
    let zlib: Value = serde_json::from_slice(&std::fs::read(dir.join("zlib.json")).unwrap()).unwrap();
    let liblzma: Value = serde_json::from_slice(&std::fs::read(dir.join("liblzma.json")).unwrap()).unwrap();
    let mut extra = zlib.clone();
    extra["priority"] = json!(1);
    let mut both = zlib.clone();
    both["anchor"] = liblzma["anchor"].clone();
    let mut no_samples = zlib.clone();
    no_samples["evidence"]["samples"] = json!([]);
    let mut symbols_and_text = liblzma.clone();
    symbols_and_text["anchor"]["text"] = json!("lzma");
    let mut bad_boundary = zlib.clone();
    bad_boundary["banner"]["boundary"] = json!("whole-string");
    for (what, doc) in [("an extra field", extra), ("banner and anchor", both), ("no samples", no_samples), ("symbols and text", symbols_and_text), ("an unknown boundary", bad_boundary)] {
        assert!(!errors(&entry_schema, &doc).is_empty(), "{what} was accepted");
    }
    let mut newer = index.clone();
    newer["version"] = json!(2);
    assert!(!errors(&index_schema, &newer).is_empty(), "a newer index format was accepted");
}

/// The embedded snapshot's date is real; with `.cargo/config.toml`'s
/// `WAYBILL_CORPUS_STALE_DAYS=0`, a test's scans never log the staleness
/// note, however old the pin gets.
#[test]
fn s1962_tests_never_log_the_staleness_note() {
    assert_eq!(std::env::var("WAYBILL_CORPUS_STALE_DAYS").as_deref(), Ok("0"), "set by .cargo/config.toml [env]");
}

/// Principle VII: a test never reads the developer's own identity cache.
/// `.cargo/config.toml`'s `[env]` points `WAYBILL_IDENTITY_CACHE_DIR` into the
/// workspace for everything cargo runs; a child that inherits the test's
/// environment and has a fully usable cache in its `HOME` still reports
/// the embedded snapshot.
#[test]
fn s1962_tests_never_read_the_user_cache() {
    let home = tempfile::tempdir().unwrap();
    let user = home.path().join(".cache/waybill/identity");
    let sha = "7".repeat(40);
    std::fs::create_dir_all(user.join(&sha).join("libraries")).unwrap();
    std::fs::write(user.join(&sha).join("meta.json"), json!({"commit": sha, "date": null}).to_string()).unwrap();
    std::fs::write(user.join("current.json"), json!({"commit": sha, "date": null, "fetched_at": "2026-12-15T00:00:00Z"}).to_string())
        .unwrap();
    let cfg = std::env::var_os("WAYBILL_IDENTITY_CACHE_DIR").expect("set by .cargo/config.toml [env]");
    assert!(Path::new(&cfg).ends_with("target/identity-cache"), "{cfg:?}");
    // The child inherits the test's environment, as most suites' children do.
    let out = Command::new(common::bin())
        .env("HOME", home.path())
        .env_remove("XDG_CACHE_HOME")
        .args(["--offline", "corpus", "status", "--json"])
        .output()
        .unwrap();
    let status: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(status["origin"], "embedded", "{status}");
    assert_eq!(status["cache_dir"], json!(cfg.to_str().unwrap()));
}

// ---------------------------------------------------------------------
// Spec 1965 (US3): symbol sets come from the corpus, as banners do
// ---------------------------------------------------------------------

/// A `symbols/<slug>.json` document with one curated set.
fn symbol_doc(slug: &str, names: &[&str], defined: &[&str], min_share: f64) -> Value {
    json!({"slug": slug, "names": names, "symbols": [{
        "file": "libwaybill-fixture", "defined": defined, "min_share": min_share, "builds": [],
        "curated": {"record": "spec 1965 test fixture", "waybill_file": "n/a", "waybill_file_sha256": "0".repeat(64), "required": 1}}]})
}

/// A local source holding only symbol sets: an empty `index.json` and a
/// `symbols/` subdirectory.
fn symbols_source(docs: &[Value]) -> tempfile::TempDir {
    let dir = source(&[]);
    let sym = dir.path().join("symbols");
    std::fs::create_dir(&sym).unwrap();
    let index: Vec<Value> =
        docs.iter().map(|d| json!({"slug": d["slug"], "path": format!("{}.json", d["slug"].as_str().unwrap())})).collect();
    std::fs::write(sym.join("index.json"), json!({"version": 1, "entries": index}).to_string()).unwrap();
    for d in docs {
        std::fs::write(sym.join(format!("{}.json", d["slug"].as_str().unwrap())), d.to_string()).unwrap();
    }
    dir
}

/// A library defining `symbols` in `.dynsym`, with no banner.
fn defining(symbols: &[&str]) -> Vec<u8> {
    elf_shared_lib_with_dynsym(b"\0waybill-fixture\0", symbols, &[])
}

/// A corpus archive with `libraries/`, `symbols/` when given, and an empty
/// `cpe/` (spec 1967: every corpus commit waybill accepts has CPE data).
fn corpus_archive_symbols(entries: &[Value], symbols: Option<&[Value]>) -> Vec<u8> {
    corpus_archive_full(entries, symbols, Some(&[]))
}

/// A corpus archive with `libraries/`, and `symbols/` and `cpe/` when given.
fn corpus_archive_full(entries: &[Value], symbols: Option<&[Value]>, cpe: Option<&[Value]>) -> Vec<u8> {
    let mut tar = tar::Builder::new(Vec::new());
    let mut add = |path: &str, bytes: &[u8]| {
        let mut h = tar::Header::new_gnu();
        h.set_size(bytes.len() as u64);
        h.set_mode(0o644);
        h.set_cksum();
        tar.append_data(&mut h, path, bytes).unwrap();
    };
    for (dir, docs) in [("libraries", Some(entries)), ("symbols", symbols), ("cpe", cpe)] {
        let Some(docs) = docs else { continue };
        let index: Vec<Value> =
            docs.iter().map(|e| json!({"slug": e["slug"], "path": format!("{}.json", e["slug"].as_str().unwrap())})).collect();
        add(&format!("waybill-fingerprints-fixture/{dir}/index.json"), json!({"version": 1, "entries": index}).to_string().as_bytes());
        for e in docs {
            add(&format!("waybill-fingerprints-fixture/{dir}/{}.json", e["slug"].as_str().unwrap()), e.to_string().as_bytes());
        }
    }
    let raw = tar.into_inner().unwrap();
    let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    std::io::Write::write_all(&mut gz, &raw).unwrap();
    gz.finish().unwrap()
}

const WF: [&str; 4] = ["wf_sym_a", "wf_sym_b", "wf_sym_c", "wf_sym_d"];

/// A local source's set identifies a new library, recorded in C332's
/// `added` and, on the component, C333.
#[test]
fn s1965_us3_a_local_source_adds_a_set() {
    let root = tree(&[("lib/libwaybill-fixture-sym.so.1", defining(&WF))]);
    let src = symbols_source(&[symbol_doc("waybill-fixture-symlib", &["waybill-fixture-symlib"], &WF, 0.75)]);
    let docs = run(root.path(), &["--corpus-source", src.path().to_str().unwrap()], &[]).docs();
    assert_eq!(named(&docs.cdx, "waybill-fixture-symlib"), ["pkg:generic/waybill-fixture-symlib"], "{}", docs.stderr);
    let sources = corpus_record(&docs)["sources"].clone();
    assert_eq!(sources[0]["added"], json!(["waybill-fixture-symlib"]));
    let digest = sources[0]["digest"].as_str().unwrap();
    assert_eq!(row_all_formats(&docs, "C333"), [format!("\"local:{digest}\"")].into_iter().collect());
    // Without the source the library is unknown (the control).
    let plain = run(root.path(), &[], &[]).docs();
    assert!(named(&plain.cdx, "waybill-fixture-symlib").is_empty());
}

/// A local source's set for a library the corpus has replaces the corpus's
/// set, and is recorded as an override.
#[test]
fn s1965_us3_a_local_source_overrides_a_set() {
    let root = tree(&[("lib/libwaybill-fixture-z.so.1", defining(&WF))]);
    let src = symbols_source(&[symbol_doc("zlib", &[], &WF, 1.0)]);
    let docs = run(root.path(), &["--corpus-source", src.path().to_str().unwrap()], &[]).docs();
    assert_eq!(named(&docs.cdx, "zlib"), ["pkg:generic/zlib"], "{}", docs.stderr);
    assert_eq!(corpus_record(&docs)["sources"][0]["overrides"], json!(["zlib"]));
}

/// FR-004: a local set sharing a symbol with another library's set is
/// refused before anything is read, naming both and the symbol.
#[test]
fn s1965_us3_an_overlapping_local_set_is_refused() {
    let root = tree(&[("lib/libwaybill-fixture.so.1", defining(&WF))]);
    let src = symbols_source(&[symbol_doc("waybill-fixture-symlib", &[], &["deflate", "wf_sym_a"], 0.5)]);
    let r = run(root.path(), &["--corpus-source", src.path().to_str().unwrap()], &[]);
    let err = r.refused();
    assert!(err.contains("\"waybill-fixture-symlib\"") && err.contains("\"zlib\"") && err.contains("\"deflate\""), "{err}");
}

/// A corpus commit with no `symbols/` gives no fingerprint identification;
/// the document names that commit.
#[test]
fn s1965_us3_corpus_rev_without_symbols() {
    let server = Server::start();
    let sha = "6".repeat(40);
    server.commit("6666", &sha, "2026-11-02T00:00:00Z");
    server.archive(&sha, corpus_archive_symbols(&[fixture_entry()], None), 1);
    let cache = tempfile::tempdir().unwrap();
    let url = server.url();
    let env = [("WAYBILL_IDENTITY_CACHE_DIR", cache.path().to_str().unwrap()), ("WAYBILL_IDENTITY_CORPUS_URL", url.as_str())];
    let root = tree(&[("lib/libwaybill-fixture-z.so.1", defining(&["adler32", "compress", "crc32", "deflate", "deflateEnd", "deflateInit_", "inflate", "inflateEnd", "inflateInit_", "uncompress"]))]);
    let docs = run_scan(root.path(), &["--corpus-rev", "6666"], &env, false).docs();
    assert_eq!(corpus_record(&docs)["commit"], json!(sha));
    assert!(named(&docs.cdx, "zlib").is_empty(), "no sets at this commit: {}", docs.stderr);
    assert!(cache.path().join(&sha).join("symbols").is_dir(), "stored with an empty symbols/");
    // The embedded snapshot's sets identify it (the control).
    let plain = run(root.path(), &[], &[]).docs();
    assert_eq!(named(&plain.cdx, "zlib"), ["pkg:generic/zlib"]);
    server.verify();
}

/// `waybill corpus update` stores `symbols/`, and the next scan uses it.
#[test]
fn s1965_us3_update_stores_symbols() {
    let server = Server::start();
    let sha = "7".repeat(40);
    server.commit("main", &sha, "2026-12-16T00:00:00Z");
    let sets = [symbol_doc("waybill-fixture-symlib", &[], &WF, 0.75)];
    server.archive(&sha, corpus_archive_symbols(&[fixture_entry()], Some(&sets)), 1);
    let cache = tempfile::tempdir().unwrap();
    let url = server.url();
    let env = [("WAYBILL_IDENTITY_CACHE_DIR", cache.path().to_str().unwrap()), ("WAYBILL_IDENTITY_CORPUS_URL", url.as_str())];
    let o = corpus(&["update"], &env, false);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    assert!(cache.path().join(&sha).join("symbols/waybill-fixture-symlib.json").is_file());
    let root = tree(&[("lib/libwaybill-fixture-sym.so.1", defining(&WF))]);
    let docs = run(root.path(), &[], &env).docs();
    assert_eq!(corpus_record(&docs)["origin"], "cache");
    assert_eq!(named(&docs.cdx, "waybill-fixture-symlib"), ["pkg:generic/waybill-fixture-symlib"], "{}", docs.stderr);
    server.verify();
}

/// FR-005: a cache entry an older waybill wrote (no `symbols/`) is never
/// read as a commit with no sets. Since spec 1967 the message names the CPE
/// data, which every complete entry holds beside the symbol sets. A scan falls back to the embedded
/// snapshot with a WARN; `--corpus-rev` at it is refused offline and
/// fetched again online.
#[test]
fn s1965_us3_an_older_cache_entry() {
    let cache = tempfile::tempdir().unwrap();
    let sha = "8".repeat(40);
    let dir = cache.path().join(&sha);
    std::fs::create_dir_all(dir.join("libraries")).unwrap();
    std::fs::write(dir.join("libraries/index.json"), json!({"version": 1, "entries": []}).to_string()).unwrap();
    std::fs::write(dir.join("meta.json"), json!({"commit": sha, "date": null}).to_string()).unwrap();
    std::fs::write(
        cache.path().join("current.json"),
        json!({"commit": sha, "date": null, "fetched_at": "2026-12-15T00:00:00Z"}).to_string(),
    )
    .unwrap();
    let zlib = ["adler32", "compress", "crc32", "deflate", "deflateEnd", "deflateInit_", "inflate", "inflateEnd", "inflateInit_", "uncompress"];
    let root = tree(&[("lib/libwaybill-fixture-z.so.1", defining(&zlib))]);
    let cache_dir = cache.path().to_str().unwrap().to_string();

    // A scan: the embedded snapshot, with the WARN naming `corpus update`.
    let docs = run(root.path(), &[], &[("WAYBILL_IDENTITY_CACHE_DIR", &cache_dir)]).docs();
    assert_eq!(corpus_record(&docs)["origin"], "embedded");
    assert!(docs.stderr.contains("before the CPE data") && docs.stderr.contains("waybill corpus update"), "{}", docs.stderr);
    assert_eq!(named(&docs.cdx, "zlib"), ["pkg:generic/zlib"]);

    // `--corpus-rev` at it, offline: refused.
    let err = run(root.path(), &["--corpus-rev", &sha], &[("WAYBILL_IDENTITY_CACHE_DIR", &cache_dir)]).refused().to_string();
    assert!(err.contains("waybill corpus update --rev"), "{err}");

    // Online: fetched again, once, and the entry replaced.
    let server = Server::start();
    server.commit(&sha, &sha, "2026-12-01T00:00:00Z");
    let sets = [symbol_doc("waybill-fixture-symlib", &[], &zlib, 1.0)];
    server.archive(&sha, corpus_archive_symbols(&[fixture_entry()], Some(&sets)), 1);
    let url = server.url();
    let env = [("WAYBILL_IDENTITY_CACHE_DIR", cache_dir.as_str()), ("WAYBILL_IDENTITY_CORPUS_URL", url.as_str())];
    let docs = run_scan(root.path(), &["--corpus-rev", &sha], &env, false).docs();
    assert_eq!(named(&docs.cdx, "waybill-fixture-symlib"), ["pkg:generic/waybill-fixture-symlib"], "{}", docs.stderr);
    assert!(dir.join("symbols").is_dir());
    server.verify();
}

// ---------------------------------------------------------------------
// Spec 1967: the CPE data (`cpe/`) travels with the corpus.

/// A `cpe/<slug>.json` document with one pair.
fn cpe_doc(slug: &str, vendor: &str) -> Value {
    json!({"slug": slug, "pairs": [{"vendor": vendor, "product": slug, "dictionary_entries": 1, "observed": "2026-12-16",
        "dictionary_evidence": "measurements/cpe/waybill-fixture/counts.tsv", "title_evidence": "measurements/cpe/waybill-fixture/titles.txt"}]})
}

/// A tree with one pkg-config record of `name` at `version`.
fn pc_tree(name: &str, version: &str) -> tempfile::TempDir {
    tree(&[(&format!("lib/pkgconfig/{name}.pc"), format!("Version: {version}\n").into_bytes())])
}

/// The primary CPE of the CycloneDX component whose purl is `purl`.
fn primary_cpe(docs: &Docs, purl: &str) -> Option<String> {
    cdx_components(&docs.cdx).into_iter().find(|c| c["purl"] == purl).and_then(|c| c["cpe"].as_str().map(str::to_string))
}

/// FR-013: `--corpus-rev` at a commit with no `cpe/` is refused, naming the
/// embedded snapshot's commit, and nothing is cached.
#[test]
fn s1967_corpus_rev_without_cpe_is_refused() {
    let server = Server::start();
    let sha = "5".repeat(40);
    server.commit("5555", &sha, "2026-12-01T00:00:00Z");
    server.archive(&sha, corpus_archive_full(&[fixture_entry()], Some(&[]), None), 1);
    let cache = tempfile::tempdir().unwrap();
    let url = server.url();
    let env = [("WAYBILL_IDENTITY_CACHE_DIR", cache.path().to_str().unwrap()), ("WAYBILL_IDENTITY_CORPUS_URL", url.as_str())];
    let root = pc_tree("zlib", "1.3.2");
    let r = run_scan(root.path(), &["--corpus-rev", "5555"], &env, false);
    let err = r.refused();
    let embedded = embedded_commit();
    assert!(err.contains("has no CPE data (cpe/)") && err.contains(&embedded[..12]), "{err}");
    assert!(!cache.path().join(&sha).exists(), "a refused commit is never cached");
}

/// FR-013: `waybill corpus update --rev` to such a commit is refused too,
/// and `current.json` is unchanged.
#[test]
fn s1967_corpus_update_without_cpe_is_refused() {
    let server = Server::start();
    let sha = "4".repeat(40);
    server.commit("4444", &sha, "2026-12-01T00:00:00Z");
    server.archive(&sha, corpus_archive_full(&[fixture_entry()], Some(&[]), None), 1);
    let cache = tempfile::tempdir().unwrap();
    let url = server.url();
    let env = [("WAYBILL_IDENTITY_CACHE_DIR", cache.path().to_str().unwrap()), ("WAYBILL_IDENTITY_CORPUS_URL", url.as_str())];
    let o = corpus(&["update", "--rev", "4444"], &env, false);
    let stderr = String::from_utf8_lossy(&o.stderr);
    assert!(!o.status.success() && stderr.contains("has no CPE data (cpe/)"), "{stderr}");
    assert!(!cache.path().join("current.json").exists());
    assert!(!cache.path().join(&sha).exists());
}

/// An entry a spec 1965 or 1966 waybill wrote: `symbols/` and no `cpe/`.
fn older_entry(cache: &Path, sha: &str) {
    let dir = cache.join(sha);
    for d in ["libraries", "symbols"] {
        std::fs::create_dir_all(dir.join(d)).unwrap();
        std::fs::write(dir.join(d).join("index.json"), json!({"version": 1, "entries": []}).to_string()).unwrap();
    }
    std::fs::write(dir.join("meta.json"), json!({"commit": sha, "date": null}).to_string()).unwrap();
}

/// `--corpus-rev` at an older entry, offline: refused, naming `corpus update`.
#[test]
fn s1967_an_older_cache_entry_is_refused_offline() {
    let cache = tempfile::tempdir().unwrap();
    let sha = "3".repeat(40);
    older_entry(cache.path(), &sha);
    let dir = cache.path().to_str().unwrap().to_string();
    let root = pc_tree("zlib", "1.3.2");
    let r = run(root.path(), &["--corpus-rev", &sha], &[("WAYBILL_IDENTITY_CACHE_DIR", &dir)]);
    let err = r.refused();
    assert!(err.contains("before the CPE data") && err.contains("waybill corpus update --rev"), "{err}");
}

/// `--corpus-rev` at an older entry, online: fetched again and replaced.
#[test]
fn s1967_an_older_cache_entry_is_fetched_again() {
    let cache = tempfile::tempdir().unwrap();
    let sha = "2".repeat(40);
    older_entry(cache.path(), &sha);
    let server = Server::start();
    server.commit(&sha, &sha, "2026-12-01T00:00:00Z");
    server.archive(&sha, corpus_archive_full(&[fixture_entry()], Some(&[]), Some(&[cpe_doc("zlib", "waybill-fixture-vendor")])), 1);
    let url = server.url();
    let env = [("WAYBILL_IDENTITY_CACHE_DIR", cache.path().to_str().unwrap()), ("WAYBILL_IDENTITY_CORPUS_URL", url.as_str())];
    let root = pc_tree("zlib", "1.3.2");
    let docs = run_scan(root.path(), &["--corpus-rev", &sha], &env, false).docs();
    assert_eq!(primary_cpe(&docs, "pkg:generic/zlib@1.3.2").as_deref(), Some("cpe:2.3:a:waybill-fixture-vendor:zlib:1.3.2:*:*:*:*:*:*:*"));
    assert!(cache.path().join(&sha).join("cpe/zlib.json").is_file(), "the entry was replaced");
    server.verify();
}

/// A `current.json` naming an older entry: the embedded snapshot, with a
/// WARN naming `waybill corpus update`; the snapshot's CPEs apply.
#[test]
fn s1967_current_naming_an_older_entry_falls_back() {
    let cache = tempfile::tempdir().unwrap();
    let sha = "1".repeat(40);
    older_entry(cache.path(), &sha);
    std::fs::write(cache.path().join("current.json"), json!({"commit": sha, "date": null, "fetched_at": "2026-12-15T00:00:00Z"}).to_string())
        .unwrap();
    let dir = cache.path().to_str().unwrap().to_string();
    let root = pc_tree("zlib", "1.3.2");
    let docs = run(root.path(), &[], &[("WAYBILL_IDENTITY_CACHE_DIR", &dir)]).docs();
    assert_eq!(corpus_record(&docs)["origin"], "embedded");
    assert!(docs.stderr.contains("before the CPE data") && docs.stderr.contains("waybill corpus update"), "{}", docs.stderr);
    assert_eq!(primary_cpe(&docs, "pkg:generic/zlib@1.3.2").as_deref(), Some("cpe:2.3:a:zlib:zlib:1.3.2:*:*:*:*:*:*:*"));
}

/// A fetched commit's `cpe/` supplies the CPEs, and C332 names the commit.
#[test]
fn s1967_a_fetched_commit_brings_its_cpe_data() {
    let server = Server::start();
    let sha = "9".repeat(40);
    server.commit("9999", &sha, "2026-12-16T00:00:00Z");
    server.archive(&sha, corpus_archive_full(&[fixture_entry()], Some(&[]), Some(&[cpe_doc("zlib", "waybill-fixture-vendor")])), 1);
    let cache = tempfile::tempdir().unwrap();
    let url = server.url();
    let env = [("WAYBILL_IDENTITY_CACHE_DIR", cache.path().to_str().unwrap()), ("WAYBILL_IDENTITY_CORPUS_URL", url.as_str())];
    let root = pc_tree("zlib", "1.3.2");
    let docs = run_scan(root.path(), &["--corpus-rev", "9999"], &env, false).docs();
    assert_eq!(corpus_record(&docs)["commit"], json!(sha));
    assert_eq!(primary_cpe(&docs, "pkg:generic/zlib@1.3.2").as_deref(), Some("cpe:2.3:a:waybill-fixture-vendor:zlib:1.3.2:*:*:*:*:*:*:*"));
    // CONTROL: the embedded snapshot's pair, without the commit.
    let plain = run(root.path(), &[], &[]).docs();
    assert_eq!(primary_cpe(&plain, "pkg:generic/zlib@1.3.2").as_deref(), Some("cpe:2.3:a:zlib:zlib:1.3.2:*:*:*:*:*:*:*"));
    server.verify();
}
