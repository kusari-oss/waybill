//! Spec 1681 (#1805): one component per shipped library file, and a needed
//! library that ships in the tree is a dependency edge to it.
//!
//! Contract: `specs/1681-symlinked-library-identity/contracts/binary-identity.md`.
//! Every fixture is built here, with `waybill-fixture-*` names and ELF files
//! from `common::installed_lib::elf_with_dynamic`.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

use crate::common;
use crate::corpus_harness_195;

use std::os::unix::fs::symlink;
use std::path::Path;
use std::process::Command;

use common::installed_lib::{elf_shared_lib, elf_with_dynamic};
use corpus_harness_195::layer2_golden::mask_nondeterministic;
use serde_json::Value;

/// The scanned directory inside each temp dir, so the root's name is fixed.
const ROOT: &str = "waybill-fixture-root";
const ET_EXEC: u16 = 2;
const ET_DYN: u16 = 3;

const X: &str = "libwaybill-fixture-x.so.1.2.3";
const Y: &str = "libwaybill-fixture-y.so.2";

struct Scan {
    cdx: Value,
    spdx23: Value,
    spdx3: Value,
    _out: tempfile::TempDir,
}

/// The three documents, masked the way the corpus goldens are (serial
/// number, namespace and the like), as `scan_determinism` compares them.
fn masked(s: &Scan) -> [String; 3] {
    [&s.cdx, &s.spdx23, &s.spdx3].map(|v| serde_json::to_string_pretty(&mask_nondeterministic(v)).unwrap())
}

fn put(root: &Path, rel: &str, bytes: &[u8]) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, bytes).unwrap();
}

fn link(root: &Path, rel: &str, target: &str) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    symlink(target, p).unwrap();
}

/// T004: quickstart.md's tree, under `<dir>/ROOT`. `outside` receives the
/// file `lib/out.so` points at. `reverse` creates the links in the opposite
/// order (FR-005).
fn tree(dir: &Path, outside: &Path, reverse: bool) {
    let r = dir.join(ROOT);
    put(&r, &format!("lib/{X}"), &elf_with_dynamic(ET_DYN, Some("libwaybill-fixture-x.so.1"), &[], &[], b"\0x\0"));
    let mut links = vec![
        ("lib/libwaybill-fixture-x.so.1", X),
        ("lib/libwaybill-fixture-x.so", "libwaybill-fixture-x.so.1"),
        ("lib/gone.so", "nowhere"),
        ("lib/loopa", "loopb"),
        ("lib/loopb", "loopa"),
    ];
    if reverse {
        links.reverse();
    }
    for (rel, target) in links {
        link(&r, rel, target);
    }
    put(outside, "libwaybill-fixture-out.so", &elf_shared_lib(b"\0out\0"));
    link(&r, "lib/out.so", outside.join("libwaybill-fixture-out.so").to_str().unwrap());
    put(&r, &format!("opt/app/lib/{Y}"), &elf_with_dynamic(ET_DYN, Some(Y), &[], &[], b"\0y\0"));
    put(
        &r,
        "opt/app/bin/tool",
        &elf_with_dynamic(ET_EXEC, None, &["libwaybill-fixture-x.so.1", Y, "libc.so.6"], &["$ORIGIN/../lib"], b"\0tool\0"),
    );
    put(&r, "opt/other/bin/tool2", &elf_with_dynamic(ET_EXEC, None, &[Y, "libc.so.6"], &[], b"\0tool2\0"));
}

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
    let raw = files.clone().map(|f| std::fs::read(f).unwrap());
    common::parity::assert_parity(out.path());
    let parse = |b: &[u8]| serde_json::from_slice(b).unwrap();
    Scan { cdx: parse(&raw[0]), spdx23: parse(&raw[1]), spdx3: parse(&raw[2]), _out: out }
}

fn fixture() -> (tempfile::TempDir, tempfile::TempDir, Scan) {
    let (dir, outside) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    tree(dir.path(), outside.path(), false);
    let s = scan(dir.path());
    (dir, outside, s)
}

