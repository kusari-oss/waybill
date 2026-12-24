//! Spec 1970 (#2008): a cached `.gem` or `.crate` is the package it holds.
//!
//! Before this spec the archive descent opened both (they are tar files) and
//! scanned their contents as a project: a cached gem's own gemspec became a
//! versionless main module that could be the document's root, and a cached
//! crate's own `Cargo.lock` added its development dependencies. Every archive
//! here is a synthetic `waybill-fixture-*` package in the measured layouts
//! (`specs/1970-package-archives/measurements/measurements.md`).

#![cfg(test)]
#![allow(clippy::unwrap_used)]

use crate::common;

use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command;

use common::archives::{file, gzip, tar, Member};
use serde_json::Value;
use sha2::{Digest, Sha256, Sha512};

const ROOT: &str = "waybill-fixture-root";

// ---------------------------------------------------------------- builders

/// A gem in RubyGems' layout: a plain tar of `metadata.gz`, `data.tar.gz`
/// and `checksums.yaml.gz`. `data` is `data.tar.gz`'s members.
fn gem(name: &str, version: &str, platform: &str, licenses: &[&str], data: &[Member]) -> Vec<u8> {
    let licenses: String = licenses.iter().map(|l| format!("- {l}\n")).collect();
    let metadata = format!(
        "--- !ruby/object:Gem::Specification\nname: {name}\nversion: !ruby/object:Gem::Version\n  version: {version}\nplatform: {platform}\nauthors:\n- Waybill Fixture\ndependencies:\n- !ruby/object:Gem::Dependency\n  name: waybill-fixture-runtime-dep\n  requirement: !ruby/object:Gem::Requirement\n    requirements:\n    - - \">=\"\n      - !ruby/object:Gem::Version\n        version: 1.0.0\n  type: :runtime\n  prerelease: false\nlicenses:\n{licenses}"
    );
    gem_with_metadata(Some(&gzip(metadata.as_bytes())), data)
}

/// A gem whose `metadata.gz` member is `metadata` as given (`None`: absent).
fn gem_with_metadata(metadata: Option<&[u8]>, data: &[Member]) -> Vec<u8> {
    let mut members = Vec::new();
    if let Some(m) = metadata {
        members.push(file("metadata.gz", m));
    }
    members.push(file("data.tar.gz", &gzip(&tar(data))));
    members.push(file("checksums.yaml.gz", &gzip(b"---\nSHA256: {}\n")));
    tar(&members)
}

/// The contents a gem's `data.tar.gz` usually has: its gemspec, whose version
/// is a Ruby constant the gem reader cannot evaluate, and a `Gemfile`.
fn gem_data(name: &str) -> Vec<Member> {
    vec![
        file(
            &format!("{name}.gemspec"),
            format!("Gem::Specification.new do |s|\n  s.name = \"{name}\"\n  s.version = WaybillFixture::VERSION\nend\n").as_bytes(),
        ),
        file("Gemfile", b"source \"https://rubygems.org\"\ngemspec\ngem \"waybill-fixture-dev-tool\"\n"),
        file("lib/x.rb", b"puts 1\n"),
    ]
}

/// The gemspec RubyGems writes to `specifications/` when it installs a gem.
fn installed_gemspec(name: &str, version: &str, platform: Option<&str>) -> Vec<u8> {
    let platform = platform.map(|p| format!("  s.platform = \"{p}\".freeze\n")).unwrap_or_default();
    format!(
        "# -*- encoding: utf-8 -*-\n# stub: {name} {version} ruby lib\n\nGem::Specification.new do |s|\n  s.name = \"{name}\".freeze\n  s.version = \"{version}\".freeze\n{platform}\n  s.require_paths = [\"lib\".freeze]\n  s.authors = [\"Waybill Fixture\".freeze]\n  s.summary = \"A fixture.\".freeze\nend\n"
    )
    .into_bytes()
}

/// A crate in Cargo's layout: a gzip tar of `<name>-<version>/`, with the
/// normalized `Cargo.toml`, `Cargo.toml.orig` and the crate's own lockfile,
/// which names `lock` (its development dependencies).
fn krate(name: &str, version: &str, license: &str, lock: &[(&str, &str)]) -> Vec<u8> {
    let top = format!("{name}-{version}");
    let manifest = format!(
        "[package]\nedition = \"2021\"\nname = \"{name}\"\nversion = \"{version}\"\nauthors = [\"Waybill Fixture\"]\nlicense = \"{license}\"\n\n[dev-dependencies.waybill-fixture-dev-a]\nversion = \"1\"\n"
    );
    let mut lockfile = String::from("version = 3\n");
    for (n, v) in [(name, version)].iter().chain(lock) {
        lockfile.push_str(&format!("\n[[package]]\nname = \"{n}\"\nversion = \"{v}\"\n"));
    }
    gzip(&tar(&[
        file(&format!("{top}/Cargo.lock"), lockfile.as_bytes()),
        file(&format!("{top}/Cargo.toml"), manifest.as_bytes()),
        file(&format!("{top}/Cargo.toml.orig"), b"[package]\n"),
        file(&format!("{top}/src/lib.rs"), b"pub fn f() {}\n"),
    ]))
}

