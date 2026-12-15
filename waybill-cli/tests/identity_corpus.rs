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

mod common;

use std::path::{Path, PathBuf};
use std::process::Command;

use common::installed_lib::{elf_shared_lib, row_all_formats, Docs};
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
/// `env` set; the placeholder switch is never set here.
fn run(root: &Path, extra: &[&str], env: &[(&str, &str)]) -> Run {
    let out = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let outputs = [out.path().join("waybill.cdx.json"), out.path().join("waybill.spdx.json"), out.path().join("waybill.spdx3.json")];
    let mut cmd = Command::new(common::bin());
    cmd.env("HOME", home.path())
        .env("WAYBILL_IDENTITY_CACHE_DIR", home.path().join("identity-cache"))
        .env("WAYBILL_FIXED_TIMESTAMP", "2026-01-01T00:00:00Z")
        .env("NO_COLOR", "1")
        .env_remove("WAYBILL_PLACEHOLDER_VERSION")
        .env_remove("WAYBILL_CORPUS_SOURCES")
        .args(["--offline", "sbom", "scan", "--path"])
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
