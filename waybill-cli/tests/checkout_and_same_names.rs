//! Spec 2010: every checkout scan says what was scanned (#2073), and
//! same-named projects keep both projects' evidence (#2150). Trees built in
//! code, as `measurements/probe.py` builds them. Synthetic names only.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

use crate::common;

use std::path::Path;
use std::process::Command;

use common::git_fixture::GitFixture;
use serde_json::Value;

const URL: &str = "https://github.com/waybill-fixture/waybill-fixture-app.git";
const PYPROJECT: &str = "[project]\nname = \"waybill-fixture-app\"\nversion = \"1.0.0\"\ndependencies = [\"waybill-fixture-dep==1.0.0\"]\n";

/// The three documents of one scan.
struct Docs {
    cdx: Value,
    spdx: Value,
    spdx3: Value,
}

fn put(root: &Path, rel: &str, data: &str) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, data).unwrap();
}

fn scan(root: &Path, home: &Path, extra: &[&str]) -> Docs {
    let d = tempfile::tempdir().unwrap();
    let (c, s2, s3) = (d.path().join("o.cdx.json"), d.path().join("o.spdx.json"), d.path().join("o.spdx3.json"));
    let o = Command::new(common::bin())
        .env("HOME", home)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", home.join(".gitconfig"))
        .env_remove("XDG_CACHE_HOME")
        .env("WAYBILL_DEPS_DEV_CACHE_DIR", d.path().join("empty"))
        .args(["--offline", "sbom", "scan", "--path"])
        .arg(root)
        .args(["--no-deep-hash", "--format", "cyclonedx-json,spdx-2.3-json,spdx-3-json"])
        .arg("--output")
        .arg(format!("cyclonedx-json={}", c.display()))
        .arg("--output")
        .arg(format!("spdx-2.3-json={}", s2.display()))
        .arg("--output")
        .arg(format!("spdx-3-json={}", s3.display()))
        .args(extra)
        .output()
        .unwrap();
    assert!(o.status.success(), "scan failed: {}", String::from_utf8_lossy(&o.stderr));
    let read = |p: &Path| serde_json::from_slice::<Value>(&std::fs::read(p).unwrap()).unwrap();
    Docs { cdx: read(&c), spdx: read(&s2), spdx3: read(&s3) }
}

fn props(v: &Value) -> Vec<(String, String)> {
    v["properties"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|p| (p["name"].as_str().unwrap_or_default().to_string(), p["value"].as_str().unwrap_or_default().to_string()))
        .collect()
}

fn prop(v: &Value, name: &str) -> Option<String> {
    props(v).into_iter().find(|(n, _)| n == name).map(|(_, v)| v)
}

/// C339's value, parsed.
fn c339(d: &Docs) -> Option<Value> {
    prop(&d.cdx["metadata"], "waybill:source-checkout").map(|s| serde_json::from_str(&s).unwrap())
}

/// The subject's `vcs` references in CycloneDX.
fn vcs_refs(d: &Docs) -> Vec<String> {
    d.cdx["metadata"]["component"]["externalReferences"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|r| r["type"] == "vcs")
        .map(|r| r["url"].as_str().unwrap().to_string())
        .collect()
}

/// SPDX 2.3's and SPDX 3's root download locations.
fn download_locations(d: &Docs) -> (String, Option<String>) {
    let roots: Vec<&str> = d.spdx["documentDescribes"].as_array().unwrap().iter().map(|v| v.as_str().unwrap()).collect();
    let spdx = d.spdx["packages"].as_array().unwrap().iter().find(|p| roots.contains(&p["SPDXID"].as_str().unwrap())).unwrap();
    let graph = d.spdx3["@graph"].as_array().unwrap();
    let root_iri = graph.iter().find(|e| e["type"] == "SpdxDocument").unwrap()["rootElement"][0].as_str().unwrap().to_string();
    let root = graph.iter().find(|e| e["spdxId"].as_str() == Some(root_iri.as_str())).unwrap();
    (spdx["downloadLocation"].as_str().unwrap().to_string(), root["software_downloadLocation"].as_str().map(str::to_string))
}

/// A checkout of `files` with `URL` as its origin, committed.
fn checkout(fx: &GitFixture, files: &[(&str, &str)], url: &str) -> std::path::PathBuf {
    let dir = fx.path("repo");
    for (rel, data) in files {
        put(&dir, rel, data);
    }
    fx.git(&dir, &["init", "-q"]);
    fx.git(&dir, &["remote", "add", "origin", url]);
    fx.git(&dir, &["add", "-A"]);
    fx.git(&dir, &["commit", "-q", "-m", "w"]);
    dir
}

// ---------------------------------------------------------------- #2073

