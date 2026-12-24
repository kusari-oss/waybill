//! Spec 1989: a package's authors are its authors, not its supplier; the
//! scanned project's own package is not credited to a registry that did not
//! supply it; and creators and authors carry their email in each format's own
//! field (#2136, #2065, #1922).
//!
//! Every tree is written at run time from the probe's
//! (`specs/1989-authors-and-suppliers/measurements/authors-probe.sh`), with
//! synthetic `waybill-fixture-*` names: git cannot be relied on to keep a
//! `node_modules/` or a dist-info in a committed fixture. Every scan is
//! offline, with `HOME` a fresh directory.
#![allow(clippy::unwrap_used)]

use crate::common;

use std::path::Path;
use std::process::Command;

use serde_json::{json, Value};

const KEY: &str = "waybill:manifest-authors";

struct Scan {
    cdx: Value,
    spdx2: Value,
    spdx3: Value,
    _dir: tempfile::TempDir,
}

fn write(root: &Path, files: &[(&str, &str)]) {
    for (path, body) in files {
        let p = root.join(path);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, body).unwrap();
    }
}

fn scan(files: &[(&str, &str)], args: &[&str]) -> Scan {
    scan_with(files, args, |_| {})
}

/// `prepare` runs on the tree after it is written (a `git init`, say).
fn scan_with(files: &[(&str, &str)], args: &[&str], prepare: impl FnOnce(&Path)) -> Scan {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("t");
    std::fs::create_dir_all(&root).unwrap();
    write(&root, files);
    prepare(&root);
    let home = dir.path().join("home");
    std::fs::create_dir_all(&home).unwrap();
    let out = dir.path().join("out");
    std::fs::create_dir_all(&out).unwrap();
    let paths = ["o.cdx.json", "o.spdx.json", "o.spdx3.json"].map(|f| out.join(f));
    let o = Command::new(common::bin())
        .env_remove("CARGO_HOME")
        .env_remove("XDG_CACHE_HOME")
        .env("HOME", &home)
        .env("WAYBILL_DEPS_DEV_NO_CACHE", "1")
        .env("WAYBILL_FIXED_TIMESTAMP", "2026-01-01T00:00:00Z")
        .env("NO_COLOR", "1")
        .args(["--offline", "sbom", "scan", "--path"])
        .arg(&root)
        .args(["--no-deep-hash", "--format", "cyclonedx-json,spdx-2.3-json,spdx-3-json"])
        .arg("--output")
        .arg(format!("cyclonedx-json={}", paths[0].display()))
        .arg("--output")
        .arg(format!("spdx-2.3-json={}", paths[1].display()))
        .arg("--output")
        .arg(format!("spdx-3-json={}", paths[2].display()))
        .args(args)
        .output()
        .unwrap();
    assert!(o.status.success(), "scan failed: {}", String::from_utf8_lossy(&o.stderr));
    let read = |p: &Path| -> Value { serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap() };
    Scan { cdx: read(&paths[0]), spdx2: read(&paths[1]), spdx3: read(&paths[2]), _dir: dir }
}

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

/// The CycloneDX component whose purl starts with `purl` (`pkg:npm/x@1`).
fn cdx_component<'a>(cdx: &'a Value, purl: &str) -> &'a Value {
    components(cdx)
        .into_iter()
        .find(|c| c["purl"].as_str().is_some_and(|p| p == purl))
        .unwrap_or_else(|| panic!("no component {purl}"))
}

fn supplier(cdx: &Value, purl: &str) -> Option<String> {
    cdx_component(cdx, purl)["supplier"]["name"].as_str().map(str::to_string)
}

fn authors(cdx: &Value, purl: &str) -> Value {
    cdx_component(cdx, purl)["authors"].clone()
}

fn spdx2_package<'a>(doc: &'a Value, purl: &str) -> &'a Value {
    doc["packages"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| {
            p["externalRefs"].as_array().into_iter().flatten().any(|r| r["referenceLocator"].as_str() == Some(purl))
        })
        .unwrap_or_else(|| panic!("no SPDX 2.3 package {purl}"))
}

fn spdx3_package<'a>(doc: &'a Value, purl: &str) -> &'a Value {
    doc["@graph"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["type"] == "software_Package" && e["software_packageUrl"].as_str() == Some(purl))
        .unwrap_or_else(|| panic!("no SPDX 3 package {purl}"))
}

