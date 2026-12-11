//! Spec 1682 (#1533): GPU device code is recorded as device code, with its
//! target.
//!
//! Contract: `specs/1682-gpu-device-code/contracts/device-code.md`. Every
//! fixture is built here with `waybill-fixture-*` names and padded past the
//! binary tier's size floor, so each case reaches a parser.
#![allow(clippy::unwrap_used)]

#[allow(unused_imports)]

use crate::common;
#[allow(unused_imports)]
use crate::corpus_harness_195;

use std::path::Path;
use std::process::Command;

use common::installed_lib::{
    amdgpu_code_object, amdgpu_code_object_with_note, ccob_around, ccob_header, ccob_zstd, ccob_zstd_unpadded, elf_with_dynamic,
    host_with_hip_fatbin, llvm_bitcode, offload_bundle, offload_bundle_unpadded, row_all_formats, zstd_frame, Docs,
};
use corpus_harness_195::layer2_golden::mask_nondeterministic;
use serde_json::Value;

const ROOT: &str = "waybill-fixture-root";
const ET_DYN: u16 = 3;
const C250: &str = "waybill:device-code";
const C251: &str = "waybill:embedded-device-code";

struct Scan {
    docs: Docs,
    _out: tempfile::TempDir,
}

fn put(root: &Path, rel: &str, bytes: &[u8]) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, bytes).unwrap();
}

/// Scans `dir/ROOT` in all three formats and asserts parity.
fn scan(dir: &Path) -> Scan {
    let out = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let files = [
        out.path().join("waybill.cdx.json"),
        out.path().join("waybill.spdx.json"),
        out.path().join("waybill.spdx3.json"),
    ];
    let o = Command::new(common::bin())
        .env("HOME", home.path())
        .env("WAYBILL_FIXED_TIMESTAMP", "2026-01-01T00:00:00Z")
        .args(["--offline", "sbom", "scan", "--path"])
        .arg(dir.join(ROOT))
        .args(["--no-deep-hash", "--format", "cyclonedx-json,spdx-2.3-json,spdx-3-json"])
        .arg("--output")
        .arg(format!("cyclonedx-json={}", files[0].display()))
        .arg("--output")
        .arg(format!("spdx-2.3-json={}", files[1].display()))
        .arg("--output")
        .arg(format!("spdx-3-json={}", files[2].display()))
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

fn scan_tree(files: &[(&str, Vec<u8>)]) -> Scan {
    let dir = tempfile::tempdir().unwrap();
    for (rel, bytes) in files {
        put(&dir.path().join(ROOT), rel, bytes);
    }
    let s = scan(dir.path());
    drop(dir);
    s
}

/// Every CycloneDX component, nested ones included.
fn all(cdx: &Value) -> Vec<&Value> {
    fn walk<'a>(v: &'a Value, out: &mut Vec<&'a Value>) {
        for c in v["components"].as_array().into_iter().flatten() {
            out.push(c);
            walk(c, out);
        }
    }
    let mut out = Vec::new();
    walk(cdx, &mut out);
    out
}

fn by_name<'a>(cdx: &'a Value, name: &str) -> Option<&'a Value> {
    all(cdx).into_iter().find(|c| c["name"] == name)
}

fn prop<'a>(c: &'a Value, name: &str) -> Option<&'a str> {
    c["properties"].as_array()?.iter().find(|p| p["name"] == name)?["value"].as_str()
}

fn json_prop(c: &Value, name: &str) -> Option<Value> {
    prop(c, name).map(|v| serde_json::from_str(v).unwrap())
}

fn spdx23_purpose<'a>(doc: &'a Value, name: &str) -> Option<&'a str> {
    doc["packages"].as_array()?.iter().find(|p| p["name"] == name)?["primaryPackagePurpose"].as_str()
}

fn spdx3_purpose<'a>(doc: &'a Value, name: &str) -> Option<&'a str> {
    doc["@graph"].as_array()?.iter().find(|e| e["name"] == name)?["software_primaryPurpose"].as_str()
}

/// Row `row`'s values in all three formats, unquoted.
fn row_values(docs: &Docs, row: &str) -> Vec<String> {
    row_all_formats(docs, row).into_iter().map(|v| v.trim_matches('"').to_string()).collect()
}

