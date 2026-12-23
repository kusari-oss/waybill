//! Spec 1697 (#1483 slice 3c-1): the Yocto image-manifest, pants and Helm
//! readers run through the `Cataloger` trait, the Berkeley DB rpm stub is
//! gone, and the scan's central function calls no reader by name.
//!
//! Every expected file under `tests/fixtures/last_four_readers/` was
//! written by this test at the base commit, before any production change
//! (`WAYBILL_UPDATE_LAST_FOUR_BASELINE=1`), except the `*-after` files,
//! which hold the documents this change predicted
//! (`specs/1697-last-four-readers/measurements/predictions.md`).
//!
//! Trees are written here, or copied from fixtures already in this
//! repository, with `waybill-fixture-*` names. Scans run offline with an
//! empty `PATH`, so there is no `helm` to run.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

mod common;
#[path = "corpus_harness_195/mod.rs"]
mod corpus_harness_195;

use std::path::{Path, PathBuf};
use std::process::Command;

use common::archives::{file, gzip, tar};
use corpus_harness_195::layer2_golden::mask_nondeterministic;
use serde_json::Value;

const C255: &str = "waybill:cataloger-failures";
/// The Pants resolve summary, merged from every producer's part.
const RESOLVE_OWNERSHIP: &str = "waybill:resolve-ownership";
/// How a Helm chart's image references were extracted.
const IMAGE_EXTRACTION: &str = "waybill:image-extraction-completeness";

fn write(root: &Path, rel: &str, body: &str) {
    put(root, rel, body.as_bytes());
}

fn put(root: &Path, rel: &str, bytes: &[u8]) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, bytes).unwrap();
}

/// A copy of a fixture directory of this repository (`tests/fixtures/<rel>`).
fn copy_fixture(rel: &str, to: &Path) {
    fn copy(from: &Path, to: &Path) {
        std::fs::create_dir_all(to).unwrap();
        for entry in std::fs::read_dir(from).unwrap() {
            let entry = entry.unwrap();
            let target = to.join(entry.file_name());
            if entry.file_type().unwrap().is_dir() {
                copy(&entry.path(), &target);
            } else {
                std::fs::copy(entry.path(), &target).unwrap();
            }
        }
    }
    copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(rel), to);
}

// ---------------------------------------------------------------------
// Trees
// ---------------------------------------------------------------------

/// A Yocto build directory with one image manifest.
fn yocto_manifest_tree(root: &Path) {
    copy_fixture("golden_inputs/yocto_manifest_basic", root);
}

/// The same with an opkg database naming one of the manifest's packages.
fn yocto_manifest_and_opkg_tree(root: &Path) {
    yocto_manifest_tree(root);
    write(
        root,
        "var/lib/opkg/status",
        "Package: waybill-fixture-libc\nVersion: 2.38\nArchitecture: waybill-fixture-arch\nStatus: install user installed\nInstalled-Time: 1700000000\n",
    );
}

/// A Pants repository with three Pex lockfiles.
fn pants_pex_tree(root: &Path) {
    copy_fixture("pants_pex/multi_resolve", root);
}

/// A Pants repository with Pex lockfiles and a JVM lockfile: two
/// producers of the resolve summary.
fn pants_pex_and_jvm_tree(root: &Path) {
    copy_fixture("pants_namespace_collision", root);
}

const CHART_YAML: &str = "\
apiVersion: v2
name: waybill-fixture-chart
version: 1.2.3
type: application
dependencies:
  - name: waybill-fixture-dep
    version: 4.5.6
    repository: https://charts.example.invalid/waybill-fixture
";

const DEPLOYMENT: &str = "\
apiVersion: apps/v1
kind: Deployment
spec:
  template:
    spec:
      containers:
        - name: app
          image: registry.example.invalid/waybill-fixture-app:1.2.3
        - name: sidecar
          image: \"{{ .Values.image.repository }}:{{ .Values.image.tag }}\"
";

/// A Helm chart at the scan root: one dependency, one concrete image
/// reference and one templated one.
fn helm_chart_tree(root: &Path) {
    write(root, "Chart.yaml", CHART_YAML);
    write(root, "values.yaml", "image:\n  repository: registry.example.invalid/waybill-fixture-sidecar\n  tag: 0.9.0\n");
    write(root, "templates/deployment.yaml", DEPLOYMENT);
}

