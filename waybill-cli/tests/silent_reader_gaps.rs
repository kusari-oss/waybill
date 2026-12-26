//! Spec 2013: Helm charts below the scan root (#2108), `.deps.json` targets
//! (#2123) and rules_jvm_external's `maven_install.json` (#2124). Trees built
//! in code, as `measurements/probe.py` builds them. Synthetic names only.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

use crate::common;

use std::path::Path;
use std::process::Command;

use serde_json::{json, Value};

fn put(root: &Path, rel: &str, data: &str) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, data).unwrap();
}

fn scan(root: &Path) -> Value {
    let d = tempfile::tempdir().unwrap();
    let out = d.path().join("o.cdx.json");
    let o = Command::new(common::bin())
        .env("HOME", d.path())
        .env_remove("XDG_CACHE_HOME")
        .env("WAYBILL_DEPS_DEV_CACHE_DIR", d.path().join("empty"))
        .args(["--offline", "sbom", "scan", "--path"])
        .arg(root)
        .args(["--no-deep-hash", "--format", "cyclonedx-json", "--output"])
        .arg(format!("cyclonedx-json={}", out.display()))
        .output()
        .unwrap();
    assert!(o.status.success(), "scan failed: {}", String::from_utf8_lossy(&o.stderr));
    serde_json::from_slice(&std::fs::read(out).unwrap()).unwrap()
}

fn meta(doc: &Value, name: &str) -> Option<String> {
    doc["metadata"]["properties"].as_array().into_iter().flatten().find(|p| p["name"] == name).and_then(|p| p["value"].as_str()).map(str::to_string)
}

fn purls(doc: &Value) -> Vec<String> {
    let mut out = Vec::new();
    fn walk(cs: &Value, out: &mut Vec<String>) {
        for c in cs.as_array().into_iter().flatten() {
            if let Some(p) = c["purl"].as_str() {
                out.push(p.to_string());
            }
            walk(&c["components"], out);
        }
    }
    walk(&doc["components"], &mut out);
    out.sort();
    out
}

fn subject_ref(doc: &Value) -> String {
    doc["metadata"]["component"]["bom-ref"].as_str().unwrap().to_string()
}

fn depends_on(doc: &Value, from: &str) -> Vec<String> {
    let mut out: Vec<String> = doc["dependencies"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|d| d["ref"].as_str() == Some(from))
        .flat_map(|d| d["dependsOn"].as_array().cloned().unwrap_or_default())
        .filter_map(|v| v.as_str().map(str::to_string))
        .collect();
    out.sort();
    out
}

/// The refs whose own dependency list the compositions claim `aggregate`.
fn claimed(doc: &Value, aggregate: &str) -> Vec<String> {
    let mut out: Vec<String> = doc["compositions"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|c| c["aggregate"] == aggregate)
        .flat_map(|c| c["dependencies"].as_array().cloned().unwrap_or_default())
        .filter_map(|v| v.as_str().map(str::to_string))
        .collect();
    out.sort();
    out
}

/// C255's `(file, reason)` items, or C341's `(declaration, reason)`.
fn records(doc: &Value, row: &str, first: &str) -> Vec<(String, String)> {
    meta(doc, row)
        .map(|s| serde_json::from_str::<Vec<Value>>(&s).unwrap())
        .unwrap_or_default()
        .iter()
        .map(|d| (d[first].as_str().unwrap().to_string(), d["reason"].as_str().unwrap().to_string()))
        .collect()
}

// --- Helm (#2108) ---

