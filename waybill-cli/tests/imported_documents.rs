//! Spec 1958 (#1836): `sbom scan --import-catalogers <FILE>`.
//!
//! Every tree and document is written here with `waybill-fixture-*` names.
//! Scans run offline; test roots are canonicalized (#1977). Plugins are
//! trusted: these tests check that an import joins the scan like a
//! built-in reader, and that a mistake in a document is refused.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

use crate::common;

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use common::archives::{file, gzip, tar};
use common::installed_lib::{component, components, depends_on, prop, row_all_formats, scan_with, source_files, Docs};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

const ID: &str = "waybill-fixture-deps";
const MANIFEST: &str = "deps/waybill-fixture.deps";

// ---------------------------------------------------------------------
// Documents and trees
// ---------------------------------------------------------------------

/// An entry for `pkg:generic/<name>@1.0.0`, recorded in the contrived
/// manifest, with `extra` fields merged in.
fn entry(name: &str, extra: Value) -> Value {
    let mut e = json!({
        "purl": format!("pkg:generic/{name}@1.0.0"), "name": name, "version": "1.0.0",
        "source_path": MANIFEST, "sbom_tier": "source",
    });
    for (k, v) in extra.as_object().unwrap() {
        e[k] = v.clone();
    }
    e
}

fn depends(names: &[&str]) -> Value {
    json!({"depends": names, "depends_ecosystem": "generic"})
}

fn document(id: &str, entries: Vec<Value>) -> Value {
    json!({"schema": "waybill-cataloger-document/v1", "waybill_version": "0.0.0", "cataloger": id, "status": "ran", "entries": entries})
}

fn put(root: &Path, rel: &str, bytes: &[u8]) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, bytes).unwrap();
}

/// A canonicalized root holding the tree `build` writes, and a directory
/// beside it for documents.
fn tree(build: impl Fn(&Path)) -> (tempfile::TempDir, PathBuf, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let base = std::fs::canonicalize(dir.path()).unwrap();
    let root = base.join("waybill-fixture-root");
    let docs = base.join("docs");
    std::fs::create_dir_all(&root).unwrap();
    std::fs::create_dir_all(&docs).unwrap();
    build(&root);
    (dir, root, docs)
}

fn write_doc(dir: &Path, name: &str, doc: &Value) -> PathBuf {
    let p = dir.join(name);
    std::fs::write(&p, serde_json::to_vec_pretty(doc).unwrap()).unwrap();
    p
}

const CARGO_TOML: &str = "[package]\nname = \"waybill-fixture-rs\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n\
[dependencies]\nwaybill-fixture-crate = \"0.3\"\n";

const CARGO_LOCK: &str = "version = 3\n\n[[package]]\nname = \"waybill-fixture-crate\"\nversion = \"0.3.1\"\n\
source = \"registry+https://github.com/rust-lang/crates.io-index\"\n\
checksum = \"0000000000000000000000000000000000000000000000000000000000000000\"\n\n\
[[package]]\nname = \"waybill-fixture-rs\"\nversion = \"0.1.0\"\ndependencies = [\n \"waybill-fixture-crate\",\n]\n";

fn manifest(root: &Path) {
    put(root, MANIFEST, b"project waybill-fixture-app 1.0.0\n");
}

fn crate_and_manifest(root: &Path) {
    put(root, "rs/Cargo.toml", CARGO_TOML.as_bytes());
    put(root, "rs/Cargo.lock", CARGO_LOCK.as_bytes());
    put(root, "rs/src/main.rs", b"fn main() {}\n");
    manifest(root);
}

/// The project, depending on two packages, one with a bare key and a key
/// under the plugin's namespace.
fn project_entries() -> Vec<Value> {
    vec![
        entry("waybill-fixture-app", json!({"role": "main-module", "depends": ["waybill-fixture-one", "waybill-fixture-two"], "depends_ecosystem": "generic"})),
        entry("waybill-fixture-one", json!({"annotations": {"owner": "Ann", "waybill-fixture-deps:team": "core"}})),
        entry("waybill-fixture-two", json!({})),
    ]
}

