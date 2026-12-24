//! Spec 2005: a reader that skips part of an input says so (#2156), for the
//! most-used readers. Trees built in code, as `measurements/probe.sh` builds
//! them. Synthetic names only.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

use crate::common;

use std::path::Path;
use std::process::Command;

use serde_json::Value;

fn put(root: &Path, rel: &str, text: &str) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

/// An `--offline` CycloneDX scan of `root`, with a fresh `HOME`.
fn scan(root: &Path) -> Value {
    let d = tempfile::tempdir().unwrap();
    let out = d.path().join("o.cdx.json");
    let o = Command::new(common::bin())
        .env("HOME", d.path())
        .env_remove("XDG_CACHE_HOME")
        .env("WAYBILL_DEPS_DEV_CACHE_DIR", d.path().join("empty"))
        .arg("--offline")
        .args(["sbom", "scan", "--path"])
        .arg(root)
        .args(["--no-deep-hash", "--format", "cyclonedx-json", "--output"])
        .arg(format!("cyclonedx-json={}", out.display()))
        .output()
        .unwrap();
    assert!(o.status.success(), "scan {} failed: {}", root.display(), String::from_utf8_lossy(&o.stderr));
    serde_json::from_str(&std::fs::read_to_string(out).unwrap()).unwrap()
}

fn prop(cdx: &Value, name: &str) -> Option<String> {
    cdx["metadata"]["properties"].as_array()?.iter().find(|p| p["name"] == name)?["value"].as_str().map(str::to_string)
}

/// The C255 `unreadable-entry` files of one reader.
fn unreadable(cdx: &Value, cataloger: &str) -> Vec<String> {
    let Some(raw) = prop(cdx, "waybill:cataloger-failures") else { return Vec::new() };
    let v: Vec<Value> = serde_json::from_str(&raw).unwrap();
    v.iter()
        .filter(|f| f["cataloger"] == cataloger && f["reason"] == "unreadable-entry")
        .map(|f| f["file"].as_str().unwrap().to_string())
        .collect()
}

/// The C341 `name-not-a-purl` items, as (declaration, file).
fn unnamed(cdx: &Value) -> Vec<(String, String)> {
    let Some(raw) = prop(cdx, "waybill:unnamed-declarations") else { return Vec::new() };
    let v: Vec<Value> = serde_json::from_str(&raw).unwrap();
    v.iter()
        .filter(|f| f["reason"] == "name-not-a-purl")
        .map(|f| (f["declaration"].as_str().unwrap().to_string(), f["file"].as_str().unwrap().to_string()))
        .collect()
}

fn c104(cdx: &Value) -> String {
    prop(cdx, "waybill:graph-completeness").unwrap()
}

/// One tree per (reader, file), each with one input or entry the reader
/// cannot read; the file is named and the document is not `complete`.
fn assert_named(files: &[(&str, &str)], cataloger: &str, lost: &str) {
    let t = tempfile::tempdir().unwrap();
    for (rel, text) in files {
        put(t.path(), rel, text);
    }
    let cdx = scan(t.path());
    assert_eq!(unreadable(&cdx, cataloger), [lost], "{cataloger} {lost}");
    assert_ne!(c104(&cdx), "complete", "{cataloger} {lost}");
}

const PKG: &str = r#"{"name":"waybill-fixture-app","version":"1.0.0","dependencies":{"is-number":"7.0.0"}}"#;
const PY: &str = "[project]\nname = \"waybill-fixture-app\"\nversion = \"0.1.0\"\ndependencies = [\"requests==2.32.3\"]\n";

