//! Spec 1960 (#1990): imported documents supply relationships, path claims
//! and document facts.
//!
//! Every tree and document is written here with `waybill-fixture-*` names.
//! Scans run offline; test roots are canonicalized (#1977). Plugins are
//! trusted: these tests check that what an import supplies joins the scan,
//! and that a mistake in a document is refused. The same CBOM-shaped
//! document run as a plugin is in `plugin_runs.rs`.
#![allow(clippy::unwrap_used)]

use crate::common;

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use common::installed_lib::{component, components, elf_shared_lib, prop, row_all_formats, scan_with, Docs};
use serde_json::{json, Value};

const ID: &str = "waybill-fixture-graph";
const MANIFEST: &str = "deps/waybill-fixture.deps";
const APP: &str = "pkg:generic/waybill-fixture-app@1.0.0";
const LIB: &str = "pkg:generic/waybill-fixture-lib@1.0.0";
const API: &str = "pkg:generic/waybill-fixture-api@1.0.0";
const CRATE: &str = "pkg:cargo/waybill-fixture-crate@0.3.1";

// ---------------------------------------------------------------------
// Documents and trees
// ---------------------------------------------------------------------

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

fn app(depends: &[&str]) -> Value {
    entry("waybill-fixture-app", json!({"role": "main-module", "depends": depends, "depends_ecosystem": "generic"}))
}

fn rel(from: &str, to: &str, kind: &str) -> Value {
    json!({"from": from, "to": to, "type": kind})
}

fn document(id: &str, entries: Vec<Value>, relationships: Vec<Value>) -> Value {
    json!({
        "schema": "waybill-cataloger-document/v1", "waybill_version": "0.0.0", "cataloger": id, "status": "ran",
        "entries": entries, "relationships": relationships,
    })
}

fn put(root: &Path, rel: &str, bytes: &[u8]) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, bytes).unwrap();
}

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

fn manifest(root: &Path) {
    put(root, MANIFEST, b"project waybill-fixture-app 1.0.0\n");
}

const CARGO_TOML: &str = "[package]\nname = \"waybill-fixture-rs\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n\
[dependencies]\nwaybill-fixture-crate = \"0.3\"\n";

const CARGO_LOCK: &str = "version = 3\n\n[[package]]\nname = \"waybill-fixture-crate\"\nversion = \"0.3.1\"\n\
source = \"registry+https://github.com/rust-lang/crates.io-index\"\n\
checksum = \"0000000000000000000000000000000000000000000000000000000000000000\"\n\n\
[[package]]\nname = \"waybill-fixture-rs\"\nversion = \"0.1.0\"\ndependencies = [\n \"waybill-fixture-crate\",\n]\n";

fn crate_and_manifest(root: &Path) {
    put(root, "rs/Cargo.toml", CARGO_TOML.as_bytes());
    put(root, "rs/Cargo.lock", CARGO_LOCK.as_bytes());
    put(root, "rs/src/main.rs", b"fn main() {}\n");
    manifest(root);
}

fn import_args(docs: &[&Path], extra: &[&str]) -> Vec<String> {
    let mut args: Vec<String> = Vec::new();
    for d in docs {
        args.push("--import-catalogers".to_string());
        args.push(d.to_string_lossy().into_owned());
    }
    args.extend(extra.iter().map(|s| s.to_string()));
    args
}

fn scan_importing(root: &Path, docs: &[&Path], extra: &[&str]) -> Docs {
    let args = import_args(docs, extra);
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    scan_with("--path", root, &refs)
}

/// A scan expected to fail: its output, for the status and message.
fn run(root: &Path, docs: &[&Path]) -> Output {
    let home = tempfile::tempdir().unwrap();
    let out = tempfile::tempdir().unwrap();
    Command::new(common::bin())
        .env("HOME", home.path())
        .env("NO_COLOR", "1")
        .args(["--offline", "sbom", "scan", "--path"])
        .arg(root)
        .args(["--no-deep-hash", "--format", "cyclonedx-json", "--output"])
        .arg(out.path().join("o.cdx.json"))
        .args(import_args(docs, &[]))
        .output()
        .unwrap()
}

fn assert_refused(root: &Path, doc: &Path, says: &[&str]) {
    let o = run(root, &[doc]);
    let err = String::from_utf8_lossy(&o.stderr);
    assert_eq!(o.status.code(), Some(1), "{err}");
    for part in says {
        assert!(err.contains(part), "{part:?} not in: {err}");
    }
}

