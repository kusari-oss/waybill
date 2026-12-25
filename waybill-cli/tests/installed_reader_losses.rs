//! Spec 2008: a reader that skips part of an input says so (#2156), for the
//! installed, image and repository readers. Trees built in code, as
//! `measurements/probe.py` builds them. Synthetic names only.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

use crate::common;

use std::path::Path;
use std::process::Command;

use common::archives::{file, gzip, tar};
use common::git_fixture::GitFixture;
use serde_json::Value;

/// Bytes no `read_to_string` accepts.
const BAD: &[u8] = b"waybill-fixture\n\xff\xfe\n";
const SHA: &str = "0123456789abcdef0123456789abcdef01234567";
const PC_OK: &str = "prefix=/usr\nName: waybill-fixture-ok\nDescription: x\nVersion: 1.0.0\n";
const LAYER: &str = "BBFILE_COLLECTIONS += \"waybill-fixture\"\nLAYERSERIES_COMPAT_waybill-fixture = \"scarthgap\"\n";
const RECIPE: &str = "SUMMARY = \"waybill fixture\"\nLICENSE = \"MIT\"\n";
const IMAGES: &str = "build/tmp/deploy/images/qemux86-64/";

fn put(root: &Path, rel: &str, data: impl AsRef<[u8]>) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, data).unwrap();
}

/// An `--offline` CycloneDX scan of `root`, with `home` as `HOME` and git
/// reading no system or global config.
fn scan_with_home(root: &Path, home: &Path) -> Value {
    let d = tempfile::tempdir().unwrap();
    let out = d.path().join("o.cdx.json");
    let o = Command::new(common::bin())
        .env("HOME", home)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", home.join(".gitconfig"))
        .env_remove("XDG_CACHE_HOME")
        .env("WAYBILL_DEPS_DEV_CACHE_DIR", d.path().join("empty"))
        .arg("--offline")
        .args(["sbom", "scan", "--path"])
        .arg(root)
        .args(["--no-deep-hash", "--format", "cyclonedx-json", "--output"])
        .arg(format!("cyclonedx-json={}", out.display()))
        .output()
        .unwrap();
    assert!(o.status.success(), "scan {} failed: {}", root.display(), String::from_utf8_lossy(&o.stderr));
    serde_json::from_str(&std::fs::read_to_string(out).unwrap()).unwrap()
}

/// A tree built by `build`, scanned once.
fn scanned(build: impl FnOnce(&Path)) -> Value {
    let t = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    build(t.path());
    scan_with_home(t.path(), home.path())
}

fn prop(cdx: &Value, name: &str) -> Option<String> {
    cdx["metadata"]["properties"].as_array()?.iter().find(|p| p["name"] == name)?["value"].as_str().map(str::to_string)
}

/// The C255 entries, as (cataloger, reason, file).
fn c255(cdx: &Value) -> Vec<(String, String, String)> {
    let Some(raw) = prop(cdx, "waybill:cataloger-failures") else { return Vec::new() };
    let v: Vec<Value> = serde_json::from_str(&raw).unwrap();
    let s = |f: &Value, k: &str| f[k].as_str().unwrap_or_default().to_string();
    v.iter().map(|f| (s(f, "cataloger"), s(f, "reason"), s(f, "file"))).collect()
}

/// The C341 items, as (reason, declaration, file).
fn c341(cdx: &Value) -> Vec<(String, String, String)> {
    let Some(raw) = prop(cdx, "waybill:unnamed-declarations") else { return Vec::new() };
    let v: Vec<Value> = serde_json::from_str(&raw).unwrap();
    let s = |f: &Value, k: &str| f[k].as_str().unwrap_or_default().to_string();
    let mut out: Vec<_> = v.iter().map(|f| (s(f, "reason"), s(f, "declaration"), s(f, "file"))).collect();
    out.sort();
    out
}

fn c104(cdx: &Value) -> String {
    prop(cdx, "waybill:graph-completeness").unwrap()
}

