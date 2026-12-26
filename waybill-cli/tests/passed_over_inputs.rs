//! Spec 2004: what a scan passes over (#2040, #2077). Trees built in code, as
//! the spec's probe builds them. Synthetic names only.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

use crate::common;

use std::path::Path;
use std::process::Command;

use serde_json::Value;

struct Scan {
    cdx: Value,
    spdx2: Value,
    spdx3: Value,
}

fn put(root: &Path, rel: &str, text: &str) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

const NPM_MANIFEST: &str = r#"{"name":"waybill-fixture-app","version":"1.0.0","dependencies":{"is-number":"7.0.0"}}"#;
const NPM_LOCK: &str = r#"{"name":"waybill-fixture-app","version":"1.0.0","lockfileVersion":3,"requires":true,"packages":{"":{"name":"waybill-fixture-app","version":"1.0.0","dependencies":{"is-number":"7.0.0"}},"node_modules/is-number":{"version":"7.0.0","resolved":"https://registry.npmjs.org/is-number/-/is-number-7.0.0.tgz","integrity":"sha512-41Cifkg6e8TylSpdtTpeLVMqvSBEVzTttHvERD741+pnZ8ANv0004MRL43QKPDlK9cGvNp6NZWZUBlbGXYxxng=="}}}"#;

fn npm(root: &Path, dir: &str) {
    put(root, &format!("{dir}/package.json"), NPM_MANIFEST);
    put(root, &format!("{dir}/package-lock.json"), NPM_LOCK);
}

/// An `--offline` scan of `root` in all three formats, with a fresh `HOME`
/// and waybill's caches at an empty directory.
fn scan(root: &Path, extra: &[&str]) -> Scan {
    let d = tempfile::tempdir().unwrap();
    for sub in ["home", "config", "empty", "out", "cwd"] {
        std::fs::create_dir_all(d.path().join(sub)).unwrap();
    }
    let out = |f: &str| d.path().join("out").join(f);
    let o = Command::new(common::bin())
        .env("HOME", d.path().join("home"))
        .env("XDG_CONFIG_HOME", d.path().join("config"))
        .env_remove("XDG_CACHE_HOME")
        .env("WAYBILL_DEPS_DEV_CACHE_DIR", d.path().join("empty"))
        .env("WAYBILL_STACK_SNAPSHOT_CACHE", d.path().join("empty"))
        .env("WAYBILL_NIXPKGS_CACHE", d.path().join("empty"))
        .env("WAYBILL_IDENTITY_CACHE_DIR", d.path().join("empty"))
        .env("WAYBILL_FIXED_TIMESTAMP", "2026-01-01T00:00:00Z")
        .current_dir(d.path().join("cwd"))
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
    let read = |f: &str| -> Value { serde_json::from_str(&std::fs::read_to_string(out(f)).unwrap()).unwrap() };
    Scan { cdx: read("o.cdx.json"), spdx2: read("o.spdx.json"), spdx3: read("o.spdx3.json") }
}

/// The value of a document row in one format: the CycloneDX property, or the
/// `value` of the SPDX annotation envelope, as compact JSON when not a string.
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

/// One row, the same in all three formats.
fn row3(s: &Scan, name: &str) -> Option<String> {
    let [a, b, c] = [&s.cdx, &s.spdx2, &s.spdx3].map(|d| row(d, name));
    assert_eq!((&a, &a), (&b, &c), "{name} differs across formats");
    a
}

const C104: &str = "waybill:graph-completeness";
const C105: &str = "waybill:graph-completeness-reason";
const C255: &str = "waybill:cataloger-failures";
const C348: &str = "waybill:inputs-without-reader";