/// A document-scope value from CycloneDX's `metadata.properties`, JSON
/// decoded when it is JSON.
fn metadata_value(docs: &Docs, name: &str) -> Option<Value> {
    let v = docs.cdx["metadata"]["properties"].as_array()?.iter().find(|p| p["name"] == name)?["value"].as_str()?;
    Some(serde_json::from_str(v).unwrap_or_else(|_| Value::String(v.to_string())))
}

/// A document-scope fact in all three formats, which must agree: CycloneDX
/// writes a string as itself and anything else compactly; SPDX writes the
/// value itself in the annotation's envelope.
fn fact(docs: &Docs, key: &str) -> Option<Value> {
    let spdx = |doc: &Value| -> Option<Value> {
        doc["annotations"]
            .as_array()
            .into_iter()
            .flatten()
            .chain(doc["@graph"].as_array().into_iter().flatten().filter(|e| e["type"] == "Annotation"))
            .find_map(|a| {
                let env: Value = serde_json::from_str(a["comment"].as_str().or_else(|| a["statement"].as_str())?).ok()?;
                (env["field"] == key).then(|| env["value"].clone())
            })
    };
    let cdx = metadata_value(docs, key);
    assert_eq!(cdx, spdx(&docs.spdx23), "{key}: CycloneDX and SPDX 2.3 disagree");
    assert_eq!(cdx, spdx(&docs.spdx3), "{key}: CycloneDX and SPDX 3 disagree");
    cdx
}

/// The CycloneDX `dependsOn` of `purl`, the root included (these
/// components' bom-refs are their package URLs).
fn deps(docs: &Docs, purl: &str) -> Vec<String> {
    let mut v: Vec<String> = docs.cdx["dependencies"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|d| d["ref"] == purl)
        .flat_map(|d| d["dependsOn"].as_array().into_iter().flatten().filter_map(|t| t.as_str().map(str::to_string)))
        .collect();
    v.sort();
    v
}

fn record(cataloger: &str, from: &str, to: &str, kind: &str) -> Value {
    json!({"cataloger": cataloger, "from": from, "to": to, "type": kind})
}

/// C327 (or C328) from CycloneDX, after checking the three formats agree.
fn edges(docs: &Docs, row: &str, key: &str) -> Value {
    row_all_formats(docs, row);
    metadata_value(docs, key).unwrap_or(Value::Null)
}

fn orphan_reason(docs: &Docs, purl: &str) -> Option<String> {
    component(&docs.cdx, purl).and_then(|c| prop(c, "waybill:orphan-reason")).map(str::to_string)
}

fn c104(docs: &Docs) -> std::collections::BTreeSet<String> {
    row_all_formats(docs, "C104").into_iter().map(|v| serde_json::from_str::<String>(&v).unwrap_or(v)).collect()
}

// ---------------------------------------------------------------------
// US1: a plugin says how its components relate
// ---------------------------------------------------------------------

/// A dependency edge between two imported entries is a dependency edge in
/// every format, and C327 names who supplied it.
#[test]
fn s1960_us1_a_dependency_edge_joins_the_graph() {
    let (_d, root, dir) = tree(manifest);
    let doc = write_doc(&dir, "g.json", &document(ID, vec![app(&[]), entry("waybill-fixture-lib", json!({}))], vec![rel(APP, LIB, "depends_on")]));
    let docs = scan_importing(&root, &[&doc], &[]);
    assert_eq!(deps(&docs, APP), [LIB]);
    assert!(row_all_formats(&docs, "B1").contains(&format!("{APP}->{LIB}")));
    assert_eq!(edges(&docs, "C327", "waybill:imported-relationships"), json!([record(ID, APP, LIB, "depends_on")]));
    assert_eq!(c104(&docs), ["complete".to_string()].into(), "the edge reaches lib");
    assert!(metadata_value(&docs, "waybill:imported-relationships-dropped").is_none());
}