#[test]
fn s2010_a_package_subject_says_which_commit_was_scanned() {
    let fx = GitFixture::new();
    let dir = checkout(&fx, &[("pyproject.toml", PYPROJECT), ("README.md", "x\n")], URL);
    let commit = fx.git(&dir, &["rev-parse", "HEAD"]);
    let d = scan(&dir, &fx.home(), &[]);
    assert_eq!(d.cdx["metadata"]["component"]["purl"], "pkg:pypi/waybill-fixture-app@1.0.0");
    assert_eq!(c339(&d).unwrap(), serde_json::json!({"commit": commit, "state": "clean"}));
    let location = format!("git+https://github.com/waybill-fixture/waybill-fixture-app.git@{commit}");
    assert!(vcs_refs(&d).contains(&location), "{:?}", vcs_refs(&d));
    assert_eq!(download_locations(&d), (location.clone(), Some(location)));
}

#[test]
fn s2010_a_modified_checkout_names_no_commit_natively() {
    let fx = GitFixture::new();
    let dir = checkout(&fx, &[("pyproject.toml", PYPROJECT), ("README.md", "x\n")], URL);
    put(&dir, "README.md", "changed\n");
    let d = scan(&dir, &fx.home(), &[]);
    let v = c339(&d).unwrap();
    assert_eq!(v["state"], "modified");
    assert_eq!(v["differences"], serde_json::json!({"modified": 1}));
    assert!(vcs_refs(&d).iter().all(|r| !r.starts_with("git+")), "{:?}", vcs_refs(&d));
    assert_eq!(download_locations(&d), ("NOASSERTION".to_string(), None));
}

/// The maintainer's call: a version the manifest leaves to the build stays
/// `0.0.0-unknown`; the commit is beside it.
#[test]
fn s2010_a_dynamic_version_is_left_as_it_is() {
    let fx = GitFixture::new();
    let dynamic = PYPROJECT.replace("version = \"1.0.0\"", "dynamic = [\"version\"]");
    let dir = checkout(&fx, &[("pyproject.toml", &dynamic)], URL);
    let d = scan(&dir, &fx.home(), &[]);
    assert_eq!(d.cdx["metadata"]["component"]["version"], "0.0.0-unknown");
    assert_eq!(c339(&d).unwrap()["state"], "clean");
    assert_eq!(vcs_refs(&d).iter().filter(|r| r.starts_with("git+")).count(), 1);
}

/// An operator-named subject is still a scan of that checkout.
#[test]
fn s2010_a_root_override_still_records_the_checkout() {
    let fx = GitFixture::new();
    let dir = checkout(&fx, &[("pyproject.toml", PYPROJECT)], URL);
    let d = scan(&dir, &fx.home(), &["--root-name", "waybill-fixture-named"]);
    assert_eq!(c339(&d).unwrap()["state"], "clean");
    assert_eq!(vcs_refs(&d).iter().filter(|r| r.starts_with("git+")).count(), 1);
}

/// A remote's credentials never reach the download location.
#[test]
fn s2010_a_remote_with_credentials_is_named_without_them() {
    let fx = GitFixture::new();
    let dir = checkout(&fx, &[("pyproject.toml", PYPROJECT)], "https://waybill-fixture:secret-token@github.com/waybill-fixture/waybill-fixture-app.git");
    let d = scan(&dir, &fx.home(), &[]);
    for doc in [&d.cdx, &d.spdx, &d.spdx3] {
        assert!(!doc.to_string().contains("secret-token"), "a credential reached the document");
    }
    let (spdx, _) = download_locations(&d);
    assert!(spdx.starts_with("git+https://github.com/waybill-fixture/waybill-fixture-app.git@"), "{spdx}");
    // A host that is not a forge keeps its URL as given, so only the
    // credential removal keeps the token out.
    let fx = GitFixture::new();
    let dir = checkout(&fx, &[("pyproject.toml", PYPROJECT)], "https://waybill-fixture:secret-token@git.example.invalid/waybill-fixture/app.git");
    let d = scan(&dir, &fx.home(), &[]);
    for doc in [&d.cdx, &d.spdx, &d.spdx3] {
        assert!(!doc.to_string().contains("secret-token"), "a credential reached the document");
    }
    let (spdx, _) = download_locations(&d);
    assert!(spdx.starts_with("git+https://git.example.invalid/waybill-fixture/app.git@"), "{spdx}");
}

