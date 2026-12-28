//! Spec 1984: a declared version requirement is never a package URL's
//! version, and a declaration waybill cannot read is recorded and counted
//! (#2091, #2090, #2093).
//!
//! Each tree is under `tests/fixtures/declared_ranges/`, with synthetic
//! `waybill-fixture-*` names, scanned offline with an empty `HOME` and
//! `--include-declared-deps`.
#![allow(clippy::unwrap_used)]

use crate::common;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

struct Scan {
    cdx: Value,
    spdx2: Value,
    spdx3: Value,
}

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/declared_ranges").join(name)
}

fn scan(name: &str) -> Scan {
    let out = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let paths = ["o.cdx.json", "o.spdx.json", "o.spdx3.json"].map(|f| out.path().join(f));
    let o = Command::new(common::bin())
        .env("HOME", home.path())
        .env("WAYBILL_DEPS_DEV_NO_CACHE", "1")
        .env("WAYBILL_FIXED_TIMESTAMP", "2026-01-01T00:00:00Z")
        .env("NO_COLOR", "1")
        .args(["--offline", "sbom", "scan", "--path"])
        .arg(fixture(name))
        .args(["--no-deep-hash", "--include-declared-deps", "--format", "cyclonedx-json,spdx-2.3-json,spdx-3-json"])
        .arg("--output")
        .arg(format!("cyclonedx-json={}", paths[0].display()))
        .arg("--output")
        .arg(format!("spdx-2.3-json={}", paths[1].display()))
        .arg("--output")
        .arg(format!("spdx-3-json={}", paths[2].display()))
        .output()
        .unwrap();
    assert!(o.status.success(), "scan of {name} failed: {}", String::from_utf8_lossy(&o.stderr));
    let read = |p: &Path| -> Value { serde_json::from_slice(&std::fs::read(p).unwrap()).unwrap() };
    let s = Scan { cdx: read(&paths[0]), spdx2: read(&paths[1]), spdx3: read(&paths[2]) };
    // T006(f): every tree, not only the range trees.
    same_identities_in_all_formats(&s);
    s
}

/// Every component, nested ones and the document's subject included.
fn components(cdx: &Value) -> Vec<&Value> {
    fn walk<'a>(cs: &'a Value, out: &mut Vec<&'a Value>) {
        for c in cs.as_array().into_iter().flatten() {
            out.push(c);
            walk(&c["components"], out);
        }
    }
    let mut out = vec![&cdx["metadata"]["component"]];
    walk(&cdx["components"], &mut out);
    out
}

/// The one component whose package URL is `base`, versioned or not
/// (`base`, `base@…` or `base?…`).
fn by_base<'a>(cdx: &'a Value, base: &str) -> &'a Value {
    let found: Vec<&Value> = components(cdx)
        .into_iter()
        .filter(|c| {
            c["purl"].as_str().is_some_and(|p| p == base || p.starts_with(&format!("{base}@")) || p.starts_with(&format!("{base}?")))
        })
        .collect();
    let purls: Vec<&Value> = found.iter().map(|c| &c["purl"]).collect();
    assert_eq!(found.len(), 1, "{base}: {purls:?}");
    found[0]
}

fn prop<'a>(c: &'a Value, key: &str) -> Option<&'a str> {
    c["properties"].as_array()?.iter().find(|p| p["name"] == key)?["value"].as_str()
}

fn doc_prop<'a>(cdx: &'a Value, key: &str) -> Option<&'a str> {
    prop(&cdx["metadata"], key)
}

fn ranges(c: &Value) -> Vec<String> {
    prop(c, "waybill:requirement-ranges").map(|v| serde_json::from_str(v).unwrap()).unwrap_or_default()
}

fn purl(c: &Value) -> &str {
    c["purl"].as_str().unwrap()
}