/// An SPDX 3 agent as `Type:name <email>`, its email from `externalIdentifier`.
fn spdx3_agent(doc: &Value, iri: &str) -> String {
    let agent = doc["@graph"].as_array().unwrap().iter().find(|e| e["spdxId"] == iri).unwrap_or_else(|| panic!("no agent {iri}"));
    let email = agent["externalIdentifier"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|x| x["externalIdentifierType"] == "email")
        .and_then(|x| x["identifier"].as_str());
    let base = format!("{}:{}", agent["type"].as_str().unwrap(), agent["name"].as_str().unwrap());
    match email {
        Some(e) => format!("{base} <{e}>"),
        None => base,
    }
}

fn spdx3_supplier(doc: &Value, purl: &str) -> Option<String> {
    spdx3_package(doc, purl)["suppliedBy"].as_str().map(|iri| spdx3_agent(doc, iri))
}

fn spdx3_authors(doc: &Value, purl: &str) -> Vec<String> {
    spdx3_package(doc, purl)["originatedBy"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(|iri| spdx3_agent(doc, iri))
        .collect()
}

/// One component's supplier and authors, in all three formats, as expected.
fn assert_authorship(s: &Scan, purl: &str, supplier_name: Option<&str>, expected_authors: &[(&str, Option<&str>)]) {
    assert_eq!(supplier(&s.cdx, purl).as_deref(), supplier_name, "{purl}: CycloneDX supplier");
    let pkg = spdx2_package(&s.spdx2, purl);
    assert_eq!(
        pkg["supplier"].as_str(),
        supplier_name.map(|n| format!("Organization: {n}")).as_deref(),
        "{purl}: SPDX 2.3 supplier"
    );
    assert_eq!(spdx3_supplier(&s.spdx3, purl), supplier_name.map(|n| format!("Organization:{n}")), "{purl}: SPDX 3 supplier");
    let cdx_expected: Vec<Value> = expected_authors
        .iter()
        .map(|(n, e)| match e {
            Some(e) => json!({"name": n, "email": e}),
            None => json!({"name": n}),
        })
        .collect();
    let cdx_expected = if cdx_expected.is_empty() { Value::Null } else { Value::Array(cdx_expected) };
    assert_eq!(authors(&s.cdx, purl), cdx_expected, "{purl}: CycloneDX authors");
    let originator = expected_authors.first().map(|(n, e)| match e {
        Some(e) => format!("Person: {n} ({e})"),
        None => format!("Person: {n}"),
    });
    assert_eq!(pkg["originator"].as_str(), originator.as_deref(), "{purl}: SPDX 2.3 originator");
    let spdx3_expected: Vec<String> = expected_authors
        .iter()
        .map(|(n, e)| match e {
            Some(e) => format!("Person:{n} <{e}>"),
            None => format!("Person:{n}"),
        })
        .collect();
    assert_eq!(spdx3_authors(&s.spdx3, purl), spdx3_expected, "{purl}: SPDX 3 originatedBy");
}

fn spdx23_validation_errors(doc: &Value) -> Vec<String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/schemas/spdx-2.3.json");
    let schema: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let validator = jsonschema::validator_for(&schema).unwrap();
    validator.iter_errors(doc).map(|e| format!("{}: {e}", e.instance_path())).collect()
}

/// The schema validators, no internal key in any format, and the parity rows'
/// extractors agreeing across the three formats.
fn assert_valid_and_agreeing(s: &Scan, rows: &[&str], what: &str) {
    let errors = common::cdx_schema::cdx_validation_errors(&s.cdx);
    assert!(errors.is_empty(), "{what}: CycloneDX schema: {errors:?}");
    let errors = spdx23_validation_errors(&s.spdx2);
    assert!(errors.is_empty(), "{what}: SPDX 2.3 schema: {errors:?}");
    for (i, doc) in [&s.cdx, &s.spdx2, &s.spdx3].iter().enumerate() {
        assert!(!doc.to_string().contains(KEY), "{what}: format {i} leaks the internal key");
    }
    for row in rows {
        let ex = waybill::parity::extractors::EXTRACTORS.iter().find(|e| e.row_id == *row).unwrap();
        let cdx = (ex.cdx)(&s.cdx);
        assert!(!cdx.is_empty(), "{what}: {row} extracts nothing");
        assert_eq!(cdx, (ex.spdx23)(&s.spdx2), "{what}: {row}, CycloneDX against SPDX 2.3");
        assert_eq!(cdx, (ex.spdx3)(&s.spdx3), "{what}: {row}, CycloneDX against SPDX 3");
    }
}