/// Controls: no checkout, no record; the repository subject as before.
#[test]
fn s2010_controls() {
    let t = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    put(t.path(), "pyproject.toml", PYPROJECT);
    let d = scan(t.path(), home.path(), &[]);
    assert!(c339(&d).is_none());
    assert_eq!(download_locations(&d), ("NOASSERTION".to_string(), None));

    let fx = GitFixture::new();
    let dir = checkout(&fx, &[("README.md", "x\n"), ("src/main.c", "int main(void){return 0;}\n")], URL);
    let commit = fx.git(&dir, &["rev-parse", "HEAD"]);
    let d = scan(&dir, &fx.home(), &[]);
    assert_eq!(d.cdx["metadata"]["component"]["purl"], format!("pkg:github/waybill-fixture/waybill-fixture-app@{commit}"));
    assert_eq!(c339(&d).unwrap(), serde_json::json!({"commit": commit, "state": "clean"}));
    assert!(vcs_refs(&d).iter().all(|r| !r.starts_with("git+")), "the repository subject's package URL names its commit");
}

// ---------------------------------------------------------------- #2150

/// The subject of two same-named projects: its source files and the
/// package URLs it depends on.
fn same_named(build: impl Fn(&Path, &str)) -> (Vec<String>, Vec<String>, Docs) {
    let t = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    for d in ["x", "y"] {
        build(&t.path().join(d).join("app"), d);
    }
    let docs = scan(t.path(), home.path(), &[]);
    let m = &docs.cdx["metadata"]["component"];
    let files: Vec<String> = serde_json::from_str(&prop(m, "waybill:source-files").unwrap()).unwrap();
    let bom_ref = m["bom-ref"].as_str().unwrap();
    let deps: Vec<String> = docs.cdx["dependencies"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["ref"] == bom_ref)
        .map(|e| e["dependsOn"].as_array().unwrap().iter().map(|v| v.as_str().unwrap().to_string()).collect())
        .unwrap_or_default();
    (files, deps, docs)
}