/// A requirement that is no version: no version in the package URL, the
/// requirement as written, design tier, and C151.
fn assert_versionless(s: &Scan, base: &str, raw: &str) {
    let c = by_base(&s.cdx, base);
    assert_eq!(purl(c), base, "{base} carries a version");
    assert!(c["version"].as_str().unwrap_or("").is_empty(), "{base}: version {}", c["version"]);
    assert_eq!(ranges(c), [raw], "{base}");
    assert_eq!(prop(c, "waybill:sbom-tier"), Some("design"), "{base}");
    assert!(prop(c, "waybill:unresolved-reason").is_some(), "{base}: no C151");
}

/// An exact requirement: the package URL's version, the operator removed.
fn assert_version(s: &Scan, base: &str, version: &str) {
    let c = by_base(&s.cdx, base);
    let want = format!("{base}@{version}");
    assert_eq!(purl(c), want, "{base}");
}

/// The same package URLs in CycloneDX, SPDX 2.3 and SPDX 3, for every
/// component but the document's subject (a placeholder subject is written
/// differently per format, whatever this spec does).
fn same_identities_in_all_formats(s: &Scan) {
    let subject = s.cdx["metadata"]["component"]["purl"].as_str().map(str::to_string);
    let not_subject = |p: &String| Some(p) != subject.as_ref();
    let cdx: BTreeSet<String> =
        components(&s.cdx).into_iter().filter_map(|c| c["purl"].as_str().map(str::to_string)).filter(not_subject).collect();
    let spdx2: BTreeSet<String> = s.spdx2["packages"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|p| p["externalRefs"].as_array().into_iter().flatten())
        .filter(|r| r["referenceType"] == "purl")
        .filter_map(|r| r["referenceLocator"].as_str().map(str::to_string))
        .filter(not_subject)
        .collect();
    let spdx3: BTreeSet<String> = s.spdx3["@graph"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|e| e["software_packageUrl"].as_str().map(str::to_string))
        .filter(not_subject)
        .collect();
    assert_eq!(cdx, spdx2, "CycloneDX against SPDX 2.3");
    assert_eq!(cdx, spdx3, "CycloneDX against SPDX 3");
}

const MVN: &str = "pkg:maven/org.waybill.fixture";

// ---------------------------------------------------------------------
// US1: a declared range is not a package's version (FR-001–FR-005, FR-012)
// ---------------------------------------------------------------------

/// The US1 trees, each scanned once by `the_shared_scans_pass_every_check`.
const US1_TREES: [&str; 11] = ["composer", "cocoapods", "mix", "rebar", "maven", "gradle", "gradle-kts", "sbt", "helm", "nuget", "pub"];

type Scans = BTreeMap<&'static str, Scan>;

fn us1_ranges_and_dynamic_versions_are_versionless(scans: &Scans) {
    let cases: &[(&str, &[(&str, &str)])] = &[
        (
            "composer",
            &[
                ("pkg:composer/waybill-fixture/lib", "^1.2"),
                ("pkg:composer/waybill-fixture/other", ">=2.0 <3.0"),
                ("pkg:composer/waybill-fixture/star", "1.*"),
                ("pkg:composer/waybill-fixture/branch", "dev-main"),
                ("pkg:composer/waybill-fixture/alt", "^1.0 || ^2.0"),
            ],
        ),
        ("cocoapods", &[("pkg:cocoapods/WaybillFixtureLib", "~> 1.2"), ("pkg:cocoapods/WaybillFixtureOther", ">= 2.0")]),
        ("mix", &[("pkg:hex/waybill_fixture_lib", "~> 1.2"), ("pkg:hex/waybill_fixture_other", ">= 2.0.0 and < 3.0.0")]),
        ("rebar", &[("pkg:hex/waybill_fixture_lib", "~> 1.2")]),
        (
            "maven",
            &[("pkg:maven/org.waybill.fixture/waybill-fixture-range", "[1.0,2.0)"), ("pkg:maven/org.waybill.fixture/waybill-fixture-release", "RELEASE")],
        ),
        (
            "gradle",
            &[
                ("pkg:maven/org.waybill.fixture/waybill-fixture-range", "[1.0,2.0)"),
                ("pkg:maven/org.waybill.fixture/waybill-fixture-dyn", "1.+"),
                ("pkg:maven/org.waybill.fixture/waybill-fixture-latest", "latest.release"),
            ],
        ),
        (
            "gradle-kts",
            &[("pkg:maven/org.waybill.fixture/waybill-fixture-range", "[1.0,2.0)"), ("pkg:maven/org.waybill.fixture/waybill-fixture-dyn", "1.+")],
        ),
        (
            "sbt",
            &[("pkg:maven/org.waybill.fixture/waybill-fixture-range_2.13", "[1.0,2.0)"), ("pkg:maven/org.waybill.fixture/waybill-fixture-dyn_2.13", "1.+")],
        ),
        (
            "helm",
            &[("pkg:helm/example.invalid/waybill-fixture-lib", "^1.2.0"), ("pkg:helm/example.invalid/waybill-fixture-partial", "1.2")],
        ),
        ("nuget", &[("pkg:nuget/Waybill.Fixture.Range", "[1.0,2.0)"), ("pkg:nuget/Waybill.Fixture.Float", "1.*")]),
        (
            "pub",
            &[
                ("pkg:pub/waybill_fixture_lib", "^1.2.0"),
                ("pkg:pub/waybill_fixture_other", ">=2.0.0 <3.0.0"),
                ("pkg:pub/waybill_fixture_any", "any"),
            ],
        ),
    ];
    for (tree, rows) in cases {
        let s = &scans[tree];
        for (base, raw) in *rows {
            assert_versionless(s, base, raw);
        }
    }
}

