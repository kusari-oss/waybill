//! Spec 1971 (#2013): a cargo crate's identity and registry facts follow its
//! recorded source.
//!
//! Before this spec every `Cargo.lock` entry was `pkg:cargo/<name>@<version>`
//! whatever its `source`, and everything downstream treated that URL as
//! crates.io's: a download URL and page, supplier `crates.io`, and lookups by
//! name. For a git, path, workspace or alternate-registry crate these are facts
//! about another package. Every crate here is a synthetic `waybill-fixture-*`
//! crate, in the source forms measured in
//! `specs/1971-cargo-source-identity/measurements/measurements.md`.

#![cfg(test)]
#![allow(clippy::unwrap_used)]

use crate::common;

use std::path::Path;
use std::process::Command;

use serde_json::Value;

const COMMIT: &str = "0123456789abcdef0123456789abcdef01234567";
const OTHER_COMMIT: &str = "89abcdef0123456789abcdef0123456789abcdef";
const CRATES_IO: &str = "registry+https://github.com/rust-lang/crates.io-index";
const CHECKSUM: &str = "3c2f6d0bf1d2e5a3c4b5a6978877665544332211ffeeddccbbaa998877665544";
const FORK_URL: &str = "https://github.com/waybill-fixture/fork.git";

// ---------------------------------------------------------------- trees

/// A package block of a version 3 `Cargo.lock`.
fn package(name: &str, version: &str, source: Option<&str>, deps: &[&str]) -> String {
    let mut s = format!("\n[[package]]\nname = \"{name}\"\nversion = \"{version}\"\n");
    if let Some(src) = source {
        s.push_str(&format!("source = \"{src}\"\n"));
        if src == CRATES_IO {
            s.push_str(&format!("checksum = \"{CHECKSUM}\"\n"));
        }
    }
    if !deps.is_empty() {
        let list: Vec<String> = deps.iter().map(|d| format!(" \"{d}\",")).collect();
        s.push_str(&format!("dependencies = [\n{}\n]\n", list.join("\n")));
    }
    s
}

/// A single-crate project `waybill-fixture-app` whose lockfile holds `packages`
/// after the app's own entry, which depends on `app_deps`.
fn project(root: &Path, app_deps: &[&str], packages: &[String]) {
    write(root, "Cargo.toml", "[package]\nname = \"waybill-fixture-app\"\nversion = \"0.1.0\"\nedition = \"2021\"\n");
    write(root, "src/main.rs", "fn main() {}\n");
    let mut lock = String::from("version = 3\n");
    lock.push_str(&package("waybill-fixture-app", "0.1.0", None, app_deps));
    for p in packages {
        lock.push_str(p);
    }
    write(root, "Cargo.lock", &lock);
}

fn write(root: &Path, rel: &str, text: &str) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

fn git_source(url: &str, query: &str, commit: &str) -> String {
    format!("git+{url}?{query}#{commit}")
}

/// The package URL a git crate gets: `vcs_url` encoded by the reference
/// serializer (`@` as `%40`, #1046).
fn git_purl(name: &str, version: &str, url: &str, commit: &str) -> String {
    format!("pkg:cargo/{name}@{version}?vcs_url=git+{url}%40{commit}")
}

// ---------------------------------------------------------------- scanning

struct Scan {
    cdx: Value,
    spdx23: Value,
    spdx3: Value,
}

fn scan(root: &Path) -> Scan {
    let home = tempfile::tempdir().unwrap();
    scan_with_home(root, home.path(), &[])
}

fn scan_with_home(root: &Path, home: &Path, extra: &[&str]) -> Scan {
    let out = tempfile::tempdir().unwrap();
    // Spec 1988: the cargo home is `$CARGO_HOME` first, which cargo sets for
    // every process it runs, tests included; remove it so `home` is used.
    let o = Command::new(env!("CARGO_BIN_EXE_waybill"))
        .env("HOME", home)
        .env_remove("CARGO_HOME")
        .env("WAYBILL_FIXED_TIMESTAMP", "2026-01-01T00:00:00Z")
        .env_remove("WAYBILL_CYCLONEDX_VERSION")
        .args(["--offline", "sbom", "scan", "--path"])
        .arg(root)
        .args(["--format", "cyclonedx-json,spdx-2.3-json,spdx-3-json"])
        .args(extra)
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

fn tree(build: impl FnOnce(&Path)) -> Scan {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("waybill-fixture-root");
    build(&root);
    scan(&root)
}

// ---------------------------------------------------------------- reading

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

fn cargo_purls(s: &Scan) -> Vec<String> {
    let mut v: Vec<String> = components(&s.cdx)
        .into_iter()
        .filter_map(|c| c["purl"].as_str())
        .filter(|p| p.starts_with("pkg:cargo/"))
        .map(str::to_string)
        .collect();
    v.sort();
    v.dedup();
    v
}

fn prop<'a>(c: &'a Value, name: &str) -> Option<&'a str> {
    c["properties"].as_array()?.iter().find(|p| p["name"] == name)?["value"].as_str()
}

