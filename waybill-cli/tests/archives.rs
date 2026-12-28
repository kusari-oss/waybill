//! Spec 1683 (#1530): archives inside a scanned tree are reported, and tar
//! members are scanned as if extracted.
//!
//! Contract: `specs/1683-nested-archives/contracts/archives.md`. Every
//! archive is built here (`tests/common/archives.rs`) with
//! `waybill-fixture-*` names; nothing is fetched.
#![allow(clippy::unwrap_used)]

use crate::common;
use crate::corpus_harness_195;

use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command;

use common::archives::{devel_members, file, gzip, put, symlink, tar, write_extracted, xz_stream, zip, Member, RECORD_PURL};
use common::installed_lib::{components, doc_field_all_formats, dpkg_owning, prop, row_all_formats, source_files, Docs};
use corpus_harness_195::layer2_golden::mask_nondeterministic;
use serde_json::Value;

const ROOT: &str = "waybill-fixture-root";
const C252: &str = "waybill:archives-not-opened";

struct Scan {
    docs: Docs,
    _out: tempfile::TempDir,
}

/// Scans `dir/ROOT` in all three formats with `extra` arguments, asserts
/// parity, and runs with `TMPDIR` at `tmp` when given.
fn scan_args(dir: &Path, extra: &[&str], tmp: Option<&Path>) -> Scan {
    let out = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let files = [
        out.path().join("waybill.cdx.json"),
        out.path().join("waybill.spdx.json"),
        out.path().join("waybill.spdx3.json"),
    ];
    let mut cmd = Command::new(common::bin());
    cmd.env("HOME", home.path()).env("WAYBILL_FIXED_TIMESTAMP", "2026-01-01T00:00:00Z");
    if let Some(tmp) = tmp {
        cmd.env("TMPDIR", tmp);
    }
    let o = cmd
        .args(["--offline", "sbom", "scan", "--path"])
        .arg(dir.join(ROOT))
        .args(["--no-deep-hash", "--format", "cyclonedx-json,spdx-2.3-json,spdx-3-json"])
        .arg("--output")
        .arg(format!("cyclonedx-json={}", files[0].display()))
        .arg("--output")
        .arg(format!("spdx-2.3-json={}", files[1].display()))
        .arg("--output")
        .arg(format!("spdx-3-json={}", files[2].display()))
        .args(extra)
        .output()
        .unwrap();
    assert!(o.status.success(), "scan failed: {}", String::from_utf8_lossy(&o.stderr));
    common::parity::assert_parity(out.path());
    let read = |p: &Path| -> Value { serde_json::from_slice(&std::fs::read(p).unwrap()).unwrap() };
    Scan {
        docs: Docs {
            cdx: read(&files[0]),
            spdx23: read(&files[1]),
            spdx3: read(&files[2]),
            stderr: String::from_utf8_lossy(&o.stderr).into_owned(),
        },
        _out: out,
    }
}

fn tree(files: &[(&str, Vec<u8>)]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    for (rel, bytes) in files {
        put(&dir.path().join(ROOT), rel, bytes);
    }
    dir
}

fn scan_tree(files: &[(&str, Vec<u8>)], extra: &[&str]) -> Scan {
    let dir = tree(files);
    scan_args(dir.path(), extra, None)
}

/// C252, agreeing across formats.
fn not_opened(docs: &Docs) -> Option<Value> {
    doc_field_all_formats(docs, C252)
}

fn component_by_source<'a>(cdx: &'a Value, path: &str) -> Option<&'a Value> {
    components(cdx).into_iter().find(|c| source_files(c).iter().any(|p| p == path))
}