/// Every CycloneDX component, nested ones and `metadata.component` included.
fn all(cdx: &Value) -> Vec<&Value> {
    fn walk<'a>(v: &'a Value, out: &mut Vec<&'a Value>) {
        for c in v["components"].as_array().into_iter().flatten() {
            out.push(c);
            walk(c, out);
        }
    }
    let mut out = Vec::new();
    if cdx["metadata"]["component"].is_object() {
        out.push(&cdx["metadata"]["component"]);
    }
    walk(cdx, &mut out);
    out
}

fn with_prefix<'a>(s: &'a Scan, prefix: &str) -> Vec<&'a Value> {
    all(&s.cdx).into_iter().filter(|c| c["purl"].as_str().is_some_and(|p| p.starts_with(prefix))).collect()
}

fn the_one<'a>(s: &'a Scan, prefix: &str) -> &'a Value {
    let v = with_prefix(s, prefix);
    assert_eq!(v.len(), 1, "exactly one component with prefix {prefix}: {:?}", v.iter().map(|c| &c["purl"]).collect::<Vec<_>>());
    v[0]
}

fn occurrences(c: &Value) -> Vec<String> {
    c["evidence"]["occurrences"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|o| o["location"].as_str().map(str::to_string))
        .collect()
}

/// C18 `waybill:source-files`, decoded.
fn source_files(c: &Value) -> Vec<String> {
    c["properties"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|p| p["name"] == "waybill:source-files")
        .and_then(|p| serde_json::from_str::<Vec<String>>(p["value"].as_str()?).ok())
        .unwrap_or_default()
}

/// CycloneDX `dependsOn` of the component whose bom-ref is `from`.
fn depends_on<'a>(s: &'a Scan, from: &str) -> Vec<&'a str> {
    s.cdx["dependencies"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|d| d["ref"] == from)
        .flat_map(|d| d["dependsOn"].as_array().into_iter().flatten().filter_map(Value::as_str))
        .collect()
}

fn bom_ref(c: &Value) -> &str {
    c["bom-ref"].as_str().unwrap()
}

/// SPDX 2.3: does the package with purl `from` have a `DEPENDS_ON` to the one with purl `to`?
fn spdx23_depends(s: &Scan, from: &str, to: &str) -> bool {
    let id = |purl: &str| {
        s.spdx23["packages"].as_array().unwrap().iter().find_map(|p| {
            let hit = p["externalRefs"].as_array().into_iter().flatten().any(|r| r["referenceLocator"] == purl);
            hit.then(|| p["SPDXID"].as_str().unwrap().to_string())
        })
    };
    let (Some(a), Some(b)) = (id(from), id(to)) else { return false };
    s.spdx23["relationships"].as_array().unwrap().iter().any(|r| {
        (r["relationshipType"] == "DEPENDS_ON" && r["spdxElementId"] == a && r["relatedSpdxElement"] == b)
            || (r["relationshipType"] == "DEPENDENCY_OF" && r["spdxElementId"] == b && r["relatedSpdxElement"] == a)
    })
}

/// SPDX 3: a `dependsOn` relationship from the element with purl `from` to the one with purl `to`.
fn spdx3_depends(s: &Scan, from: &str, to: &str) -> bool {
    let graph = s.spdx3["@graph"].as_array().unwrap();
    let id = |purl: &str| graph.iter().find(|e| e["software_packageUrl"] == purl).and_then(|e| e["spdxId"].as_str());
    let (Some(a), Some(b)) = (id(from), id(to)) else { return false };
    graph.iter().any(|e| {
        e["type"] == "Relationship"
            && e["relationshipType"] == "dependsOn"
            && e["from"] == a
            && e["to"].as_array().is_some_and(|t| t.iter().any(|x| x == b))
    })
}

fn purl(c: &Value) -> &str {
    c["purl"].as_str().unwrap()
}

// ---------------------------------------------------------------------
// T003: the ELF builder produces what waybill reads
// ---------------------------------------------------------------------