/// What each format says about the package `purl`: its references as
/// `(kind, url)` and its supplier, read from the format's own homes.
#[derive(Debug, PartialEq, Eq)]
struct Facts {
    refs: Vec<(String, String)>,
    supplier: Option<String>,
}

fn cdx_facts(s: &Scan, purl: &str) -> Facts {
    let found: Vec<&Value> = components(&s.cdx).into_iter().filter(|c| c["purl"] == purl).collect();
    assert_eq!(found.len(), 1, "exactly one {purl} in CycloneDX; cargo: {:?}", cargo_purls(s));
    let c = found[0];
    let mut refs: Vec<(String, String)> = c["externalReferences"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|r| (r["type"].as_str().unwrap().to_string(), r["url"].as_str().unwrap().to_string()))
        .collect();
    refs.sort();
    Facts { refs, supplier: c.pointer("/supplier/name").and_then(Value::as_str).map(str::to_string) }
}

fn spdx23_facts(s: &Scan, purl: &str) -> Facts {
    let found: Vec<&Value> = s.spdx23["packages"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|p| p["externalRefs"].as_array().into_iter().flatten().any(|r| r["referenceType"] == "purl" && r["referenceLocator"] == purl))
        .collect();
    assert_eq!(found.len(), 1, "exactly one {purl} in SPDX 2.3");
    let p = found[0];
    let mut refs: Vec<(String, String)> = p["externalRefs"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|r| !matches!(r["referenceType"].as_str(), Some("purl" | "cpe23Type")))
        .map(|r| (r["referenceType"].as_str().unwrap().to_string(), r["referenceLocator"].as_str().unwrap().to_string()))
        .collect();
    refs.sort();
    let supplier = p["supplier"].as_str().map(|v| v.trim_start_matches("Organization: ").to_string());
    Facts { refs, supplier }
}

fn spdx3_facts(s: &Scan, purl: &str) -> Facts {
    let graph = s.spdx3["@graph"].as_array().unwrap();
    let found: Vec<&Value> = graph.iter().filter(|e| e["type"] == "software_Package" && e["software_packageUrl"] == purl).collect();
    assert_eq!(found.len(), 1, "exactly one {purl} in SPDX 3");
    let p = found[0];
    let mut refs: Vec<(String, String)> = [("website", "software_homePage"), ("distribution", "software_downloadLocation"), ("vcs", "software_sourceInfo")]
        .into_iter()
        .filter_map(|(kind, key)| p[key].as_str().map(|u| (kind.to_string(), u.to_string())))
        .collect();
    refs.sort();
    let supplier = p["suppliedBy"].as_str().and_then(|id| graph.iter().find(|e| e["spdxId"] == id)).and_then(|o| o["name"].as_str()).map(str::to_string);
    Facts { refs, supplier }
}

/// The package's facts, required to be the same in all three formats.
fn facts(s: &Scan, purl: &str) -> Facts {
    let cdx = cdx_facts(s, purl);
    assert_eq!(cdx, spdx23_facts(s, purl), "CycloneDX and SPDX 2.3 disagree on {purl}");
    assert_eq!(cdx, spdx3_facts(s, purl), "CycloneDX and SPDX 3 disagree on {purl}");
    cdx
}

fn depends_on(s: &Scan, purl: &str) -> Vec<String> {
    let bom_ref = components(&s.cdx).into_iter().find(|c| c["purl"] == purl).unwrap()["bom-ref"].as_str().unwrap().to_string();
    let mut v: Vec<String> = s.cdx["dependencies"]
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["ref"] == bom_ref.as_str())
        .and_then(|d| d["dependsOn"].as_array())
        .map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect())
        .unwrap_or_default();
    v.sort();
    v
}

fn bom_ref(s: &Scan, purl: &str) -> String {
    components(&s.cdx).into_iter().find(|c| c["purl"] == purl).unwrap()["bom-ref"].as_str().unwrap().to_string()
}

