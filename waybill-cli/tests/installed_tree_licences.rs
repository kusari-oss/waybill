//! Spec 1713 (#1900, #1923, #1541): licences for installed trees, and the
//! document root for a TheRock install.
//!
//! - a package's `share/doc/<name>/` licence files become its declared
//!   licences: an SPDX header or a Debian machine-readable copyright file
//!   as SPDX ids, anything else as text under a `LicenseRef-`;
//! - a Homebrew formula's `license` stanza becomes its declared licence;
//! - a TheRock manifest at the scan root names the document root.
//!
//! Every expected file under `tests/fixtures/installed_tree_licences/` was
//! first written at the base commit `2fce5c36`, before any production
//! change (`WAYBILL_UPDATE_INSTALLED_TREE_LICENCES=1`). Fixtures are
//! synthetic; licence texts are written for the test.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

use crate::common;
use crate::corpus_harness_195;

use std::path::{Path, PathBuf};
use std::process::Command;

use corpus_harness_195::layer2_golden::mask_nondeterministic;
use serde_json::Value;

fn put(root: &Path, rel: &str, bytes: &[u8]) {
    let path = root.join(rel);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, bytes).unwrap();
}

fn text(root: &Path, rel: &str, s: &str) {
    put(root, rel, s.as_bytes());
}

/// A CMake package record at `<prefix>/lib/cmake/<name>/`, which the scan
/// turns into `pkg:generic/<name>@<version>`.
fn cmake_package(root: &Path, prefix: &str, name: &str, version: &str) {
    let p = if prefix.is_empty() { String::new() } else { format!("{prefix}/") };
    text(root, &format!("{p}lib/cmake/{name}/{name}-config-version.cmake"), &format!("set(PACKAGE_VERSION \"{version}\")\n"));
}

/// Licence texts, written for these tests.
const TEXT_A: &str = "Waybill fixture licence A\n\nPermission is granted to use this fixture for testing only.\n";
const TEXT_B: &str = "Waybill fixture licence B\n\nThis text differs from licence A.\n";
const NOTICE_A: &str = "Waybill fixture notice\n\nThis fixture bundles nothing.\n";

// ---------------------------------------------------------------------
// Trees (tasks.md T005)
// ---------------------------------------------------------------------

/// Plain-text licences: two packages with different texts, one with a
/// NOTICE too, and a third package sharing A's text (one reference).
fn doc_text_tree(root: &Path) {
    for (n, v) in [("waybill-fixture-a", "1.0.0"), ("waybill-fixture-b", "2.0.0"), ("waybill-fixture-e", "3.0.0")] {
        cmake_package(root, "", n, v);
    }
    text(root, "share/doc/waybill-fixture-a/LICENSE", TEXT_A);
    text(root, "share/doc/waybill-fixture-a/NOTICE", NOTICE_A);
    text(root, "share/doc/waybill-fixture-b/LICENSE.md", TEXT_B);
    text(root, "share/doc/waybill-fixture-e/COPYING", TEXT_A);
}

/// Licences that state their SPDX id: a header, a DEP-5 file, and a header
/// that is not a valid expression (falls back to text).
fn doc_ids_tree(root: &Path) {
    for (n, v) in [("waybill-fixture-h", "1.0.0"), ("waybill-fixture-d", "1.0.0"), ("waybill-fixture-x", "1.0.0")] {
        cmake_package(root, "", n, v);
    }
    text(root, "share/doc/waybill-fixture-h/LICENSE", "SPDX-License-Identifier: MIT\n\nWaybill fixture, MIT by header.\n");
    text(
        root,
        "share/doc/waybill-fixture-d/copyright",
        "Format: https://www.debian.org/doc/packaging-manuals/copyright-format/1.0/\nUpstream-Name: waybill-fixture-d\n\nFiles: *\nCopyright: 2026 Waybill Fixture\nLicense: Apache-2.0\n",
    );
    text(root, "share/doc/waybill-fixture-x/LICENSE", "SPDX-License-Identifier: Not A Valid ( Expression\n\nWaybill fixture.\n");
}

/// Licence files that attach to nothing, each for its own reason.
fn doc_unmatched_tree(root: &Path) {
    // no-component
    text(root, "share/doc/waybill-fixture-proj/LICENSE", TEXT_A);
    // not-in-a-package-directory
    text(root, "share/doc/NOTICES.txt", NOTICE_A);
    // several-components: a CMake package and a Python package of one name
    cmake_package(root, "", "waybill-fixture-dup", "1.0.0");
    let site = "usr/lib/python3.12/site-packages";
    text(root, &format!("{site}/waybill_fixture_dup-2.0.0.dist-info/METADATA"), "Metadata-Version: 2.1\nName: waybill-fixture-dup\nVersion: 2.0.0\n");
    text(root, &format!("{site}/waybill_fixture_dup-2.0.0.dist-info/RECORD"), "waybill_fixture_dup-2.0.0.dist-info/METADATA,,\n");
    text(root, "share/doc/waybill-fixture-dup/LICENSE", TEXT_B);
    // not-utf8 and over-size-limit, on packages that exist
    cmake_package(root, "", "waybill-fixture-u", "1.0.0");
    put(root, "share/doc/waybill-fixture-u/LICENSE", b"Waybill fixture \xff\xfe licence\n");
    cmake_package(root, "", "waybill-fixture-big", "1.0.0");
    text(root, "share/doc/waybill-fixture-big/LICENSE", &"Waybill fixture licence line.\n".repeat(5000));
}

