//! Spec 1718 (#1483 item 5, part 2b): the outer function's entries stage,
//! from the binary tier's join to the conversion, as declared passes.
//!
//! Every expected file under `tests/fixtures/joined_entry_passes/` was
//! written by this test at the base commit, before any production change
//! (`WAYBILL_UPDATE_JOINED_ENTRY_PASSES=1`). A file that changed after that
//! was compared first with its prediction
//! (`specs/1718-entries-pass-hooks/measurements/predictions.md`).
//!
//! Each tree exercises the stage's passes; each is scanned under the flags
//! and deselections that change what the stage reads. Trees use
//! `waybill-fixture-*` names; binaries are synthesized byte by byte. Scans
//! run offline with an empty `PATH` and a temporary `HOME`.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

#[allow(unused_imports)]

use crate::common;
#[allow(unused_imports)]
use crate::corpus_harness_195;

use std::path::{Path, PathBuf};
use std::process::Command;

use common::archives::{file, gzip, tar};
use common::installed_lib::{elf_program_importing, elf_shared_lib, elf_with_dynamic};
use corpus_harness_195::layer2_golden::mask_nondeterministic;
use serde_json::Value;

// ---------------------------------------------------------------------
// Trees
// ---------------------------------------------------------------------

const PREFIX: &str = "opt/waybill-fixture-prefix";
const ET_DYN: u16 = 3;

fn put(root: &Path, rel: &str, bytes: &[u8]) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, bytes).unwrap();
}

fn executable(root: &Path, rel: &str, bytes: &[u8]) {
    use std::os::unix::fs::PermissionsExt;
    put(root, rel, bytes);
    let p = root.join(rel);
    let mut perms = std::fs::metadata(&p).unwrap().permissions();
    perms.set_mode(0o755);
    std::fs::set_permissions(&p, perms).unwrap();
}

/// `.rodata` holding the file's own name (so no two files share a hash)
/// and `paths`, NUL-separated: the compiled-source paths spec 1534 reads.
/// Copied from `tests/listed_binary_ownership.rs`.
fn rodata(rel: &str, paths: &[&str]) -> Vec<u8> {
    let mut r = format!("\0{rel}\0").into_bytes();
    for p in paths {
        r.extend_from_slice(p.as_bytes());
        r.push(0);
    }
    r
}

/// A shared library with a `DT_SONAME` and compiled-source paths.
fn lib(root: &Path, rel: &str, soname: &str, paths: &[&str]) {
    put(root, rel, &elf_with_dynamic(ET_DYN, Some(soname), &[], &[], &rodata(rel, paths)));
}

/// The entries stage's passes, each given something to do:
/// - an installed C library (pkg-config record, CMake version file, the
///   library): resolution, file owners and containment;
/// - its licence, under `share/doc/<name>/`: licence attachment;
/// - a CMake project and a library built wholly from a tree it vendors:
///   vendored owners;
/// - two unlisted ELF files, one needing the other;
/// - a binary under a test-input directory, which an installed tree reads
///   (`source_tree` has the skipped-input line).
fn installed_tree(root: &Path) {
    common::archives::write_extracted(&root.join(PREFIX));
    put(root, &format!("{PREFIX}/share/doc/waybill-fixture/LICENSE"), b"SPDX-License-Identifier: MIT\n");
    put(
        root,
        "lib/cmake/waybill-fixture-proj/waybill-fixture-proj-config-version.cmake",
        b"set(PACKAGE_VERSION \"1.7.0\")\n",
    );
    lib(
        root,
        "lib/waybill-fixture-proj/libwaybill-fixture-dyn.so.13",
        "libwaybill-fixture-dyn.so.13",
        &["/b/waybill-fixture-proj/external/waybill-fixture-dyn/common/src/c.C"],
    );
    executable(
        root,
        "opt/waybill-fixture-free/bin/waybill-fixture-free-tool",
        &elf_program_importing(&["libwaybill-fixture-free.so.1"], &[]),
    );
    executable(
        root,
        "opt/waybill-fixture-free/lib/libwaybill-fixture-free.so.1",
        &elf_shared_lib(b"waybill-fixture-free"),
    );
    executable(root, "src/tests/Inputs/waybill-fixture-core", &elf_shared_lib(b"waybill-fixture-core"));
}

/// A source tree (no installed records) with a binary under a test-input
/// directory: the skipped-input line. An installed tree reads such binaries.
fn source_tree(root: &Path) {
    executable(
        root,
        "opt/waybill-fixture-free/bin/waybill-fixture-free-tool",
        &elf_program_importing(&["libwaybill-fixture-free.so.1"], &[]),
    );
    executable(
        root,
        "opt/waybill-fixture-free/lib/libwaybill-fixture-free.so.1",
        &elf_shared_lib(b"waybill-fixture-free"),
    );
    executable(root, "src/tests/Inputs/waybill-fixture-core", &elf_shared_lib(b"waybill-fixture-core"));
}