fn run(how: &str, target: &Path, extra: &[&str]) -> Output {
    let home = tempfile::tempdir().unwrap();
    let out = tempfile::tempdir().unwrap();
    Command::new(common::bin())
        .env("HOME", home.path())
        .env("NO_COLOR", "1")
        .args(["--offline", "sbom", "scan", how])
        .arg(target)
        .args(["--no-deep-hash", "--format", "cyclonedx-json", "--output"])
        .arg(out.path().join("o.cdx.json"))
        .args(extra)
        .output()
        .unwrap()
}

fn import(doc: &Path) -> [String; 2] {
    ["--import-catalogers".to_string(), doc.to_string_lossy().into_owned()]
}

fn scan_importing(root: &Path, docs: &[&Path], extra: &[&str]) -> Docs {
    let mut args: Vec<String> = docs.iter().flat_map(|d| import(d)).collect();
    args.extend(extra.iter().map(|s| s.to_string()));
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    scan_with("--path", root, &refs)
}

fn purls(docs: &Docs) -> std::collections::BTreeSet<String> {
    row_all_formats(docs, "A1")
}

/// A row's values in all three formats (which must agree), JSON strings
/// decoded.
fn values(docs: &Docs, row: &str) -> std::collections::BTreeSet<String> {
    row_all_formats(docs, row)
        .into_iter()
        .map(|v| serde_json::from_str::<String>(&v).unwrap_or(v))
        .collect()
}

// ---------------------------------------------------------------------
// US1: add components waybill cannot read itself
// ---------------------------------------------------------------------

#[test]
fn s1958_us1_imported_entries_join_the_scan() {
    let (_d, root, dir) = tree(crate_and_manifest);
    let mut entries = project_entries();
    // The cargo lockfile's dependency, imported too: one component.
    entries.push(json!({"purl": "pkg:cargo/waybill-fixture-crate@0.3.1", "name": "waybill-fixture-crate", "version": "0.3.1", "source_path": MANIFEST}));
    let doc = write_doc(&dir, "deps.json", &document(ID, entries));
    let docs = scan_importing(&root, &[&doc], &[]);

    let all = purls(&docs);
    for p in ["pkg:generic/waybill-fixture-app@1.0.0", "pkg:generic/waybill-fixture-one@1.0.0", "pkg:generic/waybill-fixture-two@1.0.0", "pkg:cargo/waybill-fixture-crate@0.3.1"] {
        assert!(all.contains(p), "{p} missing: {all:?}");
    }
    let merged = components(&docs.cdx).into_iter().filter(|c| c["purl"] == "pkg:cargo/waybill-fixture-crate@0.3.1").count();
    assert_eq!(merged, 1, "the imported and the built-in finding were not merged");

    let one = component(&docs.cdx, "pkg:generic/waybill-fixture-one@1.0.0").unwrap();
    assert_eq!(prop(one, "waybill-fixture-deps:owner"), Some("Ann"), "a bare key goes under the id");
    assert_eq!(prop(one, "waybill-fixture-deps:team"), Some("core"));
    assert_eq!(prop(one, "owner"), None);
    for (format, text) in [("SPDX 2.3", docs.spdx23.to_string()), ("SPDX 3", docs.spdx3.to_string())] {
        assert!(text.contains("waybill-fixture-deps:owner") && text.contains("waybill-fixture-deps:team"), "{format}");
    }
    let mut app_deps = depends_on(&docs.cdx, "pkg:generic/waybill-fixture-app@1.0.0");
    app_deps.sort();
    assert_eq!(app_deps, ["pkg:generic/waybill-fixture-one@1.0.0", "pkg:generic/waybill-fixture-two@1.0.0"]);

    let digest = data_encoding::HEXLOWER.encode(&Sha256::digest(std::fs::read(&doc).unwrap()));
    let line = docs.stderr.lines().find(|l| l.contains("importing cataloger document")).unwrap_or_else(|| panic!("no WARN line: {}", docs.stderr));
    for part in [doc.to_string_lossy().as_ref(), "as cataloger waybill-fixture-deps", &format!("(sha256 {digest})"), "not produced by waybill"] {
        assert!(line.contains(part), "{part:?} not in {line}");
    }
}

