//! Spec 1700 (#1483 slice 3c-3): the file tier and the archive descent run
//! behind the cataloger interface, and the scan command calls neither.
//!
//! Every expected file under `tests/fixtures/file_tier_archive_catalogers/`
//! was written by this test at the base commit, before any production
//! change (`WAYBILL_UPDATE_FILE_TIER_BASELINE=1`). Predicted changes are in
//! `specs/1700-file-tier-archive-catalogers/measurements/predictions.md`.
//!
//! Trees and tars are written here with `waybill-fixture-*` names; binaries
//! are synthesized byte by byte. Scans run offline with an empty `PATH` and
//! a temporary `HOME`.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

use crate::common;
use crate::corpus_harness_195;

use std::path::{Path, PathBuf};
use std::process::Command;

use common::archives::{file, gzip, tar};
use common::installed_lib::elf_shared_lib;
use common::synthetic_image::{build_synthetic_image, ImageFile};
use corpus_harness_195::layer2_golden::mask_nondeterministic;
use serde_json::Value;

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

/// A shell script whose bytes depend on `tag`: the file tier's `ExecScript`
/// shape, and nothing any reader claims.
fn script(tag: &str) -> Vec<u8> {
    format!("#!/bin/sh\necho {tag}\n").into_bytes()
}

// ---------------------------------------------------------------------
// Trees
// ---------------------------------------------------------------------

const SCRIPT: &str = "bin/waybill-fixture-run";
const LIB: &str = "lib/libwaybill-fixture-free.so.1";

/// What the file tier sees, in each of its modes: an unclaimed script, a
/// binary the binary tier reports (so the de-duplication index has
/// something to match), two source files (`source-tree`), a script under
/// a build directory (skipped in a directory scan, #934) and one under an
/// excluded install prefix.
fn inventory_tree(root: &Path) {
    executable(root, SCRIPT, &script("waybill-fixture-run"));
    executable(root, LIB, &elf(LIB));
    put(root, "src/waybill_fixture.py", b"print('waybill-fixture')\n");
    put(root, "src/waybill_fixture.rs", b"fn main() {}\n");
    executable(root, "build/waybill-fixture-built", &script("waybill-fixture-built"));
    executable(root, "node_modules/waybill-fixture-x/run", &script("waybill-fixture-x"));
}

/// The members of the tar in `tar_members_tree`: a manifest a reader reads,
/// a binary the binary tier reports, and a script nothing claims.
fn bundle_members() -> Vec<common::archives::Member> {
    vec![
        file("requirements.txt", b"waybill-fixture-pylib==1.2.3\n"),
        file("bin/waybill-fixture-inner", &elf("waybill-fixture-inner")),
        file("bin/waybill-fixture-inner-run", &script("waybill-fixture-inner-run")),
    ]
}

/// A tree holding one gzip tar, plus an unclaimed script beside it.
fn tar_members_tree(root: &Path) {
    executable(root, SCRIPT, &script("waybill-fixture-run"));
    put(root, "dist/waybill-fixture-bundle.tar.gz", &gzip(&tar(&bundle_members())));
}

/// The same tar at the top of the tree, outside the build directories a
/// directory scan's file tier skips (`dist/` is one, #934): with the
/// binary tier off, no archive is found, and the file tier reports the tar
/// itself.
fn tar_top_tree(root: &Path) {
    executable(root, SCRIPT, &script("waybill-fixture-run"));
    put(root, "waybill-fixture-bundle.tar.gz", &gzip(&tar(&bundle_members())));
}

/// A tar inside a tar: with `--archive-max-depth 1` the inner one is not
/// opened.
fn tar_nested_tree(root: &Path) {
    let inner = tar(&[file("bin/waybill-fixture-deep-run", &script("waybill-fixture-deep-run"))]);
    let outer = tar(&[
        file("waybill-fixture-inner.tar", &inner),
        file("bin/waybill-fixture-mid-run", &script("waybill-fixture-mid-run")),
    ]);
    put(root, "dist/waybill-fixture-outer.tar", &outer);
}