/// A packaged chart: a gzip tar of `<name>/Chart.yaml`.
fn chart_tgz(name: &str, chart_yaml: &str) -> Vec<u8> {
    gzip(&tar(&[file(&format!("{name}/Chart.yaml"), chart_yaml.as_bytes())]))
}

/// A chart with a lock file, an unpacked subchart and a packaged one.
fn helm_chart_with_subcharts_tree(root: &Path) {
    helm_chart_tree(root);
    write(
        root,
        "Chart.lock",
        "dependencies:\n  - name: waybill-fixture-dep\n    version: 4.5.9\n    repository: https://charts.example.invalid/waybill-fixture\ndigest: sha256:0000000000000000000000000000000000000000000000000000000000000000\ngenerated: '2026-01-01T00:00:00Z'\n",
    );
    write(root, "charts/waybill-fixture-unpacked/Chart.yaml", "apiVersion: v2\nname: waybill-fixture-unpacked\nversion: 0.1.0\n");
    put(
        root,
        "charts/waybill-fixture-packed-0.2.0.tgz",
        &chart_tgz("waybill-fixture-packed", "apiVersion: v2\nname: waybill-fixture-packed\nversion: 0.2.0\n"),
    );
}

/// A gzip tar that holds a chart at its top level (spec 1683: the inner
/// scan runs the Helm reader on the archive's contents).
fn helm_chart_in_a_tar_tree(root: &Path) {
    let members = vec![
        file("Chart.yaml", CHART_YAML.as_bytes()),
        file("templates/deployment.yaml", DEPLOYMENT.as_bytes()),
    ];
    put(root, "waybill-fixture-inner.tar.gz", &gzip(&tar(&members)));
}

/// None of the four readers has anything to read.
fn other_tree(root: &Path) {
    write(root, "requirements.txt", "waybill-fixture-pylib==1.2.3\n");
}

struct Run {
    cdx: Value,
    spdx: Value,
    spdx3: Value,
    warnings: Vec<String>,
    roots: [String; 2],
}

/// How one scan is run.
#[derive(Clone, Copy, Default)]
struct How<'a> {
    /// Extra arguments after the scan's own.
    extra: &'a [&'a str],
    /// Arguments before the subcommand (global flags).
    global: &'a [&'a str],
    /// Environment variables set for the scan.
    env: &'a [(&'a str, &'a str)],
    /// The target is a packaged chart given with `--helm-chart`, not a
    /// directory given with `--path`.
    helm_chart: bool,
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
        .env_remove("GOFLAGS")
        .env_remove("GOPROXY")
        .env_remove("GOPATH")
        .env_remove("GOMODCACHE")
        .env_remove("GOWORK")
        .env_remove("WAYBILL_HELM_RENDER")
        .env_remove("WAYBILL_HELM_RENDER_TIMEOUT_SECS")
        .env_remove("WAYBILL_INCLUDE_LEGACY_RPMDB")
        // No host tool, and so no `helm`: what one would add must not
        // differ between machines.
        .env("PATH", out.path())
        .envs(how.env.iter().copied())
        .arg("--offline")
        .args(how.global)
        .args(["sbom", "scan", if how.helm_chart { "--helm-chart" } else { "--path" }])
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
    assert!(o.status.success(), "scan failed: {stderr}");
    let read = |p: &PathBuf| -> Value { serde_json::from_slice(&std::fs::read(p).unwrap()).unwrap() };
    let real = std::fs::canonicalize(root).unwrap();
    let rooted = |l: &str| {
        mask_subchart_scratch(&mask_archive_scratch(
            &l.replace(real.to_str().unwrap(), "<root>").replace(root.to_str().unwrap(), "<root>"),
        ))
    };
    let mut warnings: Vec<String> =
        stderr.lines().filter_map(|l| l.split_once(" WARN ").map(|(_, rest)| rooted(rest))).collect();
    // FR-015: the same warnings; the order of different readers' lines is
    // not part of the baseline.
    warnings.sort();
    let roots = [real.to_str().unwrap().to_string(), root.to_str().unwrap().to_string()];
    Run { cdx: read(&files[0]), spdx: read(&files[1]), spdx3: read(&files[2]), warnings, roots }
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
    mask_archive_scratch_all(&text.replace(&run.roots[0], "<root>").replace(&run.roots[1], "<root>"))
}

