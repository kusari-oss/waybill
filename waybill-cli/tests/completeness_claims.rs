//! Spec 1995: a completeness claim covers every component (#2146, #1207,
//! #1584, #2126).
//!
//! The trees are `fixtures/completeness_claims/`, copied from the spec's
//! probe (`specs/1995-completeness-claims/measurements/probe.sh`); the gem
//! tree is the fixtures cache's `gem/simple-bundle`. Synthetic names only.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

use crate::common;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

struct Scan {
    cdx: Value,
    spdx2: Value,
    spdx3: Value,
}

fn fresh() -> tempfile::TempDir {
    tempfile::tempdir().unwrap()
}

fn copy_dir(src: &Path, dst: &Path) {
    std::fs::create_dir_all(dst).unwrap();
    for e in std::fs::read_dir(src).unwrap() {
        let e = e.unwrap();
        let to = dst.join(e.file_name());
        if e.file_type().unwrap().is_dir() {
            copy_dir(&e.path(), &to);
        } else {
            std::fs::copy(e.path(), to).unwrap();
        }
    }
}

/// `fixtures/completeness_claims/<name>`, copied under `work`; `gem-c115` is
/// the fixtures cache's `gem/simple-bundle`.
fn tree(work: &Path, name: &str) -> PathBuf {
    let dst = work.join(name);
    let src = if name == "gem-c115" {
        common::fixture_path("gem/simple-bundle")
    } else {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/completeness_claims").join(name)
    };
    copy_dir(&src, &dst);
    dst
}

fn command(work: &Path) -> (Command, PathBuf) {
    let n = {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static N: AtomicUsize = AtomicUsize::new(0);
        N.fetch_add(1, Ordering::Relaxed)
    };
    let d = work.join(format!("scan-{n}"));
    for sub in ["home", "config", "empty", "out", "cwd"] {
        std::fs::create_dir_all(d.join(sub)).unwrap();
    }
    let mut c = Command::new(common::bin());
    c.env("HOME", d.join("home"))
        .env("XDG_CONFIG_HOME", d.join("config"))
        .env_remove("XDG_CACHE_HOME")
        .env_remove("WAYBILL_INCLUDE_LEGACY_RPMDB")
        .env("WAYBILL_DEPS_DEV_CACHE_DIR", d.join("empty"))
        .env("WAYBILL_STACK_SNAPSHOT_CACHE", d.join("empty"))
        .env("WAYBILL_NIXPKGS_CACHE", d.join("empty"))
        .env("WAYBILL_IDENTITY_CACHE_DIR", d.join("empty"))
        .env("WAYBILL_FIXED_TIMESTAMP", "2026-01-01T00:00:00Z")
        .current_dir(d.join("cwd"));
    (c, d)
}

/// An `--offline` scan of `root` in all three formats, with a fresh `HOME`
/// and every cache of waybill's at an empty directory (the probe's
/// invocation).
fn scan(work: &Path, root: &Path, extra: &[&str]) -> Scan {
    let (mut c, d) = command(work);
    let out = |f: &str| d.join("out").join(f);
    let o = c
        .arg("--offline")
        .args(["sbom", "scan", "--path"])
        .arg(root)
        .args(["--no-deep-hash", "--format", "cyclonedx-json,spdx-2.3-json,spdx-3-json"])
        .args(extra)
        .arg("--output")
        .arg(format!("cyclonedx-json={}", out("o.cdx.json").display()))
        .arg("--output")
        .arg(format!("spdx-2.3-json={}", out("o.spdx.json").display()))
        .arg("--output")
        .arg(format!("spdx-3-json={}", out("o.spdx3.json").display()))
        .output()
        .unwrap();
    assert!(o.status.success(), "scan {} failed: {}", root.display(), String::from_utf8_lossy(&o.stderr));
    let raw = ["o.cdx.json", "o.spdx.json", "o.spdx3.json"].map(|f| std::fs::read_to_string(out(f)).unwrap());
    let p = |s: &str| -> Value { serde_json::from_str(s).unwrap() };
    Scan {
        cdx: p(&raw[0]),
        spdx2: p(&raw[1]),
        spdx3: p(&raw[2]),
    }
}


fn components(doc: &Value) -> Vec<&Value> {
    fn walk<'a>(v: &'a Value, out: &mut Vec<&'a Value>) {
        for c in v.get("components").and_then(Value::as_array).into_iter().flatten() {
            out.push(c);
            walk(c, out);
        }
    }
    let mut out = Vec::new();
    if let Some(subject) = doc["metadata"].get("component") {
        out.push(subject);
        walk(subject, &mut out);
    }
    walk(doc, &mut out);
    out
}

fn purls(doc: &Value) -> BTreeSet<String> {
    components(doc).iter().filter_map(|c| c["purl"].as_str()).map(str::to_string).collect()
}


fn doc_prop<'a>(doc: &'a Value, name: &str) -> Option<&'a str> {
    doc["metadata"]["properties"].as_array()?.iter().find(|p| p["name"] == name)?.get("value")?.as_str()
}

fn c104(doc: &Value) -> (String, String) {
    (
        doc_prop(doc, "waybill:graph-completeness").unwrap_or("-").to_string(),
        doc_prop(doc, "waybill:graph-completeness-reason").unwrap_or("").to_string(),
    )
}


/// Whether a CycloneDX composition claims the root's own dependencies
/// `complete` (the single-ref record).
fn root_claimed_complete(doc: &Value) -> bool {
    let root = doc["metadata"]["component"]["bom-ref"].as_str().unwrap_or_default();
    doc["compositions"].as_array().into_iter().flatten().any(|c| {
        c["aggregate"] == "complete"
            && c.get("assemblies").is_none()
            && c["dependencies"].as_array().is_some_and(|d| d.len() == 1 && d[0] == root)
    })
}