/// `s` without ANSI color sequences.
fn plain(s: &str) -> String {
    let mut out = String::new();
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        if c == '\u{1b}' {
            for d in it.by_ref() {
                if d.is_ascii_alphabetic() {
                    break;
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// The INFO counter `key` from the binary tier's device-code log line.
fn counter(stderr: &str, key: &str) -> u64 {
    let stderr = plain(stderr);
    let line = stderr
        .lines()
        .find(|l| l.contains("binary tier device code"))
        .unwrap_or_else(|| panic!("no device-code log line in:\n{stderr}"));
    let at = line.find(&format!("{key}=")).unwrap_or_else(|| panic!("{key} not in: {line}")) + key.len() + 1;
    line[at..].split(|c: char| !c.is_ascii_digit()).next().unwrap().parse().unwrap()
}

const K: &str = "waybill-fixture-k.hsaco";

#[test]
fn us1_code_object_is_device_code_with_its_target() {
    let s = scan_tree(&[(&format!("lib/{K}"), amdgpu_code_object(0x43, 2))]);
    let c = by_name(&s.docs.cdx, K).expect("code object component");
    assert_eq!(json_prop(c, C250), Some(serde_json::json!({"kind": "code-object", "targets": ["gfx1150"]})));
    assert_eq!(c["type"], "library");
    assert_eq!(prop(c, "waybill:linkage-kind"), None, "no host linkage kind");
    assert!(c.get("version").is_none(), "no version from a name or target");
    assert_eq!(spdx23_purpose(&s.docs.spdx23, K), Some("LIBRARY"));
    assert_eq!(spdx3_purpose(&s.docs.spdx3, K), Some("library"));
    assert_eq!(row_all_formats(&s.docs, "C250").len(), 1);
    assert_eq!(counter(&s.docs.stderr, "device_code_objects"), 1);
}

#[test]
fn us1_the_metadata_note_names_the_target() {
    // The flags say gfx1150; the note, which the compiler wrote, says
    // gfx942 with SRAMECC on. The note is used as written.
    let s = scan_tree(&[(&format!("lib/{K}"), amdgpu_code_object_with_note(0x43, "gfx942:sramecc+"))]);
    let c = by_name(&s.docs.cdx, K).unwrap();
    assert_eq!(json_prop(c, C250).unwrap()["targets"], serde_json::json!(["gfx942:sramecc+"]));
    assert_eq!(counter(&s.docs.stderr, "targets_from_note"), 1);
    assert_eq!(counter(&s.docs.stderr, "targets_from_flags"), 0);
}

#[test]
fn us1_without_a_note_the_flags_name_the_target() {
    let s = scan_tree(&[(&format!("lib/{K}"), amdgpu_code_object(0x43, 2))]);
    assert_eq!(counter(&s.docs.stderr, "targets_from_flags"), 1);
    assert_eq!(counter(&s.docs.stderr, "targets_from_note"), 0);
}

#[test]
fn us1_feature_suffix_is_recorded() {
    let s = scan_tree(&[(&format!("lib/{K}"), amdgpu_code_object(0xe3f, 2))]);
    let c = by_name(&s.docs.cdx, K).unwrap();
    assert_eq!(json_prop(c, C250).unwrap()["targets"], serde_json::json!(["gfx90a:sramecc+:xnack-"]));
}

#[test]
fn us1_host_library_is_unchanged() {
    let host = elf_with_dynamic(ET_DYN, Some("libwaybill-fixture-h.so.1"), &[], &[], b"\0h\0");
    let alone = scan_tree(&[("lib/libwaybill-fixture-h.so.1", host.clone())]);
    let both = scan_tree(&[("lib/libwaybill-fixture-h.so.1", host), (&format!("lib/{K}"), amdgpu_code_object(0x43, 2))]);
    let h = |s: &Scan| mask_nondeterministic(by_name(&s.docs.cdx, "libwaybill-fixture-h.so.1").unwrap());
    assert_eq!(h(&alone), h(&both));
    assert_eq!(prop(by_name(&both.docs.cdx, "libwaybill-fixture-h.so.1").unwrap(), "waybill:linkage-kind"), Some("dynamic"));
}

#[test]
fn us2_gpu_bitcode_is_recorded_with_its_triple() {
    let s = scan_tree(&[("lib/waybill-fixture-d.bc", llvm_bitcode("amdgcn-amd-amdhsa"))]);
    let c = by_name(&s.docs.cdx, "waybill-fixture-d.bc").expect("bitcode component");
    assert_eq!(json_prop(c, C250), Some(serde_json::json!({"kind": "llvm-bitcode", "triple": "amdgcn-amd-amdhsa"})));
    assert_eq!(c["type"], "file");
    assert_eq!(prop(c, "waybill:binary-class"), Some("llvm-bitcode"));
    assert_eq!(prop(c, "waybill:linkage-kind"), None);
    assert!(c.get("version").is_none());
    assert_eq!(spdx23_purpose(&s.docs.spdx23, "waybill-fixture-d.bc"), Some("FILE"));
    assert_eq!(spdx3_purpose(&s.docs.spdx3, "waybill-fixture-d.bc"), Some("file"));
    assert!(row_values(&s.docs, "C10").contains(&"llvm-bitcode".to_string()));
}

#[test]
fn us2_host_bitcode_is_not_recorded() {
    let s = scan_tree(&[("lib/waybill-fixture-h.bc", llvm_bitcode("x86_64-pc-linux-gnu"))]);
    assert!(by_name(&s.docs.cdx, "waybill-fixture-h.bc").is_none());
    assert_eq!(counter(&s.docs.stderr, "device_skipped_host_bitcode"), 1, "it reached the reader");
}

#[test]
fn us2_bundle_lists_its_entries_and_targets() {
    let entries = ["host-x86_64-unknown-linux-gnu-", "hipv4-amdgcn-amd-amdhsa--gfx90a", "hipv4-amdgcn-amd-amdhsa--gfx942"];
    let s = scan_tree(&[("lib/waybill-fixture-b.co", offload_bundle(&entries))]);
    let c = by_name(&s.docs.cdx, "waybill-fixture-b.co").expect("bundle component");
    assert_eq!(
        json_prop(c, C250),
        Some(serde_json::json!({"kind": "offload-bundle", "entries": entries, "targets": ["gfx90a", "gfx942"]}))
    );
    assert_eq!(c["type"], "file");
    assert_eq!(prop(c, "waybill:binary-class"), Some("clang-offload-bundle"));
}

#[test]
fn us2_compressed_bundle_records_its_header_only() {
    let s = scan_tree(&[("lib/waybill-fixture-c.co", ccob_header(1, 1000, 5000))]);
    let c = by_name(&s.docs.cdx, "waybill-fixture-c.co").expect("compressed bundle component");
    assert_eq!(
        json_prop(c, C250),
        Some(serde_json::json!({
            "kind": "offload-bundle",
            "compressed": {"method": "zstd", "size": 1000, "uncompressed-size": 5000, "version": 3},
            "entries-read": false
        }))
    );
    assert_eq!(counter(&s.docs.stderr, "device_bundles_compressed"), 1);
}

#[test]
fn us2_truncated_bundle_keeps_todays_treatment() {
    // A count of 2 with one entry, padded past the size floor with zeros:
    // the second entry's triple length is zero, so the parser reads it as
    // an empty ID. Make the count impossible instead: one entry whose triple
    // length runs past the end.
    let mut b = b"__CLANG_OFFLOAD_BUNDLE__".to_vec();
    b.extend(1u64.to_le_bytes());
    b.extend(0u64.to_le_bytes());
    b.extend(0u64.to_le_bytes());
    b.extend(1_000_000u64.to_le_bytes());
    b.resize(2048, b'x');
    let s = scan_tree(&[("lib/waybill-fixture-t.co", b)]);
    assert!(by_name(&s.docs.cdx, "waybill-fixture-t.co").is_none());
    assert_eq!(counter(&s.docs.stderr, "device_skipped_unreadable"), 1, "the parser rejected it, not the size gate");
}

#[test]
fn us2_bundle_in_a_test_directory_is_test_scoped() {
    // An installed tree (a pkg-config file marks the prefix), as on the SDK:
    // a plain source tree drops binaries under `tests/` before analysis (#1524).
    let s = scan_tree(&[
        ("lib/pkgconfig/waybill-fixture-p.pc", b"Name: waybill-fixture-p\nVersion: 1.0\n".to_vec()),
        ("tests/waybill-fixture-b.co", offload_bundle(&["hipv4-amdgcn-amd-amdhsa--gfx90a"])),
    ]);
    let c = by_name(&s.docs.cdx, "waybill-fixture-b.co").expect("bundle component");
    assert_eq!(c["scope"], "excluded");
}

#[test]
fn us3_host_records_its_embedded_device_code() {
    let payload = offload_bundle_unpadded(&["host-x86_64-unknown-linux-gnu-", "hipv4-amdgcn-amd-amdhsa--gfx1100"]);
    let s = scan_tree(&[("lib/libwaybill-fixture-e.so", host_with_hip_fatbin(&payload))]);
    let c = by_name(&s.docs.cdx, "libwaybill-fixture-e.so").expect("host component");
    assert_eq!(
        json_prop(c, C251),
        Some(serde_json::json!({
            "entries": ["host-x86_64-unknown-linux-gnu-", "hipv4-amdgcn-amd-amdhsa--gfx1100"],
            "section": ".hip_fatbin",
            "size": payload.len(),
            "targets": ["gfx1100"]
        }))
    );
    assert_eq!(prop(c, C250), None, "a host is not device code");
    assert_eq!(prop(c, "waybill:binary-class"), Some("elf"));
    assert!(prop(c, "waybill:linkage-kind").is_some(), "host linkage kind kept");
    assert_eq!(row_all_formats(&s.docs, "C251").len(), 1);
}

#[test]
fn us3_compressed_embedded_section_records_its_header() {
    let mut payload = ccob_header(1, 10, 20);
    payload.truncate(32);
    let s = scan_tree(&[("lib/libwaybill-fixture-e.so", host_with_hip_fatbin(&payload))]);
    let c = by_name(&s.docs.cdx, "libwaybill-fixture-e.so").unwrap();
    let v = json_prop(c, C251).unwrap();
    assert_eq!(v["entries-read"], false);
    assert_eq!(v["compressed"]["method"], "zstd");
    assert!(v.get("targets").is_none());
}

#[test]
fn us4_no_device_code_adds_nothing() {
    let s = scan_tree(&[("lib/libwaybill-fixture-h.so.1", elf_with_dynamic(ET_DYN, Some("libwaybill-fixture-h.so.1"), &[], &[], b"\0h\0"))]);
    assert!(row_all_formats(&s.docs, "C250").is_empty());
    assert!(row_all_formats(&s.docs, "C251").is_empty());
    let c10 = row_values(&s.docs, "C10");
    assert!(!c10.is_empty() && c10.iter().all(|v| ["elf", "macho", "pe"].contains(&v.as_str())), "{c10:?}");
}

#[test]
fn sc006_three_scans_identical() {
    let files: Vec<(&str, Vec<u8>)> = vec![
        ("lib/waybill-fixture-k.hsaco", amdgpu_code_object(0x43, 2)),
        ("lib/waybill-fixture-d.bc", llvm_bitcode("amdgcn-amd-amdhsa")),
        ("lib/waybill-fixture-b.co", offload_bundle(&["hipv4-amdgcn-amd-amdhsa--gfx90a"])),
        ("lib/waybill-fixture-c.co", ccob_header(1, 1, 2)),
        ("lib/libwaybill-fixture-e.so", host_with_hip_fatbin(&offload_bundle_unpadded(&["hipv4-amdgcn-amd-amdhsa--gfx942"]))),
    ];
    let dir = tempfile::tempdir().unwrap();
    for (rel, b) in &files {
        put(&dir.path().join(ROOT), rel, b);
    }
    let runs: Vec<[String; 3]> = (0..3)
        .map(|_| {
            let s = scan(dir.path());
            [&s.docs.cdx, &s.docs.spdx23, &s.docs.spdx3].map(|v| serde_json::to_string(&mask_nondeterministic(v)).unwrap())
        })
        .collect();
    assert_eq!(runs[0], runs[1]);
    assert_eq!(runs[0], runs[2]);
    assert_eq!(row_all_formats(&scan(dir.path()).docs, "C250").len(), 4);
}

// ---------------------------------------------------------------- spec 1684

const HOST: &str = "host-x86_64-unknown-linux-gnu-";
const GFX90A: &str = "hipv4-amdgcn-amd-amdhsa--gfx90a";
const GFX942: &str = "hipv4-amdgcn-amd-amdhsa--gfx942";
const GFX1150: &str = "hipv4-amdgcn-amd-amdhsa--gfx1150";

/// The spec 1684 counters line: `key=value`, `value` up to the next space.
fn bundle_counter(stderr: &str, key: &str) -> String {
    let stderr = plain(stderr);
    let line = stderr
        .lines()
        .find(|l| l.contains("binary tier compressed offload bundles"))
        .unwrap_or_else(|| panic!("no compressed-bundle log line in:\n{stderr}"));
    let at = line.find(&format!("{key}=")).unwrap_or_else(|| panic!("{key} not in: {line}")) + key.len() + 1;
    line[at..].split(' ').next().unwrap().to_string()
}

#[test]
fn s1684_us1_compressed_bundle_file_names_its_targets() {
    let s = scan_tree(&[("lib/waybill-fixture-z.co", ccob_zstd(&[HOST, GFX90A, GFX942]))]);
    let c = by_name(&s.docs.cdx, "waybill-fixture-z.co").expect("compressed bundle component");
    let v = json_prop(c, C250).unwrap();
    assert_eq!(v["entries"], serde_json::json!([HOST, GFX90A, GFX942]));
    assert_eq!(v["targets"], serde_json::json!(["gfx90a", "gfx942"]));
    assert_eq!(v["compressed"]["method"], "zstd");
    assert!(v.get("entries-read").is_none(), "read entries drop `entries-read`: {v}");
    assert_eq!(row_all_formats(&s.docs, "C250").len(), 1);
    assert_eq!(bundle_counter(&s.docs.stderr, "compressed_bundles_read"), "1");
}

#[test]
fn s1684_us1_compressed_and_plain_bundle_agree() {
    let z = scan_tree(&[("lib/waybill-fixture-z.co", ccob_zstd(&[HOST, GFX90A, GFX942]))]);
    let p = scan_tree(&[("lib/waybill-fixture-z.co", offload_bundle(&[HOST, GFX90A, GFX942]))]);
    let get = |s: &Scan| json_prop(by_name(&s.docs.cdx, "waybill-fixture-z.co").unwrap(), C250).unwrap();
    let (zv, pv) = (get(&z), get(&p));
    assert_eq!(zv["entries"], pv["entries"]);
    assert_eq!(zv["targets"], pv["targets"]);
    assert!(pv.get("compressed").is_none());
}

/// Edge Cases: a host-only payload records the host entry and no target.
#[test]
fn s1684_us1_host_only_compressed_bundle() {
    let s = scan_tree(&[("lib/waybill-fixture-h.co", ccob_zstd(&[HOST]))]);
    let v = json_prop(by_name(&s.docs.cdx, "waybill-fixture-h.co").unwrap(), C250).unwrap();
    assert_eq!(v["entries"], serde_json::json!([HOST]));
    assert!(v.get("targets").is_none());
}

#[test]
fn s1684_us2_compressed_section_names_its_targets() {
    let payload = ccob_zstd_unpadded(&[HOST, GFX1150]);
    let s = scan_tree(&[("lib/libwaybill-fixture-e.so", host_with_hip_fatbin(&payload))]);
    let v = json_prop(by_name(&s.docs.cdx, "libwaybill-fixture-e.so").unwrap(), C251).unwrap();
    assert_eq!(v["entries"], serde_json::json!([HOST, GFX1150]));
    assert_eq!(v["targets"], serde_json::json!(["gfx1150"]));
    assert_eq!(v["section"], ".hip_fatbin");
    assert!(v.get("entries-read").is_none());
}

fn three_bundles() -> Vec<u8> {
    let mut p = ccob_zstd_unpadded(&[HOST, GFX1150]);
    p.extend([0u8; 8]);
    p.extend(offload_bundle_unpadded(&[HOST, GFX942]));
    p.extend(ccob_zstd_unpadded(&[HOST, GFX90A]));
    p
}

#[test]
fn s1684_us2_section_with_three_bundles_is_folded() {
    let s = scan_tree(&[("lib/libwaybill-fixture-e.so", host_with_hip_fatbin(&three_bundles()))]);
    let v = json_prop(by_name(&s.docs.cdx, "libwaybill-fixture-e.so").unwrap(), C251).unwrap();
    assert_eq!(v["bundles"], 3);
    assert_eq!(v["compressed-bundles"], 2);
    assert!(v.get("unread-bundles").is_none());
    assert!(v.get("compressed").is_none());
    assert_eq!(v["targets"], serde_json::json!(["gfx1150", "gfx90a", "gfx942"]));
    assert_eq!(v["entries"], serde_json::json!([HOST, GFX1150, GFX942, GFX90A]));
    assert_eq!(bundle_counter(&s.docs.stderr, "multi_bundle_sections"), "1");
}

/// Spec 1682 read only a section's first bundle (research R2).
#[test]
fn s1684_us2_two_plain_bundles_both_read() {
    let mut payload = offload_bundle_unpadded(&[HOST, GFX90A]);
    payload.extend(offload_bundle_unpadded(&[HOST, GFX942]));
    let s = scan_tree(&[("lib/libwaybill-fixture-e.so", host_with_hip_fatbin(&payload))]);
    let v = json_prop(by_name(&s.docs.cdx, "libwaybill-fixture-e.so").unwrap(), C251).unwrap();
    assert_eq!(v["targets"], serde_json::json!(["gfx90a", "gfx942"]));
    assert_eq!(v["bundles"], 2);
}

#[test]
fn s1684_us2_host_is_otherwise_unchanged() {
    let strip = |s: &Scan| {
        let mut c = by_name(&s.docs.cdx, "libwaybill-fixture-e.so").unwrap().clone();
        let props = c["properties"].as_array().unwrap().iter().filter(|p| p["name"] != C251).cloned().collect::<Vec<_>>();
        c["properties"] = Value::Array(props);
        for k in ["bom-ref", "purl", "hashes", "evidence"] {
            c.as_object_mut().unwrap().remove(k);
        }
        c
    };
    let z = scan_tree(&[("lib/libwaybill-fixture-e.so", host_with_hip_fatbin(&ccob_zstd_unpadded(&[HOST, GFX1150])))]);
    let p = scan_tree(&[("lib/libwaybill-fixture-e.so", host_with_hip_fatbin(&offload_bundle_unpadded(&[HOST, GFX1150])))]);
    // Identity (purl, hash) differs only because the bytes differ.
    assert_eq!(strip(&z), strip(&p));
}

/// SC-006.
#[test]
fn s1684_us2_multi_bundle_output_is_deterministic() {
    let dir = tempfile::tempdir().unwrap();
    put(&dir.path().join(ROOT), "lib/libwaybill-fixture-e.so", &host_with_hip_fatbin(&three_bundles()));
    let masked = |s: Scan| mask_nondeterministic(&s.docs.cdx);
    let first = masked(scan(dir.path()));
    for _ in 0..2 {
        assert_eq!(first, masked(scan(dir.path())));
    }
}

fn header_only(bytes: Vec<u8>, reason: &str) {
    let s = scan_tree(&[("lib/waybill-fixture-u.co", bytes)]);
    let v = json_prop(by_name(&s.docs.cdx, "waybill-fixture-u.co").unwrap(), C250).unwrap();
    assert_eq!(v["entries-read"], false, "{reason}: {v}");
    assert!(v.get("compressed").is_some(), "{reason}");
    assert!(v.get("entries").is_none(), "{reason}");
    let unread = bundle_counter(&s.docs.stderr, "compressed_bundles_unread");
    assert!(unread.contains(&format!("{reason}=1")), "{reason}: {unread}");
}

#[test]
fn s1684_us3_unreadable_payloads_keep_the_header_only_record() {
    let plain = offload_bundle_unpadded(&[HOST, GFX90A]);
    let n = plain.len() as u64;
    let pad = |mut v: Vec<u8>| {
        v.resize(v.len().max(2048), 0);
        v
    };
    header_only(pad(ccob_around(&zstd_frame(&plain, Some(n + 1), None), n, 1)), "content-size-mismatch");
    let mut cut = zstd_frame(&plain, Some(n), None);
    cut.truncate(cut.len() - 10);
    header_only(pad(ccob_around(&cut, n, 1)), "undecodable");
    header_only(pad(ccob_around(&zstd_frame(&plain, Some(n), Some(29)), n, 1)), "window-too-large");
    header_only(pad(ccob_around(&zstd_frame(&plain, Some(n), None), n, 7)), "unknown-method");
}

#[test]
fn s1684_us3_a_bundle_count_is_never_silently_short() {
    let plain = offload_bundle_unpadded(&[HOST, GFX942]);
    let n = plain.len() as u64;
    let mut payload = ccob_zstd_unpadded(&[HOST, GFX1150]);
    payload.extend(ccob_around(&zstd_frame(&plain, Some(n + 5), None), n, 1));
    let s = scan_tree(&[("lib/libwaybill-fixture-e.so", host_with_hip_fatbin(&payload))]);
    let v = json_prop(by_name(&s.docs.cdx, "libwaybill-fixture-e.so").unwrap(), C251).unwrap();
    assert_eq!(v["bundles"], 2);
    assert_eq!(v["unread-bundles"], 1);
    assert_eq!(v["targets"], serde_json::json!(["gfx1150"]));
}