/// A bundled prefix: `lib/sysdeps/` holds its own package (a pkg-config
/// record, as the SDK's `mpfr`) and licence; a same-named Python package
/// outside the prefix has none. One directory matches its
/// package only when letter case is ignored.
fn doc_prefix_tree(root: &Path) {
    // As the SDK's `lib/rocm_sysdeps/…/mpfr.pc`: a pkg-config record.
    text(root, "lib/sysdeps/lib/pkgconfig/waybill-fixture-z.pc", "Name: waybill-fixture-z\nDescription: waybill fixture\nVersion: 2.0.0\n");
    text(root, "lib/sysdeps/share/doc/waybill-fixture-z/COPYING", TEXT_B);
    // A same-named package outside the prefix, from another reader. (The
    // prefix is not named `vendor`: the shared walker skips directories of
    // that name.)
    let site = "usr/lib/python3.12/site-packages";
    text(root, &format!("{site}/waybill_fixture_z-1.0.0.dist-info/METADATA"), "Metadata-Version: 2.1\nName: waybill-fixture-z\nVersion: 1.0.0\n");
    text(root, &format!("{site}/waybill_fixture_z-1.0.0.dist-info/RECORD"), "waybill_fixture_z-1.0.0.dist-info/METADATA,,\n");
    cmake_package(root, "", "waybill-fixture-c", "1.0.0");
    text(root, "share/doc/Waybill-Fixture-C/LICENSE", TEXT_A);
}

/// A package that already has a declared licence keeps it.
fn doc_already_tree(root: &Path) {
    let site = "usr/lib/python3.12/site-packages";
    text(
        root,
        &format!("{site}/waybill_fixture_pkg-1.2.3.dist-info/METADATA"),
        "Metadata-Version: 2.4\nName: waybill-fixture-pkg\nVersion: 1.2.3\nLicense-Expression: MIT\n",
    );
    text(root, &format!("{site}/waybill_fixture_pkg-1.2.3.dist-info/RECORD"), "waybill_fixture_pkg-1.2.3.dist-info/METADATA,,\n");
    text(root, "share/doc/waybill-fixture-pkg/LICENSE", TEXT_B);
}

const DEBIAN: &str = "ID=debian\nVERSION_ID=12\nNAME=\"Debian GNU/Linux\"\n";
const DPKG_STATUS: &str = "Package: waybill-fixture-deb\nStatus: install ok installed\nVersion: 1.2.3-1\nArchitecture: amd64\nMaintainer: Waybill Fixture <fixture@example.invalid>\nDescription: waybill fixture\n\nPackage: waybill-fixture-deb-dep\nStatus: install ok installed\nVersion: 0.5-2\nArchitecture: amd64\nMaintainer: Waybill Fixture <fixture@example.invalid>\nDescription: waybill fixture dependency\n";

/// dpkg owns its `copyright`. A second package's doc directory is a
/// symlink to the first's, as Debian does, so its file is claimed only
/// after resolving the link.
fn doc_dpkg_tree(root: &Path) {
    text(root, "etc/os-release", DEBIAN);
    text(root, "var/lib/dpkg/status", DPKG_STATUS);
    text(root, "var/lib/dpkg/info/waybill-fixture-deb.list", "/usr/share/doc/waybill-fixture-deb\n/usr/share/doc/waybill-fixture-deb/copyright\n");
    text(root, "var/lib/dpkg/info/waybill-fixture-deb-dep.list", "/usr/share/doc/waybill-fixture-deb-dep\n");
    text(
        root,
        "usr/share/doc/waybill-fixture-deb/copyright",
        "Format: https://www.debian.org/doc/packaging-manuals/copyright-format/1.0/\nUpstream-Name: waybill-fixture-deb\n\nFiles: *\nCopyright: 2026 Waybill Fixture\nLicense: GPL-2.0-or-later\n",
    );
    std::os::unix::fs::symlink("waybill-fixture-deb", root.join("usr/share/doc/waybill-fixture-deb-dep")).unwrap();
}

/// An unlisted symlink file pointing at a dpkg-owned licence file. The
/// shared walker reports files under their directory's canonical path, and
/// dpkg claims each listed path with its canonical form, so a symlinked
/// directory is already recognised on both sides (`doc_dpkg_tree`, where
/// mutation (o) survived). What only the resolved comparison in `collect`
/// recognises (FR-010) is a link file no list names, such as one made after
/// installation: it is the target package's file, not new evidence.
fn doc_dpkg_unlisted_link_tree(root: &Path) {
    text(root, "etc/os-release", DEBIAN);
    text(root, "var/lib/dpkg/status", DPKG_STATUS);
    text(root, "var/lib/dpkg/info/waybill-fixture-deb.list", "/usr/share/doc/waybill-fixture-deb\n/usr/share/doc/waybill-fixture-deb/copyright\n");
    text(root, "var/lib/dpkg/info/waybill-fixture-deb-dep.list", "/usr/share/doc/waybill-fixture-deb-dep\n");
    text(
        root,
        "usr/share/doc/waybill-fixture-deb/copyright",
        "Format: https://www.debian.org/doc/packaging-manuals/copyright-format/1.0/\nUpstream-Name: waybill-fixture-deb\n\nFiles: *\nCopyright: 2026 Waybill Fixture\nLicense: GPL-2.0-or-later\n",
    );
    std::fs::create_dir_all(root.join("usr/share/doc/waybill-fixture-deb-dep")).unwrap();
    std::os::unix::fs::symlink("../waybill-fixture-deb/copyright", root.join("usr/share/doc/waybill-fixture-deb-dep/copyright")).unwrap();
}

