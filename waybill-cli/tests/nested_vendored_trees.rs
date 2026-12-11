//! Spec 1687 (#1819): a tree vendored inside another vendored tree is its own
//! bundled tree, named through `BUNDLED_ALIASES`.
//!
//! Synthetic ELF shared libraries whose `.rodata` holds compiled-source
//! paths, the shape spec 1534's `installed_lib_embedded_paths.rs` uses.
//! Every scan is checked with `assert_parity` on the written documents.

#![allow(clippy::unwrap_used)]

#[allow(unused_imports)]

use crate::common;

use std::path::Path;

use common::installed_lib::{components, doc_field_all_formats, elf_shared_lib, prop, Docs};
use serde_json::Value;

const C228: &str = "waybill:bundled-source-trees";
const C254: &str = "waybill:bundled-tree-directory";

/// An ELF shared library whose `.rodata` holds `paths`, NUL-separated.
fn binary(root: &Path, rel: &str, paths: &[&str]) {
    let mut rodata = format!("\0{rel}\0").into_bytes();
    for p in paths {
        rodata.extend_from_slice(p.as_bytes());
        rodata.push(0);
    }
    let file = root.join(rel);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(file, elf_shared_lib(&rodata)).unwrap();
}

fn scan_tree(f: impl FnOnce(&Path)) -> Docs {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("src");
    f(&root);
    let out = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let files = [out.path().join("waybill.cdx.json"), out.path().join("waybill.spdx.json"), out.path().join("waybill.spdx3.json")];
    let run = std::process::Command::new(common::bin())
        .env("HOME", home.path())
        .env("WAYBILL_FIXED_TIMESTAMP", "2026-01-01T00:00:00Z")
        .args(["--offline", "sbom", "scan", "--path"])
        .arg(&root)
        .args(["--no-deep-hash", "--format", "cyclonedx-json,spdx-2.3-json,spdx-3-json"])
        .arg("--output")
        .arg(format!("cyclonedx-json={}", files[0].display()))
        .arg("--output")
        .arg(format!("spdx-2.3-json={}", files[1].display()))
        .arg("--output")
        .arg(format!("spdx-3-json={}", files[2].display()))
        .output()
        .unwrap();
    assert!(run.status.success(), "scan failed: {}", String::from_utf8_lossy(&run.stderr));
    common::parity::assert_parity(out.path());
    let read = |p: &Path| -> Value { serde_json::from_slice(&std::fs::read(p).unwrap()).unwrap() };
    Docs { cdx: read(&files[0]), spdx23: read(&files[1]), spdx3: read(&files[2]), stderr: String::from_utf8_lossy(&run.stderr).into_owned() }
}

/// The bundled components nested under the binary named `bin`, by name.
fn bundled<'a>(docs: &'a Docs, bin: &str) -> Vec<&'a Value> {
    let b = components(&docs.cdx).into_iter().find(|c| c["name"] == bin).unwrap_or_else(|| panic!("{bin}"));
    let mut kids: Vec<&Value> = b["components"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|c| prop(c, "waybill:evidence-kind") == Some("embedded-source-path"))
        .collect();
    kids.sort_by_key(|c| c["name"].as_str().unwrap_or_default().to_string());
    kids
}

fn names(kids: &[&Value]) -> Vec<String> {
    kids.iter().map(|c| c["name"].as_str().unwrap().to_string()).collect()
}

fn versionless(c: &Value) -> bool {
    c.get("version").is_none() || c["version"] == ""
}

// ---------------------------------------------------------------------
// US1
// ---------------------------------------------------------------------

/// The control: one vendored level gives one bundled component.
#[test]
fn s1687_us1_control_single_level() {
    let docs = scan_tree(|r| binary(r, "out/lib/libone.so", &["/w/app/third_party/waybill-fixture-outer/src/a.cc"]));
    assert_eq!(names(&bundled(&docs, "libone.so")), ["waybill-fixture-outer"]);
    assert_eq!(doc_field_all_formats(&docs, C228).unwrap(), serde_json::json!({"binaries": 1, "components": 1, "excluded": 0}));
}

#[test]
fn s1687_us1_two_levels_are_both_bundled() {
    let docs = scan_tree(|r| {
        binary(
            r,
            "out/lib/libtwo.so",
            &["/w/build/third-party/waybill-fixture-outer/source/third_party/waybill-fixture-inner/src/crypto/a.cc"],
        )
    });
    let kids = bundled(&docs, "libtwo.so");
    assert_eq!(names(&kids), ["waybill-fixture-inner", "waybill-fixture-outer"]);
    assert!(kids.iter().all(|c| versionless(c)), "no version from a path (FR-005)");
    assert!(kids.iter().all(|c| prop(c, C254).is_none()), "no alias, no C254");
    assert_eq!(doc_field_all_formats(&docs, C228).unwrap(), serde_json::json!({"binaries": 1, "components": 2, "excluded": 0}));
}