fn us1_exact_versions_keep_their_version_without_the_operator(scans: &Scans) {
    let cases: &[(&str, &[(&str, &str)])] = &[
        (
            "composer",
            &[
                ("pkg:composer/waybill-fixture/exact", "1.4.0"),
                ("pkg:composer/waybill-fixture/eq", "1.4.0"),
                ("pkg:composer/waybill-fixture/eqeq", "1.4.0"),
                ("pkg:composer/waybill-fixture/flag", "1.0.0"),
            ],
        ),
        ("cocoapods", &[("pkg:cocoapods/WaybillFixtureExact", "1.4.0"), ("pkg:cocoapods/WaybillFixtureEq", "1.4.0")]),
        ("mix", &[("pkg:hex/waybill_fixture_exact", "1.4.0"), ("pkg:hex/waybill_fixture_eq", "1.4.0")]),
        ("rebar", &[("pkg:hex/waybill_fixture_exact", "1.4.0")]),
        (
            "maven",
            &[
                ("pkg:maven/org.waybill.fixture/waybill-fixture-exact", "1.4.0"),
                ("pkg:maven/org.waybill.fixture/waybill-fixture-hard", "1.4.0"),
                ("pkg:maven/org.waybill.fixture/waybill-fixture-r09", "r09"),
            ],
        ),
        (
            "gradle",
            &[("pkg:maven/org.waybill.fixture/waybill-fixture-exact", "1.4.0"), ("pkg:maven/org.waybill.fixture/waybill-fixture-strict", "1.4.0")],
        ),
        ("gradle-kts", &[("pkg:maven/org.waybill.fixture/waybill-fixture-exact", "1.4.0")]),
        ("sbt", &[("pkg:maven/org.waybill.fixture/waybill-fixture-exact_2.13", "1.4.0")]),
        ("helm", &[("pkg:helm/example.invalid/waybill-fixture-exact", "1.4.0")]),
        ("nuget", &[("pkg:nuget/Waybill.Fixture.Exact", "1.4.0"), ("pkg:nuget/Waybill.Fixture.Hard", "1.4.0")]),
        ("pub", &[("pkg:pub/waybill_fixture_exact", "1.4.0"), ("pkg:pub/waybill_fixture_build", "1.2.3+build.5")]),
    ];
    for (tree, rows) in cases {
        let s = &scans[tree];
        for (base, version) in *rows {
            assert_version(s, base, version);
        }
    }
}