/// One keg per Homebrew `license` form (contracts/homebrew-licence.md).
fn brew_forms_tree(root: &Path) {
    let keg = |f: &str, rb: Option<&str>| {
        let dir = format!("opt/homebrew/Cellar/{f}/1.0.0");
        text(root, &format!("{dir}/INSTALL_RECEIPT.json"), r#"{"source": {"tap": "homebrew/core"}}"#);
        if let Some(rb) = rb {
            text(root, &format!("{dir}/.brew/{f}.rb"), rb);
        }
    };
    let formula = |f: &str, body: &str| {
        let class: String = f.split('-').map(|w| w[..1].to_uppercase() + &w[1..]).collect();
        format!("class {class} < Formula\n  desc \"waybill fixture\"\n  homepage \"https://example.invalid/\"\n  url \"https://example.invalid/{f}-1.0.0.tar.gz\"\n{body}\n  def install\n    bin.install \"x\"\n  end\nend\n")
    };
    keg("waybill-fixture-string", Some(&formula("waybill-fixture-string", "  license \"MIT\"")));
    keg("waybill-fixture-anyof", Some(&formula("waybill-fixture-anyof", "  license any_of: [\"LGPL-3.0-or-later\", \"GPL-2.0-or-later\"]")));
    keg("waybill-fixture-allof", Some(&formula("waybill-fixture-allof", "  license all_of: [\"MIT\", \"BSD-3-Clause\"]")));
    keg(
        "waybill-fixture-nested",
        Some(&formula(
            "waybill-fixture-nested",
            "  license all_of: [\n    { any_of: [\"GPL-2.0-or-later\", \"LGPL-3.0-or-later\"] }, # lib\n    \"BSD-2-Clause\", # tools\n    any_of: [\"CC0-1.0\", \"MIT\"], # data\n  ]",
        )),
    );
    keg("waybill-fixture-with", Some(&formula("waybill-fixture-with", "  license \"GPL-3.0-or-later\" => { with: \"GCC-exception-3.1\" }")));
    keg("waybill-fixture-symbol", Some(&formula("waybill-fixture-symbol", "  license :public_domain")));
    keg("waybill-fixture-none", Some(&formula("waybill-fixture-none", "")));
    keg(
        "waybill-fixture-block",
        Some(&formula("waybill-fixture-block", "  on_macos do\n    license \"MIT\"\n  end")),
    );
    keg("waybill-fixture-enum", Some(&formula("waybill-fixture-enum", "  license \"HPND-export2-US\"")));
    keg("waybill-fixture-norb", None);
}

const MANIFEST: &str = r#"{
  "the_rock_commit": "1111111111111111111111111111111111111111",
  "github_job": "waybill-fixture-job",
  "github_run_id": "1",
  "rocm_package_version": "9.9.0a20260101",
  "rocm_version": "9.9.0",
  "submodules": [
    {"submodule_name": "waybill-fixture-base", "submodule_path": "base/waybill-fixture-base",
     "submodule_url": "https://github.com/waybill-fixture/waybill-fixture-base.git",
     "pin_sha": "2222222222222222222222222222222222222222", "patches": []}
  ],
  "flags": {}
}
"#;

/// A TheRock manifest at the scan root, with one installed package.
fn therock_root_tree(root: &Path) {
    text(root, "share/therock/therock_manifest.json", MANIFEST);
    cmake_package(root, "", "waybill-fixture-base", "1.0.0");
}

/// The same manifest below the scan root: it does not name the root.
fn therock_nested_tree(root: &Path) {
    text(root, "opt/sdk/share/therock/therock_manifest.json", MANIFEST);
    cmake_package(root, "opt/sdk", "waybill-fixture-base", "1.0.0");
}

/// No input this spec reads (FR-016 control).
fn no_inputs_tree(root: &Path) {
    text(root, "app/Cargo.toml", "[package]\nname = \"waybill-fixture-app\"\nversion = \"0.1.0\"\nedition = \"2021\"\n");
    text(root, "app/Cargo.lock", "version = 3\n\n[[package]]\nname = \"waybill-fixture-app\"\nversion = \"0.1.0\"\n");
}

fn tree(build: impl Fn(&Path)) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("waybill-fixture-root");
    std::fs::create_dir_all(&root).unwrap();
    build(&root);
    // Spec 2017: the profile writes a versionless file's time as its version.
    common::pin_mtimes(&root);
    (dir, root)
}

