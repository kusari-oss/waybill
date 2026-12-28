//! Spec 1711 (#1904, #1919): binary hashes in the hash fields, and CMake's
//! other version-file spellings.
//!
//! - a file-level binary component carries the SHA-256 its package URL
//!   names, in every format's hash field;
//! - the installed-library reader reads CMake's four version-file names,
//!   `-version` before `Version` when both exist, with exact case;
//! - a version file a config `include()`s literally from its own directory
//!   is read, and the record says so (C261);
//! - only a CMake version record, not any file named `*version.cmake`, keeps
//!   spec 1710 from making a versionless package.
//!
//! Every expected file under `tests/fixtures/binary_hashes_version_files/`
//! was first written at the base commit `d26b5360`, before any production
//! change (`WAYBILL_UPDATE_BINARY_HASHES_VERSION_FILES=1`). Fixtures are
//! synthetic.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

use crate::common;
use crate::corpus_harness_195;

use std::path::{Path, PathBuf};
use std::process::Command;

use common::installed_lib::{amdgpu_code_object, ccob_zstd, elf_with_dynamic, llvm_bitcode, offload_bundle};
use corpus_harness_195::layer2_golden::mask_nondeterministic;
use serde_json::Value;
use sha2::{Digest, Sha256};

const P: &str = "opt/waybill-fixture";
const ET_EXEC: u16 = 2;
const ET_DYN: u16 = 3;
const HOST: &str = "host-x86_64-unknown-linux-gnu-";
const GFX90A: &str = "hipv4-amdgcn-amd-amdhsa--gfx90a";

fn put(root: &Path, rel: &str, bytes: &[u8]) {
    let path = root.join(rel);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, bytes).unwrap();
}

fn text(root: &Path, rel: &str, s: &str) {
    put(root, rel, s.as_bytes());
}