const DEV_LOCK: &[(&str, &str)] =
    &[("waybill-fixture-dev-a", "1.0.0"), ("waybill-fixture-dev-b", "2.0.0"), ("waybill-fixture-dev-c", "3.0.0")];

// ---------------------------------------------------------------- scanning

struct Scan {
    cdx: Value,
    spdx23: Value,
    spdx3: Value,
}

fn write_tree(root: &Path, files: &[(&str, Vec<u8>)]) {
    for (rel, bytes) in files {
        let p = root.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, bytes).unwrap();
    }
}

/// Scan `path` in three formats, with `args` added.
fn scan_path(path: &Path, args: &[&str]) -> Scan {
    let out = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let o = Command::new(env!("CARGO_BIN_EXE_waybill"))
        .env("HOME", home.path())
        .env("WAYBILL_FIXED_TIMESTAMP", "2026-01-01T00:00:00Z")
        .env_remove("WAYBILL_CYCLONEDX_VERSION")
        .args(["--offline", "sbom", "scan", "--path"])
        .arg(path)
        .args(["--format", "cyclonedx-json,spdx-2.3-json,spdx-3-json"])
        .args(args)
        .current_dir(out.path())
        .output()
        .unwrap();
    assert!(o.status.success(), "scan failed: {}", String::from_utf8_lossy(&o.stderr));
    let read = |n: &str| -> Value { serde_json::from_slice(&std::fs::read(out.path().join(n)).unwrap()).unwrap() };
    let s = Scan { cdx: read("waybill.cdx.json"), spdx23: read("waybill.spdx.json"), spdx3: read("waybill.spdx3.json") };
    let errors = common::cdx_schema::cdx_validation_errors(&s.cdx);
    assert!(errors.is_empty(), "CycloneDX document invalid: {errors:?}");
    s
}

fn scan(files: &[(&str, Vec<u8>)]) -> Scan {
    scan_with(files, &[])
}

fn scan_with(files: &[(&str, Vec<u8>)], args: &[&str]) -> Scan {
    let dir = tempfile::tempdir().unwrap();
    write_tree(&dir.path().join(ROOT), files);
    scan_path(&dir.path().join(ROOT), args)
}

// ---------------------------------------------------------------- reading a document

/// Every CycloneDX component, `metadata.component` and nested ones included.
fn components(cdx: &Value) -> Vec<&Value> {
    let mut out = Vec::new();
    let mut stack: Vec<&Value> = Vec::new();
    if cdx.pointer("/metadata/component/bom-ref").is_some() {
        stack.push(&cdx["metadata"]["component"]);
    }
    stack.extend(cdx["components"].as_array().into_iter().flatten());
    while let Some(c) = stack.pop() {
        out.push(c);
        stack.extend(c["components"].as_array().into_iter().flatten());
    }
    out
}

fn purls(s: &Scan) -> BTreeSet<String> {
    components(&s.cdx).into_iter().filter_map(|c| c["purl"].as_str().map(str::to_string)).collect()
}

fn named<'a>(s: &'a Scan, purl: &str) -> Vec<&'a Value> {
    components(&s.cdx).into_iter().filter(|c| c["purl"] == purl).collect()
}

fn one<'a>(s: &'a Scan, purl: &str) -> &'a Value {
    let found = named(s, purl);
    assert_eq!(found.len(), 1, "exactly one {purl}; the document has {:?}", purls(s));
    found[0]
}

fn prop<'a>(c: &'a Value, name: &str) -> Option<&'a str> {
    c["properties"].as_array()?.iter().find(|p| p["name"] == name)?["value"].as_str()
}

fn source_files(c: &Value) -> Vec<String> {
    prop(c, "waybill:source-files").map(|v| serde_json::from_str(v).unwrap()).unwrap_or_default()
}

fn occurrences(c: &Value) -> Vec<String> {
    c.pointer("/evidence/occurrences")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|o| o["location"].as_str().map(str::to_string))
        .collect()
}

fn hashes(c: &Value) -> Vec<(String, String)> {
    c["hashes"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|h| (h["alg"].as_str().unwrap().to_string(), h["content"].as_str().unwrap().to_string()))
        .collect()
}