// ---------------------------------------------------------------------
// Scans (harness copied from tests/bsi_sha512_deployable_hash.rs)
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
        .env_remove("WAYBILL_PROFILE")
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
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/installed_tree_licences")
}

fn updating() -> bool {
    std::env::var_os("WAYBILL_UPDATE_INSTALLED_TREE_LICENCES").is_some()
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

/// Scans `build`'s tree twice with `extra`, requires the results identical,
/// and compares them with `name`'s files: the three documents, the warnings
/// and the exit status.
fn compare(name: &str, build: impl Fn(&Path), extra: &[&str]) -> Run {
    let (_dir, root) = tree(build);
    let run = scan_with(&root, extra);
    compare_run(name, &run);
    run
}

/// `compare`'s comparison of one scan with `name`'s files.
fn compare_run(name: &str, run: &Run) {
    // Spec 2022 D2: one scan; the saved baseline is the repeat check.
    let docs = documents(run);
    assert!(run.written, "{name}: no document written: {}", run.stderr);
    check(&format!("{name}.status.txt"), &docs[4]);
    check(&format!("{name}.warnings.txt"), &docs[3]);
    for (s, d) in ["cdx.json", "spdx.json", "spdx3.json"].iter().zip(&docs) {
        check(&format!("{name}.{s}"), d);
    }
}

/// A tree and one scan of it, kept until the checks have read them.
struct TreeRun {
    _d: tempfile::TempDir,
    root: PathBuf,
    run: Run,
}

fn tree_run(build: impl Fn(&Path), extra: &[&str]) -> TreeRun {
    let (_d, root) = tree(build);
    let run = scan_with(&root, extra);
    TreeRun { _d, root, run }
}

// ---------------------------------------------------------------------
// Baselines
// ---------------------------------------------------------------------

macro_rules! baseline {
    ($($test:ident => $name:literal, $build:ident, $extra:expr;)*) => {
        $(
            #[test]
            fn $test() {
                compare($name, $build, $extra);
            }
        )*
    };
}

baseline! {
    s1713_no_inputs => "no_inputs", no_inputs_tree, &[];
}

// The other baselines are checks of the scans their semantic tests share
// (spec 2022): one scan per tree and mode.

fn s1713_doc_text(s: &DocText) {
    compare_run("doc_text", &s.text.run);
}

fn s1713_doc_text_concluded(s: &DocText) {
    compare_run("doc_text.concluded", &s.concluded);
}

fn s1713_doc_text_bsi(s: &DocText) {
    compare_run("doc_text.bsi", &s.bsi);
}

fn s1713_doc_ids(t: &TreeRun) {
    compare_run("doc_ids", &t.run);
}

fn s1713_doc_unmatched(t: &TreeRun) {
    compare_run("doc_unmatched", &t.run);
}

fn s1713_doc_prefix(t: &TreeRun) {
    compare_run("doc_prefix", &t.run);
}

fn s1713_doc_already(s: &Existing) {
    compare_run("doc_already", &s.already.run);
}

fn s1713_doc_dpkg(s: &Existing) {
    compare_run("doc_dpkg", &s.dpkg.run);
}

fn s1713_brew_forms(t: &TreeRun) {
    compare_run("brew_forms", &t.run);
}

fn s1713_therock_root(s: &Therock) {
    compare_run("therock_root", &s.root.run);
}

fn s1713_therock_root_named(s: &Therock) {
    compare_run("therock_root.named", &s.named);
}

fn s1713_therock_nested(s: &Therock) {
    compare_run("therock_nested", &s.nested.run);
}

// ---------------------------------------------------------------------
// Views
// ---------------------------------------------------------------------

fn cdx_component<'a>(run: &'a Run, name: &str) -> &'a Value {
    run.cdx["components"].as_array().unwrap().iter().find(|c| c["name"] == name).unwrap_or_else(|| panic!("no {name}"))
}

/// `(id or name, acknowledgement, url, text)` for each CycloneDX licence entry.
fn cdx_licences(c: &Value) -> Vec<(String, String, Option<String>, Option<String>)> {
    c["licenses"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|l| l.get("license"))
        .map(|l| {
            (
                l.get("id").or_else(|| l.get("name")).and_then(Value::as_str).unwrap().to_string(),
                l["acknowledgement"].as_str().unwrap().to_string(),
                l.get("url").and_then(Value::as_str).map(str::to_string),
                l.get("text").map(|t| t["content"].as_str().unwrap().to_string()),
            )
        })
        .collect()
}

fn spdx_package<'a>(run: &'a Run, name: &str) -> &'a Value {
    run.spdx["packages"].as_array().unwrap().iter().find(|p| p["name"] == name).unwrap_or_else(|| panic!("no {name}"))
}

fn extracted(run: &Run, id: &str) -> Option<String> {
    run.spdx["hasExtractedLicensingInfos"].as_array()?.iter().find(|e| e["licenseId"] == id).map(|e| e["extractedText"].as_str().unwrap().to_string())
}

fn spdx3_custom(run: &Run, id: &str) -> Option<String> {
    let idstring = id.strip_prefix("LicenseRef-").unwrap();
    run.spdx3["@graph"].as_array()?.iter().find(|e| e["type"] == "expandedlicensing_CustomLicense" && e["name"] == idstring).map(|e| e["simplelicensing_licenseText"].as_str().unwrap().to_string())
}

