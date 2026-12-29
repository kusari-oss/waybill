//! Spec 1996: a Helm subchart is read as the chart it is (#2154, #1870,
//! #1869, #1871, #2156's Helm slice). Trees built in code, as the spec's
//! probe builds them. Synthetic names only.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

use crate::common;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

use common::archives::{file, gzip, tar};
use serde_json::Value;

#[derive(Clone)]
struct Scan {
    cdx: Value,
    spdx2: Value,
    spdx3: Value,
}

fn fresh() -> tempfile::TempDir {
    tempfile::tempdir().unwrap()
}


const CHART: &str = "apiVersion: v2\nname: waybill-fixture-chart\nversion: 1.2.3\ndependencies:\n  - name: waybill-fixture-packed\n    version: 0.2.0\n    repository: https://example.invalid/charts\n";
const SUB: &str = "apiVersion: v2\nname: waybill-fixture-packed\nversion: 0.2.0\n";

fn pod(image: &str) -> String {
    format!("apiVersion: v1\nkind: Pod\nmetadata:\n  name: x\nspec:\n  containers:\n    - name: c\n      image: example.invalid/{image}:1.0\n")
}

fn put(root: &Path, rel: &str, bytes: &[u8]) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, bytes).unwrap();
}

/// The probe's trees (`specs/1996-helm-subcharts/measurements/probe.sh`),
/// built here; the packaged subchart is a gzip tar made in the test.
fn tree(work: &Path, name: &str) -> PathBuf {
    let root = work.join(name);
    let chart = |root: &Path| {
        put(root, "Chart.yaml", CHART.as_bytes());
        put(root, "templates/pod.yaml", pod("waybill-fixture-image").as_bytes());
    };
    match name {
        "plain" => chart(&root),
        "packed" => {
            chart(&root);
            let tgz = gzip(&tar(&[
                file("waybill-fixture-packed/Chart.yaml", SUB.as_bytes()),
                file("waybill-fixture-packed/templates/pod.yaml", pod("waybill-fixture-subimage").as_bytes()),
            ]));
            put(&root, "charts/waybill-fixture-packed-0.2.0.tgz", &tgz);
        }
        "bad" => {
            chart(&root);
            put(&root, "charts/waybill-fixture-packed-0.2.0.tgz", b"not a tarball");
        }
        "dir" => {
            chart(&root);
            put(&root, "charts/waybill-fixture-packed/Chart.yaml", SUB.as_bytes());
            put(&root, "charts/waybill-fixture-packed/templates/pod.yaml", pod("waybill-fixture-subimage").as_bytes());
        }
        "tpl" => {
            use std::os::unix::fs::PermissionsExt;
            chart(&root);
            put(&root, "templates/locked.yaml", pod("waybill-fixture-hidden").as_bytes());
            std::fs::set_permissions(root.join("templates/locked.yaml"), std::fs::Permissions::from_mode(0o000)).unwrap();
        }
        "npm-tgz" => put(&root, "vendor/waybill-fixture-lib-3.1.0.tgz", b"not read"),
        other => panic!("no tree {other}"),
    }
    root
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
    let p = |s: &str| -> Value { serde_json::from_str(s).unwrap() };
    Scan {
        cdx: p(&raw[0]),
        spdx2: p(&raw[1]),
        spdx3: p(&raw[2]),
    }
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


fn doc_prop<'a>(doc: &'a Value, name: &str) -> Option<&'a str> {
    doc["metadata"]["properties"].as_array()?.iter().find(|p| p["name"] == name)?.get("value")?.as_str()
}

fn c104(doc: &Value) -> (String, String) {
    (
        doc_prop(doc, "waybill:graph-completeness").unwrap_or("-").to_string(),
        doc_prop(doc, "waybill:graph-completeness-reason").unwrap_or("").to_string(),
    )
}






fn source_files(doc: &Value, purl: &str) -> String {
    components(doc)
        .into_iter()
        .find(|c| c["purl"] == purl)
        .and_then(|c| c["properties"].as_array().cloned())
        .unwrap_or_default()
        .iter()
        .find(|p| p["name"] == "waybill:source-files")
        .and_then(|p| p["value"].as_str().map(str::to_string))
        .unwrap_or_default()
}

const SUBCHART: &str = "pkg:helm/local/waybill-fixture-packed@0.2.0";
const SUBIMAGE: &str = "pkg:docker/example.invalid/waybill-fixture-subimage@1.0";