fn licences(c: &Value) -> Vec<String> {
    c["licenses"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|l| l.pointer("/license/id").or_else(|| l.get("expression")).and_then(Value::as_str))
        .map(str::to_string)
        .collect()
}

fn digests(bytes: &[u8]) -> Vec<(String, String)> {
    vec![
        ("SHA-256".into(), format!("{:x}", Sha256::digest(bytes))),
        ("SHA-512".into(), format!("{:x}", Sha512::digest(bytes))),
    ]
}

/// Every component, of any kind (file-tier ones included), that mentions
/// `file_name` anywhere other than in a nested component.
fn archive_mentions<'a>(s: &'a Scan, file_name: &str) -> Vec<&'a Value> {
    components(&s.cdx)
        .into_iter()
        .filter(|c| {
            let mut own = (*c).clone();
            if let Some(o) = own.as_object_mut() {
                o.remove("components");
            }
            own.to_string().contains(file_name)
        })
        .collect()
}

fn root_targets(s: &Scan) -> Vec<String> {
    let root = s.cdx["metadata"]["component"]["bom-ref"].as_str().unwrap().to_string();
    s.cdx["dependencies"]
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["ref"] == root.as_str())
        .and_then(|d| d["dependsOn"].as_array())
        .map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect())
        .unwrap_or_default()
}

fn depends_on(s: &Scan, bom_ref: &str) -> Vec<String> {
    s.cdx["dependencies"]
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["ref"] == bom_ref)
        .and_then(|d| d["dependsOn"].as_array())
        .map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect())
        .unwrap_or_default()
}

fn main_modules(s: &Scan) -> Vec<String> {
    components(&s.cdx)
        .into_iter()
        .filter(|c| prop(c, "waybill:component-role") == Some("main-module"))
        .filter_map(|c| c["purl"].as_str().map(str::to_string))
        .collect()
}

/// Whether anything inside an opened archive named `file_name` was scanned.
fn opened(s: &Scan, file_name: &str) -> bool {
    let inside = format!("{file_name}!");
    components(&s.cdx).into_iter().any(|c| source_files(c).iter().any(|f| f.contains(&inside)))
}

/// The package purls of the three formats agree.
fn assert_formats_agree(s: &Scan) {
    let cdx: BTreeSet<String> = purls(s).into_iter().filter(|p| p.starts_with("pkg:gem/") || p.starts_with("pkg:cargo/")).collect();
    let s23: BTreeSet<String> = s.spdx23["packages"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|p| p["externalRefs"].as_array().into_iter().flatten())
        .filter(|r| r["referenceType"] == "purl")
        .filter_map(|r| r["referenceLocator"].as_str().map(str::to_string))
        .filter(|p| cdx_ecosystem(p))
        .collect();
    let s3: BTreeSet<String> = s.spdx3["@graph"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|e| e["software_packageUrl"].as_str().map(str::to_string))
        .filter(|p| cdx_ecosystem(p))
        .collect();
    assert_eq!(cdx, s23, "CycloneDX and SPDX 2.3 packages");
    assert_eq!(cdx, s3, "CycloneDX and SPDX 3 packages");
}

fn cdx_ecosystem(p: &str) -> bool {
    p.starts_with("pkg:gem/") || p.starts_with("pkg:cargo/")
}

const SPEC: &str = "lib/ruby/gems/3.4.0/specifications";
const CACHE: &str = "lib/ruby/gems/3.4.0/cache";
const GEM: &str = "pkg:gem/waybill-fixture-gem@1.2.3";

fn fixture_gem() -> Vec<u8> {
    gem("waybill-fixture-gem", "1.2.3", "ruby", &["MIT", "Ruby"], &gem_data("waybill-fixture-gem"))
}

// ---------------------------------------------------------------- US1

