//! Spec 1992: a JavaScript project's document says what its manifests and
//! lockfiles say, in every read order (#2111, #1874, #1773, #1875).
//!
//! The trees are `fixtures/js_lock_truth/`, copied from the spec's probe
//! (`specs/1992-js-lock-truth/measurements/trees/`). Synthetic names only.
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
    /// The three documents, normalised for comparison (`normalize_*_for_golden`).
    normalized: [String; 3],
}

/// `fixtures/js_lock_truth/<tree>`, copied under `work` as `as_name`, with
/// each `(from, to)` directory inside it renamed.
fn tree(work: &Path, name: &str, as_name: &str, renames: &[(&str, &str)]) -> PathBuf {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/js_lock_truth").join(name);
    let dst = work.join(as_name);
    copy_dir(&src, &dst);
    for (from, to) in renames {
        std::fs::rename(dst.join(from), dst.join(to)).unwrap();
    }
    dst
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

/// An `--offline` scan of `root` in all three formats, with a fresh `HOME`
/// and every cache of waybill's at an empty directory.
fn scan(work: &Path, root: &Path) -> Scan {
    let n = {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static N: AtomicUsize = AtomicUsize::new(0);
        N.fetch_add(1, Ordering::Relaxed)
    };
    let d = work.join(format!("scan-{n}"));
    for sub in ["home", "config", "empty", "out"] {
        std::fs::create_dir_all(d.join(sub)).unwrap();
    }
    let out = |f: &str| d.join("out").join(f);
    let o = Command::new(common::bin())
        .env("HOME", d.join("home"))
        .env("XDG_CONFIG_HOME", d.join("config"))
        .env_remove("XDG_CACHE_HOME")
        .env("WAYBILL_DEPS_DEV_CACHE_DIR", d.join("empty"))
        .env("WAYBILL_STACK_SNAPSHOT_CACHE", d.join("empty"))
        .env("WAYBILL_NIXPKGS_CACHE", d.join("empty"))
        .env("WAYBILL_IDENTITY_CACHE_DIR", d.join("empty"))
        .env("WAYBILL_FIXED_TIMESTAMP", "2026-01-01T00:00:00Z")
        .arg("--offline")
        .args(["sbom", "scan", "--path"])
        .arg(root)
        .args(["--no-deep-hash", "--format", "cyclonedx-json,spdx-2.3-json,spdx-3-json"])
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
    let normalized = [
        common::normalize::normalize_cdx_for_golden(&raw[0], root),
        common::normalize::normalize_spdx23_for_golden(&raw[1], root),
        common::normalize::normalize_spdx3_for_golden(&raw[2], root),
    ];
    let p = |s: &str| -> Value { serde_json::from_str(s).unwrap() };
    Scan { cdx: p(&raw[0]), spdx2: p(&raw[1]), spdx3: p(&raw[2]), normalized }
}

fn fresh() -> tempfile::TempDir {
    tempfile::tempdir().unwrap()
}

/// Every component, nested ones and the document's subject included.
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

fn prop<'a>(v: &'a Value, name: &str) -> Option<&'a str> {
    v.get("properties")?.as_array()?.iter().find(|p| p["name"] == name)?.get("value")?.as_str()
}

/// A package URL without its qualifiers.
fn bare(purl: &str) -> &str {
    purl.split('?').next().unwrap_or(purl)
}

/// The npm package URLs, without qualifiers, sorted.
fn npm_purls(doc: &Value) -> BTreeSet<String> {
    components(doc)
        .iter()
        .filter_map(|c| c["purl"].as_str())
        .filter(|p| p.starts_with("pkg:npm/"))
        .map(|p| bare(p).to_string())
        .collect()
}

fn component<'a>(doc: &'a Value, purl: &str) -> &'a Value {
    components(doc)
        .into_iter()
        .find(|c| c["purl"].as_str().map(bare) == Some(purl))
        .unwrap_or_else(|| panic!("no component {purl} in {:?}", npm_purls(doc)))
}