#[test]
fn s2010_npm_keeps_both_projects() {
    let (files, deps, _) = same_named(|dir, d| {
        put(dir, "package.json", &format!(r#"{{"name":"waybill-fixture-app","version":"1.0.0","dependencies":{{"waybill-fixture-{d}":"1.0.0"}}}}"#))
    });
    assert_eq!(files, ["x/app", "y/app"]);
    assert_eq!(deps, ["pkg:npm/waybill-fixture-x@1.0.0", "pkg:npm/waybill-fixture-y@1.0.0"]);
}

/// With a lock each: the lock entries and the main modules all share one
/// package URL, and both directories are kept.
#[test]
fn s2010_npm_with_locks_keeps_both_projects() {
    let (files, deps, _) = same_named(|dir, d| {
        put(dir, "package.json", &format!(r#"{{"name":"waybill-fixture-app","version":"1.0.0","dependencies":{{"waybill-fixture-{d}":"1.0.0"}}}}"#));
        put(
            dir,
            "package-lock.json",
            &format!(r#"{{"name":"waybill-fixture-app","version":"1.0.0","lockfileVersion":3,"packages":{{"":{{"name":"waybill-fixture-app","version":"1.0.0","dependencies":{{"waybill-fixture-{d}":"1.0.0"}}}},"node_modules/waybill-fixture-{d}":{{"version":"1.0.0"}}}}}}"#),
        );
    });
    assert!(files.contains(&"x/app".to_string()) && files.contains(&"y/app".to_string()), "{files:?}");
    for d in ["x", "y"] {
        assert!(deps.contains(&format!("pkg:npm/waybill-fixture-{d}@1.0.0")), "{deps:?}");
    }
}

#[test]
fn s2010_gem_keeps_both_projects() {
    let (files, _, docs) = same_named(|dir, d| put(dir, "Gemfile", &format!("source 'https://rubygems.org'\ngem 'waybill-fixture-{d}', '1.0.0'\n")));
    assert_eq!(files, ["x/app", "y/app"]);
    let unnamed = prop(&docs.cdx["metadata"], "waybill:unnamed-declarations").unwrap();
    assert!(unnamed.contains("x/app/Gemfile") && unnamed.contains("y/app/Gemfile"), "{unnamed}");
}

/// With a lock each, the second Gemfile's locked gems are kept: gem's dedup
/// folds them in.
#[test]
fn s2010_gem_with_locks_keeps_both_projects_dependencies() {
    let (files, deps, _) = same_named(|dir, d| {
        put(dir, "Gemfile", &format!("source 'https://rubygems.org'\ngem 'waybill-fixture-{d}', '1.0.0'\n"));
        put(
            dir,
            "Gemfile.lock",
            &format!("GEM\n  remote: https://rubygems.org/\n  specs:\n    waybill-fixture-{d} (1.0.0)\n\nPLATFORMS\n  ruby\n\nDEPENDENCIES\n  waybill-fixture-{d} (= 1.0.0)\n\nBUNDLED WITH\n   2.5.0\n"),
        );
    });
    assert_eq!(files, ["x/app", "y/app"]);
    for d in ["x", "y"] {
        assert!(deps.iter().any(|p| p.contains(&format!("waybill-fixture-{d}@1.0.0"))), "{deps:?}");
    }
}

/// Two projects, each with its own lock: the entry is the lock's, whose
/// paths already name each project, so no manifest directory is added.
#[test]
fn s2010_cargo_with_a_lock_each_lists_the_locks() {
    let (files, _, _) = same_named(|dir, _| {
        put(dir, "Cargo.toml", "[package]\nname = \"waybill-fixture-app\"\nversion = \"1.0.0\"\n");
        put(dir, "Cargo.lock", "version = 3\n\n[[package]]\nname = \"waybill-fixture-app\"\nversion = \"1.0.0\"\n");
    });
    assert_eq!(files, ["x/app/Cargo.lock", "y/app/Cargo.lock"]);
}

#[test]
fn s2010_cargo_keeps_both_projects_and_their_declarations() {
    let (files, _, docs) = same_named(|dir, d| {
        put(dir, "Cargo.toml", &format!("[package]\nname = \"waybill-fixture-app\"\nversion = \"1.0.0\"\n\n[dependencies]\nwaybill-fixture-{d} = \"1.0.0\"\n"))
    });
    assert_eq!(files, ["x/app", "y/app"]);
    let unnamed = prop(&docs.cdx["metadata"], "waybill:unnamed-declarations").unwrap();
    assert!(unnamed.contains("x/app/Cargo.toml") && unnamed.contains("y/app/Cargo.toml"), "{unnamed}");
    assert!(prop(&docs.cdx["metadata"], "waybill:graph-completeness-reason").unwrap().contains("declarations-unread: 2 cargo"));
}

/// A lock entry a manifest augments is not a second project: a `Cargo.lock`
/// at the root lists the crate one `Cargo.toml` below declares.
#[test]
fn s2010_cargo_does_not_take_a_lock_entry_for_a_second_project() {
    let t = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    put(t.path(), "Cargo.lock", "version = 3\n\n[[package]]\nname = \"waybill-fixture-app\"\nversion = \"1.0.0\"\n");
    put(t.path(), "member/Cargo.toml", "[package]\nname = \"waybill-fixture-app\"\nversion = \"1.0.0\"\n\n[dependencies]\nwaybill-fixture-dep = \"=1.0.0\"\n");
    let d = scan(t.path(), home.path(), &[]);
    let unnamed = prop(&d.cdx["metadata"], "waybill:unnamed-declarations").unwrap_or_default();
    assert!(!unnamed.contains("cargo-lock-absent"), "{unnamed}");
    let files = prop(&d.cdx["metadata"]["component"], "waybill:source-files").unwrap();
    assert!(!files.contains("member"), "{files}");
}

#[test]
fn s2010_go_keeps_both_modules_and_their_requirements() {
    let (files, deps, _) = same_named(|dir, d| {
        put(dir, "go.mod", &format!("module example.invalid/waybill-fixture-app\n\ngo 1.21\n\nrequire example.invalid/waybill-fixture-{d} v1.0.0\n"))
    });
    assert_eq!(files, ["x/app/go.mod", "y/app/go.mod"]);
    for d in ["x", "y"] {
        assert!(deps.contains(&format!("pkg:golang/example.invalid/waybill-fixture-{d}@v1.0.0")), "{deps:?}");
    }
}

/// pip and maven kept both before this spec; they still do.
#[test]
fn s2010_pip_and_maven_are_unchanged() {
    let (files, deps, _) = same_named(|dir, d| {
        put(dir, "pyproject.toml", &format!("[project]\nname = \"waybill-fixture-app\"\nversion = \"1.0.0\"\ndependencies = [\"waybill-fixture-{d}==1.0.0\"]\n"))
    });
    assert_eq!(files, ["x/app", "y/app"]);
    assert_eq!(deps.len(), 2, "{deps:?}");
    let (files, deps, _) = same_named(|dir, d| {
        put(
            dir,
            "pom.xml",
            &format!("<project><modelVersion>4.0.0</modelVersion><groupId>org.waybill.fixture</groupId><artifactId>waybill-fixture-app</artifactId><version>1.0.0</version><dependencies><dependency><groupId>org.waybill.fixture</groupId><artifactId>waybill-fixture-{d}</artifactId><version>1.0.0</version></dependency></dependencies></project>"),
        )
    });
    assert_eq!(files, ["x/app", "y/app"]);
    assert_eq!(deps.len(), 2, "{deps:?}");
}