/// C264's value from CycloneDX `metadata.properties`, parsed.
fn coverage(run: &Run) -> Option<Value> {
    run.cdx["metadata"]["properties"].as_array()?.iter().find(|p| p["name"] == "waybill:licence-coverage").map(|p| serde_json::from_str(p["value"].as_str().unwrap()).unwrap())
}

/// Writes the three documents where `parity-check` reads them, and checks
/// the named rows pass (present in every format and equal).
fn assert_rows_pass(run: &Run, rows: &[&str]) {
    let dir = tempfile::tempdir().unwrap();
    for (name, doc) in [("waybill.cdx.json", &run.cdx), ("waybill.spdx.json", &run.spdx), ("waybill.spdx3.json", &run.spdx3)] {
        std::fs::write(dir.path().join(name), serde_json::to_vec(doc).unwrap()).unwrap();
    }
    common::parity::assert_rows_pass(dir.path(), rows);
}

// ---------------------------------------------------------------------
// US1 (T014)
// ---------------------------------------------------------------------

/// `doc_text_tree` scanned once by default, once with `--conclude-licenses`
/// and once under the BSI profile.
struct DocText {
    text: TreeRun,
    concluded: Run,
    bsi: Run,
}

#[test]
fn the_doc_text_scans_pass_every_check() {
    let text = tree_run(doc_text_tree, &[]);
    let concluded = scan_with(&text.root, &["--conclude-licenses"]);
    let bsi = scan_with(&text.root, &["--profile", "bsi-tr-03183"]);
    let scans = DocText { text, concluded, bsi };
    crate::common::checks::run(
        &scans,
        &[
            ("s1713_doc_text", s1713_doc_text),
            ("s1713_doc_text_concluded", s1713_doc_text_concluded),
            ("s1713_doc_text_bsi", s1713_doc_text_bsi),
            ("s1713_us1_text_licences_carry_their_text_and_file_in_every_format", s1713_us1_text_licences_carry_their_text_and_file_in_every_format),
            ("s1713_us1_concluded_only_by_the_operator", s1713_us1_concluded_only_by_the_operator),
            ("s1713_us1_output_is_schema_valid", doc_text_output_is_schema_valid),
        ],
    );
}

fn doc_text_output_is_schema_valid(s: &DocText) {
    s1713_us1_output_is_schema_valid(&s.text);
}

#[test]
fn the_doc_ids_scan_passes_every_check() {
    let t = tree_run(doc_ids_tree, &[]);
    crate::common::checks::run(
        &t,
        &[
            ("s1713_doc_ids", s1713_doc_ids),
            ("s1713_us1_stated_licences_become_spdx_ids", s1713_us1_stated_licences_become_spdx_ids),
            ("s1713_us1_output_is_schema_valid", s1713_us1_output_is_schema_valid),
        ],
    );
}

#[test]
fn the_doc_unmatched_scan_passes_every_check() {
    let t = tree_run(doc_unmatched_tree, &[]);
    crate::common::checks::run(
        &t,
        &[
            ("s1713_doc_unmatched", s1713_doc_unmatched),
            ("s1713_us1_unattached_files_are_reported_with_reasons", s1713_us1_unattached_files_are_reported_with_reasons),
            ("s1713_us1_output_is_schema_valid", s1713_us1_output_is_schema_valid),
        ],
    );
}

#[test]
fn the_doc_prefix_scan_passes_every_check() {
    let t = tree_run(doc_prefix_tree, &[]);
    crate::common::checks::run(
        &t,
        &[
            ("s1713_doc_prefix", s1713_doc_prefix),
            ("s1713_us1_a_prefix_and_letter_case", s1713_us1_a_prefix_and_letter_case),
            ("s1713_us1_output_is_schema_valid", s1713_us1_output_is_schema_valid),
        ],
    );
}

/// `doc_already_tree` and `doc_dpkg_tree`, each scanned once.
struct Existing {
    already: TreeRun,
    dpkg: TreeRun,
}

#[test]
fn the_existing_licence_scans_pass_every_check() {
    let scans = Existing { already: tree_run(doc_already_tree, &[]), dpkg: tree_run(doc_dpkg_tree, &[]) };
    crate::common::checks::run(
        &scans,
        &[
            ("s1713_doc_already", s1713_doc_already),
            ("s1713_doc_dpkg", s1713_doc_dpkg),
            ("s1713_us1_existing_licences_and_os_claims_are_left_alone", s1713_us1_existing_licences_and_os_claims_are_left_alone),
        ],
    );
}

