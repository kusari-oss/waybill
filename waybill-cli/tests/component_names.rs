//! Spec 1993: a document names each component by what its manifest,
//! lockfile or archive says, and records what it could not read instead of
//! inventing a name or losing a chart (#2109, #2107, #1211, #1781, #1829).
//!
//! The trees are `fixtures/component_names/`, copied from the spec's probe
//! (`specs/1993-component-names/measurements/trees/`); the archive trees are
//! built here, as `measurements/mkarchives.py` builds them. Synthetic names
//! only.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

use crate::common;

use std::collections::BTreeSet;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

struct Scan {
    cdx: Value,
    spdx2: Value,
    spdx3: Value,
    /// The three documents, normalised for comparison (`normalize_*_for_golden`).
    normalized: [String; 3],
}

/// `fixtures/component_names/<tree>`, copied under `work`.
fn tree(work: &Path, name: &str) -> PathBuf {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/component_names").join(name);
    let dst = work.join(name);
    copy_dir(&src, &dst);
    dst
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

const GEMFILE: &[u8] = b"source 'https://rubygems.org'\ngem 'waybill-fixture-dep'\n";

/// A tar of `files`, gzipped with no timestamp when `gz`, so every build of
/// a tree is byte-identical (as `mkarchives.py`'s are).
fn tar_bytes(files: &[(&str, &[u8])], gz: bool) -> Vec<u8> {
    let mut b = tar::Builder::new(Vec::new());
    for (name, data) in files {
        let mut h = tar::Header::new_ustar();
        h.set_path(name).unwrap();
        h.set_size(data.len() as u64);
        h.set_mode(0o644);
        h.set_mtime(0);
        h.set_cksum();
        b.append(&h, *data).unwrap();
    }
    let raw = b.into_inner().unwrap();
    if !gz {
        return raw;
    }
    let mut e = flate2::GzBuilder::new().mtime(0).write(Vec::new(), flate2::Compression::default());
    e.write_all(&raw).unwrap();
    e.finish().unwrap()
}

fn put(root: &Path, rel: &str, bytes: &[u8]) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, bytes).unwrap();
}

/// The archive trees of `measurements/mkarchives.py`, by name.
fn archive_tree(work: &Path, name: &str) -> PathBuf {
    let root = work.join(name);
    std::fs::create_dir_all(&root).unwrap();
    let data = tar_bytes(&[("Gemfile", GEMFILE)], true);
    let tarball = |r: &Path, rel: &str| put(r, rel, &tar_bytes(&[("Gemfile", GEMFILE)], true));
    match name {
        "archive-gem-bare" => put(&root, "pkg/waybill-fixture-app.gem", &tar_bytes(&[("data.tar.gz", &data)], false)),
        "archive-gem-meta" => {
            let meta = {
                let mut e = flate2::GzBuilder::new().mtime(0).write(Vec::new(), flate2::Compression::default());
                e.write_all(
                    b"--- !ruby/object:Gem::Specification\nname: waybill-fixture-app\nversion: !ruby/object:Gem::Version\n  version: 1.2.3\n",
                )
                .unwrap();
                e.finish().unwrap()
            };
            put(&root, "pkg/waybill-fixture-app.gem", &tar_bytes(&[("metadata.gz", &meta), ("data.tar.gz", &data)], false));
        }
        "archive-two" | "archive-three" => {
            tarball(&root, "waybill-fixture-a-1.0.0.tar.gz");
            tarball(&root, "waybill-fixture-b-2.0.0.tar.gz");
            if name == "archive-three" {
                tarball(&root, "waybill-fixture-0-0.1.0.tar.gz");
            }
        }
        "archive-requirements" => put(
            &root,
            "waybill-fixture-py-1.0.0.tar.gz",
            &tar_bytes(&[("requirements.txt", b"waybill-fixture-dep==1.0.0\n")], true),
        ),
        "archive-npm-noname" => put(
            &root,
            "waybill-fixture-js-1.0.0.tar.gz",
            &tar_bytes(&[("package.json", b"{\"dependencies\":{\"waybill-fixture-dep\":\"1.0.0\"}}\n")], true),
        ),
        other => panic!("no archive tree {other}"),
    }
    root
}