fn purls(cdx: &Value) -> Vec<String> {
    cdx["components"].as_array().into_iter().flatten().filter_map(|c| c["purl"].as_str().map(str::to_string)).collect()
}

fn entry(cataloger: &str, reason: &str, file: &str) -> (String, String, String) {
    (cataloger.to_string(), reason.to_string(), file.to_string())
}

fn item(reason: &str, declaration: &str, file: &str, reader: &str) -> (String, String, String, String) {
    (reason.to_string(), declaration.to_string(), file.to_string(), reader.to_string())
}

/// The document records exactly `want255` and `want341`, and is not
/// `complete`. C341 carries no reader: C105's `declarations-unread` names it.
fn assert_records(cdx: &Value, want255: &[(String, String, String)], want341: &[(String, String, String, String)]) {
    assert_eq!(c255(cdx), want255, "C255");
    let items: Vec<_> = want341.iter().map(|(r, d, f, _)| (r.clone(), d.clone(), f.clone())).collect();
    assert_eq!(c341(cdx), items, "C341");
    if let Some((.., reader)) = want341.first() {
        let reason = prop(cdx, "waybill:graph-completeness-reason").unwrap_or_default();
        assert!(reason.contains(&format!("declarations-unread: {} {reader}", want341.len())), "{reason}");
    }
    assert_ne!(c104(cdx), "complete");
}

// ---------------------------------------------------------------- git-submodule

fn section(name: &str, path: Option<&str>, url: &str) -> String {
    let path = path.map(|p| format!("\tpath = {p}\n")).unwrap_or_default();
    format!("[submodule \"{name}\"]\n{path}\turl = {url}\n")
}

const DEP_URL: &str = "https://github.com/waybill-fixture/waybill-fixture-dep.git";

/// A repository at the fixture's `repo/`, with `gitmodules` committed and a
/// gitlink at each of `links`. Returns the documents of its scan.
fn submodule_scan(gitmodules: &[u8], links: &[&str]) -> Value {
    let fx = GitFixture::new();
    let dir = fx.path("repo");
    std::fs::create_dir_all(&dir).unwrap();
    fx.git(&dir, &["init", "-q"]);
    std::fs::write(dir.join(".gitmodules"), gitmodules).unwrap();
    for l in links {
        fx.git(&dir, &["update-index", "--add", "--cacheinfo", &format!("160000,{SHA},{l}")]);
    }
    fx.git(&dir, &["add", ".gitmodules"]);
    fx.git(&dir, &["commit", "-q", "-m", "w"]);
    scan_with_home(&dir, &fx.home())
}

#[test]
fn s2008_git_submodule_records_what_it_skips() {
    // E: a section with no `path`, beside one that is read.
    let d = submodule_scan(
        format!("{}{}", section("a", None, DEP_URL), section("b", Some("waybill-fixture-b"), DEP_URL)).as_bytes(),
        &["waybill-fixture-b"],
    );
    assert_records(&d, &[entry("git-submodule", "unreadable-entry", ".gitmodules")], &[]);
    // F: a `.gitmodules` that does not read.
    let d = submodule_scan(BAD, &[]);
    assert_records(&d, &[entry("git-submodule", "unreadable-entry", ".gitmodules")], &[]);
    // U: an unsafe path, by its section; still counted in C222.
    let d = submodule_scan(
        format!("{}{}", section("a", Some("../waybill-fixture-a"), DEP_URL), section("b", Some("waybill-fixture-b"), DEP_URL))
            .as_bytes(),
        &["waybill-fixture-b"],
    );
    assert_records(&d, &[], &[item("form-not-read", "submodule \"a\"", ".gitmodules", "git-submodule")]);
    assert!(prop(&d, "waybill:git-submodule-coverage").unwrap().contains("\"unsafe-path-or-url\":1"));
    // N: a gitlink whose URL gives no name.
    let d = submodule_scan(section("a", Some("waybill-fixture-a"), "https://example.invalid/.git").as_bytes(), &["waybill-fixture-a"]);
    assert_records(&d, &[], &[item("name-not-a-purl", "waybill-fixture-a", ".gitmodules", "git-submodule")]);
}