/// Scenario 1, edge cases "several files" and "one text, one reference".
fn s1713_us1_text_licences_carry_their_text_and_file_in_every_format(s: &DocText) {
    let run = &s.text.run;
    let a = cdx_licences(cdx_component(run, "waybill-fixture-a"));
    let e = cdx_licences(cdx_component(run, "waybill-fixture-e"));
    assert_eq!(a.len(), 2);
    assert_eq!(a[0].2.as_deref(), Some("share/doc/waybill-fixture-a/LICENSE"));
    assert_eq!(a[0].3.as_deref(), Some(TEXT_A));
    assert_eq!(a[1].2.as_deref(), Some("share/doc/waybill-fixture-a/NOTICE"));
    assert_eq!(a[1].3.as_deref(), Some(NOTICE_A));
    assert_eq!(e[0].0, a[0].0, "identical bytes give one reference");
    for (id, _, _, text) in a.iter().chain(&e) {
        assert!(id.starts_with("LicenseRef-"), "{id}");
        assert_eq!(extracted(run, id), text.clone(), "SPDX 2.3 carries the text, not the placeholder");
        assert_eq!(spdx3_custom(run, id), text.clone(), "SPDX 3 carries the text");
    }
    assert!(a.iter().all(|l| l.1 == "declared"));
    assert_eq!(spdx_package(run, "waybill-fixture-a")["licenseDeclared"], format!("{} AND {}", a[0].0, a[1].0));
    assert_eq!(spdx_package(run, "waybill-fixture-a")["licenseConcluded"], "NOASSERTION", "FR-006");
    assert_eq!(coverage(run).unwrap(), serde_json::json!({"attached": 3, "unattributed": []}));
    assert_rows_pass(run, &["C263", "C264"]);
}

/// Scenarios 2–3 and an invalid header.
fn s1713_us1_stated_licences_become_spdx_ids(t: &TreeRun) {
    let run = &t.run;
    let h = cdx_licences(cdx_component(run, "waybill-fixture-h"));
    assert_eq!(h, vec![("MIT".into(), "declared".into(), Some("share/doc/waybill-fixture-h/LICENSE".into()), None)]);
    let d = cdx_licences(cdx_component(run, "waybill-fixture-d"));
    assert_eq!(d, vec![("Apache-2.0".into(), "declared".into(), Some("share/doc/waybill-fixture-d/copyright".into()), None)]);
    let x = cdx_licences(cdx_component(run, "waybill-fixture-x"));
    assert!(x[0].0.starts_with("LicenseRef-") && x[0].3.is_some(), "an invalid header is text: {x:?}");
    assert_rows_pass(run, &["C263", "C264"]);
}

/// Scenarios 4–5, `NOTICES.txt`, non-UTF-8, over the size limit.
fn s1713_us1_unattached_files_are_reported_with_reasons(t: &TreeRun) {
    let run = &t.run;
    for c in run.cdx["components"].as_array().unwrap() {
        assert!(c.get("licenses").is_none(), "{}", c["name"]);
    }
    let want = serde_json::json!({"attached": 0, "unattributed": [
        {"path": "share/doc/NOTICES.txt", "reason": "not-in-a-package-directory"},
        {"path": "share/doc/waybill-fixture-big/LICENSE", "reason": "over-size-limit"},
        {"path": "share/doc/waybill-fixture-dup/LICENSE", "reason": "several-components"},
        {"path": "share/doc/waybill-fixture-proj/LICENSE", "reason": "no-component"},
        {"path": "share/doc/waybill-fixture-u/LICENSE", "reason": "not-utf8"},
    ]});
    assert_eq!(coverage(run).unwrap(), want);
    assert_rows_pass(run, &["C264"]);
}

/// Scenario 6 and the letter-case rule (FR-003).
fn s1713_us1_a_prefix_and_letter_case(t: &TreeRun) {
    let run = &t.run;
    let comps = run.cdx["components"].as_array().unwrap();
    let z = |purl: &str| comps.iter().find(|c| c["purl"] == purl).unwrap();
    assert_eq!(cdx_licences(z("pkg:generic/waybill-fixture-z@2.0.0"))[0].2.as_deref(), Some("lib/sysdeps/share/doc/waybill-fixture-z/COPYING"));
    assert!(z("pkg:pypi/waybill-fixture-z@1.0.0").get("licenses").is_none(), "the package outside the prefix");
    assert_eq!(cdx_licences(cdx_component(run, "waybill-fixture-c"))[0].2.as_deref(), Some("share/doc/Waybill-Fixture-C/LICENSE"));
}

/// Scenario 7 (FR-008) and FR-010 (dpkg, including a symlinked doc directory).
fn s1713_us1_existing_licences_and_os_claims_are_left_alone(s: &Existing) {
    let run = &s.already.run;
    assert_eq!(cdx_licences(cdx_component(run, "waybill-fixture-pkg")).iter().map(|l| l.0.as_str()).collect::<Vec<_>>(), ["MIT"]);
    assert_eq!(
        coverage(run).unwrap()["unattributed"],
        serde_json::json!([{"path": "share/doc/waybill-fixture-pkg/LICENSE", "reason": "already-licensed"}])
    );
    let (root, run) = (&s.dpkg.root, &s.dpkg.run);
    assert!(coverage(run).is_none(), "both copyright files are dpkg's (one through a symlinked directory)");
    assert!(std::fs::symlink_metadata(root.join("usr/share/doc/waybill-fixture-deb-dep")).unwrap().file_type().is_symlink(), "control");
    let (_d, root) = tree(doc_dpkg_unlisted_link_tree);
    let run = &scan(&root);
    assert!(coverage(run).is_none(), "an unlisted link to dpkg's file is dpkg's");
    assert!(std::fs::symlink_metadata(root.join("usr/share/doc/waybill-fixture-deb-dep/copyright")).unwrap().file_type().is_symlink(), "control");
}