/// The CycloneDX root's own dependency claim (the record whose
/// `dependencies` is the subject alone).
fn root_claim(cdx: &Value) -> String {
    let subject = cdx["metadata"]["component"]["bom-ref"].as_str().unwrap();
    cdx["compositions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["dependencies"].as_array().is_some_and(|d| d.len() == 1 && d[0] == subject))
        .map(|c| c["aggregate"].as_str().unwrap().to_string())
        .unwrap()
}

/// FR-001, FR-003: a project under `build/` is named in C255 with its
/// reader, and the empty document is `unknown`, not `complete`. The same
/// project under `tools/` is read: the control.
#[test]
fn a_project_under_a_skipped_directory_is_named() {
    let t = tempfile::tempdir().unwrap();
    npm(t.path(), "build/app");
    let s = scan(t.path(), &[]);
    assert_eq!(
        row3(&s, C255).as_deref(),
        Some(r#"[{"cataloger":"npm","file":"build/app/package-lock.json","reason":"directory-skipped"},{"cataloger":"npm","file":"build/app/package.json","reason":"directory-skipped"}]"#)
    );
    assert_eq!(row3(&s, C104).as_deref(), Some("unknown"));
    assert_eq!(row3(&s, C105).as_deref(), Some("inputs-in-skipped-directories: npm"));

    let c = tempfile::tempdir().unwrap();
    npm(c.path(), "tools/app");
    let s = scan(c.path(), &[]);
    assert_eq!(row3(&s, C255), None, "control");
    assert_eq!(row3(&s, C104).as_deref(), Some("complete"), "control");
}

/// FR-003, D4: beside a project that was read, the skipped one makes the
/// document `partial` and withdraws the root's own claim; the subject stays
/// the project that was read; `--fail-on-lost-reader` does not count it.
#[test]
fn a_skipped_project_beside_a_read_one_is_partial() {
    let t = tempfile::tempdir().unwrap();
    npm(t.path(), "app");
    put(t.path(), "dist/other/requirements.txt", "requests==2.32.3\n");
    let s = scan(t.path(), &["--fail-on-lost-reader"]);
    assert_eq!(row3(&s, C104).as_deref(), Some("partial"));
    assert!(row3(&s, C105).unwrap().contains("inputs-in-skipped-directories: pip"), "{:?}", row3(&s, C105));
    assert_eq!(s.cdx["metadata"]["component"]["purl"], "pkg:npm/waybill-fixture-app@1.0.0", "the subject");
    assert_eq!(root_claim(&s.cdx), "incomplete");
}

/// D7: a CMake build tree and a cargo target directory are output, and their
/// generated manifests are not listed.
#[test]
fn a_build_tree_is_not_looked_into() {
    let t = tempfile::tempdir().unwrap();
    npm(t.path(), ".");
    put(t.path(), "build/CMakeCache.txt", "");
    put(t.path(), "build/_deps/x-subbuild/CMakeLists.txt", "project(x-populate NONE)\n");
    put(t.path(), "target/CACHEDIR.TAG", "Signature: 8a477f597d28d172789f06886806bc55\n");
    put(t.path(), "target/package/waybill-fixture-x-0.1.0/Cargo.toml", "[package]\nname = \"waybill-fixture-x\"\nversion = \"0.1.0\"\n");
    let s = scan(t.path(), &[]);
    assert_eq!(row3(&s, C255), None);
    assert_eq!(row3(&s, C104).as_deref(), Some("complete"));
}

/// FR-002, FR-003: inputs no reader reads are listed by kind in all three
/// formats; the document is `partial`, and the root's own claim is
/// withdrawn. A `setup.py` that is not a packaging file and a `Pipfile` with
/// its lock are not listed, and since spec 2012 (#2076, #2125) neither is a
/// packaging `setup.py` or a `Pipfile`: the pip reader reads them
/// (`tests/setuptools_and_pipfile.rs`).
#[test]
fn inputs_without_reader_are_listed() {
    let t = tempfile::tempdir().unwrap();
    npm(t.path(), ".");
    put(t.path(), "svc/docker-compose.yml", "services:\n  db:\n    image: postgres:16\n");
    put(t.path(), "web/configure.ac", "AC_INIT\n");
    put(t.path(), "py/setup.py", "from setuptools import setup\nsetup(name=\"waybill-fixture-sp\")\n");
    put(t.path(), "lib/modules/setup.py", "def main():\n    pass\n");
    put(t.path(), "locked/Pipfile", "[packages]\n");
    put(t.path(), "locked/Pipfile.lock", r#"{"_meta":{},"default":{},"develop":{}}"#);
    let s = scan(t.path(), &[]);
    assert_eq!(
        row3(&s, C348).as_deref(),
        Some(r#"[{"file":"web/configure.ac","kind":"autotools"},{"file":"svc/docker-compose.yml","kind":"compose"}]"#)
    );
    assert_eq!(row3(&s, C104).as_deref(), Some("partial"));
    assert!(
        row3(&s, C105).unwrap().ends_with("inputs-without-reader: autotools, compose"),
        "{:?}",
        row3(&s, C105)
    );
    assert_eq!(root_claim(&s.cdx), "incomplete");

    let c = tempfile::tempdir().unwrap();
    npm(c.path(), ".");
    let s = scan(c.path(), &[]);
    assert_eq!(row3(&s, C348), None, "control");
    assert_eq!(root_claim(&s.cdx), "complete", "control");
}

/// D1: inside a skipped directory, installed content is not looked into;
/// of the dot-directories, the ones the manifest readers enter are.
#[test]
fn the_walk_opens_only_what_it_should() {
    let t = tempfile::tempdir().unwrap();
    npm(t.path(), ".");
    put(t.path(), "build/app/node_modules/waybill-fixture-x/package.json", r#"{"name":"waybill-fixture-x","version":"1.0.0"}"#);
    put(t.path(), "vendor/waybill-fixture-y/composer.json", "{}");
    put(t.path(), ".git/compose.yaml", "services: {}\n");
    put(t.path(), ".devcontainer/compose.yaml", "services: {}\n");
    let s = scan(t.path(), &[]);
    assert_eq!(row3(&s, C255), None);
    assert_eq!(row3(&s, C348).as_deref(), Some(r#"[{"file":".devcontainer/compose.yaml","kind":"compose"}]"#));
}

/// FR-002: an excluded directory's inputs are not listed.
#[test]
fn an_excluded_input_is_not_listed() {
    let t = tempfile::tempdir().unwrap();
    npm(t.path(), ".");
    put(t.path(), "keep/configure.ac", "AC_INIT\n");
    put(t.path(), "drop/configure.ac", "AC_INIT\n");
    let s = scan(t.path(), &["--exclude-path", "drop"]);
    assert_eq!(row3(&s, C348).as_deref(), Some(r#"[{"file":"keep/configure.ac","kind":"autotools"}]"#));
}

/// D4: a skipped file never withdraws the subject. With two projects
/// (`app/` and `app/sub/`) the subject is chosen by the longest common
/// prefix, the root selection a lost project withdraws (spec 1695); a file
/// under `dist/` outside `app/` leaves it.
#[test]
fn a_skipped_file_does_not_withdraw_the_subject() {
    let t = tempfile::tempdir().unwrap();
    npm(t.path(), "app");
    put(t.path(), "app/sub/pyproject.toml", "[project]\nname = \"waybill-fixture-sub\"\nversion = \"0.1.0\"\ndependencies = []\n");
    let control = scan(t.path(), &[]);
    put(t.path(), "dist/other/requirements.txt", "requests==2.32.3\n");
    let s = scan(t.path(), &[]);
    assert!(row3(&s, C105).unwrap().contains("inputs-in-skipped-directories: pip"), "{:?}", row3(&s, C105));
    assert_eq!(s.cdx["metadata"]["component"]["purl"], control.cdx["metadata"]["component"]["purl"], "the subject");
    assert_eq!(s.cdx["metadata"]["component"]["purl"], "pkg:npm/waybill-fixture-app@1.0.0", "control: chosen, not the placeholder");
}

/// A docker-save tarball with one layer holding these files.
fn image(files: &[(&str, &str)]) -> (std::path::PathBuf, tempfile::TempDir) {
    use std::io::Write;
    let tar_of = |entries: &[(&str, &[u8])]| -> Vec<u8> {
        let mut bytes = Vec::new();
        {
            let mut t = tar::Builder::new(&mut bytes);
            for (path, body) in entries {
                let mut h = tar::Header::new_ustar();
                h.set_path(path).unwrap();
                h.set_size(body.len() as u64);
                h.set_mode(0o644);
                h.set_cksum();
                t.append(&h, *body).unwrap();
            }
            t.finish().unwrap();
        }
        bytes
    };
    let layer_entries: Vec<(&str, &[u8])> = files.iter().map(|(p, b)| (*p, b.as_bytes())).collect();
    let layer = tar_of(&layer_entries);
    let manifest = r#"[{"Config":"config.json","RepoTags":["docker.io/example/waybill-fixture-image:v1"],"Layers":["layer0/layer.tar"]}]"#;
    let outer = tar_of(&[("manifest.json", manifest.as_bytes()), ("layer0/layer.tar", layer.as_slice())]);
    let td = tempfile::tempdir().unwrap();
    let path = td.path().join("img.tar");
    std::fs::File::create(&path).unwrap().write_all(&outer).unwrap();
    (path, td)
}

/// D6: an image scan lists neither record: it applies no skip set, and its
/// files are installed packages, not a project's inputs.
#[test]
fn an_image_scan_lists_neither_record() {
    let (img, _t) = image(&[
        ("etc/os-release", "NAME=\"Debian\"\nID=debian\nVERSION_ID=\"12\"\n"),
        ("opt/app/deno.json", "{}"),
        ("opt/app/docker-compose.yml", "services: {}\n"),
        ("srv/build/app/Cargo.toml", "[package]\nname = \"waybill-fixture-x\"\nversion = \"0.1.0\"\n"),
    ]);
    let d = tempfile::tempdir().unwrap();
    let out = d.path().join("o.cdx.json");
    let o = Command::new(common::bin())
        .env("HOME", d.path())
        .arg("--offline")
        .args(["sbom", "scan", "--image"])
        .arg(&img)
        .args(["--no-deep-hash", "--format", "cyclonedx-json", "--output"])
        .arg(format!("cyclonedx-json={}", out.display()))
        .output()
        .unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let cdx: Value = serde_json::from_str(&std::fs::read_to_string(&out).unwrap()).unwrap();
    assert_eq!(row(&cdx, C348), None);
    assert!(!row(&cdx, C255).unwrap_or_default().contains("directory-skipped"), "{:?}", row(&cdx, C255));
}


/// Spec 2015: a Deno project under a skipped directory is recorded as
/// skipped, by the reader that would read it.
#[test]
fn a_deno_project_under_a_skipped_directory_is_recorded() {
    let t = tempfile::tempdir().unwrap();
    npm(t.path(), ".");
    put(t.path(), "build/app/deno.json", "{}");
    let s = scan(t.path(), &[]);
    assert_eq!(row3(&s, C255).as_deref(), Some(r#"[{"cataloger":"deno","file":"build/app/deno.json","reason":"directory-skipped"}]"#));
}