fn sha256(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

// ---------------------------------------------------------------------
// Builders
// ---------------------------------------------------------------------

/// NUL-separated strings, led by a tag so no two files share a hash.
fn strings(tag: &str) -> Vec<u8> {
    format!("\0waybill-fixture {tag}\0").into_bytes()
}

fn shared_lib(tag: &str, soname: &str) -> Vec<u8> {
    elf_with_dynamic(ET_DYN, Some(soname), &[], &[], &strings(tag))
}

/// A shared library at `rel`, its file name as its soname. Returns its bytes.
fn lib(root: &Path, rel: &str) -> Vec<u8> {
    let soname = rel.rsplit('/').next().unwrap();
    let bytes = shared_lib(rel, soname);
    put(root, rel, &bytes);
    bytes
}

/// An `ar` archive. Copied from `tests/shipped_binaries_complete.rs`.
fn ar(members: &[(&str, &[u8])]) -> Vec<u8> {
    let mut out = b"!<arch>\n".to_vec();
    for (name, data) in members {
        let mut h = [b' '; 60];
        h[..name.len()].copy_from_slice(name.as_bytes());
        h[16..28].copy_from_slice(b"0           ");
        h[28..48].copy_from_slice(b"0     0     0       ");
        h[48..58].copy_from_slice(format!("{:<10}", data.len()).as_bytes());
        h[58..60].copy_from_slice(b"`\n");
        out.extend_from_slice(&h);
        out.extend_from_slice(data);
        if data.len() % 2 == 1 {
            out.push(b'\n');
        }
    }
    out
}

/// A one-member ustar archive.
fn tar(name: &str, data: &[u8]) -> Vec<u8> {
    let mut h = [0u8; 512];
    h[..name.len()].copy_from_slice(name.as_bytes());
    h[100..108].copy_from_slice(b"0000644\0");
    h[108..116].copy_from_slice(b"0000000\0");
    h[116..124].copy_from_slice(b"0000000\0");
    h[124..136].copy_from_slice(format!("{:011o}\0", data.len()).as_bytes());
    h[136..148].copy_from_slice(b"00000000000\0");
    h[156] = b'0';
    h[257..263].copy_from_slice(b"ustar\0");
    h[263..265].copy_from_slice(b"00");
    h[148..156].copy_from_slice(b"        ");
    let sum: u32 = h.iter().map(|&b| u32::from(b)).sum();
    h[148..156].copy_from_slice(format!("{sum:06o}\0 ").as_bytes());
    let mut out = h.to_vec();
    out.extend_from_slice(data);
    out.resize(out.len().div_ceil(512) * 512, 0);
    out.extend_from_slice(&[0u8; 1024]);
    out
}

/// An export set in `<P>/lib/cmake/<dir>` naming `<P>/<location>`s.
fn export_set(root: &Path, dir: &str, locations: &[&str]) {
    let base = format!("{P}/lib/cmake/{dir}");
    let mut main = String::from("get_filename_component(_IMPORT_PREFIX \"${CMAKE_CURRENT_LIST_FILE}\" PATH)\n");
    for _ in 0..3 {
        main.push_str("get_filename_component(_IMPORT_PREFIX \"${_IMPORT_PREFIX}\" PATH)\n");
    }
    text(root, &format!("{base}/{dir}Targets.cmake"), &main);
    let release: String = locations
        .iter()
        .enumerate()
        .map(|(i, l)| format!("set_target_properties(wf::t{i} PROPERTIES\n  IMPORTED_LOCATION_RELEASE \"${{_IMPORT_PREFIX}}/{l}\"\n  )\n"))
        .collect();
    text(root, &format!("{base}/{dir}Targets-release.cmake"), &release);
}

/// A CMake package `name` in `<P>/lib/cmake/<name>`: a shipped library
/// `lib/lib<name>.so.1` its export set names, a config file, and the given
/// other files (name, text) in the same directory.
fn cmake_package(root: &Path, name: &str, config: (&str, &str), files: &[(&str, &str)]) {
    let lib_rel = format!("lib/lib{name}.so.1");
    lib(root, &format!("{P}/{lib_rel}"));
    export_set(root, name, &[&lib_rel]);
    let dir = format!("{P}/lib/cmake/{name}");
    text(root, &format!("{dir}/{}", config.0), config.1);
    for (f, body) in files {
        text(root, &format!("{dir}/{f}"), body);
    }
}

fn version(v: &str) -> String {
    format!("set(PACKAGE_VERSION \"{v}\")\nset(PACKAGE_VERSION_COMPATIBLE TRUE)\n")
}

const CONFIG_BODY: &str = "include(\"${CMAKE_CURRENT_LIST_DIR}/Targets.cmake\" OPTIONAL)\n";

// ---------------------------------------------------------------------
// Trees (tasks.md T003)
// ---------------------------------------------------------------------

fn hashes_elf_tree(root: &Path) {
    lib(root, &format!("{P}/lib/libwaybill-fixture-h.so.1"));
    put(root, &format!("{P}/bin/waybill-fixture-h"), &elf_with_dynamic(ET_EXEC, None, &[], &[], &strings("exe")));
}

fn hashes_device_tree(root: &Path) {
    put(root, &format!("{P}/lib/waybill-fixture-k.co"), &amdgpu_code_object(0x43, 2));
    put(root, &format!("{P}/lib/waybill-fixture-b.co"), &offload_bundle(&[HOST, GFX90A]));
    put(root, &format!("{P}/lib/waybill-fixture-z.co"), &ccob_zstd(&[HOST, GFX90A]));
    let mut bc = llvm_bitcode("amdgcn-amd-amdhsa");
    bc.extend_from_slice(b"waybill-fixture bitcode");
    put(root, &format!("{P}/lib/waybill-fixture-d.bc"), &bc);
}

fn hashes_already_tree(root: &Path) {
    let member = elf_with_dynamic(1, None, &[], &[], &strings("member"));
    put(root, &format!("{P}/lib/libwaybill-fixture-s.a"), &ar(&[("waybill-fixture.o/", &member)]));
    put(root, &format!("{P}/share/waybill-fixture-data.tar"), &tar("waybill-fixture.txt", b"waybill-fixture data\n"));
}

fn hashes_copies_tree(root: &Path) {
    let bytes = shared_lib("copies", "libwaybill-fixture-c.so.1");
    put(root, &format!("{P}/lib/libwaybill-fixture-c.so.1"), &bytes);
    put(root, &format!("{P}/lib/libwaybill-fixture-c-copy.so.1"), &bytes);
    put(root, &format!("{P}/lib64/libwaybill-fixture-c.so.1"), &bytes);
}

fn hashes_test_input_copy_tree(root: &Path) {
    let bytes = shared_lib("test-input", "libwaybill-fixture-t.so.1");
    put(root, &format!("{P}/lib/libwaybill-fixture-t.so.1"), &bytes);
    put(root, &format!("{P}/share/waybill-fixture/tests/libwaybill-fixture-t.so.1"), &bytes);
}

fn lockfile_only_tree(root: &Path) {
    text(root, "app/Cargo.toml", "[package]\nname = \"waybill-fixture-app\"\nversion = \"0.1.0\"\nedition = \"2021\"\n");
    text(
        root,
        "app/Cargo.lock",
        "version = 3\n\n[[package]]\nname = \"waybill-fixture-app\"\nversion = \"0.1.0\"\n",
    );
}

fn spell_config_dash_version_tree(root: &Path) {
    let n = "waybill-fixture-a";
    cmake_package(root, n, (&format!("{n}Config.cmake"), CONFIG_BODY), &[(&format!("{n}Config-version.cmake"), &version("1.2.3"))]);
}

fn spell_dash_config_version_upper_tree(root: &Path) {
    let n = "waybill-fixture-b";
    cmake_package(root, n, (&format!("{n}-config.cmake"), CONFIG_BODY), &[(&format!("{n}-configVersion.cmake"), &version("2.3.4"))]);
}

fn spell_known_two_tree(root: &Path) {
    let n = "waybill-fixture-n1";
    cmake_package(root, n, (&format!("{n}Config.cmake"), CONFIG_BODY), &[(&format!("{n}ConfigVersion.cmake"), &version("1.0.0"))]);
    let n = "waybill-fixture-n2";
    cmake_package(root, n, (&format!("{n}-config.cmake"), CONFIG_BODY), &[(&format!("{n}-config-version.cmake"), &version("2.0.0"))]);
}

fn spell_both_differ_tree(root: &Path) {
    let n = "waybill-fixture-d";
    cmake_package(
        root,
        n,
        (&format!("{n}Config.cmake"), CONFIG_BODY),
        &[(&format!("{n}ConfigVersion.cmake"), &version("1.0")), (&format!("{n}Config-version.cmake"), &version("2.0"))],
    );
}

fn spell_wrong_case_tree(root: &Path) {
    let n = "waybill-fixture-e";
    cmake_package(root, n, (&format!("{n}Config.cmake"), CONFIG_BODY), &[(&format!("{n}Config-Version.cmake"), &version("9.0"))]);
}

fn spell_computed_tree(root: &Path) {
    let n = "waybill-fixture-f";
    cmake_package(
        root,
        n,
        (&format!("{n}Config.cmake"), CONFIG_BODY),
        &[(&format!("{n}Config-version.cmake"), "set(PACKAGE_VERSION \"${WF_VERSION}\")\n")],
    );
}

fn include_config(file_arg: &str) -> String {
    format!("{CONFIG_BODY}include({file_arg})\nset(WF_FOUND TRUE)\n")
}

fn include_literal_tree(root: &Path) {
    let n = "waybill-fixture-c";
    cmake_package(
        root,
        n,
        (&format!("{n}-config.cmake"), &include_config(&format!("${{CMAKE_CURRENT_LIST_DIR}}/{n}-version.cmake"))),
        &[(&format!("{n}-version.cmake"), &version("3.4.5"))],
    );
}

fn include_quoted_tree(root: &Path) {
    let n = "waybill-fixture-cq";
    cmake_package(
        root,
        n,
        (&format!("{n}-config.cmake"), &include_config(&format!("\"${{CMAKE_CURRENT_LIST_DIR}}/{n}-version.cmake\""))),
        &[(&format!("{n}-version.cmake"), &version("3.4.6"))],
    );
}

fn include_absent_tree(root: &Path) {
    let n = "waybill-fixture-g";
    cmake_package(root, n, (&format!("{n}-config.cmake"), CONFIG_BODY), &[(&format!("{n}-version.cmake"), &version("5.0.0"))]);
}

fn include_variable_tree(root: &Path) {
    let n = "waybill-fixture-h";
    cmake_package(
        root,
        n,
        (&format!("{n}-config.cmake"), &include_config(&format!("${{{n}_DIR}}/{n}-version.cmake"))),
        &[(&format!("{n}-version.cmake"), &version("5.1.0"))],
    );
}

fn include_outside_tree(root: &Path) {
    let n = "waybill-fixture-i";
    let config = format!(
        "{CONFIG_BODY}include(${{CMAKE_CURRENT_LIST_DIR}}/../{n}-version.cmake)\ninclude(${{CMAKE_CURRENT_LIST_DIR}}/sub/{n}-version.cmake)\n"
    );
    cmake_package(root, n, (&format!("{n}-config.cmake"), &config), &[(&format!("sub/{n}-version.cmake"), &version("5.2.0"))]);
    text(root, &format!("{P}/lib/cmake/{n}-version.cmake"), &version("5.2.1"));
}

fn include_targets_file_tree(root: &Path) {
    let n = "waybill-fixture-j";
    cmake_package(
        root,
        n,
        (&format!("{n}Config.cmake"), &format!("include(\"${{CMAKE_CURRENT_LIST_DIR}}/{n}Targets.cmake\")\n")),
        &[],
    );
}

fn include_and_named_tree(root: &Path) {
    let n = "waybill-fixture-k";
    cmake_package(
        root,
        n,
        (&format!("{n}-config.cmake"), &include_config(&format!("${{CMAKE_CURRENT_LIST_DIR}}/{n}-version.cmake"))),
        &[(&format!("{n}-version.cmake"), &version("1.0")), (&format!("{n}-config-version.cmake"), &version("2.0"))],
    );
}

fn include_in_block_tree(root: &Path) {
    let n = "waybill-fixture-l";
    let config = format!("if(TRUE)\n  include(${{CMAKE_CURRENT_LIST_DIR}}/{n}-version.cmake)\nendif()\n");
    cmake_package(root, n, (&format!("{n}-config.cmake"), &config), &[(&format!("{n}-version.cmake"), &version("6.0.0"))]);
}

fn guard_stray_module_tree(root: &Path) {
    let n = "waybill-fixture-s";
    cmake_package(
        root,
        n,
        (&format!("{n}Config.cmake"), CONFIG_BODY),
        &[("WaybillFixtureSetupVersion.cmake", "macro(waybill_fixture_setup_version)\nendmacro()\n")],
    );
}

fn guard_empty_version_tree(root: &Path) {
    let n = "waybill-fixture-m";
    cmake_package(
        root,
        n,
        (&format!("{n}-config.cmake"), CONFIG_BODY),
        &[(&format!("{n}-config-version.cmake"), "set(PACKAGE_VERSION \"\")\n")],
    );
}

fn tree(build: impl Fn(&Path)) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("waybill-fixture-root");
    std::fs::create_dir_all(&root).unwrap();
    build(&root);
    (dir, root)
}