/// A CycloneDX document's text without the fields the installed metadata adds
/// (authors and their SPDX 3 projection) or `node_modules/` sets
/// (`waybill:file-inventory-skipped-build-dirs`; analyze I1).
fn without_authors(cdx: &Value) -> Value {
    let mut d = cdx.clone();
    fn strip(v: &mut Value) {
        match v {
            Value::Object(m) => {
                m.remove("authors");
                m.remove("serialNumber");
                m.remove("timestamp");
                if let Some(Value::Array(props)) = m.get_mut("properties") {
                    props.retain(|p| p["name"] != "waybill:file-inventory-skipped-build-dirs");
                }
                for (_, x) in m.iter_mut() {
                    strip(x);
                }
            }
            Value::Array(a) => a.iter_mut().for_each(strip),
            _ => {}
        }
    }
    strip(&mut d);
    d
}

// ---------------------------------------------------------------------------
// Trees (the probe's).
// ---------------------------------------------------------------------------

const GEMSPEC: &str = r#"Gem::Specification.new do |s|
  s.name = "waybill-fixture-gem"
  s.version = "1.0.0"
  s.authors = ["Waybill Fixture Author", "Second Author"]
  s.licenses = ["MIT"]
end
"#;

fn gem_tree() -> Vec<(&'static str, &'static str)> {
    vec![("usr/lib/ruby/gems/3.3.0/specifications/waybill-fixture-gem-1.0.0.gemspec", GEMSPEC)]
}

const NPM_PACKAGE: &str = r#"{"name":"waybill-fixture-app","version":"1.0.0","dependencies":{"waybill-fixture-npm":"1.0.0","@waybill-fixture/scoped":"1.0.0"}}"#;
const NPM_LOCK: &str = r#"{"name":"waybill-fixture-app","version":"1.0.0","lockfileVersion":3,"requires":true,"packages":{
"":{"name":"waybill-fixture-app","version":"1.0.0","dependencies":{"waybill-fixture-npm":"1.0.0","@waybill-fixture/scoped":"1.0.0"}},
"node_modules/waybill-fixture-npm":{"version":"1.0.0","resolved":"https://registry.npmjs.org/waybill-fixture-npm/-/waybill-fixture-npm-1.0.0.tgz","integrity":"sha512-AAAA"},
"node_modules/@waybill-fixture/scoped":{"version":"1.0.0","resolved":"https://registry.npmjs.org/@waybill-fixture/scoped/-/scoped-1.0.0.tgz","integrity":"sha512-BBBB"}}}"#;

fn npm_tree(with_node_modules: bool) -> Vec<(&'static str, &'static str)> {
    let mut t = vec![("package.json", NPM_PACKAGE), ("package-lock.json", NPM_LOCK)];
    if with_node_modules {
        t.push((
            "node_modules/waybill-fixture-npm/package.json",
            r#"{"name":"waybill-fixture-npm","version":"1.0.0","author":{"name":"Waybill Fixture Author","email":"author@example.invalid","url":"https://example.invalid/author"},"maintainers":[{"name":"Registry Account","email":"account@example.invalid"}],"license":"MIT"}"#,
        ));
        t.push((
            "node_modules/@waybill-fixture/scoped/package.json",
            r#"{"name":"@waybill-fixture/scoped","version":"1.0.0","author":"Scoped Author <scoped@example.invalid> (https://example.invalid/scoped)","license":"MIT"}"#,
        ));
    }
    t
}

const SITE: &str = "venv/lib/python3.12/site-packages";