/// C: a declaration with no gitlink is only counted.
#[test]
fn s2008_git_submodule_counts_only_a_missing_gitlink() {
    let d = submodule_scan(
        format!("{}{}", section("a", Some("waybill-fixture-a"), DEP_URL), section("b", Some("waybill-fixture-b"), DEP_URL))
            .as_bytes(),
        &["waybill-fixture-b"],
    );
    assert!(c255(&d).is_empty() && c341(&d).is_empty(), "{:?} {:?}", c255(&d), c341(&d));
    assert!(prop(&d, "waybill:git-submodule-coverage").unwrap().contains("\"no-gitlink\":1"));
    assert_eq!(c104(&d), "complete");
}

// ---------------------------------------------------------------- installed-lib

fn with_ok_pc(t: &Path) {
    put(t, "lib/pkgconfig/waybill-fixture-ok.pc", PC_OK);
}

#[test]
fn s2008_installed_lib_records_an_unread_version() {
    let d = scanned(|t| {
        with_ok_pc(t);
        put(t, "lib/pkgconfig/waybill-fixture-a.pc", "prefix=/usr\nName: waybill-fixture-a\nVersion: ${undefined}\n");
        put(t, "lib/pkgconfig/waybill-fixture-b.pc", "Name: waybill-fixture-b\n");
        put(t, "lib/cmake/WaybillFixtureC/WaybillFixtureCConfigVersion.cmake", "set(PACKAGE_VERSION ${FOO_VERSION})\n");
    });
    assert_records(
        &d,
        &[],
        &[
            item("form-not-read", "WaybillFixtureC", "lib/cmake/WaybillFixtureC/WaybillFixtureCConfigVersion.cmake", "installed-lib"),
            item("form-not-read", "waybill-fixture-a", "lib/pkgconfig/waybill-fixture-a.pc", "installed-lib"),
            item("form-not-read", "waybill-fixture-b", "lib/pkgconfig/waybill-fixture-b.pc", "installed-lib"),
        ],
    );
    assert!(prop(&d, "waybill:graph-completeness-reason").unwrap().contains("declarations-unread: 3 installed-lib"));
}

#[test]
fn s2008_installed_lib_records_a_file_not_read() {
    let d = scanned(|t| {
        with_ok_pc(t);
        put(t, "lib/pkgconfig/waybill-fixture-a.pc", BAD);
    });
    assert_records(&d, &[entry("installed-lib", "unreadable-entry", "lib/pkgconfig/waybill-fixture-a.pc")], &[]);
    // L: over the 1 MiB cap, though it would parse.
    let d = scanned(|t| {
        with_ok_pc(t);
        let mut big = "prefix=/usr\nName: waybill-fixture-a\nVersion: 1.0.0\n".to_string();
        big.push_str(&"#".repeat(1024 * 1024 + 1));
        put(t, "lib/pkgconfig/waybill-fixture-a.pc", big);
    });
    assert_records(&d, &[entry("installed-lib", "limit-reached", "lib/pkgconfig/waybill-fixture-a.pc")], &[]);
    assert!(prop(&d, "waybill:installed-library-coverage").unwrap().contains("\"malformed\":1"));
}

/// C: a file outside every prefix is only counted.
#[test]
fn s2008_installed_lib_counts_only_an_unrecognised_location() {
    let d = scanned(|t| {
        with_ok_pc(t);
        put(t, "waybill-fixture-x/waybill-fixture-x.pc", "prefix=/usr\nName: waybill-fixture-x\nVersion: 1.0.0\n");
    });
    assert!(c255(&d).is_empty() && c341(&d).is_empty(), "{:?} {:?}", c255(&d), c341(&d));
    assert!(prop(&d, "waybill:installed-library-coverage").unwrap().contains("\"unrecognised-location\":1"));
    assert_eq!(c104(&d), "complete");
}

// ---------------------------------------------------------------- ipk