/// The archive component at `path`, checked against the contract's native
/// fields and C10.
fn archive_component<'a>(docs: &'a Docs, path: &str) -> &'a Value {
    let c = component_by_source(&docs.cdx, path).unwrap_or_else(|| panic!("no component for {path}"));
    assert_eq!(c["type"], "file");
    assert_eq!(prop(c, "waybill:binary-class"), Some("archive"));
    assert!(c["purl"].as_str().unwrap().starts_with("pkg:generic/"));
    assert!(c["purl"].as_str().unwrap().contains("?file-sha256="));
    assert!(c.get("version").is_none_or(|v| v.as_str() == Some("")), "no version from a name: {c}");
    assert!(c["hashes"].as_array().is_some_and(|h| h.iter().any(|h| h["alg"] == "SHA-256")));
    let purl = c["purl"].as_str().unwrap();
    let roles = row_all_formats(docs, "A13");
    assert!(roles.contains(&format!("{purl}=archive")), "A13: {roles:?}");
    // Invariant I8: the empty version is explained (C197).
    assert_eq!(prop(c, "waybill:version-absence"), Some("by-construction"));
    assert!(row_all_formats(docs, "C197").iter().any(|v| v.contains("by-construction")), "C197 in every format");
    // Research R9: when it is unreachable, why. (A directory scan's root
    // reaches these fixtures' top-level files, so it is usually absent here;
    // the classifier is unit-tested in `orphan_reason.rs`.)
    if let Some(reason) = prop(c, "waybill:orphan-reason") {
        assert_eq!(reason, "unowned-archive", "{c}");
    }
    c
}

fn all_paths(docs: &Docs) -> BTreeSet<String> {
    components(&docs.cdx).into_iter().flat_map(source_files).collect()
}

fn plain() -> Vec<u8> {
    tar(&devel_members())
}

// ---------------------------------------------------------------- US1

#[test]
fn unsupported_compression_is_reported() {
    let s = scan_tree(&[("pkg/waybill-fixture.xz", xz_stream())], &[]);
    archive_component(&s.docs, "pkg/waybill-fixture.xz");
    assert_eq!(
        not_opened(&s.docs),
        Some(serde_json::json!([{"compression":"xz","format":"stream","path":"pkg/waybill-fixture.xz","reason":"unsupported-compression"}]))
    );
}

#[test]
fn zip_is_not_supported_format() {
    let s = scan_tree(&[("pkg/waybill-fixture.zip", zip(&[("a.txt", b"waybill-fixture")]))], &[]);
    archive_component(&s.docs, "pkg/waybill-fixture.zip");
    assert_eq!(
        not_opened(&s.docs),
        Some(serde_json::json!([{"format":"zip","path":"pkg/waybill-fixture.zip","reason":"not-supported-format"}]))
    );
}

#[test]
fn over_budget_is_reported() {
    let s = scan_tree(&[("pkg/waybill-fixture-devel.tar", plain())], &["--archive-max-bytes", "0"]);
    archive_component(&s.docs, "pkg/waybill-fixture-devel.tar");
    assert_eq!(
        not_opened(&s.docs),
        Some(serde_json::json!([{"format":"tar","path":"pkg/waybill-fixture-devel.tar","reason":"over-budget"}]))
    );
    assert!(all_paths(&s.docs).iter().all(|p| !p.contains("!/")), "no member is scanned");
}

#[test]
fn single_gzip_is_not_reported() {
    let s = scan_tree(&[("share/man/waybill-fixture.1.gz", gzip(b"waybill-fixture manual page"))], &[]);
    assert_eq!(not_opened(&s.docs), None);
    assert!(component_by_source(&s.docs.cdx, "share/man/waybill-fixture.1.gz").is_none());
}

fn no_archive_no_change(s: &Scan) {
    assert_eq!(not_opened(&s.docs), None);
    assert!(row_all_formats(&s.docs, "A13").iter().all(|r| !r.ends_with("=archive")));
    assert!(all_paths(&s.docs).iter().all(|p| !p.contains("!/")));
    assert!(!s.docs.stderr.contains("archives (spec 1683)"), "no counters line without archives");
}

/// FR-004: an archive not descended into caps every `complete` inventory.
fn coverage_is_capped(open: &Scan) {
    let complete = |docs: &Docs| {
        docs.cdx["compositions"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|r| r["assemblies"].as_array().is_some_and(|a| !a.is_empty()))
            .any(|r| r["aggregate"] == "complete")
    };
    let pc = ("lib/pkgconfig/waybill-fixture.pc", common::archives::PC.as_bytes().to_vec());
    assert!(complete(&open.docs), "control: the tree has a complete inventory claim");
    let closed = scan_tree(&[pc, ("pkg/waybill-fixture.xz", xz_stream())], &[]);
    assert!(!complete(&closed.docs), "{}", closed.docs.cdx["compositions"]);
    let e1 = |doc: &Value| common::installed_lib::spdx_doc_field(doc, "compositions");
    for doc in [&closed.docs.spdx23, &closed.docs.spdx3] {
        if let Some(v) = e1(doc) {
            assert_eq!(v["complete_ecosystems"], serde_json::json!([]), "{v}");
        }
    }
}