fn pip_tree() -> Vec<(String, &'static str)> {
    vec![
        (
            format!("{SITE}/waybill_fixture_pip-1.0.0.dist-info/METADATA"),
            "Metadata-Version: 2.1\nName: waybill-fixture-pip\nVersion: 1.0.0\nAuthor: Waybill Fixture Author\nAuthor-email: author@example.invalid\nLicense: MIT\n",
        ),
        (format!("{SITE}/waybill_fixture_pip-1.0.0.dist-info/RECORD"), ""),
        (
            format!("{SITE}/waybill_fixture_pip2-1.0.0.dist-info/METADATA"),
            "Metadata-Version: 2.3\nName: waybill-fixture-pip2\nVersion: 1.0.0\nAuthor-email: First Author <first@example.invalid>, Second Author <second@example.invalid>\nMaintainer-email: The Maintainer <maint@example.invalid>\nLicense-Expression: MIT\n",
        ),
        (format!("{SITE}/waybill_fixture_pip2-1.0.0.dist-info/RECORD"), ""),
        (
            format!("{SITE}/waybill_fixture_pip3-1.0.0.dist-info/METADATA"),
            "Metadata-Version: 2.1\nName: waybill-fixture-pip3\nVersion: 1.0.0\nMaintainer: Only A Maintainer\nLicense: MIT\n",
        ),
        (format!("{SITE}/waybill_fixture_pip3-1.0.0.dist-info/RECORD"), ""),
    ]
}