/// A gzip(tar) `.ipk` whose `control.tar.gz` member is 17 MiB of zeros: over
/// the reader's 16 MiB cap, and small on disk.
fn oversize_ipk() -> Vec<u8> {
    gzip(&tar(&[file("./debian-binary", b"2.0\n"), file("./control.tar.gz", &vec![0; 17 * 1024 * 1024]), file("./data.tar.gz", b"")]))
}

#[test]
fn s2008_ipk_records_an_archive_not_read() {
    // F, salvaged from its name: the component is still emitted.
    let d = scanned(|t| put(t, "pkgs/waybill-fixture-a_1.0.0_all.ipk", BAD));
    assert_records(&d, &[entry("ipk_file", "unreadable-entry", "pkgs/waybill-fixture-a_1.0.0_all.ipk")], &[]);
    assert!(purls(&d).contains(&"pkg:opkg/waybill-fixture-a@1.0.0?arch=all".to_string()), "{:?}", purls(&d));
    // F, not salvaged.
    let d = scanned(|t| put(t, "pkgs/waybill-fixture-garbage.ipk", BAD));
    assert_records(&d, &[entry("ipk_file", "unreadable-entry", "pkgs/waybill-fixture-garbage.ipk")], &[]);
    // L: a control archive over the cap.
    let d = scanned(|t| put(t, "pkgs/waybill-fixture-big_1.0.0_all.ipk", oversize_ipk()));
    assert_records(&d, &[entry("ipk_file", "limit-reached", "pkgs/waybill-fixture-big_1.0.0_all.ipk")], &[]);
    assert!(purls(&d).contains(&"pkg:opkg/waybill-fixture-big@1.0.0?arch=all".to_string()), "{:?}", purls(&d));
}

// ---------------------------------------------------------------- therock

const MANIFEST: &str = "share/therock/therock_manifest.json";

fn therock(commit: &str, pin: &str, url: &str) -> String {
    serde_json::json!({
        "the_rock_commit": commit,
        "rocm_package_version": "7.0.0",
        "submodules": [{
            "submodule_name": "waybill-fixture-sub",
            "submodule_path": "waybill-fixture-sub",
            "submodule_url": url,
            "pin_sha": pin,
            "patches": []
        }]
    })
    .to_string()
}

const SUB_URL: &str = "https://github.com/waybill-fixture/waybill-fixture-sub.git";

#[test]
fn s2008_therock_records_what_it_skips() {
    let d = scanned(|t| put(t, MANIFEST, "{ "));
    assert_records(&d, &[entry("therock", "unreadable-entry", MANIFEST)], &[]);
    let d = scanned(|t| put(t, MANIFEST, therock(SHA, "main", SUB_URL)));
    assert_records(&d, &[], &[item("form-not-read", "waybill-fixture-sub main", MANIFEST, "therock")]);
    let d = scanned(|t| put(t, MANIFEST, therock("main", SHA, SUB_URL)));
    assert_records(&d, &[], &[item("form-not-read", "the_rock_commit main", MANIFEST, "therock")]);
    let d = scanned(|t| put(t, MANIFEST, therock(SHA, SHA, "https://example.invalid/.git")));
    assert_records(&d, &[], &[item("name-not-a-purl", "waybill-fixture-sub", MANIFEST, "therock")]);
    // Control: a manifest that reads gives TheRock and its submodule.
    let d = scanned(|t| put(t, MANIFEST, therock(SHA, SHA, SUB_URL)));
    assert!(c255(&d).is_empty() && c341(&d).is_empty());
    assert_eq!(purls(&d).len(), 2, "{:?}", purls(&d));
}

// ---------------------------------------------------------------- yocto

fn layer(t: &Path) {
    put(t, "meta-waybill/conf/layer.conf", LAYER);
}