/// The installed tree with a gzip tar holding a binary: the archives' own
/// entries.
fn archive_tree(root: &Path) {
    installed_tree(root);
    let members = vec![file("bin/waybill-fixture-inner", &elf_shared_lib(b"waybill-fixture-inner"))];
    put(root, "waybill-fixture-inner.tar.gz", &gzip(&tar(&members)));
}

// ---------------------------------------------------------------------
// Scans
// ---------------------------------------------------------------------

/// The stage's three INFO messages (FR-011).
const INFO_MESSAGES: [&str; 3] = [
    "skipped binaries under test-input directories",
    "vendored-tree builds (spec 1714)",
    "owned binaries contained in their owners (spec 1714)",
];

struct Run {
    cdx: Value,
    spdx: Value,
    spdx3: Value,
    warnings: Vec<String>,
    info: Vec<String>,
    roots: [String; 2],
    status: i32,
    written: bool,
    stderr: String,
}

fn scan(root: &Path, extra: &[&str]) -> Run {
    let out = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let files = [
        out.path().join("waybill.cdx.json"),
        out.path().join("waybill.spdx.json"),
        out.path().join("waybill.spdx3.json"),
    ];
    let mut cmd = Command::new(common::bin());
    common::normalize::apply_placeholder_version(&mut cmd);
    let o = cmd
        .env("HOME", home.path())
        .env("WAYBILL_FIXED_TIMESTAMP", "2026-01-01T00:00:00Z")
        .env("NO_COLOR", "1")
        .env_remove("RUST_LOG")
        .env_remove("WAYBILL_INCLUDE_TEST_BINARIES")
        .env_remove("WAYBILL_NO_BINARY_SCAN")
        .env_remove("WAYBILL_FINGERPRINTS_CORPUS")
        .env("PATH", out.path())
        .arg("--offline")
        .args(["sbom", "scan", "--path"])
        .arg(root)
        .arg("--no-deep-hash")
        .args(["--root-name", "waybill-fixture-root", "--root-version", "1"])
        .args(["--format", "cyclonedx-json,spdx-2.3-json,spdx-3-json"])
        .arg("--output")
        .arg(format!("cyclonedx-json={}", files[0].display()))
        .arg("--output")
        .arg(format!("spdx-2.3-json={}", files[1].display()))
        .arg("--output")
        .arg(format!("spdx-3-json={}", files[2].display()))
        .args(extra)
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&o.stderr).to_string();
    let written = files.iter().all(|f| f.is_file());
    let read = |p: &PathBuf| -> Value {
        if written { serde_json::from_slice(&std::fs::read(p).unwrap()).unwrap() } else { Value::Null }
    };
    let real = std::fs::canonicalize(root).unwrap();
    let rooted = |l: &str| {
        mask_archive_scratch(&l.replace(real.to_str().unwrap(), "<root>").replace(root.to_str().unwrap(), "<root>"))
    };
    let mut warnings: Vec<String> =
        stderr.lines().filter_map(|l| l.split_once(" WARN ").map(|(_, rest)| rooted(rest))).collect();
    warnings.sort();
    let mut info: Vec<String> = stderr
        .lines()
        .filter_map(|l| l.split_once(" INFO ").map(|(_, rest)| rest))
        .filter(|rest| INFO_MESSAGES.iter().any(|m| rest.contains(m)))
        .map(rooted)
        .collect();
    info.sort();
    Run {
        cdx: read(&files[0]),
        spdx: read(&files[1]),
        spdx3: read(&files[2]),
        warnings,
        info,
        roots: [real.to_str().unwrap().to_string(), root.to_str().unwrap().to_string()],
        status: o.status.code().expect("the scan was killed by a signal"),
        written,
        stderr,
    }
}

fn mask_archive_scratch(line: &str) -> String {
    const MARK: &str = "waybill-archives-";
    let Some(at) = line.find(MARK) else { return line.to_string() };
    let start = line[..at].rfind(char::is_whitespace).map_or(0, |i| i + 1);
    let end = line[at..].find('/').map_or(line.len(), |i| at + i);
    format!("{}<archives>{}", &line[..start], &line[end..])
}

fn stable(run: &Run, doc: &Value) -> String {
    let mut v = mask_nondeterministic(doc);
    if let Some(meta) = v.get_mut("metadata").and_then(Value::as_object_mut) {
        meta.remove("tools");
    }
    let text = serde_json::to_string_pretty(&v).unwrap() + "\n";
    let text = text.replace(&run.roots[0], "<root>").replace(&run.roots[1], "<root>");
    text.lines().map(mask_archive_scratch).collect::<Vec<_>>().join("\n") + "\n"
}

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/joined_entry_passes")
}

