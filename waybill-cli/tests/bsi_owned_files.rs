//! Spec 2019 (#1926): under `--profile bsi-tr-03183`, on an installed tree,
//! every executable file an installed package owns is a component nested in
//! the package (BSI TR-03183-2 §3.2.1, §8.1.4). Trees built in code; synthetic
//! names, except the cached Rocky Linux rpm database.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

use crate::common;

use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;

use serde_json::Value;

fn put(root: &Path, rel: &str, bytes: &[u8]) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, bytes).unwrap();
}

fn executable(root: &Path, rel: &str, bytes: &[u8]) {
    put(root, rel, bytes);
    std::fs::set_permissions(root.join(rel), std::fs::Permissions::from_mode(0o755)).unwrap();
}

/// The three documents of one scan, as (CycloneDX, SPDX 2.3, SPDX 3).
fn scan(root: &Path, profile: bool) -> (Value, Value, Value) {
    common::pin_mtimes(root);
    let d = tempfile::tempdir().unwrap();
    let (c, s2, s3) = (d.path().join("o.cdx.json"), d.path().join("o.spdx.json"), d.path().join("o.spdx3.json"));
    let mut cmd = Command::new(common::bin());
    cmd.env("HOME", d.path())
        .env_remove("XDG_CACHE_HOME")
        .args(["--offline", "sbom", "scan", "--path"])
        .arg(root)
        .args(["--no-deep-hash", "--format", "cyclonedx-json,spdx-2.3-json,spdx-3-json", "--output"])
        .arg(format!("cyclonedx-json={}", c.display()))
        .arg("--output")
        .arg(format!("spdx-2.3-json={}", s2.display()))
        .arg("--output")
        .arg(format!("spdx-3-json={}", s3.display()));
    if profile {
        cmd.args(["--profile", "bsi-tr-03183"]);
    }
    let o = cmd.output().unwrap();
    assert!(o.status.success(), "scan failed: {}", String::from_utf8_lossy(&o.stderr));
    let read = |p: &Path| serde_json::from_slice::<Value>(&std::fs::read(p).unwrap()).unwrap();
    (read(&c), read(&s2), read(&s3))
}

/// (component, its parent's PURL) for every component, nested included.
fn all(cdx: &Value) -> Vec<(&Value, Option<&str>)> {
    fn walk<'a>(v: &'a Value, parent: Option<&'a str>, out: &mut Vec<(&'a Value, Option<&'a str>)>) {
        for c in v["components"].as_array().into_iter().flatten() {
            out.push((c, parent));
            walk(c, c["purl"].as_str(), out);
        }
    }
    let mut out = Vec::new();
    walk(cdx, None, &mut out);
    out
}

fn prop<'a>(c: &'a Value, name: &str) -> Option<&'a str> {
    c["properties"].as_array()?.iter().find(|p| p["name"] == name)?["value"].as_str()
}

/// The source paths of every nested file-level component, by its parent.
fn owned(cdx: &Value) -> Vec<(String, Vec<String>)> {
    let mut v: Vec<(String, Vec<String>)> = all(cdx)
        .into_iter()
        .filter(|(c, p)| p.is_some() && c["purl"].as_str().unwrap_or("").contains("?file-sha256="))
        .map(|(c, p)| {
            let paths: Vec<String> = serde_json::from_str(prop(c, "waybill:source-files").unwrap_or("[]")).unwrap();
            (p.unwrap().to_string(), paths)
        })
        .collect();
    v.sort();
    v
}

fn named<'a>(cdx: &'a Value, name: &str) -> &'a Value {
    all(cdx).into_iter().map(|(c, _)| c).find(|c| c["name"] == name).unwrap_or_else(|| panic!("no {name}"))
}

const DEBIAN: &str = "ID=debian\nVERSION_ID=12\n";
const DPKG_STATUS: &str = "Package: waybill-fixture-deb\nStatus: install ok installed\nVersion: 1.2.3-1\nArchitecture: amd64\nMaintainer: Waybill Fixture <fixture@example.invalid>\nDescription: waybill fixture\n";
const DEB: &str = "pkg:deb/debian/waybill-fixture-deb@1.2.3-1?arch=amd64&distro=debian-12";