// ---------------------------------------------------------------------
// Scans (harness copied from tests/llvm_runtime_ownership.rs)
// ---------------------------------------------------------------------

struct Run {
    cdx: Value,
    spdx: Value,
    spdx3: Value,
    warnings: Vec<String>,
    masks: Vec<String>,
    status: i32,
    written: bool,
    stderr: String,
}

fn scan_with(root: &Path, extra: &[&str]) -> Run {
    let out = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let files = [
        out.path().join("waybill.cdx.json"),
        out.path().join("waybill.spdx.json"),
        out.path().join("waybill.spdx3.json"),
    ];
    let mut masks = Vec::new();
    for path in [std::fs::canonicalize(root).unwrap(), root.to_path_buf()] {
        let text = path.to_str().unwrap().to_string();
        masks.push(text.clone());
        masks.push(text.trim_start_matches('/').to_string());
    }
    let mut cmd = Command::new(common::bin());
    common::normalize::apply_placeholder_version(&mut cmd);
    let o = cmd
        .env("HOME", home.path())
        .env("WAYBILL_FIXED_TIMESTAMP", "2026-01-01T00:00:00Z")
        .env("NO_COLOR", "1")
        .env_remove("WAYBILL_INCLUDE_TEST_BINARIES")
        .env_remove("WAYBILL_NO_BINARY_SCAN")
        .env_remove("WAYBILL_FINGERPRINTS_CORPUS")
        .env_remove("WAYBILL_FAIL_ON_LOST_READER")
        .env_remove("WAYBILL_CYCLONEDX_VERSION")
        .env_remove("RUST_BACKTRACE")
        .env_remove("RUST_LIB_BACKTRACE")
        .env("PATH", out.path())
        .arg("--offline")
        .args(["sbom", "scan", "--path"])
        .arg(root)
        .arg("--no-deep-hash")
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
        if p.is_file() { serde_json::from_slice(&std::fs::read(p).unwrap()).unwrap() } else { Value::Null }
    };
    let mut warnings: Vec<String> =
        stderr.lines().filter_map(|l| l.split_once(" WARN ").map(|(_, rest)| masked(&masks, rest))).collect();
    warnings.sort();
    Run {
        cdx: read(&files[0]),
        spdx: read(&files[1]),
        spdx3: read(&files[2]),
        warnings,
        masks,
        status: o.status.code().expect("the scan was killed by a signal"),
        written,
        stderr,
    }
}

fn scan(root: &Path) -> Run {
    scan_with(root, &[])
}

fn masked(masks: &[String], line: &str) -> String {
    let mut line = line.to_string();
    for m in masks {
        line = line.replace(m.as_str(), "<root>");
    }
    line
}

fn stable(run: &Run, doc: &Value) -> String {
    let mut v = mask_nondeterministic(doc);
    if let Some(meta) = v.get_mut("metadata").and_then(Value::as_object_mut) {
        meta.remove("tools");
    }
    let text = serde_json::to_string_pretty(&v).unwrap() + "\n";
    text.lines().map(|l| masked(&run.masks, l)).collect::<Vec<_>>().join("\n") + "\n"
}