/// CONTROL: a binary needing a library that is nowhere in the tree yields a
/// soname component, so the builder's version tables are read as imports.
/// Every edge assertion below depends on this.
#[test]
fn control_the_builder_yields_imports_waybill_reads() {
    let dir = tempfile::tempdir().unwrap();
    put(
        &dir.path().join(ROOT),
        "bin/waybill-fixture-probe",
        &elf_with_dynamic(ET_EXEC, None, &["libwaybill-fixture-absent.so.9"], &["$ORIGIN/../lib"], b"\0probe\0"),
    );
    let s = scan(dir.path());
    let soname = the_one(&s, "pkg:generic/libwaybill-fixture-absent.so.9");
    assert!(!purl(soname).contains("file-sha256="), "a soname component, not a file: {}", purl(soname));
    assert_eq!(occurrences(soname), ["bin/waybill-fixture-probe"]);
}

// ---------------------------------------------------------------------
// User Story 1: one component per shipped library file
// ---------------------------------------------------------------------

/// T005, contract C1.
#[test]
fn us1_a_chain_is_one_component() {
    let (_d, _o, s) = fixture();
    let x = the_one(&s, &format!("pkg:generic/{X}?file-sha256="));
    assert!(with_prefix(&s, "pkg:generic/libwaybill-fixture-x.so?").is_empty(), "no component for the dev link");
    assert!(with_prefix(&s, "pkg:generic/libwaybill-fixture-x.so.1?").is_empty(), "no component for the soname link");
    let want = ["lib/libwaybill-fixture-x.so", "lib/libwaybill-fixture-x.so.1", &format!("lib/{X}")];
    assert_eq!(occurrences(x), want, "occurrences, lexicographic (spec 148)");
    assert_eq!(source_files(x), want, "C18 carries the same paths");
    assert_eq!(x["version"].as_str().unwrap_or(""), "", "no filename version (FR-010)");
}

/// T006, FR-004; FR-003 reversed by spec 2020 (#2212): a link to a file
/// outside the root is not read, so not reported (it was, with the host
/// file's hash). Dangling and looping links are as before.
#[test]
fn us1_links_out_of_the_root_dangling_and_looping_are_as_today() {
    let (_d, _o, s) = fixture();
    assert!(with_prefix(&s, "pkg:generic/out.so").is_empty(), "a link to a file outside the root is never read");
    for name in ["gone.so", "loopa", "loopb"] {
        assert!(with_prefix(&s, &format!("pkg:generic/{name}")).is_empty(), "{name}: no component");
    }
}

/// T007, FR-008: a link to a file a package database claims is as today.
/// The target and the link resolve to one inode, which the binary tier's
/// claim check matches, so neither gets a file component (recorded from the
/// unchanged code before the feature).
#[test]
fn us1_a_link_to_a_claimed_file_is_as_today() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path().join(ROOT);
    std::fs::create_dir_all(r.join("etc")).unwrap();
    std::fs::write(r.join("etc/os-release"), b"ID=debian\n").unwrap();
    put(
        &r,
        "var/lib/dpkg/status",
        b"Package: waybill-fixture-claimed\nVersion: 1.0\nArchitecture: amd64\nStatus: install ok installed\n\n",
    );
    put(&r, "var/lib/dpkg/info/waybill-fixture-claimed.list", b"/.\n/opt/claimed/libwaybill-fixture-c.so.1.0\n");
    put(&r, "opt/claimed/libwaybill-fixture-c.so.1.0", &elf_with_dynamic(ET_DYN, None, &[], &[], b"\0c\0"));
    link(&r, "opt/claimed/libwaybill-fixture-c.so", "libwaybill-fixture-c.so.1.0");
    let s = scan(dir.path());
    assert!(!with_prefix(&s, "pkg:deb/").is_empty(), "control: the package is read");
    assert!(with_prefix(&s, "pkg:generic/libwaybill-fixture-c.so").is_empty(), "no file component for the target or the link");
}

/// T008: a link's path goes wherever its target's goes.
#[test]
fn us1_a_link_follows_its_target() {
    // A target the test-input skip drops (#1524): the link outside `tests/` goes too.
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path().join(ROOT);
    put(&r, "src/tests/libwaybill-fixture-t.so.1", &elf_with_dynamic(ET_DYN, None, &[], &[], b"\0t\0"));
    link(&r, "lib/libwaybill-fixture-t.so", "../src/tests/libwaybill-fixture-t.so.1");
    let s = scan(dir.path());
    assert!(with_prefix(&s, "pkg:generic/libwaybill-fixture-t.so").is_empty(), "neither the skipped target nor its link");
}

