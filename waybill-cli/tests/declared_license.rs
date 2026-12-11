//! A project's own declared license must reach its emitted SBOM.
//!
//! Issue #954. These are integration tests on purpose, and the reason is worth
//! stating because it cost a wrong conclusion during implementation.
//!
//! The cargo reader's unit tests assert that `build_cargo_main_module_entry`
//! returns the declared license. They passed while the emitted SBOM contained
//! no license at all, because the defect was not in the reader: when a
//! `Cargo.lock` is present, the lockfile-derived entry for the same PURL wins,
//! and the branch that augments it with the manifest's facts copied
//! annotations, tier, depends and parent — but not the license. A unit test on
//! the producing function cannot see that. Only a test that reads the document
//! can.
//!
//! So every assertion here reads emitted output, and the lockfile case is a
//! first-class scenario rather than an afterthought.

#[allow(unused_imports)]

use crate::common;

use std::path::Path;
use std::process::Command;

use common::normalize::apply_fake_home_env;

/// Declared licenses found on the document's primary component, per format.
#[derive(Debug, PartialEq, Eq)]
struct LicenseView {
    cdx: Vec<String>,
    cdx_acknowledgement: Vec<String>,
    spdx23: Vec<String>,
    spdx3_present: bool,
}

fn write(path: &Path, body: &str) {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).expect("create fixture dir");
    }
    std::fs::write(path, body).expect("write fixture file");
}