/// FR-009a: the imported main module is chosen by the same rules as a
/// built-in one. Beside the cargo crate it gets what a cargo crate beside
/// an npm package gets (research R6, corrected).
#[test]
fn s1958_us1_an_imported_main_module_follows_the_root_rules() {
    let (_a, alone, dir) = tree(manifest);
    let doc = write_doc(&dir, "deps.json", &document(ID, project_entries()));
    let docs = scan_importing(&alone, &[&doc], &[]);
    assert_eq!(docs.cdx["metadata"]["component"]["purl"], "pkg:generic/waybill-fixture-app@1.0.0");
    assert_eq!(values(&docs, "C104"), ["complete".to_string()].into(), "its packages hang from it");

    let (_b, beside, dir) = tree(crate_and_manifest);
    let doc = write_doc(&dir, "deps.json", &document(ID, project_entries()));
    let imported = scan_importing(&beside, &[&doc], &[]);
    let (_c, builtin, _) = tree(|root| {
        crate_and_manifest(root);
        put(root, "web/package.json", br#"{"name":"waybill-fixture-web","version":"1.0.0"}"#);
        put(
            root,
            "web/package-lock.json",
            br#"{"name":"waybill-fixture-web","version":"1.0.0","lockfileVersion":3,"requires":true,"packages":{"":{"name":"waybill-fixture-web","version":"1.0.0"}}}"#,
        );
    });
    let pair = scan_with("--path", &builtin, &[]);
    assert_eq!(values(&imported, "C69"), values(&pair, "C69"));
}

/// FR-011: the scope pass and graph completeness apply to imported entries.
/// `x` declares no scope; reached only through a development entry, the
/// pass gives it development scope. Control: a runtime entry also reaches
/// it, and it stays runtime.
#[test]
fn s1958_us1_the_scope_pass_and_graph_completeness_apply() {
    let build = |control: bool| {
        let mut app = vec!["waybill-fixture-dev"];
        let mut entries = vec![
            entry("waybill-fixture-dev", json!({"lifecycle_scope": "development", "depends": ["waybill-fixture-x"], "depends_ecosystem": "generic"})),
            entry("waybill-fixture-x", json!({})),
            entry("waybill-fixture-lone", json!({})),
        ];
        if control {
            app.extend(["waybill-fixture-run", "waybill-fixture-lone"]);
            entries.push(entry("waybill-fixture-run", depends(&["waybill-fixture-x"])));
        }
        entries.push(entry("waybill-fixture-app", json!({"role": "main-module", "depends": app, "depends_ecosystem": "generic"})));
        entries
    };
    let (_a, root, dir) = tree(manifest);
    let doc = write_doc(&dir, "deps.json", &document(ID, build(false)));
    let docs = scan_importing(&root, &[&doc], &[]);
    let x = component(&docs.cdx, "pkg:generic/waybill-fixture-x@1.0.0").unwrap();
    assert_eq!(x["scope"], "excluded");
    assert_eq!(prop(x, "waybill:lifecycle-scope-derivation"), Some("transitive"));
    assert!(values(&docs, "C62").contains("transitive"));
    assert_eq!(values(&docs, "C104"), ["partial".to_string()].into(), "lone is unreachable");

    let doc = write_doc(&dir, "control.json", &document(ID, build(true)));
    let control = scan_importing(&root, &[&doc], &[]);
    let x = component(&control.cdx, "pkg:generic/waybill-fixture-x@1.0.0").unwrap();
    assert!(x.get("scope").is_none_or(|s| s != "excluded"), "{x}");
    assert!(!values(&control, "C62").contains("transitive"));
    assert_eq!(values(&control, "C104"), ["complete".to_string()].into());
}

#[test]
fn s1958_us1_an_import_is_refused_with_no_package_db() {
    let (_a, root, dir) = tree(manifest);
    let doc = write_doc(&dir, "deps.json", &document(ID, project_entries()));
    let o = run("--path", &root, &["--no-package-db", "--import-catalogers", doc.to_str().unwrap()]);
    let err = String::from_utf8_lossy(&o.stderr);
    assert_eq!(o.status.code(), Some(1), "{err}");
    assert!(err.contains("--import-catalogers cannot be used with --no-package-db"), "{err}");
}

#[test]
fn s1958_us1_split_gives_the_imported_project_its_document() {
    let (_a, root, dir) = tree(crate_and_manifest);
    let doc = write_doc(&dir, "deps.json", &document(ID, project_entries()));
    let out = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let o = Command::new(common::bin())
        .env("HOME", home.path())
        .args(["--offline", "sbom", "scan", "--path"])
        .arg(&root)
        .args(["--no-deep-hash", "--split", "--format", "cyclonedx-json", "--output-dir"])
        .arg(out.path())
        .arg("--import-catalogers")
        .arg(&doc)
        .output()
        .unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let roots: Vec<String> = std::fs::read_dir(out.path())
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "json") && p.file_name().is_some_and(|n| n != "split-manifest.json"))
        .map(|p| {
            let v: Value = serde_json::from_slice(&std::fs::read(p).unwrap()).unwrap();
            v["metadata"]["component"]["purl"].as_str().unwrap_or_default().to_string()
        })
        .collect();
    assert!(roots.iter().any(|r| r == "pkg:generic/waybill-fixture-app@1.0.0"), "{roots:?}");
}