/// An `--offline --include-declared-deps` scan of `root` in all three
/// formats, with a fresh `HOME` and every cache of waybill's at an empty
/// directory (the probe's invocation).
fn scan(work: &Path, root: &Path) -> Scan {
    scan_with(work, root, &[])
}

fn scan_with(work: &Path, root: &Path, extra: &[&str]) -> Scan {
    let n = {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static N: AtomicUsize = AtomicUsize::new(0);
        N.fetch_add(1, Ordering::Relaxed)
    };
    let d = work.join(format!("scan-{n}"));
    for sub in ["home", "config", "empty", "out"] {
        std::fs::create_dir_all(d.join(sub)).unwrap();
    }
    let out = |f: &str| d.join("out").join(f);
    let o = Command::new(common::bin())
        .env("HOME", d.join("home"))
        .env("XDG_CONFIG_HOME", d.join("config"))
        .env_remove("XDG_CACHE_HOME")
        .env("WAYBILL_DEPS_DEV_CACHE_DIR", d.join("empty"))
        .env("WAYBILL_STACK_SNAPSHOT_CACHE", d.join("empty"))
        .env("WAYBILL_NIXPKGS_CACHE", d.join("empty"))
        .env("WAYBILL_IDENTITY_CACHE_DIR", d.join("empty"))
        .env("WAYBILL_FIXED_TIMESTAMP", "2026-01-01T00:00:00Z")
        .arg("--offline")
        .args(["sbom", "scan", "--path"])
        .arg(root)
        .args(["--no-deep-hash", "--include-declared-deps", "--format", "cyclonedx-json,spdx-2.3-json,spdx-3-json"])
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
    Scan { cdx: p(&raw[0]), spdx2: p(&raw[1]), spdx3: p(&raw[2]), normalized }
}

fn fresh() -> tempfile::TempDir {
    tempfile::tempdir().unwrap()
}

/// Every component, nested ones and the document's subject included.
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

fn prop<'a>(v: &'a Value, name: &str) -> Option<&'a str> {
    v.get("properties")?.as_array()?.iter().find(|p| p["name"] == name)?.get("value")?.as_str()
}

fn doc_prop<'a>(doc: &'a Value, name: &str) -> Option<&'a str> {
    prop(&doc["metadata"], name)
}

/// Every package URL in the document, sorted.
fn purls(doc: &Value) -> BTreeSet<String> {
    components(doc).iter().filter_map(|c| c["purl"].as_str()).map(str::to_string).collect()
}

fn component<'a>(doc: &'a Value, purl: &str) -> &'a Value {
    components(doc)
        .into_iter()
        .find(|c| c["purl"].as_str() == Some(purl))
        .unwrap_or_else(|| panic!("no component {purl} in {:?}", purls(doc)))
}

/// `ref -> dependsOn` for every component with an edge.
fn edges(doc: &Value) -> BTreeSet<(String, String)> {
    doc["dependencies"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|d| {
            let from = d["ref"].as_str().unwrap_or_default().to_string();
            d["dependsOn"].as_array().into_iter().flatten().filter_map(Value::as_str).map(move |t| (from.clone(), t.to_string()))
        })
        .collect()
}

fn c104(doc: &Value) -> (String, String) {
    (
        doc_prop(doc, "waybill:graph-completeness").unwrap_or("-").to_string(),
        doc_prop(doc, "waybill:graph-completeness-reason").unwrap_or("").to_string(),
    )
}

/// C341's records, as `(file, declaration, reason)`.
fn unnamed(doc: &Value) -> Vec<(String, String, String)> {
    let Some(raw) = doc_prop(doc, "waybill:unnamed-declarations") else { return Vec::new() };
    let v: Value = serde_json::from_str(raw).unwrap();
    v.as_array()
        .unwrap()
        .iter()
        .map(|r| {
            let s = |k: &str| r[k].as_str().unwrap_or_default().to_string();
            (s("file"), s("declaration"), s("reason"))
        })
        .collect()
}

/// Every text value in an SPDX document (2.3 or 3), for checking that a
/// value reached it.
fn spdx_text(doc: &Value) -> String {
    doc.to_string()
}