/// `provides` is written natively, is not a dependency, and reaches the
/// provided entry for graph completeness.
#[test]
fn s1960_us1_provides_is_native_and_reaches_its_target() {
    let (_d, root, dir) = tree(manifest);
    let entries = vec![app(&["waybill-fixture-lib"]), entry("waybill-fixture-lib", json!({})), entry("waybill-fixture-api", json!({}))];
    let doc = write_doc(&dir, "g.json", &document(ID, entries, vec![rel(LIB, API, "provides")]));
    let docs = scan_importing(&root, &[&doc], &[]);
    assert_eq!(row_all_formats(&docs, "B5"), [format!("{LIB}->{API}")].into());
    assert!(!row_all_formats(&docs, "B1").contains(&format!("{LIB}->{API}")), "not a dependency");
    assert!(deps(&docs, LIB).is_empty());
    assert_eq!(orphan_reason(&docs, API), None, "reached through its provider");
    assert_eq!(c104(&docs), ["complete".to_string()].into());
    // Control: without the edge, api is unreachable.
    let doc = write_doc(&dir, "none.json", &document(ID, vec![app(&["waybill-fixture-lib"]), entry("waybill-fixture-lib", json!({})), entry("waybill-fixture-api", json!({}))], vec![]));
    let control = scan_importing(&root, &[&doc], &[]);
    assert_eq!(c104(&control), ["partial".to_string()].into());
}

/// Clarification 2: a provided entry does not take its provider's scope.
/// Control: the same edge as `depends_on` gives it development scope.
#[test]
fn s1960_us1_a_provided_entry_takes_no_dependency_scope() {
    let (_d, root, dir) = tree(manifest);
    let build = |kind: &str| {
        document(
            ID,
            vec![
                app(&["waybill-fixture-lib"]),
                entry("waybill-fixture-lib", json!({"lifecycle_scope": "development"})),
                entry("waybill-fixture-api", json!({})),
            ],
            vec![rel(LIB, API, kind)],
        )
    };
    let docs = scan_importing(&root, &[&write_doc(&dir, "p.json", &build("provides"))], &[]);
    let api = component(&docs.cdx, API).unwrap();
    assert!(api.get("scope").is_none_or(|s| s != "excluded"), "{api}");
    assert_eq!(prop(api, "waybill:lifecycle-scope-derivation"), None);

    let control = scan_importing(&root, &[&write_doc(&dir, "d.json", &build("depends_on"))], &[]);
    let api = component(&control.cdx, API).unwrap();
    assert_eq!(api["scope"], "excluded", "control: a dependency edge carries the scope");
}

/// An edge may end at a component waybill found itself.
#[test]
fn s1960_us1_an_edge_to_a_built_in_component() {
    let (_d, root, dir) = tree(crate_and_manifest);
    let doc = write_doc(&dir, "g.json", &document(ID, vec![app(&[])], vec![rel(APP, CRATE, "depends_on")]));
    let docs = scan_importing(&root, &[&doc], &[]);
    assert_eq!(deps(&docs, APP), [CRATE]);
    assert_eq!(edges(&docs, "C327", "waybill:imported-relationships"), json!([record(ID, APP, CRATE, "depends_on")]));
}

/// Clarification 1: an edge whose end is not in the scan is left out, named
/// on stderr and in C328, and the scan completes.
#[test]
fn s1960_us1_a_dangling_edge_is_dropped_and_recorded() {
    let (_d, root, dir) = tree(manifest);
    let gone = "pkg:generic/waybill-fixture-gone@1.0.0";
    let doc = write_doc(&dir, "g.json", &document(ID, vec![app(&[])], vec![rel(APP, gone, "depends_on")]));
    let docs = scan_importing(&root, &[&doc], &[]);
    assert!(deps(&docs, APP).is_empty());
    assert_eq!(edges(&docs, "C328", "waybill:imported-relationships-dropped"), json!([record(ID, APP, gone, "depends_on")]));
    assert!(metadata_value(&docs, "waybill:imported-relationships").is_none());
    let warns: Vec<&str> = docs.stderr.lines().filter(|l| l.contains("names a package URL that is not in the scan")).collect();
    assert_eq!(warns.len(), 1, "{}", docs.stderr);
    assert!(warns[0].contains(gone), "{}", warns[0]);
}

/// A tree with the manifest and the script, and its scan with nothing
/// imported: the control both script checks start from.
#[cfg(unix)]
struct ScriptTree {
    _d: tempfile::TempDir,
    root: PathBuf,
    dir: PathBuf,
    control: Docs,
}