/// Every CycloneDX edge, `from -> to`, package URLs without qualifiers and
/// without `pkg:npm/`.
fn edges(doc: &Value) -> BTreeSet<String> {
    let short = |r: &str| bare(r).trim_start_matches("pkg:npm/").to_string();
    let mut out = BTreeSet::new();
    for d in doc["dependencies"].as_array().into_iter().flatten() {
        for to in d["dependsOn"].as_array().into_iter().flatten() {
            out.insert(format!("{} -> {}", short(d["ref"].as_str().unwrap()), short(to.as_str().unwrap())));
        }
    }
    out
}

/// C104 and C105.
fn completeness(doc: &Value) -> (String, String) {
    let m = &doc["metadata"];
    (
        prop(m, "waybill:graph-completeness").unwrap_or("").to_string(),
        prop(m, "waybill:graph-completeness-reason").unwrap_or("").to_string(),
    )
}

/// The file-tier components named `package.json`.
fn package_json_files(doc: &Value) -> usize {
    components(doc)
        .iter()
        .filter(|c| c["type"] == "file" && c["name"] == "package.json")
        .count()
}

/// C115 values on npm components.
fn unresolved(doc: &Value) -> Vec<String> {
    components(doc)
        .iter()
        .filter(|c| c["purl"].as_str().is_some_and(|p| p.starts_with("pkg:npm/")))
        .filter_map(|c| prop(c, "waybill:unresolved-declared-dep").map(str::to_string))
        .collect()
}

/// The CycloneDX composition aggregate whose assemblies hold an npm component.
fn npm_composition(doc: &Value) -> Vec<String> {
    doc["compositions"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|c| {
            c["assemblies"].as_array().into_iter().flatten().any(|a| a.as_str().is_some_and(|s| s.starts_with("pkg:npm/")))
        })
        .map(|c| c["aggregate"].as_str().unwrap_or("").to_string())
        .collect()
}

/// The three normalised documents with `pairs` replaced in each, for comparing
/// two scans whose trees differ only in directory names.
fn masked(s: &Scan, pairs: &[(&str, &str)]) -> [String; 3] {
    s.normalized.clone().map(|mut d| {
        for (from, to) in pairs {
            d = d.replace(from, to);
        }
        d
    })
}

fn assert_same_documents(a: [String; 3], b: [String; 3], what: &str) {
    for (i, format) in ["CycloneDX", "SPDX 2.3", "SPDX 3"].iter().enumerate() {
        if a[i] != b[i] {
            let (la, lb): (BTreeSet<&str>, BTreeSet<&str>) = (a[i].lines().collect(), b[i].lines().collect());
            let only_a: Vec<_> = la.difference(&lb).take(20).collect();
            let only_b: Vec<_> = lb.difference(&la).take(20).collect();
            panic!("{what}: the {format} documents differ\nonly in the first: {only_a:#?}\nonly in the second: {only_b:#?}");
        }
    }
}

// ---------------------------------------------------------------------
// Controls
// ---------------------------------------------------------------------

/// npm's own lock already resolves a nested install to its version (#262).
#[test]
fn s1992_control_package_lock_two_versions() {
    let w = fresh();
    let s = scan(w.path(), &tree(w.path(), "two-npm", "two-npm", &[]));
    let e = edges(&s.cdx);
    assert!(e.contains("waybill-fixture-a@1.0.0 -> waybill-fixture-shared@1.0.0"), "{e:#?}");
    assert!(e.contains("waybill-fixture-app@1.0.0 -> waybill-fixture-shared@2.0.0"), "{e:#?}");
    assert!(!e.contains("waybill-fixture-a@1.0.0 -> waybill-fixture-shared@2.0.0"), "{e:#?}");
    assert_eq!(completeness(&s.cdx).0, "complete");
    let _ = (&s.spdx2, &s.spdx3);
}