fn refs<'a>(t: &'a [(String, &'static str)]) -> Vec<(&'a str, &'static str)> {
    t.iter().map(|(p, b)| (p.as_str(), *b)).collect()
}

// ---------------------------------------------------------------------------
// User Story 1: an installed package's authors are its authors (FR-001 to
// FR-004, FR-010).
// ---------------------------------------------------------------------------

/// T007: an installed gemspec's authors, one each; the supplier is RubyGems.
#[test]
fn us1_an_installed_gems_authors_are_authors() {
    let s = scan(&gem_tree(), &[]);
    assert_authorship(
        &s,
        "pkg:gem/waybill-fixture-gem@1.0.0",
        Some("RubyGems"),
        &[("Waybill Fixture Author", None), ("Second Author", None)],
    );
    assert_valid_and_agreeing(&s, &["A5"], "gem");
}

/// T007: an installed `package.json`'s `author`, an object or a string, with
/// its email and without its URL; `maintainers` are not read (A2); the
/// supplier is the registry or the scope, with or without `node_modules/`.
#[test]
fn us1_an_installed_npm_packages_author_is_its_author() {
    let s = scan(&npm_tree(true), &[]);
    assert_authorship(
        &s,
        "pkg:npm/waybill-fixture-npm@1.0.0",
        Some("npmjs.com"),
        &[("Waybill Fixture Author", Some("author@example.invalid"))],
    );
    assert_authorship(
        &s,
        "pkg:npm/%40waybill-fixture/scoped@1.0.0",
        Some("@waybill-fixture"),
        &[("Scoped Author", Some("scoped@example.invalid"))],
    );
    for (i, doc) in [&s.cdx, &s.spdx2, &s.spdx3].iter().enumerate() {
        let text = doc.to_string();
        assert!(!text.contains("Registry Account"), "format {i}: an npm maintainer was read");
        assert!(!text.contains("example.invalid/author") && !text.contains("example.invalid/scoped"), "format {i}: an author URL was kept");
    }
    assert_valid_and_agreeing(&s, &["A5"], "npm");

    // FR-004 / SC-002: the same lock without `node_modules/`.
    let bare = scan(&npm_tree(false), &[]);
    for purl in ["pkg:npm/waybill-fixture-npm@1.0.0", "pkg:npm/%40waybill-fixture/scoped@1.0.0"] {
        assert_eq!(supplier(&s.cdx, purl), supplier(&bare.cdx, purl), "{purl}: supplier with and without node_modules");
        assert_eq!(authors(&bare.cdx, purl), Value::Null, "{purl}: no authors without node_modules");
    }
    let (a, b) = (without_authors(&s.cdx), without_authors(&bare.cdx));
    let (a, b) = (a.to_string().replace("/t/", "/T/"), b.to_string().replace("/t/", "/T/"));
    assert_eq!(a, b, "with and without node_modules/, the CycloneDX documents differ beyond authors");
}

/// T007: dist-info `Author` and `Author-email`, and a names-and-emails
/// `Author-email` list; `Maintainer`/`Maintainer-email` are not read (A2).
#[test]
fn us1_an_installed_python_distributions_authors_are_authors() {
    let t = pip_tree();
    let s = scan(&refs(&t), &[]);
    assert_authorship(
        &s,
        "pkg:pypi/waybill-fixture-pip@1.0.0",
        Some("PyPI"),
        &[("Waybill Fixture Author", Some("author@example.invalid"))],
    );
    assert_authorship(
        &s,
        "pkg:pypi/waybill-fixture-pip2@1.0.0",
        Some("PyPI"),
        &[("First Author", Some("first@example.invalid")), ("Second Author", Some("second@example.invalid"))],
    );
    assert_authorship(&s, "pkg:pypi/waybill-fixture-pip3@1.0.0", Some("PyPI"), &[]);
    for (i, doc) in [&s.cdx, &s.spdx2, &s.spdx3].iter().enumerate() {
        let text = doc.to_string();
        assert!(!text.contains("The Maintainer") && !text.contains("Only A Maintainer"), "format {i}: a maintainer was read");
    }
    assert_valid_and_agreeing(&s, &["A5"], "pip");
}

// ---------------------------------------------------------------------------
// User Story 2: the scanned project's own package is not credited to a
// registry (FR-005, FR-006).
// ---------------------------------------------------------------------------

const APP: (&str, Option<&str>) = ("App Author", Some("app@example.invalid"));
const APP_NO_EMAIL: (&str, Option<&str>) = ("App Author", None);

fn role(cdx: &Value, purl: &str) -> Option<String> {
    cdx_component(cdx, purl)["properties"]
        .as_array()?
        .iter()
        .find(|p| p["name"] == "waybill:component-role" || p["name"] == "waybill:demoted-from-main-module")
        .map(|p| format!("{}={}", p["name"].as_str().unwrap(), p["value"].as_str().unwrap()))
}

/// T013: npm, with a registry dependency that keeps `npmjs.com`, and a scoped
/// own package that keeps its `@scope`.
#[test]
fn us2_an_npm_projects_own_package_has_no_registry_supplier() {
    let s = scan(
        &[
            (
                "package.json",
                r#"{"name":"waybill-fixture-app","version":"1.2.0","author":"App Author <app@example.invalid>","dependencies":{"waybill-fixture-dep":"1.0.0"}}"#,
            ),
            (
                "package-lock.json",
                r#"{"name":"waybill-fixture-app","version":"1.2.0","lockfileVersion":3,"requires":true,"packages":{
"":{"name":"waybill-fixture-app","version":"1.2.0","dependencies":{"waybill-fixture-dep":"1.0.0"}},
"node_modules/waybill-fixture-dep":{"version":"1.0.0","resolved":"https://registry.npmjs.org/waybill-fixture-dep/-/waybill-fixture-dep-1.0.0.tgz","integrity":"sha512-AAAA"}}}"#,
            ),
        ],
        &[],
    );
    assert_authorship(&s, "pkg:npm/waybill-fixture-app@1.2.0", None, &[APP]);
    assert_authorship(&s, "pkg:npm/waybill-fixture-dep@1.0.0", Some("npmjs.com"), &[]);
    assert_valid_and_agreeing(&s, &["A5"], "npm own package");

    let scoped = scan(
        &[
            ("package.json", r#"{"name":"@waybill-fixture/app","version":"1.2.0","author":{"name":"App Author","email":"app@example.invalid"}}"#),
            (
                "package-lock.json",
                r#"{"name":"@waybill-fixture/app","version":"1.2.0","lockfileVersion":3,"requires":true,"packages":{"":{"name":"@waybill-fixture/app","version":"1.2.0"}}}"#,
            ),
        ],
        &[],
    );
    assert_authorship(&scoped, "pkg:npm/%40waybill-fixture/app@1.2.0", Some("@waybill-fixture"), &[APP]);
}

/// T013: pypi, from `[project].authors` and from `[tool.poetry].authors`;
/// `[project].maintainers` is not read (A2).
#[test]
fn us2_a_python_projects_own_package_has_no_registry_supplier() {
    let s = scan(
        &[(
            "pyproject.toml",
            "[project]\nname = \"waybill-fixture-app\"\nversion = \"1.2.0\"\nauthors = [{name = \"App Author\", email = \"app@example.invalid\"}]\nmaintainers = [{name = \"Only A Maintainer\", email = \"m@example.invalid\"}]\ndependencies = []\n",
        )],
        &[],
    );
    assert_authorship(&s, "pkg:pypi/waybill-fixture-app@1.2.0", None, &[APP]);
    assert!(!s.cdx.to_string().contains("Only A Maintainer"), "a pyproject maintainer was read");
    assert_valid_and_agreeing(&s, &["A5"], "pypi own package");

    let poetry = scan(
        &[(
            "pyproject.toml",
            "[tool.poetry]\nname = \"waybill-fixture-poetry\"\nversion = \"1.2.0\"\nauthors = [\"App Author <app@example.invalid>\"]\n\n[tool.poetry.dependencies]\npython = \"^3.11\"\n",
        )],
        &[],
    );
    assert_authorship(&poetry, "pkg:pypi/waybill-fixture-poetry@1.2.0", None, &[APP]);
}