// ---------------------------------------------------------------------------
// Controls (unchanged on main and on the head)
// ---------------------------------------------------------------------------

fn s1993_control_gem_plain(s: &Scan) {
    assert_eq!(c104(&s.cdx).0, "complete");
    assert!(edges(&s.cdx).contains(&(
        "pkg:gem/waybill-fixture-user@1.0.0".to_string(),
        "pkg:gem/waybill-fixture-native@1.17.2".to_string()
    )));
    assert!(prop(component(&s.cdx, "pkg:gem/waybill-fixture-native@1.17.2"), "waybill:gem-platforms").is_none());
}

/// A `.gem` whose `metadata.gz` names it is claimed and never opened.
#[test]
fn s1993_control_archive_gem_meta() {
    let w = fresh();
    let s = scan(w.path(), &archive_tree(w.path(), "archive-gem-meta"));
    let p = purls(&s.cdx);
    assert!(p.contains("pkg:gem/waybill-fixture-app@1.2.3"), "{p:?}");
    assert!(!p.iter().any(|x| x.starts_with("pkg:generic/") && x.contains("@0.0.0-unknown")), "{p:?}");
}

/// A literal image is a docker component; nothing is recorded as unnamed.
#[test]
fn s1993_control_helm_literal() {
    let w = fresh();
    let s = scan(w.path(), &tree(w.path(), "helm-literal"));
    let p = purls(&s.cdx);
    assert!(p.contains("pkg:docker/docker.io/waybill-fixture/literal@3.0.0"), "{p:?}");
    assert!(p.contains("pkg:helm/local/waybill-fixture-chart@1.0.0"), "{p:?}");
    assert!(unnamed(&s.cdx).is_empty(), "{:?}", unnamed(&s.cdx));
    for doc in [&s.spdx2, &s.spdx3] {
        assert!(spdx_text(doc).contains("waybill-fixture/literal"));
    }
    assert!(s.normalized.iter().all(|d| !d.contains("__PLACEHOLDER_")));
}

fn s1993_control_pip_plain(s: &Scan) {
    let pypi: BTreeSet<String> = purls(&s.cdx).into_iter().filter(|p| p.starts_with("pkg:pypi/")).collect();
    assert_eq!(
        pypi,
        [
            "pkg:pypi/waybill-fixture-app@0.1.0",
            "pkg:pypi/waybill-fixture-dotted@5.0",
            "pkg:pypi/waybill-fixture-mixed@2.1",
            "pkg:pypi/waybill-fixture-plain@3.0"
        ]
        .map(String::from)
        .into(),
    );
}

/// `--helm-render`, rendered or fallen back (whether `helm` is on `PATH`
/// varies by host): the literal image is a docker component either way.
#[test]
fn s1993_control_helm_render() {
    let w = fresh();
    let s = scan_with(w.path(), &tree(w.path(), "helm-literal"), &["--helm-render"]);
    assert!(purls(&s.cdx).contains("pkg:docker/docker.io/waybill-fixture/literal@3.0.0"));
}

// ---------------------------------------------------------------------------
// US1: a chart is read, whatever its templates and dependencies hold
// ---------------------------------------------------------------------------

/// The CycloneDX composition aggregates whose assemblies hold a component
/// of `purl_prefix`.
fn compositions_of(doc: &Value, purl_prefix: &str) -> Vec<String> {
    doc["compositions"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|c| {
            c["assemblies"].as_array().into_iter().flatten().filter_map(Value::as_str).any(|a| a.starts_with(purl_prefix))
        })
        .filter_map(|c| c["aggregate"].as_str().map(str::to_string))
        .collect()
}

