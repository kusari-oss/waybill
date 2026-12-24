//! Spec 1998: npm's document says what its manifests and lockfiles say, II
//! (#2151, #2147, #2031, #1323). Trees built in code, as the spec's probe
//! builds them. Synthetic names only.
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


fn put(root: &Path, rel: &str, text: &str) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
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


const PKG: &str = r#"{"name":"waybill-fixture-app","version":"1.0.0","dependencies":{"waybill-fixture-pad":"^1.2.0"}}"#;
const YARN: &str = "waybill-fixture-pad@^1.2.0:\n  version \"1.2.0\"\n  resolved \"https://registry.yarnpkg.com/waybill-fixture-pad/-/waybill-fixture-pad-1.2.0.tgz#0000000000000000000000000000000000000000\"\n";
const LOCK_V3: &str = r#"{"name":"waybill-fixture-app","version":"1.0.0","lockfileVersion":3,"requires":true,"packages":{"":{"name":"waybill-fixture-app","version":"1.0.0","dependencies":{"waybill-fixture-pad":"^1.2.0"}},"node_modules/waybill-fixture-pad":{"version":"1.3.0","resolved":"https://registry.npmjs.org/waybill-fixture-pad/-/waybill-fixture-pad-1.3.0.tgz"}}}"#;
const LOCK_V1: &str = r#"{"name":"waybill-fixture-app","version":"1.0.0","lockfileVersion":1,"dependencies":{"waybill-fixture-pad":{"version":"1.1.0"}}}"#;
const PNPM: &str = "lockfileVersion: '9.0'\nimporters:\n  .:\n    dependencies:\n      waybill-fixture-pad:\n        specifier: ^1.2.0\n        version: 1.4.0\npackages:\n  waybill-fixture-pad@1.4.0:\n    resolution: {integrity: sha512-AAAA}\nsnapshots:\n  waybill-fixture-pad@1.4.0: {}\n";