#[cfg(unix)]
#[test]
fn the_script_tree_control_scan_passes_every_check() {
    let (_d, root, dir) = tree(|root| {
        manifest(root);
        script(root);
    });
    let control = scan_with("--path", &root, &[]);
    common::checks::run(
        &ScriptTree { _d, root, dir, control },
        &[
            ("s1960_us1_an_edge_to_a_later_component_is_dropped", s1960_us1_an_edge_to_a_later_component_is_dropped),
            ("s1960_us2_an_entry_keeps_the_file_tier_from_listing_a_file", s1960_us2_an_entry_keeps_the_file_tier_from_listing_a_file),
        ],
    );
}

/// Research R1: a component the file tier adds after relationships join
/// cannot be named; an edge to it is dropped too. Measured: a file-tier
/// component has no package URL at all, only a bom-ref.
#[cfg(unix)]
fn s1960_us1_an_edge_to_a_later_component_is_dropped(t: &ScriptTree) {
    let (root, dir, control) = (&t.root, &t.dir, &t.control);
    let later = components(&control.cdx)
        .into_iter()
        .find(|c| c["name"] == "waybill-fixture-keygen")
        .unwrap_or_else(|| panic!("control: the file tier lists the script: {}", control.cdx))["bom-ref"]
        .as_str()
        .unwrap()
        .to_string();
    let doc = write_doc(dir, "g.json", &document(ID, vec![app(&[])], vec![rel(APP, &later, "depends_on")]));
    let docs = scan_importing(root, &[&doc], &[]);
    assert_eq!(edges(&docs, "C328", "waybill:imported-relationships-dropped"), json!([record(ID, APP, &later, "depends_on")]));
}

/// An edge two documents supply is in the graph once and listed under each.
#[test]
fn s1960_us1_the_same_edge_from_two_documents() {
    let (_d, root, dir) = tree(manifest);
    let entries = || vec![app(&[]), entry("waybill-fixture-lib", json!({}))];
    let x = write_doc(&dir, "x.json", &document("waybill-fixture-x", entries(), vec![rel(APP, LIB, "depends_on")]));
    let y = write_doc(&dir, "y.json", &document("waybill-fixture-y", entries(), vec![rel(APP, LIB, "depends_on")]));
    let docs = scan_importing(&root, &[&x, &y], &[]);
    assert_eq!(deps(&docs, APP), [LIB]);
    let relationships = docs.spdx23["relationships"].as_array().unwrap();
    let app_id = docs.spdx23["packages"].as_array().unwrap().iter().find(|p| p["name"] == "waybill-fixture-app").unwrap()["SPDXID"].clone();
    let lib_id = docs.spdx23["packages"].as_array().unwrap().iter().find(|p| p["name"] == "waybill-fixture-lib").unwrap()["SPDXID"].clone();
    let count = relationships.iter().filter(|r| r["spdxElementId"] == app_id && r["relatedSpdxElement"] == lib_id).count();
    assert_eq!(count, 1, "once in SPDX 2.3");
    assert_eq!(
        edges(&docs, "C327", "waybill:imported-relationships"),
        json!([record("waybill-fixture-x", APP, LIB, "depends_on"), record("waybill-fixture-y", APP, LIB, "depends_on")])
    );
}

/// Research R8: under `--split`, a provided entry goes to its provider's
/// document, and every split document carries C327.
#[test]
fn s1960_us1_split_follows_provides() {
    let (_d, root, dir) = tree(crate_and_manifest);
    let entries = vec![app(&["waybill-fixture-lib"]), entry("waybill-fixture-lib", json!({})), entry("waybill-fixture-api", json!({}))];
    let doc = write_doc(&dir, "g.json", &document(ID, entries, vec![rel(LIB, API, "provides")]));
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
    let split: Vec<Value> = std::fs::read_dir(out.path())
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "json") && p.file_name().is_some_and(|n| n != "split-manifest.json"))
        .map(|p| serde_json::from_slice(&std::fs::read(p).unwrap()).unwrap())
        .collect();
    assert!(split.len() >= 2, "{}", split.len());
    let app_doc = split.iter().find(|d| d["metadata"]["component"]["purl"] == APP).expect("the imported project's document");
    assert!(component(app_doc, API).is_some(), "the provided entry is in its provider's document");
    for d in &split {
        let has = d["metadata"]["properties"].as_array().into_iter().flatten().any(|p| p["name"] == "waybill:imported-relationships");
        assert!(has, "C327 in {}", d["metadata"]["component"]["purl"]);
    }
}

