//! Spec 1994: a document's claims and a flag's effect say what the scan did
//! (#1339, #1864, #1978, #1982, #1876, #1863).
//!
//! The trees are `fixtures/truthful_claims/`, copied from the spec's probe
//! (`specs/1994-truthful-claims/measurements/trees/`). The rpm trees are
//! built here from the bench fixtures' `rpmdb.sqlite` (the fixtures cache,
//! fetched at build time), and the tier tree's binary is a copy of a system
//! executable. Synthetic names only.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

use crate::common;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::Value;

struct Scan {
    cdx: Value,
    spdx2: Value,
    spdx3: Value,
    /// The three documents, normalised for comparison (`normalize_*_for_golden`).
    normalized: [String; 3],
}

fn fresh() -> tempfile::TempDir {
    tempfile::tempdir().unwrap()
}

fn copy_dir(src: &Path, dst: &Path) {
    std::fs::create_dir_all(dst).unwrap();
    for e in std::fs::read_dir(src).unwrap() {
        let e = e.unwrap();
        let to = dst.join(e.file_name());
        if e.file_type().unwrap().is_dir() {
            copy_dir(&e.path(), &to);
        } else {
            std::fs::copy(e.path(), to).unwrap();
        }
    }
}

/// `fixtures/truthful_claims/<name>`, copied under `work`; the generated
/// trees (`rpm-*`, the tier binary) are built here.
fn tree(work: &Path, name: &str) -> PathBuf {
    let dst = work.join(name);
    match name {
        "rpm-plain" | "rpm-wal" | "rpm-wal-empty" => {
            for d in ["var/lib/rpm", "etc"] {
                std::fs::create_dir_all(dst.join(d)).unwrap();
            }
            std::fs::copy(
                common::fixture_path("rpm/rhel-image/var/lib/rpm/rpmdb.sqlite"),
                dst.join("var/lib/rpm/rpmdb.sqlite"),
            )
            .unwrap();
            std::fs::copy(common::fixture_path("rpm/rhel-image/etc/os-release"), dst.join("etc/os-release")).unwrap();
            match name {
                "rpm-wal" => std::fs::write(dst.join("var/lib/rpm/rpmdb.sqlite-wal"), b"waybill-fixture-wal-frames").unwrap(),
                "rpm-wal-empty" => std::fs::write(dst.join("var/lib/rpm/rpmdb.sqlite-wal"), b"").unwrap(),
                _ => {}
            }
        }
        _ => {
            let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/truthful_claims").join(name);
            copy_dir(&src, &dst);
            if name == "tier" {
                std::fs::create_dir_all(dst.join("bin")).unwrap();
                std::fs::copy("/bin/ls", dst.join("bin/waybill-fixture-tool")).unwrap();
            }
        }
    }
    dst
}

fn command(work: &Path) -> (Command, PathBuf) {
    let n = {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static N: AtomicUsize = AtomicUsize::new(0);
        N.fetch_add(1, Ordering::Relaxed)
    };
    let d = work.join(format!("scan-{n}"));
    for sub in ["home", "config", "empty", "out", "cwd"] {
        std::fs::create_dir_all(d.join(sub)).unwrap();
    }
    let mut c = Command::new(common::bin());
    c.env("HOME", d.join("home"))
        .env("XDG_CONFIG_HOME", d.join("config"))
        .env_remove("XDG_CACHE_HOME")
        .env_remove("WAYBILL_INCLUDE_LEGACY_RPMDB")
        .env("WAYBILL_DEPS_DEV_CACHE_DIR", d.join("empty"))
        .env("WAYBILL_STACK_SNAPSHOT_CACHE", d.join("empty"))
        .env("WAYBILL_NIXPKGS_CACHE", d.join("empty"))
        .env("WAYBILL_IDENTITY_CACHE_DIR", d.join("empty"))
        .env("WAYBILL_FIXED_TIMESTAMP", "2026-01-01T00:00:00Z")
        .current_dir(d.join("cwd"));
    (c, d)
}