/// Paths resolve under the image's root filesystem.
#[test]
fn s1958_us1_an_image_scan() {
    let (_img, image) = common::synthetic_image::build_synthetic_image(&[common::synthetic_image::ImageFile {
        path: MANIFEST,
        content: b"project waybill-fixture-app 1.0.0\n".to_vec(),
    }]);
    let dir = tempfile::tempdir().unwrap();
    let doc = write_doc(dir.path(), "deps.json", &document(ID, project_entries()));
    let docs = scan_with("--image", &image, &import(&doc).iter().map(String::as_str).collect::<Vec<_>>());
    let one = component(&docs.cdx, "pkg:generic/waybill-fixture-one@1.0.0").unwrap();
    assert_eq!(source_files(one), [MANIFEST]);
}

/// FR-013: an opened archive's member scan does not import again.
#[test]
fn s1958_us1_archive_members_do_not_import() {
    let (_a, root, dir) = tree(|root| {
        manifest(root);
        put(root, "waybill-fixture-bundle.tar.gz", &gzip(&tar(&[file("inner/README", b"waybill-fixture\n")])));
    });
    let doc = write_doc(&dir, "deps.json", &document(ID, project_entries()));
    let docs = scan_importing(&root, &[&doc], &[]);
    let ones: Vec<&Value> = components(&docs.cdx).into_iter().filter(|c| c["name"] == "waybill-fixture-one").collect();
    assert_eq!(ones.len(), 1);
    let files = source_files(ones[0]);
    assert!(files.iter().all(|f| !f.contains("!/")), "{files:?}");
    assert!(docs.cdx.to_string().contains("waybill-fixture-bundle.tar.gz"), "control: the archive was seen");
}

/// Edge cases: an empty document runs and finds nothing; two entries with
/// one purl in one document become one component.
#[test]
fn s1958_us1_empty_documents_and_duplicate_entries() {
    let (_a, root, dir) = tree(manifest);
    let empty = write_doc(&dir, "empty.json", &document("waybill-fixture-empty", vec![]));
    let mut entries = project_entries();
    entries.push(entry("waybill-fixture-two", json!({})));
    let doc = write_doc(&dir, "deps.json", &document(ID, entries));
    let dump = dir.join("dump");
    let docs = scan_importing(&root, &[&empty, &doc], &["--dump-catalogers", dump.to_str().unwrap()]);
    let twos = components(&docs.cdx).into_iter().filter(|c| c["name"] == "waybill-fixture-two").count();
    assert_eq!(twos, 1);
    let dumped: Value = serde_json::from_slice(&std::fs::read(dump.join("waybill-fixture-empty.json")).unwrap()).unwrap();
    assert_eq!(dumped["status"], "ran");
    assert!(dumped.get("entries").is_none());
}

// ---------------------------------------------------------------------
// US2: a bad document is refused before anything is written
// ---------------------------------------------------------------------

/// One refusal: exit 1, every `says` in the message, and neither the SBOM
/// nor the dump directory written (FR-002, SC-002).
fn assert_refused(case: &str, root: &Path, files: &[PathBuf], extra: &[&str], says: &[&str]) {
    let out = tempfile::tempdir().unwrap();
    let sbom = out.path().join("o.cdx.json");
    let dump = out.path().join("dump");
    let home = tempfile::tempdir().unwrap();
    let mut cmd = Command::new(common::bin());
    cmd.env("HOME", home.path())
        .env("NO_COLOR", "1")
        .args(["--offline", "sbom", "scan", "--path"])
        .arg(root)
        .args(["--no-deep-hash", "--format", "cyclonedx-json", "--output"])
        .arg(&sbom)
        .arg("--dump-catalogers")
        .arg(&dump)
        .args(extra);
    for f in files {
        cmd.arg("--import-catalogers").arg(f);
    }
    let o = cmd.output().unwrap();
    let err = String::from_utf8_lossy(&o.stderr);
    assert_eq!(o.status.code(), Some(1), "{case}: {err}");
    for s in says {
        assert!(err.contains(s), "{case}: {s:?} not in {err}");
    }
    assert!(!sbom.exists(), "{case}: an SBOM was written");
    assert!(!dump.exists(), "{case}: the dump directory was created");
}