/// Scan `root` and read the primary component's declared licenses out of all
/// three formats.
fn scan(root: &Path) -> LicenseView {
    let tmp = tempfile::tempdir().expect("tempdir");
    let fake_home = tempfile::tempdir().expect("fake-home tempdir");
    let cdx = tmp.path().join("o.cdx.json");
    let s23 = tmp.path().join("o.spdx.json");
    let s3 = tmp.path().join("o.spdx3.json");

    let mut cmd = Command::new(env!("CARGO_BIN_EXE_waybill"));
    apply_fake_home_env(&mut cmd, fake_home.path());
    let out = cmd
        .arg("--offline")
        .arg("sbom")
        .arg("scan")
        .arg("--path")
        .arg(root)
        .arg("--no-deep-hash")
        .arg("--format")
        .arg("cyclonedx-json")
        .arg("--format")
        .arg("spdx-2.3-json")
        .arg("--format")
        .arg("spdx-3-json")
        .arg("--output")
        .arg(format!("cyclonedx-json={}", cdx.display()))
        .arg("--output")
        .arg(format!("spdx-2.3-json={}", s23.display()))
        .arg("--output")
        .arg(format!("spdx-3-json={}", s3.display()))
        .output()
        .expect("waybill should run");
    assert!(
        out.status.success(),
        "scan failed: stderr={}",
        String::from_utf8_lossy(&out.stderr)
    );

    let read = |p: &Path| -> serde_json::Value {
        serde_json::from_str(&std::fs::read_to_string(p).expect("read output"))
            .expect("valid JSON")
    };
    let c = read(&cdx);
    let a = read(&s23);
    let g = read(&s3);

    let primary_ref = c["metadata"]["component"]["bom-ref"]
        .as_str()
        .unwrap_or_default()
        .to_string();
    let primary_name = c["metadata"]["component"]["name"]
        .as_str()
        .unwrap_or_default()
        .to_string();

    let cdx_licenses = c["metadata"]["component"]["licenses"]
        .as_array()
        .cloned()
        .unwrap_or_default();

    // SPDX 2.3: find the package matching the primary component by name and
    // read its `licenseDeclared`, ignoring the NOASSERTION placeholder.
    let spdx23 = a["packages"]
        .as_array()
        .map(|pkgs| {
            pkgs.iter()
                .filter(|p| p["name"].as_str() == Some(primary_name.as_str()))
                .filter_map(|p| p["licenseDeclared"].as_str())
                .filter(|v| *v != "NOASSERTION")
                .map(str::to_string)
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();

    // SPDX 3: presence of any license-expression element mentioning the value
    // is enough here; the exact vocabulary is asserted by the SPDX 3 goldens.
    let spdx3_present = g["@graph"]
        .as_array()
        .map(|els| {
            els.iter().any(|e| {
                e["type"]
                    .as_str()
                    .is_some_and(|t| t.contains("LicenseExpression"))
            })
        })
        .unwrap_or(false);

    let _ = primary_ref;
    LicenseView {
        cdx: cdx_licenses
            .iter()
            .filter_map(|l| {
                l["license"]["id"]
                    .as_str()
                    .or_else(|| l["license"]["name"].as_str())
                    .or_else(|| l["expression"].as_str())
            })
            .map(str::to_string)
            .collect(),
        cdx_acknowledgement: cdx_licenses
            .iter()
            // The two CDX array shapes put `acknowledgement` in different places:
            // nested under `license` for the id/name form, at the entry's top
            // level for the `expression` form. Reading only the nested position
            // silently returned an empty vec for every compound expression.
            .filter_map(|l| {
                l["license"]["acknowledgement"]
                    .as_str()
                    .or_else(|| l["acknowledgement"].as_str())
            })
            .map(str::to_string)
            .collect(),
        spdx23,
        spdx3_present,
    }
}

/// A single-crate cargo project declaring `license` literally.
fn literal_license_project(root: &Path, license: &str) {
    write(
        &root.join("Cargo.toml"),
        &format!(
            "[package]\nname = \"waybill-fixture-declared\"\nversion = \"1.0.0\"\n\
             edition = \"2021\"\nlicense = \"{license}\"\n"
        ),
    );
    write(&root.join("src/main.rs"), "fn main() {}\n");
}

/// A cargo workspace whose member inherits the license, optionally with a
/// lockfile present. The lockfile is what made this feature fail end to end
/// while every unit test passed.
fn workspace_project(root: &Path, with_lockfile: bool) {
    write(
        &root.join("Cargo.toml"),
        "[workspace]\nmembers = [\"member\"]\nresolver = \"2\"\n\n\
         [workspace.package]\nversion = \"9.9.9\"\nlicense = \"Apache-2.0\"\n",
    );
    write(
        &root.join("member/Cargo.toml"),
        "[package]\nname = \"waybill-fixture-member\"\nversion.workspace = true\n\
         license.workspace = true\nedition = \"2021\"\n",
    );
    write(&root.join("member/src/main.rs"), "fn main() {}\n");
    if with_lockfile {
        write(
            &root.join("Cargo.lock"),
            "# This file is automatically @generated by Cargo.\nversion = 4\n\n\
             [[package]]\nname = \"waybill-fixture-member\"\nversion = \"9.9.9\"\n",
        );
    }
}

// ---------------------------------------------------------------------------
// T016 / T017 / T018 — US1: the declared license reaches every format
// ---------------------------------------------------------------------------

#[test]
fn m954_us1_declared_license_reaches_all_three_formats() {
    let tmp = tempfile::tempdir().expect("tempdir");
    literal_license_project(tmp.path(), "Apache-2.0");
    let got = scan(tmp.path());

    assert_eq!(
        got.cdx,
        vec!["Apache-2.0".to_string()],
        "CycloneDX must carry the declared license"
    );
    assert_eq!(
        got.cdx_acknowledgement,
        vec!["declared".to_string()],
        "the license is the project's own declaration, not a third-party conclusion (FR-002)"
    );
    assert_eq!(
        got.spdx23,
        vec!["Apache-2.0".to_string()],
        "SPDX 2.3 licenseDeclared must carry it too"
    );
    assert!(
        got.spdx3_present,
        "SPDX 3 must emit a license-expression element"
    );
}

#[test]
fn m954_us1_control_a_project_declaring_nothing_emits_nothing() {
    // The control for the test above. Without this, an assertion that a license
    // is present could pass for a reason unrelated to extraction — and a test
    // that cannot fail proves nothing.
    let tmp = tempfile::tempdir().expect("tempdir");
    write(
        &tmp.path().join("Cargo.toml"),
        "[package]\nname = \"waybill-fixture-unlicensed\"\nversion = \"1.0.0\"\n\
         edition = \"2021\"\n",
    );
    write(&tmp.path().join("src/main.rs"), "fn main() {}\n");
    let got = scan(tmp.path());
    assert!(
        got.cdx.is_empty() && got.spdx23.is_empty(),
        "a project declaring no license must emit none, got cdx={:?} spdx23={:?}",
        got.cdx,
        got.spdx23
    );
}

#[test]
fn m954_us1_offline_scan_still_carries_the_license() {
    // FR-012 / SC-002. Every scan here is already `--offline`; this test states
    // the requirement explicitly so that a future change routing licenses
    // through enrichment fails here rather than silently regressing offline
    // behaviour.
    let tmp = tempfile::tempdir().expect("tempdir");
    literal_license_project(tmp.path(), "MIT");
    let got = scan(tmp.path());
    assert_eq!(got.cdx, vec!["MIT".to_string()]);
    assert_eq!(got.cdx_acknowledgement, vec!["declared".to_string()]);
}

#[test]
fn m954_us1_no_concluded_licenses_are_invented() {
    // FR-003 / SC-006. A manifest declaration must not appear as a third-party
    // conclusion; enrichment owns that slot and this feature does not touch it.
    let tmp = tempfile::tempdir().expect("tempdir");
    literal_license_project(tmp.path(), "Apache-2.0");
    let got = scan(tmp.path());
    assert!(
        !got.cdx_acknowledgement.iter().any(|a| a == "concluded"),
        "a declared license must not be emitted as concluded, got {:?}",
        got.cdx_acknowledgement
    );
}

// ---------------------------------------------------------------------------
// T019 — FR-007: extraction must never cost a scan or a component
// ---------------------------------------------------------------------------

#[test]
fn m954_fr007_malformed_license_field_does_not_fail_the_scan() {
    // The manifest parses for identity; `license` is the wrong TOML type. The
    // scan must succeed and the component must still be emitted.
    let tmp = tempfile::tempdir().expect("tempdir");
    write(
        &tmp.path().join("Cargo.toml"),
        "[package]\nname = \"waybill-fixture-badtype\"\nversion = \"1.0.0\"\n\
         edition = \"2021\"\nlicense = 42\n",
    );
    write(&tmp.path().join("src/main.rs"), "fn main() {}\n");
    // `scan` asserts a zero exit itself; reaching the assertions proves FR-007.
    let got = scan(tmp.path());
    assert!(
        got.cdx.is_empty(),
        "a non-string license must not be emitted as an identifier"
    );
}

// ---------------------------------------------------------------------------
// T021 / T022 — FR-011a / FR-011b: workspace inheritance
// ---------------------------------------------------------------------------

#[test]
fn m954_fr011a_workspace_inherited_license_reaches_the_sbom() {
    let tmp = tempfile::tempdir().expect("tempdir");
    workspace_project(tmp.path(), false);
    let got = scan(tmp.path());
    assert_eq!(
        got.cdx,
        vec!["Apache-2.0".to_string()],
        "`license.workspace = true` must resolve against [workspace.package]"
    );
}

#[test]
fn m954_fr011a_inheritance_survives_a_lockfile() {
    // THE regression guard for this feature.
    //
    // With a `Cargo.lock` present the lockfile-derived entry wins the PURL and
    // is augmented in place with the manifest's facts. That branch copies a
    // named set of fields; the license was missing from it, so this scenario
    // emitted nothing while the lockfile-free scenario above emitted correctly.
    // Unit tests on the reader could not distinguish the two.
    let tmp = tempfile::tempdir().expect("tempdir");
    workspace_project(tmp.path(), true);
    let got = scan(tmp.path());
    assert_eq!(
        got.cdx,
        vec!["Apache-2.0".to_string()],
        "a declared license must survive the lockfile augment-in-place path"
    );
    assert_eq!(got.cdx_acknowledgement, vec!["declared".to_string()]);
    assert_eq!(got.spdx23, vec!["Apache-2.0".to_string()]);
}

#[test]
fn m954_fr011a_lockfile_and_lockfile_free_scans_agree() {
    // Stronger than the two tests above taken separately: the presence of a
    // lockfile must not change the declared license at all. This is the
    // property that was violated, and it is the one worth guarding.
    let with = tempfile::tempdir().expect("tempdir");
    workspace_project(with.path(), true);
    let without = tempfile::tempdir().expect("tempdir");
    workspace_project(without.path(), false);

    let a = scan(with.path());
    let b = scan(without.path());
    assert_eq!(
        a.cdx, b.cdx,
        "licenses diverged between lockfile and lockfile-free scans of the same manifests"
    );
    assert_eq!(a.cdx_acknowledgement, b.cdx_acknowledgement);
    assert!(
        !a.cdx.is_empty(),
        "control: both scans emitted nothing, so agreement is vacuous"
    );
}

#[test]
fn m954_fr011b_unresolvable_inheritance_emits_nothing_and_succeeds() {
    // The workspace declares a version but no license, so the member inherits
    // nothing. Absent, not an error.
    let tmp = tempfile::tempdir().expect("tempdir");
    write(
        &tmp.path().join("Cargo.toml"),
        "[workspace]\nmembers = [\"member\"]\nresolver = \"2\"\n\n\
         [workspace.package]\nversion = \"9.9.9\"\n",
    );
    write(
        &tmp.path().join("member/Cargo.toml"),
        "[package]\nname = \"waybill-fixture-orphan\"\nversion.workspace = true\n\
         license.workspace = true\nedition = \"2021\"\n",
    );
    write(&tmp.path().join("member/src/main.rs"), "fn main() {}\n");
    let got = scan(tmp.path());
    assert!(
        got.cdx.is_empty(),
        "an inheritance nothing satisfies is a missing declaration, got {:?}",
        got.cdx
    );
}

// ---------------------------------------------------------------------------
// Per-ecosystem coverage, each asserted twice: without its lockfile and with it.
//
// The second half is not redundant. Readers merge manifest facts onto a
// lockfile-derived entry by copying an explicit list of fields, and a field
// absent from that list is silently dropped. That is how the cargo defect hid
// behind passing unit tests, and pip had the identical defect — found by this
// pair of assertions, not by review.
// ---------------------------------------------------------------------------

/// Scan `root` twice, once as given and once after `add_lockfile` runs, and
/// assert both yield `expected` on the primary component.
fn assert_license_with_and_without_lockfile(
    ecosystem: &str,
    build: impl Fn(&Path),
    add_lockfile: impl Fn(&Path),
    expected: &str,
) {
    let plain = tempfile::tempdir().expect("tempdir");
    build(plain.path());
    let without = scan(plain.path());
    assert_eq!(
        without.cdx,
        vec![expected.to_string()],
        "{ecosystem}: declared license missing without a lockfile"
    );
    assert_eq!(
        without.cdx_acknowledgement,
        vec!["declared".to_string()],
        "{ecosystem}: must be attributed as declared"
    );

    let locked = tempfile::tempdir().expect("tempdir");
    build(locked.path());
    add_lockfile(locked.path());
    let with = scan(locked.path());
    assert_eq!(
        with.cdx,
        vec![expected.to_string()],
        "{ecosystem}: declared license lost once a lockfile is present — the \
         augment-in-place merge dropped it"
    );
    assert_eq!(
        without.cdx, with.cdx,
        "{ecosystem}: a lockfile must not change the declared license"
    );
}

#[test]
fn m954_npm_declared_license_survives_package_lock() {
    assert_license_with_and_without_lockfile(
        "npm",
        |root| {
            // A compound SPDX expression, the form npm documents. It must stay
            // one expression rather than being split and re-joined downstream.
            write(
                &root.join("package.json"),
                r#"{ "name": "waybill-fixture-npmlic", "version": "1.0.0", "license": "(ISC OR GPL-3.0)" }
"#,
            );
        },
        |root| {
            write(
                &root.join("package-lock.json"),
                r#"{
  "name": "waybill-fixture-npmlic",
  "version": "1.0.0",
  "lockfileVersion": 3,
  "requires": true,
  "packages": {
    "": { "name": "waybill-fixture-npmlic", "version": "1.0.0" }
  }
}
"#,
            );
        },
        "(ISC OR GPL-3.0)",
    );
}

#[test]
fn m954_pip_declared_license_survives_uv_lock() {
    // This pairing found a real defect: with `uv.lock` present the license was
    // dropped, exactly as in cargo.
    assert_license_with_and_without_lockfile(
        "pip",
        |root| {
            write(
                &root.join("pyproject.toml"),
                "[project]\nname = \"waybill-fixture-piplic\"\nversion = \"1.0.0\"\n\
                 license = \"MIT AND (Apache-2.0 OR BSD-2-Clause)\"\n",
            );
        },
        |root| {
            write(
                &root.join("uv.lock"),
                "version = 1\nrequires-python = \">=3.10\"\n\n[[package]]\n\
                 name = \"waybill-fixture-piplic\"\nversion = \"1.0.0\"\n\
                 source = { editable = \".\" }\n",
            );
        },
        "MIT AND (Apache-2.0 OR BSD-2-Clause)",
    );
}

#[test]
fn m954_maven_declared_license_from_pom() {
    let tmp = tempfile::tempdir().expect("tempdir");
    write(
        &tmp.path().join("pom.xml"),
        "<project xmlns=\"http://maven.apache.org/POM/4.0.0\">\n\
         <modelVersion>4.0.0</modelVersion>\n\
         <groupId>dev.waybill.fixture</groupId>\n\
         <artifactId>waybill-fixture-mvnlic</artifactId>\n\
         <version>1.0.0</version>\n\
         <licenses><license><name>Apache-2.0</name></license></licenses>\n\
         </project>\n",
    );
    let got = scan(tmp.path());
    assert_eq!(got.cdx, vec!["Apache-2.0".to_string()]);
    assert_eq!(got.cdx_acknowledgement, vec!["declared".to_string()]);
}

#[test]
fn m954_pip_license_file_reference_is_not_an_identifier() {
    // FR-011 — the deprecated `{ file = ... }` table form is a path.
    let tmp = tempfile::tempdir().expect("tempdir");
    write(
        &tmp.path().join("pyproject.toml"),
        "[project]\nname = \"waybill-fixture-pipfile\"\nversion = \"1.0.0\"\n\
         license = { file = \"LICENSE.txt\" }\n",
    );
    let got = scan(tmp.path());
    assert!(
        got.cdx.is_empty(),
        "a license file path must not be emitted as an identifier, got {:?}",
        got.cdx
    );
}

#[test]
fn m954_pip_license_text_table_is_read() {
    // The sibling `{ text = ... }` form carries a value, so it is read; free
    // text that will not canonicalise is preserved by the ladder.
    let tmp = tempfile::tempdir().expect("tempdir");
    write(
        &tmp.path().join("pyproject.toml"),
        "[project]\nname = \"waybill-fixture-piptext\"\nversion = \"1.0.0\"\n\
         license = { text = \"MIT\" }\n",
    );
    let got = scan(tmp.path());
    assert_eq!(got.cdx, vec!["MIT".to_string()]);
}

#[test]
fn m954_composer_array_joins_with_or() {
    // Composer is the ONE verified ecosystem that documents the relationship:
    // an array is a choice between licenses. Anything else here would assert
    // that a consumer must satisfy both, which the project did not say.
    let tmp = tempfile::tempdir().expect("tempdir");
    write(
        &tmp.path().join("composer.json"),
        r#"{ "name": "waybill-fixture/composerlic", "license": ["LGPL-2.1-only", "GPL-3.0-or-later"] }
"#,
    );
    let got = scan(tmp.path());
    assert_eq!(
        got.cdx,
        vec!["LGPL-2.1-only OR GPL-3.0-or-later".to_string()],
        "composer arrays are disjunctive per its schema docs"
    );
    assert_eq!(got.cdx_acknowledgement, vec!["declared".to_string()]);
}

#[test]
fn m954_nuget_reads_package_license_expression() {
    // Regression guard for a real bug: PropertyMap lowercases its keys on
    // insert (MSBuild property names are case-insensitive), so a lookup using
    // the documented casing silently returned None. A unit test building the
    // map by hand would have used the same wrong casing and passed.
    let tmp = tempfile::tempdir().expect("tempdir");
    write(
        &tmp.path().join("App.csproj"),
        r#"<Project Sdk="Microsoft.NET.Sdk">
  <PropertyGroup>
    <AssemblyName>waybill-fixture-nugetlic</AssemblyName>
    <Version>1.0.0</Version>
    <PackageLicenseExpression>Apache-2.0</PackageLicenseExpression>
  </PropertyGroup>
</Project>
"#,
    );
    let got = scan(tmp.path());
    assert_eq!(got.cdx, vec!["Apache-2.0".to_string()]);
}

#[test]
fn m954_gem_licenses_array_is_not_truncated() {
    // `license` is a prefix of `licenses`, so a naive assignment match reads
    // only the first array element and a dual-licensed gem loses one.
    let tmp = tempfile::tempdir().expect("tempdir");
    write(
        &tmp.path().join("waybill-fixture-gemlic.gemspec"),
        r#"Gem::Specification.new do |spec|
  spec.name    = "waybill-fixture-gemlic"
  spec.version = "1.0.0"
  spec.licenses = ["MIT", "Apache-2.0"]
end
"#,
    );
    let got = scan(tmp.path());
    // Both entries must survive — that is the anti-truncation property, and it
    // holds regardless of how each format shapes them.
    //
    // The shapes differ by design: CycloneDX splits an AND into one `license.id`
    // per operand, which keeps each listed id matchable, while SPDX 2.3 keeps the
    // whole expression in `licenseDeclared`. So the OPERATOR is asserted against
    // SPDX, where it is unambiguously visible in either case.
    assert!(
        got.cdx.iter().any(|l| l == "MIT") && got.cdx.iter().any(|l| l == "Apache-2.0"),
        "both array entries must survive in CycloneDX; got {:?}",
        got.cdx
    );
    assert_eq!(
        got.spdx23,
        vec!["MIT AND Apache-2.0".to_string()],
        "RubyGems states no relationship between array entries, so conjunction is \
         the recorded fallback, and SPDX 2.3 is where that operator is visible"
    );
}

#[test]
fn m954_elixir_reads_package_licenses() {
    let tmp = tempfile::tempdir().expect("tempdir");
    write(
        &tmp.path().join("mix.exs"),
        r#"defmodule WaybillFixture.MixProject do
  use Mix.Project
  def project do
    [app: :waybill_fixture_elixirlic, version: "1.0.0", package: package()]
  end
  defp package do
    [licenses: ["Apache-2.0"], links: %{}]
  end
end
"#,
    );
    let got = scan(tmp.path());
    assert_eq!(got.cdx, vec!["Apache-2.0".to_string()]);
}

/// An OTP application descriptor in the shape every sampled rebar3 project
/// uses: `{licenses, [...]}` inside the `.app.src`.
fn erlang_app(root: &Path, licenses: &str) {
    write(
        &root.join("src/waybill_fixture_erllic.app.src"),
        &format!(
            r#"%% comment lines must not confuse the parser: {{licenses, ["GPL-3.0"]}}
{{application, waybill_fixture_erllic,
 [{{description, "fixture"}},
  {{vsn, "1.0.0"}},
  {{applications, [kernel, stdlib]}},
  {{licenses, [{licenses}]}},
  {{links, [{{"GitHub", "https://example.invalid"}}]}}
 ]}}.
"#
        ),
    );
    write(&root.join("rebar.config"), "{deps, []}.\n");
}

#[test]
fn m954_erlang_reads_app_src_licenses() {
    let tmp = tempfile::tempdir().expect("tempdir");
    erlang_app(tmp.path(), r#""Apache-2.0""#);
    let got = scan(tmp.path());
    assert_eq!(got.cdx, vec!["Apache-2.0".to_string()]);
}

#[test]
fn m954_erlang_license_list_joins_with_and() {
    // jiffy declares `{licenses, ["MIT", "BSD-3-Clause"]}`. Hex states no
    // relationship between entries, so the conjunctive fallback applies.
    let tmp = tempfile::tempdir().expect("tempdir");
    erlang_app(tmp.path(), r#""MIT", "BSD-3-Clause""#);
    let got = scan(tmp.path());
    assert_eq!(got.spdx23, vec!["MIT AND BSD-3-Clause".to_string()]);
}

#[test]
fn m954_erlang_free_form_name_is_preserved_as_a_license_ref() {
    // lager declares `{licenses, ["Apache 2"]}`, which is not an SPDX id.
    let tmp = tempfile::tempdir().expect("tempdir");
    erlang_app(tmp.path(), r#""Apache 2""#);
    let got = scan(tmp.path());
    assert!(!got.cdx.is_empty(), "a free-form name must be preserved, not dropped");
    assert!(
        got.spdx23.iter().all(|v| v.starts_with("LicenseRef-")),
        "it must be a non-listed reference, got {:?}",
        got.spdx23
    );
}

#[test]
fn m954_scala_free_form_name_is_preserved_as_a_license_ref() {
    // sbt names are free-form: its own documented example is "Apache 2", not
    // Apache-2.0. This is the case that justifies FR-004 — under the
    // drop-on-failure behaviour #957 shipped, scala would emit nothing for the
    // common shape. It must also never be presented as a listed identifier.
    let tmp = tempfile::tempdir().expect("tempdir");
    write(
        &tmp.path().join("build.sbt"),
        r#"name := "waybill-fixture-scalalic"
version := "1.0.0"
organization := "dev.waybill.fixture"
licenses := Seq(("Apache 2", url("http://www.apache.org/licenses/LICENSE-2.0.txt")))
"#,
    );
    let got = scan(tmp.path());
    assert!(
        !got.cdx.is_empty(),
        "a free-form sbt license name must be preserved, not dropped"
    );
    assert!(
        got.spdx23.iter().all(|v| v.starts_with("LicenseRef-")),
        "it must be a non-listed reference, never a listed identifier, got {:?}",
        got.spdx23
    );
    // The URL half of the tuple must not leak in as a license.
    assert!(
        !got.cdx.iter().any(|v| v.contains("http")),
        "a URL is not a license identifier, got {:?}",
        got.cdx
    );
}

#[test]
fn m954_npm_nameless_nested_manifest_still_declares_a_license() {
    // A nested `package.json` with no `name` still declares its own license.
    // Only `name` is missing, and only `name` is synthesized from the directory
    // basename; every other field in the file is the project's own.
    //
    // The synthesiser requires a `package-lock.json` IN THE NESTED DIRECTORY.
    // That is easy to miss — the first fixture written for this test omitted it
    // and produced no synthesized component at all, so the assertion would have
    // been vacuous rather than failing.
    let tmp = tempfile::tempdir().expect("tempdir");
    write(
        &tmp.path().join("package.json"),
        r#"{ "name": "waybill-fixture-root", "version": "1.0.0", "workspaces": ["apps/*"] }
"#,
    );
    write(
        &tmp.path().join("apps/svc/package.json"),
        r#"{ "version": "1.0.0", "license": "MPL-2.0" }
"#,
    );
    write(
        &tmp.path().join("apps/svc/package-lock.json"),
        r#"{ "version": "1.0.0", "lockfileVersion": 3, "requires": true, "packages": { "": { "version": "1.0.0" } } }
"#,
    );

    let tmpdir = tempfile::tempdir().expect("out tempdir");
    let fake_home = tempfile::tempdir().expect("fake home");
    let cdx = tmpdir.path().join("o.cdx.json");
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_waybill"));
    apply_fake_home_env(&mut cmd, fake_home.path());
    let out = cmd
        .arg("--offline")
        .arg("sbom")
        .arg("scan")
        .arg("--path")
        .arg(tmp.path())
        .arg("--no-deep-hash")
        .arg("--format")
        .arg("cyclonedx-json")
        .arg("--output")
        .arg(format!("cyclonedx-json={}", cdx.display()))
        .output()
        .expect("waybill should run");
    assert!(out.status.success(), "scan failed: {}", String::from_utf8_lossy(&out.stderr));
    let doc: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&cdx).expect("read")).expect("json");

    let synthesized: Vec<&serde_json::Value> = doc["components"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter(|c| {
                    c["properties"].as_array().is_some_and(|ps| {
                        ps.iter().any(|p| p["name"] == "waybill:synthesized-from")
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    assert_eq!(
        synthesized.len(),
        1,
        "control: exactly one nameless-nested component must be synthesized, else \
         the license assertion below proves nothing"
    );
    let names: Vec<&str> = synthesized[0]["licenses"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|l| l["license"]["id"].as_str().or_else(|| l["license"]["name"].as_str()))
                .collect()
        })
        .unwrap_or_default();
    assert_eq!(names, vec!["MPL-2.0"]);
}

// ---------------------------------------------------------------------------
// FR-016 / SC-001a — the document's primary component
// ---------------------------------------------------------------------------

#[test]
fn m954_fr016_primary_component_carries_the_license_when_one_main_module() {
    // With a single main-module, root selection's count==1 fast path makes that
    // component the primary one, so it carries its own license. No inheritance
    // step exists or is needed.
    let tmp = tempfile::tempdir().expect("tempdir");
    literal_license_project(tmp.path(), "Apache-2.0");
    let got = scan(tmp.path());
    assert_eq!(got.cdx, vec!["Apache-2.0".to_string()]);
}

#[test]
fn m954_fr016_synthetic_root_carries_no_license_with_several_main_modules() {
    // Two main-modules, only one licensed. Root selection falls past the
    // count==1 fast path to a synthetic root, which must NOT adopt either
    // project's license — asserting one project's terms for a directory that
    // contains two is a claim no manifest makes.
    //
    // Together with the test above this pins FR-016 in both directions, which is
    // why FR-016 needed no implementation: the two clauses describe behaviour
    // root selection already had.
    let tmp = tempfile::tempdir().expect("tempdir");
    write(
        &tmp.path().join("a/Cargo.toml"),
        "[package]\nname = \"waybill-fixture-licensed-a\"\nversion = \"1.0.0\"\n\
         edition = \"2021\"\nlicense = \"Apache-2.0\"\n",
    );
    write(&tmp.path().join("a/src/main.rs"), "fn main() {}\n");
    write(
        &tmp.path().join("b/Cargo.toml"),
        "[package]\nname = \"waybill-fixture-unlicensed-b\"\nversion = \"1.0.0\"\n\
         edition = \"2021\"\n",
    );
    write(&tmp.path().join("b/src/main.rs"), "fn main() {}\n");

    let got = scan(tmp.path());
    assert!(
        got.cdx.is_empty(),
        "a synthetic scan-root must not adopt one project's license, got {:?}",
        got.cdx
    );
}

// ---------------------------------------------------------------------------
// FR-008a — Haskell is on the shared ladder, superseding #957
// ---------------------------------------------------------------------------

#[test]
fn m954_fr008a_haskell_preserves_an_uncanonicalisable_license() {
    // #957 implemented Haskell alone and DISCARDED a value that would not
    // canonicalise. That left the one finished ecosystem as the only one losing
    // a declaration. It now routes through the shared ladder.
    let tmp = tempfile::tempdir().expect("tempdir");
    write(
        &tmp.path().join("waybill-fixture-hslic.cabal"),
        "cabal-version:   2.4\nname:            waybill-fixture-hslic\n\
         version:         1.0.0\nlicense:         AllRightsReserved\n\n\
         library\n  build-depends: base\n",
    );
    let got = scan(tmp.path());
    assert!(
        !got.cdx.is_empty(),
        "an uncanonicalisable .cabal license must be preserved, not dropped"
    );
    assert!(
        got.spdx23.iter().all(|v| v.starts_with("LicenseRef-")),
        "and never presented as a listed identifier, got {:?}",
        got.spdx23
    );
}

#[test]
fn m954_fr008a_haskell_still_canonicalises_a_valid_license() {
    // Control: the preserve path must not swallow values that DO canonicalise.
    let tmp = tempfile::tempdir().expect("tempdir");
    write(
        &tmp.path().join("waybill-fixture-hsok.cabal"),
        "cabal-version:   2.4\nname:            waybill-fixture-hsok\n\
         version:         1.0.0\nlicense:         BSD-3-Clause\n\n\
         library\n  build-depends: base\n",
    );
    let got = scan(tmp.path());
    assert_eq!(got.cdx, vec!["BSD-3-Clause".to_string()]);
}

// ---------------------------------------------------------------------------
// T019 / US2 — FR-004: an unrecognised declaration is preserved
// ---------------------------------------------------------------------------

#[test]
fn m954_fr004_uncanonicalisable_license_is_preserved_in_the_document() {
    // `AllRightsReserved` is a real legacy spelling and not a valid SPDX
    // expression. It must survive into the document rather than be dropped:
    // SPDX 2.3 mints a `LicenseRef-` for it, so `licenseDeclared` must not be
    // NOASSERTION.
    let tmp = tempfile::tempdir().expect("tempdir");
    literal_license_project(tmp.path(), "AllRightsReserved");
    let got = scan(tmp.path());
    assert!(
        !got.spdx23.is_empty(),
        "an unrecognised declaration must not become NOASSERTION — dropping it \
         loses the most legally significant thing the manifest says"
    );
    assert!(
        got.spdx23.iter().all(|v| v.starts_with("LicenseRef-")),
        "it must be a non-listed license reference, never presented as a listed \
         identifier (FR-004c), got {:?}",
        got.spdx23
    );
    assert!(
        !got.cdx.is_empty(),
        "CycloneDX must carry it too, got {:?}",
        got.cdx
    );
}