/// An `--offline` scan of `root` in all three formats, with a fresh `HOME`
/// and every cache of waybill's at an empty directory (the probe's
/// invocation).
fn scan(work: &Path, root: &Path, extra: &[&str]) -> Scan {
    let (mut c, d) = command(work);
    let out = |f: &str| d.join("out").join(f);
    let o = c
        .arg("--offline")
        .args(["sbom", "scan", "--path"])
        .arg(root)
        .args(["--no-deep-hash", "--format", "cyclonedx-json,spdx-2.3-json,spdx-3-json"])
        .args(extra)
        .arg("--output")
        .arg(format!("cyclonedx-json={}", out("o.cdx.json").display()))
        .arg("--output")
        .arg(format!("spdx-2.3-json={}", out("o.spdx.json").display()))
        .arg("--output")
        .arg(format!("spdx-3-json={}", out("o.spdx3.json").display()))
        .output()
        .unwrap();
    assert!(o.status.success(), "scan {} failed: {}", root.display(), String::from_utf8_lossy(&o.stderr));
    let raw = ["o.cdx.json", "o.spdx.json", "o.spdx3.json"].map(|f| std::fs::read_to_string(out(f)).unwrap());
    let normalized = [
        common::normalize::normalize_cdx_for_golden(&raw[0], root),
        common::normalize::normalize_spdx23_for_golden(&raw[1], root),
        common::normalize::normalize_spdx3_for_golden(&raw[2], root),
    ];
    let p = |s: &str| -> Value { serde_json::from_str(s).unwrap() };
    Scan {
        cdx: p(&raw[0]),
        spdx2: p(&raw[1]),
        spdx3: p(&raw[2]),
        normalized,
    }
}

/// A scan whose arguments are given whole, for the flags whose effect is on
/// where the output goes or whether the scan runs. Returns the output and
/// the scan's working and output directories.
fn run(work: &Path, args: &[&str], env: &[(&str, &str)]) -> (Output, PathBuf, PathBuf) {
    let (mut c, d) = command(work);
    for (k, v) in env {
        c.env(k, v);
    }
    let o = c.args(args).output().unwrap();
    (o, d.join("cwd"), d.join("out"))
}

fn components(doc: &Value) -> Vec<&Value> {
    fn walk<'a>(v: &'a Value, out: &mut Vec<&'a Value>) {
        for c in v.get("components").and_then(Value::as_array).into_iter().flatten() {
            out.push(c);
            walk(c, out);
        }
    }
    let mut out = Vec::new();
    if let Some(subject) = doc["metadata"].get("component") {
        out.push(subject);
        walk(subject, &mut out);
    }
    walk(doc, &mut out);
    out
}

fn purls(doc: &Value) -> BTreeSet<String> {
    components(doc).iter().filter_map(|c| c["purl"].as_str()).map(str::to_string).collect()
}

/// Package URLs of one type (`pkg:<ty>/`), qualifiers dropped.
fn of_type(doc: &Value, ty: &str) -> BTreeSet<String> {
    purls(doc)
        .into_iter()
        .filter(|p| p.starts_with(&format!("pkg:{ty}/")))
        .map(|p| p.split('?').next().unwrap_or(&p).to_string())
        .collect()
}

fn doc_prop<'a>(doc: &'a Value, name: &str) -> Option<&'a str> {
    doc["metadata"]["properties"].as_array()?.iter().find(|p| p["name"] == name)?.get("value")?.as_str()
}

fn c104(doc: &Value) -> (String, String) {
    (
        doc_prop(doc, "waybill:graph-completeness").unwrap_or("-").to_string(),
        doc_prop(doc, "waybill:graph-completeness-reason").unwrap_or("").to_string(),
    )
}

/// C255's records, as `(cataloger, reason, file)`.
fn failures(doc: &Value) -> Vec<(String, String, String)> {
    let Some(raw) = doc_prop(doc, "waybill:cataloger-failures") else { return Vec::new() };
    let v: Value = serde_json::from_str(raw).unwrap();
    v.as_array()
        .unwrap()
        .iter()
        .map(|r| {
            let s = |k: &str| r[k].as_str().unwrap_or_default().to_string();
            (s("cataloger"), s("reason"), s("file"))
        })
        .collect()
}

/// Whether a CycloneDX composition claims the root's own dependencies
/// `complete` (the single-ref record).
fn root_claimed_complete(doc: &Value) -> bool {
    let root = doc["metadata"]["component"]["bom-ref"].as_str().unwrap_or_default();
    doc["compositions"].as_array().into_iter().flatten().any(|c| {
        c["aggregate"] == "complete"
            && c.get("assemblies").is_none()
            && c["dependencies"].as_array().is_some_and(|d| d.len() == 1 && d[0] == root)
    })
}