// ---------------------------------------------------------------------
// User Story 1 (#2111): a declared exact version is the component's version
// ---------------------------------------------------------------------

/// SC-001, W1: `1.4.0` and `=2.0.1` become versions, in every format; ranges,
/// tags and wildcards stay versionless. Each stays design tier with its
/// requirement as written.
#[test]
fn s1992_us1_an_exact_declaration_is_the_version() {
    let w = fresh();
    let s = scan(w.path(), &tree(w.path(), "exact", "exact", &[]));
    let purls = npm_purls(&s.cdx);
    for want in ["pkg:npm/waybill-fixture-exact@1.4.0", "pkg:npm/waybill-fixture-eq@2.0.1"] {
        assert!(purls.contains(want), "{want} missing: {purls:#?}");
    }
    for name in ["waybill-fixture-range", "waybill-fixture-tag", "waybill-fixture-x"] {
        assert!(purls.contains(&format!("pkg:npm/{name}")), "{name} should stay versionless: {purls:#?}");
    }
    for (purl, requirement) in [("pkg:npm/waybill-fixture-exact@1.4.0", "1.4.0"), ("pkg:npm/waybill-fixture-eq@2.0.1", "=2.0.1")] {
        let c = component(&s.cdx, purl);
        assert_eq!(c["version"], purl.rsplit('@').next().unwrap(), "{c}");
        assert_eq!(prop(c, "waybill:sbom-tier"), Some("design"), "{c}");
        assert_eq!(prop(c, "waybill:requirement-ranges"), Some(format!("[\"{requirement}\"]").as_str()), "{c}");
    }
    let spdx2: Vec<&str> = s.spdx2["packages"].as_array().unwrap().iter()
        .filter(|p| p["name"] == "waybill-fixture-exact").filter_map(|p| p["versionInfo"].as_str()).collect();
    assert_eq!(spdx2, ["1.4.0"], "SPDX 2.3");
    let spdx3: Vec<&str> = s.spdx3["@graph"].as_array().unwrap().iter()
        .filter(|e| e["name"] == "waybill-fixture-exact").filter_map(|e| e["software_packageVersion"].as_str()).collect();
    assert_eq!(spdx3, ["1.4.0"], "SPDX 3");
}

/// Control: pip already keeps an exact pin.
#[test]
fn s1992_us1_control_pip_keeps_its_pin() {
    let w = fresh();
    let s = scan(w.path(), &tree(w.path(), "exact-pip", "exact-pip", &[]));
    let purls: BTreeSet<String> = components(&s.cdx).iter().filter_map(|c| c["purl"].as_str()).map(|p| bare(p).to_string()).collect();
    assert!(purls.contains("pkg:pypi/waybill-fixture-exact@1.4.0"), "{purls:#?}");
}

// ---------------------------------------------------------------------
// User Story 2 (#1874, #1875): the same document in every read order
// ---------------------------------------------------------------------

fn write(root: &Path, rel: &str, body: &str) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, body).unwrap();
}

/// A one-package `package-lock.json` v3 for `name`, pinning `dep` at `version`.
fn lock_v3(name: &str, dep: &str, version: &str) -> String {
    format!(
        r#"{{"name":"{name}","version":"1.0.0","lockfileVersion":3,"requires":true,"packages":{{"":{{"name":"{name}","version":"1.0.0","dependencies":{{"{dep}":"^{version}"}}}},"node_modules/{dep}":{{"version":"{version}","resolved":"https://registry.example.invalid/{dep}/-/{dep}-{version}.tgz","integrity":"sha512-AAAA"}}}}}}"#
    )
}

/// `order-a` and `order-b`, each scanned once as `t`.
struct Orders {
    a: Scan,
    b: Scan,
}