/// Spec 2022: the checks above, each formerly its own test scanning a tree
/// holding only a pkg-config file, run against one scan of it; a failure
/// names every check that failed.
#[test]
fn the_pkgconfig_scan_passes_every_check() {
    let s = scan_tree(&[("lib/pkgconfig/waybill-fixture.pc", common::archives::PC.as_bytes().to_vec())], &[]);
    common::checks::run(&s, &[("no_archive_no_change", no_archive_no_change), ("coverage_is_capped", coverage_is_capped)]);
}

/// FR-012: an archive is a component, not a binary; passes over the binary
/// entries (the installed-library resolver's embedded-path count) must not
/// see it. Measured on the ROCm SDK: `embedded-paths.read` rose by the four
/// archives until they were added after those passes.
#[test]
fn archives_do_not_move_other_coverage() {
    // A second library whose compiled-in source paths make the resolver
    // emit its `embedded-paths` counts.
    let other = common::installed_lib::elf_shared_lib(b"/build/waybill-fixture-1.2.3/src/waybill_fixture.c\0");
    let base = vec![
        ("lib/pkgconfig/waybill-fixture.pc", common::archives::PC.as_bytes().to_vec()),
        ("lib/libwaybill-fixture.so.1", common::archives::elf()),
        ("lib/libwaybill-fixture-other.so", other),
    ];
    let mut with = base.clone();
    with.push(("lib/waybill-fixture.xz", xz_stream()));
    let a = scan_tree(&base, &[]);
    let b = scan_tree(&with, &[]);
    let cov = |d: &Docs| common::installed_lib::coverage(d);
    assert!(
        cov(&a.docs).is_some_and(|c| c.get("embedded-paths").is_some()),
        "control: the embedded-path counts are emitted: {:?}",
        cov(&a.docs)
    );
    assert_eq!(cov(&a.docs), cov(&b.docs));
}

/// Spec Edge Cases: an archive an OS package owns is not reported.
#[test]
fn os_owned_archive_is_excluded() {
    let dir = tree(&[
        ("usr/share/waybill-fixture/payload.tar", plain()),
        ("usr/share/waybill-fixture/payload.xz", xz_stream()),
    ]);
    dpkg_owning(
        &dir.path().join(ROOT),
        "waybill-fixture",
        &["usr/share/waybill-fixture/payload.tar", "usr/share/waybill-fixture/payload.xz"],
    );
    let s = scan_args(dir.path(), &[], None);
    assert_eq!(not_opened(&s.docs), None);
    assert!(row_all_formats(&s.docs, "A13").iter().all(|r| !r.ends_with("=archive")));
    assert!(all_paths(&s.docs).iter().all(|p| !p.contains("!/")));
}

/// Spec Edge Cases, research R2a: archives another reader opens.
#[test]
fn handled_archives_are_not_double_reported() {
    let subchart = gzip(&tar(&[
        file("waybill-fixture-sub/Chart.yaml", b"apiVersion: v2\nname: waybill-fixture-sub\nversion: 0.1.0\n"),
    ]));
    let s = scan_tree(
        &[
            ("Chart.yaml", b"apiVersion: v2\nname: waybill-fixture-chart\nversion: 1.0.0\n".to_vec()),
            ("charts/waybill-fixture-sub-0.1.0.tgz", subchart),
            ("pkgs/waybill-fixture_1.0_all.ipk", gzip(&tar(&[file("./control.tar.gz", b"x")]))),
        ],
        &[],
    );
    assert_eq!(not_opened(&s.docs), None);
    assert!(row_all_formats(&s.docs, "A13").iter().all(|r| !r.ends_with("=archive")), "{:?}", row_all_formats(&s.docs, "A13"));
    // Spec 1996 (#1869): the Helm reader names its own subchart's members
    // `<archive>!/<member>`; no other `!/` path, and none inside the ipk.
    let members: Vec<String> = all_paths(&s.docs).into_iter().filter(|p| p.contains("!/")).collect();
    assert!(
        members.iter().all(|p| p.starts_with("charts/waybill-fixture-sub-0.1.0.tgz!/waybill-fixture-sub/")),
        "{members:?}"
    );
}

// ---------------------------------------------------------------- US2