fn documents(run: &Run) -> [String; 5] {
    [
        stable(run, &run.cdx),
        stable(run, &run.spdx),
        stable(run, &run.spdx3),
        run.warnings.join("\n") + "\n",
        format!("{}\n", run.status),
    ]
}

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/binary_hashes_version_files")
}

fn updating() -> bool {
    std::env::var_os("WAYBILL_UPDATE_BINARY_HASHES_VERSION_FILES").is_some()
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

/// Scans `build`'s tree twice, requires the results identical, and compares
/// documents, warnings and exit status with `name`'s files.
fn compare(name: &str, build: impl Fn(&Path)) -> Run {
    let (_dir, root) = tree(build);
    let run = scan(&root);
    compare_run(name, &run);
    run
}

/// `compare`'s comparisons, of a scan already run (spec 2022).
fn compare_run(name: &str, run: &Run) {
    assert!(run.written, "{name}: no document was written: {}", run.stderr);
    let docs = documents(run);
    // Spec 2022 D2: one scan; the saved baseline is the repeat check.
    for (s, d) in ["cdx.json", "spdx.json", "spdx3.json", "warnings.txt", "status.txt"].iter().zip(&docs) {
        check(&format!("{name}.{s}"), d);
    }
}

// ---------------------------------------------------------------------
// Baselines
// ---------------------------------------------------------------------

macro_rules! baseline {
    ($($test:ident => $name:literal, $build:ident;)*) => {
        $(
            #[test]
            fn $test() {
                compare($name, $build);
            }
        )*
    };
}

/// `baseline!` for a tree a shared test scans: each entry is a check of
/// that scan, and `SHARED_TREES` names each entry's builder.
macro_rules! baseline_checks {
    ($($test:ident => $name:literal, $build:ident;)*) => {
        $(
            fn $test(t: &Trees) {
                compare_run($name, t.run($name));
            }
        )*
        const SHARED_TREES: &[(&str, fn(&Path))] = &[$(($name, $build)),*];
    };
}

/// Trees built and scanned once each, by baseline name (spec 2022): a
/// tree's baseline and every check that reads it share its one scan.
struct Trees(Vec<(&'static str, tempfile::TempDir, PathBuf, Run)>);

impl Trees {
    fn scan(names: &[&'static str]) -> Self {
        Trees(
            names
                .iter()
                .map(|&name| {
                    let build = SHARED_TREES.iter().find(|(n, _)| *n == name).unwrap_or_else(|| panic!("no tree {name}")).1;
                    let (dir, root) = tree(build);
                    let run = scan(&root);
                    (name, dir, root, run)
                })
                .collect(),
        )
    }

    fn get(&self, name: &str) -> (&Path, &Run) {
        let (_, _, root, run) = self.0.iter().find(|(n, ..)| *n == name).unwrap_or_else(|| panic!("no shared scan of {name}"));
        (root, run)
    }

    fn run(&self, name: &str) -> &Run {
        self.get(name).1
    }
}

baseline! {
    s1711_lockfile_only_tree => "lockfile_only", lockfile_only_tree;
}

// Spec 2022: the baselines of the trees the checks below read too. Each is
// a check of the one scan its tree's shared test runs.
baseline_checks! {
    s1711_hashes_elf_tree => "hashes_elf", hashes_elf_tree;
    s1711_hashes_device_tree => "hashes_device", hashes_device_tree;
    s1711_hashes_already_tree => "hashes_already", hashes_already_tree;
    s1711_hashes_copies_tree => "hashes_copies", hashes_copies_tree;
    s1711_hashes_test_input_copy_tree => "hashes_test_input_copy", hashes_test_input_copy_tree;
    s1711_spell_config_dash_version_tree => "spell_config_dash_version", spell_config_dash_version_tree;
    s1711_spell_dash_config_version_upper_tree => "spell_dash_config_Version", spell_dash_config_version_upper_tree;
    s1711_spell_known_two_tree => "spell_known_two", spell_known_two_tree;
    s1711_spell_both_differ_tree => "spell_both_differ", spell_both_differ_tree;
    s1711_spell_wrong_case_tree => "spell_wrong_case", spell_wrong_case_tree;
    s1711_spell_computed_tree => "spell_computed", spell_computed_tree;
    s1711_include_literal_tree => "include_literal", include_literal_tree;
    s1711_include_quoted_tree => "include_quoted", include_quoted_tree;
    s1711_include_absent_tree => "include_absent", include_absent_tree;
    s1711_include_variable_tree => "include_variable", include_variable_tree;
    s1711_include_outside_tree => "include_outside", include_outside_tree;
    s1711_include_targets_file_tree => "include_targets_file", include_targets_file_tree;
    s1711_include_and_named_tree => "include_and_named", include_and_named_tree;
    s1711_include_in_block_tree => "include_in_block", include_in_block_tree;
    s1711_guard_stray_module_tree => "guard_stray_module", guard_stray_module_tree;
    s1711_guard_empty_version_tree => "guard_empty_version", guard_empty_version_tree;
}

// ---------------------------------------------------------------------
// Views of the three documents
// ---------------------------------------------------------------------

fn cdx_components(cdx: &Value) -> Vec<&Value> {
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

fn cdx_prop<'a>(c: &'a Value, name: &str) -> Option<&'a str> {
    c["properties"].as_array()?.iter().find(|p| p["name"] == name)?["value"].as_str()
}

fn spdx_packages(spdx: &Value) -> impl Iterator<Item = &Value> {
    spdx["packages"].as_array().into_iter().flatten()
}

fn spdx3_packages(spdx3: &Value) -> impl Iterator<Item = &Value> {
    spdx3["@graph"].as_array().into_iter().flatten().filter(|e| e["type"] == "software_Package")
}

fn file_sha(purl: &str) -> Option<String> {
    purl.split_once("?file-sha256=").map(|(_, s)| s.split('&').next().unwrap().to_string())
}

/// Every component whose PURL carries `file-sha256`, by PURL, with its SHA-256
/// hash values in that format.
type Hashes = std::collections::BTreeMap<String, Vec<String>>;

fn hashes(run: &Run) -> [Hashes; 3] {
    let mut cdx = Hashes::new();
    for c in cdx_components(&run.cdx) {
        let Some(purl) = c["purl"].as_str().filter(|p| p.contains("?file-sha256=")) else { continue };
        let v = c["hashes"].as_array().into_iter().flatten().filter(|h| h["alg"] == "SHA-256");
        cdx.entry(purl.to_string()).or_default().extend(v.map(|h| h["content"].as_str().unwrap().to_string()));
    }
    let mut spdx = Hashes::new();
    for p in spdx_packages(&run.spdx) {
        let purl = p["externalRefs"].as_array().into_iter().flatten().find(|r| r["referenceType"] == "purl");
        let Some(purl) = purl.and_then(|r| r["referenceLocator"].as_str()).filter(|p| p.contains("?file-sha256=")) else {
            continue;
        };
        let v = p["checksums"].as_array().into_iter().flatten().filter(|h| h["algorithm"] == "SHA256");
        spdx.entry(purl.to_string()).or_default().extend(v.map(|h| h["checksumValue"].as_str().unwrap().to_string()));
    }
    let mut spdx3 = Hashes::new();
    for p in spdx3_packages(&run.spdx3) {
        let Some(purl) = p["software_packageUrl"].as_str().filter(|p| p.contains("?file-sha256=")) else { continue };
        let v = p["verifiedUsing"].as_array().into_iter().flatten().filter(|h| h["algorithm"] == "sha256");
        spdx3.entry(purl.to_string()).or_default().extend(v.map(|h| h["hashValue"].as_str().unwrap().to_string()));
    }
    [cdx, spdx, spdx3]
}

/// FR-001 to FR-003: in every format, each `file-sha256` component carries
/// exactly one SHA-256, its PURL's. Returns the PURLs.
fn assert_one_hash_each(run: &Run, label: &str) -> Vec<String> {
    let all = hashes(run);
    for (fmt, h) in ["cdx", "spdx", "spdx3"].iter().zip(&all) {
        assert!(!h.is_empty(), "{label}/{fmt}: no file-sha256 component");
        for (purl, v) in h {
            assert_eq!(v, &vec![file_sha(purl).unwrap()], "{label}/{fmt}: {purl}");
        }
    }
    assert_eq!(all[0].keys().collect::<Vec<_>>(), all[1].keys().collect::<Vec<_>>(), "{label}: cdx vs spdx");
    assert_eq!(all[0].keys().collect::<Vec<_>>(), all[2].keys().collect::<Vec<_>>(), "{label}: cdx vs spdx3");
    all[0].keys().cloned().collect()
}

fn coverage(run: &Run) -> Value {
    let p = run.cdx["metadata"]["properties"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["name"] == "waybill:installed-library-coverage")
        .unwrap();
    serde_json::from_str(p["value"].as_str().unwrap()).unwrap()
}

fn purls(run: &Run) -> Vec<String> {
    cdx_components(&run.cdx).iter().filter_map(|c| c["purl"].as_str().map(String::from)).collect()
}

/// A component's JSON with its hash field and the generated identifiers
/// removed, for comparing everything else with the baseline.
fn without_hashes(c: &Value) -> Value {
    let mut c = c.clone();
    c.as_object_mut().unwrap().remove("hashes");
    c
}

fn saved_cdx(name: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(fixtures().join(format!("{name}.cdx.json"))).unwrap()).unwrap()
}

// ---------------------------------------------------------------------
// US1 (T006): a binary's hash is where consumers read hashes
// ---------------------------------------------------------------------

fn s1711_us1_every_file_level_binary_carries_its_own_hash(t: &Trees) {
    for (label, want) in [
        ("hashes_elf", 2usize),
        ("hashes_device", 4),
        ("hashes_copies", 2),
        ("hashes_test_input_copy", 1),
    ] {
        let run = t.run(label);
        let got = assert_one_hash_each(run, label);
        assert_eq!(got.len(), want, "{label}: {got:?}");
    }
}

/// FR-002: the hash is the file's own digest, computed here independently.
fn s1711_us1_the_hash_is_the_files_digest(t: &Trees) {
    let (root, run) = t.get("hashes_elf");
    let lib = std::fs::read(root.join(format!("{P}/lib/libwaybill-fixture-h.so.1"))).unwrap();
    let exe = std::fs::read(root.join(format!("{P}/bin/waybill-fixture-h"))).unwrap();
    let want: std::collections::BTreeSet<String> = [sha256(&lib), sha256(&exe)].into();
    for h in hashes(run) {
        let got: std::collections::BTreeSet<String> = h.values().flatten().cloned().collect();
        assert_eq!(got, want);
    }
}

/// FR-004: `--no-hashes` removes them, as every other component's.
#[test]
fn s1711_us1_no_hashes_removes_them() {
    let (_d, root) = tree(hashes_elf_tree);
    let run = scan_with(&root, &["--no-hashes"]);
    for (fmt, h) in ["cdx", "spdx", "spdx3"].iter().zip(hashes(&run)) {
        assert!(!h.is_empty(), "{fmt}");
        assert!(h.values().all(Vec::is_empty), "{fmt}: {h:?}");
    }
}

/// FR-005: nothing but the hash field changes on the binary components;
/// FR-003: components that already carried a hash are unchanged.
fn s1711_us1_only_the_hash_field_is_added(t: &Trees) {
    for label in ["hashes_elf", "hashes_device"] {
        let run = t.run(label);
        let now = mask_nondeterministic(&run.cdx);
        let saved = saved_cdx(label);
        let by_purl = |doc: &Value| -> std::collections::BTreeMap<String, Value> {
            cdx_components(doc)
                .into_iter()
                .filter(|c| c["purl"].as_str().is_some_and(|p| p.contains("?file-sha256=")))
                .map(|c| (c["purl"].as_str().unwrap().to_string(), without_hashes(c)))
                .collect()
        };
        let (a, b) = (by_purl(&now), by_purl(&saved));
        assert_eq!(a.len(), b.len(), "{label}");
        for (purl, c) in &a {
            let want: Value = serde_json::from_str(&masked(&run.masks, &b[purl].to_string())).unwrap();
            let got: Value = serde_json::from_str(&masked(&run.masks, &c.to_string())).unwrap();
            assert_eq!(got, want, "{label}: {purl}");
        }
    }
    let docs = documents(t.run("hashes_already"));
    let saved = std::fs::read_to_string(fixtures().join("hashes_already.cdx.json")).unwrap();
    assert_eq!(docs[0], saved, "hashes_already must be byte-identical");
}

/// Research R3: the file tier lists no copy of a reported binary here, before
/// or after (the copy under a test-input directory is not a file-tier
/// component at the base either).
fn s1711_us1_the_test_input_copy_is_not_a_file_tier_component(t: &Trees) {
    let run = t.run("hashes_test_input_copy");
    let tier: Vec<&Value> =
        cdx_components(&run.cdx).into_iter().filter(|c| cdx_prop(c, "waybill:component-tier") == Some("file")).collect();
    assert!(tier.is_empty(), "{tier:?}");
}

/// Principle V: the documents with the new hash entries are valid CycloneDX
/// 1.6 and 1.7, and valid SPDX 3 when the validator is installed.
fn s1711_us1_documents_stay_schema_valid(t: &Trees) {
    for name in ["hashes_elf", "hashes_device"] {
        let run = t.run(name);
        let errors = common::cdx_schema::cdx_validation_errors(&run.cdx);
        assert!(errors.is_empty(), "CycloneDX 1.6: {errors:?}");
        // CycloneDX 1.7 validity is cyclonedx_1_7::s1708_us1_every_format_tree_at_1_7's
        // (spec 2022: this rescanned each tree for it).
        let validator = common::workspace_root().join(".venv/spdx3-validate/bin/spdx3-validate");
        if !validator.exists() {
            assert!(
                std::env::var("WAYBILL_REQUIRE_SPDX3_VALIDATOR").ok().as_deref() != Some("1"),
                "spdx3-validate not found at {} and WAYBILL_REQUIRE_SPDX3_VALIDATOR=1",
                validator.display()
            );
            eprintln!("[binary_hashes_version_files] S1711-SPDX3-VALIDATOR-SKIPPED");
            continue;
        }
        let out = tempfile::tempdir().unwrap();
        let doc = out.path().join("d.spdx3.json");
        std::fs::write(&doc, serde_json::to_vec(&run.spdx3).unwrap()).unwrap();
        let o = common::spdx3_validate::command(&validator).arg("--quiet").arg("-j").arg(&doc).output().unwrap();
        let text = format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
        assert!(o.status.success() && !text.contains("Violation of type"), "spdx3-validate:\n{text}");
    }
}

// ---------------------------------------------------------------------
// US3 (T017): every version-file spelling CMake reads is read
// ---------------------------------------------------------------------

fn component<'a>(run: &'a Run, purl: &str) -> Option<&'a Value> {
    cdx_components(&run.cdx).into_iter().find(|c| c["purl"] == purl)
}