/// A binary under a test-input directory of a source tree (#1524): the
/// binary tier skips it and lists it in C223, and the file tier must not
/// report it in its place except under `full`.
fn test_inputs_tree(root: &Path) {
    executable(root, SCRIPT, &script("waybill-fixture-run"));
    executable(root, "src/tests/Inputs/waybill-fixture-core", &elf("waybill-fixture-core"));
}

/// The image's files: an unclaimed script at the top and one under
/// `build/`, which an image scan inventories (#934).
fn image_files() -> Vec<ImageFile> {
    vec![
        ImageFile { path: "usr/bin/waybill-fixture-run", content: script("waybill-fixture-run") },
        ImageFile { path: "build/waybill-fixture-built", content: script("waybill-fixture-built") },
    ]
}

// ---------------------------------------------------------------------
// Scans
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

/// What is scanned.
#[derive(Clone, Copy)]
enum Target<'a> {
    Path(&'a Path),
    Image(&'a Path),
}

/// How one scan is run.
#[derive(Clone, Copy, Default)]
struct How<'a> {
    /// Extra arguments after the scan's own.
    extra: &'a [&'a str],
    /// Environment variables set for the scan.
    env: &'a [(&'a str, &'a str)],
}

const fn with(extra: &'static [&'static str]) -> How<'static> {
    How { extra, env: &[] }
}

fn scan(target: Target<'_>, how: How<'_>) -> Run {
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
        // CI sets these; an error would then carry a stack backtrace.
        .env_remove("RUST_BACKTRACE")
        .env_remove("RUST_LIB_BACKTRACE")
        .env("PATH", out.path())
        .envs(how.env.iter().copied())
        .arg("--offline")
        .args(["sbom", "scan"]);
    let mut masks = Vec::new();
    match target {
        Target::Path(root) => {
            cmd.arg("--path").arg(root);
            // Each spelling with and without its leading `/`: the
            // `waybill:exclude-path` record stores an absolute pattern
            // stripped of it. The real path first, so a given path that is
            // a suffix of it (macOS: `/var` under `/private/var`) does not
            // mask half of it.
            for path in [std::fs::canonicalize(root).unwrap(), root.to_path_buf()] {
                let text = path.to_str().unwrap().to_string();
                masks.push(text.clone());
                masks.push(text.trim_start_matches('/').to_string());
            }
        }
        Target::Image(image) => {
            cmd.arg("--image").arg(image);
        }
    }
    let o = cmd
        .arg("--no-deep-hash")
        .args(["--root-name", "waybill-fixture-root", "--root-version", "1"])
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

/// The scan root and the archive scratch directory, masked.
fn masked(masks: &[String], line: &str) -> String {
    let mut line = line.to_string();
    for m in masks {
        line = line.replace(m.as_str(), "<root>");
    }
    mask_archive_scratch(&line)
}

fn mask_archive_scratch(line: &str) -> String {
    const MARK: &str = "waybill-archives-";
    let Some(at) = line.find(MARK) else { return line.to_string() };
    let start = line[..at].rfind(|c: char| c.is_whitespace() || c == '"').map_or(0, |i| i + 1);
    let end = line[at..].find('/').map_or(line.len(), |i| at + i);
    format!("{}<archives>{}", &line[..start], &line[end..])
}

fn stable(run: &Run, doc: &Value) -> String {
    let mut v = mask_nondeterministic(doc);
    if let Some(meta) = v.get_mut("metadata").and_then(Value::as_object_mut) {
        meta.remove("tools");
    }
    let text = serde_json::to_string_pretty(&v).unwrap() + "\n";
    text.lines().map(|l| masked(&run.masks, l)).collect::<Vec<_>>().join("\n") + "\n"
}

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/file_tier_archive_catalogers")
}

