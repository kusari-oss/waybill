//! Spec 1699 (#1483 slice 3c-2): the binary tier runs through the
//! `Cataloger` trait, and the scan's outer function does not call it.
//!
//! Every expected file under `tests/fixtures/binary_tier_cataloger/` was
//! written by this test at the base commit, before any production change
//! (`WAYBILL_UPDATE_BINARY_TIER_BASELINE=1`). The trees with a lost
//! claiming reader were saved again after the change, each compared first
//! with its prediction
//! (`specs/1699-binary-tier-cataloger/measurements/predictions.md`).
//!
//! Trees are written here with `waybill-fixture-*` names; binaries are
//! synthesized byte by byte. Scans run offline with an empty `PATH` and a
//! temporary `HOME`.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

mod common;
#[path = "corpus_harness_195/mod.rs"]
mod corpus_harness_195;

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;

use common::archives::{file, gzip, tar};
use common::installed_lib::{elf_program_importing, elf_shared_lib, macho_dylib};
use corpus_harness_195::layer2_golden::mask_nondeterministic;
use serde_json::Value;

const C255: &str = "waybill:cataloger-failures";

fn write(root: &Path, rel: &str, body: &str) {
    put(root, rel, body.as_bytes());
}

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

/// An ELF whose bytes depend on `tag`.
fn elf(tag: &str) -> Vec<u8> {
    elf_shared_lib(tag.as_bytes())
}

fn uvarint(mut v: u64) -> Vec<u8> {
    let mut out = Vec::new();
    while v >= 0x80 {
        out.push((v as u8) | 0x80);
        v >>= 7;
    }
    out.push(v as u8);
    out
}