fn members_carry_occurrence_paths(s: &Scan) {
    assert_eq!(not_opened(&s.docs), None);
    let record = components(&s.docs.cdx).into_iter().find(|c| c["purl"] == RECORD_PURL).expect("record component");
    // Spec 1531 matches the shared library to its record, as it would the
    // extracted files.
    assert_eq!(
        source_files(record),
        vec![
            "pkg/waybill-fixture-devel.tar!/lib/cmake/waybill-fixture/waybill-fixtureConfigVersion.cmake".to_string(),
            "pkg/waybill-fixture-devel.tar!/lib/libwaybill-fixture.so.1".to_string(),
            "pkg/waybill-fixture-devel.tar!/lib/pkgconfig/waybill-fixture.pc".to_string(),
        ]
    );
    // Every path a member contributes is in the occurrence-path form.
    let members: Vec<String> = all_paths(&s.docs).into_iter().filter(|p| p.starts_with("pkg/waybill-fixture-devel.tar")).collect();
    assert!(members.iter().all(|p| p == "pkg/waybill-fixture-devel.tar" || p.starts_with("pkg/waybill-fixture-devel.tar!/lib/")), "{members:?}");
}

fn gzip_tar_matches_plain(a: &Scan) {
    let b = scan_tree(&[("pkg/waybill-fixture-devel.tar", gzip(&plain()))], &[]);
    archive_component(&b.docs, "pkg/waybill-fixture-devel.tar");
    let members = |d: &Docs| -> BTreeSet<(String, Vec<String>)> {
        components(&d.cdx)
            .into_iter()
            .filter(|c| prop(c, "waybill:binary-class") != Some("archive"))
            .map(|c| (c["purl"].as_str().unwrap_or("").to_string(), source_files(c)))
            .collect()
    };
    assert_eq!(members(&a.docs), members(&b.docs));
}

#[test]
fn extracted_beside_is_one_component() {
    let dir = tree(&[("pkg/waybill-fixture-devel.tar", plain())]);
    write_extracted(&dir.path().join(ROOT).join("pkg"));
    let s = scan_args(dir.path(), &[], None);
    let record: Vec<&Value> = components(&s.docs.cdx).into_iter().filter(|c| c["purl"] == RECORD_PURL).collect();
    assert_eq!(record.len(), 1);
    let files = source_files(record[0]);
    assert!(files.contains(&"pkg/lib/pkgconfig/waybill-fixture.pc".to_string()), "{files:?}");
    assert!(files.contains(&"pkg/waybill-fixture-devel.tar!/lib/pkgconfig/waybill-fixture.pc".to_string()), "{files:?}");
}

fn opened_archive_is_still_a_component(s: &Scan) {
    archive_component(&s.docs, "pkg/waybill-fixture-devel.tar");
    assert_eq!(not_opened(&s.docs), None);
    assert!(s.docs.stderr.contains("archives (spec 1683)"));
}

/// Spec Edge Cases: identical members in two archives are one component.
#[test]
fn identical_members_in_two_archives() {
    let s = scan_tree(&[("a/waybill-fixture-a.tar", plain()), ("b/waybill-fixture-b.tar", plain())], &[]);
    let lib = component_by_source(&s.docs.cdx, "a/waybill-fixture-a.tar!/lib/libwaybill-fixture.so.1").expect("library");
    assert!(
        source_files(lib).contains(&"b/waybill-fixture-b.tar!/lib/libwaybill-fixture.so.1".to_string()),
        "{:?}",
        source_files(lib)
    );
}

/// SC-002: the members are found exactly as if extracted.
fn members_equal_extracted_scan(a: &Scan) {
    let dir = tempfile::tempdir().unwrap();
    write_extracted(&dir.path().join(ROOT));
    let b = scan_args(dir.path(), &[], None);
    let strip = |p: String| p.trim_start_matches("pkg/waybill-fixture-devel.tar!/").to_string();
    let set = |d: &Docs, f: &dyn Fn(String) -> String| -> BTreeSet<(String, Vec<String>)> {
        components(&d.cdx)
            .into_iter()
            .filter(|c| prop(c, "waybill:binary-class") != Some("archive"))
            .map(|c| (c["purl"].as_str().unwrap_or("").to_string(), source_files(c).into_iter().map(f).collect()))
            .collect()
    };
    let from_archive = set(&a.docs, &strip);
    let extracted = set(&b.docs, &|p| p);
    assert!(!from_archive.is_empty());
    assert_eq!(from_archive, extracted);
}

