//! Spec 1977: a repository scan's document says what the repository is,
//! under what licence, and who owns each file in it (#2053, #2050, #2015,
//! #2016, #2023).
//!
//! Every tree is built here: git repositories through `common::git_fixture`
//! (an isolated `HOME`, fixed commit dates), Office and package files with
//! the `zip` crate, and a synthetic cargo home. Nothing is fetched. Each
//! scan runs with spec 1975's check that the scan root is unchanged (set
//! for the whole suite in `.cargo/config.toml`), so a scan that wrote into
//! its tree would exit 4 and fail `scan`'s status assertion.

#![allow(clippy::unwrap_used)]

use crate::common;

use std::path::{Path, PathBuf};
use std::process::Command;

use common::git_fixture::GitFixture;
use serde_json::Value;

const C339: &str = "waybill:source-checkout";

struct Docs {
    cdx: Value,
    spdx23: Value,
    spdx3: Value,
}

/// Scan `root` into three formats written outside it.
fn scan_with(fx: &GitFixture, root: &Path, extra: &[&str], env: &[(&str, &str)]) -> Docs {
    let out = tempfile::tempdir().unwrap();
    let files = [out.path().join("o.cdx.json"), out.path().join("o.spdx.json"), out.path().join("o.spdx3.json")];
    let mut cmd = Command::new(common::bin());
    cmd.env("HOME", fx.home())
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", fx.home().join(".gitconfig"))
        .env("WAYBILL_FIXED_TIMESTAMP", "2026-01-01T00:00:00Z")
        .env("NO_COLOR", "1")
        .env("RUST_LOG", "info")
        .args(["--offline", "sbom", "scan", "--path"])
        .arg(root)
        .args(["--no-deep-hash", "--format", "cyclonedx-json,spdx-2.3-json,spdx-3-json"])
        .arg("--output")
        .arg(format!("cyclonedx-json={}", files[0].display()))
        .arg("--output")
        .arg(format!("spdx-2.3-json={}", files[1].display()))
        .arg("--output")
        .arg(format!("spdx-3-json={}", files[2].display()))
        .args(extra);
    for (k, v) in env {
        cmd.env(k, v);
    }
    let o = cmd.output().unwrap();
    let stderr = String::from_utf8_lossy(&o.stderr).into_owned();
    assert!(o.status.success(), "scan of {} failed ({:?}): {stderr}", root.display(), o.status.code());
    let read = |p: &Path| serde_json::from_slice::<Value>(&std::fs::read(p).unwrap()).unwrap();
    Docs { cdx: read(&files[0]), spdx23: read(&files[1]), spdx3: read(&files[2]) }
}

fn scan(fx: &GitFixture, root: &Path) -> Docs {
    scan_with(fx, root, &[], &[])
}

fn write(root: &Path, rel: &str, body: &str) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, body).unwrap();
}

fn crate_at(root: &Path, dir: &str, name: &str) {
    write(root, &format!("{dir}/Cargo.toml"), &format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2021\"\n"));
    write(root, &format!("{dir}/src/lib.rs"), "");
}

/// A repository `rel` holding two sibling crates (so no single project is
/// the subject) and, when given, an `origin` remote; everything committed.
fn two_crates(fx: &GitFixture, rel: &str, remote: Option<&str>) -> PathBuf {
    let root = fx.path(rel);
    crate_at(&root, "a", "waybill-fixture-a");
    crate_at(&root, "b", "waybill-fixture-b");
    write(&root, ".gitignore", "*.log\ntarget/\n");
    commit(fx, &root, remote);
    root
}

fn commit(fx: &GitFixture, root: &Path, remote: Option<&str>) {
    if !root.join(".git").exists() {
        fx.git(root, &["init", "-q"]);
    }
    if let Some(url) = remote {
        fx.git(root, &["remote", "add", "origin", url]);
    }
    fx.git(root, &["add", "-A"]);
    fx.git(root, &["commit", "-q", "-m", "files"]);
}

fn head(fx: &GitFixture, root: &Path) -> String {
    fx.git(root, &["rev-parse", "HEAD"])
}

/// The subject's package URL in each format.
fn subject_purls(d: &Docs) -> [String; 3] {
    let cdx = d.cdx["metadata"]["component"]["purl"].as_str().unwrap_or_default().to_string();
    let spdx2 = spdx2_subject(&d.spdx23)["externalRefs"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|r| r["referenceType"] == "purl")
        .and_then(|r| r["referenceLocator"].as_str())
        .unwrap_or_default()
        .to_string();
    let spdx3 = spdx3_subject(&d.spdx3)["software_packageUrl"].as_str().unwrap_or_default().to_string();
    [cdx, spdx2, spdx3]
}

fn spdx2_subject(doc: &Value) -> Value {
    let root = doc["documentDescribes"][0].as_str().unwrap();
    doc["packages"].as_array().unwrap().iter().find(|p| p["SPDXID"] == root).cloned().unwrap()
}

fn spdx3_subject(doc: &Value) -> Value {
    let graph = doc["@graph"].as_array().unwrap();
    let root = graph.iter().find(|e| e["type"] == "SpdxDocument").unwrap()["rootElement"][0].as_str().unwrap().to_string();
    graph.iter().find(|e| e["spdxId"] == root.as_str()).cloned().unwrap()
}