fn crates_io_refs(name: &str, version: &str) -> Vec<(String, String)> {
    vec![
        ("distribution".into(), format!("https://crates.io/api/v1/crates/{name}/{version}/download")),
        ("website".into(), format!("https://crates.io/crates/{name}/{version}")),
    ]
}

// ---------------------------------------------------------------- User Story 1

/// A crate pinned to a commit of a git repository is named by that commit,
/// with a `vcs` reference at it, and nothing about crates.io.
#[test]
fn s1971_us1_git_crate_names_its_commit() {
    let src = git_source(FORK_URL, &format!("rev={COMMIT}"), COMMIT);
    let s = tree(|r| project(r, &["waybill-fixture-fork"], &[package("waybill-fixture-fork", "0.1.0", Some(&src), &[])]));
    let purl = git_purl("waybill-fixture-fork", "0.1.0", FORK_URL, COMMIT);
    assert_eq!(
        facts(&s, &purl),
        Facts { refs: vec![("vcs".into(), format!("git+{FORK_URL}@{COMMIT}"))], supplier: None }
    );
    let c = components(&s.cdx).into_iter().find(|c| c["purl"] == purl.as_str()).unwrap();
    assert_eq!(prop(c, "waybill:source-type"), Some("git"));
    assert!(c["licenses"].as_array().is_none_or(|l| l.is_empty()), "no licence was read: {c}");
}

/// A branch names what was asked for; the lockfile's fragment names what cargo
/// resolved, and only that identifies the code.
#[test]
fn s1971_us1_branch_names_the_commit() {
    for query in ["branch=main".to_string(), "tag=v1.0.0".to_string()] {
        let src = git_source(FORK_URL, &query, COMMIT);
        let s = tree(|r| project(r, &["waybill-fixture-fork"], &[package("waybill-fixture-fork", "0.1.0", Some(&src), &[])]));
        let mut want = vec![git_purl("waybill-fixture-fork", "0.1.0", FORK_URL, COMMIT), "pkg:cargo/waybill-fixture-app@0.1.0".to_string()];
        want.sort();
        assert_eq!(cargo_purls(&s), want, "{query}");
    }
}

/// Credentials in a git source reach neither the identity nor the reference.
#[test]
fn s1971_us1_userinfo_is_removed() {
    let src = git_source("https://user:token@github.com/waybill-fixture/fork.git", &format!("rev={COMMIT}"), COMMIT);
    let s = tree(|r| project(r, &["waybill-fixture-fork"], &[package("waybill-fixture-fork", "0.1.0", Some(&src), &[])]));
    let text = s.cdx.to_string() + &s.spdx23.to_string() + &s.spdx3.to_string();
    assert!(!text.contains("token"), "a credential reached a document");
    let purl = git_purl("waybill-fixture-fork", "0.1.0", FORK_URL, COMMIT);
    assert_eq!(facts(&s, &purl).refs, vec![("vcs".to_string(), format!("git+{FORK_URL}@{COMMIT}"))]);
}

/// An edge named by the crate's bare name reaches the qualified crate.
#[test]
fn s1971_us1_edges_reach_the_qualified_crate() {
    let src = git_source(FORK_URL, &format!("rev={COMMIT}"), COMMIT);
    let s = tree(|r| project(r, &["waybill-fixture-fork"], &[package("waybill-fixture-fork", "0.1.0", Some(&src), &[])]));
    let fork = git_purl("waybill-fixture-fork", "0.1.0", FORK_URL, COMMIT);
    assert_eq!(depends_on(&s, "pkg:cargo/waybill-fixture-app@0.1.0"), vec![bom_ref(&s, &fork)]);
}