/// FR-012: relationship mistakes are refused, naming the item.
#[test]
fn s1960_us1_relationship_refusals() {
    let (_d, root, dir) = tree(manifest);
    for (r, says) in [
        (rel("not a purl", APP, "depends_on"), "relationships[0]: from \"not a purl\""),
        (rel(APP, APP, "uses"), "relationships[0]: type \"uses\" is not one of"),
    ] {
        let doc = write_doc(&dir, "bad.json", &document(ID, vec![app(&[])], vec![r]));
        assert_refused(&root, &doc, &["bad.json", says]);
    }
}

// ---------------------------------------------------------------------
// US2: a plugin claims the files it reported
// ---------------------------------------------------------------------

const SO: &str = "lib/libwaybill-fixture-crypto.so.3";

fn claims(paths: &[&str]) -> Value {
    json!({"other": paths})
}

fn with_claims(mut doc: Value, paths: &[&str]) -> Value {
    doc["claims"] = claims(paths);
    doc
}

/// A file component the binary tier made for the library, if any.
fn binary_tier_lists(docs: &Docs, name: &str) -> bool {
    components(&docs.cdx).into_iter().any(|c| c["name"] == name && c["purl"].as_str().is_some_and(|p| p.contains("file-sha256=")))
}

/// SC-002: a claimed shared library is listed zero times by the binary
/// tier; without the claim, once.
#[test]
fn s1960_us2_a_claimed_library_is_not_listed_by_the_binary_tier() {
    let (_d, root, dir) = tree(|root| {
        manifest(root);
        put(root, SO, &elf_shared_lib(b"waybill-fixture-crypto 3.1.0"));
    });
    let lib = json!({"purl": "pkg:generic/waybill-fixture-cryptolib@3.1.0", "name": "waybill-fixture-cryptolib", "version": "3.1.0", "source_path": SO});
    let plain = write_doc(&dir, "plain.json", &document(ID, vec![lib.clone()], vec![]));
    let control = scan_importing(&root, &[&plain], &[]);
    assert!(binary_tier_lists(&control, "libwaybill-fixture-crypto.so.3"), "control: {}", control.cdx);

    let claimed = write_doc(&dir, "claimed.json", &with_claims(document(ID, vec![lib], vec![]), &[SO]));
    let docs = scan_importing(&root, &[&claimed], &[]);
    assert!(!binary_tier_lists(&docs, "libwaybill-fixture-crypto.so.3"), "{}", docs.cdx);
    assert_eq!(metadata_value(&docs, "waybill:cataloger-failures"), None, "every reader of claims ran");
}

/// An executable script, which the file tier lists (its content-shape
/// allowlist: executables, shared libraries, archives, lone manifests,
/// executable scripts; measured, it lists no certificate, PEM or DER).
#[cfg(unix)]
fn script(root: &Path) {
    use std::os::unix::fs::PermissionsExt;
    put(root, "bin/waybill-fixture-keygen", b"#!/bin/sh\necho waybill-fixture\n");
    std::fs::set_permissions(root.join("bin/waybill-fixture-keygen"), std::fs::Permissions::from_mode(0o755)).unwrap();
}

/// An entry for a file keeps the file tier from listing it; that needs no
/// claim (research R5). Control: without the entry, the file tier lists it.
#[cfg(unix)]
fn s1960_us2_an_entry_keeps_the_file_tier_from_listing_a_file(t: &ScriptTree) {
    let (root, dir) = (&t.root, &t.dir);
    let listed = |docs: &Docs| components(&docs.cdx).into_iter().filter(|c| c["name"] == "waybill-fixture-keygen").count();
    let control = &t.control;
    assert_eq!(listed(control), 1, "control: the file tier lists it");
    let tool = json!({"purl": "pkg:generic/waybill-fixture-keytool@1", "name": "waybill-fixture-keytool", "version": "1", "source_path": "bin/waybill-fixture-keygen"});
    let doc = write_doc(dir, "c.json", &document(ID, vec![tool], vec![]));
    let docs = scan_importing(root, &[&doc], &[]);
    assert_eq!(listed(&docs), 0, "{}", docs.cdx);
    assert!(component(&docs.cdx, "pkg:generic/waybill-fixture-keytool@1").is_some());
}