/// The containers of every copy of the library `lib<name>.so.1`, by PURL.
/// Spec 1714 (FR-018): the package that attributes a file contains it; spec
/// 1705 gave the file a `dependsOn` edge to it instead.
fn library_owners(run: &Run, name: &str) -> Vec<String> {
    let mut owners: Vec<String> = cdx_components(&run.cdx)
        .into_iter()
        .filter(|c| c["name"] == format!("lib{name}.so.1"))
        .filter_map(|c| c["bom-ref"].as_str()?.split_once('#').map(|(_, chain)| chain.split('#').next().unwrap().to_string()))
        .collect();
    owners.sort();
    let lib = format!("lib{name}.so.1");
    assert!(
        !run.cdx["dependencies"].as_array().unwrap().iter().any(|d| d["ref"].as_str().is_some_and(|r| r.contains(&lib))
            && d["dependsOn"].as_array().is_some_and(|t| t.iter().any(|t| owners.iter().any(|o| t == o)))),
        "no file -> owner edge remains (FR-018)"
    );
    owners
}

fn exported(run: &Run, key: &str) -> u64 {
    coverage(run)["exported-targets"][key].as_u64().unwrap_or(0)
}

fn s1711_us3_the_two_other_spellings_are_read(t: &Trees) {
    for (tree_name, name, version) in [
        ("spell_config_dash_version", "waybill-fixture-a", "1.2.3"),
        ("spell_dash_config_Version", "waybill-fixture-b", "2.3.4"),
    ] {
        let run = t.run(tree_name);
        let purl = format!("pkg:generic/{name}@{version}");
        let c = component(run, &purl).unwrap_or_else(|| panic!("{purl} in {:?}", purls(run)));
        assert_eq!(cdx_prop(c, "waybill:source-mechanism"), Some("cmake-package-version"));
        assert!(cdx_prop(c, "waybill:cmake-version-included-by").is_none());
        assert_eq!(library_owners(run, name), vec![purl.clone()]);
        assert_eq!((exported(run, "attached"), exported(run, "version-file-present")), (1, 0), "{name}");
        assert_eq!(coverage(run)["cmake-version"]["emitted"], 1);
    }
}