/// The same subject in all three formats.
fn subject(d: &Docs) -> String {
    let [a, b, c] = subject_purls(d);
    assert_eq!(a, b, "CycloneDX and SPDX 2.3 subjects differ");
    assert_eq!(a, c, "CycloneDX and SPDX 3 subjects differ");
    a
}

/// C339, read from CycloneDX, after checking the three formats agree
/// (parity extractor).
fn c339(d: &Docs) -> Option<Value> {
    let ex = waybill::parity::extractors::EXTRACTORS.iter().find(|e| e.row_id == "C339").unwrap();
    let (a, b, c) = ((ex.cdx)(&d.cdx), (ex.spdx23)(&d.spdx23), (ex.spdx3)(&d.spdx3));
    assert_eq!(a, b, "C339: CycloneDX and SPDX 2.3 disagree");
    assert_eq!(b, c, "C339: SPDX 2.3 and SPDX 3 disagree");
    let v = d.cdx["metadata"]["properties"].as_array()?.iter().find(|p| p["name"] == C339)?["value"].as_str()?;
    Some(serde_json::from_str(v).unwrap())
}

fn c69(d: &Docs) -> Option<Value> {
    let v = d.cdx["metadata"]["properties"].as_array()?.iter().find(|p| p["name"] == "waybill:root-selection-heuristic")?["value"].as_str()?;
    Some(serde_json::from_str(v).unwrap())
}

// ---------------------------------------------------------------------
// US1: the subject names the repository and its commit
// ---------------------------------------------------------------------

#[test]
fn us1_a_clean_checkout_with_a_forge_remote_is_named_at_its_commit() {
    let fx = GitFixture::new();
    let root = two_crates(&fx, "repo", Some("https://github.com/Waybill-Fixture-Org/waybill-fixture-repo.git"));
    let sha = head(&fx, &root);
    let d = scan(&fx, &root);
    assert_eq!(subject(&d), format!("pkg:github/waybill-fixture-org/waybill-fixture-repo@{sha}"));
    assert_eq!(c339(&d), Some(serde_json::json!({"commit": sha, "state": "clean"})));
    let location = format!("git+https://github.com/Waybill-Fixture-Org/waybill-fixture-repo.git@{sha}");
    assert_eq!(spdx2_subject(&d.spdx23)["downloadLocation"], location.as_str());
    assert_eq!(spdx3_subject(&d.spdx3)["software_downloadLocation"], location.as_str());
    assert_eq!(c69(&d).unwrap()["heuristic"], "repository-checkout");
    assert_eq!(d.cdx["metadata"]["component"]["version"], sha.as_str());
}

#[test]
fn us1_another_remote_is_a_generic_purl_with_its_url() {
    let fx = GitFixture::new();
    let root = two_crates(&fx, "repo", Some("https://git.example.com/waybill-fixture-repo.git"));
    let sha = head(&fx, &root);
    let d = scan(&fx, &root);
    let purl = subject(&d);
    assert!(purl.starts_with(&format!("pkg:generic/waybill-fixture-repo@{sha}?vcs_url=")), "{purl}");
    assert_eq!(spdx2_subject(&d.spdx23)["downloadLocation"], format!("git+https://git.example.com/waybill-fixture-repo.git@{sha}").as_str());
}

#[test]
fn us1_no_remote_names_the_directory() {
    let fx = GitFixture::new();
    let root = two_crates(&fx, "repo", None);
    let sha = head(&fx, &root);
    let d = scan(&fx, &root);
    assert_eq!(subject(&d), format!("pkg:generic/repo@{sha}"));
    assert_eq!(spdx2_subject(&d.spdx23)["downloadLocation"], "NOASSERTION");
    assert_eq!(c339(&d).unwrap()["state"], "clean");
}

#[test]
fn us1_a_modified_file_keeps_the_placeholder_and_says_how() {
    let fx = GitFixture::new();
    let root = two_crates(&fx, "repo", Some("https://github.com/waybill-fixture-org/waybill-fixture-repo.git"));
    let sha = head(&fx, &root);
    write(&root, "a/src/lib.rs", "pub fn changed() {}\n");
    let d = scan(&fx, &root);
    assert_eq!(subject(&d), "pkg:generic/repo@0.0.0");
    assert_eq!(c339(&d), Some(serde_json::json!({"commit": sha, "differences": {"modified": 1}, "state": "modified"})));
    assert_eq!(c69(&d).unwrap()["heuristic"], "synthetic-placeholder");
}

#[test]
fn us1_an_untracked_file_is_a_difference_and_an_ignored_one_is_not() {
    let fx = GitFixture::new();
    let root = two_crates(&fx, "repo", None);
    write(&root, "build.log", "ignored\n");
    write(&root, "target/debug/x", "ignored\n");
    assert_eq!(c339(&scan(&fx, &root)).unwrap()["state"], "clean");
    write(&root, "notes/new.txt", "untracked\n");
    assert_eq!(c339(&scan(&fx, &root)).unwrap()["differences"], serde_json::json!({"untracked": 1}));
}