/// Spec 2022: the checks above, each formerly its own test scanning a tree
/// holding only `plain()` at `pkg/waybill-fixture-devel.tar`, run against one
/// scan of it; a failure names every check that failed.
#[test]
fn the_tar_scan_passes_every_check() {
    let s = scan_tree(&[("pkg/waybill-fixture-devel.tar", plain())], &[]);
    common::checks::run(
        &s,
        &[
            ("members_carry_occurrence_paths", members_carry_occurrence_paths),
            ("gzip_tar_matches_plain", gzip_tar_matches_plain),
            ("opened_archive_is_still_a_component", opened_archive_is_still_a_component),
            ("members_equal_extracted_scan", members_equal_extracted_scan),
        ],
    );
}

/// The file tier runs in `scan_cmd`, not `scan_path`: a script inside a tar
/// must still reach it (measured on the ROCm devel wheel: three scripts
/// were missing until the archive's sub-scan ran it too).
#[test]
fn file_tier_sees_members() {
    let script = b"#!/bin/sh\necho waybill-fixture\n".to_vec();
    let archive = tar(&[file("bin/waybill-fixture-run", &script)]);
    let a = scan_tree(&[("pkg/waybill-fixture-tools.tar", archive)], &[]);
    let c = component_by_source(&a.docs.cdx, "pkg/waybill-fixture-tools.tar!/bin/waybill-fixture-run").expect("file-tier member");
    assert_eq!(prop(c, "waybill:component-tier"), Some("file"));
    let dir = tempfile::tempdir().unwrap();
    put(&dir.path().join(ROOT), "bin/waybill-fixture-run", &script);
    let b = scan_args(dir.path(), &[], None);
    let d = component_by_source(&b.docs.cdx, "bin/waybill-fixture-run").expect("file-tier file");
    assert_eq!(c["purl"], d["purl"], "the same identity as the extracted file");
}

/// Spec 1684 (research R7): a zstd tar is opened as a gzip one is.
#[test]
fn zstd_tar_is_opened() {
    let plain = tar(&devel_members());
    let archive = common::installed_lib::zstd_frame(&plain, Some(plain.len() as u64), None);
    let s = scan_tree(&[("pkg/waybill-fixture-devel.tar.zst", archive)], &[]);
    assert_eq!(not_opened(&s.docs), None);
    archive_component(&s.docs, "pkg/waybill-fixture-devel.tar.zst");
    let record = components(&s.docs.cdx).into_iter().find(|c| c["purl"] == RECORD_PURL).expect("record component");
    assert!(
        source_files(record).contains(&"pkg/waybill-fixture-devel.tar.zst!/lib/pkgconfig/waybill-fixture.pc".to_string()),
        "{:?}",
        source_files(record)
    );
}

#[test]
fn zstd_single_file_is_not_reported() {
    let text = b"waybill-fixture zstd text".to_vec();
    let frame = common::installed_lib::zstd_frame(&text, Some(text.len() as u64), None);
    let s = scan_tree(&[("share/waybill-fixture.txt.zst", frame)], &[]);
    assert_eq!(not_opened(&s.docs), None);
    assert!(component_by_source(&s.docs.cdx, "share/waybill-fixture.txt.zst").is_none());
}

#[test]
fn undecodable_zstd_is_unreadable() {
    let s = scan_tree(&[("pkg/waybill-fixture.zst", vec![0x28, 0xb5, 0x2f, 0xfd, 0xff, 0xff, 0xff, 0xff, 0x00, 0x01])], &[]);
    assert_eq!(
        not_opened(&s.docs),
        Some(serde_json::json!([{"compression":"zstd","format":"stream","path":"pkg/waybill-fixture.zst","reason":"unreadable"}]))
    );
}

// ---------------------------------------------------------------- US3

#[test]
fn nesting_beyond_limit_is_reported() {
    let pc = file("lib/pkgconfig/waybill-fixture.pc", common::archives::PC.as_bytes());
    let d = tar(&[pc]);
    let c = tar(&[file("d.tar", &d)]);
    let b = tar(&[file("c.tar", &c)]);
    let a = tar(&[file("b.tar", &b)]);
    let s = scan_tree(&[("a.tar", a)], &[]);
    assert_eq!(
        not_opened(&s.docs),
        Some(serde_json::json!([{"format":"tar","path":"a.tar!/b.tar!/c.tar!/d.tar","reason":"nesting-depth"}]))
    );
    for path in ["a.tar", "a.tar!/b.tar", "a.tar!/b.tar!/c.tar", "a.tar!/b.tar!/c.tar!/d.tar"] {
        archive_component(&s.docs, path);
    }
    assert!(components(&s.docs.cdx).into_iter().all(|c| c["purl"] != RECORD_PURL), "d.tar is not opened");
}