/// One name and version from two sources: two components, each member's edge
/// to the crate of the source it named, and the registry crate keeps its
/// checksum. Before: one component labelled `git`, the checksum lost.
#[test]
fn s1971_us1_two_sources_two_components() {
    let git = git_source("https://github.com/waybill-fixture/x.git", &format!("rev={OTHER_COMMIT}"), OTHER_COMMIT);
    let s = tree(|r| {
        write(r, "Cargo.toml", "[workspace]\nmembers = [\"a\", \"b\"]\nresolver = \"2\"\n");
        for m in ["a", "b"] {
            write(r, &format!("{m}/Cargo.toml"), &format!("[package]\nname = \"waybill-fixture-{m}\"\nversion = \"0.1.0\"\nedition = \"2021\"\npublish = false\n"));
            write(r, &format!("{m}/src/lib.rs"), "");
        }
        let mut lock = String::from("version = 3\n");
        lock.push_str(&package("waybill-fixture-a", "0.1.0", None, &[&format!("waybill-fixture-x 0.1.0 ({CRATES_IO})")]));
        lock.push_str(&package("waybill-fixture-b", "0.1.0", None, &[&format!("waybill-fixture-x 0.1.0 ({git})")]));
        lock.push_str(&package("waybill-fixture-x", "0.1.0", Some(&git), &[]));
        lock.push_str(&package("waybill-fixture-x", "0.1.0", Some(CRATES_IO), &[]));
        write(r, "Cargo.lock", &lock);
    });
    let registry = "pkg:cargo/waybill-fixture-x@0.1.0";
    let from_git = git_purl("waybill-fixture-x", "0.1.0", "https://github.com/waybill-fixture/x.git", OTHER_COMMIT);
    let c = components(&s.cdx).into_iter().find(|c| c["purl"] == registry).expect("the registry crate is a component");
    assert!(c["hashes"].as_array().into_iter().flatten().any(|h| h["content"] == CHECKSUM), "the registry crate keeps its checksum: {c}");
    assert!(components(&s.cdx).into_iter().any(|c| c["purl"] == from_git.as_str()), "the git crate is its own component: {:?}", cargo_purls(&s));
    assert_eq!(depends_on(&s, "pkg:cargo/waybill-fixture-a@0.1.0"), vec![bom_ref(&s, registry)]);
    assert_eq!(depends_on(&s, "pkg:cargo/waybill-fixture-b@0.1.0"), vec![bom_ref(&s, &from_git)]);
}

/// Control: a crates.io crate keeps its bare URL, its crates.io references,
/// its supplier and its checksum.
#[test]
fn s1971_us1_crates_io_crate_unchanged() {
    let s = tree(|r| project(r, &["waybill-fixture-dep"], &[package("waybill-fixture-dep", "1.0.0", Some(CRATES_IO), &[])]));
    assert_eq!(
        facts(&s, "pkg:cargo/waybill-fixture-dep@1.0.0"),
        Facts { refs: crates_io_refs("waybill-fixture-dep", "1.0.0"), supplier: Some("crates.io".into()) }
    );
    let c = components(&s.cdx).into_iter().find(|c| c["purl"] == "pkg:cargo/waybill-fixture-dep@1.0.0").unwrap();
    assert!(c["hashes"].as_array().into_iter().flatten().any(|h| h["content"] == CHECKSUM));
}

// ---------------------------------------------------------------- User Story 2

/// The project's own crates claim nothing about crates.io, whatever `publish`
/// says: 64 of caliptra-sw's 66 such pages were 404s. Replaces #1748's
/// `publish` rule.
#[test]
fn s1971_us2_workspace_member_claims_nothing() {
    for publish in ["", "publish = false\n", "publish = [\"waybill-fixture-registry\"]\n"] {
        let s = tree(|r| {
            write(r, "Cargo.toml", &format!("[package]\nname = \"waybill-fixture-app\"\nversion = \"0.1.0\"\nedition = \"2021\"\n{publish}\n[workspace]\nmembers = [\"member\"]\n"));
            write(r, "src/main.rs", "fn main() {}\n");
            write(r, "member/Cargo.toml", &format!("[package]\nname = \"waybill-fixture-member\"\nversion = \"0.2.0\"\nedition = \"2021\"\n{publish}"));
            write(r, "member/src/lib.rs", "");
            let mut lock = String::from("version = 3\n");
            lock.push_str(&package("waybill-fixture-app", "0.1.0", None, &["waybill-fixture-member"]));
            lock.push_str(&package("waybill-fixture-member", "0.2.0", None, &[]));
            write(r, "Cargo.lock", &lock);
        });
        for purl in ["pkg:cargo/waybill-fixture-app@0.1.0", "pkg:cargo/waybill-fixture-member@0.2.0"] {
            assert_eq!(facts(&s, purl), Facts { refs: vec![], supplier: None }, "{purl} with {publish:?}");
        }
    }
}

/// A crate cargo records as a path source claims nothing either.
#[test]
fn s1971_us2_path_crate_claims_nothing() {
    let s = tree(|r| project(r, &["waybill-fixture-local"], &[package("waybill-fixture-local", "0.3.0", Some("path+file:///waybill-fixture/local"), &[])]));
    assert_eq!(facts(&s, "pkg:cargo/waybill-fixture-local@0.3.0"), Facts { refs: vec![], supplier: None });
    let c = components(&s.cdx).into_iter().find(|c| c["purl"] == "pkg:cargo/waybill-fixture-local@0.3.0").unwrap();
    assert_eq!(prop(c, "waybill:source-type"), Some("path"));
}