#[test]
fn us1_repo_and_git_ref_name_the_subject_whatever_the_tree() {
    let fx = GitFixture::new();
    let root = two_crates(&fx, "repo", None);
    write(&root, "a/src/lib.rs", "pub fn changed() {}\n");
    let d = scan_with(&fx, &root, &["--repo", "https://github.com/waybill-fixture-org/other", "--git-ref", "v1.2.3"], &[]);
    assert_eq!(subject(&d), "pkg:github/waybill-fixture-org/other@v1.2.3");
    assert_eq!(c339(&d), Some(serde_json::json!({"state": "operator"})));

    // A plain directory, no `.git`.
    let plain = fx.path("plain");
    crate_at(&plain, "a", "waybill-fixture-a");
    crate_at(&plain, "b", "waybill-fixture-b");
    let d = scan_with(&fx, &plain, &["--repo", "https://github.com/waybill-fixture-org/other", "--git-ref", "v1.2.3"], &[]);
    assert_eq!(subject(&d), "pkg:github/waybill-fixture-org/other@v1.2.3");
    assert_eq!(c339(&d), Some(serde_json::json!({"state": "operator"})));
}

#[test]
fn us1_the_rule_applies_only_where_the_placeholder_would() {
    let fx = GitFixture::new();
    // Below the repository's top: today's placeholder, no C339.
    let root = fx.path("repo");
    crate_at(&root, "sub/a", "waybill-fixture-a");
    crate_at(&root, "sub/b", "waybill-fixture-b");
    commit(&fx, &root, None);
    let d = scan(&fx, &root.join("sub"));
    assert_eq!(subject(&d), "pkg:generic/sub@0.0.0");
    assert_eq!(c339(&d), None);

    // One project: it is the subject. Spec 2010 (#2073): C339 still says
    // which commit was scanned, with no root licence files.
    let one = fx.path("one");
    crate_at(&one, ".", "waybill-fixture-one");
    commit(&fx, &one, None);
    let head = fx.git(&one, &["rev-parse", "HEAD"]);
    let d = scan(&fx, &one);
    assert_eq!(subject(&d), "pkg:cargo/waybill-fixture-one@0.1.0");
    assert_eq!(c339(&d), Some(serde_json::json!({"commit": head, "state": "clean"})));

    // An operator-named subject wins, and C339 is written for it too.
    let named = two_crates(&fx, "named", None);
    let d = scan_with(&fx, &named, &["--root-name", "waybill-fixture-x", "--root-version", "9"], &[]);
    assert_eq!(subject(&d), "pkg:generic/waybill-fixture-x@9");
    assert_eq!(c339(&d).unwrap()["state"], "clean");
}

#[test]
fn us1_a_repository_with_no_commit_is_unverified() {
    let fx = GitFixture::new();
    let root = fx.path("empty");
    crate_at(&root, "a", "waybill-fixture-a");
    crate_at(&root, "b", "waybill-fixture-b");
    fx.git(&root, &["init", "-q"]);
    let d = scan(&fx, &root);
    assert_eq!(subject(&d), "pkg:generic/empty@0.0.0");
    assert_eq!(c339(&d), Some(serde_json::json!({"reason": "no-commit", "state": "unverified"})));
}

// ---------------------------------------------------------------------
// US2: the document states the repository's licence
// ---------------------------------------------------------------------

/// waybill's own `LICENSE`, measured as an exact Apache-2.0 body.
const APACHE: &str = include_str!("../../LICENSE");

const MIT_BODY: &str = "Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the \"Software\"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED \"AS IS\", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
";

/// The subject's declared licence in each format: CycloneDX's ids, names or
/// expression; SPDX 2.3's `licenseDeclared`; SPDX 3's `hasDeclaredLicense`
/// target.
fn subject_licences(d: &Docs) -> [Option<String>; 3] {
    let cdx = d.cdx["metadata"]["component"]["licenses"].as_array().map(|ls| {
        ls.iter()
            .filter_map(|l| {
                l["license"]["id"].as_str().or_else(|| l["license"]["name"].as_str()).or_else(|| l["expression"].as_str())
            })
            .collect::<Vec<_>>()
            .join(" AND ")
    });
    let spdx2 = spdx2_subject(&d.spdx23)["licenseDeclared"].as_str().filter(|s| *s != "NOASSERTION").map(str::to_string);
    let graph = d.spdx3["@graph"].as_array().unwrap();
    let root = spdx3_subject(&d.spdx3)["spdxId"].as_str().unwrap().to_string();
    let spdx3 = graph
        .iter()
        .find(|e| e["relationshipType"] == "hasDeclaredLicense" && e["from"] == root.as_str())
        .and_then(|r| r["to"][0].as_str())
        .and_then(|to| graph.iter().find(|e| e["spdxId"] == to))
        .and_then(|e| e["simplelicensing_licenseExpression"].as_str())
        .map(str::to_string);
    [cdx, spdx2, spdx3]
}

fn licensed(fx: &GitFixture, rel: &str, files: &[(&str, &str)]) -> PathBuf {
    let root = fx.path(rel);
    crate_at(&root, "a", "waybill-fixture-a");
    crate_at(&root, "b", "waybill-fixture-b");
    for (name, body) in files {
        write(&root, name, body);
    }
    commit(fx, &root, None);
    root
}