/// The CycloneDX document of a scan whose output went to `dir`, if exactly
/// one `*.cdx.json` is there.
fn only_cdx_in(dir: &Path) -> Vec<String> {
    std::fs::read_dir(dir)
        .map(|r| {
            r.filter_map(|e| e.ok())
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .filter(|n| n.ends_with(".cdx.json"))
                .collect()
        })
        .unwrap_or_default()
}

// ---------------------------------------------------------------------------
// Controls (unchanged on main and on the head)
// ---------------------------------------------------------------------------

#[test]
fn s1994_control_hpack_plain() {
    let w = fresh();
    let s = scan(w.path(), &tree(w.path(), "hpack-plain"), &[]);
    assert!(root_claimed_complete(&s.cdx), "{:#}", s.cdx["compositions"]);
    assert!(!c104(&s.cdx).1.contains("manifest-partial"));
}

#[test]
fn s1994_control_rpm_plain() {
    let w = fresh();
    let s = scan(w.path(), &tree(w.path(), "rpm-plain"), &[]);
    assert_eq!(of_type(&s.cdx, "rpm").len(), 11);
    assert!(failures(&s.cdx).is_empty(), "{:?}", failures(&s.cdx));
    assert_eq!(c104(&s.cdx).0, "complete");
}

/// A work directory and one scan of a tree in it.
struct WorkScan {
    w: tempfile::TempDir,
    s: Scan,
}

fn work_scan(name: &str, extra: &[&str]) -> WorkScan {
    let w = fresh();
    let s = scan(w.path(), &tree(w.path(), name), extra);
    WorkScan { w, s }
}

#[test]
fn the_opkg_rootfs_scan_passes_every_check() {
    common::checks::run(
        &work_scan("opkg-rootfs", &[]),
        &[
            ("s1994_control_opkg_rootfs", s1994_control_opkg_rootfs),
            ("s1994_us4_the_scan_ambiguity_is_in_every_format", s1994_us4_the_scan_ambiguity_is_in_every_format),
        ],
    );
}

#[test]
fn the_tier_all_scan_passes_every_check() {
    common::checks::run(
        &work_scan("tier", &["--tier=all"]),
        &[
            ("s1994_control_tier_all", s1994_control_tier_all),
            ("s1994_us3_source_and_binary_keeps_binaries", s1994_us3_source_and_binary_keeps_binaries),
        ],
    );
}

fn s1994_control_opkg_rootfs(shared: &WorkScan) {
    let s = &shared.s;
    assert!(s.normalized.iter().all(|d| !d.contains("scan-ambiguity")));
    assert_eq!(of_type(&s.cdx, "opkg").len(), 1);
}

#[test]
fn s1994_control_split_two() {
    let w = fresh();
    let root = tree(w.path(), "split-two");
    let (mut c, d) = command(w.path());
    let o = c
        .arg("--offline")
        .args(["sbom", "scan", "--path"])
        .arg(&root)
        .args(["--split", "--output-dir"])
        .arg(d.join("out"))
        .args(["--format", "cyclonedx-json"])
        .output()
        .unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    assert_eq!(only_cdx_in(&d.join("out")).len(), 2, "{:?}", only_cdx_in(&d.join("out")));
    assert!(only_cdx_in(&d.join("cwd")).is_empty());
}

fn s1994_control_tier_all(shared: &WorkScan) {
    let s = &shared.s;
    assert!(purls(&s.cdx).iter().any(|p| p.contains("waybill-fixture-tool")), "{:?}", purls(&s.cdx));
    assert!(of_type(&s.cdx, "pypi").contains("pkg:pypi/waybill-fixture-dep@1.0.0"));
}

// ---------------------------------------------------------------------------
// US1: a reader that lost part of its input says so in the document
// ---------------------------------------------------------------------------