/// FR-006 and clarification 2: only the operator concludes.
fn s1713_us1_concluded_only_by_the_operator(s: &DocText) {
    let concluded = &s.concluded;
    let a = spdx_package(concluded, "waybill-fixture-a");
    assert_eq!(a["licenseConcluded"], a["licenseDeclared"]);
    let bsi = &s.bsi;
    assert_eq!(spdx_package(bsi, "waybill-fixture-a")["licenseConcluded"], "NOASSERTION");
    let cdx = cdx_licences(cdx_component(concluded, "waybill-fixture-a"));
    assert!(cdx.iter().filter(|l| l.1 == "concluded").all(|l| l.2.is_none() && l.3.is_none()), "{cdx:?}");
}

/// SC-007: schema validity of US1 output, for each of `doc_text_tree`,
/// `doc_ids_tree`, `doc_unmatched_tree` and `doc_prefix_tree`, checked
/// against that tree's shared scan.
fn s1713_us1_output_is_schema_valid(t: &TreeRun) {
    let (root, run) = (&t.root, &t.run);
    let errors = common::cdx_schema::cdx_validation_errors(&run.cdx);
    assert!(errors.is_empty(), "CycloneDX 1.6: {errors:?}");
    let run17 = scan_with(root, &["--cyclonedx-version", "1.7"]);
    let errors = common::cdx_schema::cdx17_validation_errors(&run17.cdx);
    assert!(errors.is_empty(), "CycloneDX 1.7: {errors:?}");
    let validator = common::workspace_root().join(".venv/spdx3-validate/bin/spdx3-validate");
    if !validator.exists() {
        assert!(std::env::var("WAYBILL_REQUIRE_SPDX3_VALIDATOR").ok().as_deref() != Some("1"));
        eprintln!("[installed_tree_licences] S1713-SPDX3-VALIDATOR-SKIPPED");
        return;
    }
    let out = tempfile::tempdir().unwrap();
    let doc = out.path().join("d.spdx3.json");
    std::fs::write(&doc, serde_json::to_vec(&run.spdx3).unwrap()).unwrap();
    let o = common::spdx3_validate::command(&validator).arg("--quiet").arg("-j").arg(&doc).output().unwrap();
    let text = format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
    assert!(o.status.success() && !text.contains("Violation of type"), "spdx3-validate:\n{text}");
}

// ---------------------------------------------------------------------
// US2 (T017)
// ---------------------------------------------------------------------

#[test]
fn the_brew_forms_scan_passes_every_check() {
    let t = tree_run(brew_forms_tree, &[]);
    crate::common::checks::run(
        &t,
        &[
            ("s1713_brew_forms", s1713_brew_forms),
            ("s1713_us2_formula_licences", s1713_us2_formula_licences),
        ],
    );
}

/// Scenarios 1–5, the keg without a source, and the #1928 exposure.
fn s1713_us2_formula_licences(t: &TreeRun) {
    let (root, run) = (&t.root, &t.run);
    let declared = |name: &str| spdx_package(run, name)["licenseDeclared"].as_str().unwrap().to_string();
    assert_eq!(declared("waybill-fixture-string"), "MIT");
    assert_eq!(declared("waybill-fixture-anyof"), "LGPL-3.0-or-later OR GPL-2.0-or-later");
    assert_eq!(declared("waybill-fixture-allof"), "MIT AND BSD-3-Clause");
    assert_eq!(declared("waybill-fixture-nested"), "(GPL-2.0-or-later OR LGPL-3.0-or-later) AND BSD-2-Clause AND (CC0-1.0 OR MIT)");
    assert_eq!(declared("waybill-fixture-with"), "GPL-3.0-or-later WITH GCC-exception-3.1");
    assert_eq!(declared("waybill-fixture-enum"), "HPND-export2-US");
    for none in ["waybill-fixture-symbol", "waybill-fixture-block", "waybill-fixture-none", "waybill-fixture-norb"] {
        assert_eq!(declared(none), "NOASSERTION", "{none}");
    }
    for name in ["waybill-fixture-string", "waybill-fixture-anyof"] {
        assert_eq!(spdx_package(run, name)["licenseConcluded"], "NOASSERTION", "FR-006");
    }
    assert_eq!(
        coverage(run).unwrap(),
        serde_json::json!({"attached": 0, "homebrew": {"absent": 1, "read": 9, "unread": [
            {"formula": "waybill-fixture-block", "reason": "unsupported-form"},
            {"formula": "waybill-fixture-symbol", "reason": "unsupported-form"},
        ]}, "unattributed": []})
    );
    assert_rows_pass(run, &["C264"]);
    // #1928: `HPND-export2-US` is in CycloneDX 1.7's licence list and not in
    // 1.6's. 1.7 validates; 1.6 is recorded, not asserted valid (SC-007).
    let run17 = scan_with(root, &["--cyclonedx-version", "1.7"]);
    let errors = common::cdx_schema::cdx17_validation_errors(&run17.cdx);
    assert!(errors.is_empty(), "CycloneDX 1.7: {errors:?}");
}