#[test]
fn us2_an_exact_apache_text_is_the_repositorys_declared_licence() {
    let fx = GitFixture::new();
    let root = licensed(&fx, "repo", &[("LICENSE", APACHE)]);
    let d = scan(&fx, &root);
    let want = Some("Apache-2.0".to_string());
    assert_eq!(subject_licences(&d), [want.clone(), want.clone(), want]);
    assert_eq!(d.cdx["metadata"]["component"]["licenses"][0]["license"]["url"], "LICENSE");
    assert_eq!(c339(&d).unwrap()["licence-files"], serde_json::json!([{"licence": "Apache-2.0", "path": "LICENSE"}]));
    // C263 in SPDX, natively in CycloneDX (above).
    let ann = spdx2_subject(&d.spdx23)["annotations"].to_string();
    assert!(ann.contains("waybill:licence-files") && ann.contains("LICENSE"), "{ann}");
    // The crates still declare nothing.
    for c in d.cdx["components"].as_array().unwrap() {
        assert!(c.get("licenses").is_none(), "{}", c["purl"]);
    }
}

#[test]
fn us2_a_header_or_an_mit_text_with_its_notice_is_identified() {
    let fx = GitFixture::new();
    let header = licensed(&fx, "header", &[("LICENSE.md", "SPDX-License-Identifier: MIT\n\nSee the MIT licence.\n")]);
    assert_eq!(subject_licences(&scan(&fx, &header))[0].as_deref(), Some("MIT"));
    let mit = format!("MIT License\n\nCopyright (c) 2026 waybill-fixture\n\n{MIT_BODY}");
    let text = licensed(&fx, "text", &[("COPYING", &mit)]);
    let d = scan(&fx, &text);
    let want = Some("MIT".to_string());
    assert_eq!(subject_licences(&d), [want.clone(), want.clone(), want]);
}

#[test]
fn us2_a_text_that_is_not_exact_is_a_licenseref_with_its_text() {
    let fx = GitFixture::new();
    let changed = APACHE.replacen("perpetual", "temporary", 1);
    let root = licensed(&fx, "repo", &[("LICENSE", &changed)]);
    let d = scan(&fx, &root);
    let [cdx, spdx2, spdx3] = subject_licences(&d);
    let id = spdx2.clone().unwrap();
    assert!(id.starts_with("LicenseRef-"), "{id}");
    assert_eq!(cdx.as_deref(), Some(id.as_str()));
    assert_eq!(spdx3.as_deref(), Some(id.as_str()));
    assert_eq!(d.cdx["metadata"]["component"]["licenses"][0]["license"]["text"]["content"], changed.as_str());
    let extracted = d.spdx23["hasExtractedLicensingInfos"].as_array().unwrap();
    assert!(extracted.iter().any(|e| e["licenseId"] == id.as_str() && e["extractedText"] == changed.as_str()));
    let graph = d.spdx3["@graph"].as_array().unwrap();
    let custom: Vec<&Value> = graph.iter().filter(|e| e["type"] == "expandedlicensing_CustomLicense").collect();
    assert!(
        custom.iter().any(|e| e["simplelicensing_licenseText"] == changed.as_str()),
        "no CustomLicense carries the file's text: {custom:?}"
    );
}

#[test]
fn us2_several_licence_files_declare_nothing_and_are_listed() {
    let fx = GitFixture::new();
    let root = licensed(&fx, "repo", &[("LICENSE-APACHE", APACHE), ("LICENSE-MIT", MIT_BODY)]);
    let d = scan(&fx, &root);
    assert_eq!(subject_licences(&d), [None, None, None]);
    assert_eq!(
        c339(&d).unwrap()["licence-files"],
        serde_json::json!([{"licence": "Apache-2.0", "path": "LICENSE-APACHE"}, {"licence": "MIT", "path": "LICENSE-MIT"}])
    );
}

#[test]
fn us2_a_project_subject_keeps_its_own_licence_and_a_dirty_tree_none() {
    let fx = GitFixture::new();
    // One crate that declares ISC: it is the subject, and the root file
    // is not its licence.
    let one = fx.path("one");
    write(&one, "Cargo.toml", "[package]\nname = \"waybill-fixture-one\"\nversion = \"0.1.0\"\nedition = \"2021\"\nlicense = \"ISC\"\n");
    write(&one, "src/lib.rs", "");
    write(&one, "LICENSE", APACHE);
    commit(&fx, &one, None);
    let d = scan(&fx, &one);
    assert_eq!(subject(&d), "pkg:cargo/waybill-fixture-one@0.1.0");
    assert_eq!(subject_licences(&d)[1].as_deref(), Some("ISC"));
    // Spec 2010 (#2073, D1): the checkout is recorded, its licence files only
    // where the repository would be the subject.
    let c = c339(&d).unwrap();
    assert_eq!(c["state"], "clean");
    assert!(c.get("licence-files").is_none(), "{c}");

    // Modified: the placeholder, no licence, the file still listed.
    let root = licensed(&fx, "dirty", &[("LICENSE", APACHE)]);
    write(&root, "a/src/lib.rs", "pub fn changed() {}\n");
    let d = scan(&fx, &root);
    assert_eq!(subject_licences(&d), [None, None, None]);
    assert_eq!(c339(&d).unwrap()["licence-files"], serde_json::json!([{"licence": "Apache-2.0", "path": "LICENSE"}]));
}

// ---------------------------------------------------------------------
// US3: files inside a pinned submodule belong to it
// ---------------------------------------------------------------------

fn write_bytes(root: &Path, rel: &str, bytes: &[u8], executable: bool) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(&p, bytes).unwrap();
    #[cfg(unix)]
    if executable {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    #[cfg(not(unix))]
    let _ = executable;
}

