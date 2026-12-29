//! Spec 1707 (#1898, #1891): a `requirements.txt` wildcard pin is not a
//! version, and an ELF package note's OS comes from the key its
//! specification defines (`os`, with `osVersion`), not from `distro`.
//!
//! Every expected file under `tests/fixtures/wildcard_pins_note_os/` was first
//! written at the base commit `3d943fbc`, before any production change
//! (`WAYBILL_UPDATE_WILDCARD_PINS_NOTE_OS=1`), so its diff shows exactly what
//! the change did. Fixtures are synthetic.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

use crate::common;
use crate::corpus_harness_195;

use std::path::{Path, PathBuf};
use std::process::Command;

use corpus_harness_195::layer2_golden::mask_nondeterministic;
use serde_json::Value;

const P: &str = "opt/waybill-fixture";

fn put(root: &Path, rel: &str, bytes: &[u8]) {
    let path = root.join(rel);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, bytes).unwrap();
}

// ---------------------------------------------------------------------
// Builders
// ---------------------------------------------------------------------

/// An ELF64 with one extra section `name`. Copied from
/// `tests/binary_kind_technique.rs::elf_with_section`.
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

/// An ELF whose `.note.package` (UAPI.8: owner `FDO`, type `0xcafe1a7e`)
/// carries `json` as its payload.
fn package_note(json: &str) -> Vec<u8> {
    let mut note = Vec::new();
    note.extend_from_slice(&4u32.to_le_bytes());
    note.extend_from_slice(&(json.len() as u32).to_le_bytes());
    note.extend_from_slice(&0xcafe_1a7e_u32.to_le_bytes());
    note.extend_from_slice(b"FDO\0");
    note.extend_from_slice(json.as_bytes());
    while note.len() % 4 != 0 {
        note.push(0);
    }
    elf_with_section(b".note.package", 7, &note)
}