fn mask_archive_scratch_all(text: &str) -> String {
    text.lines().map(|l| mask_subchart_scratch(&mask_archive_scratch(l))).collect::<Vec<_>>().join("\n") + "\n"
}

/// Replaces the temporary directory a packaged subchart is unpacked into
/// with `<subchart>`. At the base commit its random name is in the
/// document (`measurements/readers.md`, "Found"), so two scans of one
/// chart differ without this.
fn mask_subchart_scratch(line: &str) -> String {
    const MARK: &str = "waybill-helm-subchart-";
    let mut out = line.to_string();
    while let Some(at) = out.find(MARK) {
        let start = out[..at].rfind(['"', ' ', '[', ',', '=']).map_or(0, |i| i + 1);
        let end = out[at..].find(['/', '"', '\\', ' ']).map_or(out.len(), |i| at + i);
        out.replace_range(start..end, "<subchart>");
    }
    out
}

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/last_four_readers")
}

fn updating() -> bool {
    std::env::var_os("WAYBILL_UPDATE_LAST_FOUR_BASELINE").is_some()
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

fn documents(run: &Run) -> [String; 4] {
    [stable(run, &run.cdx), stable(run, &run.spdx), stable(run, &run.spdx3), run.warnings.join("\n") + "\n"]
}

/// Scans the tree three times, requires the three results identical and
/// the three formats to hold the same packages, and compares with the
/// saved baseline.
fn case_how(name: &str, build: impl Fn(&Path), how: How<'_>) -> Run {
    let (_dir, root) = tree(build);
    case_at(name, &root, how)
}

fn case_at(name: &str, target: &Path, how: How<'_>) -> Run {
    let run = scan(target, how);
    let docs = documents(&run);
    for _ in 0..2 {
        let again = scan(target, how);
        assert_eq!(docs, documents(&again), "{name}: two scans of one tree differ");
    }
    assert_same_packages(name, &run);
    for (s, d) in ["cdx.json", "spdx.json", "spdx3.json", "warnings.txt"].iter().zip(&docs) {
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


/// The value of a document-scope property.
fn doc_prop<'a>(run: &'a Run, name: &str) -> Option<&'a str> {
    prop(&run.cdx["metadata"], name)
}

// ---------------------------------------------------------------------
// User Story 1: a scan that uses one of these readers gives the document
// it gave before.
// ---------------------------------------------------------------------

#[test]
fn a_yocto_image_manifest_is_unchanged() {
    let run = case("yocto-manifest", yocto_manifest_tree);
    assert!(has(&run.cdx, "pkg:opkg/waybill-fixture-libc@2.38"), "{:?}", purls(&run.cdx));
    assert!(has(&run.cdx, "pkg:opkg/nativesdk-waybill-fixture-cmake@3.27.0"));
    assert!(failures(&run.cdx).is_empty());

    let both = case("yocto-manifest-and-opkg", yocto_manifest_and_opkg_tree);
    assert_eq!(purls(&both.cdx).iter().filter(|p| p.starts_with("pkg:opkg/waybill-fixture-libc@")).count(), 1);
}

#[test]
fn a_pants_repository_is_unchanged() {
    let run = case("pants-pex", pants_pex_tree);
    assert!(has(&run.cdx, "pkg:pypi/waybill-fixture-"), "{:?}", purls(&run.cdx));
    let summary: Value = serde_json::from_str(doc_prop(&run, RESOLVE_OWNERSHIP).expect("no resolve summary")).unwrap();
    assert_eq!(summary["discovered"], serde_json::json!(["python:default", "python:mypy", "python:pytest"]));

    let both = case("pants-pex-and-jvm", pants_pex_and_jvm_tree);
    assert!(has(&both.cdx, "pkg:pypi/"), "{:?}", purls(&both.cdx));
    assert!(has(&both.cdx, "pkg:maven/"), "{:?}", purls(&both.cdx));
    // Both producers' parts are in the one summary.
    let summary = doc_prop(&both, RESOLVE_OWNERSHIP).expect("no resolve summary");
    assert!(summary.contains("python:") && summary.contains("jvm:"), "{summary}");
}

#[test]
fn a_helm_chart_is_unchanged() {
    let run = case("helm-chart", helm_chart_tree);
    assert!(has(&run.cdx, "pkg:helm/"), "{:?}", purls(&run.cdx));
    assert!(has(&run.cdx, "pkg:docker/"), "{:?}", purls(&run.cdx));
    // How the chart was extracted, recorded at document scope.
    assert_eq!(doc_prop(&run, IMAGE_EXTRACTION), Some("partial"));
    assert!(run.warnings.is_empty(), "{:?}", run.warnings);

    let subs = case("helm-chart-subcharts", helm_chart_with_subcharts_tree);
    assert!(purls(&subs.cdx).iter().any(|p| p.contains("waybill-fixture-packed")), "{:?}", purls(&subs.cdx));
    // Spec 1996 (#1871): a subchart that is a directory under `charts/` is
    // read, as a packaged one is; (#1870) neither is an npm package.
    assert!(purls(&subs.cdx).iter().any(|p| p.contains("waybill-fixture-unpacked")), "{:?}", purls(&subs.cdx));
    assert!(!purls(&subs.cdx).iter().any(|p| p.starts_with("pkg:npm/")), "{:?}", purls(&subs.cdx));
    assert!(purls(&subs.cdx).iter().any(|p| p.contains("waybill-fixture-dep@4.5.9")), "the lock's version: {:?}", purls(&subs.cdx));
}

/// `--helm-render` with no `helm` to run: one warning and the unrendered
/// result.
#[test]
fn a_helm_chart_rendered_without_helm_is_unchanged() {
    let plain = scan(&tree(helm_chart_tree).1, How::default());
    let run = case_how("helm-chart-render", helm_chart_tree, How { extra: &["--helm-render"], ..How::default() });
    assert_eq!(run.warnings.len(), 1, "{:?}", run.warnings);
    assert!(run.warnings[0].contains("helm-render failed; falling back to unrendered extraction"), "{:?}", run.warnings);
    assert_eq!(purls(&run.cdx), purls(&plain.cdx), "the fallback is the unrendered result");
    // Spec 1994 (#1864): the rendered images are a partial loss.
    assert_eq!(failures(&run.cdx), vec![record("helm", "render-failed", Some("Chart.yaml"), None)]);
}

#[test]
fn a_helm_chart_inside_an_archive_is_unchanged() {
    let run = case("helm-chart-in-tar", helm_chart_in_a_tar_tree);
    assert!(has(&run.cdx, "pkg:helm/"), "{:?}", purls(&run.cdx));
}

/// A packaged chart given with `--helm-chart`: the scan command unpacks
/// it before any reader runs.
#[test]
fn a_packaged_chart_given_by_flag_is_unchanged() {
    let dir = tempfile::tempdir().unwrap();
    let tgz = dir.path().join("waybill-fixture-chart-1.2.3.tgz");
    std::fs::write(&tgz, chart_tgz("waybill-fixture-chart", CHART_YAML)).unwrap();
    let run = case_at("helm-chart-flag", &tgz, How { helm_chart: true, ..How::default() });
    assert!(has(&run.cdx, "pkg:helm/"), "{:?}", purls(&run.cdx));
}

#[test]
fn a_tree_with_none_of_the_four_is_unchanged() {
    let run = case("other", other_tree);
    for p in purls(&run.cdx) {
        assert!(!["pkg:opkg/", "pkg:helm/", "pkg:docker/", "pkg:oci/"].iter().any(|t| p.starts_with(t)), "{p}");
    }
    assert_eq!(doc_prop(&run, IMAGE_EXTRACTION), None);
    assert_eq!(doc_prop(&run, RESOLVE_OWNERSHIP), None);
    assert!(run.warnings.is_empty(), "{:?}", run.warnings);
}

// ---------------------------------------------------------------------
// User Story 2: a Helm chart that cannot be read is in the document
// (measurements/predictions.md).
// ---------------------------------------------------------------------

const HELM_LOST: &str = r#"[{"cataloger":"helm","file":"Chart.yaml","reason":"unreadable-input"}]"#;

fn chart_with(chart_yaml: &'static [u8]) -> impl Fn(&Path) {
    move |root: &Path| {
        put(root, "Chart.yaml", chart_yaml);
        write(root, "templates/deployment.yaml", DEPLOYMENT);
    }
}

/// The CycloneDX references under a `complete` claim.
fn complete_claims(run: &Run) -> Vec<String> {
    run.cdx["compositions"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|c| c["aggregate"] == "complete")
        .flat_map(|c| {
            c["assemblies"].as_array().into_iter().flatten().chain(c["dependencies"].as_array().into_iter().flatten())
        })
        .filter_map(|r| r.as_str().map(str::to_string))
        .collect()
}

/// P1 to P3: the root chart's `Chart.yaml` cannot be read.
fn assert_helm_lost(run: &Run) {
    assert_eq!(c255_everywhere(run), vec![record("helm", "unreadable-input", Some("Chart.yaml"), None)]);
    assert_eq!(doc_prop(run, C255), Some(HELM_LOST));
    let (value, reason) = completeness(run);
    assert_eq!(value, "unknown", "{reason}");
    assert!(reason.contains("cataloger-failed: helm"), "{reason}");
    // Helm claims no file, so it is not an input of the readers of claims.
    assert!(!reason.contains("cataloger-input-unavailable"), "{reason}");
    assert!(!has(&run.cdx, "pkg:helm/") && !has(&run.cdx, "pkg:docker/"), "{:?}", purls(&run.cdx));
    assert_eq!(doc_prop(run, IMAGE_EXTRACTION), None);
    assert!(complete_claims(run).is_empty(), "{:?}", complete_claims(run));
    assert_eq!(run.cdx["metadata"]["component"]["purl"], "pkg:generic/waybill-fixture-root@1");
}

#[test]
fn a_chart_that_cannot_be_read_is_recorded() {
    assert_helm_lost(&case("helm-unparsable-after", chart_with(b"name: [unclosed\n  version: : :\n")));
    assert_helm_lost(&case("helm-not-text-after", chart_with(b"name: \xff\xfe\n")));
    assert_helm_lost(&case("helm-no-name-after", chart_with(b"apiVersion: v2\nversion: 1.0.0\n")));
}

/// P4: inside an opened archive, the record names the file there.
#[test]
fn a_chart_that_cannot_be_read_inside_an_archive_is_recorded() {
    let run = case("helm-unparsable-in-tar-after", |root: &Path| {
        let members = vec![file("Chart.yaml", b"name: [unclosed\n"), file("templates/deployment.yaml", DEPLOYMENT.as_bytes())];
        put(root, "waybill-fixture-inner.tar.gz", &gzip(&tar(&members)));
    });
    assert_eq!(
        c255_everywhere(&run),
        vec![record("helm", "unreadable-input", Some("waybill-fixture-inner.tar.gz!/Chart.yaml"), None)]
    );
    assert_eq!(completeness(&run).0, "unknown");
}

/// P5: the root is inferred, and what the scan lost could be anywhere
/// (spec 1695).
#[test]
fn an_unreadable_chart_withdraws_an_inferred_root() {
    let run = case_how(
        "helm-unparsable-project-after",
        |root: &Path| {
            put(root, "Chart.yaml", b"name: [unclosed\n");
            write(root, "app/go.mod", "module example.invalid/waybill-fixture/app\n\ngo 1.21\n");
            write(root, "app/main.go", "package main\n\nfunc main() {}\n");
        },
        How { unnamed: true, ..How::default() },
    );
    assert_eq!(run.cdx["metadata"]["component"]["purl"], "pkg:generic/waybill-fixture-root@0.0.0");
    let selection: Value =
        serde_json::from_str(doc_prop(&run, "waybill:root-selection-heuristic").unwrap()).unwrap();
    assert_eq!(selection["lost-catalogers"], serde_json::json!(["helm"]));
    assert!(has(&run.cdx, "pkg:golang/example.invalid/waybill-fixture/app"), "{:?}", purls(&run.cdx));
}

/// P6, as amended by spec 1994 (#1864): a lock file or a packaged subchart
/// that cannot be read costs that part only, and is recorded as that part
/// (a render that fails falls back: the `helm-chart-render` baseline).
#[test]
fn a_partial_helm_loss_is_recorded_as_partial() {
    let lock = scan(
        &tree(|root: &Path| {
            helm_chart_tree(root);
            write(root, "Chart.lock", "dependencies: [unclosed\n");
        })
        .1,
        How::default(),
    );
    assert_eq!(failures(&lock.cdx), vec![record("helm", "unreadable-entry", Some("Chart.lock"), None)]);
    assert!(has(&lock.cdx, "pkg:helm/local/waybill-fixture-chart@1.2.3"), "{:?}", purls(&lock.cdx));

    let subchart = scan(
        &tree(|root: &Path| {
            helm_chart_tree(root);
            write(root, "charts/waybill-fixture-broken-0.1.0.tgz", "not a gzip tar");
        })
        .1,
        How::default(),
    );
    assert_eq!(
        failures(&subchart.cdx),
        vec![record("helm", "unreadable-entry", Some("charts/waybill-fixture-broken-0.1.0.tgz"), None)]
    );
    assert!(has(&subchart.cdx, "pkg:helm/local/waybill-fixture-chart@1.2.3"));
    assert!(subchart.warnings.iter().any(|w| w.contains("failed to process subchart tarball")), "{:?}", subchart.warnings);

    // No `Chart.yaml` at all: nothing from Helm, nothing recorded.
    let none = scan(&tree(other_tree).1, How::default());
    assert!(failures(&none.cdx).is_empty());
}

// ---------------------------------------------------------------------
// User Story 4: `--include-legacy-rpmdb` says what it does (P7).
// ---------------------------------------------------------------------

// Spec 1994 (#1863) replaced P7's "warns and changes nothing": the flag was
// removed, and its variable is ignored with a warning.
const IGNORED: &str = "WAYBILL_INCLUDE_LEGACY_RPMDB is ignored";

fn berkeley_rpm_tree(root: &Path) {
    write(root, "etc/os-release", "ID=rocky\nVERSION_ID=9.3\n");
    write(root, "var/lib/rpm/Packages", "waybill-fixture berkeley db\n");
}

#[test]
fn the_legacy_rpmdb_variable_warns_and_changes_nothing() {
    for build in [other_tree as fn(&Path), berkeley_rpm_tree] {
        let (_dir, root) = tree(build);
        let plain = scan(&root, How::default());
        assert!(!plain.warnings.iter().any(|w| w.contains(IGNORED)), "{:?}", plain.warnings);
        let run = scan(&root, How { env: &[("WAYBILL_INCLUDE_LEGACY_RPMDB", "true")], ..How::default() });
        assert_eq!(run.warnings.iter().filter(|w| w.contains(IGNORED)).count(), 1, "{:?}", run.warnings);
        assert_eq!(documents(&run)[..3], documents(&plain)[..3], "the variable changed a document");
        let mut rest = run.warnings.clone();
        rest.retain(|w| !w.contains(IGNORED));
        assert_eq!(rest, plain.warnings, "the variable changed another warning");
    }
    // A Berkeley DB database is still recorded as a known gap (spec 1696).
    let (_dir, root) = tree(berkeley_rpm_tree);
    let run = scan(&root, How::default());
    assert!(failures(&run.cdx).contains(&record("rpm", "unsupported-database-format", Some("var/lib/rpm/Packages"), None)));
}

#[test]
fn the_legacy_rpmdb_flag_is_rejected_before_any_scan() {
    let (_dir, root) = tree(berkeley_rpm_tree);
    let o = Command::new(common::bin())
        .args(["--offline", "--include-legacy-rpmdb", "sbom", "scan", "--path"])
        .arg(&root)
        .output()
        .unwrap();
    assert_eq!(o.status.code(), Some(2));
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(err.contains("--include-legacy-rpmdb was removed"), "{err}");
    assert!(!err.contains(IGNORED), "{err}");
}

#[test]
fn the_help_does_not_list_the_legacy_rpmdb_flag() {
    for args in [&["sbom", "scan", "--help"][..], &["--include-legacy-rpmdb", "sbom", "--help"][..]] {
        let o = Command::new(common::bin()).args(args).output().unwrap();
        assert!(o.status.success(), "{args:?}");
        assert!(!String::from_utf8_lossy(&o.stdout).contains("include-legacy-rpmdb"), "{args:?}");
    }
}