/// Each partial loss: its one C255 record, C104 `partial` with C105 naming
/// it, the root's claim not `complete`, and the components that were read.
fn assert_partial(s: &Scan, cataloger: &str, reason: &str, file: &str) {
    let f = failures(&s.cdx);
    assert_eq!(f, vec![(cataloger.to_string(), reason.to_string(), file.to_string())], "{f:?}");
    let (value, why) = c104(&s.cdx);
    assert_eq!(value, "partial", "{why}");
    assert!(why.contains(&format!("cataloger-input-partial: {cataloger}")), "{why}");
    assert!(!root_claimed_complete(&s.cdx), "{:#}", s.cdx["compositions"]);
    for doc in [&s.spdx2, &s.spdx3] {
        assert!(doc.to_string().contains(reason), "{reason} missing from an SPDX document");
    }
}

#[test]
fn s1994_us1_a_skipped_homebrew_formula_is_recorded() {
    let w = fresh();
    let s = scan(w.path(), &tree(w.path(), "brew-bad"), &[]);
    assert_partial(&s, "brew", "unreadable-entry", "opt/homebrew/Cellar/waybill-fixture-bad/1.0/INSTALL_RECEIPT.json");
    assert_eq!(of_type(&s.cdx, "brew").len(), 1);
}

#[test]
fn s1994_us1_a_skipped_pacman_package_is_recorded() {
    let w = fresh();
    let s = scan(w.path(), &tree(w.path(), "alpm-bad"), &[]);
    assert_partial(&s, "alpm", "unreadable-entry", "var/lib/pacman/local/waybill-fixture-bad-1.0-1/desc");
    assert_eq!(of_type(&s.cdx, "alpm").len(), 1);
}

#[test]
fn s1994_us1_an_unapplied_wal_file_is_recorded() {
    let w = fresh();
    let s = scan(w.path(), &tree(w.path(), "rpm-wal"), &[]);
    assert_partial(&s, "rpm", "wal-unread", "var/lib/rpm/rpmdb.sqlite-wal");
    assert_eq!(of_type(&s.cdx, "rpm").len(), 11);
    // An empty WAL file holds nothing unread.
    let empty = scan(w.path(), &tree(w.path(), "rpm-wal-empty"), &[]);
    assert!(failures(&empty.cdx).is_empty(), "{:?}", failures(&empty.cdx));
    assert_eq!(c104(&empty.cdx).0, "complete");
}

#[test]
fn s1994_us1_helm_partial_losses_are_recorded() {
    let w = fresh();
    let lock = scan(w.path(), &tree(w.path(), "helm-lock-bad"), &[]);
    assert_partial(&lock, "helm", "unreadable-entry", "Chart.lock");
    assert!(of_type(&lock.cdx, "helm").contains("pkg:helm/example.invalid/waybill-fixture-dep@2.0.0"));
    let sub = scan(w.path(), &tree(w.path(), "helm-subchart-bad"), &[]);
    let f = failures(&sub.cdx);
    assert!(
        f.contains(&("helm".to_string(), "unreadable-entry".to_string(), "charts/waybill-fixture-sub-1.0.0.tgz".to_string())),
        "{f:?}"
    );
    assert!(c104(&sub.cdx).1.contains("cataloger-input-partial: helm"), "{:?}", c104(&sub.cdx));
}

/// A requested render that falls back (no `helm` on `PATH`) is `render-failed`.
#[test]
fn s1994_us1_a_failed_render_is_recorded() {
    let w = fresh();
    let root = tree(w.path(), "helm-lock-bad");
    std::fs::remove_file(root.join("Chart.lock")).unwrap();
    let (mut c, d) = command(w.path());
    let out = d.join("out").join("o.cdx.json");
    let o = c
        .env("PATH", d.join("empty"))
        .arg("--offline")
        .args(["sbom", "scan", "--path"])
        .arg(&root)
        .args(["--helm-render", "--format", "cyclonedx-json", "--output"])
        .arg(format!("cyclonedx-json={}", out.display()))
        .output()
        .unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let cdx: Value = serde_json::from_str(&std::fs::read_to_string(out).unwrap()).unwrap();
    assert_eq!(failures(&cdx), vec![("helm".to_string(), "render-failed".to_string(), "Chart.yaml".to_string())]);
    assert!(c104(&cdx).1.contains("cataloger-input-partial: helm"), "{:?}", c104(&cdx));
}

// ---------------------------------------------------------------------------
// US2: a partly read manifest is not claimed complete
// ---------------------------------------------------------------------------