/// A program at `bin/<name>` whose note names package `name` at `1.0-1`, of
/// `type`, with `os_keys` (a JSON fragment, possibly empty) added.
fn noted(root: &Path, ty: &str, name: &str, os_keys: &str) {
    let sep = if os_keys.is_empty() { "" } else { "," };
    let json = format!(r#"{{"type":"{ty}","name":"{name}","version":"1.0-1","architecture":"amd64"{sep}{os_keys}}}"#);
    put(root, &format!("{P}/bin/{name}"), &package_note(&json));
}

fn os_release(root: &Path, id: &str, version_id: &str) {
    put(root, "etc/os-release", format!("NAME=\"waybill fixture\"\nID={id}\nVERSION_ID=\"{version_id}\"\n").as_bytes());
}

// ---------------------------------------------------------------------
// Trees (tasks.md T002)
// ---------------------------------------------------------------------

/// Every declaration shape, data-model.md's exact-pin table.
const DECLARATIONS: [&str; 7] = [
    "waybill-fixture-a==3.13.*",
    "waybill-fixture-d == 1.*",
    "waybill-fixture-e==1.0.*,!=1.0.3",
    "waybill-fixture-b===1.0",
    "waybill-fixture-c==2.0",
    "waybill-fixture-r>=2,<3",
    "waybill-fixture-m==1.0 ; platform_release == \"5.*\"",
];

fn pins_tree(root: &Path) {
    put(root, "requirements.txt", (DECLARATIONS.join("\n") + "\n").as_bytes());
}

fn pins_pyproject_tree(root: &Path) {
    let deps: Vec<String> = DECLARATIONS.iter().map(|d| format!("{d:?}")).collect();
    let text = format!("[project]\nname = \"waybill-fixture-root\"\nversion = \"0.1.0\"\ndependencies = [{}]\n", deps.join(", "));
    put(root, "pyproject.toml", text.as_bytes());
}

fn notes_bare_tree(root: &Path) {
    noted(root, "deb", "waybill-fixture-os-version", r#""os":"ubuntu","osVersion":"24.04""#);
    noted(root, "deb", "waybill-fixture-os-only", r#""os":"ubuntu""#);
    noted(root, "deb", "waybill-fixture-os-and-distro", r#""os":"ubuntu","distro":"debian""#);
    noted(root, "deb", "waybill-fixture-distro-only", r#""distro":"debian""#);
    noted(root, "deb", "waybill-fixture-neither", "");
    noted(root, "rpm", "waybill-fixture-rpm", r#""os":"rhel","osVersion":"9""#);
    noted(root, "apk", "waybill-fixture-apk", r#""os":"wolfi""#);
    noted(root, "alpm", "waybill-fixture-alpm", r#""os":"arch""#);
    noted(root, "waybill-fixture-pm", "waybill-fixture-unknown-type", r#""os":"ubuntu""#);
}

fn notes_same_os_tree(root: &Path) {
    os_release(root, "ubuntu", "24.04");
    noted(root, "deb", "waybill-fixture-os-only", r#""os":"ubuntu""#);
    noted(root, "deb", "waybill-fixture-distro-only", r#""distro":"debian""#);
    noted(root, "deb", "waybill-fixture-neither", "");
}

fn notes_other_os_tree(root: &Path) {
    os_release(root, "debian", "12");
    noted(root, "deb", "waybill-fixture-os-only", r#""os":"ubuntu""#);
    noted(root, "deb", "waybill-fixture-neither", "");
}

/// Neither defect: an exact pin and an ELF with no note.
fn control_tree(root: &Path) {
    put(root, "requirements.txt", b"waybill-fixture-c==2.0\n");
    put(root, &format!("{P}/bin/waybill-fixture-plain"), &elf_with_section(b".comment", 1, b"GCC: (waybill fixture) 1.0\0"));
}

fn tree(build: impl Fn(&Path)) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("waybill-fixture-root");
    std::fs::create_dir_all(&root).unwrap();
    build(&root);
    (dir, root)
}

// ---------------------------------------------------------------------
// Scans (harness copied from tests/test_runner_evidence.rs)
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

fn scan(root: &Path) -> Run {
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
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/wildcard_pins_note_os")
}

fn updating() -> bool {
    std::env::var_os("WAYBILL_UPDATE_WILDCARD_PINS_NOTE_OS").is_some()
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

/// `compare`'s comparison of one run with `name`'s files.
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

/// Both pin trees match their baselines, and the two readers agree on every
/// exact pin. (Spec 2022: the agreement was a separate test that scanned
/// both trees again; it now reads these runs.)
fn s1707_pins_trees_and_both_readers_agree_on_exact_pins(runs: &Runs) {
    let req = &runs["pins"];
    compare_run("pins", req);
    let py = &runs["pins_pyproject"];
    compare_run("pins_pyproject", py);
    assert_no_wildcard_version(py);
    let pinned = |v: String| (v != "unresolved" && !v.is_empty()).then_some(v);
    for d in DECLARATIONS {
        let name = d.split(|c: char| "=<>!~ ".contains(c)).next().unwrap();
        assert_eq!(pinned(version_of(&req.cdx, name)), pinned(version_of(&py.cdx, name)), "{d}");
    }
}

fn s1707_notes_bare_tree(runs: &Runs) {
    compare_run("notes_bare", &runs["notes_bare"]);
}

fn s1707_notes_same_os_tree(runs: &Runs) {
    compare_run("notes_same_os", &runs["notes_same_os"]);
}

fn s1707_notes_other_os_tree(runs: &Runs) {
    compare_run("notes_other_os", &runs["notes_other_os"]);
}

/// The trees' runs, by baseline name: each tree is scanned once by
/// `the_shared_scans_pass_every_check`, and both its baseline and the checks
/// below that read that scan run against it.
type Runs = std::collections::BTreeMap<&'static str, Run>;

/// A baseline's name and the function that builds its tree.
type NamedTree = (&'static str, fn(&Path));

const SHARED: [NamedTree; 5] = [
    ("pins", pins_tree),
    ("pins_pyproject", pins_pyproject_tree),
    ("notes_bare", notes_bare_tree),
    ("notes_same_os", notes_same_os_tree),
    ("notes_other_os", notes_other_os_tree),
];

/// Spec 2022: the baselines above and the checks below, each formerly its own
/// test scanning the trees it reads, run against one scan of each tree; a
/// failure names every check that failed.
#[test]
fn the_shared_scans_pass_every_check() {
    let runs: Runs = SHARED
        .iter()
        .map(|(name, build)| {
            let (_dir, root) = tree(build);
            (*name, scan(&root))
        })
        .collect();
    common::checks::run(
        &runs,
        &[
            ("s1707_pins_trees_and_both_readers_agree_on_exact_pins", s1707_pins_trees_and_both_readers_agree_on_exact_pins),
            ("s1707_notes_bare_tree", s1707_notes_bare_tree),
            ("s1707_notes_same_os_tree", s1707_notes_same_os_tree),
            ("s1707_notes_other_os_tree", s1707_notes_other_os_tree),
            ("s1707_us1_a_wildcard_is_not_a_version", s1707_us1_a_wildcard_is_not_a_version),
            ("s1707_us2_the_note_os_names_the_namespace", s1707_us2_the_note_os_names_the_namespace),
        ],
    );
}

#[test]
fn s1707_control_tree_is_unchanged() {
    compare("control", control_tree);
}

// ---------------------------------------------------------------------
// Assertions
// ---------------------------------------------------------------------

/// (name, version, purl, properties) of one component.
type Component = (String, String, String, Vec<(String, String)>);

/// Every component, nested ones included.
fn components(cdx: &Value) -> Vec<Component> {
    fn walk(v: &Value, out: &mut Vec<Component>) {
        for c in v.as_array().into_iter().flatten() {
            let props = c["properties"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|p| (p["name"].as_str().unwrap_or("").to_string(), p["value"].as_str().unwrap_or("").to_string()))
                .collect();
            out.push((
                c["name"].as_str().unwrap_or("").to_string(),
                c["version"].as_str().unwrap_or("").to_string(),
                c["purl"].as_str().unwrap_or("").to_string(),
                props,
            ));
            walk(&c["components"], out);
        }
    }
    let mut out = Vec::new();
    walk(&cdx["components"], &mut out);
    out
}

fn version_of(cdx: &Value, name: &str) -> String {
    components(cdx).into_iter().find(|c| c.0 == name).unwrap_or_else(|| panic!("{name}")).1
}

/// The package URL of `name` in each format.
fn purls(run: &Run, name: &str) -> [String; 3] {
    let cdx = components(&run.cdx).into_iter().find(|c| c.0 == name).unwrap_or_else(|| panic!("{name}")).2;
    let spdx = run.spdx["packages"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["name"] == name)
        .and_then(|p| p["externalRefs"].as_array())
        .and_then(|r| r.iter().find(|r| r["referenceType"] == "purl"))
        .and_then(|r| r["referenceLocator"].as_str())
        .unwrap_or("")
        .to_string();
    let spdx3 = run.spdx3["@graph"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["name"] == name && e["type"] == "software_Package")
        .and_then(|e| e["software_packageUrl"].as_str())
        .unwrap_or("")
        .to_string();
    [cdx, spdx, spdx3]
}

/// SC-001: no emitted version contains `*` or starts with `=`.
fn assert_no_wildcard_version(run: &Run) {
    for (name, version, purl, _) in components(&run.cdx) {
        assert!(!version.contains('*') && !version.starts_with('='), "{name}: version {version:?}");
        assert!(!purl.contains('*'), "{name}: purl {purl}");
    }
}

/// US1: a wildcard is not a version; `===` is not a pin; the range is kept.
fn s1707_us1_a_wildcard_is_not_a_version(runs: &Runs) {
    let run = &runs["pins"];
    assert_no_wildcard_version(run);
    for name in ["waybill-fixture-a", "waybill-fixture-d", "waybill-fixture-e", "waybill-fixture-b", "waybill-fixture-r"] {
        assert_eq!(version_of(&run.cdx, name), "", "{name}");
        let c = components(&run.cdx).into_iter().find(|c| c.0 == name).unwrap();
        assert!(c.3.iter().any(|(k, _)| k == "waybill:requirement-ranges"), "{name} keeps its declared range");
        for p in purls(run, name) {
            assert_eq!(p, format!("pkg:pypi/{name}"), "{name}");
        }
    }
    assert_eq!(version_of(&run.cdx, "waybill-fixture-c"), "2.0");
    assert_eq!(version_of(&run.cdx, "waybill-fixture-m"), "1.0", "a `*` in a marker is not the operand");
}

/// A tree and its (note package name, expected purl) rows.
type NoteCase = (&'static str, Vec<(&'static str, String)>);

/// US2, contracts/document.md row by row: the note's OS names the namespace
/// and the `distro` qualifier, identically in all three formats (FR-008).
fn s1707_us2_the_note_os_names_the_namespace(runs: &Runs) {
    let q = "@1.0-1?arch=amd64";
    let cases: [NoteCase; 3] = [
        (
            "notes_bare",
            vec![
                ("waybill-fixture-os-version", format!("pkg:deb/ubuntu/waybill-fixture-os-version{q}&distro=ubuntu-24.04")),
                ("waybill-fixture-os-only", format!("pkg:deb/ubuntu/waybill-fixture-os-only{q}")),
                ("waybill-fixture-os-and-distro", format!("pkg:deb/ubuntu/waybill-fixture-os-and-distro{q}")),
                ("waybill-fixture-distro-only", format!("pkg:deb/debian/waybill-fixture-distro-only{q}")),
                ("waybill-fixture-neither", format!("pkg:deb/debian/waybill-fixture-neither{q}")),
                ("waybill-fixture-rpm", format!("pkg:rpm/redhat/waybill-fixture-rpm{q}&distro=redhat-9")),
                ("waybill-fixture-apk", format!("pkg:apk/wolfi/waybill-fixture-apk{q}")),
                ("waybill-fixture-alpm", format!("pkg:alpm/arch/waybill-fixture-alpm{q}")),
                ("waybill-fixture-unknown-type", "pkg:generic/waybill-fixture-unknown-type@1.0-1".to_string()),
            ],
        ),
        (
            "notes_same_os",
            vec![
                ("waybill-fixture-os-only", format!("pkg:deb/ubuntu/waybill-fixture-os-only{q}&distro=ubuntu-24.04")),
                ("waybill-fixture-distro-only", format!("pkg:deb/debian/waybill-fixture-distro-only{q}")),
                ("waybill-fixture-neither", format!("pkg:deb/ubuntu/waybill-fixture-neither{q}&distro=ubuntu-24.04")),
            ],
        ),
        (
            "notes_other_os",
            vec![
                ("waybill-fixture-os-only", format!("pkg:deb/ubuntu/waybill-fixture-os-only{q}")),
                ("waybill-fixture-neither", format!("pkg:deb/debian/waybill-fixture-neither{q}&distro=debian-12")),
            ],
        ),
    ];
    for (tree_name, rows) in cases {
        let run = &runs[tree_name];
        for (name, want) in rows {
            // The note's component carries the package name; the file's
            // component is named after the file and has a `file-sha256` purl.
            let got: Vec<String> = purls_of_note(run, name);
            assert_eq!(got, vec![want.clone(); 3], "{tree_name}: {name}");
        }
    }
}

/// The note component's package URL in CycloneDX, SPDX 2.3 and SPDX 3:
/// the one whose purl is not the file's own (`?file-sha256=`).
fn purls_of_note(run: &Run, name: &str) -> Vec<String> {
    let is_note = |p: &str| p.contains(&format!("/{name}@")) && !p.contains("file-sha256");
    let cdx = components(&run.cdx).into_iter().map(|c| c.2).find(|p| is_note(p)).unwrap_or_default();
    let spdx = run.spdx["packages"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|p| p["externalRefs"].as_array().into_iter().flatten())
        .filter(|r| r["referenceType"] == "purl")
        .filter_map(|r| r["referenceLocator"].as_str())
        .find(|p| is_note(p))
        .unwrap_or_default()
        .to_string();
    let spdx3 = run.spdx3["@graph"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|e| e["software_packageUrl"].as_str())
        .find(|p| is_note(p))
        .unwrap_or_default()
        .to_string();
    vec![cdx, spdx, spdx3]
}