/// US1: a cached gem and its installed specification are one component, at
/// the installed version, listing both files, with the archive's hashes and
/// declared licences; nothing inside the archive is reported.
#[test]
fn s1970_us1_a_cached_gem_merges_with_its_installed_copy() {
    let archive = fixture_gem();
    let spec = (format!("{SPEC}/waybill-fixture-gem-1.2.3.gemspec"), installed_gemspec("waybill-fixture-gem", "1.2.3", None));
    let cached = (format!("{CACHE}/waybill-fixture-gem-1.2.3.gem"), archive.clone());
    let s = scan(&[(&spec.0, spec.1.clone()), (&cached.0, cached.1)]);
    let installed_only = scan(&[(&spec.0, spec.1)]);

    let c = one(&s, GEM);
    let before = one(&installed_only, GEM);
    assert_eq!(c["supplier"], before["supplier"], "the installed copy's supplier is kept");
    assert_eq!(prop(c, "waybill:source-type"), prop(before, "waybill:source-type"));
    assert_eq!(prop(c, "waybill:sbom-tier"), prop(before, "waybill:sbom-tier"));
    let files = source_files(c);
    assert!(files.iter().any(|f| f.ends_with("specifications/waybill-fixture-gem-1.2.3.gemspec")), "{files:?}");
    assert!(files.iter().any(|f| f.ends_with("cache/waybill-fixture-gem-1.2.3.gem")), "{files:?}");
    let occ = occurrences(c);
    assert!(occ.iter().any(|f| f.ends_with("cache/waybill-fixture-gem-1.2.3.gem")), "{occ:?}");
    assert_eq!(hashes(c), digests(&archive));
    assert_eq!(licences(c), ["MIT", "Ruby"]);

    assert!(named(&s, "pkg:gem/waybill-fixture-gem@0.0.0-unknown").is_empty(), "{:?}", purls(&s));
    assert!(main_modules(&s).is_empty(), "no main module: {:?}", main_modules(&s));
    assert!(!purls(&s).iter().any(|p| p.contains(".gem?file-sha256=") || p.contains("data.tar.gz")), "{:?}", purls(&s));
    assert!(!opened(&s, "waybill-fixture-gem-1.2.3.gem"), "the archive was opened");
    let mentions: Vec<&str> = archive_mentions(&s, "waybill-fixture-gem-1.2.3.gem").iter().filter_map(|c| c["purl"].as_str()).collect();
    assert_eq!(mentions, [GEM], "only the package names the archive (Strict Boundary 5)");
    assert!(!s.cdx["metadata"]["component"]["purl"].as_str().unwrap_or("").starts_with("pkg:gem/"), "the root is not a gem");
    assert_formats_agree(&s);
}

/// US1: a cached gem with no installed copy is its package, not a main
/// module; with no project, the placeholder root reaches it (T003).
#[test]
fn s1970_us1_a_lone_gem() {
    let archive = fixture_gem();
    let s = scan(&[(&format!("{CACHE}/waybill-fixture-gem-1.2.3.gem"), archive.clone())]);
    let c = one(&s, GEM);
    assert!(main_modules(&s).is_empty(), "{:?}", main_modules(&s));
    assert_eq!(prop(c, "waybill:evidence-kind"), Some("gem-file"));
    assert_eq!(prop(c, "waybill:sbom-tier"), Some("analyzed"));
    assert_eq!(licences(c), ["MIT", "Ruby"]);
    assert_eq!(hashes(c), digests(&archive));
    assert!(depends_on(&s, GEM).is_empty(), "no edges from the archive's metadata");
    assert!(root_targets(&s).contains(&GEM.to_string()), "the placeholder root reaches it: {:?}", root_targets(&s));
    assert_eq!(prop(c, "waybill:orphan-reason"), None);
    let mentions: Vec<&str> = archive_mentions(&s, "waybill-fixture-gem-1.2.3.gem").iter().filter_map(|c| c["purl"].as_str()).collect();
    assert_eq!(mentions, [GEM]);
    assert_formats_agree(&s);
}

/// US1, research R8: beside a project root that does not reach it, a cached
/// gem is an orphan, and the reason says it is an archive nothing reaches.
#[test]
fn s1970_us1_an_unreferenced_cached_gem_beside_a_project() {
    let gemfile = b"source \"https://rubygems.org\"\ngem \"waybill-fixture-dep\"\n".to_vec();
    let lock = b"GEM\n  remote: https://rubygems.org/\n  specs:\n    waybill-fixture-dep (2.0.0)\n\nPLATFORMS\n  ruby\n\nDEPENDENCIES\n  waybill-fixture-dep\n\nBUNDLED WITH\n   2.5.0\n".to_vec();
    let s = scan(&[
        ("Gemfile", gemfile),
        ("Gemfile.lock", lock),
        ("vendor/cache/waybill-fixture-gem-1.2.3.gem", fixture_gem()),
    ]);
    let c = one(&s, GEM);
    assert!(!root_targets(&s).contains(&GEM.to_string()), "{:?}", root_targets(&s));
    assert_eq!(prop(c, "waybill:orphan-reason"), Some("unowned-archive"));
}

/// FR-005: no edge comes from an archive's declared dependencies, even when
/// the package it names is in the document. The fixture gem's metadata
/// names `waybill-fixture-runtime-dep` as a runtime dependency; a cached
/// copy of that gem sits beside it.
#[test]
fn s1970_no_edges_from_archive_metadata() {
    let dep = gem("waybill-fixture-runtime-dep", "1.0.0", "ruby", &["MIT"], &gem_data("waybill-fixture-runtime-dep"));
    let s = scan(&[
        (&format!("{CACHE}/waybill-fixture-gem-1.2.3.gem"), fixture_gem()),
        (&format!("{CACHE}/waybill-fixture-runtime-dep-1.0.0.gem"), dep),
    ]);
    one(&s, "pkg:gem/waybill-fixture-runtime-dep@1.0.0");
    assert!(depends_on(&s, GEM).is_empty(), "{:?}", depends_on(&s, GEM));
}