/// The work directory, and its `packed` tree scanned once: three checks
/// below read it (spec 2022).
struct Packed {
    w: tempfile::TempDir,
    root: PathBuf,
    scan: Scan,
}

impl Packed {
    /// The shared scan for `packed`, a new one of the tree `t` otherwise.
    fn scan_of(&self, t: &str) -> std::borrow::Cow<'_, Scan> {
        if t == "packed" {
            std::borrow::Cow::Borrowed(&self.scan)
        } else {
            std::borrow::Cow::Owned(scan(self.w.path(), &tree(self.w.path(), t), &[]))
        }
    }
}

fn s1996_us1_a_packaged_subchart_is_not_an_npm_package(p: &Packed) {
    let w = &p.w;
    for t in ["packed", "bad"] {
        let s = p.scan_of(t);
        assert!(!purls(&s.cdx).iter().any(|p| p.starts_with("pkg:npm/")), "{t}: {:?}", purls(&s.cdx));
    }
    let npm = scan(w.path(), &tree(w.path(), "npm-tgz"), &[]);
    assert!(purls(&npm.cdx).contains("pkg:npm/waybill-fixture-lib@3.1.0"), "control: {:?}", purls(&npm.cdx));
}

fn s1996_us2_a_packaged_subchart_is_named_from_the_scan_root(p: &Packed) {
    let (w, root) = (&p.w, &p.root);
    let a = &p.scan;
    let b = scan(w.path(), root, &[]);
    for doc in [&a.cdx, &a.spdx2, &a.spdx3] {
        assert!(!doc.to_string().contains("waybill-helm-subchart-"), "a temporary path is recorded");
    }
    let strip = |v: &Value| {
        let mut v = v.clone();
        v.as_object_mut().unwrap().remove("serialNumber");
        v
    };
    assert_eq!(strip(&a.cdx), strip(&b.cdx), "two scans of one tree differ");
    assert_eq!(source_files(&a.cdx, SUBCHART), r#"["charts/waybill-fixture-packed-0.2.0.tgz!/waybill-fixture-packed/Chart.yaml"]"#);
}

fn s1996_us3_subcharts_and_their_images_are_read(p: &Packed) {
    let w = &p.w;
    for (t, dir) in [("dir", "charts/waybill-fixture-packed"), ("packed", "charts/waybill-fixture-packed-0.2.0.tgz!/waybill-fixture-packed")] {
        let s = p.scan_of(t);
        assert!(purls(&s.cdx).contains(SUBCHART), "{t}: {:?}", purls(&s.cdx));
        assert!(purls(&s.cdx).contains(SUBIMAGE), "{t}: {:?}", purls(&s.cdx));
        assert_eq!(source_files(&s.cdx, SUBIMAGE), format!(r#"["{dir}/templates/pod.yaml"]"#), "{t}");
    }
    let plain = scan(w.path(), &tree(w.path(), "plain"), &[]);
    assert!(!purls(&plain.cdx).contains(SUBCHART) && !purls(&plain.cdx).contains(SUBIMAGE));
}

/// Spec 2022: the checks above, each formerly its own test that built and
/// scanned `packed`, run against one scan of it; a failure names every
/// check that failed. The determinism check still scans it a second time.
#[test]
fn the_packed_tree_passes_every_check() {
    let w = fresh();
    let root = tree(w.path(), "packed");
    let scan = scan(w.path(), &root, &[]);
    let p = Packed { w, root, scan };
    crate::common::checks::run(
        &p,
        &[
            ("s1996_us1_a_packaged_subchart_is_not_an_npm_package", s1996_us1_a_packaged_subchart_is_not_an_npm_package),
            ("s1996_us2_a_packaged_subchart_is_named_from_the_scan_root", s1996_us2_a_packaged_subchart_is_named_from_the_scan_root),
            ("s1996_us3_subcharts_and_their_images_are_read", s1996_us3_subcharts_and_their_images_are_read),
        ],
    );
}

#[test]
fn s1996_us4_an_unreadable_template_is_recorded() {
    let w = fresh();
    let s = scan(w.path(), &tree(w.path(), "tpl"), &[]);
    let c255 = doc_prop(&s.cdx, "waybill:cataloger-failures").unwrap_or_default();
    assert_eq!(c255, r#"[{"cataloger":"helm","file":"templates/locked.yaml","reason":"unreadable-entry"}]"#);
    assert!(c104(&s.cdx).1.contains("cataloger-input-partial: helm"), "{:?}", c104(&s.cdx));
    assert!(purls(&s.cdx).contains("pkg:docker/example.invalid/waybill-fixture-image@1.0"));
}