#[test]
fn s1958_us2_every_mistake_is_refused_before_anything_is_written() {
    let (_a, root, dir) = tree(manifest);
    let good = || document(ID, project_entries());
    let with_entry = |field: &str, value: Value| {
        let mut d = good();
        d["entries"][1][field] = value;
        d
    };
    let doc = |name: &str, value: &Value| write_doc(&dir, name, value);

    // The contract's rows, in order.
    let ok = doc("ok.json", &good());
    assert_refused("no-package-db", &root, std::slice::from_ref(&ok), &["--no-package-db"], &["--no-package-db"]);
    assert_refused("missing", &root, &[dir.join("waybill-fixture-absent.json")], &[], &["waybill-fixture-absent.json", "cannot read"]);

    let huge = dir.join("huge.json");
    std::fs::File::create(&huge).unwrap().set_len(64 * 1024 * 1024 + 1).unwrap();
    assert_refused("over the limit", &root, &[huge], &[], &["huge.json", "67108864"]);

    let not_json = dir.join("not-json.json");
    std::fs::write(&not_json, b"{ not json").unwrap();
    assert_refused("not JSON", &root, &[not_json], &[], &["not-json.json", "line"]);
    assert_refused("unknown field", &root, &[doc("unknown.json", &with_entry("waybill-fixture-extra", json!(1)))], &[], &["unknown.json", "unknown field", "waybill-fixture-extra"]);

    let mut v0 = good();
    v0["schema"] = json!("waybill-cataloger-document/v0");
    assert_refused("v0", &root, &[doc("v0.json", &v0)], &[], &["v0.json", "moved to waybill-cataloger-document/v1"]);

    let mut lost = good();
    lost["status"] = json!("lost");
    assert_refused("status", &root, &[doc("lost.json", &lost)], &[], &["lost.json", "status must be \"ran\""]);

    let mut records = good();
    records["records"] = json!([{"reason": "deselected"}]);
    assert_refused("records", &root, &[doc("records.json", &records)], &[], &["records.json", "records is not empty"]);
    assert_refused(
        "process_state",
        &root,
        &[doc("state.json", &with_entry("process_state", json!({"waybill:manifest-dir": "path+file://."})))],
        &[],
        &["state.json", "entries[1] (pkg:generic/waybill-fixture-one@1.0.0)", "process_state"],
    );

    for (id, says) in [("Bad Id", "must match"), ("cargo", "built-in"), ("waybill", "reserved"), ("cdx", "reserved"), ("spdx", "reserved")] {
        let mut d = good();
        d["cataloger"] = json!(id);
        assert_refused(id, &root, &[doc("id.json", &d)], &[], &["id.json", says]);
    }
    let second = doc("second.json", &good());
    assert_refused("repeated id", &root, &[ok.clone(), second], &[], &["ok.json", "second.json", "waybill-fixture-deps"]);

    for key in ["waybill:source-mechanism", "other:team"] {
        assert_refused(key, &root, &[doc("key.json", &with_entry("annotations", json!({key: "v"})))], &[], &["key.json", "entries[1]", key]);
    }
    for path in ["/abs/waybill-fixture.deps", "../waybill-fixture.deps", "outside-scan-root:waybill-fixture.deps"] {
        assert_refused(path, &root, &[doc("path.json", &with_entry("source_path", json!(path)))], &[], &["path.json", "entries[1]", path]);
    }
    for (field, value, says) in [
        // A type's own refusal gives the position, not the value.
        ("purl", json!("not-a-purl"), "invalid PURL"),
        ("parent_purl", json!("not a purl"), "parent_purl"),
        ("sbom_tier", json!("waybill-fixture-tier"), "waybill-fixture-tier"),
        ("hashes", json!([{"algorithm": "sha256", "value": "not-hex"}]), "invalid hex string"),
    ] {
        assert_refused(field, &root, &[doc("value.json", &with_entry(field, value))], &[], &["value.json", says]);
    }
}