/// A dpkg package owning an ELF, a `#!` script, a Perl module, a
/// configuration file, a symlink and a path not in the tree.
fn dpkg_tree(root: &Path) {
    put(root, "etc/os-release", DEBIAN.as_bytes());
    put(root, "var/lib/dpkg/status", DPKG_STATUS.as_bytes());
    put(
        root,
        "var/lib/dpkg/info/waybill-fixture-deb.list",
        b"/.\n/usr\n/usr/bin\n/usr/bin/waybill-fixture-tool\n/usr/share/waybill-fixture/run\n/usr/share/perl5/Waybill/Fixture.pm\n/etc/waybill-fixture.conf\n/usr/bin/waybill-fixture-link\n/usr/share/doc/waybill-fixture/README\n",
    );
    executable(root, "usr/bin/waybill-fixture-tool", &common::archives::elf());
    executable(root, "usr/share/waybill-fixture/run", b"#!/bin/sh\necho waybill-fixture\n");
    put(root, "usr/share/perl5/Waybill/Fixture.pm", b"package Waybill::Fixture;\n1;\n");
    put(root, "etc/waybill-fixture.conf", b"key = value\n");
    std::os::unix::fs::symlink("waybill-fixture-tool", root.join("usr/bin/waybill-fixture-link")).unwrap();
}

/// US1, FR-001: the ELF, the script and the module are components nested in
/// their package, with SHA-256, SHA-512 and the profile's filename; the
/// configuration file, the symlink and the missing path are not.
#[test]
fn a_packages_executable_files_are_components_in_it() {
    let t = tempfile::tempdir().unwrap();
    dpkg_tree(t.path());
    let (cdx, spdx, spdx3) = scan(t.path(), true);
    assert_eq!(
        owned(&cdx),
        vec![
            (DEB.to_string(), vec!["usr/bin/waybill-fixture-tool".to_string()]),
            (DEB.to_string(), vec!["usr/share/perl5/Waybill/Fixture.pm".to_string()]),
            (DEB.to_string(), vec!["usr/share/waybill-fixture/run".to_string()]),
        ]
    );
    let tool = named(&cdx, "waybill-fixture-tool");
    let algs: Vec<&str> = tool["hashes"].as_array().unwrap().iter().filter_map(|h| h["alg"].as_str()).collect();
    assert_eq!(algs, ["SHA-256", "SHA-512"]);
    assert_eq!(prop(tool, "bsi:component:filename"), Some("waybill-fixture-tool"));
    assert_eq!(prop(tool, "bsi:component:executable"), Some("executable"));
    assert_eq!(prop(named(&cdx, "Fixture.pm"), "bsi:component:executable"), Some("executable"));
    assert!(all(&cdx).iter().all(|(c, _)| c["name"] != "waybill-fixture.conf"), "configuration is not executable");
    // SPDX 2.3 contains it; SPDX 3 too.
    let tool23 = spdx["packages"].as_array().unwrap().iter().find(|p| p["name"] == "waybill-fixture-tool").unwrap();
    let id = tool23["SPDXID"].as_str().unwrap();
    assert!(
        spdx["relationships"].as_array().unwrap().iter().any(|r| r["relationshipType"] == "CONTAINS" && r["relatedSpdxElement"] == id),
        "no CONTAINS edge to {id}"
    );
    assert!(spdx3.to_string().contains("waybill-fixture-tool"));
    // FR-005: valid CycloneDX, and none of them unowned.
    let errors = common::cdx_schema::cdx_validation_errors(&cdx);
    assert!(errors.is_empty(), "{errors:#?}");
    for (c, _) in all(&cdx).into_iter().filter(|(c, _)| c["purl"].as_str().unwrap_or("").contains("?file-sha256=")) {
        assert!(prop(c, "waybill:orphan-reason").is_none(), "{c}");
    }
}

/// FR-002: without the profile, no file of the package is a nested component.
#[test]
fn without_the_profile_nothing_is_added() {
    let t = tempfile::tempdir().unwrap();
    dpkg_tree(t.path());
    let (cdx, _, _) = scan(t.path(), false);
    assert!(owned(&cdx).is_empty(), "{:?}", owned(&cdx));
}