/// A submodule repository `rel` holding `files` (path, bytes, executable).
fn sub_repo(fx: &GitFixture, rel: &str, files: &[(&str, Vec<u8>, bool)]) {
    let root = fx.path(rel);
    for (p, b, x) in files {
        write_bytes(&root, p, b, *x);
    }
    commit(fx, &root, None);
}

/// Every CycloneDX component named `name`, with the `purl` of the
/// component it is nested in (`None` at top level).
fn parents_of(cdx: &Value, name: &str) -> Vec<(Option<String>, Value)> {
    fn walk(cs: &Value, parent: Option<&str>, name: &str, out: &mut Vec<(Option<String>, Value)>) {
        for c in cs.as_array().into_iter().flatten() {
            if c["name"] == name {
                out.push((parent.map(str::to_string), c.clone()));
            }
            walk(&c["components"], c["purl"].as_str().or(c["bom-ref"].as_str()), name, out);
        }
    }
    let mut out = Vec::new();
    walk(&cdx["components"], None, name, &mut out);
    out
}

fn orphan_reason(c: &Value) -> Option<String> {
    c["properties"].as_array()?.iter().find(|p| p["name"] == "waybill:orphan-reason")?["value"].as_str().map(str::to_string)
}

fn submodule_tree(fx: &GitFixture) -> PathBuf {
    let elf = common::installed_lib::elf_shared_lib;
    let script = b"#!/bin/sh\necho waybill-fixture\n".to_vec();
    sub_repo(fx, "sub-a", &[("fw/a.so", elf(b"waybill-fixture-a"), false), ("shared.so", elf(b"waybill-fixture-shared"), false), ("run.sh", script, true)]);
    sub_repo(fx, "sub-b", &[("fw/b.so", elf(b"waybill-fixture-b"), false), ("shared.so", elf(b"waybill-fixture-shared"), false)]);
    let top = fx.path("top");
    crate_at(&top, "a", "waybill-fixture-a");
    crate_at(&top, "b", "waybill-fixture-b");
    commit(fx, &top, None);
    fx.add_submodule("top", "sub-a", "hw/a");
    fx.add_submodule("top", "sub-b", "hw/b");
    top
}

#[test]
fn us3_files_a_pinned_submodule_lists_are_contained_in_it() {
    let fx = GitFixture::new();
    let top = submodule_tree(&fx);
    let d = scan(&fx, &top);

    for name in ["a.so", "b.so", "run.sh"] {
        let found = parents_of(&d.cdx, name);
        assert_eq!(found.len(), 1, "{name}: {found:?}");
        let (parent, c) = &found[0];
        let parent = parent.as_deref().unwrap_or_else(|| panic!("{name} is not nested"));
        assert!(parent.starts_with(&format!("pkg:generic/sub-{}@", if name == "b.so" { "b" } else { "a" })), "{name} under {parent}");
        assert_eq!(orphan_reason(c), None, "{name}");
    }
    // In both submodules: one copy under each.
    let shared: Vec<String> = parents_of(&d.cdx, "shared.so").into_iter().map(|(p, _)| p.unwrap_or_default()).collect();
    assert_eq!(shared.len(), 2, "{shared:?}");
    assert!(shared.iter().any(|p| p.starts_with("pkg:generic/sub-a@")) && shared.iter().any(|p| p.starts_with("pkg:generic/sub-b@")), "{shared:?}");

    // SPDX: the containment is a relationship.
    let contains = d.spdx23["relationships"].as_array().unwrap().iter().filter(|r| r["relationshipType"] == "CONTAINS").count();
    assert!(contains >= 4, "{contains} CONTAINS relationships");
    let graph = d.spdx3["@graph"].as_array().unwrap();
    assert!(graph.iter().filter(|e| e["relationshipType"] == "contains").count() >= 2);
}

#[test]
fn us3_an_untracked_file_in_a_submodule_is_not_attributed() {
    let fx = GitFixture::new();
    let top = submodule_tree(&fx);
    write_bytes(&top, "hw/a/build/out.so", &common::installed_lib::elf_shared_lib(b"waybill-fixture-untracked"), false);
    let d = scan(&fx, &top);
    let found = parents_of(&d.cdx, "out.so");
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].0, None, "an untracked file was attributed");
    assert_eq!(orphan_reason(&found[0].1).as_deref(), Some("unowned-binary"));
}

#[test]
fn us3_a_submodule_not_checked_out_changes_nothing_and_nesting_goes_innermost() {
    let fx = GitFixture::new();
    let elf = common::installed_lib::elf_shared_lib;
    sub_repo(&fx, "sub-d", &[("d.so", elf(b"waybill-fixture-d"), false)]);
    sub_repo(&fx, "sub-c", &[("c.so", elf(b"waybill-fixture-c"), false)]);
    fx.add_submodule("sub-c", "sub-d", "inner");
    let top = fx.path("top");
    crate_at(&top, "a", "waybill-fixture-a");
    crate_at(&top, "b", "waybill-fixture-b");
    commit(&fx, &top, None);
    fx.add_submodule("top", "sub-c", "hw/c");
    fx.git(&top, &["submodule", "update", "-q", "--init", "--recursive"]);
    let d = scan(&fx, &top);
    let c = parents_of(&d.cdx, "c.so");
    let dd = parents_of(&d.cdx, "d.so");
    assert!(c[0].0.as_deref().unwrap_or_default().starts_with("pkg:generic/sub-c@"), "{c:?}");
    assert_eq!(dd.len(), 1, "{dd:?}");
    assert!(dd[0].0.as_deref().unwrap_or_default().starts_with("pkg:generic/sub-d@"), "{dd:?}");

    // A fresh clone without `--recurse-submodules`: nothing to list.
    let clone = fx.fresh_clone("top", "clone");
    let d = scan(&fx, &clone);
    assert!(parents_of(&d.cdx, "c.so").is_empty());
}