fn chart(root: &Path, dir: &str, name: &str, deps: &[&str], image: Option<&str>) {
    let mut body = format!("apiVersion: v2\nname: {name}\nversion: 1.0.0\n");
    if !deps.is_empty() {
        body.push_str("dependencies:\n");
        for d in deps {
            body.push_str(&format!("  - name: {d}\n    version: 2.3.4\n    repository: https://example.invalid/charts\n"));
        }
    }
    let prefix = if dir.is_empty() { String::new() } else { format!("{dir}/") };
    put(root, &format!("{prefix}Chart.yaml"), &body);
    if let Some(image) = image {
        put(root, &format!("{prefix}templates/deploy.yaml"), &format!("spec:\n  containers:\n    - image: {image}\n"));
    }
}

const CHART: &str = "pkg:helm/local/waybill-fixture";
const DEP: &str = "pkg:helm/example.invalid/waybill-fixture-dep";

/// D1, D2: each chart below the root is read, depends on its own
/// dependency, and is what the subject depends on.
#[test]
fn charts_below_the_root_are_read_each_under_the_subject() {
    let t = tempfile::tempdir().unwrap();
    chart(t.path(), "stable/s", "waybill-fixture-s", &["waybill-fixture-dep-s"], None);
    chart(t.path(), "charts/c", "waybill-fixture-c", &["waybill-fixture-dep-c"], None);
    chart(t.path(), "top", "waybill-fixture-top", &["waybill-fixture-dep-top"], None);
    let doc = scan(t.path());
    assert_eq!(depends_on(&doc, &subject_ref(&doc)), [format!("{CHART}-c@1.0.0"), format!("{CHART}-s@1.0.0"), format!("{CHART}-top@1.0.0")]);
    for n in ["s", "c", "top"] {
        assert_eq!(depends_on(&doc, &format!("{CHART}-{n}@1.0.0")), [format!("{DEP}-{n}@2.3.4")], "chart {n}");
    }
    assert_ne!(meta(&doc, "waybill:graph-completeness").as_deref(), Some("complete"));
}

/// D2, at the root: the chart depends on its dependency, its subchart and
/// its image; the subchart on its own; the subject only on the root chart.
#[test]
fn a_root_chart_depends_on_its_dependencies_subcharts_and_images() {
    let t = tempfile::tempdir().unwrap();
    chart(t.path(), "", "waybill-fixture-root", &["waybill-fixture-dep-r"], Some("registry.example.invalid/waybill-fixture-img:1.0"));
    chart(t.path(), "charts/sub", "waybill-fixture-sub", &["waybill-fixture-dep-sub"], Some("registry.example.invalid/waybill-fixture-subimg:2.0"));
    let doc = scan(t.path());
    let root = format!("{CHART}-root@1.0.0");
    let sub = format!("{CHART}-sub@1.0.0");
    assert_eq!(depends_on(&doc, &subject_ref(&doc)), std::slice::from_ref(&root));
    assert_eq!(
        depends_on(&doc, &root),
        ["pkg:docker/registry.example.invalid/waybill-fixture-img@1.0".to_string(), format!("{DEP}-r@2.3.4"), sub.clone()]
    );
    assert_eq!(depends_on(&doc, &sub), ["pkg:docker/registry.example.invalid/waybill-fixture-subimg@2.0".to_string(), format!("{DEP}-sub@2.3.4")]);
}

/// D2: an image belongs to the chart whose templates name it.
#[test]
fn an_image_belongs_to_its_own_chart() {
    let t = tempfile::tempdir().unwrap();
    chart(t.path(), "a", "waybill-fixture-a", &[], Some("registry.example.invalid/waybill-fixture-a:1.0"));
    chart(t.path(), "b", "waybill-fixture-b", &[], Some("registry.example.invalid/waybill-fixture-b:1.0"));
    let doc = scan(t.path());
    assert_eq!(depends_on(&doc, &format!("{CHART}-a@1.0.0")), ["pkg:docker/registry.example.invalid/waybill-fixture-a@1.0"]);
    assert_eq!(depends_on(&doc, &format!("{CHART}-b@1.0.0")), ["pkg:docker/registry.example.invalid/waybill-fixture-b@1.0"]);
}