/// FR-011: CMake reads `<config>-version.cmake` and never the other.
fn s1711_us3_dash_version_wins_over_version(t: &Trees) {
    let run = t.run("spell_both_differ");
    let records: Vec<String> = purls(run).into_iter().filter(|p| p.starts_with("pkg:generic/waybill-fixture-d@")).collect();
    assert_eq!(records, ["pkg:generic/waybill-fixture-d@2.0"]);
    assert_eq!(coverage(run)["cmake-version"]["read"], 1);
}

/// A version file whose version is computed is read, and gives no version.
fn s1711_us3_a_computed_version_under_a_new_spelling_is_not_invented(t: &Trees) {
    let run = t.run("spell_computed");
    assert!(purls(run).iter().all(|p| !p.starts_with("pkg:generic/waybill-fixture-f")), "{:?}", purls(run));
    assert_eq!(coverage(run)["cmake-version"]["read"], 1);
    assert_eq!(coverage(run)["skipped"]["computed-version"], 1);
    assert_eq!(exported(run, "version-file-present"), 1);
}

/// SC-007: identical packages give the same record whichever of the four
/// names their version file has.
fn s1711_us3_four_spellings_give_the_same_record(t: &Trees) {
    let shape = |run: &Run, name: &str, version: &str, version_file: &str| -> String {
        let c = component(run, &format!("pkg:generic/{name}@{version}")).unwrap();
        // The files' own digests differ because their bytes do.
        let sha = regex::Regex::new("[0-9a-f]{64}").unwrap();
        sha.replace_all(&c.to_string(), "<SHA256>")
            .replace(version_file, "<VERSION-FILE>")
            .replace(name, "<NAME>")
            .replace(&format!("\"{version}\""), "\"<V>\"")
            .replace(&format!("@{version}"), "@<V>")
    };
    let known = t.run("spell_known_two");
    let shapes = [
        shape(t.run("spell_config_dash_version"), "waybill-fixture-a", "1.2.3", "waybill-fixture-aConfig-version.cmake"),
        shape(t.run("spell_dash_config_Version"), "waybill-fixture-b", "2.3.4", "waybill-fixture-b-configVersion.cmake"),
        shape(known, "waybill-fixture-n1", "1.0.0", "waybill-fixture-n1ConfigVersion.cmake"),
        shape(known, "waybill-fixture-n2", "2.0.0", "waybill-fixture-n2-config-version.cmake"),
    ];
    for s in &shapes[1..] {
        assert_eq!(s, &shapes[0]);
    }
}