#[test]
fn budget_is_scan_wide() {
    let bytes: u64 = devel_members()
        .iter()
        .map(|m| match m {
            Member::File(_, b) => b.len() as u64,
            _ => 0,
        })
        .sum();
    let limit = (bytes * 3 / 2).to_string();
    let s = scan_tree(&[("a/waybill-fixture-a.tar", plain()), ("b/waybill-fixture-b.tar", plain())], &["--archive-max-bytes", &limit]);
    assert_eq!(
        not_opened(&s.docs),
        Some(serde_json::json!([{"format":"tar","path":"b/waybill-fixture-b.tar","reason":"over-budget"}]))
    );
    let paths = all_paths(&s.docs);
    assert!(paths.iter().any(|p| p.starts_with("a/waybill-fixture-a.tar!/")));
    assert!(paths.iter().all(|p| !p.starts_with("b/waybill-fixture-b.tar!/")));
}

#[test]
fn escaping_members_are_not_written() {
    let marker = format!("waybill-fixture-escape-{}", std::process::id());
    let absolute = format!("/tmp/{marker}-abs");
    let archive = tar(&[
        file(&format!("../{marker}"), b"escape"),
        file(&absolute, b"escape"),
        symlink("lib/waybill-fixture-out", "../../../outside"),
        file("lib/pkgconfig/waybill-fixture.pc", common::archives::PC.as_bytes()),
    ]);
    let dir = tree(&[("pkg/waybill-fixture-escape.tar", archive)]);
    let s = scan_args(dir.path(), &[], None);
    assert!(!dir.path().join(ROOT).join(&marker).exists());
    assert!(!dir.path().join(&marker).exists());
    assert!(!Path::new(&absolute).exists());
    let paths = all_paths(&s.docs);
    assert!(paths.iter().all(|p| !p.contains(&marker) && !p.contains("waybill-fixture-out")), "{paths:?}");
    assert!(paths.contains("pkg/waybill-fixture-escape.tar!/lib/pkgconfig/waybill-fixture.pc"), "{paths:?}");
}

#[test]
fn truncated_tar_keeps_earlier_members() {
    let members = vec![
        file("lib/pkgconfig/waybill-fixture.pc", common::archives::PC.as_bytes()),
        file("lib/libwaybill-fixture.so.1", &common::archives::elf()),
    ];
    let mut bytes = tar(&members);
    // Cut inside the library's data: after the .pc member (512 + 512), the
    // library's header (512) and 100 bytes of its content.
    bytes.truncate(512 * 3 + 100);
    let s = scan_tree(&[("pkg/waybill-fixture-cut.tar", bytes)], &[]);
    assert_eq!(
        not_opened(&s.docs),
        Some(serde_json::json!([{"format":"tar","path":"pkg/waybill-fixture-cut.tar","reason":"unreadable"}]))
    );
    assert!(all_paths(&s.docs).contains("pkg/waybill-fixture-cut.tar!/lib/pkgconfig/waybill-fixture.pc"));
}

#[test]
fn scratch_is_removed() {
    let tmp = tempfile::tempdir().unwrap();
    let mut cut = plain();
    cut.truncate(2000);
    let dir = tree(&[("pkg/waybill-fixture-devel.tar", plain()), ("pkg/waybill-fixture-cut.tar", cut)]);
    let s = scan_args(dir.path(), &[], Some(tmp.path()));
    assert!(s.docs.stderr.contains("archives (spec 1683)"));
    let left: Vec<String> = std::fs::read_dir(tmp.path())
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.starts_with("waybill-archives-"))
        .collect();
    assert!(left.is_empty(), "scratch left behind: {left:?}");
}