// ---------------------------------------------------------------- User Story 3

/// A binary built with cargo-auditable, `bin/waybill-fixture-app`, recording
/// `crates` as `(name, version, source)` with upstream's source values.
fn binary(root: &Path, crates: &[(&str, &str, &str)]) {
    let p = root.join("bin/waybill-fixture-app");
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(&p, common::cargo_auditable::elf(crates)).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
}

fn spdx23_packages_with(s: &Scan, purl: &str) -> usize {
    s.spdx23["packages"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|p| p["externalRefs"].as_array().into_iter().flatten().any(|r| r["referenceType"] == "purl" && r["referenceLocator"] == purl))
        .count()
}

/// A crates.io crate recorded by the binary and by the lockfile it was built
/// from is one package: one package URL, unqualified. CycloneDX nests the
/// binary's copy under the binary (`bom-ref` `<url>#<binary>`); SPDX holds one
/// package. Before: `?source=crates.io` beside the bare URL, two packages.
#[test]
fn s1971_us3_binary_and_lockfile_one_package() {
    let s = tree(|r| {
        project(r, &["waybill-fixture-dep"], &[package("waybill-fixture-dep", "1.0.0", Some(CRATES_IO), &[])]);
        binary(r, &[("waybill-fixture-app", "0.1.0", "local"), ("waybill-fixture-dep", "1.0.0", "crates.io")]);
    });
    let dep: Vec<String> = cargo_purls(&s).into_iter().filter(|p| p.starts_with("pkg:cargo/waybill-fixture-dep@")).collect();
    assert_eq!(dep, vec!["pkg:cargo/waybill-fixture-dep@1.0.0".to_string()]);
    assert_eq!(spdx23_packages_with(&s, "pkg:cargo/waybill-fixture-dep@1.0.0"), 1);
    for c in components(&s.cdx).into_iter().filter(|c| c["purl"] == "pkg:cargo/waybill-fixture-dep@1.0.0") {
        assert_eq!(prop(c, "waybill:cargo-auditable-source"), None, "C272 is absent for crates.io: {c}");
    }
}

/// The binary's own crate, recorded as `local`, keeps `?source=local` and
/// claims nothing about crates.io. Before: a crates.io download and page.
#[test]
fn s1971_us3_local_crate_claims_nothing() {
    let s = tree(|r| binary(r, &[("waybill-fixture-app", "0.1.0", "local"), ("waybill-fixture-dep", "1.0.0", "crates.io")]));
    assert_eq!(facts(&s, "pkg:cargo/waybill-fixture-app@0.1.0?source=local"), Facts { refs: vec![], supplier: None });
    assert_eq!(
        facts(&s, "pkg:cargo/waybill-fixture-dep@1.0.0"),
        Facts { refs: crates_io_refs("waybill-fixture-dep", "1.0.0"), supplier: Some("crates.io".into()) },
        "control: the binary's crates.io crate keeps crates.io's facts"
    );
}

/// `registry` is an alternate registry (upstream's `Source::Registry`), not
/// crates.io: qualified, C272 `registry`, nothing about crates.io. Before: the
/// bare URL, read as crates.io.
#[test]
fn s1971_us3_registry_is_not_crates_io() {
    let s = tree(|r| binary(r, &[("waybill-fixture-app", "0.1.0", "local"), ("waybill-fixture-private", "2.0.0", "registry")]));
    let purl = "pkg:cargo/waybill-fixture-private@2.0.0?source=registry";
    assert_eq!(facts(&s, purl), Facts { refs: vec![], supplier: None });
    let c = components(&s.cdx).into_iter().find(|c| c["purl"] == purl).unwrap();
    assert_eq!(prop(c, "waybill:cargo-auditable-source"), Some("registry"));
}

// ---------------------------------------------------------------- User Story 4

/// The one cargo package URL named `name`@`version`, and its decoded
/// `repository_url`.
fn repository_url_of(s: &Scan, name: &str, version: &str) -> (String, Option<String>) {
    let found: Vec<String> = cargo_purls(s).into_iter().filter(|p| p.starts_with(&format!("pkg:cargo/{name}@{version}"))).collect();
    assert_eq!(found.len(), 1, "{found:?}");
    let repo = waybill_common::types::purl::Purl::new(&found[0]).unwrap().qualifier("repository_url");
    (found[0].clone(), repo)
}