/// T013: gem (`s.email` is not paired with an author, research R2), nuget
/// (MSBuild `Authors`) and cargo (unchanged supplier, new authors).
#[test]
fn us2_gem_nuget_and_cargo_own_packages() {
    let gem = scan(
        &[(
            "waybill-fixture-app.gemspec",
            "Gem::Specification.new do |s|\n  s.name = \"waybill-fixture-app\"\n  s.version = \"1.2.0\"\n  s.authors = [\"App Author\"]\n  s.email = [\"app@example.invalid\"]\nend\n",
        )],
        &[],
    );
    assert_authorship(&gem, "pkg:gem/waybill-fixture-app@1.2.0", None, &[APP_NO_EMAIL]);

    let nuget = scan(
        &[(
            "WaybillFixture.App.csproj",
            "<Project Sdk=\"Microsoft.NET.Sdk\">\n  <PropertyGroup>\n    <TargetFramework>net8.0</TargetFramework>\n    <PackageId>WaybillFixture.App</PackageId>\n    <Version>1.2.0</Version>\n    <Authors>App Author;Second Author</Authors>\n    <Company>Waybill Fixture Co</Company>\n  </PropertyGroup>\n</Project>\n",
        )],
        &[],
    );
    assert_authorship(&nuget, "pkg:nuget/WaybillFixture.App@1.2.0", None, &[APP_NO_EMAIL, ("Second Author", None)]);
    assert!(!nuget.cdx.to_string().contains("Waybill Fixture Co"), "csproj <Company> was read");

    let cargo = scan(
        &[
            ("Cargo.toml", "[package]\nname = \"waybill-fixture-app\"\nversion = \"1.2.0\"\nauthors = [\"App Author <app@example.invalid>\"]\nedition = \"2021\"\n"),
            ("src/main.rs", "fn main() {}\n"),
            ("Cargo.lock", "version = 4\n\n[[package]]\nname = \"waybill-fixture-app\"\nversion = \"1.2.0\"\n"),
        ],
        &[],
    );
    assert_authorship(&cargo, "pkg:cargo/waybill-fixture-app@1.2.0", None, &[APP]);
    for (s, what) in [(&gem, "gem"), (&nuget, "nuget"), (&cargo, "cargo")] {
        assert_valid_and_agreeing(s, &["A5"], what);
    }
}

/// T013: workspace members are own packages (research R3, analyze U2): an npm
/// member, and a cargo member whose `authors.workspace = true` inherits.
#[test]
fn us2_workspace_members_are_own_packages() {
    let npm = scan(
        &[
            ("package.json", r#"{"name":"waybill-fixture-root","version":"1.0.0","private":true,"workspaces":["packages/*"]}"#),
            ("packages/member/package.json", r#"{"name":"waybill-fixture-member","version":"1.2.0","author":"App Author <app@example.invalid>"}"#),
            (
                "package-lock.json",
                r#"{"name":"waybill-fixture-root","version":"1.0.0","lockfileVersion":3,"requires":true,"packages":{
"":{"name":"waybill-fixture-root","version":"1.0.0","workspaces":["packages/*"]},
"packages/member":{"name":"waybill-fixture-member","version":"1.2.0"},
"node_modules/waybill-fixture-member":{"resolved":"packages/member","link":true}}}"#,
            ),
        ],
        &[],
    );
    let member = "pkg:npm/waybill-fixture-member@1.2.0";
    assert_eq!(role(&npm.cdx, member).as_deref(), Some("waybill:component-role=main-module"), "the npm member's role");
    assert_authorship(&npm, member, None, &[APP]);

    let cargo = scan(
        &[
            (
                "Cargo.toml",
                "[workspace]\nmembers = [\"member\"]\n\n[workspace.package]\nversion = \"1.2.0\"\nauthors = [\"App Author <app@example.invalid>\"]\n",
            ),
            ("member/Cargo.toml", "[package]\nname = \"waybill-fixture-member\"\nversion.workspace = true\nauthors.workspace = true\nedition = \"2021\"\n"),
            ("member/src/lib.rs", ""),
            ("Cargo.lock", "version = 4\n\n[[package]]\nname = \"waybill-fixture-member\"\nversion = \"1.2.0\"\n"),
        ],
        &[],
    );
    let member = "pkg:cargo/waybill-fixture-member@1.2.0";
    assert!(role(&cargo.cdx, member).is_some_and(|r| r.contains("main-module")), "the cargo member's role: {:?}", role(&cargo.cdx, member));
    assert_authorship(&cargo, member, None, &[APP]);
}