// ---------------------------------------------------------------------
// US3 (T020)
// ---------------------------------------------------------------------

/// `therock_root_tree` scanned by default and with an operator root, and
/// `therock_nested_tree` scanned by default.
struct Therock {
    root: TreeRun,
    named: Run,
    nested: TreeRun,
}

#[test]
fn the_therock_scans_pass_every_check() {
    let root = tree_run(therock_root_tree, &[]);
    let named = scan_with(&root.root, &["--root-name", "waybill-fixture-root"]);
    let nested = tree_run(therock_nested_tree, &[]);
    let scans = Therock { root, named, nested };
    crate::common::checks::run(
        &scans,
        &[
            ("s1713_therock_root", s1713_therock_root),
            ("s1713_therock_root_named", s1713_therock_root_named),
            ("s1713_therock_nested", s1713_therock_nested),
            ("s1713_us3_a_manifest_at_the_scan_root_names_the_release", s1713_us3_a_manifest_at_the_scan_root_names_the_release),
            ("s1713_us3_operator_root_and_nested_manifest", s1713_us3_operator_root_and_nested_manifest),
        ],
    );
}

/// Scenario 1 in all three formats. `rocm` is the only main module here, so
/// no root-selection record is written (none is at base either).
fn s1713_us3_a_manifest_at_the_scan_root_names_the_release(s: &Therock) {
    let run = &s.root.run;
    let rocm = "pkg:generic/rocm@9.9.0a20260101";
    let therock = "pkg:github/rocm/therock@1111111111111111111111111111111111111111";
    let vcs = "git+https://github.com/ROCm/TheRock@1111111111111111111111111111111111111111";
    assert_eq!(run.cdx["metadata"]["component"]["purl"], rocm);
    assert_eq!(run.cdx["metadata"]["component"]["externalReferences"], serde_json::json!([{"type": "vcs", "url": vcs}]));
    let deps = run.cdx["dependencies"].as_array().unwrap();
    assert!(deps.iter().any(|d| d["ref"] == rocm && d["dependsOn"].as_array().unwrap().iter().any(|t| t == therock)));
    let pkg = spdx_package(run, "rocm");
    assert_eq!(pkg["versionInfo"], "9.9.0a20260101");
    assert!(pkg["externalRefs"].as_array().unwrap().iter().any(|r| r["referenceType"] == "vcs" && r["referenceLocator"] == vcs));
    let described = run.spdx["documentDescribes"].as_array().unwrap();
    assert_eq!(described.len(), 1);
    assert_eq!(&described[0], &pkg["SPDXID"], "SPDX 2.3 describes rocm");
    let p3 = run.spdx3["@graph"].as_array().unwrap().iter().find(|e| e["name"] == "rocm").unwrap();
    assert_eq!(p3["software_sourceInfo"], vcs);
    let doc = run.spdx3["@graph"].as_array().unwrap().iter().find(|e| e["type"] == "SpdxDocument").unwrap();
    assert_eq!(doc["rootElement"], serde_json::json!([p3["spdxId"]]), "SPDX 3 root is rocm");
    // TheRock keeps its commit as its version (spec 1705).
    assert!(run.cdx["components"].as_array().unwrap().iter().any(|c| c["purl"] == therock && c["version"] == "1111111111111111111111111111111111111111"));
}

/// The rule against competing main modules: the record names it.
#[test]
fn s1713_us3_the_rule_is_recorded_when_main_modules_compete() {
    let (_d, root) = tree(|r: &Path| {
        therock_root_tree(r);
        text(r, "app/Cargo.toml", "[package]\nname = \"waybill-fixture-app\"\nversion = \"0.1.0\"\nedition = \"2021\"\n");
        text(r, "app/Cargo.lock", "version = 3\n\n[[package]]\nname = \"waybill-fixture-app\"\nversion = \"0.1.0\"\n");
    });
    let run = scan(&root);
    assert_eq!(run.cdx["metadata"]["component"]["purl"], "pkg:generic/rocm@9.9.0a20260101");
    let rec = run.cdx["metadata"]["properties"].as_array().unwrap().iter().find(|p| p["name"] == "waybill:root-selection-heuristic").unwrap();
    assert_eq!(rec["value"], r#"{"confidence":0.95,"heuristic":"therock-release"}"#);
}

/// Scenarios 2–3: an operator root wins and `rocm` is demoted; a nested
/// manifest names nothing.
fn s1713_us3_operator_root_and_nested_manifest(s: &Therock) {
    let run = &s.named;
    assert_eq!(run.cdx["metadata"]["component"]["name"], "waybill-fixture-root");
    let rocm = run.cdx["components"].as_array().unwrap().iter().find(|c| c["name"] == "rocm").unwrap();
    assert_eq!(rocm["type"], "library");
    assert!(rocm["properties"].as_array().unwrap().iter().any(|p| p["name"] == "waybill:demoted-from-main-module"));
    let run = &s.nested.run;
    assert!(run.cdx["components"].as_array().unwrap().iter().all(|c| c["name"] != "rocm"));
    assert_eq!(run.cdx["metadata"]["component"]["name"], "waybill-fixture-root");
}
