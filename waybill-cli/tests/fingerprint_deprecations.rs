//! Spec 1965 (#1999, design section 8): milestone 108/110's fingerprint
//! flags, environment variables and commands, deprecated for one release.
//! Each prints exactly one warning; each alias gives the same documents as
//! what it stands for; a deprecated no-op gives the same documents as no
//! flag. Contract: specs/1965-fingerprint-symbol-engine/contracts/cli-deprecations.md.
#![allow(clippy::unwrap_used)]

use crate::common;

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use common::installed_lib::elf_shared_lib_with_dynsym;
use serde_json::{json, Value};

fn snapshot() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../waybill-scan/src/binary/identity/snapshot")
}

fn pinned_commit() -> String {
    let v: Value = serde_json::from_slice(&std::fs::read(snapshot().join("snapshot.json")).unwrap()).unwrap();
    v["commit"].as_str().unwrap().to_string()
}

/// An identity cache holding the pinned commit, laid out as `corpus update`
/// stores it, so `--corpus-rev <pinned>` works offline.
fn cache_with_pinned() -> tempfile::TempDir {
    let cache = tempfile::tempdir().unwrap();
    let dir = cache.path().join(pinned_commit());
    // Spec 1967: a cache entry without `cpe/` is an older waybill's.
    for d in ["libraries", "symbols", "cpe"] {
        std::fs::create_dir_all(dir.join(d)).unwrap();
        for e in std::fs::read_dir(snapshot().join(d)).unwrap() {
            let e = e.unwrap();
            std::fs::copy(e.path(), dir.join(d).join(e.file_name())).unwrap();
        }
    }
    std::fs::write(dir.join("meta.json"), json!({"commit": pinned_commit(), "date": null}).to_string()).unwrap();
    cache
}

/// A tree with one library its symbols identify.
fn tree() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let zlib = ["adler32", "compress", "crc32", "deflate", "deflateEnd", "deflateInit_", "inflate", "inflateEnd", "inflateInit_", "uncompress"];
    let p = dir.path().join("lib/libwaybill-fixture-z.so.1");
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, elf_shared_lib_with_dynsym(b"\0waybill-fixture\0", &zlib, &[])).unwrap();
    dir
}

fn command(cache: &Path, env: &[(&str, &str)]) -> (Command, tempfile::TempDir) {
    let home = tempfile::tempdir().unwrap();
    let mut cmd = Command::new(common::bin());
    cmd.env("HOME", home.path())
        .env("WAYBILL_IDENTITY_CACHE_DIR", cache)
        .env("WAYBILL_FIXED_TIMESTAMP", "2026-01-01T00:00:00Z")
        .env("NO_COLOR", "1");
    for k in ["WAYBILL_CORPUS_REV", "WAYBILL_CORPUS_SOURCES", "WAYBILL_IDENTITY_CORPUS_URL", "WAYBILL_FINGERPRINTS_CORPUS",
        "WAYBILL_FINGERPRINTS_SOURCES", "WAYBILL_FINGERPRINTS_NO_DEFAULT", "WAYBILL_FINGERPRINTS_REV", "XDG_CACHE_HOME"] {
        cmd.env_remove(k);
    }
    for (k, v) in env {
        cmd.env(k, v);
    }
    (cmd, home)
}

struct Scan {
    status: Option<i32>,
    stderr: String,
    /// CycloneDX (serial number removed: it is random), SPDX 2.3, SPDX 3.
    docs: Option<[Value; 3]>,
}

fn scan(root: &Path, cache: &Path, args: &[&str], env: &[(&str, &str)]) -> Scan {
    let out = tempfile::tempdir().unwrap();
    let paths = [out.path().join("o.cdx.json"), out.path().join("o.spdx.json"), out.path().join("o.spdx3.json")];
    let (mut cmd, _home) = command(cache, env);
    let o = cmd
        .args(["--offline", "sbom", "scan", "--path"])
        .arg(root)
        .args(["--no-deep-hash", "--format", "cyclonedx-json,spdx-2.3-json,spdx-3-json"])
        .arg("--output")
        .arg(format!("cyclonedx-json={}", paths[0].display()))
        .arg("--output")
        .arg(format!("spdx-2.3-json={}", paths[1].display()))
        .arg("--output")
        .arg(format!("spdx-3-json={}", paths[2].display()))
        .args(args)
        .output()
        .unwrap();
    let docs = paths.iter().all(|p| p.exists()).then(|| {
        let read = |p: &Path| -> Value { serde_json::from_slice(&std::fs::read(p).unwrap()).unwrap() };
        let mut cdx = read(&paths[0]);
        cdx.as_object_mut().unwrap().remove("serialNumber");
        [cdx, read(&paths[1]), read(&paths[2])]
    });
    Scan { status: o.status.code(), stderr: String::from_utf8_lossy(&o.stderr).into_owned(), docs }
}

/// The WARN lines on stderr that contain `text`.
fn warns(stderr: &str, text: &str) -> usize {
    stderr.lines().filter(|l| l.contains("WARN") && l.contains(text)).count()
}