#[test]
fn s1994_us2_a_partly_read_manifest_is_not_claimed_complete() {
    let w = fresh();
    let s = scan(w.path(), &tree(w.path(), "hpack-defaults"), &[]);
    assert!(!root_claimed_complete(&s.cdx), "{:#}", s.cdx["compositions"]);
    let (value, why) = c104(&s.cdx);
    assert_eq!(value, "partial");
    assert!(why.contains("manifest-partial: 1 haskell"), "{why}");
    for doc in [&s.spdx2, &s.spdx3] {
        assert!(doc.to_string().contains("manifest-partial: 1 haskell"));
    }
}

// ---------------------------------------------------------------------------
// US3: a flag does what it says
// ---------------------------------------------------------------------------

fn s1994_us3_source_and_binary_keeps_binaries(shared: &WorkScan) {
    let w = &shared.w;
    let s = scan(w.path(), &tree(w.path(), "tier"), &["--tier=source-and-binary"]);
    let all = &shared.s;
    assert_eq!(purls(&s.cdx), purls(&all.cdx), "the tree holds only source and analyzed components");
    assert!(purls(&s.cdx).iter().any(|p| p.contains("waybill-fixture-tool")));
}

#[test]
fn s1994_us3_the_split_fallback_writes_into_the_output_dir() {
    let w = fresh();
    let root = tree(w.path(), "split-one");
    let out = w.path().join("split-out");
    let (o, cwd, _) = run(
        w.path(),
        &["--offline", "sbom", "scan", "--path", root.to_str().unwrap(), "--split", "--output-dir", out.to_str().unwrap(), "--format", "cyclonedx-json"],
        &[],
    );
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    assert_eq!(only_cdx_in(&out), vec!["waybill.cdx.json".to_string()]);
    assert!(std::fs::read_dir(&cwd).unwrap().next().is_none(), "the working directory gained a file");
}

#[test]
fn s1994_us3_the_legacy_rpmdb_flag_is_rejected() {
    let w = fresh();
    let root = tree(w.path(), "rpm-bdb");
    let (o, _, _) = run(
        w.path(),
        &["--offline", "sbom", "scan", "--path", root.to_str().unwrap(), "--include-legacy-rpmdb", "--format", "cyclonedx-json", "--output", &format!("cyclonedx-json={}", w.path().join("o.cdx.json").display())],
        &[],
    );
    assert!(!o.status.success());
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(err.contains("--include-legacy-rpmdb was removed"), "{err}");
    assert!(!w.path().join("o.cdx.json").exists(), "no scan ran");
}

#[test]
fn s1994_us3_the_legacy_rpmdb_variable_warns_and_is_ignored() {
    let w = fresh();
    let root = tree(w.path(), "rpm-bdb");
    let doc = w.path().join("o.cdx.json");
    let (o, _, _) = run(
        w.path(),
        &["--offline", "sbom", "scan", "--path", root.to_str().unwrap(), "--format", "cyclonedx-json", "--output", &format!("cyclonedx-json={}", doc.display())],
        &[("WAYBILL_INCLUDE_LEGACY_RPMDB", "1")],
    );
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let err = String::from_utf8_lossy(&o.stderr);
    assert_eq!(err.matches("WAYBILL_INCLUDE_LEGACY_RPMDB is ignored").count(), 1, "{err}");
    assert!(doc.exists());
}

// ---------------------------------------------------------------------------
// US4: a documented annotation is written
// ---------------------------------------------------------------------------

fn s1994_us4_the_scan_ambiguity_is_in_every_format(shared: &WorkScan) {
    let w = &shared.w;
    let s = scan(w.path(), &tree(w.path(), "opkg-ambiguous"), &[]);
    let v = doc_prop(&s.cdx, "waybill:scan-ambiguity").unwrap_or_default();
    assert!(!v.is_empty(), "no waybill:scan-ambiguity in CycloneDX");
    for (doc, n) in [(&s.spdx2, "SPDX 2.3"), (&s.spdx3, "SPDX 3")] {
        assert!(doc.to_string().contains("waybill:scan-ambiguity"), "missing from {n}");
    }
    let rootfs = &shared.s;
    assert!(doc_prop(&rootfs.cdx, "waybill:scan-ambiguity").is_none());
}