/// Maven's and NuGet's range components were source tier with no C151; they
/// become design tier with a string naming the range. Their exact versions
/// keep source tier and no C151 (A4).
fn us1_maven_and_nuget_ranges_say_why(scans: &Scans) {
    let s = &scans["maven"];
    let range = by_base(&s.cdx, &format!("{MVN}/waybill-fixture-range"));
    assert_eq!(prop(range, "waybill:unresolved-reason"), Some("version range in pom.xml; no version resolved"));
    let exact = by_base(&s.cdx, &format!("{MVN}/waybill-fixture-exact"));
    assert_eq!(prop(exact, "waybill:sbom-tier"), Some("source"));
    assert_eq!(prop(exact, "waybill:unresolved-reason"), None);

    let s = &scans["nuget"];
    let range = by_base(&s.cdx, "pkg:nuget/Waybill.Fixture.Range");
    assert_eq!(
        prop(range, "waybill:unresolved-reason"),
        Some("version range in WaybillFixtureApp.csproj; no packages.lock.json pins it")
    );
    let exact = by_base(&s.cdx, "pkg:nuget/Waybill.Fixture.Exact");
    assert_eq!(prop(exact, "waybill:sbom-tier"), Some("source"));
    assert_eq!(prop(exact, "waybill:unresolved-reason"), None);
}

/// Spec 2022: the checks above, each formerly its own test scanning the US1
/// trees it reads, run against one scan of each tree; a failure names every
/// check that failed.
#[test]
fn the_shared_scans_pass_every_check() {
    let scans: Scans = US1_TREES.iter().map(|t| (*t, scan(t))).collect();
    common::checks::run(
        &scans,
        &[
            ("us1_ranges_and_dynamic_versions_are_versionless", us1_ranges_and_dynamic_versions_are_versionless),
            ("us1_exact_versions_keep_their_version_without_the_operator", us1_exact_versions_keep_their_version_without_the_operator),
            ("us1_maven_and_nuget_ranges_say_why", us1_maven_and_nuget_ranges_say_why),
        ],
    );
}

/// With a lockfile, the locked versions, as on main (FR-005).
#[test]
fn us1_a_lockfile_still_pins_the_version() {
    let cases: &[(&str, &[(&str, &str)])] = &[
        ("composer-lock", &[("pkg:composer/waybill-fixture/lib", "1.4.2"), ("pkg:composer/waybill-fixture/exact", "1.4.0")]),
        ("pub-lock", &[("pkg:pub/waybill_fixture_lib", "1.4.2"), ("pkg:pub/waybill_fixture_any", "3.0.0")]),
        (
            "gradle-lock",
            &[("pkg:maven/org.waybill.fixture/waybill-fixture-dyn", "1.7.0"), ("pkg:maven/org.waybill.fixture/waybill-fixture-range", "1.9.0")],
        ),
        ("mix-lock", &[("pkg:hex/waybill_fixture_lib", "1.4.2")]),
        ("cocoapods-lock", &[("pkg:cocoapods/WaybillFixtureLib", "1.4.2")]),
    ];
    for (tree, rows) in cases {
        let s = scan(tree);
        for (base, version) in *rows {
            assert_version(&s, base, version);
        }
    }
}

/// A dependency declared with no version is versionless, and no requirement
/// nobody wrote is recorded (FR-012).
#[test]
fn us1_no_placeholder_version() {
    for (tree, bases) in [
        ("placeholder-pub", &["pkg:pub/flutter", "pkg:pub/waybill_fixture_path", "pkg:pub/waybill_fixture_git", "pkg:pub/waybill_fixture_bare"][..]),
        ("placeholder-cocoapods", &["pkg:cocoapods/WaybillFixtureBare", "pkg:cocoapods/WaybillFixturePath", "pkg:cocoapods/WaybillFixtureGit"][..]),
        ("placeholder-mix", &["pkg:generic/waybill_fixture_path", "pkg:generic/waybill_fixture_git"][..]),
        ("placeholder-nuget", &["pkg:nuget/Waybill.Fixture.Central"][..]),
    ] {
        let s = scan(tree);
        for c in components(&s.cdx) {
            assert!(!c["purl"].as_str().unwrap_or("").contains("unspecified"), "{tree}: {}", c["purl"]);
        }
        for base in bases {
            let c = by_base(&s.cdx, base);
            assert!(!purl(c).contains('@'), "{tree}: {}", purl(c));
            assert!(ranges(c).is_empty(), "{tree}: {base} records {:?}", ranges(c));
        }
        if tree == "placeholder-mix" {
            let git = by_base(&s.cdx, "pkg:generic/waybill_fixture_git");
            assert!(purl(git).contains("vcs_url="), "{}", purl(git));
        }
    }
}