/// Edge case: a platform gem is the same package as its installed copy.
#[test]
fn s1970_us1_a_platform_gem_is_the_same_package() {
    let archive = gem("waybill-fixture-gem", "1.2.3", "x86_64-linux", &["MIT"], &gem_data("waybill-fixture-gem"));
    let s = scan(&[
        (&format!("{SPEC}/waybill-fixture-gem-1.2.3-x86_64-linux.gemspec"), installed_gemspec("waybill-fixture-gem", "1.2.3", Some("x86_64-linux"))),
        (&format!("{CACHE}/waybill-fixture-gem-1.2.3-x86_64-linux.gem"), archive),
    ]);
    let c = one(&s, GEM);
    assert!(source_files(c).iter().any(|f| f.ends_with(".gem")), "{:?}", source_files(c));
    assert!(!purls(&s).iter().any(|p| p.starts_with("pkg:gem/") && p.contains('?')), "{:?}", purls(&s));
}

/// Edge case: the archive's metadata decides, not its file name.
#[test]
fn s1970_us1_the_metadata_decides() {
    let s = scan(&[(&format!("{CACHE}/waybill-fixture-other-9.9.9.gem"), fixture_gem())]);
    one(&s, GEM);
    assert!(!purls(&s).iter().any(|p| p.contains("waybill-fixture-other")), "{:?}", purls(&s));
}

/// Edge case: one gem cached by two Ruby versions is one component.
#[test]
fn s1970_us1_two_caches_one_component() {
    let archive = fixture_gem();
    let s = scan(&[
        ("lib/ruby/gems/3.3.0/cache/waybill-fixture-gem-1.2.3.gem", archive.clone()),
        ("lib/ruby/gems/3.4.0/cache/waybill-fixture-gem-1.2.3.gem", archive),
    ]);
    let files = source_files(one(&s, GEM));
    for v in ["3.3.0", "3.4.0"] {
        assert!(files.iter().any(|f| f.contains(&format!("gems/{v}/cache/"))), "{v}: {files:?}");
    }
}

/// FR-006: a `.gem` whose metadata cannot be read is opened as before: its
/// own `file` component, and its contents scanned (the inner gemspec, whose
/// version here is a literal, is a main module as on main).
#[test]
fn s1970_unreadable_gems_are_opened_as_today() {
    let data = vec![
        file("waybill-fixture-inner.gemspec", b"Gem::Specification.new do |s|\n  s.name = \"waybill-fixture-inner\"\n  s.version = \"4.5.6\"\nend\n"),
        file("lib/x.rb", b"puts 1\n"),
    ];
    let not_yaml = gzip(b"name: [unclosed\n");
    let no_version = gzip(b"--- !ruby/object:Gem::Specification\nname: waybill-fixture-gem\n");
    let empty: &[u8] = b"";
    for (label, metadata) in [
        ("no-metadata", None),
        ("empty", Some(empty)),
        ("not-yaml", Some(&not_yaml[..])),
        ("no-version", Some(&no_version[..])),
    ] {
        let name = format!("waybill-fixture-{label}-1.0.0.gem");
        let s = scan(&[(&format!("{CACHE}/{name}"), gem_with_metadata(metadata, &data))]);
        assert!(purls(&s).iter().any(|p| p.starts_with(&format!("pkg:generic/{name}?file-sha256="))), "{label}: {:?}", purls(&s));
        assert!(opened(&s, &name), "{label}: not opened");
        assert!(named(&s, "pkg:gem/waybill-fixture-inner@4.5.6").len() == 1, "{label}: {:?}", purls(&s));
    }
}

/// Edge case: a file named `.gem` that is not a tar is no archive, and no
/// package.
#[test]
fn s1970_a_gem_that_is_not_a_tar_is_not_a_package() {
    let s = scan(&[(&format!("{CACHE}/waybill-fixture-text-1.0.0.gem"), b"this is not a gem\n".to_vec())]);
    assert!(!purls(&s).iter().any(|p| p.starts_with("pkg:gem/")), "{:?}", purls(&s));
    assert!(!opened(&s, "waybill-fixture-text-1.0.0.gem"));
}

// ---------------------------------------------------------------- US2

const CRATE: &str = "waybill-fixture-crate";