/// #2107: a dependency without `version` is a versionless component, and
/// the chart, its other dependency and its image are read.
#[test]
fn s1993_us1_a_dependency_without_a_version_loses_nothing() {
    let w = fresh();
    let s = scan(w.path(), &tree(w.path(), "helm-nover"));
    let p = purls(&s.cdx);
    for want in [
        "pkg:helm/local/waybill-fixture-chart@1.0.0",
        "pkg:helm/example.invalid/waybill-fixture-withver@2.0.0",
        "pkg:helm/example.invalid/waybill-fixture-nover",
        "pkg:docker/docker.io/waybill-fixture/literal@3.0.0",
    ] {
        assert!(p.contains(want), "{want} missing from {p:?}");
    }
    let nover = component(&s.cdx, "pkg:helm/example.invalid/waybill-fixture-nover");
    assert!(prop(nover, "waybill:requirement-ranges").is_none(), "{nover:#}");
    assert_ne!(c104(&s.cdx).0, "unknown", "{:?}", c104(&s.cdx));
    assert!(!c104(&s.cdx).1.contains("cataloger-failed"), "{:?}", c104(&s.cdx));
    for doc in [&s.spdx2, &s.spdx3] {
        assert!(spdx_text(doc).contains("pkg:helm/example.invalid/waybill-fixture-nover"));
    }
}

/// FR-002: an entry that cannot be read loses only itself, and is recorded.
#[test]
fn s1993_us1_an_unreadable_dependency_loses_only_itself() {
    let w = fresh();
    let root = w.path().join("helm-noname");
    put(
        &root,
        "Chart.yaml",
        b"apiVersion: v2\nname: waybill-fixture-chart\nversion: 1.0.0\ndependencies:\n  - repository: https://example.invalid/charts\n    version: 1.0.0\n  - name: waybill-fixture-withver\n    version: 2.0.0\n    repository: https://example.invalid/charts\n",
    );
    let s = scan(w.path(), &root);
    let p = purls(&s.cdx);
    assert!(p.contains("pkg:helm/local/waybill-fixture-chart@1.0.0"), "{p:?}");
    assert!(p.contains("pkg:helm/example.invalid/waybill-fixture-withver@2.0.0"), "{p:?}");
    let records = unnamed(&s.cdx);
    assert_eq!(records.len(), 1, "{records:?}");
    assert_eq!((records[0].0.as_str(), records[0].2.as_str()), ("Chart.yaml", "helm-dependency-unreadable"), "{records:?}");
    assert!(c104(&s.cdx).1.contains("declarations-unread: 1 helm"), "{:?}", c104(&s.cdx));
}

/// #2109: a templated reference is a record, not a placeholder component,
/// and two of the same shape are two records.
#[test]
fn s1993_us1_a_templated_image_is_recorded_not_named() {
    let w = fresh();
    let s = scan(w.path(), &tree(w.path(), "helm-placeholder"));
    for d in &s.normalized {
        assert!(!d.contains("__PLACEHOLDER_"), "a placeholder remains");
        assert!(!d.contains("waybill:image-ref-raw") && !d.contains("waybill:image-ref-unresolved"));
    }
    let records: BTreeSet<(String, String, String)> = unnamed(&s.cdx).into_iter().collect();
    let want: BTreeSet<(String, String, String)> = [
        "{{ .Values.a.registry }}/{{ .Values.a.repository }}:{{ .Values.a.tag }}",
        "{{ .Values.b.registry }}/{{ .Values.b.repository }}:{{ .Values.b.tag }}",
        "{{ .Values.c.repository }}@sha256:{{ .Values.c.digest }}",
    ]
    .into_iter()
    .map(|r| ("templates/deploy.yaml".to_string(), r.to_string(), "helm-image-templated".to_string()))
    .collect();
    assert_eq!(records, want);
    assert!(c104(&s.cdx).1.contains("declarations-unread: 3 helm"), "{:?}", c104(&s.cdx));
    assert_ne!(c104(&s.cdx).0, "complete");
    for prefix in ["pkg:helm/", "pkg:docker/"] {
        let a = compositions_of(&s.cdx, prefix);
        assert!(!a.is_empty() && a.iter().all(|x| x != "complete"), "{prefix}: {a:?}");
    }
    assert!(purls(&s.cdx).contains("pkg:docker/docker.io/waybill-fixture/literal@3.0.0"));
    for doc in [&s.spdx2, &s.spdx3] {
        assert!(spdx_text(doc).contains("helm-image-templated"));
    }
}