// ---------------------------------------------------------------------
// US4 (T022): a version file the config includes, and the guard
// ---------------------------------------------------------------------

const C261: &str = "waybill:cmake-version-included-by";

/// C261's value on `name`'s component in each format: CycloneDX's
/// property, and the envelope's `value` in both SPDX formats.
fn c261(run: &Run, name: &str) -> [Option<String>; 3] {
    let cdx = cdx_components(&run.cdx).into_iter().find(|c| c["name"] == name).and_then(|c| cdx_prop(c, C261)).map(String::from);
    let envelope = |s: &str| -> Option<String> {
        let v: Value = serde_json::from_str(s).ok()?;
        (v["field"] == C261).then(|| v["value"].as_str().unwrap().to_string())
    };
    let spdx = spdx_packages(&run.spdx)
        .find(|p| p["name"] == name)
        .and_then(|p| p["annotations"].as_array().into_iter().flatten().find_map(|a| envelope(a["comment"].as_str()?)));
    let id = spdx3_packages(&run.spdx3).find(|p| p["name"] == name).and_then(|p| p["spdxId"].as_str()).map(String::from);
    let spdx3 = run.spdx3["@graph"].as_array().into_iter().flatten().find_map(|e| {
        (e["type"] == "Annotation" && e["subject"].as_str() == id.as_deref()).then(|| envelope(e["statement"].as_str()?)).flatten()
    });
    [cdx, spdx, spdx3]
}

fn s1711_us4_an_included_version_file_is_read_and_marked(t: &Trees) {
    for (tree_name, name, version) in
        [("include_literal", "waybill-fixture-c", "3.4.5"), ("include_quoted", "waybill-fixture-cq", "3.4.6")]
    {
        let run = t.run(tree_name);
        let purl = format!("pkg:generic/{name}@{version}");
        assert!(component(run, &purl).is_some(), "{purl} in {:?}", purls(run));
        let want = format!("opt/waybill-fixture/lib/cmake/{name}/{name}-config.cmake");
        assert_eq!(c261(run, name), [Some(want.clone()), Some(want.clone()), Some(want)], "{name}");
        assert_eq!(library_owners(run, name), vec![purl]);
        assert_eq!((exported(run, "attached"), exported(run, "version-file-present")), (1, 0), "{name}");
    }
}

/// An include CMake might not run, or one that does not name a file in the
/// config's own directory, reads nothing; with no version record there, the
/// package is spec 1710's versionless one.
fn s1711_us4_other_includes_read_nothing(t: &Trees) {
    for (tree_name, name) in [
        ("include_absent", "waybill-fixture-g"),
        ("include_variable", "waybill-fixture-h"),
        ("include_in_block", "waybill-fixture-l"),
        ("include_outside", "waybill-fixture-i"),
        ("include_targets_file", "waybill-fixture-j"),
    ] {
        let run = t.run(tree_name);
        let records: Vec<String> =
            purls(run).into_iter().filter(|p| p.starts_with(&format!("pkg:generic/{name}"))).collect();
        assert_eq!(records, [format!("pkg:generic/{name}")], "{name}");
        assert_eq!(c261(run, name), [None, None, None], "{name}");
        assert_eq!(coverage(run)["cmake-version"]["read"], 0, "{name}");
        assert_eq!(exported(run, "versionless"), 1, "{name}");
    }
}

/// The named file wins: it is the version CMake selects.
fn s1711_us4_a_named_version_file_wins_over_an_included_one(t: &Trees) {
    let run = t.run("include_and_named");
    let records: Vec<String> = purls(run).into_iter().filter(|p| p.starts_with("pkg:generic/waybill-fixture-k@")).collect();
    assert_eq!(records, ["pkg:generic/waybill-fixture-k@2.0"]);
    assert_eq!(c261(run, "waybill-fixture-k"), [None, None, None]);
}

/// FR-013: a module named `*Version.cmake`, or a wrong-case version file,
/// does not stop the versionless package; a version record with no version
/// still does.
fn s1711_us4_only_a_version_record_guards(t: &Trees) {
    for (tree_name, name) in [("guard_stray_module", "waybill-fixture-s"), ("spell_wrong_case", "waybill-fixture-e")] {
        let run = t.run(tree_name);
        assert!(component(run, &format!("pkg:generic/{name}")).is_some(), "{name}: {:?}", purls(run));
        assert_eq!((exported(run, "versionless"), exported(run, "version-file-present")), (1, 0), "{name}");
    }
    let run = t.run("guard_empty_version");
    assert!(purls(run).iter().all(|p| !p.starts_with("pkg:generic/waybill-fixture-m")), "{:?}", purls(run));
    assert_eq!((exported(run, "versionless"), exported(run, "version-file-present")), (0, 1));
}

// ---------------------------------------------------------------------
// Shared scans (spec 2022)
// ---------------------------------------------------------------------