/// US2: three cached crates are three cargo components, and nothing from
/// their own lockfiles.
#[test]
fn s1970_us2_three_crates_are_three_components() {
    let versions = ["1.0.0", "1.0.1", "1.1.0"];
    let archives: Vec<(String, Vec<u8>)> = versions
        .iter()
        .map(|v| (format!("cache/{CRATE}-{v}.crate"), krate(CRATE, v, "MIT OR Apache-2.0", DEV_LOCK)))
        .collect();
    let files: Vec<(&str, Vec<u8>)> = archives.iter().map(|(p, b)| (p.as_str(), b.clone())).collect();
    let s = scan(&files);
    let cargo: BTreeSet<String> = purls(&s).into_iter().filter(|p| p.starts_with("pkg:cargo/")).collect();
    let expected: BTreeSet<String> = versions.iter().map(|v| format!("pkg:cargo/{CRATE}@{v}")).collect();
    assert_eq!(cargo, expected, "the crates and nothing from their lockfiles");
    assert!(main_modules(&s).is_empty(), "{:?}", main_modules(&s));
    for ((path, bytes), v) in archives.iter().zip(versions) {
        let purl = format!("pkg:cargo/{CRATE}@{v}");
        let c = one(&s, &purl);
        assert_eq!(prop(c, "waybill:evidence-kind"), Some("crate-file"));
        assert_eq!(hashes(c), digests(bytes));
        assert_eq!(licences(c), ["MIT OR Apache-2.0"]);
        assert!(root_targets(&s).contains(&purl), "{:?}", root_targets(&s));
        assert_eq!(prop(c, "waybill:orphan-reason"), None);
        let file_name = Path::new(path).file_name().unwrap().to_str().unwrap();
        let mentions: Vec<&str> = archive_mentions(&s, file_name).iter().filter_map(|c| c["purl"].as_str()).collect();
        assert_eq!(mentions, [purl.as_str()]);
    }
    assert_formats_agree(&s);
}

/// US2: a crate the project locks keeps the project's fields; the cache adds
/// only its path, its SHA-512 and its licence.
#[test]
fn s1970_us2_a_locked_crate_keeps_its_fields() {
    let archive = krate(CRATE, "1.0.1", "MIT OR Apache-2.0", DEV_LOCK);
    let checksum = format!("{:x}", Sha256::digest(&archive));
    let manifest = format!("[package]\nname = \"waybill-fixture-app\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[dependencies]\n{CRATE} = \"1.0\"\n");
    let lock = format!(
        "version = 3\n\n[[package]]\nname = \"waybill-fixture-app\"\nversion = \"0.1.0\"\ndependencies = [\n \"{CRATE}\",\n]\n\n[[package]]\nname = \"{CRATE}\"\nversion = \"1.0.1\"\nsource = \"registry+https://github.com/rust-lang/crates.io-index\"\nchecksum = \"{checksum}\"\n"
    );
    let project = vec![("Cargo.toml", manifest.into_bytes()), ("Cargo.lock", lock.into_bytes()), ("src/main.rs", b"fn main() {}\n".to_vec())];
    let mut with_cache = project.clone();
    with_cache.push(("cache/waybill-fixture-crate-1.0.1.crate", archive.clone()));
    let without = scan(&project);
    let with = scan(&with_cache);

    let purl = format!("pkg:cargo/{CRATE}@1.0.1");
    for c in components(&without.cdx) {
        let p = c["purl"].as_str().unwrap_or_default();
        if p == purl {
            continue;
        }
        assert_eq!(one(&with, p), c, "{p} changed");
    }
    assert_eq!(with.cdx["dependencies"], without.cdx["dependencies"], "edges");
    let (a, b) = (one(&with, &purl), one(&without, &purl));
    for key in ["waybill:sbom-tier", "waybill:lifecycle-scope", "waybill:source-type"] {
        assert_eq!(prop(a, key), prop(b, key), "{key}");
    }
    assert_eq!(a["scope"], b["scope"]);
    assert!(source_files(a).iter().any(|f| f.ends_with("cache/waybill-fixture-crate-1.0.1.crate")), "{:?}", source_files(a));
    assert_eq!(hashes(a), digests(&archive), "one SHA-256, the lock's checksum, and the SHA-512");
    assert_eq!(hashes(a)[0].1, checksum);
    assert_eq!(licences(a), ["MIT OR Apache-2.0"]);
}