/// T008, collapsed target: the links join the CPython runtime component's
/// paths, as `scan_binary::python_collapse_catches_unversioned_symlink`
/// expects today.
#[test]
fn us1_a_link_to_a_collapsed_runtime_joins_it() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path().join(ROOT);
    put(&r, "usr/local/bin/python3.11", &elf_with_dynamic(ET_EXEC, None, &[], &[], b"\0python\0"));
    link(&r, "usr/local/bin/python3", "python3.11");
    let s = scan(dir.path());
    let umbrella = the_one(&s, "pkg:generic/cpython@3.11");
    let files = source_files(umbrella);
    for p in ["usr/local/bin/python3", "usr/local/bin/python3.11"] {
        assert!(files.iter().any(|f| f == p), "{p} in the runtime component's paths: {files:?}");
    }
    assert!(with_prefix(&s, "pkg:generic/python3").is_empty(), "no file component for either");
}

/// T009, FR-005: three scans, and links created in the reverse order, give
/// identical documents.
#[test]
fn us1_three_scans_and_reordered_entries_are_identical() {
    let (d, o) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    tree(d.path(), o.path(), false);
    let runs: Vec<Scan> = (0..3).map(|_| scan(d.path())).collect();
    let (d2, o2) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    tree(d2.path(), o2.path(), true);
    let reversed = scan(d2.path());
    // Only the link to `outside` names a temp path; compare everything else.
    let strip = |s: &Scan| -> Vec<String> {
        let mut v: Vec<String> = all(&s.cdx)
            .into_iter()
            .filter(|c| c["name"] != "out.so")
            .map(|c| format!("{} {:?}", purl(c), occurrences(c)))
            .collect();
        v.sort();
        v
    };
    for r in &runs[1..] {
        assert_eq!(masked(r), masked(&runs[0]), "identical across scans of one tree, masked as the goldens are");
    }
    assert_eq!(strip(&reversed), strip(&runs[0]), "the same components and paths whatever the link order");
}

// ---------------------------------------------------------------------
// User Story 2: a needed library resolves to the file in the tree
// ---------------------------------------------------------------------

/// T014, contract C3.
#[test]
fn us2_a_resolved_soname_is_an_edge_in_every_format() {
    let (_d, _o, s) = fixture();
    let tool = the_one(&s, "pkg:generic/tool?file-sha256=");
    let x = the_one(&s, &format!("pkg:generic/{X}?file-sha256="));
    let y = the_one(&s, &format!("pkg:generic/{Y}?file-sha256="));
    let deps = depends_on(&s, bom_ref(tool));
    for lib in [x, y] {
        assert!(deps.contains(&bom_ref(lib)), "tool dependsOn {} (CycloneDX): {deps:?}", purl(lib));
        assert!(spdx23_depends(&s, purl(tool), purl(lib)), "SPDX 2.3 DEPENDS_ON {}", purl(lib));
        assert!(spdx3_depends(&s, purl(tool), purl(lib)), "SPDX 3 dependsOn {}", purl(lib));
    }
    assert!(with_prefix(&s, "pkg:generic/libwaybill-fixture-x.so.1").iter().all(|c| purl(c).contains("file-sha256=")),
        "no soname component for libwaybill-fixture-x.so.1");
}

/// T015, FR-007 and US2 scenario 4, as spec 1709 (#1915) changed it.
/// `tool2` has no RUNPATH and `y` is outside the standard directories, so
/// spec 1681's two routes miss it and it kept a soname component. The y file
/// declares `Y` as its own `DT_SONAME`, so it now resolves by that, and no
/// soname component remains. (A library no file declares keeps its soname
/// component: `shipped_binaries_complete.rs`, `soname_external`.)
#[test]
fn us2_a_pair_both_routes_miss_resolves_by_dt_soname() {
    let (_d, _o, s) = fixture();
    let soname: Vec<&Value> = with_prefix(&s, &format!("pkg:generic/{Y}")).into_iter().filter(|c| !purl(c).contains("file-sha256=")).collect();
    assert!(soname.is_empty(), "no soname component for Y: {soname:?}");
    let tool2 = the_one(&s, "pkg:generic/tool2?file-sha256=");
    let y = the_one(&s, &format!("pkg:generic/{Y}?file-sha256="));
    assert!(depends_on(&s, bom_ref(tool2)).contains(&bom_ref(y)), "tool2 depends on the y file");
    assert!(spdx23_depends(&s, purl(tool2), purl(y)), "SPDX 2.3 DEPENDS_ON");
    assert!(spdx3_depends(&s, purl(tool2), purl(y)), "SPDX 3 dependsOn");
}