/// A crate from another registry names that registry, and claims nothing
/// about crates.io; spelled `registry+` (git index) or `sparse+`.
#[test]
fn s1971_us4_registry_names_its_index() {
    for (source, index) in [
        ("registry+https://waybill-fixture.example/index", "https://waybill-fixture.example/index"),
        ("sparse+https://waybill-fixture.example/index/", "https://waybill-fixture.example/index/"),
    ] {
        let s = tree(|r| project(r, &["waybill-fixture-private"], &[package("waybill-fixture-private", "2.0.0", Some(source), &[])]));
        let (purl, repo) = repository_url_of(&s, "waybill-fixture-private", "2.0.0");
        assert_eq!(repo.as_deref(), Some(index), "{source}");
        assert_eq!(facts(&s, &purl), Facts { refs: vec![], supplier: None }, "{source}");
        assert_eq!(depends_on(&s, "pkg:cargo/waybill-fixture-app@0.1.0"), vec![bom_ref(&s, &purl)], "{source}");
    }
}

/// A scheme cargo does not use is not crates.io either; the source is kept
/// as written.
#[test]
fn s1971_us4_unknown_scheme() {
    let source = "waybill-fixture+https://example.invalid/index";
    let s = tree(|r| project(r, &["waybill-fixture-private"], &[package("waybill-fixture-private", "2.0.0", Some(source), &[])]));
    let (purl, repo) = repository_url_of(&s, "waybill-fixture-private", "2.0.0");
    assert_eq!(repo.as_deref(), Some(source));
    assert_eq!(facts(&s, &purl), Facts { refs: vec![], supplier: None });
}

/// crates.io named by its sparse index is crates.io.
#[test]
fn s1971_us4_crates_io_sparse_spelling() {
    let s = tree(|r| project(r, &["waybill-fixture-dep"], &[package("waybill-fixture-dep", "1.0.0", Some("sparse+https://index.crates.io/"), &[])]));
    assert_eq!(
        facts(&s, "pkg:cargo/waybill-fixture-dep@1.0.0"),
        Facts { refs: crates_io_refs("waybill-fixture-dep", "1.0.0"), supplier: Some("crates.io".into()) }
    );
}

/// Authors come from the local registry cache for a crates.io crate only: a
/// git crate named like a cached crate does not take that crate's authors.
/// Spec 1988 (#2130): the cache is read only under `--cargo-host-cache`.
#[test]
fn s1971_us1_registry_cache_authors_for_crates_io_only() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().join("home");
    let cache = home.join(".cargo/registry/src/index.crates.io-0000000000000000");
    for (name, version, author) in [("waybill-fixture-fork", "0.1.0", "Unrelated Author"), ("waybill-fixture-dep", "1.0.0", "Dep Author")] {
        write(&cache, &format!("{name}-{version}/Cargo.toml"), &format!("[package]\nname = \"{name}\"\nversion = \"{version}\"\nauthors = [\"{author}\"]\n"));
    }
    let root = dir.path().join("waybill-fixture-root");
    let src = git_source(FORK_URL, &format!("rev={COMMIT}"), COMMIT);
    project(&root, &["waybill-fixture-dep", "waybill-fixture-fork"], &[
        package("waybill-fixture-dep", "1.0.0", Some(CRATES_IO), &[]),
        package("waybill-fixture-fork", "0.1.0", Some(&src), &[]),
    ]);
    let s = scan_with_home(&root, &home, &["--cargo-host-cache"]);
    // Spec 1988 (A2): the authors are the crate's authors; its supplier stays
    // crates.io.
    let dep = "pkg:cargo/waybill-fixture-dep@1.0.0";
    assert_eq!(facts(&s, dep).supplier.as_deref(), Some("crates.io"));
    let author_of = |purl: &str| -> Value {
        components(&s.cdx).into_iter().find(|c| c["purl"] == purl).unwrap()["authors"].clone()
    };
    assert_eq!(author_of(dep), serde_json::json!([{"name": "Dep Author"}]), "control");
    let fork = git_purl("waybill-fixture-fork", "0.1.0", FORK_URL, COMMIT);
    assert_eq!(facts(&s, &fork).supplier, None);
    assert_eq!(author_of(&fork), Value::Null, "a git crate does not take a cached crate's authors");
}