/// D3: a chart below the root that does not parse is C255, and the others
/// are read.
#[test]
fn an_unreadable_chart_below_the_root_is_recorded_and_the_rest_read() {
    let t = tempfile::tempdir().unwrap();
    chart(t.path(), "good", "waybill-fixture-good", &["waybill-fixture-dep-g"], None);
    put(t.path(), "bad/Chart.yaml", "apiVersion: v2\nname: [unclosed\n");
    let doc = scan(t.path());
    assert_eq!(depends_on(&doc, &format!("{CHART}-good@1.0.0")), [format!("{DEP}-g@2.3.4")]);
    assert_eq!(records(&doc, "waybill:cataloger-failures", "file"), [("bad/Chart.yaml".to_string(), "unreadable-entry".to_string())]);
}

/// D1: a skipped directory is not entered.
#[test]
fn a_chart_in_a_skipped_directory_is_not_read() {
    let t = tempfile::tempdir().unwrap();
    chart(t.path(), "node_modules/x", "waybill-fixture-x", &["waybill-fixture-dep-x"], None);
    chart(t.path(), "kept", "waybill-fixture-kept", &[], None);
    let doc = scan(t.path());
    assert_eq!(purls(&doc), [format!("{CHART}-kept@1.0.0")]);
}

/// D2: in a tree with a project, a chart still reaches the subject (a root
/// anchor), and is not the subject.
#[test]
fn a_chart_beside_a_project_reaches_the_subject() {
    let t = tempfile::tempdir().unwrap();
    put(t.path(), "pyproject.toml", "[project]\nname = \"waybill-fixture-app\"\nversion = \"0.1.0\"\ndependencies = []\n");
    chart(t.path(), "deploy/chart", "waybill-fixture-chart", &["waybill-fixture-dep-c"], None);
    let doc = scan(t.path());
    let chart_purl = format!("{CHART}-chart@1.0.0");
    assert!(depends_on(&doc, &subject_ref(&doc)).contains(&chart_purl), "{}", doc["dependencies"]);
    assert_ne!(doc["metadata"]["component"]["purl"].as_str(), Some(chart_purl.as_str()));
    let reason = meta(&doc, "waybill:graph-completeness-reason").unwrap_or_default();
    assert!(!reason.contains("orphaned-components-detected"), "{reason}");
}

// --- .deps.json (#2123) ---

const FW: &str = ".NETCoreApp,Version=v8.0";
const A: &str = "pkg:nuget/Waybill.Fixture.A@1.1.0";
const B: &str = "pkg:nuget/Waybill.Fixture.B@2.0.0";

fn libraries() -> Value {
    json!({
        "waybill-fixture-app/1.0.0": {"type": "project", "serviceable": false, "sha512": ""},
        "Waybill.Fixture.A/1.1.0": {"type": "package", "serviceable": true, "sha512": "sha512-A", "path": "x"},
        "Waybill.Fixture.B/2.0.0": {"type": "package", "serviceable": true, "sha512": "sha512-B", "path": "x"},
    })
}

fn target() -> Value {
    json!({
        "waybill-fixture-app/1.0.0": {"dependencies": {"Waybill.Fixture.A": "1.1.0"}},
        "Waybill.Fixture.A/1.1.0": {"dependencies": {"Waybill.Fixture.B": "2.0.0"}},
        "Waybill.Fixture.B/2.0.0": {},
    })
}

fn deps_json(root: &Path, targets: Value, libraries: Value, runtime: Option<&str>) {
    let mut doc = json!({"targets": targets, "libraries": libraries});
    if let Some(r) = runtime {
        doc["runtimeTarget"] = json!({"name": r, "signature": ""});
    }
    put(root, "app/waybill-fixture-app.deps.json", &doc.to_string());
}