/// F, npm: each lockfile that does not parse.
#[test]
fn npm_lockfiles_that_do_not_parse_are_named() {
    assert_named(&[("package.json", PKG), ("bun.lock", "{ \"lockfileVersion\": 1, \"packages\": { ")], "npm", "bun.lock");
    assert_named(&[("package.json", PKG), ("pnpm-lock.yaml", "lockfileVersion: '9.0'\npackages: [ : :")], "npm", "pnpm-lock.yaml");
    assert_named(
        &[("package.json", PKG), ("yarn.lock", "__metadata:\n  version: 8\n\"is-number@npm:7.0.0\": [ :")],
        "npm",
        "yarn.lock",
    );
}

/// F and E, pip: a `uv.lock` that does not parse, an entry with no name, a
/// dynamic requirements file that is not there.
#[test]
fn pip_inputs_and_entries_not_read_are_named() {
    assert_named(&[("pyproject.toml", PY), ("uv.lock", "version = 1\n[[package]\nname = ")], "pip", "uv.lock");
    let lock = "version = 1\nrequires-python = \">=3.9\"\n\n[[package]]\nname = \"waybill-fixture-app\"\nversion = \"0.1.0\"\nsource = { virtual = \".\" }\ndependencies = [{ name = \"requests\" }]\n\n[[package]]\nname = \"requests\"\nversion = \"2.32.3\"\nsource = { registry = \"https://pypi.org/simple\" }\n\n[[package]]\nversion = \"1.0.0\"\nsource = { registry = \"https://pypi.org/simple\" }\n";
    assert_named(&[("pyproject.toml", PY), ("uv.lock", lock)], "pip", "uv.lock");
    let dynamic = "[project]\nname = \"waybill-fixture-app\"\nversion = \"0.1.0\"\ndynamic = [\"dependencies\"]\n[tool.setuptools.dynamic]\ndependencies = { file = [\"missing-requirements.txt\"] }\n";
    assert_named(&[("pyproject.toml", dynamic)], "pip", "missing-requirements.txt");
}

/// E, gradle: lockfile lines that do not parse.
#[test]
fn gradle_lockfile_lines_not_read_are_named() {
    assert_named(
        &[
            ("build.gradle", "plugins { id \"java\" }\n"),
            ("gradle.lockfile", "com.example:waybill-fixture-a:1.0=runtimeClasspath\nnot-a-coordinate\nempty=\n"),
        ],
        "gradle",
        "gradle.lockfile",
    );
}