#[test]
fn s1687_us1_three_levels_are_all_bundled() {
    let docs = scan_tree(|r| binary(r, "out/lib/libthree.so", &["/w/third_party/waybill-fixture-a/third_party/waybill-fixture-b/vendor/waybill-fixture-c/x.cc"]));
    assert_eq!(names(&bundled(&docs, "libthree.so")), ["waybill-fixture-a", "waybill-fixture-b", "waybill-fixture-c"]);
}

/// FR-003: gRPC's `boringssl-with-bazel` is reported as `boringssl`, with the
/// directory kept in C254.
#[test]
fn s1687_us1_the_alias_names_boringssl_and_keeps_the_directory() {
    let docs = scan_tree(|r| {
        binary(
            r,
            "out/bin/waybill-fixture-daemon",
            &[
                "/w/build/third-party/grpc/source/third_party/boringssl-with-bazel/src/crypto/asn1/a_int.cc",
                "/w/build/third-party/grpc/source/src/core/lib/x.cc",
            ],
        )
    });
    let kids = bundled(&docs, "waybill-fixture-daemon");
    assert_eq!(names(&kids), ["boringssl", "grpc"]);
    let boring = kids.iter().find(|c| c["name"] == "boringssl").unwrap();
    assert_eq!(boring["purl"].as_str().unwrap().split('?').next(), Some("pkg:generic/boringssl"));
    assert_eq!(prop(boring, C254), Some("boringssl-with-bazel"));
    assert!(versionless(boring));
    assert_eq!(doc_field_all_formats(&docs, C228).unwrap()["components"], 2);
}

// ---------------------------------------------------------------------
// US2
// ---------------------------------------------------------------------

#[test]
fn s1687_us2_excluded_under_kept() {
    let docs = scan_tree(|r| binary(r, "out/lib/libex.so", &["/w/third_party/waybill-fixture-outer/third_party/sysdeps/zlib/inflate.c"]));
    assert_eq!(names(&bundled(&docs, "libex.so")), ["waybill-fixture-outer"]);
    assert!(!components(&docs.cdx).iter().any(|c| c["name"] == "sysdeps"));
    assert_eq!(doc_field_all_formats(&docs, C228).unwrap(), serde_json::json!({"binaries": 1, "components": 1, "excluded": 1}));
}

/// A kept tree nested inside an excluded one is bundled: the binary gains
/// its first kept tree, so C228's `binaries` counts it.
#[test]
fn s1687_us2_kept_under_excluded() {
    let docs = scan_tree(|r| binary(r, "out/lib/libke.so", &["/w/third_party/sysdeps/third_party/waybill-fixture-inner/x.c"]));
    assert_eq!(names(&bundled(&docs, "libke.so")), ["waybill-fixture-inner"]);
    assert_eq!(doc_field_all_formats(&docs, C228).unwrap(), serde_json::json!({"binaries": 1, "components": 1, "excluded": 1}));
}

/// Header-only nested paths bundle as header paths do at the top level.
#[test]
fn s1687_us2_header_only_nested_paths() {
    let docs = scan_tree(|r| binary(r, "out/lib/libh.so", &["/w/third_party/waybill-fixture-outer/third_party/waybill-fixture-inner/include/x.h"]));
    assert_eq!(names(&bundled(&docs, "libh.so")), ["waybill-fixture-inner", "waybill-fixture-outer"]);
}

/// A tree repeated across paths, and in a second binary, is one component
/// per binary.
#[test]
fn s1687_us2_one_component_per_binary_and_tree() {
    let docs = scan_tree(|r| {
        let p = ["/w/third_party/waybill-fixture-outer/third_party/waybill-fixture-inner/a.cc", "/w/third_party/waybill-fixture-outer/b.cc"];
        binary(r, "out/lib/libr1.so", &p);
        binary(r, "out/lib/libr2.so", &p);
    });
    for bin in ["libr1.so", "libr2.so"] {
        assert_eq!(names(&bundled(&docs, bin)), ["waybill-fixture-inner", "waybill-fixture-outer"], "{bin}");
    }
    assert_eq!(doc_field_all_formats(&docs, C228).unwrap(), serde_json::json!({"binaries": 2, "components": 4, "excluded": 0}));
}
