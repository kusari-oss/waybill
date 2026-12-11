//! Spec 1689 (#1483 slice 1): moving readers onto the `Cataloger` trait
//! changes no document.
//!
//! - Three scans of one tree are identical (US1 scenario 2, SC-007).
//! - A tree of malformed manifests gives the document and warnings it gave
//!   before any reader moved (US1 scenario 3). The saved files under
//!   `tests/fixtures/cataloger_malformed/` were written by this test at the
//!   base commit (`WAYBILL_UPDATE_CATALOGER_BASELINE=1`), before any
//!   production change.
//!
//! Every manifest is written here with `waybill-fixture-*` names.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

#[allow(unused_imports)]

use crate::common;
#[allow(unused_imports)]
use crate::corpus_harness_195;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

use corpus_harness_195::layer2_golden::mask_nondeterministic;
use serde_json::Value;

const ROOT: &str = "waybill-fixture-root";

fn write(root: &Path, rel: &str, body: &str) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, body).unwrap();
}

/// Well-formed manifests for five readers of the slice: gem, composer,
/// dart, nuget and elixir.
fn good_tree(dir: &Path) -> PathBuf {
    let root = dir.join(ROOT);
    write(
        &root,
        "ruby/Gemfile.lock",
        "GEM\n  remote: https://rubygems.org/\n  specs:\n    waybill-fixture-gem-a (1.2.3)\n      waybill-fixture-gem-b (>= 1.0)\n    waybill-fixture-gem-b (1.0.1)\n\nPLATFORMS\n  ruby\n\nDEPENDENCIES\n  waybill-fixture-gem-a\n\nBUNDLED WITH\n   2.5.0\n",
    );
    write(&root, "ruby/Gemfile", "source 'https://rubygems.org'\ngem 'waybill-fixture-gem-a'\n");
    write(
        &root,
        "php/composer.json",
        r#"{"name":"waybill-fixture/app","version":"1.0.0","require":{"waybill-fixture/lib":"^2.0"}}"#,
    );
    write(
        &root,
        "php/composer.lock",
        r#"{"packages":[{"name":"waybill-fixture/lib","version":"2.1.0","require":{}}],"packages-dev":[{"name":"waybill-fixture/devtool","version":"0.3.0"}]}"#,
    );
    write(
        &root,
        "dart/pubspec.yaml",
        "name: waybill_fixture_app\nversion: 1.0.0\ndependencies:\n  waybill_fixture_pkg: ^1.0.0\n",
    );
    write(
        &root,
        "dart/pubspec.lock",
        "packages:\n  waybill_fixture_pkg:\n    dependency: \"direct main\"\n    description:\n      name: waybill_fixture_pkg\n      url: \"https://pub.dev\"\n    source: hosted\n    version: \"1.4.0\"\nsdks:\n  dart: \">=3.0.0 <4.0.0\"\n",
    );
    write(
        &root,
        "dotnet/WaybillFixture.csproj",
        "<Project Sdk=\"Microsoft.NET.Sdk\">\n  <PropertyGroup><TargetFramework>net8.0</TargetFramework></PropertyGroup>\n  <ItemGroup><PackageReference Include=\"Waybill.Fixture.Lib\" Version=\"3.2.1\" /></ItemGroup>\n</Project>\n",
    );
    write(
        &root,
        "elixir/mix.lock",
        "%{\n  \"waybill_fixture_hex\": {:hex, :waybill_fixture_hex, \"0.9.1\", \"0000000000000000000000000000000000000000000000000000000000000000\", [:mix], [], \"hexpm\", \"1111111111111111111111111111111111111111111111111111111111111111\"},\n}\n",
    );
    write(
        &root,
        "elixir/mix.exs",
        "defmodule WaybillFixture.MixProject do\n  use Mix.Project\n  def project do\n    [app: :waybill_fixture_app, version: \"0.1.0\", deps: deps()]\n  end\n  defp deps do\n    [{:waybill_fixture_hex, \"~> 0.9\"}]\n  end\nend\n",
    );
    root
}

/// The same file names, each unreadable in its format.
fn malformed_tree(dir: &Path) -> PathBuf {
    let root = dir.join(ROOT);
    write(&root, "ruby/Gemfile.lock", "GEM\n  remote: https://rubygems.org/\n  specs:\n    waybill-fixture-gem-a (1.2.3\n\u{0}\u{1}not a lockfile");
    write(&root, "ruby/Gemfile", "gem 'waybill-fixture-gem-a\n");
    write(&root, "php/composer.json", "{\"name\": \"waybill-fixture/app\", \"require\": {");
    write(&root, "php/composer.lock", "{\"packages\": [ {\"name\": ");
    write(&root, "dart/pubspec.yaml", "name: [waybill_fixture_app\nversion: : :\n");
    write(&root, "dart/pubspec.lock", "packages:\n  waybill_fixture_pkg: [unclosed\n");
    write(&root, "dotnet/WaybillFixture.csproj", "<Project Sdk=\"Microsoft.NET.Sdk\"><ItemGroup><PackageReference Include=");
    write(&root, "elixir/mix.lock", "%{\n  \"waybill_fixture_hex\": {:hex, :waybill_fixture_hex, \n");
    write(&root, "elixir/mix.exs", "defmodule WaybillFixture.MixProject do\n  def project do\n    [app: :waybill_fixture_app, version: \n");
    root
}