// ---------------------------------------------------------------------
// US4: a spreadsheet is not an archive the scan failed to open
// ---------------------------------------------------------------------

/// A zip at `root/rel` holding `entries` in order; the first stored when
/// `stored`.
fn zip_at(root: &Path, rel: &str, entries: &[(&str, &[u8])], stored: bool) {
    use std::io::Write;
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    let mut w = zip::ZipWriter::new(std::fs::File::create(&p).unwrap());
    for (i, (n, body)) in entries.iter().enumerate() {
        let method = if stored && i == 0 { zip::CompressionMethod::Stored } else { zip::CompressionMethod::Deflated };
        w.start_file(*n, zip::write::FileOptions::default().compression_method(method)).unwrap();
        w.write_all(body).unwrap();
    }
    w.finish().unwrap();
}

fn not_opened(cdx: &Value) -> Vec<String> {
    let Some(v) = cdx["metadata"]["properties"].as_array().and_then(|ps| ps.iter().find(|p| p["name"] == "waybill:archives-not-opened")) else {
        return Vec::new();
    };
    let list: Value = serde_json::from_str(v["value"].as_str().unwrap()).unwrap();
    list.as_array().unwrap().iter().map(|e| e["path"].as_str().unwrap().to_string()).collect()
}

fn names(cdx: &Value) -> Vec<String> {
    fn walk(cs: &Value, out: &mut Vec<String>) {
        for c in cs.as_array().into_iter().flatten() {
            out.push(c["name"].as_str().unwrap_or_default().to_string());
            walk(&c["components"], out);
        }
    }
    let mut out = Vec::new();
    walk(&cdx["components"], &mut out);
    out
}

fn completeness(d: &Docs) -> (Value, Value) {
    let prop = |n: &str| d.cdx["metadata"]["properties"].as_array().unwrap().iter().find(|p| p["name"] == n).map(|p| p["value"].clone()).unwrap_or(Value::Null);
    (prop("waybill:graph-completeness"), d.cdx["compositions"].clone())
}

#[test]
fn us4_office_and_opendocument_files_are_neither_components_nor_unopened_archives() {
    let fx = GitFixture::new();
    let filler = vec![b'x'; 4096];
    let plain = fx.path("plain");
    crate_at(&plain, ".", "waybill-fixture-one");
    let without = scan(&fx, &plain);

    zip_at(&plain, "docs/plan.xlsx", &[("xl/comments1.xml", &filler), ("xl/workbook.xml", b"<w/>"), ("[Content_Types].xml", b"<t/>")], false);
    zip_at(&plain, "docs/notes.docx", &[("[Content_Types].xml", b"<t/>"), ("word/document.xml", b"<d/>")], false);
    zip_at(&plain, "docs/deck.pptx", &[("[Content_Types].xml", b"<t/>"), ("ppt/presentation.xml", b"<p/>")], false);
    zip_at(&plain, "docs/text.odt", &[("mimetype", b"application/vnd.oasis.opendocument.text"), ("content.xml", b"<c/>")], true);
    let with = scan(&fx, &plain);
    for n in ["plan.xlsx", "notes.docx", "deck.pptx", "text.odt"] {
        assert!(!names(&with.cdx).contains(&n.to_string()), "{n} is a component");
    }
    assert_eq!(not_opened(&with.cdx), Vec::<String>::new());
    assert_eq!(completeness(&with), completeness(&without), "a document changed the completeness claims");

    // Controls: a NuGet package and an EPUB book stay archives the scan
    // did not open.
    zip_at(&plain, "pkg/x.nupkg", &[("_rels/.rels", b"<r/>"), ("x.nuspec", b"<n/>"), ("[Content_Types].xml", b"<t/>")], false);
    zip_at(&plain, "books/x.epub", &[("mimetype", b"application/epub+zip"), ("META-INF/container.xml", b"<c/>")], true);
    let controls = scan(&fx, &plain);
    assert_eq!(not_opened(&controls.cdx), vec!["books/x.epub".to_string(), "pkg/x.nupkg".to_string()]);
    for n in ["x.nupkg", "x.epub"] {
        assert!(names(&controls.cdx).contains(&n.to_string()), "{n}");
    }
}

// ---------------------------------------------------------------------
// US5: a git-sourced crate states its own licence
// ---------------------------------------------------------------------

const DEP_COMMIT: &str = "0123456789abcdef0123456789abcdef01234567";
const DEP_URL: &str = "https://github.com/waybill-fixture-org/waybill-fixture-dep.git";