/// Two projects declare one package with different ranges. Versionless, the
/// two declarations are one component, which keeps both requirements and
/// both declaring files (found at T023 on dart-lang/http, where 27 pub
/// declarations collapsed onto the first one's range and file).
#[test]
fn us1_two_declarations_keep_both_requirements_and_files() {
    let cases: &[(&str, &str, &[&str], &[&str])] = &[
        ("two-composer", "pkg:composer/waybill-fixture/shared", &["^1.2", "^1.5"], &["a1/composer.json", "a2/composer.json"]),
        ("two-cocoapods", "pkg:cocoapods/WaybillFixtureShared", &["~> 1.1", "~> 1.2"], &["a1/Podfile", "a2/Podfile"]),
        ("two-pub", "pkg:pub/waybill_fixture_shared", &["^1.1.0", "^1.2.0"], &["a1/pubspec.yaml", "a2/pubspec.yaml"]),
        ("two-mix", "pkg:hex/waybill_fixture_shared", &["~> 1.1", "~> 1.2"], &["a1/mix.exs", "a2/mix.exs"]),
        ("two-rebar", "pkg:hex/waybill_fixture_shared", &["~> 1.1", "~> 1.2"], &["a1/rebar.config", "a2/rebar.config"]),
        ("two-sbt", "pkg:maven/org.waybill.fixture/waybill-fixture-shared_2.13", &["[1.1,2.0)", "[1.2,2.0)"], &["a1/build.sbt", "a2/build.sbt"]),
        ("two-maven", "pkg:maven/org.waybill.fixture/waybill-fixture-shared", &["[1.1,2.0)", "[1.2,2.0)"], &["a1/pom.xml", "a2/pom.xml"]),
        ("two-gradle", "pkg:maven/org.waybill.fixture/waybill-fixture-shared", &["[1.1,2.0)", "[1.2,2.0)"], &["a1/build.gradle", "a2/build.gradle"]),
        ("two-nuget", "pkg:nuget/Waybill.Fixture.Shared", &["[1.1,2.0)", "[1.2,2.0)"], &["a1/A1.csproj", "a2/A2.csproj"]),
    ];
    for (tree, base, want_ranges, want_files) in cases {
        let s = scan(tree);
        let c = by_base(&s.cdx, base);
        assert_eq!(purl(c), *base, "{tree}");
        let mut got = ranges(c);
        got.sort();
        assert_eq!(got, *want_ranges, "{tree}: requirements");
        let files: Vec<String> = prop(c, "waybill:source-files").map(|v| serde_json::from_str(v).unwrap()).unwrap_or_default();
        for f in *want_files {
            assert!(files.iter().any(|x| x == f), "{tree}: {f} not in {files:?}");
        }
    }
}

/// A path dependency on a sibling project with no version shares that
/// project's versionless package URL. The project's own component is still
/// emitted, citing its own manifest (found at T023 on dart-lang/http, where an
/// intermediate fix dropped `http_client_conformance_tests`).
#[test]
fn us1_a_path_dependency_does_not_hide_the_project_it_names() {
    let s = scan("sibling-pub");
    let b = by_base(&s.cdx, "pkg:pub/waybill_fixture_b");
    assert_eq!(prop(b, "waybill:component-role"), Some("main-module"), "{b}");
    let files: Vec<String> = prop(b, "waybill:source-files").map(|v| serde_json::from_str(v).unwrap()).unwrap_or_default();
    assert!(files.iter().any(|f| f == "b/pubspec.yaml"), "{files:?}");
}