/// Each scan flag and variable: one warning, and documents identical to
/// the same scan without it (the no-ops) or with `--corpus-rev` (the alias).
#[test]
fn s1965_us4_scan_flags_and_variables() {
    let root = tree();
    let cache = cache_with_pinned();
    let c = cache.path();
    let base = scan(root.path(), c, &[], &[]);
    assert_eq!(base.status, Some(0), "{}", base.stderr);
    assert!(base.docs.as_ref().unwrap()[0].to_string().contains("pkg:generic/zlib"), "CONTROL: the scan identifies zlib");
    assert_eq!(warns(&base.stderr, "deprecated"), 0, "{}", base.stderr);

    // (arguments, environment, the warning)
    type NoOp<'a> = (&'a [&'a str], &'a [(&'a str, &'a str)], &'a str);
    let no_ops: [NoOp<'_>; 6] = [
        (&["--fingerprints-corpus"], &[], "--fingerprints-corpus is deprecated"),
        (&[], &[("WAYBILL_FINGERPRINTS_CORPUS", "1")], "--fingerprints-corpus is deprecated"),
        (&["--fingerprints-source", "https://waybill-fixture.invalid/corpus.tar.gz"], &[], "--fingerprints-source is deprecated"),
        (&[], &[("WAYBILL_FINGERPRINTS_SOURCES", "https://waybill-fixture.invalid/corpus.tar.gz")], "--fingerprints-source is deprecated"),
        (&["--fingerprints-source-no-default"], &[], "--fingerprints-source-no-default is deprecated"),
        (&[], &[("WAYBILL_FINGERPRINTS_NO_DEFAULT", "1")], "--fingerprints-source-no-default is deprecated"),
    ];
    for (args, env, text) in no_ops {
        let s = scan(root.path(), c, args, env);
        assert_eq!(s.status, Some(0), "{args:?} {env:?}: {}", s.stderr);
        assert_eq!(warns(&s.stderr, text), 1, "{args:?} {env:?}: {}", s.stderr);
        assert_eq!(s.docs, base.docs, "{args:?} {env:?}: the documents of a scan without it");
    }

    let rev = pinned_commit();
    let corpus_rev = scan(root.path(), c, &["--corpus-rev", &rev], &[]);
    assert_eq!(corpus_rev.status, Some(0), "{}", corpus_rev.stderr);
    for (args, env) in [(vec!["--fingerprints-rev", rev.as_str()], vec![]), (vec![], vec![("WAYBILL_FINGERPRINTS_REV", rev.as_str())])] {
        let s = scan(root.path(), c, &args, &env);
        assert_eq!(s.status, Some(0), "{}", s.stderr);
        assert_eq!(warns(&s.stderr, "--fingerprints-rev is deprecated: use --corpus-rev"), 1, "{}", s.stderr);
        assert_eq!(s.docs, corpus_rev.docs, "{args:?} {env:?}: the documents of --corpus-rev");
    }
    // The same commit given both ways: accepted.
    let both = scan(root.path(), c, &["--fingerprints-rev", &rev, "--corpus-rev", &rev], &[]);
    assert_eq!(both.status, Some(0), "{}", both.stderr);
}

/// Two different commits: refused before anything is read.
#[test]
fn s1965_us4_conflicting_revisions_are_refused() {
    let root = tree();
    let cache = cache_with_pinned();
    let other = "9".repeat(40);
    let s = scan(root.path(), cache.path(), &["--fingerprints-rev", &other, "--corpus-rev", &pinned_commit()], &[]);
    assert_eq!(s.status, Some(1), "{}", s.stderr);
    assert!(s.docs.is_none(), "nothing written");
    assert!(s.stderr.contains("name different commits"), "{}", s.stderr);
}

fn run(cache: &Path, args: &[&str], offline: bool) -> Output {
    let (mut cmd, _home) = command(cache, &[]);
    if offline {
        cmd.arg("--offline");
    }
    cmd.args(args).output().unwrap()
}

/// `fingerprints fetch` is `corpus update`; `list` and `cache-clear` warn
/// and change nothing.
#[test]
fn s1965_us4_commands() {
    let cache = tempfile::tempdir().unwrap();
    // Offline, `update` is refused; `fetch` is refused the same way.
    let update = run(cache.path(), &["corpus", "update"], true);
    let fetch = run(cache.path(), &["fingerprints", "fetch"], true);
    assert_eq!(fetch.status.code(), update.status.code());
    assert_ne!(update.status.code(), Some(0), "CONTROL: update is refused offline");
    assert_eq!(fetch.stdout, update.stdout);
    let fetch_err = String::from_utf8_lossy(&fetch.stderr);
    assert_eq!(warns(&fetch_err, "`waybill fingerprints fetch` is deprecated: use `waybill corpus update`"), 1, "{fetch_err}");
    assert!(fetch_err.contains("--offline forbids it"), "the refusal is update's: {fetch_err}");

    for (args, text) in [
        (&["fingerprints", "list"][..], "`waybill fingerprints list` is deprecated: use `waybill corpus status`"),
        (&["fingerprints", "cache-clear", "--keep-rev", "abcd"][..], "`waybill fingerprints cache-clear` is deprecated and does nothing"),
    ] {
        let before: Vec<_> = std::fs::read_dir(cache.path()).unwrap().collect();
        let o = run(cache.path(), args, true);
        assert_eq!(o.status.code(), Some(0), "{args:?}");
        assert_eq!(warns(&String::from_utf8_lossy(&o.stderr), text), 1, "{}", String::from_utf8_lossy(&o.stderr));
        assert_eq!(std::fs::read_dir(cache.path()).unwrap().count(), before.len(), "{args:?} changes nothing");
    }
}