fn updating() -> bool {
    std::env::var_os("WAYBILL_UPDATE_FILE_TIER_BASELINE").is_some()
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

/// Scans once (spec 2022 D2: the saved baseline is the repeat check), requires
/// the three formats to hold the same packages, and compares the documents, the
/// warnings and the exit status with the saved baseline.
fn compare(name: &str, target: Target<'_>, how: How<'_>) -> Run {
    let run = scan(target, how);
    baselines(name, &run);
    run
}

/// What [`compare`] checks of its scan.
fn baselines(name: &str, run: &Run) {
    assert!(run.written, "{name}: no document was written: {}", run.stderr);
    let docs = documents(run);
    assert_same_packages(name, run);
    for (s, d) in ["cdx.json", "spdx.json", "spdx3.json", "warnings.txt", "status.txt"].iter().zip(&docs) {
        check(&format!("{name}.{s}"), d);
    }
}

fn case(name: &str, build: impl Fn(&Path), how: How<'_>) -> Run {
    let (_dir, root) = tree(build);
    compare(name, Target::Path(&root), how)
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

/// The names of the CycloneDX components the file tier reported (C91).
fn file_tier_names(doc: &Value) -> Vec<String> {
    let mut v: Vec<String> = components(doc)
        .iter()
        .filter(|c| prop(c, "waybill:component-tier") == Some("file"))
        .filter_map(|c| c["name"].as_str().map(str::to_string))
        .collect();
    v.sort();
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
// Baselines (User Story 1)
// ---------------------------------------------------------------------

macro_rules! baseline {
    ($test:ident, $name:literal, $build:expr, $how:expr) => {
        #[test]
        fn $test() {
            case($name, $build, $how);
        }
    };
}

// Spec 2022: the five `inventory-*` baselines and `tar-members` and
// `tar-members-orphan` are checks of the shared scans below, which the tests
// of what each mode reports read too.
baseline!(tree_tar_members_full, "tar-members-full", tar_members_tree, with(&["--file-inventory", "full"]));
baseline!(tree_tar_over_bytes, "tar-over-bytes", tar_members_tree, with(&["--archive-max-bytes", "16"]));
baseline!(tree_tar_over_members, "tar-over-members", tar_members_tree, with(&["--archive-max-members", "1"]));
baseline!(tree_tar_budget_zero, "tar-budget-zero", tar_members_tree, with(&["--archive-max-bytes", "0"]));
baseline!(tree_tar_nested, "tar-nested", tar_nested_tree, How::default());
baseline!(tree_tar_nested_too_deep, "tar-nested-too-deep", tar_nested_tree, with(&["--archive-max-depth", "1"]));
baseline!(tree_test_inputs_orphan, "test-inputs-orphan", test_inputs_tree, with(&["--file-inventory", "orphan"]));
baseline!(tree_test_inputs_full, "test-inputs-full", test_inputs_tree, with(&["--file-inventory", "full"]));
baseline!(tree_no_binary_scan_all_tar, "no-binary-scan-all-tar", tar_members_tree, with(&["--no-binary-scan=all"]));
baseline!(tree_no_package_db_tar, "no-package-db-tar", tar_members_tree, with(&["--no-package-db"]));
baseline!(tree_tar_top_orphan, "tar-top-orphan", tar_top_tree, with(&["--file-inventory", "orphan"]));
baseline!(tree_no_binary_scan_all_tar_top, "no-binary-scan-all-tar-top", tar_top_tree, with(&["--no-binary-scan=all"]));

/// `--exclude-path` naming the scan root: the file tier is skipped.
#[test]
fn tree_root_excluded_orphan() {
    let (_d, root) = tree(inventory_tree);
    let real = std::fs::canonicalize(&root).unwrap();
    let pattern = real.to_str().unwrap().to_string();
    let extra = ["--file-inventory", "orphan", "--exclude-path", pattern.as_str()];
    compare("root-excluded-orphan", Target::Path(&root), How { extra: &extra, env: &[] });
}

/// No scratch directory for the descent (`TMPDIR` read-only): the tar is
/// listed in C252 as `unreadable`, and the descent's warning is the only
/// one (`measurements/losses.md`).
#[test]
fn tree_no_scratch() {
    use std::os::unix::fs::PermissionsExt;
    let (dir, root) = tree(tar_members_tree);
    let ro = dir.path().join("read-only-tmp");
    std::fs::create_dir(&ro).unwrap();
    std::fs::set_permissions(&ro, std::fs::Permissions::from_mode(0o500)).unwrap();
    let ro_text = std::fs::canonicalize(&ro).unwrap().to_str().unwrap().to_string();
    let env = [("TMPDIR", ro_text.as_str())];
    let run_once = || {
        let mut run = scan(Target::Path(&root), How { extra: &[], env: &env });
        for w in &mut run.warnings {
            *w = w.replace(&ro_text, "<tmpdir>");
        }
        run
    };
    let run = run_once();
    assert!(run.written, "{}", run.stderr);
    let docs = documents(&run);
    assert_eq!(docs, documents(&run_once()), "two scans of one tree differ");
    assert_same_packages("no-scratch", &run);
    assert_eq!(run.warnings.len(), 1, "{:?}", run.warnings);
    assert!(run.warnings[0].contains("no scratch directory for archives"), "{:?}", run.warnings);
    assert_eq!(
        prop(&run.cdx["metadata"], "waybill:archives-not-opened"),
        Some(r#"[{"compression":"gzip","format":"tar","path":"dist/waybill-fixture-bundle.tar.gz","reason":"unreadable"}]"#)
    );
    for (s, d) in ["cdx.json", "spdx.json", "spdx3.json", "warnings.txt", "status.txt"].iter().zip(&docs) {
        check(&format!("no-scratch.{s}"), d);
    }
    std::fs::set_permissions(&ro, std::fs::Permissions::from_mode(0o700)).unwrap();
}

/// An image rootfs scan: `build/` is inventoried (#934).
#[test]
fn tree_rootfs_orphan() {
    let (_keep, image) = build_synthetic_image(&image_files());
    compare("rootfs-orphan", Target::Image(&image), with(&["--file-inventory", "orphan"]));
}

#[test]
fn repo_report_on_the_tar_members_tree() {
    let (_d, root) = tree(tar_members_tree);
    let out = repo_report(&root);
    assert_eq!(out, repo_report(&root), "two reports of one tree differ");
    check("tar-members.repo-report.txt", &out);
}

/// `--file-inventory-source-shapes` without `source-tree` is an error and
/// writes no document. Saved: the lines that are not log lines, and the
/// exit status.
fn an_invalid_flag_pair_is_an_error(s: &Inventory) {
    let root = &s.root;
    let run = scan(Target::Path(root), with(&["--file-inventory", "orphan", "--file-inventory-source-shapes", "py"]));
    assert!(!run.written, "a document was written");
    let error: Vec<&str> = run
        .stderr
        .lines()
        .filter(|l| !l.trim().is_empty() && ![" INFO ", " WARN ", " DEBUG ", " ERROR "].iter().any(|m| l.contains(m)))
        .collect();
    assert!(!error.is_empty(), "control: the error is printed");
    check("invalid-flag-pair.stderr.txt", &(error.join("\n") + "\n"));
    check("invalid-flag-pair.status.txt", &format!("{}\n", run.status));
    // Spec 1700 (D5, predicted): the pair is refused before the scan runs.
    // At the base commit the whole scan ran first (21 INFO lines).
    assert!(!run.stderr.contains("shared walker completed"), "the scan ran before the error:\n{}", run.stderr);
    // Control: a valid scan of the same tree logs the walk.
    let valid = &s.orphan;
    assert!(valid.stderr.contains("shared walker completed"), "control: the line is logged");
}

/// An unknown `--file-inventory` value is refused before the scan, with
/// the text it has always had.
#[test]
fn an_unknown_mode_is_an_error() {
    let (_d, root) = tree(inventory_tree);
    let run = scan(Target::Path(&root), with(&["--file-inventory", "sideways"]));
    assert!(!run.written);
    assert_eq!(run.status, 1);
    assert!(
        run.stderr.contains(r#"--file-inventory expects one of: off, orphan, full, source-tree (got: "sideways")"#),
        "{}",
        run.stderr
    );
    assert!(!run.stderr.contains("shared walker completed"), "the scan ran before the error");
}

// ---------------------------------------------------------------------
// What each baseline shows (checked on the documents themselves, so a
// baseline that shows nothing fails here rather than passing by matching)
// ---------------------------------------------------------------------

fn the_modes_report_what_they_should(s: &Inventory) {
    let names = |run: &Run| file_tier_names(&run.cdx);
    assert!(names(&s.off).is_empty());
    let orphan = names(&s.orphan);
    assert!(orphan.iter().any(|n| n.contains("waybill-fixture-run")), "{orphan:?}");
    assert!(!orphan.iter().any(|n| n.contains("waybill-fixture-built")), "a build directory was walked: {orphan:?}");
    assert!(!orphan.iter().any(|n| n.contains("libwaybill-fixture-free")), "a reported binary was reported again: {orphan:?}");
    let full = names(&s.full);
    assert!(full.iter().any(|n| n.contains("libwaybill-fixture-free")), "full de-duplicates: {full:?}");
    let source = names(&s.source);
    assert!(source.iter().any(|n| n.ends_with(".py")) && source.iter().any(|n| n.ends_with(".rs")), "{source:?}");
    let restricted = names(&s.restricted);
    assert!(restricted.iter().any(|n| n.ends_with(".py")) && !restricted.iter().any(|n| n.ends_with(".rs")), "{restricted:?}");
}

/// The inventory tree, and its scan in each `--file-inventory` mode.
struct Inventory {
    root: PathBuf,
    off: Run,
    orphan: Run,
    full: Run,
    source: Run,
    restricted: Run,
    _dir: tempfile::TempDir,
}

fn tree_inventory_off(s: &Inventory) {
    baselines("inventory-off", &s.off);
}

fn tree_inventory_orphan(s: &Inventory) {
    baselines("inventory-orphan", &s.orphan);
}

fn tree_inventory_full(s: &Inventory) {
    baselines("inventory-full", &s.full);
}

fn tree_inventory_source_tree(s: &Inventory) {
    baselines("inventory-source-tree", &s.source);
}

fn tree_inventory_source_tree_restricted(s: &Inventory) {
    baselines("inventory-source-tree-restricted", &s.restricted);
}

/// Spec 2022: the five inventory baselines, the modes test and the invalid
/// flag pair's control, which made the same scans between them, share one
/// scan per mode; a failure names every check that failed.
#[test]
fn the_inventory_scans_pass_every_check() {
    let (dir, root) = tree(inventory_tree);
    let at = |extra: &'static [&'static str]| scan(Target::Path(&root), with(extra));
    let (off, orphan, full, source, restricted) = (
        at(&["--file-inventory", "off"]),
        at(&["--file-inventory", "orphan"]),
        at(&["--file-inventory", "full"]),
        at(&["--file-inventory", "source-tree"]),
        at(&["--file-inventory", "source-tree", "--file-inventory-source-shapes", "py"]),
    );
    let s = Inventory { root, off, orphan, full, source, restricted, _dir: dir };
    crate::common::checks::run(
        &s,
        &[
            ("tree_inventory_off", tree_inventory_off),
            ("tree_inventory_orphan", tree_inventory_orphan),
            ("tree_inventory_full", tree_inventory_full),
            ("tree_inventory_source_tree", tree_inventory_source_tree),
            ("tree_inventory_source_tree_restricted", tree_inventory_source_tree_restricted),
            ("an_invalid_flag_pair_is_an_error", an_invalid_flag_pair_is_an_error),
            ("the_modes_report_what_they_should", the_modes_report_what_they_should),
        ],
    );
}

/// The member's script is reported by the file tier inside the archive;
/// the member's binary, which the binary tier reports, is not reported
/// again (D6 in miniature).
fn an_archive_members_file_tier_runs_against_the_members_own_components(s: &TarMembers) {
    let run = &s.orphan;
    let names = file_tier_names(&run.cdx);
    assert!(names.iter().any(|n| n.contains("waybill-fixture-inner-run")), "{names:?}");
    assert!(!names.iter().any(|n| n.ends_with("waybill-fixture-inner")), "the member's binary was reported twice: {names:?}");
    assert!(has(&run.cdx, "pkg:pypi/waybill-fixture-pylib"), "control: the member's manifest was read");
    // Control: with the file inventory off, the member's script is absent.
    let off = file_tier_names(&s.off.cdx);
    assert!(!off.iter().any(|n| n.contains("waybill-fixture-inner-run")), "{off:?}");
}

/// The tar-members tree's scans with the file inventory off and `orphan`.
struct TarMembers {
    off: Run,
    orphan: Run,
}

fn tree_tar_members(s: &TarMembers) {
    baselines("tar-members", &s.off);
}

fn tree_tar_members_orphan(s: &TarMembers) {
    baselines("tar-members-orphan", &s.orphan);
}

/// Spec 2022: the `tar-members` and `tar-members-orphan` baselines and the
/// member file-tier test, which made the same two scans, share one of each; a
/// failure names every check that failed.
#[test]
fn the_tar_members_scans_pass_every_check() {
    let (_d, root) = tree(tar_members_tree);
    let s = TarMembers {
        off: scan(Target::Path(&root), with(&["--file-inventory", "off"])),
        orphan: scan(Target::Path(&root), with(&["--file-inventory", "orphan"])),
    };
    crate::common::checks::run(
        &s,
        &[
            ("tree_tar_members", tree_tar_members),
            ("tree_tar_members_orphan", tree_tar_members_orphan),
            ("an_archive_members_file_tier_runs_against_the_members_own_components", an_archive_members_file_tier_runs_against_the_members_own_components),
        ],
    );
}

/// Spec 2003 (#1881): an archive member is scanned with the scan's
/// `--exclude-path` patterns (`ScanRequest::for_member`,
/// `ExclusionSet::patterns_only`): a pattern that removes the scan's own
/// `bin/` removes the member's too. A literal names a path relative to the
/// scan root, which is nothing inside an archive, so it stays the scan's.
/// Until then a member was scanned with no exclusions (spec 1683, R8).
#[test]
fn an_archive_members_scan_applies_exclusion_patterns() {
    let (_d, root) = tree(tar_members_tree);
    let run = scan(Target::Path(&root), with(&["--file-inventory", "orphan", "--exclude-path", "**/bin"]));
    let names = file_tier_names(&run.cdx);
    assert!(!names.iter().any(|n| n.contains("waybill-fixture-inner-run")), "the member's bin/ was kept: {names:?}");
    assert!(!names.iter().any(|n| n == "waybill-fixture-run"), "the scan's own bin/ was kept: {names:?}");
    let literal = scan(Target::Path(&root), with(&["--file-inventory", "orphan", "--exclude-path", "bin"]));
    let names = file_tier_names(&literal.cdx);
    assert!(names.iter().any(|n| n.contains("waybill-fixture-inner-run")), "a root-relative literal reached the member: {names:?}");
}

/// A JAR whose artifact is named like the scan target, outside and inside
/// an archive. The scan treats its own as the subject and does not list
/// it; an archive member's scan has no scan-target name, so the one inside
/// the archive is listed (spec 1683, research R8; `ScanRequest::for_member`).
#[test]
fn an_archive_members_scan_has_no_scan_target_name() {
    let jar = common::archives::zip(&[(
        "META-INF/maven/org.example.waybill/waybill-fixture-root/pom.properties",
        b"groupId=org.example.waybill\nartifactId=waybill-fixture-root\nversion=1.0.0\n",
    )]);
    let maven = |doc: &Value| purls(doc).into_iter().filter(|p| p.contains("waybill-fixture-root@1.0.0")).count();
    let (_d, inside) = tree(|r| put(r, "dist/waybill-fixture-app.tar", &tar(&[file("lib/waybill-fixture-root.jar", &jar)])));
    let listed = maven(&scan(Target::Path(&inside), How::default()).cdx);
    assert_eq!(listed, 1, "the archive's JAR was taken for the scan's subject");
    let (_t, outside) = tree(|r| put(r, "lib/waybill-fixture-root.jar", &jar));
    assert_eq!(maven(&scan(Target::Path(&outside), How::default()).cdx), 0, "control: the scan's own JAR is the subject");
}

fn has(doc: &Value, purl_prefix: &str) -> bool {
    purls(doc).iter().any(|p| p.starts_with(purl_prefix))
}
