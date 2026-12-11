//! #1815: the fingerprint flags' environment variables accept the documented
//! `=1` (and the other common boolean spellings), and the value takes effect.
//!
//! The observable signal: with the external corpus opted in, an empty cache
//! and `--offline`, the opt-in path logs that it falls back to the bundled
//! corpus. Off, it logs nothing about the external corpus.

#![allow(clippy::unwrap_used)]

#[allow(unused_imports)]

use crate::common;

use std::process::Command;

const OPT_IN_LOG: &str = "external corpus requested";

/// Run a scan of an empty directory with `vars`; return (success, stderr).
fn scan(vars: &[(&str, &str)]) -> (bool, String) {
    let tree = tempfile::tempdir().unwrap();
    let cache = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let out = tree.path().join("o.json");
    let mut cmd = Command::new(common::bin());
    cmd.env("HOME", home.path()).env("WAYBILL_FINGERPRINTS_CACHE_DIR", cache.path()).env("NO_COLOR", "1");
    for (k, v) in vars {
        cmd.env(k, v);
    }
    let run = cmd
        .args(["--offline", "sbom", "scan", "--path"])
        .arg(tree.path())
        .args(["--format", "cyclonedx-json", "--output"])
        .arg(format!("cyclonedx-json={}", out.display()))
        .output()
        .unwrap();
    (run.status.success(), String::from_utf8_lossy(&run.stderr).into_owned())
}

#[test]
fn fingerprints_corpus_env_accepts_one_and_takes_effect() {
    for on in ["1", "true", "yes", "on"] {
        let (ok, err) = scan(&[("WAYBILL_FINGERPRINTS_CORPUS", on)]);
        assert!(ok, "WAYBILL_FINGERPRINTS_CORPUS={on} rejected: {err}");
        assert!(err.contains(OPT_IN_LOG), "WAYBILL_FINGERPRINTS_CORPUS={on} did not opt in: {err}");
    }
    for off in ["0", "false", "no", "off"] {
        let (ok, err) = scan(&[("WAYBILL_FINGERPRINTS_CORPUS", off)]);
        assert!(ok, "WAYBILL_FINGERPRINTS_CORPUS={off} rejected: {err}");
        assert!(!err.contains(OPT_IN_LOG), "WAYBILL_FINGERPRINTS_CORPUS={off} opted in: {err}");
    }
    let (ok, err) = scan(&[]);
    assert!(ok && !err.contains(OPT_IN_LOG), "unset must stay off: {err}");
}

/// #1838: `--fingerprints-corpus` is a switch. The bench harness passed a
/// cache directory after it, which waybill rejects; the harness now passes
/// the bare flag and names the cache in `WAYBILL_FINGERPRINTS_CACHE_DIR`.
/// This is waybill's side of that contract
/// (`xtask/src/bench/run.rs::build_waybill_cmd`).
#[test]
fn the_corpus_flag_takes_no_value_and_reads_the_cache_named_by_the_environment() {
    let run = |extra: &[&str]| -> (bool, String) {
        let tree = tempfile::tempdir().unwrap();
        let cache = tempfile::tempdir().unwrap();
        let home = tempfile::tempdir().unwrap();
        let out = tree.path().join("o.json");
        let o = Command::new(common::bin())
            .env("HOME", home.path())
            .env("WAYBILL_FINGERPRINTS_CACHE_DIR", cache.path())
            .env("NO_COLOR", "1")
            .args(["--offline", "sbom", "scan", "--path"])
            .arg(tree.path())
            .args(["--format", "cyclonedx-json", "--output"])
            .arg(&out)
            .args(extra)
            .output()
            .unwrap();
        (o.status.success(), String::from_utf8_lossy(&o.stderr).into_owned())
    };
    // The bare flag opts in; with an empty cache and `--offline` it says
    // so and falls back.
    let (ok, err) = run(&["--fingerprints-corpus"]);
    assert!(ok, "{err}");
    assert!(err.contains(OPT_IN_LOG), "the flag did not opt in: {err}");
    // A value after it is not accepted.
    let (ok, err) = run(&["--fingerprints-corpus", "/waybill-fixture/corpus"]);
    assert!(!ok, "a value after --fingerprints-corpus was accepted");
    assert!(err.contains("unexpected argument"), "{err}");
}

#[test]
fn fingerprints_no_default_env_accepts_one() {
    for v in ["1", "0", "true", "false"] {
        let (ok, err) = scan(&[("WAYBILL_FINGERPRINTS_NO_DEFAULT", v)]);
        assert!(ok, "WAYBILL_FINGERPRINTS_NO_DEFAULT={v} rejected: {err}");
    }
}