/// FR-006: a `.crate` whose manifest cannot be read is opened as before.
#[test]
fn s1970_unreadable_crates_are_opened_as_today() {
    let top = format!("{CRATE}-1.0.1");
    let inner_lock = b"version = 3\n\n[[package]]\nname = \"waybill-fixture-inner\"\nversion = \"3.0.0\"\n".to_vec();
    let no_manifest = gzip(&tar(&[file(&format!("{top}/Cargo.lock"), &inner_lock), file(&format!("{top}/src/lib.rs"), b"\n")]));
    let no_version = gzip(&tar(&[
        file(&format!("{top}/Cargo.toml"), format!("[package]\nname = \"{CRATE}\"\n").as_bytes()),
        file(&format!("{top}/Cargo.lock"), &inner_lock),
    ]));
    for (label, archive) in [("no-manifest", no_manifest), ("no-version", no_version)] {
        let name = format!("waybill-fixture-{label}-1.0.1.crate");
        let s = scan(&[(&format!("cache/{name}"), archive)]);
        assert!(purls(&s).iter().any(|p| p.starts_with(&format!("pkg:generic/{name}?file-sha256="))), "{label}: {:?}", purls(&s));
        assert!(opened(&s, &name), "{label}: not opened; {:?}", purls(&s));
    }
}

// ---------------------------------------------------------------- reach, claims (FR-010, FR-003)

fn metadata_property(s: &Scan, name: &str) -> Option<Value> {
    s.cdx["metadata"]["properties"]
        .as_array()?
        .iter()
        .find(|p| p["name"] == name)
        .and_then(|p| p["value"].as_str())
        .map(|v| serde_json::from_str(v).unwrap())
}

/// The components that name a location's fixture, by purl without
/// qualifiers, with their evidence kind.
fn at(s: &Scan, label: &str) -> BTreeSet<(String, Option<String>)> {
    let file = format!("waybill-fixture-{label}-1.0.0");
    let package = format!("waybill-fixture-{label}@");
    components(&s.cdx)
        .into_iter()
        .filter(|c| {
            let mut own = (*c).clone();
            if let Some(o) = own.as_object_mut() {
                o.remove("components");
            }
            own.to_string().contains(&file) || c["purl"].as_str().is_some_and(|p| p.contains(&package))
        })
        .map(|c| {
            let purl = c["purl"].as_str().unwrap_or_default().split('?').next().unwrap().to_string();
            (purl, prop(c, "waybill:evidence-kind").map(str::to_string))
        })
        .collect()
}

/// FR-010: the catalogers reach every directory the archive descent opens
/// archives in, and no other, except test-input directories; of the
/// dot-directories, only Ruby's gem homes (research R12). What main
/// reported at each location is `measurements/measurements.md`'s reach
/// table (a release build of main, `reach_tree.py`).
#[test]
fn s1970_reach_matches_the_archive_descent() {
    let g = |label: &str| gem(&format!("waybill-fixture-{label}"), "1.0.0", "ruby", &["MIT"], &gem_data(&format!("waybill-fixture-{label}")));
    let deep: String = (0..18).map(|i| format!("d{i}/")).collect();
    let mut files: Vec<(String, Vec<u8>)> = [
        ("vendor-cache", "vendor/cache"),
        ("vendor-bundle", "vendor/bundle/ruby/3.3.0/cache"),
        ("dot-gem", ".gem/ruby/3.3.0/cache"),
        ("build", "build"),
        ("dist", "dist"),
        ("rbenv", ".rbenv/versions/3.3.0/lib/ruby/gems/3.3.0/cache"),
        ("test-fixtures", "test/fixtures"),
        ("deep", deep.trim_end_matches('/')),
        ("dot-git", ".git/x"),
        ("dot-venv", ".venv/x"),
        ("node-modules", "node_modules/x"),
        ("target", "target/x"),
        ("dot-cache", ".cache/x"),
    ]
    .iter()
    .map(|(label, dir)| (format!("{dir}/waybill-fixture-{label}-1.0.0.gem"), g(label)))
    .collect();
    files.push(("waybill-fixture-top-1.0.0.crate".into(), krate("waybill-fixture-top", "1.0.0", "MIT", DEV_LOCK)));
    files.push((
        ".cargo/registry/cache/index/waybill-fixture-dot-cargo-1.0.0.crate".into(),
        krate("waybill-fixture-dot-cargo", "1.0.0", "MIT", DEV_LOCK),
    ));
    let borrowed: Vec<(&str, Vec<u8>)> = files.iter().map(|(p, b)| (p.as_str(), b.clone())).collect();
    let s = scan(&borrowed);

    let package = |eco: &str, label: &str, kind: &str| {
        BTreeSet::from([(format!("pkg:{eco}/waybill-fixture-{label}@1.0.0"), Some(kind.to_string()))])
    };
    for label in ["vendor-cache", "vendor-bundle", "dot-gem", "build", "dist", "rbenv", "test-fixtures"] {
        assert_eq!(at(&s, label), package("gem", label, "gem-file"), "{label}");
    }
    assert_eq!(at(&s, "top"), package("cargo", "top", "crate-file"), "top-level crate");
    for label in ["deep", "dot-git", "dot-venv", "node-modules", "target"] {
        assert!(at(&s, label).is_empty(), "{label}: {:?}", at(&s, label));
    }
    // Research R12: a dot-directory that is not a Ruby gem home is not
    // widened, so its gem is opened as on main.
    let cache = at(&s, "dot-cache");
    assert!(cache.contains(&("pkg:generic/waybill-fixture-dot-cache-1.0.0.gem".to_string(), None)), "{cache:?}");
    assert!(opened(&s, "waybill-fixture-dot-cache-1.0.0.gem"));
    // Main reports this crate by its path, through the artifact walker; that
    // is unchanged, and the crate reader does not reach `.cargo`.
    assert_eq!(
        at(&s, "dot-cargo"),
        BTreeSet::from([("pkg:cargo/waybill-fixture-dot-cargo@1.0.0".to_string(), None)]),
        "dot-cargo"
    );
}

