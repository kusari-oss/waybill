//! Spec 1999: pip's document says what its requirements say, II (#2103,
//! #2110, #1551). Trees built in code, as the spec's probe builds them.
//! Synthetic names only.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

use crate::common;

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


fn py(name: &str) -> String {
    format!("[project]\nname = \"waybill-fixture-{name}\"\nversion = \"0.1.0\"\ndependencies = []\n")
}

const VCS: &str = "git+https://github.com/example/waybill-fixture-gitpkg.git@v1.0\n";
const UV_LOCK: &str = "version = 1\nrequires-python = \">=3.9\"\n\n[[package]]\nname = \"waybill-fixture-pad\"\nversion = \"1.2.0\"\nsource = { registry = \"https://pypi.org/simple\" }\n\n[[package]]\nname = \"waybill-fixture-app\"\nversion = \"0.1.0\"\nsource = { editable = \".\" }\ndependencies = [{ name = \"waybill-fixture-pad\" }]\n";

/// The probe's trees (`specs/1999-pip-truth-ii/measurements/probe.sh`).
/// Returns the directory to scan.
fn tree(work: &Path, name: &str) -> PathBuf {
    let root = work.join(name);
    match name {
        "vcs" => put(&root, "requirements.txt", VCS),
        "vcs-two" => {
            put(&root, "requirements.txt", VCS);
            put(&root, "requirements-dev.txt", VCS);
        }
        "editable" => {
            put(&root, "root/requirements.txt", "waybill-fixture-exact==1.4.0\n-e ../outside-a\n../outside-b\n");
            put(&root, "outside-a/pyproject.toml", &py("a"));
            put(&root, "outside-b/pyproject.toml", &py("b"));
            return root.join("root");
        }
        "editable-in" => {
            put(&root, "pyproject.toml", &py("app"));
            put(&root, "sub/pyproject.toml", &py("sub"));
            put(
                &root,
                "requirements.txt",
                "-e .\n-e ./sub\n--editable=../elsewhere\n-e git+https://github.com/example/waybill-fixture-vcs.git#egg=waybill-fixture-vcs\n",
            );
        }
        "cmake" => put(
            &root,
            "CMakeLists.txt",
            "cmake_minimum_required(VERSION 3.20)\nproject(waybill_fixture_app)\nfind_package(openssl 1.1.0)\ninclude(FetchContent)\nFetchContent_Declare(openssl URL https://example.com/openssl-1.1.0.tar.gz)\n",
        ),
        "pip-recon" => {
            put(&root, "requirements.txt", "waybill-fixture-pad>=1.0\n");
            put(&root, "pyproject.toml", "[project]\nname = \"waybill-fixture-app\"\nversion = \"0.1.0\"\ndependencies = [\"waybill-fixture-pad>=1.0\"]\n");
            put(&root, "uv.lock", UV_LOCK);
        }
        other => panic!("no tree {other}"),
    }
    root
}

/// The value of a row in each format: the CycloneDX property, and the
/// `value` of the annotation envelope in SPDX 2.3 and 3 (as
/// `cataloger_errors.rs` reads it), the first found.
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
                        // A string as itself; an array or object as compact
                        // JSON, which is how CycloneDX carries it.
                        *out = envelope.get("value").map(|v| v.as_str().map_or_else(|| v.to_string(), str::to_string));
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