// ---------------------------------------------------------------------
// US3: a reader of the SBOM can tell what was imported
// ---------------------------------------------------------------------

fn sha256_of(p: &Path) -> String {
    data_encoding::HEXLOWER.encode(&Sha256::digest(std::fs::read(p).unwrap()))
}

#[test]
fn s1958_us3_provenance_in_three_formats() {
    let (_a, root, dir) = tree(crate_and_manifest);
    let mut entries = project_entries();
    entries.push(json!({"purl": "pkg:cargo/waybill-fixture-crate@0.3.1", "name": "waybill-fixture-crate", "version": "0.3.1", "source_path": MANIFEST}));
    let first = write_doc(&dir, "deps.json", &document(ID, entries));
    // A second import, named first on the command line, of one of the same
    // packages: C326 is sorted by cataloger, and C325 names both.
    let second = write_doc(&dir, "aaa.json", &document("waybill-fixture-aaa", vec![entry("waybill-fixture-two", json!({}))]));
    let docs = scan_importing(&root, &[&second, &first], &["--catalogers=-npm"]);

    let by = |cataloger: &str, file: &Path| json!({"cataloger": cataloger, "sha256": sha256_of(file)});
    let c325 = |purl: &str| -> Option<Value> {
        component(&docs.cdx, purl).and_then(|c| prop(c, "waybill:imported-by")).map(|v| serde_json::from_str(v).unwrap())
    };
    for purl in ["pkg:generic/waybill-fixture-app@1.0.0", "pkg:generic/waybill-fixture-one@1.0.0", "pkg:cargo/waybill-fixture-crate@0.3.1"] {
        assert_eq!(c325(purl), Some(json!([by(ID, &first)])), "{purl}");
    }
    let mut both = vec![by(ID, &first), by("waybill-fixture-aaa", &second)];
    both.sort_by_key(|v| v.to_string());
    assert_eq!(c325("pkg:generic/waybill-fixture-two@1.0.0"), Some(Value::Array(both)), "merged: both imports named");
    assert_eq!(c325("pkg:cargo/waybill-fixture-rs@0.1.0"), None, "a built-in component names no import");
    assert!(!row_all_formats(&docs, "C325").is_empty(), "the three formats agree on C325");

    let metadata = |key: &str| -> Value {
        let props = docs.cdx["metadata"]["properties"].as_array().unwrap();
        let v = props.iter().find(|p| p["name"] == key).unwrap_or_else(|| panic!("no {key}"));
        serde_json::from_str(v["value"].as_str().unwrap()).unwrap()
    };
    assert_eq!(metadata("waybill:imported-documents"), json!([by("waybill-fixture-aaa", &second), by(ID, &first)]));
    assert_eq!(row_all_formats(&docs, "C326").len(), 2, "the three formats agree on C326");

    let c256 = metadata("waybill:catalogers-selected");
    assert_eq!(c256["added"], json!(["waybill-fixture-aaa", "waybill-fixture-deps"]));
    assert_eq!(c256["deselected"], json!(["npm"]));
}

#[test]
fn s1958_us3_without_an_import_nothing_is_added() {
    let (_a, root, _dir) = tree(crate_and_manifest);
    let docs = scan_with("--path", &root, &[]);
    for row in ["C325", "C326", "C256"] {
        assert!(row_all_formats(&docs, row).is_empty(), "{row}");
    }
}

#[test]
fn s1958_us3_the_dump_holds_the_imported_cataloger() {
    let (_a, root, dir) = tree(manifest);
    let doc = write_doc(&dir, "deps.json", &document(ID, project_entries()));
    let dump = dir.join("dump");
    scan_importing(&root, &[&doc], &["--dump-catalogers", dump.to_str().unwrap()]);
    let dumped: Value = serde_json::from_slice(&std::fs::read(dump.join(format!("{ID}.json"))).unwrap()).unwrap();
    assert_eq!(dumped["status"], "ran");
    assert_eq!(dumped["entries"].as_array().unwrap().len(), 3);
    let app = dumped["entries"].as_array().unwrap().iter().find(|e| e["name"] == "waybill-fixture-app").unwrap();
    assert_eq!(app["role"], "main-module");
}