#[test]
fn the_read_order_scans_pass_every_check() {
    let (wa, wb) = (fresh(), fresh());
    let a = scan(wa.path(), &tree(wa.path(), "order-a", "t", &[]));
    let b = scan(wb.path(), &tree(wb.path(), "order-b", "t", &[]));
    let scans = Orders { a, b };
    crate::common::checks::run(
        &scans,
        &[
            ("s1992_us2_read_order_does_not_change_the_document", s1992_us2_read_order_does_not_change_the_document),
            ("s1992_us2_a_project_manifest_is_not_a_file", orders_project_manifest_is_not_a_file),
        ],
    );
}

fn orders_project_manifest_is_not_a_file(scans: &Orders) {
    project_manifest_is_not_a_file("order-b", &scans.b);
    project_manifest_is_not_a_file("order-a", &scans.a);
}

/// SC-002 (a): the lockfile-less project contributes the same document
/// whichever directory sorts first; npm is not claimed complete.
fn s1992_us2_read_order_does_not_change_the_document(scans: &Orders) {
    let (a, b) = (&scans.a, &scans.b);
    for s in [a, b] {
        assert!(npm_purls(&s.cdx).contains("pkg:npm/waybill-fixture-old"), "{:#?}", npm_purls(&s.cdx));
        assert!(unresolved(&s.cdx).is_empty(), "{:?}", unresolved(&s.cdx));
        assert_eq!(completeness(&s.cdx).0, "partial");
    }
    // `waybill:workspaces-detected` lists the project directories sorted by
    // name, so its order follows the names this test swaps, not the read
    // order; it alone is put in one order.
    let canonical = |d: [String; 3]| d.map(|t| t.replace(r#"WEB\",\"LEGACY"#, r#"LEGACY\",\"WEB"#).replace(r#"WEB\\\",\\\"LEGACY"#, r#"LEGACY\\\",\\\"WEB"#));
    assert_same_documents(
        canonical(masked(a, &[("a-legacy", "LEGACY"), ("b-web", "WEB")])),
        canonical(masked(b, &[("b-legacy", "LEGACY"), ("a-web", "WEB")])),
        "order-a against order-b",
    );
}

/// One scan of `workspace` as `t`, shared by the checks that read it.
#[test]
fn the_workspace_scan_passes_every_check() {
    let w = fresh();
    let root = tree(w.path(), "workspace", "t", &[]);
    let plain = scan(w.path(), &root);
    crate::common::checks::run(
        &plain,
        &[
            ("s1992_us2_a_member_resolves_through_its_own_root", s1992_us2_a_member_resolves_through_its_own_root),
            ("s1992_us2_control_the_workspace_is_complete", s1992_us2_control_the_workspace_is_complete),
            ("s1992_us2_a_project_manifest_is_not_a_file", workspace_project_manifest_is_not_a_file),
        ],
    );
}

fn workspace_project_manifest_is_not_a_file(s: &Scan) {
    project_manifest_is_not_a_file("workspace", s);
}

/// SC-002 (b): a declared member resolves through its own root's lock only,
/// even when an unrelated lockfile project that pins the same name is read
/// first.
fn s1992_us2_a_member_resolves_through_its_own_root(plain: &Scan) {
    assert!(edges(&plain.cdx).contains("waybill-fixture-member@0.2.0 -> waybill-fixture-dep@2.1.0"), "{:#?}", edges(&plain.cdx));
    let w2 = fresh();
    let root2 = tree(w2.path(), "workspace", "t", &[]);
    write(&root2, "aaa-other/package.json", r#"{"name":"waybill-fixture-other","version":"1.0.0","dependencies":{"waybill-fixture-dep":"^9.9.9"}}"#);
    write(&root2, "aaa-other/package-lock.json", &lock_v3("waybill-fixture-other", "waybill-fixture-dep", "9.9.9"));
    let crowded = scan(w2.path(), &root2);
    let e = edges(&crowded.cdx);
    assert!(e.contains("waybill-fixture-member@0.2.0 -> waybill-fixture-dep@2.1.0"), "{e:#?}");
    assert!(!e.contains("waybill-fixture-member@0.2.0 -> waybill-fixture-dep@9.9.9"), "{e:#?}");
    // The unrelated project as a sibling that sorts, and is read, before
    // the workspace root, locking a name the member declares and its own
    // root's lock does not hold: that name is unresolved, not resolved
    // through the sibling's lock.
    let w3 = fresh();
    let parent = w3.path().join("t");
    tree(&parent, "workspace", "z-ws", &[]);
    write(
        &parent,
        "z-ws/packages/member/package.json",
        r#"{"name":"waybill-fixture-member","version":"0.2.0","dependencies":{"waybill-fixture-dep":"^2.0.0","waybill-fixture-elsewhere":"^3.0.0"}}"#,
    );
    write(&parent, "a-other/package.json", r#"{"name":"waybill-fixture-other","version":"1.0.0","dependencies":{"waybill-fixture-elsewhere":"^3.0.0"}}"#);
    write(&parent, "a-other/package-lock.json", &lock_v3("waybill-fixture-other", "waybill-fixture-elsewhere", "3.0.0"));
    let sibling = scan(w3.path(), &parent);
    let e = edges(&sibling.cdx);
    assert!(e.contains("waybill-fixture-member@0.2.0 -> waybill-fixture-dep@2.1.0"), "{e:#?}");
    assert!(!e.contains("waybill-fixture-member@0.2.0 -> waybill-fixture-elsewhere@3.0.0"), "{e:#?}");
    assert_eq!(unresolved(&sibling.cdx), ["waybill-fixture-elsewhere"]);
}

/// FR-004, W3 (c): a member's declaration its root's lock does not hold is
/// recorded, counted in C105, and npm is not claimed complete.
#[test]
fn s1992_us2_an_unresolved_member_declaration_lowers_the_claim() {
    let w = fresh();
    let root = tree(w.path(), "workspace", "t", &[]);
    write(
        &root,
        "packages/member/package.json",
        r#"{"name":"waybill-fixture-member","version":"0.2.0","dependencies":{"waybill-fixture-dep":"^2.0.0","waybill-fixture-missing":"^1.0.0"}}"#,
    );
    let s = scan(w.path(), &root);
    assert_eq!(unresolved(&s.cdx), ["waybill-fixture-missing"], "{}", component(&s.cdx, "pkg:npm/waybill-fixture-member@0.2.0"));
    let (c104, c105) = completeness(&s.cdx);
    assert_eq!(c104, "partial");
    assert!(c105.contains("declared-dependencies-unresolved: 1 npm"), "{c105}");
    let aggregates = npm_composition(&s.cdx);
    assert!(aggregates.iter().any(|a| a == "incomplete") && !aggregates.iter().any(|a| a == "complete"), "{aggregates:?}");
    for doc in [&s.spdx2, &s.spdx3] {
        assert!(doc.to_string().contains("declared-dependencies-unresolved: 1 npm"), "an SPDX document lacks C105's code");
    }
}

/// Control for (c): the plain workspace has nothing unresolved and is complete.
fn s1992_us2_control_the_workspace_is_complete(s: &Scan) {
    assert!(unresolved(&s.cdx).is_empty());
    assert_eq!(completeness(&s.cdx), ("complete".to_string(), String::new()));
    assert!(npm_composition(&s.cdx).iter().any(|a| a == "complete"), "{:?}", npm_composition(&s.cdx));
}

/// FR-009 (d): a `package.json` the npm reader took as a project is not also
/// a file component. `order-a`, `order-b` and `workspace` are checked against
/// the scans their other tests share; `exact` here.
#[test]
fn s1992_us2_a_project_manifest_is_not_a_file() {
    let w = fresh();
    let s = scan(w.path(), &tree(w.path(), "exact", "t", &[]));
    project_manifest_is_not_a_file("exact", &s);
}

fn project_manifest_is_not_a_file(name: &str, s: &Scan) {
    assert_eq!(package_json_files(&s.cdx), 0, "{name}");
}

/// FR-009 (d), in an opened archive: the archive member's scan accounts for
/// its project manifests too (`scan_fs::scan_member`).
#[test]
fn s1992_us2_a_project_manifest_in_an_archive_is_not_a_file() {
    let w = fresh();
    let root = w.path().join("t");
    std::fs::create_dir_all(&root).unwrap();
    let body = br#"{"name":"waybill-fixture-packed","version":"1.0.0"}"#;
    let gz = flate2::write::GzEncoder::new(std::fs::File::create(root.join("bundle.tar.gz")).unwrap(), flate2::Compression::default());
    let mut tar = tar::Builder::new(gz);
    let mut header = tar::Header::new_gnu();
    header.set_size(body.len() as u64);
    header.set_mode(0o644);
    header.set_cksum();
    tar.append_data(&mut header, "proj/package.json", &body[..]).unwrap();
    tar.into_inner().unwrap().finish().unwrap();
    let s = scan(w.path(), &root);
    assert!(npm_purls(&s.cdx).contains("pkg:npm/waybill-fixture-packed@1.0.0"), "control: the archive was opened: {:#?}", npm_purls(&s.cdx));
    assert_eq!(package_json_files(&s.cdx), 0);
}

/// FR-003 (e): a lockfile-less directory under a workspace root that no
/// pattern declares is standalone: its declaration is a component.
#[test]
fn s1992_us2_an_undeclared_nested_project_is_standalone() {
    let w = fresh();
    let root = tree(w.path(), "workspace", "t", &[]);
    write(&root, "tools/helper/package.json", r#"{"name":"waybill-fixture-helper","version":"0.1.0","dependencies":{"waybill-fixture-old":"^1.0.0"}}"#);
    let s = scan(w.path(), &root);
    assert!(npm_purls(&s.cdx).contains("pkg:npm/waybill-fixture-old"), "{:#?}", npm_purls(&s.cdx));
    assert!(edges(&s.cdx).contains("waybill-fixture-helper@0.1.0 -> waybill-fixture-old"), "{:#?}", edges(&s.cdx));
    assert!(unresolved(&s.cdx).is_empty(), "{:?}", unresolved(&s.cdx));
}

/// One scan of `member-pnpm` as `t`, shared by the checks that read it.
#[test]
fn the_member_pnpm_scan_passes_every_check() {
    let w = fresh();
    let s = scan(w.path(), &tree(w.path(), "member-pnpm", "t", &[]));
    crate::common::checks::run(
        &s,
        &[
            ("s1992_us2_lockfile_records_declare_members", s1992_us2_lockfile_records_declare_members),
            ("s1992_us3_a_member_points_at_its_own_version", s1992_us3_a_member_points_at_its_own_version),
        ],
    );
}

/// FR-003 (f): pnpm declares members in its importers, and yarn Berry in its
/// `@workspace:` entries; neither needs a `workspaces` field.
fn s1992_us2_lockfile_records_declare_members(pnpm: &Scan) {
    let s = pnpm;
    assert!(unresolved(&s.cdx).is_empty(), "pnpm: {:?}", unresolved(&s.cdx));
    assert!(edges(&s.cdx).iter().any(|e| e.starts_with("waybill-fixture-member@0.2.0 -> waybill-fixture-shared@")), "pnpm: {:#?}", edges(&s.cdx));

    let w = fresh();
    let root = w.path().join("t");
    write(&root, "package.json", r#"{"name":"waybill-fixture-root","version":"1.0.0","private":true}"#);
    write(&root, "packages/member/package.json", r#"{"name":"waybill-fixture-member","version":"0.2.0","dependencies":{"waybill-fixture-shared":"1.0.0"}}"#);
    write(
        &root,
        "yarn.lock",
        "__metadata:\n  version: 8\n  cacheKey: 10c0\n\n\"waybill-fixture-member@workspace:packages/member\":\n  version: 0.0.0-use.local\n  resolution: \"waybill-fixture-member@workspace:packages/member\"\n  dependencies:\n    waybill-fixture-shared: \"npm:1.0.0\"\n  languageName: unknown\n  linkType: soft\n\n\"waybill-fixture-root@workspace:.\":\n  version: 0.0.0-use.local\n  resolution: \"waybill-fixture-root@workspace:.\"\n  languageName: unknown\n  linkType: soft\n\n\"waybill-fixture-shared@npm:1.0.0\":\n  version: 1.0.0\n  resolution: \"waybill-fixture-shared@npm:1.0.0\"\n  checksum: 10c0/bbbb\n  languageName: node\n  linkType: hard\n",
    );
    let s = scan(w.path(), &root);
    assert!(unresolved(&s.cdx).is_empty(), "Berry: {:?}", unresolved(&s.cdx));
    assert!(edges(&s.cdx).iter().any(|e| e.starts_with("waybill-fixture-member@0.2.0 -> waybill-fixture-shared@1.0.0")), "Berry: {:#?}", edges(&s.cdx));
}

// ---------------------------------------------------------------------
// User Story 3 (#1773): a dependent points at the version its lock names
// ---------------------------------------------------------------------

/// SC-003, W5: yarn v1 and Berry resolve an entry's dependency by its range.
#[test]
fn s1992_us3_a_yarn_entry_points_at_its_locked_version() {
    for name in ["two-yarn1", "two-berry"] {
        let w = fresh();
        let s = scan(w.path(), &tree(w.path(), name, "t", &[]));
        let e = edges(&s.cdx);
        assert!(e.contains("waybill-fixture-a@1.0.0 -> waybill-fixture-shared@1.0.0"), "{name}: {e:#?}");
        assert!(!e.contains("waybill-fixture-a@1.0.0 -> waybill-fixture-shared@2.0.0"), "{name}: {e:#?}");
        assert!(e.contains("waybill-fixture-app@1.0.0 -> waybill-fixture-shared@2.0.0"), "{name}: {e:#?}");
        let shared = component(&s.cdx, "pkg:npm/waybill-fixture-shared@1.0.0");
        assert_ne!(prop(shared, "waybill:orphan-reason"), Some("dead-lockfile-entry"), "{name}: {shared}");
    }
}

/// SC-003, FR-006: a pnpm root takes the version its importer records.
#[test]
fn s1992_us3_a_pnpm_root_points_at_its_importer_version() {
    let w = fresh();
    let s = scan(w.path(), &tree(w.path(), "two-pnpm", "t", &[]));
    let e = edges(&s.cdx);
    assert!(e.contains("waybill-fixture-app@1.0.0 -> waybill-fixture-shared@1.0.0"), "{e:#?}");
    assert!(!e.contains("waybill-fixture-app@1.0.0 -> waybill-fixture-shared@2.0.0"), "{e:#?}");
    assert!(e.contains("waybill-fixture-a@1.0.0 -> waybill-fixture-shared@2.0.0"), "{e:#?}");
}

/// FR-010: a member takes the version its root's lock installs for it, and
/// the root gains no edge to a version only a member's path holds.
fn s1992_us3_a_member_points_at_its_own_version(pnpm: &Scan) {
    let s = pnpm;
    let e = edges(&s.cdx);
    assert!(e.contains("waybill-fixture-member@0.2.0 -> waybill-fixture-shared@1.0.0"), "pnpm: {e:#?}");
    assert!(!e.contains("waybill-fixture-member@0.2.0 -> waybill-fixture-shared@2.0.0"), "pnpm: {e:#?}");

    let w = fresh();
    let s = scan(w.path(), &tree(w.path(), "member-npm", "t", &[]));
    let e = edges(&s.cdx);
    assert!(e.contains("waybill-fixture-member@0.2.0 -> waybill-fixture-shared@1.0.0"), "npm: {e:#?}");
    assert!(e.contains("waybill-fixture-root@1.0.0 -> waybill-fixture-shared@2.0.0"), "npm: {e:#?}");
    assert!(!e.contains("waybill-fixture-root@1.0.0 -> waybill-fixture-shared@1.0.0"), "npm: {e:#?}");
}

/// FR-011 (research R9): a member's declaration of a sibling member is an
/// edge to the sibling, not an unresolved name.
#[test]
fn s1992_us3_a_member_declaration_of_a_sibling_resolves_to_it() {
    let w = fresh();
    let root = w.path().join("t");
    write(&root, "package.json", r#"{"name":"waybill-fixture-root","version":"1.0.0","private":true}"#);
    write(&root, "pnpm-workspace.yaml", "packages:\n  - packages/*\n");
    write(&root, "packages/core/package.json", r#"{"name":"waybill-fixture-core","version":"2.0.0","dependencies":{"waybill-fixture-shared":"1.0.0"}}"#);
    write(&root, "packages/app/package.json", r#"{"name":"waybill-fixture-app","version":"3.0.0","dependencies":{"waybill-fixture-core":"workspace:*","waybill-fixture-plugin":"1.0.0"}}"#);
    // A registry package whose snapshot depends on a workspace project
    // records it as `link:` (pnpm-vue-core's `@vitejs/plugin-vue -> vue`).
    write(
        &root,
        "pnpm-lock.yaml",
        "lockfileVersion: '9.0'\n\nimporters:\n\n  .: {}\n\n  packages/app:\n    dependencies:\n      waybill-fixture-core:\n        specifier: workspace:*\n        version: link:../core\n      waybill-fixture-plugin:\n        specifier: 1.0.0\n        version: 1.0.0(waybill-fixture-core@packages+core)\n\n  packages/core:\n    dependencies:\n      waybill-fixture-shared:\n        specifier: 1.0.0\n        version: 1.0.0\n\npackages:\n\n  waybill-fixture-plugin@1.0.0:\n    resolution: {integrity: sha512-aaaa}\n\n  waybill-fixture-shared@1.0.0:\n    resolution: {integrity: sha512-bbbb}\n\nsnapshots:\n\n  waybill-fixture-plugin@1.0.0(waybill-fixture-core@packages+core):\n    dependencies:\n      waybill-fixture-core: link:packages/core\n\n  waybill-fixture-shared@1.0.0: {}\n",
    );
    let s = scan(w.path(), &root);
    let e = edges(&s.cdx);
    assert!(e.contains("waybill-fixture-app@3.0.0 -> waybill-fixture-core@2.0.0"), "{e:#?}");
    assert!(e.contains("waybill-fixture-plugin@1.0.0 -> waybill-fixture-core@2.0.0"), "{e:#?}");
    assert!(e.contains("waybill-fixture-core@2.0.0 -> waybill-fixture-shared@1.0.0"), "{e:#?}");
    assert!(unresolved(&s.cdx).is_empty(), "{:?}", unresolved(&s.cdx));
}

/// SC-004: the controls are unchanged by US3.
#[test]
fn s1992_us3_controls() {
    for (name, want) in [
        ("two-npm", ["waybill-fixture-a@1.0.0 -> waybill-fixture-shared@1.0.0", "waybill-fixture-app@1.0.0 -> waybill-fixture-shared@2.0.0"]),
        ("two-pnpm-swap", ["waybill-fixture-a@1.0.0 -> waybill-fixture-shared@1.0.0", "waybill-fixture-app@1.0.0 -> waybill-fixture-shared@2.0.0"]),
    ] {
        let w = fresh();
        let s = scan(w.path(), &tree(w.path(), name, "t", &[]));
        let e = edges(&s.cdx);
        for edge in want {
            assert!(e.contains(edge), "{name}: {e:#?}");
        }
        assert_eq!(e.iter().filter(|x| x.contains("-> waybill-fixture-shared@")).count(), 2, "{name}: {e:#?}");
    }
}