fn go_binary(main: &str, deps: &[(&str, &str)]) -> Vec<u8> {
    let mut mod_info = format!("path\t{main}/cmd\nmod\t{main}\t(devel)\t\n");
    for (name, version) in deps {
        mod_info.push_str(&format!("dep\t{name}\t{version}\th1:fixture=\n"));
    }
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

fn elf_with_section(name: &[u8], sh_type: u32, data: &[u8]) -> Vec<u8> {
    let mut shstrtab = vec![0u8];
    let name_off = shstrtab.len() as u32;
    shstrtab.extend_from_slice(name);
    shstrtab.push(0);
    let shstr_off = shstrtab.len() as u32;
    shstrtab.extend_from_slice(b".shstrtab\0");
    let data_off = 64u64;
    let pad = 2048usize.saturating_sub(data.len());
    let strtab_off = data_off + data.len() as u64 + pad as u64;
    let shoff = strtab_off + shstrtab.len() as u64;
    let mut f = Vec::new();
    f.extend_from_slice(b"\x7fELF");
    f.extend_from_slice(&[2, 1, 1, 0]);
    f.extend_from_slice(&[0u8; 8]);
    f.extend_from_slice(&3u16.to_le_bytes()); // ET_DYN
    f.extend_from_slice(&62u16.to_le_bytes());
    f.extend_from_slice(&1u32.to_le_bytes());
    f.extend_from_slice(&0u64.to_le_bytes());
    f.extend_from_slice(&0u64.to_le_bytes());
    f.extend_from_slice(&shoff.to_le_bytes());
    f.extend_from_slice(&0u32.to_le_bytes());
    for v in [64u16, 0, 0, 64, 3, 2] {
        f.extend_from_slice(&v.to_le_bytes());
    }
    f.extend_from_slice(data);
    f.extend(std::iter::repeat_n(0u8, pad));
    f.extend_from_slice(&shstrtab);
    let mut sh = |name: u32, ty: u32, flags: u64, off: u64, size: u64| {
        f.extend_from_slice(&name.to_le_bytes());
        f.extend_from_slice(&ty.to_le_bytes());
        f.extend_from_slice(&flags.to_le_bytes());
        f.extend_from_slice(&0u64.to_le_bytes());
        f.extend_from_slice(&off.to_le_bytes());
        f.extend_from_slice(&size.to_le_bytes());
        f.extend_from_slice(&0u32.to_le_bytes());
        f.extend_from_slice(&0u32.to_le_bytes());
        f.extend_from_slice(&4u64.to_le_bytes());
        f.extend_from_slice(&0u64.to_le_bytes());
    };
    sh(0, 0, 0, 0, 0);
    sh(name_off, sh_type, 2, data_off, data.len() as u64);
    sh(shstr_off, 3, 0, strtab_off, shstrtab.len() as u64);
    f
}

fn cargo_auditable_elf(crates: &[(&str, &str)]) -> Vec<u8> {
    let packages: Vec<serde_json::Value> = crates
        .iter()
        .enumerate()
        .map(|(i, (name, version))| {
            let mut p = serde_json::json!({ "name": name, "version": version, "source": "crates.io", "kind": "runtime" });
            if i == 0 {
                p["root"] = serde_json::Value::Bool(true);
                p["dependencies"] = serde_json::json!((1..crates.len()).collect::<Vec<_>>());
            }
            p
        })
        .collect();
    let json = serde_json::json!({ "packages": packages }).to_string();
    let mut enc = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    enc.write_all(json.as_bytes()).unwrap();
    elf_with_section(b".dep-v0", 1, &enc.finish().unwrap())
}

// ---------------------------------------------------------------------
// Trees
// ---------------------------------------------------------------------

const DEBIAN: &str = "ID=debian\nVERSION_ID=12\nNAME=\"Debian GNU/Linux\"\n";
const DPKG_STATUS: &str = "Package: waybill-fixture-deb\nStatus: install ok installed\nVersion: 1.2.3-1\nArchitecture: amd64\nMaintainer: Waybill Fixture <fixture@example.invalid>\nDescription: fixture\n";
const OWNED_TOOL: &str = "usr/bin/waybill-fixture-tool";
const FREE_TOOL: &str = "opt/waybill-fixture-free/bin/waybill-fixture-free-tool";
const FREE_LIB: &str = "opt/waybill-fixture-free/lib/libwaybill-fixture-free.so.1";

/// Two unowned ELF files: a program that needs a library, and the library.
fn elf_tree(root: &Path) {
    executable(root, FREE_TOOL, &elf_program_importing(&["libwaybill-fixture-free.so.1"], &[]));
    executable(root, FREE_LIB, &elf(FREE_LIB));
}

fn dpkg_db(root: &Path, owned: &[&str]) {
    write(root, "etc/os-release", DEBIAN);
    write(root, "var/lib/dpkg/status", DPKG_STATUS);
    let list: String = owned.iter().map(|p| format!("/{p}\n")).collect();
    write(root, "var/lib/dpkg/info/waybill-fixture-deb.list", &list);
}

/// The same with a dpkg database that owns a third binary.
fn elf_dpkg_owned_tree(root: &Path) {
    elf_tree(root);
    dpkg_db(root, &[OWNED_TOOL]);
    executable(root, OWNED_TOOL, &elf(OWNED_TOOL));
}

/// A binary the dpkg database owns through a hard link: the listed path
/// and a second name for the same file.
fn hard_linked_owned_tree(root: &Path) {
    elf_dpkg_owned_tree(root);
    std::fs::create_dir_all(root.join("opt/waybill-fixture-alias")).unwrap();
    std::fs::hard_link(root.join(OWNED_TOOL), root.join("opt/waybill-fixture-alias/waybill-fixture-tool")).unwrap();
}

fn go_binary_tree(root: &Path) {
    executable(
        root,
        "app/waybill-fixture-goapp",
        &go_binary("example.invalid/waybill-fixture-goapp", &[("example.invalid/waybill-fixture-gomod", "v1.2.3")]),
    );
}

fn rust_binary_tree(root: &Path) {
    executable(
        root,
        "app/waybill-fixture-rsapp",
        &cargo_auditable_elf(&[("waybill-fixture-rsapp", "0.1.0"), ("waybill-fixture-crate", "1.2.3")]),
    );
}

/// An installed Python package whose `RECORD` lists a native library.
fn python_record_owned_tree(root: &Path) {
    let site = root.join("usr/lib/python3.12/site-packages");
    let di = site.join("waybill_fixture_pkg-1.2.3.dist-info");
    std::fs::create_dir_all(&di).unwrap();
    std::fs::write(di.join("METADATA"), "Metadata-Version: 2.1\nName: waybill-fixture-pkg\nVersion: 1.2.3\n").unwrap();
    let lib = "waybill_fixture_pkg/.dylibs/libwaybill-fixture-z.dylib";
    put(&site, lib, &macho_dylib(&["/usr/lib/libwaybill-fixture-sys.dylib"], b"waybill-fixture-native"));
    std::fs::write(
        di.join("RECORD"),
        format!("waybill_fixture_pkg-1.2.3.dist-info/METADATA,,\n{lib},,\n"),
    )
    .unwrap();
}

/// An installed C library with a pkg-config record and a CMake version
/// file, as `common::archives` writes it.
fn installed_c_library_tree(root: &Path) {
    common::archives::write_extracted(&root.join("opt/waybill-fixture-prefix"));
}

/// A gzip tar that holds a binary.
fn tar_with_binary_tree(root: &Path) {
    let members = vec![file("bin/waybill-fixture-inner", &elf("waybill-fixture-inner"))];
    put(root, "waybill-fixture-inner.tar.gz", &gzip(&tar(&members)));
}

/// A link to a binary beside it (spec 1681).
fn symlinked_binary_tree(root: &Path) {
    elf_tree(root);
    std::os::unix::fs::symlink(
        "libwaybill-fixture-free.so.1",
        root.join("opt/waybill-fixture-free/lib/libwaybill-fixture-free.so"),
    )
    .unwrap();
}

/// A binary under a test-input directory of a source tree (#1524).
fn test_input_dir_tree(root: &Path) {
    elf_tree(root);
    executable(root, "src/tests/Inputs/waybill-fixture-core", &elf("waybill-fixture-core"));
}

fn no_binary_tree(root: &Path) {
    write(root, "requirements.txt", "waybill-fixture-pylib==1.2.3\n");
}

/// A dpkg database that is not text: the reader is lost, and so are the
/// claims it would have made.
fn unreadable_dpkg(root: &Path) {
    write(root, "etc/os-release", DEBIAN);
    put(root, "var/lib/dpkg/status", b"Package: waybill-fixture-deb\nVersion: \xff\xfe\xfd\n");
}

fn lost_claimer_tree(root: &Path) {
    unreadable_dpkg(root);
    elf_tree(root);
}

fn lost_claimer_no_binary_tree(root: &Path) {
    unreadable_dpkg(root);
    no_binary_tree(root);
}

// ---------------------------------------------------------------------
// Scans
// ---------------------------------------------------------------------

struct Run {
    cdx: Value,
    spdx: Value,
    spdx3: Value,
    warnings: Vec<String>,
    roots: [String; 2],
    status: i32,
    /// Whether the three documents were written.
    written: bool,
    stderr: String,
}

/// How one scan is run.
#[derive(Clone, Copy, Default)]
struct How<'a> {
    /// Extra arguments after the scan's own.
    extra: &'a [&'a str],
    /// Environment variables set for the scan.
    env: &'a [(&'a str, &'a str)],
    /// The scan is not told its root: it is inferred.
    unnamed: bool,
}