/// Every component object in a CycloneDX document, nested ones too.
fn components(cdx: &Value) -> Vec<Value> {
    fn walk(v: &Value, out: &mut Vec<Value>) {
        match v {
            Value::Object(m) => {
                if m.get("purl").and_then(Value::as_str).is_some() {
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

fn component(cdx: &Value, purl: &str) -> Value {
    components(cdx).into_iter().find(|c| c["purl"] == purl).unwrap_or_else(|| panic!("no {purl}"))
}

fn prop(c: &Value, name: &str) -> Option<String> {
    c["properties"].as_array()?.iter().find(|p| p["name"] == name)?["value"].as_str().map(str::to_string)
}

fn some3(v: &str) -> [Option<String>; 3] {
    [Some(v.to_string()), Some(v.to_string()), Some(v.to_string())]
}

const GITPKG: &str = "pkg:github/example/waybill-fixture-gitpkg@v1.0";
const C151: &str = "waybill:unresolved-reason";
const TIER: &str = "waybill:sbom-tier";
const RANGES: &str = "waybill:requirement-ranges";
const C341: &str = "waybill:unnamed-declarations";

/// US1 (#2103): an unnamed VCS line at a ref is design tier, with C151, in
/// all three formats, from one file or two. (Each tree holds one component
/// with a tier and a C151, so a document-wide row is that component's.)
#[test]
fn an_unnamed_vcs_requirement_is_design_tier() {
    for t in ["vcs", "vcs-two"] {
        let work = fresh();
        let s = scan(work.path(), &tree(work.path(), t), &[]);
        let c = component(&s.cdx, GITPKG);
        assert_eq!(prop(&c, TIER).as_deref(), Some("design"), "{t}");
        assert_eq!(rows(&s, TIER), some3("design"), "{t}");
        assert_eq!(rows(&s, C151), some3("distribution name not in the requirement"), "{t}");
    }
}

/// US2 (#2110): an editable path outside the scan root is recorded and
/// counted, as the plain path is.
#[test]
fn an_editable_path_outside_the_root_is_recorded() {
    let work = fresh();
    let s = scan(work.path(), &tree(work.path(), "editable"), &[]);
    let want = r#"[{"declaration":"../outside-a","file":"requirements.txt","reason":"path-outside-scan-root"},{"declaration":"../outside-b","file":"requirements.txt","reason":"path-outside-scan-root"}]"#;
    assert_eq!(rows(&s, C341), some3(want));
    let reason = row(&s.cdx, "waybill:graph-completeness-reason").unwrap();
    assert!(reason.contains("declarations-unread: 2 pip"), "{reason}");
}

/// US2: inside the root, `-e .` is nothing, `-e ./sub` is the edge `./sub`
/// gives, and `--editable=` is read. Since spec 2004 (#2164) an editable VCS
/// line is read as the line without `-e` is.
#[test]
fn editable_lines_inside_the_root_read_as_paths() {
    let work = fresh();
    let s = scan(work.path(), &tree(work.path(), "editable-in"), &[]);
    let want = r#"[{"declaration":"../elsewhere","file":"requirements.txt","reason":"path-outside-scan-root"}]"#;
    assert_eq!(row(&s.cdx, C341).as_deref(), Some(want));
    let purls: Vec<String> = components(&s.cdx).iter().map(|c| c["purl"].as_str().unwrap().to_string()).collect();
    assert!(
        purls.iter().any(|p| p == "pkg:pypi/waybill-fixture-vcs?vcs_url=git+https://github.com/example/waybill-fixture-vcs.git"),
        "{purls:?}"
    );
    let app = s.cdx["dependencies"]
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["ref"] == "pkg:pypi/waybill-fixture-app@0.1.0")
        .unwrap()["dependsOn"]
        .clone();
    assert_eq!(
        app,
        serde_json::json!([
            "pkg:pypi/waybill-fixture-sub@0.1.0",
            "pkg:pypi/waybill-fixture-vcs?vcs_url=git+https://github.com/example/waybill-fixture-vcs.git"
        ]),
        "no self-edge; an edge to sub, and to the editable VCS requirement"
    );
}

/// US3 (#1551, D4): a `find_package` paired into a fetch gives the fetch its
/// range, in all three formats.
#[test]
fn a_paired_search_gives_the_fetch_its_range() {
    let work = fresh();
    let s = scan(work.path(), &tree(work.path(), "cmake"), &[]);
    let c = component(&s.cdx, "pkg:generic/openssl@1.1.0");
    assert_eq!(prop(&c, RANGES).as_deref(), Some(r#"[">=1.1.0"]"#));
    assert_eq!(rows(&s, RANGES), some3(r#"[">=1.1.0"]"#));
}

/// US3 (#1551, D3): a design-tier pip requirement the reconciler merges into
/// a locked package keeps its range.
#[test]
fn a_reconciled_range_is_kept() {
    let work = fresh();
    let s = scan(work.path(), &tree(work.path(), "pip-recon"), &[]);
    let c = component(&s.cdx, "pkg:pypi/waybill-fixture-pad@1.2.0");
    assert_eq!(prop(&c, RANGES).as_deref(), Some(r#"["waybill-fixture-pad>=1.0"]"#));
    assert_eq!(prop(&c, TIER).as_deref(), Some("source"));
}