/// The root's direct dependencies, by PURL.
fn root_deps(doc: &Value) -> Vec<String> {
    let root = doc["metadata"]["component"]["bom-ref"].as_str().unwrap_or_default();
    let mut v: Vec<String> = doc["dependencies"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|d| d["ref"] == root)
        .flat_map(|d| d["dependsOn"].as_array().cloned().unwrap_or_default())
        .filter_map(|x| x.as_str().map(str::to_string))
        .collect();
    v.sort();
    v
}

fn orphan_reason<'a>(doc: &'a Value, purl: &str) -> Option<&'a str> {
    components(doc).into_iter().find(|c| c["purl"] == purl)?["properties"]
        .as_array()?
        .iter()
        .find(|p| p["name"] == "waybill:orphan-reason")?["value"]
        .as_str()
}

/// C105 holds `code` in all three formats (CycloneDX property, SPDX
/// annotations).
fn assert_code_everywhere(s: &Scan, code: &str) {
    let (value, why) = c104(&s.cdx);
    assert_eq!(value, "partial", "{why}");
    assert!(why.contains(code), "{why}");
    for (doc, n) in [(&s.spdx2, "SPDX 2.3"), (&s.spdx3, "SPDX 3")] {
        assert!(doc.to_string().contains(code), "{code} missing from {n}");
    }
}

// ---------------------------------------------------------------------------
// US1: an unresolved gem dependency
// ---------------------------------------------------------------------------

#[test]
fn s1995_us1_an_unresolved_gem_dependency_is_not_complete() {
    let w = fresh();
    let s = scan(w.path(), &tree(w.path(), "gem-c115"), &[]);
    assert_code_everywhere(&s, "declared-dependencies-unresolved: 2 gem");
    assert!(purls(&s.cdx).iter().any(|p| p.starts_with("pkg:gem/rspec-mocks@")), "{:?}", purls(&s.cdx));
}

/// Spec 2006 (#2157): pypi is counted once its C115 leaves out
/// marker-excluded requirements. `uv-c115` declares a dependency with no
/// marker that the lock lacks, a real miss.
#[test]
fn s2006_an_unresolved_pypi_dependency_is_not_complete() {
    let w = fresh();
    let s = scan(w.path(), &tree(w.path(), "uv-c115"), &[]);
    assert_code_everywhere(&s, "declared-dependencies-unresolved: 1 pypi");
}

// ---------------------------------------------------------------------------
// US2: file components the graph does not reach
// ---------------------------------------------------------------------------

#[test]
fn s1995_us2_unattached_file_components_are_counted() {
    let w = fresh();
    let s = scan(w.path(), &tree(w.path(), "cargo-scripts"), &[]);
    assert_code_everywhere(&s, "file-components-unattached: 2");
}

#[test]
fn s1995_us2_control_without_file_components() {
    let w = fresh();
    let s = scan(w.path(), &tree(w.path(), "cargo-plain"), &[]);
    assert_eq!(c104(&s.cdx).0, "complete");
    assert!(root_claimed_complete(&s.cdx));
}

// ---------------------------------------------------------------------------
// US3: a native manifest belongs to the project beside it
// ---------------------------------------------------------------------------

#[test]
fn s1995_us3_a_vcpkg_manifest_belongs_to_its_project() {
    let w = fresh();
    let s = scan(w.path(), &tree(w.path(), "vcpkg-root"), &[]);
    assert!(root_deps(&s.cdx).contains(&"pkg:vcpkg/waybill-fixture-port".to_string()), "{:?}", root_deps(&s.cdx));
    assert_eq!(orphan_reason(&s.cdx, "pkg:vcpkg/waybill-fixture-port"), None);
}

#[test]
fn s1995_us3_a_conan_manifest_belongs_to_its_project() {
    let w = fresh();
    let s = scan(w.path(), &tree(w.path(), "conan-root"), &[]);
    assert!(root_deps(&s.cdx).contains(&"pkg:conan/waybill-fixture-conan@1.2.3".to_string()), "{:?}", root_deps(&s.cdx));
}

/// The owner is the nearest project, not the root.
#[test]
fn s1995_us3_a_subdirectory_manifest_belongs_to_the_subdirectory_project() {
    let w = fresh();
    let s = scan(w.path(), &tree(w.path(), "vcpkg-sub"), &[]);
    let sub = "pkg:pypi/waybill-fixture-sub@2.0.0";
    let deps: Vec<String> = s.cdx["dependencies"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|d| d["ref"] == sub)
        .flat_map(|d| d["dependsOn"].as_array().cloned().unwrap_or_default())
        .filter_map(|x| x.as_str().map(str::to_string))
        .collect();
    assert!(deps.contains(&"pkg:vcpkg/waybill-fixture-subport".to_string()), "{deps:?}");
    assert!(!root_deps(&s.cdx).contains(&"pkg:vcpkg/waybill-fixture-subport".to_string()));
}

#[test]
fn s1995_us3_controls_still_attach_to_the_root() {
    let w = fresh();
    for (t, purl) in [
        ("vcpkg-alone", "pkg:vcpkg/waybill-fixture-port"),
        ("conan-alone", "pkg:conan/waybill-fixture-conan@1.2.3"),
        ("fetch-alone", "pkg:github/example-invalid/waybill-fixture-dep@v2.0.0"),
        ("fetch-root", "pkg:github/example-invalid/waybill-fixture-dep@v2.0.0"),
    ] {
        let s = scan(w.path(), &tree(w.path(), t), &[]);
        assert!(root_deps(&s.cdx).contains(&purl.to_string()), "{t}: {:?}", root_deps(&s.cdx));
    }
}