fn updating() -> bool {
    std::env::var_os("WAYBILL_UPDATE_JOINED_ENTRY_PASSES").is_some()
}

fn check(name: &str, actual: &str) {
    let path = fixtures().join(name);
    if updating() {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, actual).unwrap();
        return;
    }
    let want = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    assert_eq!(want, actual, "{name} differs from the saved baseline");
}

fn tree(build: impl Fn(&Path)) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("waybill-fixture-root");
    std::fs::create_dir_all(&root).unwrap();
    build(&root);
    (dir, root)
}

fn documents(run: &Run) -> [String; 6] {
    [
        stable(run, &run.cdx),
        stable(run, &run.spdx),
        stable(run, &run.spdx3),
        run.warnings.join("\n") + "\n",
        run.info.join("\n") + "\n",
        format!("{}\n", run.status),
    ]
}

/// Scans the tree twice more, requires identical results, and compares
/// the three documents, the warnings, the stage's INFO lines and the exit
/// status with the saved baseline.
fn case(name: &str, build: impl Fn(&Path), extra: &[&str]) -> Run {
    let (_dir, root) = tree(build);
    let run = scan(&root, extra);
    assert!(run.written, "{name}: no document was written: {}", run.stderr);
    let docs = documents(&run);
    for _ in 0..2 {
        assert_eq!(docs, documents(&scan(&root, extra)), "{name}: two scans of one tree differ");
    }
    for (s, d) in ["cdx.json", "spdx.json", "spdx3.json", "warnings.txt", "info.txt", "status.txt"].iter().zip(&docs) {
        check(&format!("{name}.{s}"), d);
    }
    run
}

fn components(doc: &Value) -> Vec<&Value> {
    let mut out = Vec::new();
    let mut stack: Vec<&Value> = doc["components"].as_array().into_iter().flatten().collect();
    while let Some(c) = stack.pop() {
        out.push(c);
        stack.extend(c["components"].as_array().into_iter().flatten());
    }
    out
}

fn prop<'a>(c: &'a Value, name: &str) -> Option<&'a str> {
    c["properties"].as_array()?.iter().find(|p| p["name"] == name).and_then(|p| p["value"].as_str())
}

// ---------------------------------------------------------------------
// Baselines
// ---------------------------------------------------------------------

const VARIANTS: [(&str, &[&str]); 6] = [
    ("default", &[]),
    ("no-binary-scan-all", &["--no-binary-scan=all"]),
    ("no-binary-scan-go", &["--no-binary-scan=go"]),
    ("no-package-db", &["--no-package-db"]),
    ("deselect-binary", &["--catalogers=-binary"]),
    ("deselect-licence_files", &["--catalogers=-licence_files"]),
];

#[test]
fn s1718_installed_tree_variants() {
    for (variant, extra) in VARIANTS {
        let run = case(&format!("installed.{variant}"), installed_tree, extra);
        if variant == "default" {
            // Positive controls: the tree exercises the stage.
            assert!(prop(&run.cdx["metadata"], "waybill:installed-library-coverage").is_some(), "C225 absent");
            // CycloneDX carries an attached licence natively: its file is
            // the declared licence's `url`.
            let licensed = components(&run.cdx).into_iter().any(|c| {
                c["licenses"].as_array().into_iter().flatten().any(|l| {
                    l["license"]["url"].as_str().is_some_and(|u| u.ends_with("share/doc/waybill-fixture/LICENSE"))
                })
            });
            assert!(licensed, "the licence file was not attached");
            for m in &INFO_MESSAGES[1..] {
                assert!(run.info.iter().any(|l| l.contains(m)), "INFO line {m:?} did not fire: {:?}", run.info);
            }
        }
    }
}

#[test]
fn s1718_source_tree_variants() {
    for (variant, extra) in [("default", &[][..]), ("no-binary-scan-all", &["--no-binary-scan=all"][..])] {
        let run = case(&format!("source.{variant}"), source_tree, extra);
        if variant == "default" {
            assert!(run.info.iter().any(|l| l.contains(INFO_MESSAGES[0])), "skipped-input line: {:?}", run.info);
        }
    }
}

#[test]
fn s1718_installed_tree_without_installed_library_records() {
    case("installed.deselect-installed-lib", installed_tree, &["--catalogers=-installed-lib"]);
}

#[test]
fn s1718_archive_tree_variants() {
    for (variant, extra) in VARIANTS {
        let run = case(&format!("archive.{variant}"), archive_tree, extra);
        if variant == "default" {
            let archive = components(&run.cdx)
                .into_iter()
                .any(|c| c["name"].as_str().is_some_and(|n| n.ends_with("waybill-fixture-inner.tar.gz")));
            assert!(archive, "the archive's own file component is absent");
        }
    }
}