/// The probe's trees (`specs/1998-npm-truth-ii/measurements/probe.sh`),
/// and two more for the edge cases.
fn tree(work: &Path, name: &str) -> PathBuf {
    let root = work.join(name);
    match name {
        "standalone" => put(&root, "package.json", r#"{"name":"waybill-fixture-app","version":"1.0.0","dependencies":{"waybill-fixture-dep":"^1.0.0"}}"#),
        "alias" => put(&root, "package.json", r#"{"name":"waybill-fixture-app","version":"1.0.0","dependencies":{"waybill-fixture-x":"npm:waybill-fixture-y@1.0.0","waybill-fixture-exact":"1.4.0","waybill-fixture-r":"npm:waybill-fixture-z@^2.0.0"}}"#),
        "two-locks" | "yarn-only" | "three-locks" | "v1-and-yarn" => {
            put(&root, "package.json", PKG);
            put(&root, "yarn.lock", YARN);
            match name {
                "two-locks" => put(&root, "package-lock.json", LOCK_V3),
                "three-locks" => {
                    put(&root, "package-lock.json", LOCK_V3);
                    put(&root, "pnpm-lock.yaml", PNPM);
                }
                "v1-and-yarn" => put(&root, "package-lock.json", LOCK_V1),
                _ => {}
            }
        }
        other => panic!("no tree {other}"),
    }
    root
}

/// The value of a document-scope row in each format: the CycloneDX
/// property, and the `value` of the annotation envelope in SPDX 2.3 and 3
/// (as `cataloger_errors.rs` reads it).
fn row(doc: &Value, name: &str) -> Option<String> {
    fn walk(v: &Value, name: &str, out: &mut Option<String>) {
        match v {
            Value::Object(m) => {
                if m.get("name").and_then(Value::as_str) == Some(name) {
                    *out = m.get("value").and_then(Value::as_str).map(str::to_string);
                }
                m.values().for_each(|x| walk(x, name, out));
            }
            Value::Array(a) => a.iter().for_each(|x| walk(x, name, out)),
            Value::String(s) if s.starts_with('{') && s.contains(name) => {
                if let Ok(envelope) = serde_json::from_str::<Value>(s) {
                    if envelope.get("field").and_then(Value::as_str) == Some(name) {
                        *out = envelope.get("value").and_then(Value::as_str).map(str::to_string);
                    }
                }
            }
            _ => {}
        }
    }
    let mut out = None;
    walk(doc, name, &mut out);
    out
}

fn rows(s: &Scan, name: &str) -> [Option<String>; 3] {
    [&s.cdx, &s.spdx2, &s.spdx3].map(|d| row(d, name))
}

fn npm_components(cdx: &Value) -> Vec<Value> {
    fn walk(v: &Value, out: &mut Vec<Value>) {
        match v {
            Value::Object(m) => {
                if m.get("purl").and_then(Value::as_str).is_some_and(|p| p.starts_with("pkg:npm/")) {
                    out.push(v.clone());
                }
                m.values().for_each(|x| walk(x, out));
            }
            Value::Array(a) => a.iter().for_each(|x| walk(x, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    walk(cdx, &mut out);
    out
}

fn purls(cdx: &Value) -> BTreeSet<String> {
    npm_components(cdx).iter().map(|c| c["purl"].as_str().unwrap().to_string()).collect()
}

fn reason(cdx: &Value, purl: &str) -> Option<String> {
    npm_components(cdx).into_iter().find(|c| c["purl"] == purl).and_then(|c| {
        c["properties"].as_array()?.iter().find(|p| p["name"] == "waybill:unresolved-reason")?["value"].as_str().map(str::to_string)
    })
}

const C255: &str = "waybill:cataloger-failures";
const C104: &str = "waybill:graph-completeness";

fn some3(v: &str) -> [Option<String>; 3] {
    [Some(v.to_string()), Some(v.to_string()), Some(v.to_string())]
}

/// US1 (#2031): the lockfile passed over is recorded, and the claim lowered,
/// in all three formats; what was read is unchanged.
#[test]
fn a_passed_over_lockfile_is_recorded() {
    let work = fresh();
    let s = scan(work.path(), &tree(work.path(), "two-locks"), &[]);
    assert_eq!(rows(&s, C255), some3(r#"[{"cataloger":"npm","file":"yarn.lock","reason":"lockfile-not-read"}]"#));
    assert_eq!(rows(&s, C104), some3("partial"));
    assert_eq!(rows(&s, "waybill:graph-completeness-reason"), some3("cataloger-input-unsupported: npm"));
    let found = purls(&s.cdx);
    assert!(found.contains("pkg:npm/waybill-fixture-pad@1.3.0"), "{found:?}");
    assert!(!found.contains("pkg:npm/waybill-fixture-pad@1.2.0"), "{found:?}");
    let aggregates: Vec<&str> = s.cdx["compositions"].as_array().unwrap().iter().map(|c| c["aggregate"].as_str().unwrap()).collect();
    assert!(!aggregates.contains(&"complete"), "{aggregates:?}");
}

/// US1 control: the same yarn.lock alone is read, and nothing is recorded.
#[test]
fn a_lone_lockfile_is_not_recorded() {
    let work = fresh();
    let s = scan(work.path(), &tree(work.path(), "yarn-only"), &[]);
    assert_eq!(rows(&s, C255), [None, None, None]);
    assert_eq!(rows(&s, C104), some3("complete"));
    assert!(purls(&s.cdx).contains("pkg:npm/waybill-fixture-pad@1.2.0"));
}

/// Edge cases: each lockfile not read is its own record, in reader order;
/// a v1 package-lock.json is recorded as unsupported, not passed over.
#[test]
fn each_lockfile_not_read_is_recorded_once() {
    let work = fresh();
    let s = scan(work.path(), &tree(work.path(), "three-locks"), &[]);
    assert_eq!(
        rows(&s, C255),
        some3(r#"[{"cataloger":"npm","file":"pnpm-lock.yaml","reason":"lockfile-not-read"},{"cataloger":"npm","file":"yarn.lock","reason":"lockfile-not-read"}]"#)
    );
    let s = scan(work.path(), &tree(work.path(), "v1-and-yarn"), &[]);
    assert_eq!(rows(&s, C255), some3(r#"[{"cataloger":"npm","file":"package-lock.json","reason":"unsupported-lockfile-version"}]"#));
    assert!(purls(&s.cdx).contains("pkg:npm/waybill-fixture-pad@1.2.0"));
}

/// US2 (#2151): a standalone project's dependency is not called a
/// workspace member's. (The member string is unit-tested in `npm/walk.rs`:
/// no member tree measured reaches this path, research R2.)
#[test]
fn a_standalone_projects_reason_says_so() {
    let work = fresh();
    let s = scan(work.path(), &tree(work.path(), "standalone"), &[]);
    assert_eq!(reason(&s.cdx, "pkg:npm/waybill-fixture-dep").as_deref(), Some("standalone project; no lockfile-resolved version"));
}

/// US3 (#2147): an exact alias is versioned; a ranged one is not.
#[test]
fn an_exact_alias_is_versioned() {
    let work = fresh();
    let s = scan(work.path(), &tree(work.path(), "alias"), &[]);
    let found = purls(&s.cdx);
    assert!(found.contains("pkg:npm/waybill-fixture-y@1.0.0"), "{found:?}");
    assert!(found.contains("pkg:npm/waybill-fixture-z"), "{found:?}");
    assert!(found.contains("pkg:npm/waybill-fixture-exact@1.4.0"), "{found:?}");
    let y = npm_components(&s.cdx).into_iter().find(|c| c["purl"] == "pkg:npm/waybill-fixture-y@1.0.0").unwrap();
    let declared = y["properties"].as_array().unwrap().iter().find(|p| p["name"] == "waybill:declared-as").unwrap()["value"].clone();
    assert!(declared.as_str().unwrap().contains("waybill-fixture-x"), "{declared}");
}