struct Run {
    cdx: Value,
    warnings: Vec<String>,
    out: tempfile::TempDir,
}

fn scan(root: &Path) -> Run {
    let out = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let files = [
        out.path().join("waybill.cdx.json"),
        out.path().join("waybill.spdx.json"),
        out.path().join("waybill.spdx3.json"),
    ];
    let o = Command::new(common::bin())
        .env("HOME", home.path())
        .env("WAYBILL_FIXED_TIMESTAMP", "2026-01-01T00:00:00Z")
        .env("NO_COLOR", "1")
        .args(["--offline", "sbom", "scan", "--path"])
        .arg(root)
        .args(["--no-deep-hash", "--format", "cyclonedx-json,spdx-2.3-json,spdx-3-json"])
        .arg("--output")
        .arg(format!("cyclonedx-json={}", files[0].display()))
        .arg("--output")
        .arg(format!("spdx-2.3-json={}", files[1].display()))
        .arg("--output")
        .arg(format!("spdx-3-json={}", files[2].display()))
        .output()
        .unwrap();
    assert!(o.status.success(), "scan failed: {}", String::from_utf8_lossy(&o.stderr));
    let cdx: Value = serde_json::from_slice(&std::fs::read(&files[0]).unwrap()).unwrap();
    let real = std::fs::canonicalize(root).unwrap();
    let stderr = String::from_utf8_lossy(&o.stderr).to_string();
    let mut warnings: Vec<String> = stderr
        .lines()
        .filter_map(|l| l.split_once(" WARN ").map(|(_, rest)| rest.to_string()))
        .map(|l| l.replace(real.to_str().unwrap(), "<root>").replace(root.to_str().unwrap(), "<root>"))
        .collect();
    warnings.sort();
    Run { cdx, warnings, out }
}

/// The document with everything that differs between runs or releases
/// removed: serial, timestamp, and the tool's own name and version.
fn stable(doc: &Value) -> Value {
    let mut v = mask_nondeterministic(doc);
    if let Some(meta) = v.get_mut("metadata").and_then(Value::as_object_mut) {
        meta.remove("tools");
    }
    v
}

fn purl_types(doc: &Value) -> BTreeSet<String> {
    fn walk(cs: Option<&Value>, out: &mut BTreeSet<String>) {
        for c in cs.and_then(Value::as_array).into_iter().flatten() {
            if let Some(t) = c.get("purl").and_then(Value::as_str).and_then(|p| p.strip_prefix("pkg:")) {
                out.insert(t.split('/').next().unwrap_or_default().to_string());
            }
            walk(c.get("components"), out);
        }
    }
    let mut out = BTreeSet::new();
    walk(doc.get("components"), &mut out);
    out
}

#[test]
fn three_scans_of_one_tree_are_identical() {
    let dir = tempfile::tempdir().unwrap();
    let root = good_tree(dir.path());
    let runs: Vec<Run> = (0..3).map(|_| scan(&root)).collect();
    // Control: the readers under test produced something.
    let types = purl_types(&runs[0].cdx);
    for t in ["gem", "composer", "pub", "nuget", "hex"] {
        assert!(types.contains(t), "no pkg:{t} component; the {t} reader did not run: {types:?}");
    }
    common::parity::assert_parity(runs[0].out.path());
    let first = stable(&runs[0].cdx);
    for r in &runs[1..] {
        assert_eq!(first, stable(&r.cdx));
        assert_eq!(runs[0].warnings, r.warnings);
    }
}

#[test]
fn malformed_manifests_give_the_document_and_warnings_they_gave_before() {
    let dir = tempfile::tempdir().unwrap();
    let root = malformed_tree(dir.path());
    let run = scan(&root);
    let doc = serde_json::to_string_pretty(&stable(&run.cdx)).unwrap() + "\n";
    let warnings = run.warnings.join("\n") + "\n";
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/cataloger_malformed");
    if std::env::var_os("WAYBILL_UPDATE_CATALOGER_BASELINE").is_some() {
        std::fs::create_dir_all(&fixtures).unwrap();
        std::fs::write(fixtures.join("doc.cdx.json"), &doc).unwrap();
        std::fs::write(fixtures.join("warnings.txt"), &warnings).unwrap();
        return;
    }
    let want_doc = std::fs::read_to_string(fixtures.join("doc.cdx.json")).unwrap();
    let want_warnings = std::fs::read_to_string(fixtures.join("warnings.txt")).unwrap();
    assert_eq!(want_warnings, warnings, "warnings differ from the base commit's");
    assert_eq!(want_doc, doc, "document differs from the base commit's");
}