/// FR-010: a dependency's source is its `Chart.yaml`, and each kind of helm
/// entry has its own reason.
#[test]
fn s1993_us1_sources_and_reasons_describe_each_entry() {
    let w = fresh();
    let s = scan(w.path(), &tree(w.path(), "helm-withver"));
    let dep = component(&s.cdx, "pkg:helm/example.invalid/waybill-fixture-withver@2.0.0");
    assert_eq!(prop(dep, "waybill:source-files"), Some("[\"Chart.yaml\"]"), "{dep:#}");
    let reason = |purl: &str| prop(component(&s.cdx, purl), "waybill:unresolved-reason").unwrap_or_default().to_string();
    let image = reason("pkg:docker/docker.io/waybill-fixture/literal@3.0.0");
    let chart = reason("pkg:helm/local/waybill-fixture-chart@1.0.0");
    let dependency = reason("pkg:helm/example.invalid/waybill-fixture-withver@2.0.0");
    assert!(!image.contains("Chart.yaml dependency"), "{image}");
    assert!(!chart.contains("Chart.yaml dependency"), "{chart}");
    assert!(dependency.contains("Chart.yaml dependency"), "{dependency}");
    assert!(image != chart && chart != dependency && image != dependency);
}

// ---------------------------------------------------------------------------
// US2: a platform-specific gem keeps its upstream version
// ---------------------------------------------------------------------------