fn scan(root: &Path, how: How<'_>) -> Run {
    let out = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let files = [
        out.path().join("waybill.cdx.json"),
        out.path().join("waybill.spdx.json"),
        out.path().join("waybill.spdx3.json"),
    ];
    let mut cmd = Command::new(common::bin());
    common::normalize::apply_placeholder_version(&mut cmd);
    cmd.env("HOME", home.path())
        .env("WAYBILL_FIXED_TIMESTAMP", "2026-01-01T00:00:00Z")
        .env("NO_COLOR", "1")
        .env_remove("WAYBILL_INCLUDE_TEST_BINARIES")
        .env_remove("WAYBILL_NO_BINARY_SCAN")
        .env_remove("WAYBILL_FINGERPRINTS_CORPUS")
        .env("PATH", out.path())
        .envs(how.env.iter().copied())
        .arg("--offline")
        .args(["sbom", "scan", "--path"])
        .arg(root)
        .arg("--no-deep-hash");
    if !how.unnamed {
        cmd.args(["--root-name", "waybill-fixture-root", "--root-version", "1"]);
    }
    let o = cmd
        .args(["--format", "cyclonedx-json,spdx-2.3-json,spdx-3-json"])
        .arg("--output")
        .arg(format!("cyclonedx-json={}", files[0].display()))
        .arg("--output")
        .arg(format!("spdx-2.3-json={}", files[1].display()))
        .arg("--output")
        .arg(format!("spdx-3-json={}", files[2].display()))
        .args(how.extra)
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
    let roots = [real.to_str().unwrap().to_string(), root.to_str().unwrap().to_string()];
    Run {
        cdx: read(&files[0]),
        spdx: read(&files[1]),
        spdx3: read(&files[2]),
        warnings,
        roots,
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
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/binary_tier_cataloger")
}

fn updating() -> bool {
    std::env::var_os("WAYBILL_UPDATE_BINARY_TIER_BASELINE").is_some()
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

fn documents(run: &Run) -> [String; 5] {
    [
        stable(run, &run.cdx),
        stable(run, &run.spdx),
        stable(run, &run.spdx3),
        run.warnings.join("\n") + "\n",
        format!("{}\n", run.status),
    ]
}

/// Scans the tree three times, requires the three results identical and
/// the three formats to hold the same packages, and compares the three
/// documents, the warnings and the exit status with the saved baseline.
fn case_how(name: &str, build: impl Fn(&Path), how: How<'_>) -> Run {
    let (_dir, root) = tree(build);
    let run = scan(&root, how);
    assert!(run.written, "{name}: no document was written: {}", run.stderr);
    let docs = documents(&run);
    for _ in 0..2 {
        let again = scan(&root, how);
        assert_eq!(docs, documents(&again), "{name}: two scans of one tree differ");
    }
    assert_same_packages(name, &run);
    for (s, d) in ["cdx.json", "spdx.json", "spdx3.json", "warnings.txt", "status.txt"].iter().zip(&docs) {
        check(&format!("{name}.{s}"), d);
    }
    run
}

fn case(name: &str, build: impl Fn(&Path)) -> Run {
    case_how(name, build, How::default())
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

fn purls(doc: &Value) -> Vec<String> {
    let mut v: Vec<String> =
        components(doc).iter().filter_map(|c| c["purl"].as_str()).map(str::to_string).collect();
    v.sort();
    v.dedup();
    v
}

fn spdx_purls(doc: &Value) -> Vec<String> {
    let mut out: Vec<String> = doc["packages"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|p| {
            p["externalRefs"].as_array()?.iter().find(|r| r["referenceType"] == "purl")?["referenceLocator"]
                .as_str()
                .map(str::to_string)
        })
        .collect();
    out.sort();
    out.dedup();
    out
}

fn spdx3_purls(doc: &Value) -> Vec<String> {
    let mut out: Vec<String> = doc["@graph"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|e| e["software_packageUrl"].as_str().map(str::to_string))
        .collect();
    out.sort();
    out.dedup();
    out
}

/// The three formats hold the same packages. The root is in
/// `metadata.component` in CycloneDX and among the packages in SPDX.
fn assert_same_packages(name: &str, run: &Run) {
    let mut cdx = purls(&run.cdx);
    if let Some(root) = run.cdx["metadata"]["component"]["purl"].as_str() {
        cdx.push(root.to_string());
        cdx.sort();
        cdx.dedup();
    }
    assert_eq!(cdx, spdx_purls(&run.spdx), "{name}: CycloneDX and SPDX 2.3 hold different packages");
    assert_eq!(cdx, spdx3_purls(&run.spdx3), "{name}: CycloneDX and SPDX 3 hold different packages");
}

fn has(doc: &Value, purl_prefix: &str) -> bool {
    purls(doc).iter().any(|p| p.starts_with(purl_prefix))
}

/// The C255 records of a CycloneDX document, parsed; empty when absent.
fn failures(cdx: &Value) -> Vec<Value> {
    prop(&cdx["metadata"], C255).map(|v| serde_json::from_str::<Vec<Value>>(v).unwrap()).unwrap_or_default()
}

fn record(cataloger: &str, reason: &str, file: Option<&str>, input: Option<&str>) -> Value {
    let mut r = serde_json::Map::new();
    r.insert("cataloger".into(), cataloger.into());
    r.insert("reason".into(), reason.into());
    if let Some(file) = file {
        r.insert("file".into(), file.into());
    }
    if let Some(input) = input {
        r.insert("input".into(), input.into());
    }
    Value::Object(r)
}

/// The value of a `waybill` annotation envelope's `field` anywhere in an
/// SPDX document (2.3 `annotations[].comment`, 3 `Annotation.statement`).
fn find_field(doc: &Value, field: &str) -> Option<String> {
    let mut stack = vec![doc];
    while let Some(v) = stack.pop() {
        match v {
            Value::String(s) if s.contains(field) => {
                if let Ok(envelope) = serde_json::from_str::<Value>(s) {
                    if envelope["field"] == field {
                        return Some(match &envelope["value"] {
                            Value::String(text) => text.clone(),
                            other => other.to_string(),
                        });
                    }
                }
            }
            Value::Array(a) => stack.extend(a),
            Value::Object(o) => stack.extend(o.values()),
            _ => {}
        }
    }
    None
}

/// C255 as SPDX 2.3 and SPDX 3 carry it: the same value as CycloneDX.
fn c255_everywhere(run: &Run) -> Vec<Value> {
    let cdx = prop(&run.cdx["metadata"], C255).map(str::to_string);
    let text = |doc: &Value| -> Option<String> {
        let all = serde_json::to_string(doc).unwrap();
        // The row's value is a JSON array inside a JSON string inside the
        // annotation envelope; find the field and take the value's text.
        let v = find_field(doc, C255)?;
        let _ = all;
        Some(v)
    };
    assert_eq!(cdx, text(&run.spdx), "SPDX 2.3 carries a different C255");
    assert_eq!(cdx, text(&run.spdx3), "SPDX 3 carries a different C255");
    failures(&run.cdx)
}


fn completeness(run: &Run) -> (String, String) {
    let meta = &run.cdx["metadata"];
    (
        prop(meta, "waybill:graph-completeness").unwrap_or_default().to_string(),
        prop(meta, "waybill:graph-completeness-reason").unwrap_or_default().to_string(),
    )
}

const fn with(extra: &'static [&'static str]) -> How<'static> {
    How { extra, env: &[], unnamed: false }
}

/// `repo report` on a tree: its standard output with the root masked.
fn repo_report(root: &Path) -> String {
    let home = tempfile::tempdir().unwrap();
    let o = Command::new(common::bin())
        .env("HOME", home.path())
        .env("NO_COLOR", "1")
        .env("PATH", home.path())
        .args(["repo", "report", "--path"])
        .arg(root)
        .output()
        .unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    // The report names the fields that differ between runs; they are
    // left out.
    let mut report: Value = serde_json::from_slice(&o.stdout).unwrap();
    let volatile: Vec<String> = report["volatile_fields"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|v| v.as_str().map(str::to_string))
        .collect();
    assert!(!volatile.is_empty(), "control: the report names its volatile fields");
    for field in &volatile {
        report.as_object_mut().unwrap().remove(field);
    }
    let real = std::fs::canonicalize(root).unwrap();
    (serde_json::to_string_pretty(&report).unwrap() + "\n")
        .replace(real.to_str().unwrap(), "<root>")
        .replace(root.to_str().unwrap(), "<root>")
}

// ---------------------------------------------------------------------
// Baselines
// ---------------------------------------------------------------------

macro_rules! baseline {
    ($test:ident, $name:literal, $build:expr) => {
        #[test]
        fn $test() {
            case($name, $build);
        }
    };
    ($test:ident, $name:literal, $build:expr, $how:expr) => {
        #[test]
        fn $test() {
            case_how($name, $build, $how);
        }
    };
}

baseline!(tree_elf, "elf", elf_tree);
baseline!(tree_elf_dpkg_owned, "elf-dpkg-owned", elf_dpkg_owned_tree);
baseline!(tree_hard_linked_owned, "hard-linked-owned", hard_linked_owned_tree);
baseline!(tree_go_binary, "go-binary", go_binary_tree);
baseline!(tree_rust_binary, "rust-binary", rust_binary_tree);
baseline!(tree_python_record_owned, "python-record-owned", python_record_owned_tree);
baseline!(tree_installed_c_library, "installed-c-library", installed_c_library_tree);
baseline!(tree_tar_with_binary, "tar-with-binary", tar_with_binary_tree);
baseline!(tree_symlinked_binary, "symlinked-binary", symlinked_binary_tree);
baseline!(tree_test_input_dir, "test-input-dir", test_input_dir_tree);
baseline!(tree_test_input_dir_included, "test-input-dir-included", test_input_dir_tree, with(&["--include-test-binaries"]));
baseline!(tree_no_binary, "no-binary", no_binary_tree);
baseline!(tree_no_binary_scan_go, "no-binary-scan-go", |r: &Path| { elf_tree(r); go_binary_tree(r) }, with(&["--no-binary-scan=go"]));
baseline!(tree_no_binary_scan_all, "no-binary-scan-all", |r: &Path| { elf_tree(r); go_binary_tree(r) }, with(&["--no-binary-scan=all"]));
baseline!(tree_no_package_db, "no-package-db", elf_dpkg_owned_tree, with(&["--no-package-db"]));
baseline!(tree_lost_claimer, "lost-claimer", lost_claimer_tree);
baseline!(tree_lost_claimer_no_binary, "lost-claimer-no-binary", lost_claimer_no_binary_tree);
baseline!(tree_lost_claimer_no_binary_scan_all, "lost-claimer-no-binary-scan-all", lost_claimer_tree, with(&["--no-binary-scan=all"]));

#[test]
fn repo_report_on_the_elf_tree() {
    let (_d, root) = tree(elf_tree);
    let out = repo_report(&root);
    assert_eq!(out, repo_report(&root), "two reports of one tree differ");
    check("elf.repo-report.txt", &out);
}

// ---------------------------------------------------------------------
// User Story 3: the binary tier is recorded as having run without the
// claims of a lost reader
// ---------------------------------------------------------------------

fn tier_record(lost: &str) -> Value {
    record("binary", "input-unavailable", None, Some(lost))
}

/// FR-011: a scan that loses a claiming reader records the binary tier
/// beside the two package readers of claims, with or without a binary in
/// the tree, in three formats.
#[test]
fn the_tier_is_recorded_as_run_without_a_lost_readers_claims() {
    for (name, build) in [("lost-claimer", lost_claimer_tree as fn(&Path)), ("lost-claimer-no-binary", lost_claimer_no_binary_tree)] {
        let (_d, root) = tree(build);
        let run = scan(&root, How::default());
        let records = c255_everywhere(&run);
        assert!(records.contains(&tier_record("dpkg")), "{name}: {records:?}");
        // Controls: the reader is lost, and the readers already recorded
        // this way still are.
        assert!(records.contains(&record("dpkg", "unreadable-input", Some("var/lib/dpkg/status"), None)), "{name}");
        assert!(records.contains(&record("maven", "input-unavailable", None, Some("dpkg"))), "{name}");
        // Spec 1713: the licence-file reader also reads OS claims (FR-010).
        assert!(records.contains(&record("licence_files", "input-unavailable", None, Some("dpkg"))), "{name}");
        let (value, reason) = completeness(&run);
        assert_eq!(value, "unknown", "{name}");
        assert!(reason.contains("cataloger-input-unavailable: binary, go_binary, licence_files, maven"), "{name}: {reason}");
    }
    // The tier still analysed the binaries it could see.
    let (_d, root) = tree(lost_claimer_tree);
    assert!(has(&scan(&root, How::default()).cdx, "pkg:generic/waybill-fixture-free-tool"));
}

/// Control: with a readable database nothing is recorded, and the owned
/// binary is treated as owned.
#[test]
fn a_readable_database_records_nothing_for_the_tier() {
    let (_d, root) = tree(elf_dpkg_owned_tree);
    let run = scan(&root, How::default());
    assert!(failures(&run.cdx).is_empty(), "{:?}", failures(&run.cdx));
    assert!(has(&run.cdx, "pkg:deb/"), "control: the dpkg reader ran");
    assert!(!purls(&run.cdx).iter().any(|p| p.contains("waybill-fixture-tool?file-sha256")), "the owned binary was reported as unowned");
    assert!(has(&run.cdx, "pkg:generic/waybill-fixture-free-tool"), "control: the unowned binary was reported");
}

/// Under `--no-binary-scan=all` the tier does not run. Spec 1956: the flag
/// deselects it and the Go binary reader, so both are recorded as
/// deselected (not as having lost the lost claimer's input, since neither
/// ran), and the tier's consumer as `input-deselected`.
#[test]
fn a_tier_the_flag_removes_is_recorded_as_deselected() {
    let (_d, root) = tree(lost_claimer_tree);
    let run = scan(&root, with(&["--no-binary-scan=all"]));
    let records = c255_everywhere(&run);
    assert!(records.contains(&record("binary", "deselected", None, None)), "{records:?}");
    assert!(records.contains(&record("go_binary", "deselected", None, None)), "{records:?}");
    assert!(records.contains(&record("pass:binary-join", "input-deselected", None, Some("binary"))), "{records:?}");
    assert!(
        !records.iter().any(|r| (r["cataloger"] == "binary" || r["cataloger"] == "go_binary") && r["reason"] == "input-unavailable"),
        "{records:?}"
    );
    assert!(records.contains(&record("maven", "input-unavailable", None, Some("dpkg"))), "control: {records:?}");
    assert_eq!(prop(&run.cdx["metadata"], "waybill:binary-scan-suppressed"), Some("all"));
    assert!(!has(&run.cdx, "pkg:generic/waybill-fixture-free-tool"), "the tier ran");
}

/// `--include-test-binaries` reaches the tier through the context: the
/// flag and its variable both report the test-input binary.
#[test]
fn the_test_binaries_setting_reaches_the_tier() {
    let (_d, root) = tree(test_input_dir_tree);
    let core = "pkg:generic/waybill-fixture-core";
    assert!(!has(&scan(&root, How::default()).cdx, core), "control: skipped by default");
    assert!(has(&scan(&root, with(&["--include-test-binaries"])).cdx, core));
    let by_variable = How { extra: &[], env: &[("WAYBILL_INCLUDE_TEST_BINARIES", "1")], unnamed: false };
    assert!(has(&scan(&root, by_variable).cdx, core));
}

/// A tree in which an OS package database claims files is an installed
/// system: a binary under a test-input directory is reported, not
/// skipped (#1524, spec 1541). The tier decides this from the OS claims
/// it is handed.
#[test]
fn a_tree_with_an_os_package_database_keeps_its_test_input_binaries() {
    let core = "pkg:generic/waybill-fixture-core";
    let (_d, root) = tree(|r| {
        test_input_dir_tree(r);
        dpkg_db(r, &[OWNED_TOOL]);
        executable(r, OWNED_TOOL, &elf(OWNED_TOOL));
    });
    let run = scan(&root, How::default());
    assert!(has(&run.cdx, "pkg:deb/"), "control: the dpkg reader ran and claimed a file");
    assert!(has(&run.cdx, core), "{:?}", purls(&run.cdx));
    assert_eq!(prop(&run.cdx["metadata"], "waybill:binary-scan-skipped-test-inputs"), None);
    // Control: the same tree without the database skips it.
    let (_t, plain) = tree(test_input_dir_tree);
    let run = scan(&plain, How::default());
    assert!(!has(&run.cdx, core));
    assert_eq!(prop(&run.cdx["metadata"], "waybill:binary-scan-skipped-test-inputs"), Some("1"));
}