/// US3.2, D5: without deep hashing the owned ELF was a file-tier orphan; under
/// the profile it is the nested component, and no file-tier copy remains.
#[test]
fn an_owned_file_tier_orphan_becomes_the_nested_component() {
    let t = tempfile::tempdir().unwrap();
    dpkg_tree(t.path());
    let tier = |cdx: &Value| {
        all(cdx).into_iter().filter(|(c, _)| prop(c, "waybill:component-tier") == Some("file") && c["name"] == "waybill-fixture-tool").count()
    };
    let (plain, _, _) = scan(t.path(), false);
    assert_eq!(tier(&plain), 1, "control: the plain scan reports it as a file-tier orphan");
    let (bsi, _, _) = scan(t.path(), true);
    assert_eq!(tier(&bsi), 0);
}

/// D5: a hard link and a copy of an owned file are further paths of one
/// component.
#[test]
fn a_hard_link_and_a_copy_are_one_component() {
    let t = tempfile::tempdir().unwrap();
    dpkg_tree(t.path());
    std::fs::hard_link(t.path().join("usr/bin/waybill-fixture-tool"), t.path().join("usr/bin/waybill-fixture-alias")).unwrap();
    std::fs::copy(t.path().join("usr/bin/waybill-fixture-tool"), t.path().join("usr/lib/waybill-fixture-copy")).ok();
    put(t.path(), "usr/lib/waybill-fixture-copy", &common::archives::elf());
    let list = std::fs::read_to_string(t.path().join("var/lib/dpkg/info/waybill-fixture-deb.list")).unwrap();
    put(
        t.path(),
        "var/lib/dpkg/info/waybill-fixture-deb.list",
        format!("{list}/usr/bin/waybill-fixture-alias\n/usr/lib/waybill-fixture-copy\n").as_bytes(),
    );
    let (cdx, _, _) = scan(t.path(), true);
    let tool = owned(&cdx).into_iter().find(|(_, p)| p.iter().any(|x| x.ends_with("waybill-fixture-tool"))).unwrap();
    assert_eq!(
        tool.1,
        vec!["usr/bin/waybill-fixture-alias", "usr/bin/waybill-fixture-tool", "usr/lib/waybill-fixture-copy"],
    );
    assert_eq!(owned(&cdx).len(), 3, "{:?}", owned(&cdx));
}