/// A crate depending on git crates `deps` (name, version) pinned at
/// `DEP_COMMIT`, with a hand-written `Cargo.lock`.
fn git_dep_project(root: &Path, deps: &[(&str, &str)]) {
    write(root, "Cargo.toml", "[package]\nname = \"waybill-fixture-app\"\nversion = \"0.1.0\"\nedition = \"2021\"\n");
    write(root, "src/main.rs", "fn main() {}\n");
    let names: Vec<String> = deps.iter().map(|(n, _)| format!(" \"{n}\",")).collect();
    let mut lock = format!(
        "version = 3\n\n[[package]]\nname = \"waybill-fixture-app\"\nversion = \"0.1.0\"\ndependencies = [\n{}\n]\n",
        names.join("\n")
    );
    for (name, version) in deps {
        lock.push_str(&format!("\n[[package]]\nname = \"{name}\"\nversion = \"{version}\"\nsource = \"git+{DEP_URL}#{DEP_COMMIT}\"\n"));
    }
    write(root, "Cargo.lock", &lock);
}

/// A checkout in the synthetic cargo home: `HEAD` naming `head` through
/// `refs/heads/main` (or `packed-refs` when `packed`), `.cargo-ok` when
/// `ok`, and `files`.
fn cached_checkout(home: &Path, head: &str, packed: bool, ok: bool, files: &[(&str, &str)]) {
    let dir = home.join("git/checkouts/waybill-fixture-dep-0123456789abcdef").join(&DEP_COMMIT[..7]);
    write(&dir, ".git/HEAD", "ref: refs/heads/main\n");
    if packed {
        write(&dir, ".git/packed-refs", &format!("# pack-refs with: peeled fully-peeled sorted\n{head} refs/heads/main\n"));
    } else {
        write(&dir, ".git/refs/heads/main", &format!("{head}\n"));
    }
    if ok {
        write(&dir, ".cargo-ok", "{\"v\":1}");
    }
    for (p, body) in files {
        write(&dir, p, body);
    }
}

fn component<'a>(cdx: &'a Value, name: &str) -> &'a Value {
    cdx["components"].as_array().unwrap().iter().find(|c| c["name"] == name).unwrap_or_else(|| panic!("no {name}"))
}

fn licence_and_mark(d: &Docs, name: &str) -> (Option<String>, Option<Value>) {
    let c = component(&d.cdx, name);
    let licence = c["licenses"].as_array().and_then(|ls| ls.first()).and_then(|l| {
        l["license"]["id"].as_str().or_else(|| l["expression"].as_str()).map(str::to_string)
    });
    let mark = c["properties"]
        .as_array()
        .and_then(|ps| ps.iter().find(|p| p["name"] == "waybill:host-cache-facts"))
        .and_then(|p| serde_json::from_str(p["value"].as_str()?).ok());
    let ex = waybill::parity::extractors::EXTRACTORS.iter().find(|e| e.row_id == "C340").unwrap();
    assert_eq!((ex.cdx)(&d.cdx), (ex.spdx23)(&d.spdx23), "C340: CycloneDX and SPDX 2.3 disagree");
    assert_eq!((ex.cdx)(&d.cdx), (ex.spdx3)(&d.spdx3), "C340: CycloneDX and SPDX 3 disagree");
    (licence, mark)
}

/// Spec 1988 (#2130): the checkout cache is read only under
/// `--cargo-host-cache`.
fn scan_with_home(fx: &GitFixture, root: &Path, home: &Path) -> Docs {
    scan_with(fx, root, &["--cargo-host-cache"], &[("CARGO_HOME", home.to_str().unwrap())])
}

const DEP_MANIFEST_MIT: &str = "[package]\nname = \"waybill-fixture-dep\"\nversion = \"0.2.0\"\nlicense = \"MIT\"\n";

#[test]
fn us5_a_cached_checkout_at_the_pinned_commit_gives_the_licence() {
    let fx = GitFixture::new();
    let root = fx.path("app");
    git_dep_project(&root, &[("waybill-fixture-dep", "0.2.0")]);
    let home = fx.path("cargo-home");
    cached_checkout(&home, DEP_COMMIT, false, true, &[("Cargo.toml", DEP_MANIFEST_MIT)]);
    let (licence, mark) = licence_and_mark(&scan_with_home(&fx, &root, &home), "waybill-fixture-dep");
    assert_eq!(licence.as_deref(), Some("MIT"));
    assert_eq!(mark, Some(serde_json::json!([{"cache": "cargo-git-checkout", "fields": ["licenses"]}])));

    // packed-refs instead of a loose ref.
    let home = fx.path("cargo-home-packed");
    cached_checkout(&home, DEP_COMMIT, true, true, &[("Cargo.toml", DEP_MANIFEST_MIT)]);
    assert_eq!(licence_and_mark(&scan_with_home(&fx, &root, &home), "waybill-fixture-dep").0.as_deref(), Some("MIT"));
}