/// T016, contract C3: a library's paths are its own.
#[test]
fn us2_library_occurrences_are_only_its_own_paths() {
    let (_d, _o, s) = fixture();
    let x = the_one(&s, &format!("pkg:generic/{X}?file-sha256="));
    assert!(occurrences(x).iter().all(|p| p.starts_with("lib/")), "no needing binary among x's paths: {:?}", occurrences(x));
    let y = the_one(&s, &format!("pkg:generic/{Y}?file-sha256="));
    assert_eq!(occurrences(y), [format!("opt/app/lib/{Y}")]);
}

/// T017, FR-007 and FR-008: an unresolved soname is as today.
#[test]
fn us2_unresolved_sonames_are_as_today() {
    let (_d, _o, s) = fixture();
    let libc = the_one(&s, "pkg:generic/libc.so.6");
    assert_eq!(occurrences(libc), ["opt/app/bin/tool", "opt/other/bin/tool2"]);
}

/// T017, FR-007 fallback: a target that discovery found but analysis
/// dropped (here, below the binary tier's 1 KiB size floor) has no file
/// component, so the soname stays a soname component, as before 1681.
#[test]
fn us2_a_target_without_a_component_keeps_the_soname() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path().join(ROOT);
    let mut tiny = b"\x7fELF\x02\x01\x01\0".to_vec();
    tiny.resize(200, 0);
    put(&r, "lib/libwaybill-fixture-small.so.1", &tiny);
    put(&r, "bin/tool3", &elf_with_dynamic(ET_EXEC, None, &["libwaybill-fixture-small.so.1"], &[], b"\0tool3\0"));
    let s = scan(dir.path());
    assert!(with_prefix(&s, "pkg:generic/libwaybill-fixture-small.so.1?file-sha256=").is_empty(), "control: the target has no file component");
    let soname = the_one(&s, "pkg:generic/libwaybill-fixture-small.so.1");
    assert_eq!(occurrences(soname), ["bin/tool3"]);
}

/// Found by the SDK re-measurement (T023), not predicted: a pkg-config
/// record names a library through its development link (`libdrm.so`), whose
/// target is a renamed file (`librocm_sysdeps_drm.so.2`). The record must
/// still find its binary through the link's name once the link is folded
/// into the file's component (spec 1531's file-name rule, `match_binaries`).
#[test]
fn a_record_finds_its_library_through_a_link_name() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path().join(ROOT);
    let real = "lib/rocm_sysdeps/lib/librocm_sysdeps_waybill-fixture-drm.so.2";
    put(&r, real, &elf_with_dynamic(ET_DYN, Some("librocm_sysdeps_waybill-fixture-drm.so.2"), &[], &[], b"\0drm\0"));
    link(&r, "lib/rocm_sysdeps/lib/libwaybill-fixture-drm.so", "librocm_sysdeps_waybill-fixture-drm.so.2");
    put(
        &r,
        "lib/rocm_sysdeps/lib/pkgconfig/waybill-fixture-drm.pc",
        b"prefix=/opt/x\nName: waybill-fixture-drm\nVersion: 2.4.134\nLibs: -lwaybill-fixture-drm\n",
    );
    let s = scan(dir.path());
    let rec = the_one(&s, "pkg:generic/waybill-fixture-drm@2.4.134");
    let occ = occurrences(rec);
    assert!(occ.iter().any(|p| p == real), "the record lists the library file: {occ:?}");
    assert!(occ.iter().any(|p| p == "lib/rocm_sysdeps/lib/libwaybill-fixture-drm.so"), "and the link it matched by: {occ:?}");
}