/// US1.3, D1: a tree with no package database is not an installed tree.
#[test]
fn a_source_tree_gets_nothing_added() {
    let t = tempfile::tempdir().unwrap();
    put(t.path(), "package.json", br#"{"name":"waybill-fixture-app","version":"1.0.0"}"#);
    executable(t.path(), "scripts/build.sh", b"#!/bin/sh\necho build\n");
    let (cdx, _, _) = scan(t.path(), true);
    assert!(owned(&cdx).is_empty());
}

/// (label, tree builder, owner PURL prefix, the owned file's path).
type Case = (&'static str, Box<dyn Fn(&Path)>, &'static str, &'static str);

/// US2: apk, alpm, opkg and pip owners. rpm is not here: no cached rpm
/// database carries file lists (they are fixture-shaped), and its lister is
/// `rpm::read_file_lists`, which the reader's own tests cover.
#[test]
fn each_owner_kind_gives_its_executable_files() {
    let cases: Vec<Case> = vec![
        (
            "apk",
            Box::new(|r: &Path| {
                put(r, "etc/os-release", b"ID=alpine\nVERSION_ID=3.20.0\n");
                put(r, "lib/apk/db/installed", b"C:Q1waybillfixtureAAAAAAAAAAAAAAAA=\nP:waybill-fixture-apk\nV:1.2.3-r0\nA:x86_64\nT:waybill fixture\nL:MIT\nF:usr/bin\nR:waybill-fixture-apk-tool\n\n");
                executable(r, "usr/bin/waybill-fixture-apk-tool", &common::archives::elf());
            }),
            "pkg:apk/",
            "usr/bin/waybill-fixture-apk-tool",
        ),
        (
            "alpm",
            Box::new(|r: &Path| {
                put(r, "etc/os-release", b"ID=arch\n");
                put(r, "var/lib/pacman/local/waybill-fixture-alpm-1.2.3-1/desc", b"%NAME%\nwaybill-fixture-alpm\n\n%VERSION%\n1.2.3-1\n\n%ARCH%\nx86_64\n");
                put(r, "var/lib/pacman/local/waybill-fixture-alpm-1.2.3-1/files", b"%FILES%\nusr/\nusr/bin/\nusr/bin/waybill-fixture-alpm-tool\n");
                executable(r, "usr/bin/waybill-fixture-alpm-tool", &common::archives::elf());
            }),
            "pkg:alpm/",
            "usr/bin/waybill-fixture-alpm-tool",
        ),
        (
            "opkg",
            Box::new(|r: &Path| {
                put(r, "var/lib/opkg/status", b"Package: waybill-fixture-opkg\nVersion: 1.2.3\nArchitecture: waybill-fixture-arch\nLicense: MIT\nDescription: waybill fixture\nStatus: install user installed\nInstalled-Time: 1700000000\n");
                put(r, "usr/lib/opkg/info/waybill-fixture-opkg.list", b"/usr/bin/waybill-fixture-opkg-tool\n");
                executable(r, "usr/bin/waybill-fixture-opkg-tool", &common::archives::elf());
            }),
            "pkg:opkg/",
            "usr/bin/waybill-fixture-opkg-tool",
        ),
        (
            "pip",
            // In an OS image: a tree of language packages alone (a
            // virtualenv) is not an installed tree (spec D1).
            Box::new(|r: &Path| {
                put(r, "etc/os-release", DEBIAN.as_bytes());
                put(r, "var/lib/dpkg/status", DPKG_STATUS.as_bytes());
                // A database that lists files: one with none claims nothing,
                // and the tree is not recognised as installed.
                put(r, "var/lib/dpkg/info/waybill-fixture-deb.list", b"/etc/os-release\n");
                let sp = "usr/lib/python3.12/site-packages";
                put(r, &format!("{sp}/waybill_fixture_py-1.0.0.dist-info/METADATA"), b"Metadata-Version: 2.1\nName: waybill-fixture-py\nVersion: 1.0.0\n");
                put(
                    r,
                    &format!("{sp}/waybill_fixture_py-1.0.0.dist-info/RECORD"),
                    b"waybill_fixture_py/__init__.py,,\nwaybill_fixture_py/data.json,,\nwaybill_fixture_py-1.0.0.dist-info/METADATA,,\n",
                );
                put(r, &format!("{sp}/waybill_fixture_py/__init__.py"), b"VALUE = 1\n");
                put(r, &format!("{sp}/waybill_fixture_py/data.json"), b"{}\n");
            }),
            "pkg:pypi/",
            "usr/lib/python3.12/site-packages/waybill_fixture_py/__init__.py",
        ),
    ];
    for (label, build, owner_prefix, path) in cases {
        let t = tempfile::tempdir().unwrap();
        build(t.path());
        let (cdx, _, _) = scan(t.path(), true);
        let got = owned(&cdx);
        assert!(
            got.iter().any(|(o, p)| o.starts_with(owner_prefix) && p == &vec![path.to_string()]),
            "{label}: {got:?}"
        );
        assert!(got.iter().all(|(o, _)| o.starts_with(owner_prefix)), "{label}: {got:?}");
    }
}

/// A pip package in `site-packages`, owning `files` (relative to its
/// package directory) through its `RECORD`.
fn pip_package(root: &Path, files: &[(&str, &[u8])]) {
    let sp = "usr/lib/python3.12/site-packages";
    put(root, &format!("{sp}/waybill_fixture_py-1.0.0.dist-info/METADATA"), b"Metadata-Version: 2.1\nName: waybill-fixture-py\nVersion: 1.0.0\n");
    let record: String = files.iter().map(|(f, _)| format!("waybill_fixture_py/{f},,\n")).collect();
    put(root, &format!("{sp}/waybill_fixture_py-1.0.0.dist-info/RECORD"), record.as_bytes());
    for (f, bytes) in files {
        put(root, &format!("{sp}/waybill_fixture_py/{f}"), bytes);
    }
}

/// D1: a virtualenv, language packages with no OS database, is not an
/// installed tree, so its pip files are not added.
#[test]
fn a_virtualenv_is_not_an_installed_tree() {
    let t = tempfile::tempdir().unwrap();
    pip_package(t.path(), &[("__init__.py", b"VALUE = 1\n")]);
    let (cdx, _, _) = scan(t.path(), true);
    assert!(all(&cdx).iter().any(|(c, _)| c["purl"].as_str().unwrap_or("").starts_with("pkg:pypi/")), "control: the package is read");
    assert!(owned(&cdx).is_empty(), "{:?}", owned(&cdx));
}

/// US3.1, D5: a pip-owned binary the binary tier already made a component is
/// not added again; its `.py` sibling is.
#[test]
fn a_pip_owned_binary_stays_one_component() {
    let t = tempfile::tempdir().unwrap();
    put(t.path(), "etc/os-release", DEBIAN.as_bytes());
    put(t.path(), "var/lib/dpkg/status", DPKG_STATUS.as_bytes());
    put(t.path(), "var/lib/dpkg/info/waybill-fixture-deb.list", b"/etc/os-release\n");
    pip_package(t.path(), &[("_native.so", &common::archives::elf()), ("__init__.py", b"VALUE = 1\n")]);
    let (cdx, _, _) = scan(t.path(), true);
    let natives: Vec<_> = all(&cdx).into_iter().filter(|(c, _)| c["name"] == "_native.so").collect();
    assert_eq!(natives.len(), 1, "{natives:#?}");
    assert!(owned(&cdx).iter().any(|(o, p)| o.starts_with("pkg:pypi/") && p[0].ends_with("waybill_fixture_py/__init__.py")), "{:?}", owned(&cdx));
}

/// R2: a multi-arch dpkg package's list is `<name>:<arch>.list`.
#[test]
fn a_multiarch_dpkg_list_is_read() {
    let t = tempfile::tempdir().unwrap();
    put(t.path(), "etc/os-release", DEBIAN.as_bytes());
    put(t.path(), "var/lib/dpkg/status", DPKG_STATUS.as_bytes());
    put(t.path(), "var/lib/dpkg/info/waybill-fixture-deb:amd64.list", b"/usr/bin/waybill-fixture-tool\n");
    executable(t.path(), "usr/bin/waybill-fixture-tool", &common::archives::elf());
    let (cdx, _, _) = scan(t.path(), true);
    assert_eq!(owned(&cdx), vec![(DEB.to_string(), vec!["usr/bin/waybill-fixture-tool".to_string()])]);
}

/// D5: an owned file whose bytes an earlier pass's component already has (an
/// unowned copy the binary tier made a file-level component) is not added
/// again: the two would share the content-keyed PURL.
#[test]
fn an_owned_copy_of_an_existing_binary_is_not_a_second_component() {
    let t = tempfile::tempdir().unwrap();
    dpkg_tree(t.path());
    executable(t.path(), "opt/waybill-fixture-free/waybill-fixture-tool", &common::archives::elf());
    let (cdx, _, _) = scan(t.path(), true);
    let sha = |c: &Value| c["purl"].as_str().unwrap_or("").split("file-sha256=").nth(1).map(str::to_string);
    let shas: Vec<String> = all(&cdx).into_iter().filter_map(|(c, _)| sha(c)).collect();
    let mut unique = shas.clone();
    unique.sort();
    unique.dedup();
    assert_eq!(shas.len(), unique.len(), "one component per content: {shas:?}");
    assert!(owned(&cdx).iter().all(|(_, p)| !p.contains(&"usr/bin/waybill-fixture-tool".to_string())), "{:?}", owned(&cdx));
}

/// Security (SECURITY.md, path traversal): a listed path that leaves the
/// root, by `..` or through a directory symlink to an outside directory, is
/// never read, hashed or reported.
#[test]
fn a_listed_path_outside_the_root_is_never_read() {
    let outside = tempfile::tempdir().unwrap();
    executable(outside.path(), "waybill-fixture-secret", b"#!/bin/sh\necho secret\n");
    let t = tempfile::tempdir().unwrap();
    dpkg_tree(t.path());
    std::os::unix::fs::symlink(outside.path(), t.path().join("usr/lib-escape")).unwrap();
    let depth = t.path().components().count();
    let dotdots = "../".repeat(depth);
    let escape = format!("/{dotdots}{}", outside.path().join("waybill-fixture-secret").display().to_string().trim_start_matches('/'));
    let list = std::fs::read_to_string(t.path().join("var/lib/dpkg/info/waybill-fixture-deb.list")).unwrap();
    put(
        t.path(),
        "var/lib/dpkg/info/waybill-fixture-deb.list",
        format!("{list}{escape}\n/usr/lib-escape/waybill-fixture-secret\n").as_bytes(),
    );
    let (cdx, _, _) = scan(t.path(), true);
    assert!(all(&cdx).iter().all(|(c, _)| c["name"] != "waybill-fixture-secret"), "{:?}", owned(&cdx));
    // CONTROL: the package's own files are still components.
    assert_eq!(owned(&cdx).len(), 3, "{:?}", owned(&cdx));
}