/// Edge case: a cached gem inside an opened tar is read as its package
/// there too, and never opened.
#[test]
fn s1970_a_gem_inside_an_opened_archive_is_its_package() {
    let image = tar(&[file("cache/waybill-fixture-gem-1.2.3.gem", &fixture_gem())]);
    let s = scan(&[("layer.tar", image)]);
    let c = one(&s, GEM);
    assert!(source_files(c).iter().any(|f| f.ends_with("layer.tar!/cache/waybill-fixture-gem-1.2.3.gem")), "{:?}", source_files(c));
    assert!(opened(&s, "layer.tar"), "the outer tar is opened");
    assert!(!opened(&s, "waybill-fixture-gem-1.2.3.gem"), "the gem is not");
    assert!(!purls(&s).iter().any(|p| p.contains("data.tar.gz")), "{:?}", purls(&s));
}

/// Principle X: deselecting `gem_file` opens the gem as on main, and the
/// choice is recorded.
#[test]
fn s1970_deselecting_gem_file_opens_the_gem_and_says_so() {
    let s = scan_with(&[(&format!("{CACHE}/waybill-fixture-gem-1.2.3.gem"), fixture_gem())], &["--catalogers=-gem_file"]);
    assert!(opened(&s, "waybill-fixture-gem-1.2.3.gem"));
    assert!(named(&s, GEM).is_empty(), "{:?}", purls(&s));
    let selected = metadata_property(&s, "waybill:catalogers-selected").unwrap();
    assert_eq!(selected["deselected"], serde_json::json!(["gem_file"]));
    let failures = metadata_property(&s, "waybill:cataloger-failures").unwrap();
    assert!(
        failures.as_array().unwrap().iter().any(|f| f["cataloger"] == "gem_file" && f["reason"] == "deselected"),
        "{failures}"
    );
}

/// A link to a cached gem is not read twice: the file it names is.
#[cfg(unix)]
#[test]
fn s1970_a_link_to_a_cached_gem_is_not_read() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join(ROOT);
    write_tree(&root, &[(&format!("{CACHE}/waybill-fixture-gem-1.2.3.gem"), fixture_gem())]);
    std::os::unix::fs::symlink(
        root.join(CACHE).join("waybill-fixture-gem-1.2.3.gem"),
        root.join("link-waybill-fixture-gem-1.2.3.gem"),
    )
    .unwrap();
    let s = scan_path(&root, &[]);
    let files = source_files(one(&s, GEM));
    assert_eq!(files.len(), 1, "{files:?}");
    assert!(files[0].ends_with("cache/waybill-fixture-gem-1.2.3.gem"), "{files:?}");
}

/// Research R3: the claim matches whatever spelling the root is given in,
/// so a read archive is never opened as well.
#[test]
fn s1970_a_claimed_archive_is_not_opened_under_any_root_spelling() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join(ROOT);
    write_tree(&root, &[(&format!("{CACHE}/waybill-fixture-gem-1.2.3.gem"), fixture_gem())]);
    std::fs::create_dir_all(dir.path().join("other")).unwrap();
    let dotted = dir.path().join("other").join("..").join(ROOT);
    #[cfg(unix)]
    let spellings = {
        let link = dir.path().join("link-root");
        std::os::unix::fs::symlink(&root, &link).unwrap();
        vec![dotted, link]
    };
    #[cfg(not(unix))]
    let spellings = vec![dotted];
    for path in spellings {
        let s = scan_path(&path, &[]);
        one(&s, GEM);
        assert!(!opened(&s, "waybill-fixture-gem-1.2.3.gem"), "{}: opened", path.display());
        assert!(!purls(&s).iter().any(|p| p.contains(".gem?file-sha256=") || p.contains("data.tar.gz")), "{}: {:?}", path.display(), purls(&s));
    }
}