/// D4: a package's dependencies come from the runtime target, and are then
/// claimed complete.
#[test]
fn deps_json_targets_are_edges() {
    let t = tempfile::tempdir().unwrap();
    deps_json(t.path(), json!({FW: target()}), libraries(), Some(FW));
    let doc = scan(t.path());
    assert_eq!(depends_on(&doc, A), [B]);
    assert_eq!(depends_on(&doc, &subject_ref(&doc)), [A]);
    let complete = claimed(&doc, "complete");
    assert!(complete.contains(&A.to_string()) && complete.contains(&B.to_string()), "{}", doc["compositions"]);
}

/// D4: a dependency no library gives leaves its package's list unread.
#[test]
fn a_dependency_with_no_library_leaves_the_list_unread() {
    let t = tempfile::tempdir().unwrap();
    let mut tg = target();
    tg["Waybill.Fixture.B/2.0.0"] = json!({"dependencies": {"Waybill.Fixture.Gone": "9.0.0"}});
    deps_json(t.path(), json!({FW: tg}), libraries(), Some(FW));
    let doc = scan(t.path());
    assert_eq!(claimed(&doc, "unknown"), [B]);
    assert!(claimed(&doc, "complete").contains(&A.to_string()));
}

/// D4: a dependency on a project is not an edge, and does not make the list unread.
#[test]
fn a_dependency_on_a_project_is_not_an_edge() {
    let t = tempfile::tempdir().unwrap();
    let mut tg = target();
    tg["Waybill.Fixture.A/1.1.0"] = json!({"dependencies": {"Waybill.Fixture.B": "2.0.0", "waybill-fixture-lib": "1.0.0"}});
    tg["waybill-fixture-lib/1.0.0"] = json!({"dependencies": {}});
    let mut libs = libraries();
    libs["waybill-fixture-lib/1.0.0"] = json!({"type": "project", "serviceable": false, "sha512": ""});
    deps_json(t.path(), json!({FW: tg}), libs, Some(FW));
    let doc = scan(t.path());
    assert_eq!(depends_on(&doc, A), [B]);
    assert!(claimed(&doc, "complete").contains(&A.to_string()));
}

/// D4: with no `runtimeTarget`, one target is read and two are not.
#[test]
fn without_a_runtime_target_only_a_single_target_is_read() {
    let t = tempfile::tempdir().unwrap();
    deps_json(t.path(), json!({FW: target()}), libraries(), None);
    assert_eq!(depends_on(&scan(t.path()), A), [B]);
    let t = tempfile::tempdir().unwrap();
    deps_json(t.path(), json!({FW: target(), format!("{FW}/linux-x64"): target()}), libraries(), None);
    let doc = scan(t.path());
    assert!(depends_on(&doc, A).is_empty());
    assert_eq!(claimed(&doc, "unknown"), [A, B]);
}

// --- maven_install.json (#2124) ---

const MA: &str = "pkg:maven/org.waybill.fixture/a@1.0";
const MB: &str = "pkg:maven/org.waybill.fixture/b@2.0";
const MB_LINUX: &str = "pkg:maven/org.waybill.fixture/b@2.0?classifier=linux-x86_64";
const MC_LINUX: &str = "pkg:maven/org.waybill.fixture/c@4.0?classifier=linux-x86_64";
const MP: &str = "pkg:maven/org.waybill.fixture/p@3.0?repository_url=https://maven.example.invalid/repo";
const CENTRAL: &str = "https://repo1.maven.org/maven2/";

fn v23(version: &str) -> Value {
    json!({
        "artifacts": {
            "org.waybill.fixture:a": {"shasums": {"jar": "aa".repeat(32)}, "version": "1.0"},
            "org.waybill.fixture:b": {"shasums": {"jar": "bb".repeat(32), "linux-x86_64": "cc".repeat(32), "sources": "dd".repeat(32)}, "version": "2.0"},
            "org.waybill.fixture:p": {"shasums": {"jar": "ee".repeat(32)}, "version": "3.0"},
        },
        "dependencies": {"org.waybill.fixture:a": ["org.waybill.fixture:b", "org.waybill.fixture:b:jar:linux-x86_64"]},
        "repositories": {
            CENTRAL: ["org.waybill.fixture:a", "org.waybill.fixture:b", "org.waybill.fixture:b:jar:linux-x86_64"],
            "https://maven.example.invalid/repo/": ["org.waybill.fixture:p"],
        },
        "version": version,
    })
}