/// F and N, nuget: a lockfile and a `.deps.json` that do not parse; a
/// `<PackageReference>` with no `Include`.
#[test]
fn nuget_inputs_not_read_and_references_not_named_are_recorded() {
    let csproj = r#"<Project Sdk="Microsoft.NET.Sdk"><ItemGroup><PackageReference Include="Newtonsoft.Json" Version="13.0.3" /></ItemGroup></Project>"#;
    assert_named(&[("app.csproj", csproj), ("packages.lock.json", "{ \"version\": 1, \"dependencies\": { ")], "nuget", "packages.lock.json");
    assert_named(&[("app.deps.json", "{ \"targets\": { ")], "nuget", "app.deps.json");

    let t = tempfile::tempdir().unwrap();
    put(
        t.path(),
        "app.csproj",
        r#"<Project Sdk="Microsoft.NET.Sdk"><ItemGroup><PackageReference Version="1.0.0" /><PackageReference Include="Newtonsoft.Json" Version="13.0.3" /></ItemGroup></Project>"#,
    );
    let cdx = scan(t.path());
    assert_eq!(unnamed(&cdx), [(r#"<PackageReference Version="1.0.0">"#.to_string(), "app.csproj".to_string())]);
    assert!(prop(&cdx, "waybill:graph-completeness-reason").unwrap().contains("declarations-unread: 1 nuget"));
}

/// F and N, composer: manifest, lockfile and `installed.json` that do not
/// parse; a lock entry with no name.
#[test]
fn composer_inputs_not_read_and_entries_not_named_are_recorded() {
    let manifest = r#"{"name":"waybill-fixture/app","require":{"psr/log":"^3.0"}}"#;
    assert_named(&[("composer.json", r#"{ "name": "waybill-fixture/app", "require": { "#)], "composer", "composer.json");
    assert_named(&[("composer.json", manifest), ("composer.lock", "{ \"packages\": [ ")], "composer", "composer.lock");
    assert_named(
        &[("composer.json", manifest), ("vendor/composer/installed.json", "{ \"packages\": [ ")],
        "composer",
        "vendor/composer/installed.json",
    );

    let t = tempfile::tempdir().unwrap();
    put(t.path(), "composer.json", manifest);
    put(
        t.path(),
        "composer.lock",
        r#"{"packages":[{"name":"psr/log","version":"3.0.0"},{"name":"","version":"1.0.0"}],"packages-dev":[],"content-hash":"x"}"#,
    );
    let cdx = scan(t.path());
    assert_eq!(unnamed(&cdx), [(String::new(), "composer.lock".to_string())]);
    assert!(prop(&cdx, "waybill:graph-completeness-reason").unwrap().contains("declarations-unread: 1 composer"));
}

/// F and E, cocoapods: a `Podfile.lock` that does not parse; a malformed
/// `PODS` entry.
#[test]
fn cocoapods_inputs_and_entries_not_read_are_named() {
    let podfile = "platform :ios, '15.0'\ntarget 'App' do\n  pod 'Alamofire', '5.8.0'\nend\n";
    assert_named(&[("Podfile", podfile), ("Podfile.lock", "PODS:\n  - Alamofire (5.8.0\n  : [")], "cocoapods", "Podfile.lock");
    assert_named(
        &[
            ("Podfile", "pod 'Alamofire', '5.8.0'\n"),
            (
                "Podfile.lock",
                "PODS:\n  - Alamofire (5.8.0)\n  - 42\n\nDEPENDENCIES:\n  - Alamofire (= 5.8.0)\n\nCOCOAPODS: 1.15.2\n",
            ),
        ],
        "cocoapods",
        "Podfile.lock",
    );
}

/// F and N, dart: a `pubspec.yaml` and a `pubspec.lock` that do not parse;
/// a manifest dependency with no name.
#[test]
fn dart_inputs_not_read_and_dependencies_not_named_are_recorded() {
    assert_named(&[("pubspec.yaml", "name: waybill_fixture_app\ndependencies: [ : :")], "dart", "pubspec.yaml");
    let pubspec = "name: waybill_fixture_app\nversion: 1.0.0\ndependencies:\n  path: ^1.9.0\n";
    assert_named(&[("pubspec.yaml", pubspec), ("pubspec.lock", "packages:\n  path: [ : :")], "dart", "pubspec.lock");

    let t = tempfile::tempdir().unwrap();
    put(t.path(), "pubspec.yaml", "name: waybill_fixture_app\nversion: 1.0.0\ndependencies:\n  \"\": ^1.0.0\n");
    let cdx = scan(t.path());
    assert_eq!(unnamed(&cdx), [(" ^1.0.0".to_string(), "pubspec.yaml".to_string())]);
}

/// The control: inputs that parse record nothing and stay `complete`.
#[test]
fn inputs_that_parse_record_nothing() {
    let t = tempfile::tempdir().unwrap();
    put(t.path(), "package.json", PKG);
    put(
        t.path(),
        "package-lock.json",
        r#"{"name":"waybill-fixture-app","version":"1.0.0","lockfileVersion":3,"requires":true,"packages":{"":{"name":"waybill-fixture-app","version":"1.0.0","dependencies":{"is-number":"7.0.0"}},"node_modules/is-number":{"version":"7.0.0","resolved":"https://registry.npmjs.org/is-number/-/is-number-7.0.0.tgz"}}}"#,
    );
    let cdx = scan(t.path());
    assert!(unreadable(&cdx, "npm").is_empty());
    assert!(unnamed(&cdx).is_empty());
    assert_eq!(c104(&cdx), "complete");
}