/// Spec 2022: the baselines of these trees and the checks that read them,
/// each formerly its own test building and scanning a tree, run against one
/// scan of each; a failure names every check that failed.
#[test]
fn hash_trees_pass_every_check() {
    let t = Trees::scan(&["hashes_elf", "hashes_device", "hashes_already", "hashes_copies", "hashes_test_input_copy"]);
    crate::common::checks::run(
        &t,
        &[
            ("s1711_hashes_elf_tree", s1711_hashes_elf_tree),
            ("s1711_hashes_device_tree", s1711_hashes_device_tree),
            ("s1711_hashes_already_tree", s1711_hashes_already_tree),
            ("s1711_hashes_copies_tree", s1711_hashes_copies_tree),
            ("s1711_hashes_test_input_copy_tree", s1711_hashes_test_input_copy_tree),
            ("s1711_us1_every_file_level_binary_carries_its_own_hash", s1711_us1_every_file_level_binary_carries_its_own_hash),
            ("s1711_us1_the_hash_is_the_files_digest", s1711_us1_the_hash_is_the_files_digest),
            ("s1711_us1_only_the_hash_field_is_added", s1711_us1_only_the_hash_field_is_added),
            ("s1711_us1_the_test_input_copy_is_not_a_file_tier_component", s1711_us1_the_test_input_copy_is_not_a_file_tier_component),
            ("s1711_us1_documents_stay_schema_valid", s1711_us1_documents_stay_schema_valid),
        ],
    );
}

/// Spec 2022: the baselines of these trees and the checks that read them,
/// each formerly its own test building and scanning a tree, run against one
/// scan of each; a failure names every check that failed.
#[test]
fn spelling_trees_pass_every_check() {
    let t = Trees::scan(&["spell_config_dash_version", "spell_dash_config_Version", "spell_known_two"]);
    crate::common::checks::run(
        &t,
        &[
            ("s1711_spell_config_dash_version_tree", s1711_spell_config_dash_version_tree),
            ("s1711_spell_dash_config_version_upper_tree", s1711_spell_dash_config_version_upper_tree),
            ("s1711_spell_known_two_tree", s1711_spell_known_two_tree),
            ("s1711_us3_the_two_other_spellings_are_read", s1711_us3_the_two_other_spellings_are_read),
            ("s1711_us3_four_spellings_give_the_same_record", s1711_us3_four_spellings_give_the_same_record),
        ],
    );
}

/// Spec 2022: `spell_both_differ`'s baseline and the check that reads it, each formerly
/// its own test building and scanning the tree, run against one scan; a
/// failure names every check that failed.
#[test]
fn spell_both_differ_passes_every_check() {
    let t = Trees::scan(&["spell_both_differ"]);
    crate::common::checks::run(
        &t,
        &[
            ("s1711_spell_both_differ_tree", s1711_spell_both_differ_tree),
            ("s1711_us3_dash_version_wins_over_version", s1711_us3_dash_version_wins_over_version),
        ],
    );
}

/// Spec 2022: `spell_computed`'s baseline and the check that reads it, each formerly
/// its own test building and scanning the tree, run against one scan; a
/// failure names every check that failed.
#[test]
fn spell_computed_passes_every_check() {
    let t = Trees::scan(&["spell_computed"]);
    crate::common::checks::run(
        &t,
        &[
            ("s1711_spell_computed_tree", s1711_spell_computed_tree),
            ("s1711_us3_a_computed_version_under_a_new_spelling_is_not_invented", s1711_us3_a_computed_version_under_a_new_spelling_is_not_invented),
        ],
    );
}

/// Spec 2022: the baselines of these trees and the checks that read them,
/// each formerly its own test building and scanning a tree, run against one
/// scan of each; a failure names every check that failed.
#[test]
fn included_version_trees_pass_every_check() {
    let t = Trees::scan(&["include_literal", "include_quoted"]);
    crate::common::checks::run(
        &t,
        &[
            ("s1711_include_literal_tree", s1711_include_literal_tree),
            ("s1711_include_quoted_tree", s1711_include_quoted_tree),
            ("s1711_us4_an_included_version_file_is_read_and_marked", s1711_us4_an_included_version_file_is_read_and_marked),
        ],
    );
}

/// Spec 2022: the baselines of these trees and the checks that read them,
/// each formerly its own test building and scanning a tree, run against one
/// scan of each; a failure names every check that failed.
#[test]
fn other_include_trees_pass_every_check() {
    let t = Trees::scan(&["include_absent", "include_variable", "include_in_block", "include_outside", "include_targets_file"]);
    crate::common::checks::run(
        &t,
        &[
            ("s1711_include_absent_tree", s1711_include_absent_tree),
            ("s1711_include_variable_tree", s1711_include_variable_tree),
            ("s1711_include_in_block_tree", s1711_include_in_block_tree),
            ("s1711_include_outside_tree", s1711_include_outside_tree),
            ("s1711_include_targets_file_tree", s1711_include_targets_file_tree),
            ("s1711_us4_other_includes_read_nothing", s1711_us4_other_includes_read_nothing),
        ],
    );
}

/// Spec 2022: `include_and_named`'s baseline and the check that reads it, each formerly
/// its own test building and scanning the tree, run against one scan; a
/// failure names every check that failed.
#[test]
fn include_and_named_passes_every_check() {
    let t = Trees::scan(&["include_and_named"]);
    crate::common::checks::run(
        &t,
        &[
            ("s1711_include_and_named_tree", s1711_include_and_named_tree),
            ("s1711_us4_a_named_version_file_wins_over_an_included_one", s1711_us4_a_named_version_file_wins_over_an_included_one),
        ],
    );
}

/// Spec 2022: the baselines of these trees and the checks that read them,
/// each formerly its own test building and scanning a tree, run against one
/// scan of each; a failure names every check that failed.
#[test]
fn guard_trees_pass_every_check() {
    let t = Trees::scan(&["guard_stray_module", "spell_wrong_case", "guard_empty_version"]);
    crate::common::checks::run(
        &t,
        &[
            ("s1711_guard_stray_module_tree", s1711_guard_stray_module_tree),
            ("s1711_spell_wrong_case_tree", s1711_spell_wrong_case_tree),
            ("s1711_guard_empty_version_tree", s1711_guard_empty_version_tree),
            ("s1711_us4_only_a_version_record_guards", s1711_us4_only_a_version_record_guards),
        ],
    );
}