fn component<'a>(doc: &'a Value, purl: &str) -> &'a Value {
    doc["components"].as_array().unwrap().iter().find(|c| c["purl"] == purl).unwrap_or_else(|| panic!("no {purl}: {:?}", purls(doc)))
}

/// D5, D6: versions 2 and 3, below the root and with no Bazel file at the
/// root: artifacts, classifier and repository qualifiers, hashes, edges, and
/// the lock's graph roots under the subject.
#[test]
fn maven_install_versions_2_and_3_are_read() {
    for v in ["2", "3"] {
        let t = tempfile::tempdir().unwrap();
        put(t.path(), "third_party/java/maven_install.json", &v23(v).to_string());
        let doc = scan(t.path());
        assert_eq!(purls(&doc), [MA, MB, MP], "version {v}");
        assert_eq!(depends_on(&doc, MA), [MB], "version {v}");
        assert_eq!(depends_on(&doc, &subject_ref(&doc)), [MA, MP], "version {v}");
        assert_eq!(component(&doc, MA)["hashes"][0]["content"], "aa".repeat(32));
        assert!(claimed(&doc, "complete").contains(&MA.to_string()), "version {v}: {}", doc["compositions"]);
    }
}

/// D6: version 1's `dependency_tree`.
#[test]
fn maven_install_version_1_is_read() {
    let t = tempfile::tempdir().unwrap();
    let doc = json!({"dependency_tree": {"version": "0.1.0", "dependencies": [
        {"coord": "org.waybill.fixture:a:1.0", "dependencies": ["org.waybill.fixture:b:2.0"], "sha256": "aa".repeat(32), "url": format!("{CENTRAL}org/waybill/fixture/a/1.0/a-1.0.jar")},
        {"coord": "org.waybill.fixture:b:2.0", "dependencies": [], "sha256": "bb".repeat(32), "url": "https://maven.example.invalid/repo/org/waybill/fixture/b/2.0/b-2.0.jar"},
    ]}});
    put(t.path(), "maven_install.json", &doc.to_string());
    let doc = scan(t.path());
    let b = "pkg:maven/org.waybill.fixture/b@2.0?repository_url=https://maven.example.invalid/repo";
    assert_eq!(purls(&doc), [MA, b]);
    assert_eq!(depends_on(&doc, MA), [b]);
}

/// D6: version 4's artifact list.
#[test]
fn maven_install_version_4_is_read() {
    let t = tempfile::tempdir().unwrap();
    let doc = json!({
        "artifacts": [["org.waybill.fixture:a:1.0", "aa".repeat(32), 1], ["org.waybill.fixture:b:2.0", "bb".repeat(32), 2, {"requests": [{}]}]],
        "dependencies": {"org.waybill.fixture:a": ["org.waybill.fixture:b"]},
        "repositories": {CENTRAL: ["org.waybill.fixture:a", "org.waybill.fixture:b"]},
        "version": "4",
    });
    put(t.path(), "maven_install.json", &doc.to_string());
    let doc = scan(t.path());
    assert_eq!(purls(&doc), [MA, MB]);
    assert_eq!(depends_on(&doc, MA), [MB]);
}