/// Clarification 5: Maven, the Go-binary reader and the licence-file reader
/// do not report a file an import claims, and no `co-owned-by` is guessed.
/// Controls: without the claims, each is reported.
#[cfg(unix)]
#[test]
fn s1960_us2_the_other_readers_skip_imported_claims() {
    // Imported here: only this Unix-only test uses it, and an unused import
    // fails Windows clippy.
    use common::archives::zip;
    use std::os::unix::fs::PermissionsExt;
    fn uvarint(mut v: u64) -> Vec<u8> {
        let mut out = Vec::new();
        while v >= 0x80 {
            out.push((v as u8) | 0x80);
            v >>= 7;
        }
        out.push(v as u8);
        out
    }
    fn go_binary() -> Vec<u8> {
        let main = "example.invalid/waybill-fixture-goapp";
        let mod_info = format!("path\t{main}/cmd\nmod\t{main}\t(devel)\t\ndep\texample.invalid/waybill-fixture-gomod\tv1.2.3\th1:fixture=\n");
        let mut v = vec![0u8; 2048];
        v[..4].copy_from_slice(b"\x7fELF");
        v.extend_from_slice(b"\xff Go buildinf:");
        v.push(8);
        v.push(0x2);
        v.extend_from_slice(&[0u8; 16]);
        let build = b"go1.22.1";
        v.extend(uvarint(build.len() as u64));
        v.extend_from_slice(build);
        v.extend(uvarint(mod_info.len() as u64));
        v.extend_from_slice(mod_info.as_bytes());
        v
    }
    const JAR: &str = "jars/waybill-fixture-jar-1.0.0.jar";
    const GO: &str = "bin/waybill-fixture-goapp";
    const LICENCE: &str = "share/doc/waybill-fixture-lic/LICENSE";
    const POM: &str = "java/pom.xml";
    let (_d, root, dir) = tree(|root| {
        manifest(root);
        put(
            root,
            JAR,
            &zip(&[(
                "META-INF/maven/org.example.waybill/waybill-fixture-jar/pom.properties",
                b"groupId=org.example.waybill\nartifactId=waybill-fixture-jar\nversion=1.0.0\n",
            )]),
        );
        put(root, GO, &go_binary());
        std::fs::set_permissions(root.join(GO), std::fs::Permissions::from_mode(0o755)).unwrap();
        put(root, LICENCE, b"SPDX-License-Identifier: MIT\n");
        put(
            root,
            POM,
            b"<project><modelVersion>4.0.0</modelVersion><groupId>org.example.waybill</groupId>\
<artifactId>waybill-fixture-pom</artifactId><version>2.0.0</version></project>\n",
        );
    });
    let mentions = |docs: &Docs, what: &str| docs.cdx.to_string().contains(what);
    let plain = write_doc(&dir, "plain.json", &document(ID, vec![app(&[])], vec![]));
    let control = scan_importing(&root, &[&plain], &[]);
    assert!(mentions(&control, "pkg:maven/org.example.waybill/waybill-fixture-jar@1.0.0"), "control: Maven");
    assert!(mentions(&control, "waybill-fixture-gomod"), "control: the Go binary");
    assert!(metadata_value(&control, "waybill:licence-coverage").is_some(), "control: the licence file");
    assert!(mentions(&control, "waybill-fixture-pom"), "control: the pom");

    let claimed = write_doc(&dir, "claimed.json", &with_claims(document(ID, vec![app(&[])], vec![]), &[JAR, GO, LICENCE, POM]));
    let docs = scan_importing(&root, &[&claimed], &[]);
    assert_eq!(metadata_value(&docs, "waybill:cataloger-failures"), None, "every reader of claims ran");
    assert!(!mentions(&docs, "pkg:maven/org.example.waybill/waybill-fixture-jar"), "Maven reported a claimed jar: {}", docs.cdx);
    assert!(!mentions(&docs, "waybill-fixture-gomod"), "a claimed Go binary was read: {}", docs.cdx);
    assert!(metadata_value(&docs, "waybill:licence-coverage").is_none(), "a claimed licence file was read");
    assert!(!mentions(&docs, "co-owned-by"));
    assert!(!mentions(&docs, "waybill-fixture-pom"), "Maven read a claimed pom: {}", docs.cdx);
}