/// #1211: the platform variants of one gem version are one component, at
/// the upstream version, carrying the lockfile's platforms; its dependent's
/// edge reaches it, and no variant is called dead.
fn s1993_us2_platform_variants_are_one_gem(plain: &Scan) {
    let w = fresh();
    let s = scan(w.path(), &tree(w.path(), "gem-platform"));
    let gems: BTreeSet<String> = purls(&s.cdx).into_iter().filter(|p| p.starts_with("pkg:gem/")).collect();
    assert_eq!(
        gems,
        ["pkg:gem/waybill-fixture-native@1.17.2", "pkg:gem/waybill-fixture-user@1.0.0"].map(String::from).into(),
    );
    let native = component(&s.cdx, "pkg:gem/waybill-fixture-native@1.17.2");
    assert_eq!(native["version"], "1.17.2");
    assert_eq!(prop(native, "waybill:gem-platforms"), Some(r#"["ruby","arm64-darwin","x86_64-linux"]"#), "{native:#}");
    assert!(edges(&s.cdx).contains(&(
        "pkg:gem/waybill-fixture-user@1.0.0".to_string(),
        "pkg:gem/waybill-fixture-native@1.17.2".to_string()
    )));
    for c in components(&s.cdx) {
        assert_ne!(prop(c, "waybill:orphan-reason"), Some("dead-lockfile-entry"), "{c:#}");
    }
    assert_eq!(c104(&s.cdx), c104(&plain.cdx));
    for doc in [&s.spdx2, &s.spdx3] {
        let t = spdx_text(doc);
        assert!(t.contains("waybill:gem-platforms") && !t.contains("1.17.2-arm64-darwin"));
    }
}

/// Spec 2022: the checks above, each formerly its own test scanning `gem-plain`,
/// run against one scan; a failure names every check that failed.
#[test]
fn the_gem_plain_scan_passes_every_check() {
    let w = fresh();
    let s = scan(w.path(), &tree(w.path(), "gem-plain"));
    crate::common::checks::run(
        &s,
        &[
            ("s1993_control_gem_plain", s1993_control_gem_plain),
            ("s1993_us2_platform_variants_are_one_gem", s1993_us2_platform_variants_are_one_gem),
        ],
    );
}

/// #1211: a gem locked only for platforms (no `ruby` line) is still one
/// component at its upstream version; a platform with a hyphen is kept as
/// the lockfile writes it.
#[test]
fn s1993_us2_platform_only_gems() {
    let w = fresh();
    let root = w.path().join("gem-platform-only");
    put(&root, "Gemfile", b"source 'https://rubygems.org'\ngem 'waybill-fixture-musl'\n");
    put(
        &root,
        "Gemfile.lock",
        b"GEM\n  remote: https://rubygems.org/\n  specs:\n    waybill-fixture-musl (2.0.0-x86_64-linux-musl)\n    waybill-fixture-musl (2.0.0-aarch64-linux-musl)\n\nPLATFORMS\n  x86_64-linux-musl\n\nDEPENDENCIES\n  waybill-fixture-musl\n\nBUNDLED WITH\n   2.5.0\n",
    );
    let s = scan(w.path(), &root);
    let c = component(&s.cdx, "pkg:gem/waybill-fixture-musl@2.0.0");
    assert_eq!(prop(c, "waybill:gem-platforms"), Some(r#"["x86_64-linux-musl","aarch64-linux-musl"]"#), "{c:#}");
    assert!(!purls(&s.cdx).iter().any(|p| p.contains("@2.0.0-")), "{:?}", purls(&s.cdx));
}

// ---------------------------------------------------------------------------
// US3: a pip name spelled differently from its lock entry is one component
// ---------------------------------------------------------------------------

fn pypi_purls(doc: &Value) -> BTreeSet<String> {
    purls(doc).into_iter().filter(|p| p.starts_with("pkg:pypi/")).collect()
}

/// No pypi package URL keeps a `.`, `_` or upper-case letter in its name.
fn assert_pep503(doc: &Value) {
    for p in pypi_purls(doc) {
        let name = p.trim_start_matches("pkg:pypi/").split('@').next().unwrap_or_default();
        assert!(!name.contains(['.', '_']) && name == name.to_lowercase(), "{p}");
    }
}

/// #1781: pyproject spellings that are not PEP 503 match their lock entries.
fn s1993_us3_pyproject_spellings_match_the_lock(plain: &Scan) {
    let w = fresh();
    let s = scan(w.path(), &tree(w.path(), "pip-pyproject"));
    assert_eq!(pypi_purls(&s.cdx), pypi_purls(&plain.cdx));
    assert!(!pypi_purls(&s.cdx).iter().any(|p| p.ends_with("@unresolved")));
    assert_pep503(&s.cdx);
}

/// Spec 2022: the checks above, each formerly its own test scanning `pip-plain`,
/// run against one scan; a failure names every check that failed.
#[test]
fn the_pip_plain_scan_passes_every_check() {
    let w = fresh();
    let s = scan(w.path(), &tree(w.path(), "pip-plain"));
    crate::common::checks::run(
        &s,
        &[
            ("s1993_control_pip_plain", s1993_control_pip_plain),
            ("s1993_us3_pyproject_spellings_match_the_lock", s1993_us3_pyproject_spellings_match_the_lock),
        ],
    );
}

/// #1781: a dotted `requirements.txt` pin is the lock entry's component, and
/// the root's edge goes to it.
#[test]
fn s1993_us3_a_dotted_requirement_is_the_locked_component() {
    let w = fresh();
    let s = scan(w.path(), &tree(w.path(), "pip-requirements"));
    let p = pypi_purls(&s.cdx);
    assert!(p.contains("pkg:pypi/waybill-fixture-dotted@5.0"), "{p:?}");
    assert_pep503(&s.cdx);
    assert!(
        edges(&s.cdx).iter().any(|(_, to)| to == "pkg:pypi/waybill-fixture-dotted@5.0"),
        "{:?}",
        edges(&s.cdx)
    );
    for doc in [&s.spdx2, &s.spdx3] {
        assert!(!spdx_text(doc).contains("pkg:pypi/waybill.fixture.dotted"));
    }
}

/// #1781: a declaration is covered by an entry whose own name is not PEP
/// 503 (`Waybill_Fixture_Mixed==2.1` in `requirements.txt`), so it is no
/// `@unresolved` twin (mutation P3: the covered set keys PEP 503 names).
#[test]
fn s1993_us3_coverage_by_a_differently_spelled_entry() {
    let w = fresh();
    let root = w.path().join("pip-spelled-cover");
    put(&root, "requirements.txt", b"Waybill_Fixture_Mixed==2.1\n");
    put(
        &root,
        "pyproject.toml",
        b"[project]\nname = \"waybill-fixture-app\"\nversion = \"0.1.0\"\ndependencies = [\"waybill-fixture-mixed\"]\n",
    );
    let s = scan(w.path(), &root);
    let p = pypi_purls(&s.cdx);
    assert!(p.contains("pkg:pypi/waybill-fixture-mixed@2.1"), "{p:?}");
    assert!(!p.iter().any(|x| x.ends_with("@unresolved")), "{p:?}");
}

/// FR-007: beside a `uv.lock` that does not lock it, a declaration's reason
/// names that lockfile instead of saying there is none.
#[test]
fn s1993_us3_the_reason_names_the_lockfile() {
    let w = fresh();
    let s = scan(w.path(), &tree(w.path(), "pip-unlocked"));
    let c = component(&s.cdx, "pkg:pypi/waybill-fixture-unlocked@unresolved");
    assert_eq!(prop(c, "waybill:unresolved-reason"), Some("declared in pyproject.toml; not in uv.lock"), "{c:#}");
}

// ---------------------------------------------------------------------------
// US4: a module inside an archive is named after the archive
// ---------------------------------------------------------------------------

fn numbered_modules(doc: &Value) -> Vec<String> {
    purls(doc)
        .into_iter()
        .filter(|p| {
            p.strip_prefix("pkg:generic/")
                .and_then(|rest| rest.split('@').next())
                .is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
        })
        .collect()
}

/// #1829: a gemspec-less `Gemfile` inside a `.gem` is named after the `.gem`.
#[test]
fn s1993_us4_a_gem_archive_module_is_named_after_the_gem() {
    let w = fresh();
    let s = scan(w.path(), &archive_tree(w.path(), "archive-gem-bare"));
    assert!(numbered_modules(&s.cdx).is_empty(), "{:?}", numbered_modules(&s.cdx));
    assert!(purls(&s.cdx).contains("pkg:generic/waybill-fixture-app@0.0.0-unknown"), "{:?}", purls(&s.cdx));
}

/// #1829: a source tarball's module takes its name and version from the
/// tarball, and adding another archive renames nothing.
#[test]
fn s1993_us4_archive_modules_do_not_depend_on_other_archives() {
    let w = fresh();
    let two = scan(w.path(), &archive_tree(w.path(), "archive-two"));
    let three = scan(w.path(), &archive_tree(w.path(), "archive-three"));
    for s in [&two, &three] {
        let p = purls(&s.cdx);
        assert!(p.contains("pkg:generic/waybill-fixture-a@1.0.0"), "{p:?}");
        assert!(p.contains("pkg:generic/waybill-fixture-b@2.0.0"), "{p:?}");
        assert!(numbered_modules(&s.cdx).is_empty(), "{:?}", numbered_modules(&s.cdx));
    }
    assert!(purls(&three.cdx).contains("pkg:generic/waybill-fixture-0@0.1.0"), "{:?}", purls(&three.cdx));
}

/// #1829: other readers that name a module after its directory do the same
/// inside an archive: an sbt project with no `name :=`.
#[test]
fn s1993_us4_an_sbt_root_in_an_archive_is_named_after_the_archive() {
    let w = fresh();
    let root = w.path().join("archive-sbt");
    put(
        &root,
        "waybill-fixture-scala-3.1.0.tar.gz",
        &tar_bytes(&[("build.sbt", b"scalaVersion := \"3.3.1\"\nlibraryDependencies += \"org.example\" %% \"waybill-fixture-dep\" % \"1.0.0\"\n")], true),
    );
    let s = scan(w.path(), &root);
    // On main this was `pkg:maven/unknown/1_3`, after the extraction
    // directory's counter.
    let p = purls(&s.cdx);
    assert!(p.contains("pkg:maven/unknown/waybill-fixture-scala_3"), "{p:?}");
    assert!(!p.iter().any(|x| x.starts_with("pkg:maven/unknown/1_")), "{p:?}");
}

/// The controls: other readers' modules in archives are unchanged.
#[test]
fn s1993_us4_controls_are_unchanged() {
    let w = fresh();
    for name in ["archive-requirements", "archive-npm-noname"] {
        let s = scan(w.path(), &archive_tree(w.path(), name));
        assert!(numbered_modules(&s.cdx).is_empty(), "{name}: {:?}", purls(&s.cdx));
    }
}