/// D6: a version not read, and a file that does not parse, are C255.
#[test]
fn an_unread_maven_install_is_recorded() {
    for (body, reason) in [
        ({
            let mut d = v23("2");
            d["version"] = json!("99");
            d.to_string()
        }, "unsupported-lockfile-version"),
        ("{ not json".to_string(), "unreadable-entry"),
    ] {
        let t = tempfile::tempdir().unwrap();
        put(t.path(), "maven_install.json", &body);
        let doc = scan(t.path());
        assert!(purls(&doc).is_empty());
        assert_eq!(records(&doc, "waybill:cataloger-failures", "file"), [("maven_install.json".to_string(), reason.to_string())]);
    }
}

/// D6: a key that is not a coordinate is C341, and the rest is read.
#[test]
fn a_bad_maven_install_key_is_recorded() {
    let t = tempfile::tempdir().unwrap();
    let mut d = v23("2");
    d["artifacts"]["not a coordinate"] = json!({"shasums": {"jar": "ff".repeat(32)}, "version": "1.0"});
    put(t.path(), "maven_install.json", &d.to_string());
    let doc = scan(t.path());
    assert_eq!(purls(&doc), [MA, MB, MP]);
    assert_eq!(records(&doc, "waybill:unnamed-declarations", "declaration"), [("not a coordinate".to_string(), "name-not-a-purl".to_string())]);
}

/// A dependency the lock names but does not list leaves the list unread.
#[test]
fn a_maven_install_dependency_with_no_artifact_leaves_the_list_unread() {
    let t = tempfile::tempdir().unwrap();
    let mut d = v23("2");
    d["dependencies"]["org.waybill.fixture:p"] = json!(["org.waybill.fixture:gone"]);
    put(t.path(), "maven_install.json", &d.to_string());
    let doc = scan(t.path());
    assert_eq!(claimed(&doc, "unknown"), [MP]);
}

/// FR-006: `MODULE.bazel.lock` stays unread, and a Bazel module's claim is
/// unchanged.
#[test]
fn module_bazel_lock_is_not_read() {
    let t = tempfile::tempdir().unwrap();
    put(t.path(), "MODULE.bazel", "module(name = \"waybill_fixture_root\", version = \"0.1.0\")\nbazel_dep(name = \"waybill_fixture_dep\", version = \"1.0.0\")\n");
    put(
        t.path(),
        "MODULE.bazel.lock",
        &json!({"lockFileVersion": 28, "registryFileHashes": {"https://bcr.bazel.build/modules/waybill_fixture_dep/1.0.0/MODULE.bazel": "bb"}}).to_string(),
    );
    let doc = scan(t.path());
    assert_eq!(purls(&doc), ["pkg:bazel/waybill_fixture_dep@1.0.0"]);
    assert_eq!(claimed(&doc, "unknown"), ["pkg:bazel/waybill_fixture_dep@1.0.0"]);
}

/// D6: a classifier jar of a listed artifact is that artifact; one listed only
/// with a classifier keeps the qualifier, and an edge reaches each.
#[test]
fn classifier_jars_fold_into_their_artifact_unless_alone() {
    let t = tempfile::tempdir().unwrap();
    let mut d = v23("2");
    d["artifacts"]["org.waybill.fixture:c"] = json!({"shasums": {"linux-x86_64": "11".repeat(32)}, "version": "4.0"});
    d["dependencies"]["org.waybill.fixture:p"] = json!(["org.waybill.fixture:c:jar:linux-x86_64"]);
    put(t.path(), "maven_install.json", &d.to_string());
    let doc = scan(t.path());
    assert!(!purls(&doc).contains(&MB_LINUX.to_string()));
    assert_eq!(depends_on(&doc, MA), [MB]);
    assert_eq!(depends_on(&doc, MP), [MC_LINUX]);
    let refs: std::collections::HashSet<String> = doc["components"].as_array().unwrap().iter().filter_map(|c| c["bom-ref"].as_str().map(str::to_string)).collect();
    for d in doc["dependencies"].as_array().unwrap() {
        for t in d["dependsOn"].as_array().unwrap() {
            assert!(refs.contains(t.as_str().unwrap()) || t.as_str() == doc["metadata"]["component"]["bom-ref"].as_str(), "dangling {t}");
        }
    }
}