/// SC-004 and FR-010.
#[test]
fn output_is_deterministic() {
    let dir = tree(&[("pkg/waybill-fixture-devel.tar", plain())]);
    let masked = |s: &Scan| mask_nondeterministic(&s.docs.cdx);
    let first = masked(&scan_args(dir.path(), &[], None));
    for _ in 0..2 {
        assert_eq!(first, masked(&scan_args(dir.path(), &[], None)));
    }
    // The same members in the reverse order: the same member components.
    let mut reversed = devel_members();
    reversed.reverse();
    let other = scan_tree(&[("pkg/waybill-fixture-devel.tar", tar(&reversed))], &[]);
    let members = |cdx: &Value| -> BTreeSet<(String, Vec<String>)> {
        components(cdx)
            .into_iter()
            .filter(|c| prop(c, "waybill:binary-class") != Some("archive"))
            .map(|c| (c["purl"].as_str().unwrap_or("").to_string(), source_files(c)))
            .collect()
    };
    let again = scan_args(dir.path(), &[], None);
    assert_eq!(members(&again.docs.cdx), members(&other.docs.cdx));
}

/// #1826: a reader that records a main module as a `path+file://<dir>`
/// marker (gem, pip, npm, Maven, cargo, NuGet) inside an archive. The marker
/// names the scratch directory the member tree was extracted to; it must
/// come out as the archive's occurrence path, never as the random
/// temporary directory, and two scans must agree.
#[test]
fn main_module_markers_inside_archives_name_the_archive() {
    let gemspec = b"Gem::Specification.new do |s|\n  s.name = \"waybill-fixture-gem\"\n  s.version = \"1.2.3\"\nend\n";
    let gem = tar(&[
        file("metadata.gz", b""),
        file("data.tar.gz", &gzip(&tar(&[file("waybill-fixture-gem.gemspec", gemspec), file("lib/x.rb", b"puts 1\n")]))),
    ]);
    let app = tar(&[file(
        "data.tar.gz",
        &gzip(&tar(&[file("Gemfile", b"source \"https://rubygems.org\"\ngem \"rake\"\n"), file("app.rb", b"puts 1\n")])),
    )]);
    let dir = tree(&[("pkg/waybill-fixture-gem-1.2.3.gem", gem), ("pkg/waybill-fixture-app.gem", app)]);
    // The temporary directory behind a symbolic link, as macOS's `/var` ->
    // `/private/var`: readers record canonical paths, so the scratch
    // directory must be compared in its canonical spelling too.
    let real_tmp = tempfile::tempdir().unwrap();
    let links = tempfile::tempdir().unwrap();
    #[cfg(unix)]
    let tmp = {
        let link = links.path().join("tmp-link");
        std::os::unix::fs::symlink(real_tmp.path(), &link).unwrap();
        Some(link)
    };
    #[cfg(not(unix))]
    let tmp: Option<std::path::PathBuf> = None;
    let first = scan_args(dir.path(), &[], tmp.as_deref());
    for (name, doc) in [("CycloneDX", &first.docs.cdx), ("SPDX 2.3", &first.docs.spdx23), ("SPDX 3", &first.docs.spdx3)] {
        let text = doc.to_string();
        assert!(!text.contains("waybill-archives-"), "{name} names the scratch directory");
        assert!(!text.contains("path+file://"), "{name} carries a main-module marker");
    }
    // The root, one of the two, is `metadata.component` only since spec 1968
    // (#1633).
    let main_modules: BTreeSet<Vec<String>> = std::iter::once(&first.docs.cdx["metadata"]["component"])
        .chain(components(&first.docs.cdx))
        .filter(|c| prop(c, "waybill:component-role") == Some("main-module"))
        .map(source_files)
        .collect();
    assert!(main_modules.contains(&vec!["pkg/waybill-fixture-gem-1.2.3.gem!/data.tar.gz!".to_string()]), "{main_modules:?}");
    assert!(main_modules.contains(&vec!["pkg/waybill-fixture-app.gem!/data.tar.gz!".to_string()]), "{main_modules:?}");
    let gem_module = std::iter::once(&first.docs.cdx["metadata"]["component"])
        .chain(components(&first.docs.cdx))
        .find(|c| c["purl"] == "pkg:gem/waybill-fixture-gem@1.2.3")
        .expect("the gemspec's main module");
    assert_eq!(prop(gem_module, "waybill:component-role"), Some("main-module"));
    let masked = |s: &Scan| mask_nondeterministic(&s.docs.cdx);
    assert_eq!(masked(&first), masked(&scan_args(dir.path(), &[], tmp.as_deref())), "two scans agree");
    drop((real_tmp, links));
}