/// T013: a demoted main module still has no registry supplier. The corpus
/// harness names its subject with `--root-name` (`corpus_harness_195/
/// harness.rs`), which demotes each main module (`root_selector.rs`); the 6
/// corpus own packages with a registry supplier are demoted this way.
#[test]
fn us2_a_demoted_main_module_has_no_registry_supplier() {
    let s = scan(
        &[(
            "pyproject.toml",
            "[project]\nname = \"waybill-fixture-app\"\nversion = \"1.2.0\"\nauthors = [{name = \"App Author\", email = \"app@example.invalid\"}]\ndependencies = []\n",
        )],
        &["--root-name", "waybill-fixture-subject", "--root-version", "1.0.0"],
    );
    let purl = "pkg:pypi/waybill-fixture-app@1.2.0";
    assert_eq!(role(&s.cdx, purl).as_deref(), Some("waybill:demoted-from-main-module=true"), "the package is demoted");
    assert_authorship(&s, purl, None, &[APP]);
}

// ---------------------------------------------------------------------------
// User Story 3: creators carry their email in the format's own field (FR-007,
// FR-008).
// ---------------------------------------------------------------------------

const PERSON_ANGLE: &str = "Person: Waybill Fixture Creator <creator@example.invalid>";
const PERSON_PAREN: &str = "Person: Paren Creator (paren@example.invalid)";
const ORG_URL: &str = "Organization: Waybill Fixture Org (https://example.invalid)";
const ORG_EMAIL: &str = "Organization: Second Org <ops@example.invalid>";
const PLAIN: &str = "Person: Plain Name";

fn tiny_tree() -> Vec<(&'static str, &'static str)> {
    vec![("package.json", r#"{"name":"waybill-fixture-app","version":"1.2.0"}"#), (
        "package-lock.json",
        r#"{"name":"waybill-fixture-app","version":"1.2.0","lockfileVersion":3,"requires":true,"packages":{"":{"name":"waybill-fixture-app","version":"1.2.0"}}}"#,
    )]
}

/// SPDX 3: the agents `CreationInfo.createdBy` names, as `(iri, Type:name
/// <email>, urls)`.
fn spdx3_creators(doc: &Value) -> Vec<(String, String, Vec<String>)> {
    let graph = doc["@graph"].as_array().unwrap();
    let created_by: Vec<&str> = graph
        .iter()
        .filter(|e| e["type"] == "CreationInfo")
        .flat_map(|e| e["createdBy"].as_array().into_iter().flatten().filter_map(Value::as_str))
        .collect();
    created_by
        .iter()
        .map(|iri| {
            let e = graph.iter().find(|e| e["spdxId"] == *iri).unwrap();
            let urls = e["externalIdentifier"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|x| x["externalIdentifierType"] == "urlScheme")
                .map(|x| x["identifier"].as_str().unwrap().to_string())
                .collect();
            (iri.to_string(), spdx3_agent(doc, iri), urls)
        })
        .collect()
}