/// Clarification 3: imports run first, but their entries still come after
/// the built-in catalogers', so a built-in finding wins a de-duplication
/// tie. The import's copy of the cargo crate says another tier.
#[test]
fn s1960_us2_built_in_findings_still_win_ties() {
    let (_d, root, dir) = tree(crate_and_manifest);
    let tier = |docs: &Docs| prop(component(&docs.cdx, CRATE).unwrap(), "waybill:sbom-tier").map(str::to_string);
    let control = scan_with("--path", &root, &[]);
    assert_eq!(tier(&control).as_deref(), Some("source"));
    let copy = json!({"purl": CRATE, "name": "waybill-fixture-crate", "version": "0.3.1", "source_path": MANIFEST, "sbom_tier": "design"});
    let doc = write_doc(&dir, "t.json", &document(ID, vec![app(&[]), copy], vec![]));
    let docs = scan_importing(&root, &[&doc], &[]);
    assert_eq!(components(&docs.cdx).into_iter().filter(|c| c["purl"] == CRATE).count(), 1);
    assert_eq!(tier(&docs).as_deref(), Some("source"), "the built-in finding won");
}

/// FR-008 and the path rules, end to end; a missing claimed path is a WARN.
#[test]
fn s1960_us2_claim_refusals_and_a_missing_path() {
    let (_d, root, dir) = tree(manifest);
    let mut os = document(ID, vec![app(&[])], vec![]);
    os["claims"] = json!({"os": ["var/lib/dpkg/status"]});
    assert_refused(&root, &write_doc(&dir, "os.json", &os), &["os.json", "claims.os is not empty"]);
    let bad = with_claims(document(ID, vec![app(&[])], vec![]), &["../escape"]);
    assert_refused(&root, &write_doc(&dir, "bad.json", &bad), &["bad.json", "claims.other[0] (\"../escape\")"]);

    let missing = with_claims(document(ID, vec![app(&[])], vec![]), &["lib/waybill-fixture-absent.so"]);
    let docs = scan_importing(&root, &[&write_doc(&dir, "m.json", &missing)], &[]);
    let warn = docs.stderr.lines().find(|l| l.contains("imported claim names a path that does not exist"));
    assert!(warn.is_some_and(|l| l.contains("lib/waybill-fixture-absent.so")), "{}", docs.stderr);
}

// ---------------------------------------------------------------------
// US3: a plugin records facts about the scan
// ---------------------------------------------------------------------