#[test]
fn s2008_yocto_image_manifest_records_what_it_skips() {
    let m = format!("{IMAGES}core-image-minimal.manifest");
    let d = scanned(|t| put(t, &m, BAD));
    assert_records(&d, &[entry("yocto_manifest", "unreadable-entry", &m)], &[]);
    let d = scanned(|t| put(t, &m, "waybill-fixture-a core2-64 1.0.0\nwaybill-fixture-b core2-64\n"));
    assert_records(&d, &[entry("yocto_manifest", "unreadable-entry", &m)], &[]);
    assert_eq!(purls(&d).len(), 1, "the good line is read: {:?}", purls(&d));
}

#[test]
fn s2008_yocto_recipes_record_what_they_skip() {
    const OK: &str = "meta-waybill/recipes-x/ok/waybill-fixture-ok_1.0.bb";
    // F: `layer.conf` does not read.
    let d = scanned(|t| {
        put(t, "meta-waybill/conf/layer.conf", BAD);
        put(t, OK, RECIPE);
    });
    assert_records(&d, &[entry("yocto_layers", "unreadable-entry", "meta-waybill/conf/layer.conf")], &[]);
    // U: a file name with `${`, and `PV` git without `SRCREV`.
    for name in ["waybill-fixture-${PN}_1.0.bb", "waybill-fixture-a_git.bb"] {
        let rel = format!("meta-waybill/recipes-x/a/{name}");
        let d = scanned(|t| {
            layer(t);
            put(t, OK, RECIPE);
            put(t, &rel, RECIPE);
        });
        assert_records(&d, &[], &[item("form-not-read", name, &rel, "yocto_layers")]);
    }
    // F: a body that does not read. The recipe is still emitted.
    let a = "meta-waybill/recipes-x/a/waybill-fixture-a_1.0.bb";
    let d = scanned(|t| {
        layer(t);
        put(t, a, BAD);
    });
    assert_records(&d, &[entry("yocto_layers", "unreadable-entry", a)], &[]);
    assert!(purls(&d).iter().any(|p| p.contains("waybill-fixture-a@1.0")), "{:?}", purls(&d));
    // F: an include that exists and does not read.
    let inc = "meta-waybill/recipes-x/a/waybill-fixture-a.inc";
    let d = scanned(|t| {
        layer(t);
        put(t, a, format!("{RECIPE}require waybill-fixture-a.inc\n"));
        put(t, inc, BAD);
    });
    assert_records(&d, &[entry("yocto_layers", "unreadable-entry", inc)], &[]);
    // F: one found in an ancestor directory, as BitBake's layer search would.
    let up = "meta-waybill/recipes-x/waybill-fixture-up.inc";
    let d = scanned(|t| {
        layer(t);
        put(t, a, format!("{RECIPE}require waybill-fixture-up.inc\n"));
        put(t, up, BAD);
    });
    assert_records(&d, &[entry("yocto_layers", "unreadable-entry", up)], &[]);
    // L: the ninth include down is past the 8-deep limit.
    let d = scanned(|t| {
        layer(t);
        put(t, a, format!("{RECIPE}require waybill-fixture-1.inc\n"));
        for i in 1..10 {
            put(t, &format!("meta-waybill/recipes-x/a/waybill-fixture-{i}.inc"), format!("require waybill-fixture-{}.inc\n", i + 1));
        }
    });
    assert_records(&d, &[entry("yocto_layers", "limit-reached", "meta-waybill/recipes-x/a/waybill-fixture-8.inc")], &[]);
}

/// An include found on neither path (BitBake's `BBPATH`) and a cycle are not
/// recorded (D5).
#[test]
fn s2008_yocto_records_no_unresolved_or_cyclic_include() {
    let a = "meta-waybill/recipes-x/a/waybill-fixture-a_1.0.bb";
    let d = scanned(|t| {
        layer(t);
        put(t, a, format!("{RECIPE}require waybill-fixture-elsewhere.inc\nrequire waybill-fixture-c.inc\n"));
        put(t, "meta-waybill/recipes-x/a/waybill-fixture-c.inc", "require waybill-fixture-c.inc\n");
    });
    assert!(c255(&d).is_empty() && c341(&d).is_empty(), "{:?} {:?}", c255(&d), c341(&d));
}