fn assert_creators(s: &Scan, what: &str) {
    // CycloneDX: people in `metadata.authors[]`, the first organisation in
    // `metadata.manufacturer`, the next in a `creator` annotation.
    let authors = s.cdx["metadata"]["authors"].as_array().unwrap();
    for want in [
        json!({"name": "Waybill Fixture Creator", "email": "creator@example.invalid"}),
        json!({"name": "Paren Creator", "email": "paren@example.invalid"}),
        json!({"name": "Plain Name"}),
    ] {
        assert!(authors.contains(&want), "{what}: CycloneDX metadata.authors lacks {want}: {authors:?}");
    }
    assert_eq!(
        s.cdx["metadata"]["manufacturer"],
        json!({"name": "Waybill Fixture Org", "url": ["https://example.invalid"]}),
        "{what}: CycloneDX manufacturer"
    );
    let annotators: Vec<&Value> = s.cdx["annotations"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|a| a["text"] == "creator")
        .map(|a| &a["annotator"]["organization"])
        .collect();
    assert_eq!(
        annotators,
        [&json!({"name": "Second Org", "contact": [{"email": "ops@example.invalid"}]})],
        "{what}: CycloneDX second organisation"
    );
    // SPDX 2.3: `Type: name (email)`; a URL has no slot.
    let creators: Vec<&str> = s.spdx2["creationInfo"]["creators"].as_array().unwrap().iter().filter_map(Value::as_str).collect();
    for want in [
        "Person: Waybill Fixture Creator (creator@example.invalid)",
        "Person: Paren Creator (paren@example.invalid)",
        "Organization: Waybill Fixture Org",
        "Organization: Second Org (ops@example.invalid)",
        "Person: Plain Name",
    ] {
        assert!(creators.contains(&want), "{what}: SPDX 2.3 creators lack {want:?}: {creators:?}");
    }
    // SPDX 3: names without contact, contact in `externalIdentifier`, IRIs as
    // the base binary wrote them (they are computed from the string as
    // written; the base's IRI for PERSON_ANGLE, from the probe, ends so).
    let agents = spdx3_creators(&s.spdx3);
    let find = |shown: &str| agents.iter().find(|(_, a, _)| a == shown).unwrap_or_else(|| panic!("{what}: no SPDX 3 creator {shown}: {agents:?}"));
    let (iri, _, _) = find("Person:Waybill Fixture Creator <creator@example.invalid>");
    assert!(iri.ends_with("/person/Waybill-Fixture-Creator--creator-example.invalid--NGOH6JD5Q6A4NSV4"), "{what}: the IRI changed: {iri}");
    find("Person:Paren Creator <paren@example.invalid>");
    find("Person:Plain Name");
    find("Organization:Second Org <ops@example.invalid>");
    let (_, _, urls) = find("Organization:Waybill Fixture Org");
    assert_eq!(urls, &["https://example.invalid".to_string()], "{what}: SPDX 3 organisation URL");
    assert_valid_and_agreeing(s, &["G5"], what);
}

/// T021: creators by flag.
#[test]
fn us3_creators_by_flag_carry_their_contact_natively() {
    let mut args = Vec::new();
    for c in [PERSON_ANGLE, PERSON_PAREN, ORG_URL, ORG_EMAIL, PLAIN] {
        args.extend(["--creator", c]);
    }
    let s = scan(&tiny_tree(), &args);
    assert_creators(&s, "flags");
}

/// T021: the same creators through `--metadata-file`.
#[test]
fn us3_creators_by_metadata_file_carry_their_contact_natively() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("metadata.json");
    std::fs::write(&file, json!({"creators": [PERSON_ANGLE, PERSON_PAREN, ORG_URL, ORG_EMAIL, PLAIN]}).to_string()).unwrap();
    let s = scan(&tiny_tree(), &["--metadata-file", file.to_str().unwrap()]);
    assert_creators(&s, "metadata file");
}

/// T021: an annotator is written as before (out of scope).
#[test]
fn us3_an_annotator_is_unchanged() {
    let s = scan(&tiny_tree(), &["--annotator", "Person: A <a@example.invalid>", "--annotation-comment", "reviewed"]);
    let cdx: Vec<&Value> = s.cdx["annotations"].as_array().into_iter().flatten().filter(|a| a["text"] == "reviewed").collect();
    assert_eq!(cdx.len(), 1);
    assert_eq!(cdx[0]["annotator"], json!({"individual": {"name": "A <a@example.invalid>"}}), "CycloneDX annotator");
    let spdx: Vec<&Value> = s.spdx2["annotations"].as_array().into_iter().flatten().filter(|a| a["comment"] == "reviewed").collect();
    assert_eq!(spdx.len(), 1);
    assert_eq!(spdx[0]["annotator"], "Person: A <a@example.invalid>", "SPDX 2.3 annotator");
}