#[test]
fn us5_workspace_inheritance_and_several_crates_in_one_checkout() {
    let fx = GitFixture::new();
    let root = fx.path("app");
    git_dep_project(&root, &[("waybill-fixture-x", "0.3.0"), ("waybill-fixture-y", "0.3.0")]);
    let home = fx.path("cargo-home");
    cached_checkout(
        &home,
        DEP_COMMIT,
        false,
        true,
        &[
            ("Cargo.toml", "[workspace]\nmembers = [\"crates/*\"]\n\n[workspace.package]\nversion = \"0.3.0\"\nlicense = \"Apache-2.0\"\n"),
            ("crates/x/Cargo.toml", "[package]\nname = \"waybill-fixture-x\"\nversion.workspace = true\nlicense = \"MIT\"\n"),
            ("crates/y/Cargo.toml", "[package]\nname = \"waybill-fixture-y\"\nversion = \"0.3.0\"\nlicense.workspace = true\n"),
        ],
    );
    let d = scan_with_home(&fx, &root, &home);
    assert_eq!(licence_and_mark(&d, "waybill-fixture-x").0.as_deref(), Some("MIT"));
    assert_eq!(licence_and_mark(&d, "waybill-fixture-y").0.as_deref(), Some("Apache-2.0"));
}

#[test]
fn us5_no_licence_without_proof_of_the_commit() {
    let fx = GitFixture::new();
    let root = fx.path("app");
    git_dep_project(&root, &[("waybill-fixture-dep", "0.2.0")]);
    let none = (None, None);

    // Another commit with the same short prefix: a fork, or another pin.
    let home = fx.path("other-commit");
    cached_checkout(&home, "0123456789ffffffffffffffffffffffffffffff", false, true, &[("Cargo.toml", DEP_MANIFEST_MIT)]);
    assert_eq!(licence_and_mark(&scan_with_home(&fx, &root, &home), "waybill-fixture-dep"), none);

    // An incomplete checkout.
    let home = fx.path("not-ok");
    cached_checkout(&home, DEP_COMMIT, false, false, &[("Cargo.toml", DEP_MANIFEST_MIT)]);
    assert_eq!(licence_and_mark(&scan_with_home(&fx, &root, &home), "waybill-fixture-dep"), none);

    // No cache at all.
    let home = fx.path("empty-home");
    std::fs::create_dir_all(&home).unwrap();
    assert_eq!(licence_and_mark(&scan_with_home(&fx, &root, &home), "waybill-fixture-dep"), none);

    // A manifest that declares nothing.
    let home = fx.path("undeclared");
    cached_checkout(&home, DEP_COMMIT, false, true, &[("Cargo.toml", "[package]\nname = \"waybill-fixture-dep\"\nversion = \"0.2.0\"\n")]);
    assert_eq!(licence_and_mark(&scan_with_home(&fx, &root, &home), "waybill-fixture-dep"), none);
}

#[test]
fn us3_a_file_also_outside_every_submodule_is_not_contained() {
    let fx = GitFixture::new();
    let bytes = common::installed_lib::elf_shared_lib(b"waybill-fixture-dup");
    sub_repo(&fx, "sub-a", &[("fw/dup.so", bytes.clone(), false)]);
    let top = fx.path("top");
    crate_at(&top, "a", "waybill-fixture-a");
    crate_at(&top, "b", "waybill-fixture-b");
    write_bytes(&top, "tools/dup.so", &bytes, false);
    commit(&fx, &top, None);
    fx.add_submodule("top", "sub-a", "hw/a");
    let d = scan(&fx, &top);
    // One component holds both copies: one path the submodule lists, one
    // it does not. Containment needs every path, so it stays top-level.
    let found = parents_of(&d.cdx, "dup.so");
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].0, None, "a file the superproject also holds was given to the submodule");
}

#[test]
fn us5_an_image_scan_takes_nothing_from_the_hosts_cache() {
    use common::synthetic_image::{build_synthetic_image, ImageFile};
    let fx = GitFixture::new();
    let home = fx.path("cargo-home");
    cached_checkout(&home, DEP_COMMIT, false, true, &[("Cargo.toml", DEP_MANIFEST_MIT)]);
    let lock = format!(
        "version = 3\n\n[[package]]\nname = \"waybill-fixture-app\"\nversion = \"0.1.0\"\ndependencies = [\n \"waybill-fixture-dep\",\n]\n\n[[package]]\nname = \"waybill-fixture-dep\"\nversion = \"0.2.0\"\nsource = \"git+{DEP_URL}#{DEP_COMMIT}\"\n"
    );
    let (_keep, tar) = build_synthetic_image(&[
        ImageFile { path: "app/Cargo.toml", content: b"[package]\nname = \"waybill-fixture-app\"\nversion = \"0.1.0\"\nedition = \"2021\"\n".to_vec() },
        ImageFile { path: "app/Cargo.lock", content: lock.into_bytes() },
        ImageFile { path: "app/src/main.rs", content: b"fn main() {}\n".to_vec() },
    ]);
    let out = tempfile::tempdir().unwrap();
    let cdx_path = out.path().join("o.cdx.json");
    let o = Command::new(common::bin())
        .env("HOME", fx.home())
        .env("CARGO_HOME", &home)
        .env("NO_COLOR", "1")
        .args(["--offline", "sbom", "scan", "--image"])
        .arg(&tar)
        .arg("--output")
        .arg(&cdx_path)
        .output()
        .unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let cdx: Value = serde_json::from_slice(&std::fs::read(&cdx_path).unwrap()).unwrap();
    // The crate is in the document (so the check below is not vacuous),
    // and carries nothing from the host's cache: the image's crates are not
    // the host's.
    let dep = component(&cdx, "waybill-fixture-dep");
    assert!(dep.get("licenses").is_none(), "{dep}");
    assert!(!dep.to_string().contains("waybill:host-cache-facts"), "{dep}");
}