/// D1: a chart's `charts/` directory is its subcharts, read under the depth
/// cap (spec 2007), never again as charts of the repository, which would read
/// past the cap.
#[test]
fn subcharts_past_the_depth_cap_are_not_read_as_repository_charts() {
    let t = tempfile::tempdir().unwrap();
    let mut dir = String::new();
    for level in 0..=13 {
        chart(t.path(), &dir, &format!("waybill-fixture-level{level}"), &[], None);
        dir = if dir.is_empty() { format!("charts/l{level}") } else { format!("{dir}/charts/l{level}") };
    }
    let doc = scan(t.path());
    let found = purls(&doc);
    assert!(found.contains(&format!("{CHART}-level12@1.0.0")), "{found:?}");
    assert!(!found.contains(&format!("{CHART}-level13@1.0.0")), "{found:?}");
    assert!(records(&doc, "waybill:cataloger-failures", "file").iter().any(|(_, r)| r == "limit-reached"));
}

/// D3: C123 is `full` only when every chart was rendered. A fake `helm`
/// renders `a` and fails `b`.
#[test]
fn image_extraction_is_full_only_when_every_chart_rendered() {
    use std::os::unix::fs::PermissionsExt;
    let bin = tempfile::tempdir().unwrap();
    let helm = bin.path().join("helm");
    std::fs::write(
        &helm,
        "#!/bin/sh\ncase \"$1\" in\n  version) echo v3.15.0 ;;\n  template) case \"$2\" in */b|*/b/) exit 1 ;; *) echo 'image: registry.example.invalid/waybill-fixture-r:1.0' ;; esac ;;\nesac\n",
    )
    .unwrap();
    std::fs::set_permissions(&helm, std::fs::Permissions::from_mode(0o755)).unwrap();
    let t = tempfile::tempdir().unwrap();
    chart(t.path(), "a", "waybill-fixture-a", &[], None);
    chart(t.path(), "b", "waybill-fixture-b", &[], None);
    let d = tempfile::tempdir().unwrap();
    let out = d.path().join("o.cdx.json");
    let o = Command::new(common::bin())
        .env("HOME", d.path())
        .env("PATH", format!("{}:/usr/bin:/bin", bin.path().display()))
        .args(["--offline", "sbom", "scan", "--helm-render", "--path"])
        .arg(t.path())
        .args(["--no-deep-hash", "--format", "cyclonedx-json", "--output"])
        .arg(format!("cyclonedx-json={}", out.display()))
        .output()
        .unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let doc: Value = serde_json::from_slice(&std::fs::read(out).unwrap()).unwrap();
    assert_eq!(depends_on(&doc, &format!("{CHART}-a@1.0.0")), ["pkg:docker/registry.example.invalid/waybill-fixture-r@1.0"]);
    assert_eq!(meta(&doc, "waybill:image-extraction-completeness").as_deref(), Some("partial"));
    assert_eq!(records(&doc, "waybill:cataloger-failures", "file"), [("b/Chart.yaml".to_string(), "render-failed".to_string())]);
}

/// D6: a `sources` jar is the artifact's, not a component, even when the
/// lock lists no plain jar for it.
#[test]
fn a_sources_jar_is_not_a_component() {
    let t = tempfile::tempdir().unwrap();
    let mut d = v23("2");
    d["artifacts"]["org.waybill.fixture:s"] = json!({"shasums": {"sources": "22".repeat(32)}, "version": "5.0"});
    put(t.path(), "maven_install.json", &d.to_string());
    let found = purls(&scan(t.path()));
    assert!(found.contains(&"pkg:maven/org.waybill.fixture/s@5.0".to_string()), "{found:?}");
    assert!(!found.iter().any(|p| p.contains("classifier=sources")), "{found:?}");
}