/// Clarification 4: one document-scope row per key, in all three formats.
#[test]
fn s1960_us3_facts_are_document_rows() {
    let (_d, root, dir) = tree(manifest);
    let mut doc = document(ID, vec![app(&[])], vec![]);
    doc["facts"] = json!([
        {"id": "inventory-coverage", "value": {"assets": "libraries-only"}},
        {"id": format!("{ID}:note"), "value": "waybill-fixture note"},
    ]);
    let dump = dir.join("dump");
    let docs = scan_importing(&root, &[&write_doc(&dir, "f.json", &doc)], &["--dump-catalogers", dump.to_str().unwrap()]);
    let coverage = format!("{ID}:inventory-coverage");
    let note = format!("{ID}:note");
    assert_eq!(fact(&docs, &coverage), Some(json!({"assets": "libraries-only"})));
    assert_eq!(fact(&docs, &note), Some(json!("waybill-fixture note")));
    assert!(docs.cdx["metadata"]["properties"].as_array().unwrap().iter().any(|p| p["name"] == coverage && p["value"] == r#"{"assets":"libraries-only"}"#));

    let dumped: Value = serde_json::from_slice(&std::fs::read(dump.join(format!("{ID}.json"))).unwrap()).unwrap();
    assert_eq!(dumped["facts"], json!([{"id": coverage, "value": {"assets": "libraries-only"}}, {"id": note, "value": "waybill-fixture note"}]));
}

#[test]
fn s1960_us3_fact_key_refusals() {
    let (_d, root, dir) = tree(manifest);
    for (id, says) in [("waybill:coverage", "waybill: keys are waybill's own"), ("other:coverage", "a key's prefix must be the cataloger id")] {
        let mut doc = document(ID, vec![app(&[])], vec![]);
        doc["facts"] = json!([{"id": id, "value": 1}]);
        assert_refused(&root, &write_doc(&dir, "bad.json", &doc), &["bad.json", &format!("facts[0] ({id:?})"), says]);
    }
}

/// The dump holds an import's relationships and claims too.
#[test]
fn s1960_us3_the_dump_holds_relationships_and_claims() {
    let (_d, root, dir) = tree(|root| {
        manifest(root);
        put(root, SO, &elf_shared_lib(b"waybill-fixture"));
    });
    let doc = with_claims(document(ID, vec![app(&[]), entry("waybill-fixture-lib", json!({}))], vec![rel(APP, LIB, "provides")]), &[SO]);
    let dump = dir.join("dump");
    scan_importing(&root, &[&write_doc(&dir, "g.json", &doc)], &["--dump-catalogers", dump.to_str().unwrap()]);
    let dumped: Value = serde_json::from_slice(&std::fs::read(dump.join(format!("{ID}.json"))).unwrap()).unwrap();
    assert_eq!(dumped["relationships"], json!([rel(APP, LIB, "provides")]));
    assert_eq!(dumped["claims"], json!({"other": [SO]}));
}

// ---------------------------------------------------------------------
// US4: a CBOM-shaped document, end to end (as a plugin: plugin_runs.rs)
// ---------------------------------------------------------------------

fn fixture(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/imported_graph").join(rel)
}

fn cbom_tree(root: &Path) {
    put(root, SO, &elf_shared_lib(b"waybill-fixture-crypto 3.1.0"));
    put(root, "certs/waybill-fixture-server.crt", &std::fs::read(fixture("certs/waybill-fixture-server.crt")).unwrap());
}

/// FR-014, SC-001: every shape the CBOM-shaped document uses reaches all
/// three formats, and they agree.
#[test]
fn s1960_us4_a_cbom_shaped_document() {
    let doc: Value = serde_json::from_slice(&std::fs::read(fixture("cbom-document.json")).unwrap()).unwrap();
    let cert_purl = doc["entries"][2]["purl"].as_str().unwrap().to_string();
    // The fixture names its certificate by the committed file's digest.
    let digest = data_encoding::HEXLOWER.encode(&<sha2::Sha256 as sha2::Digest>::digest(
        std::fs::read(fixture("certs/waybill-fixture-server.crt")).unwrap(),
    ));
    assert!(cert_purl.ends_with(&digest), "{cert_purl}");
    // FR-014: no algorithm is given a package URL.
    for e in doc["entries"].as_array().unwrap() {
        assert!(e["name"].as_str().unwrap().starts_with("waybill-fixture-"));
    }

    let (_d, root, _dir) = tree(cbom_tree);
    let control = scan_with("--path", &root, &[]);
    assert!(binary_tier_lists(&control, "libwaybill-fixture-crypto.so.3"), "control: the binary tier lists the library");
    // Measured: waybill lists no certificate itself, so the plugin's entry
    // is its only listing.
    assert!(!components(&control.cdx).into_iter().any(|c| c["name"] == "waybill-fixture-server.crt"), "control");

    let docs = scan_importing(&root, &[&fixture("cbom-document.json")], &[]);
    let cbom = "waybill-fixture-cbom";
    let lib = "pkg:generic/waybill-fixture-cryptolib@3.1.0";
    let api = "pkg:generic/waybill-fixture-crypto-api@1.0";
    assert_eq!(row_all_formats(&docs, "B5"), [format!("{lib}->{api}")].into());
    assert_eq!(edges(&docs, "C327", "waybill:imported-relationships"), json!([record(cbom, lib, api, "provides")]));
    assert_eq!(
        fact(&docs, &format!("{cbom}:inventory-coverage")),
        Some(json!({"assets": "libraries-and-certificates", "algorithms": "not-inventoried"}))
    );
    assert!(!binary_tier_lists(&docs, "libwaybill-fixture-crypto.so.3"), "{}", docs.cdx);
    let certs: Vec<&Value> = components(&docs.cdx).into_iter().filter(|c| c["name"] == "waybill-fixture-server.crt").collect();
    assert_eq!(certs.len(), 1, "the plugin's entry, once");
    assert_eq!(certs[0]["purl"], cert_purl.as_str());
    assert_eq!(orphan_reason(&docs, api), None, "reached through its provider");
}