/// A lockless project's exact declaration of a package another project's
/// lockfile lists merges with the locked component and cites its manifest.
/// Before spec 1984 the reader dropped it, so `b/pubspec.yaml` was not cited.
#[test]
fn us1_a_lockless_declaration_of_a_locked_package_cites_its_file() {
    let s = scan("locked-and-lockless-pub");
    let c = by_base(&s.cdx, "pkg:pub/waybill_fixture_x");
    assert_eq!(purl(c), "pkg:pub/waybill_fixture_x@1.2.3");
    let files: Vec<String> = prop(c, "waybill:source-files").map(|v| serde_json::from_str(v).unwrap()).unwrap_or_default();
    for f in ["a/pubspec.lock", "b/pubspec.yaml"] {
        assert!(files.iter().any(|x| x == f), "{f} not in {files:?}");
    }
    assert_eq!(prop(c, "waybill:unresolved-reason"), None, "{c}");
}

// ---------------------------------------------------------------------
// US2: conan reads the declarations it skipped (FR-006, FR-007)
// ---------------------------------------------------------------------

fn assert_test_scope(c: &Value) {
    assert_eq!(c["scope"], "excluded", "{c}");
    assert_eq!(prop(c, "waybill:lifecycle-scope"), Some("test"), "{c}");
}

#[test]
fn us2_conanfile_txt_reads_test_requires() {
    let s = scan("conan-txt");
    assert_version(&s, "pkg:conan/waybill-fixture-a", "1.0.0");
    assert_eq!(ranges(by_base(&s.cdx, "pkg:conan/waybill-fixture-range")), ["[>=1.0 <2]"]);
    assert_version(&s, "pkg:conan/waybill-fixture-t", "2.0.0");
    assert_test_scope(by_base(&s.cdx, "pkg:conan/waybill-fixture-t"));
}

#[test]
fn us2_conanfile_py_reads_a_spaced_range_and_test_requires() {
    let s = scan("conan-py");
    assert_version(&s, "pkg:conan/waybill-fixture-a", "1.0.0");
    let r = by_base(&s.cdx, "pkg:conan/waybill-fixture-r");
    assert_eq!(purl(r), "pkg:conan/waybill-fixture-r");
    assert_eq!(ranges(r), ["[>=1.0 <2]"]);
    assert_version(&s, "pkg:conan/waybill-fixture-t", "2.0.0");
    assert_test_scope(by_base(&s.cdx, "pkg:conan/waybill-fixture-t"));
}

// ---------------------------------------------------------------------
// US3: a requirement waybill cannot name lowers graph completeness (FR-008, FR-009)
// ---------------------------------------------------------------------

/// C104 `partial`, C105 counting `n pip`, and no composition claiming pypi
/// complete.
fn assert_pip_unread(s: &Scan, n: usize) {
    assert_eq!(doc_prop(&s.cdx, "waybill:graph-completeness"), Some("partial"));
    let reason = doc_prop(&s.cdx, "waybill:graph-completeness-reason").unwrap_or_default();
    assert!(reason.contains(&format!("declarations-unread: {n} pip")), "{reason}");
    for comp in s.cdx["compositions"].as_array().into_iter().flatten() {
        if comp["aggregate"] == "complete" {
            let claims = comp["assemblies"].as_array().into_iter().flatten().filter_map(Value::as_str);
            for a in claims {
                assert!(!a.starts_with("pkg:pypi/"), "a complete composition claims {a}");
            }
        }
    }
    for (format, doc) in [("SPDX 2.3", &s.spdx2), ("SPDX 3", &s.spdx3)] {
        let text = doc.to_string();
        assert!(text.contains(&format!("declarations-unread: {n} pip")), "{format} does not count them");
    }
}

#[test]
fn us3_pip_unread_requirements_lower_completeness() {
    let s = scan("pip-unread");
    assert_pip_unread(&s, 2);
}

#[test]
fn us3_a_path_outside_the_root_counts_too() {
    let s = scan("pip-outside");
    assert_pip_unread(&s, 1);
}
