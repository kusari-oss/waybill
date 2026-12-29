//! Spec 1978: a component's identity names a real package, or the document
//! says it could not name one (#2049, #2036, #2045, #2037, #2038).
//!
//! Every tree is written here, except the JavaScript lockfiles under
//! `tests/fixtures/truthful_identities/`, which npm, yarn, pnpm and bun wrote
//! themselves (names then made synthetic). Each scan is offline with an empty
//! `HOME`, and runs with spec 1975's check that the scan root is unchanged.
#![allow(clippy::unwrap_used)]

use crate::common;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

const C151: &str = "waybill:unresolved-reason";
const C341: &str = "waybill:unnamed-declarations";
const C342: &str = "waybill:template-manifests";

struct Docs {
    cdx: Value,
    spdx23: Value,
    spdx3: Value,
    stderr: String,
}

/// Scan `root` into three formats written outside it, with an empty `HOME`.
fn scan_with(root: &Path, extra: &[&str], home: Option<&Path>) -> Docs {
    let out = tempfile::tempdir().unwrap();
    let empty_home = tempfile::tempdir().unwrap();
    let home = home.unwrap_or(empty_home.path());
    let files = [out.path().join("o.cdx.json"), out.path().join("o.spdx.json"), out.path().join("o.spdx3.json")];
    let o = Command::new(common::bin())
        .env("HOME", home)
        .env("GOMODCACHE", home)
        .env("GOPATH", home)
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
        .args(extra)
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&o.stderr).into_owned();
    assert!(o.status.success(), "scan of {} failed ({:?}): {stderr}", root.display(), o.status.code());
    let read = |p: &Path| serde_json::from_slice::<Value>(&std::fs::read(p).unwrap()).unwrap();
    Docs { cdx: read(&files[0]), spdx23: read(&files[1]), spdx3: read(&files[2]), stderr }
}

fn scan(root: &Path) -> Docs {
    scan_with(root, &[], None)
}

fn write(root: &Path, rel: &str, body: &str) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, body).unwrap();
}

fn fixture(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/truthful_identities").join(rel)
}

/// Copy a committed fixture directory into a fresh temporary tree.
fn copy_fixture(rel: &str) -> tempfile::TempDir {
    let dst = tempfile::tempdir().unwrap();
    copy_dir(&fixture(rel), dst.path());
    dst
}

fn copy_dir(src: &Path, dst: &Path) {
    for e in std::fs::read_dir(src).unwrap() {
        let e = e.unwrap();
        let to = dst.join(e.file_name());
        if e.file_type().unwrap().is_dir() {
            std::fs::create_dir_all(&to).unwrap();
            copy_dir(&e.path(), &to);
        } else {
            std::fs::copy(e.path(), &to).unwrap();
        }
    }
}

fn walk(cs: &Value) -> Vec<&Value> {
    let mut out = Vec::new();
    for c in cs.as_array().into_iter().flatten() {
        out.push(c);
        out.extend(walk(&c["components"]));
    }
    out
}

/// Every CycloneDX component, the subject included.
fn cdx_components(cdx: &Value) -> Vec<&Value> {
    let mut all = walk(&cdx["components"]);
    if cdx["metadata"]["component"].is_object() {
        all.push(&cdx["metadata"]["component"]);
    }
    all
}

fn property<'a>(c: &'a Value, key: &str) -> Option<&'a str> {
    c["properties"].as_array()?.iter().find(|p| p["name"] == key)?["value"].as_str()
}

/// The package URLs of each format: CycloneDX, SPDX 2.3, SPDX 3.
fn purls(d: &Docs) -> [BTreeSet<String>; 3] {
    let cdx = cdx_components(&d.cdx).iter().filter_map(|c| c["purl"].as_str()).map(str::to_string).collect();
    let spdx2 = d.spdx23["packages"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|p| p["externalRefs"].as_array().into_iter().flatten())
        .filter(|r| r["referenceType"] == "purl")
        .filter_map(|r| r["referenceLocator"].as_str())
        .map(str::to_string)
        .collect();
    let spdx3 = d.spdx3["@graph"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|e| e["software_packageUrl"].as_str())
        .map(str::to_string)
        .collect();
    [cdx, spdx2, spdx3]
}

/// Assert `purl` is in all three formats.
fn assert_in_all(d: &Docs, purl: &str) {
    for (i, set) in purls(d).iter().enumerate() {
        assert!(set.contains(purl), "{purl} missing from format {i}: {set:#?}");
    }
}

/// The one CycloneDX component whose package URL starts with `prefix`.
fn component<'a>(cdx: &'a Value, prefix: &str) -> &'a Value {
    let found: Vec<&Value> =
        cdx_components(cdx).into_iter().filter(|c| c["purl"].as_str().is_some_and(|p| p.starts_with(prefix))).collect();
    assert_eq!(found.len(), 1, "expected one component starting {prefix}: {:#?}", found.iter().map(|c| &c["purl"]).collect::<Vec<_>>());
    found[0]
}

/// A document-scope row in CycloneDX `metadata.properties`, parsed.
fn doc_row(cdx: &Value, key: &str) -> Option<Value> {
    let v = cdx["metadata"]["properties"].as_array()?.iter().find(|p| p["name"] == key)?["value"].as_str()?;
    Some(serde_json::from_str(v).unwrap())
}

/// The value of a document-scope row in each SPDX format's annotations.
fn spdx_doc_rows(d: &Docs, key: &str) -> [Option<Value>; 2] {
    let parse = |s: &str| -> Option<Value> {
        let env: Value = serde_json::from_str(s).ok()?;
        (env["field"] == key).then(|| env["value"].clone())
    };
    let two = d.spdx23["annotations"].as_array().into_iter().flatten().find_map(|a| parse(a["comment"].as_str()?));
    let three = d.spdx3["@graph"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|e| e["type"] == "Annotation")
        .find_map(|e| parse(e["statement"].as_str()?));
    [two, three]
}

/// A document-scope row, with the same value in all three formats.
fn doc_row_all(d: &Docs, key: &str) -> Option<Value> {
    let cdx = doc_row(&d.cdx, key);
    let [two, three] = spdx_doc_rows(d, key);
    assert_eq!(cdx, two, "{key}: CycloneDX and SPDX 2.3 disagree");
    assert_eq!(cdx, three, "{key}: CycloneDX and SPDX 3 disagree");
    cdx
}

/// The registry claims a component carries: supplier and registry references.
fn registry_claims(c: &Value) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(s) = c["supplier"]["name"].as_str() {
        out.push(format!("supplier {s}"));
    }
    for r in c["externalReferences"].as_array().into_iter().flatten() {
        let url = r["url"].as_str().unwrap_or_default();
        if ["registry.npmjs.org", "pypi.org", "crates.io", "pub.dev"].iter().any(|h| url.contains(h)) {
            out.push(format!("{} {url}", r["type"]));
        }
    }
    out
}

mod us1 {
    //! #2049: every requirements line names its own package, or is recorded.
    use super::*;

    const SHA: &str = "0123456789abcdef0123456789abcdef01234567";

    /// A tree with no root project: two local projects, and a root
    /// `requirements.txt` holding one line of every kind.
    fn lines_tree() -> tempfile::TempDir {
        let t = tempfile::tempdir().unwrap();
        let r = t.path();
        write(r, "libs/alpha/pyproject.toml", "[project]\nname = \"waybill-fixture-alpha\"\nversion = \"1.0.0\"\n");
        write(r, "libs/beta/pyproject.toml", "[project]\nname = \"waybill-fixture-beta\"\nversion = \"2.0.0\"\n");
        write(r, "notaproject/README", "not a project\n");
        write(
            r,
            "requirements.txt",
            &format!(
                "./libs/alpha\n\
                 ./libs/beta\n\
                 git+https://github.com/example/waybill-fixture-gitpkg.git@v1.0\n\
                 git+https://github.com/example/waybill-fixture-egg.git@v2.0#egg=waybill-fixture-egg\n\
                 waybill-fixture-named @ git+https://github.com/example/waybill-fixture-named.git@{SHA}\n\
                 https://example.com/dist/waybill_fixture_wheel-2.1.0-py3-none-any.whl\n\
                 waybill-fixture-sdist @ https://example.com/dist/waybill_fixture_sdist-3.0.0.tar.gz\n\
                 ./notaproject\n\
                 ../waybill-fixture-outside\n\
                 https://example.com/dist/README.txt\n"
            ),
        );
        // The same repository at the same ref, from a second file.
        write(r, "requirements-dev.txt", "git+https://github.com/example/waybill-fixture-gitpkg.git@v1.0\n");
        t
    }

    fn us1_no_line_is_named_unknown(d: &Docs) {
        for (i, set) in purls(d).iter().enumerate() {
            assert!(!set.iter().any(|p| p.starts_with("pkg:pypi/unknown")), "format {i}: {set:#?}");
        }
    }

    fn us1_a_path_line_to_a_scanned_project_is_that_project(d: &Docs) {
        let alpha = component(&d.cdx, "pkg:pypi/waybill-fixture-alpha");
        assert_eq!(alpha["purl"], "pkg:pypi/waybill-fixture-alpha@1.0.0");
        assert_eq!(property(alpha, "waybill:component-role"), Some("main-module"), "{alpha}");
        assert_ne!(property(alpha, "waybill:source-type"), Some("local"), "the requirement must not relabel the project: {alpha}");
        assert_in_all(d, "pkg:pypi/waybill-fixture-beta@2.0.0");
    }

    fn us1_an_unnamed_vcs_line_is_its_repository(d: &Docs) {
        let c = component(&d.cdx, "pkg:github/example/waybill-fixture-gitpkg");
        assert_eq!(c["purl"], "pkg:github/example/waybill-fixture-gitpkg@v1.0");
        assert_eq!(property(c, C151), Some("distribution name not in the requirement"), "{c}");
        assert!(registry_claims(c).is_empty(), "{c}");
        assert_in_all(d, "pkg:github/example/waybill-fixture-gitpkg@v1.0");
    }

    fn us1_a_named_vcs_line_keeps_its_ref_out_of_the_version(d: &Docs) {
        for (name, rf) in [("waybill-fixture-egg", "v2.0"), ("waybill-fixture-named", SHA)] {
            let c = component(&d.cdx, &format!("pkg:pypi/{name}"));
            let purl = c["purl"].as_str().unwrap();
            assert!(purl.starts_with(&format!("pkg:pypi/{name}?vcs_url=")), "{purl}");
            assert!(purl.contains(&format!("waybill-fixture-{}.git%40{rf}", name.trim_start_matches("waybill-fixture-"))), "{purl}");
            assert!(c["version"].is_null(), "a ref is not a version: {c}");
            assert!(c["cpe"].is_null(), "no CPE from a ref: {c}");
            assert!(registry_claims(c).is_empty(), "{c}");
            assert_in_all(d, purl);
        }
    }

    fn us1_archive_urls_are_named_by_their_filename(d: &Docs) {
        for (prefix, version, url) in [
            ("pkg:pypi/waybill-fixture-wheel@2.1.0?download_url=", "2.1.0", "https://example.com/dist/waybill_fixture_wheel-2.1.0-py3-none-any.whl"),
            ("pkg:pypi/waybill-fixture-sdist@3.0.0?download_url=", "3.0.0", "https://example.com/dist/waybill_fixture_sdist-3.0.0.tar.gz"),
        ] {
            let c = component(&d.cdx, prefix);
            assert_eq!(c["version"], version);
            assert!(registry_claims(c).is_empty(), "{c}");
            let distribution = c["externalReferences"].as_array().into_iter().flatten().any(|r| r["type"] == "distribution" && r["url"] == url);
            assert!(distribution, "the download location is the URL: {c}");
            assert_in_all(d, c["purl"].as_str().unwrap());
        }
    }

    fn us1_unnameable_lines_are_recorded(d: &Docs) {
        let row = doc_row_all(d, C341).expect("C341");
        let items: Vec<(String, String, String)> = row
            .as_array()
            .unwrap()
            .iter()
            .map(|i| (i["file"].as_str().unwrap().into(), i["declaration"].as_str().unwrap().into(), i["reason"].as_str().unwrap().into()))
            .collect();
        assert_eq!(
            items,
            [
                ("requirements.txt".to_string(), "../waybill-fixture-outside".to_string(), "path-outside-scan-root".to_string()),
                ("requirements.txt".into(), "./notaproject".into(), "path-not-a-project".into()),
                ("requirements.txt".into(), "https://example.com/dist/README.txt".into(), "url-not-a-distribution".into()),
            ]
        );
    }

    fn us1_two_lines_naming_one_package_give_one_component(d: &Docs) {
        let n = cdx_components(&d.cdx)
            .iter()
            .filter(|c| c["purl"].as_str().is_some_and(|p| p.starts_with("pkg:github/example/waybill-fixture-gitpkg")))
            .count();
        assert_eq!(n, 1);
    }

    /// Spec 2022: the checks above, each formerly its own test scanning
    /// `lines_tree()`, run against one scan; a failure names every check that
    /// failed.
    #[test]
    fn us1_the_shared_scan_passes_every_check() {
        let t = lines_tree();
        let d = scan(t.path());
        crate::common::checks::run(
            &d,
            &[
                ("us1_no_line_is_named_unknown", us1_no_line_is_named_unknown),
                ("us1_a_path_line_to_a_scanned_project_is_that_project", us1_a_path_line_to_a_scanned_project_is_that_project),
                ("us1_an_unnamed_vcs_line_is_its_repository", us1_an_unnamed_vcs_line_is_its_repository),
                ("us1_a_named_vcs_line_keeps_its_ref_out_of_the_version", us1_a_named_vcs_line_keeps_its_ref_out_of_the_version),
                ("us1_archive_urls_are_named_by_their_filename", us1_archive_urls_are_named_by_their_filename),
                ("us1_unnameable_lines_are_recorded", us1_unnameable_lines_are_recorded),
                ("us1_two_lines_naming_one_package_give_one_component", us1_two_lines_naming_one_package_give_one_component),
            ],
        );
    }

    /// A nested project's requirements file names a sibling project: the
    /// owner depends on it, and the sibling keeps its own fields (FR-001).
    #[test]
    fn us1_a_path_line_from_a_project_is_an_edge_to_the_other_project() {
        let t = tempfile::tempdir().unwrap();
        let r = t.path();
        write(r, "libs/alpha/pyproject.toml", "[project]\nname = \"waybill-fixture-alpha\"\nversion = \"1.0.0\"\n");
        write(r, "apps/web/pyproject.toml", "[project]\nname = \"waybill-fixture-web\"\nversion = \"0.2.0\"\n");
        write(r, "apps/web/requirements.txt", "../../libs/alpha\n");
        let d = scan(r);
        let web = component(&d.cdx, "pkg:pypi/waybill-fixture-web")["bom-ref"].as_str().unwrap().to_string();
        let alpha = component(&d.cdx, "pkg:pypi/waybill-fixture-alpha");
        assert_eq!(property(alpha, "waybill:component-role"), Some("main-module"));
        assert_ne!(property(alpha, "waybill:source-type"), Some("local"), "{alpha}");
        let edge = d.cdx["dependencies"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|e| e["ref"] == web.as_str() && e["dependsOn"].as_array().into_iter().flatten().any(|x| *x == alpha["bom-ref"]));
        assert!(edge, "web depends on alpha: {}", d.cdx["dependencies"]);
    }

    /// A root project whose own requirements files name it: `.` beside it and
    /// `..` from `requirements/base.txt` (analysis U1).
    #[test]
    fn us1_a_line_naming_its_own_project_gives_nothing() {
        let t = tempfile::tempdir().unwrap();
        let r = t.path();
        write(r, "pyproject.toml", "[project]\nname = \"waybill-fixture-root\"\nversion = \"0.5.0\"\n");
        write(r, "requirements.txt", "-i https://pypi.example.invalid/simple\n.\n");
        write(r, "requirements/base.txt", "..\n");
        let d = scan(r);
        let n = cdx_components(&d.cdx)
            .iter()
            .filter(|c| c["purl"].as_str().is_some_and(|p| p.starts_with("pkg:pypi/waybill-fixture-root")))
            .count();
        assert_eq!(n, 1, "the project once, as itself");
        for (i, set) in purls(&d).iter().enumerate() {
            assert!(!set.iter().any(|p| p.starts_with("pkg:pypi/unknown")), "format {i}");
        }
        let root_ref = cdx_components(&d.cdx)
            .into_iter()
            .find(|c| c["purl"].as_str().is_some_and(|p| p.starts_with("pkg:pypi/waybill-fixture-root")))
            .and_then(|c| c["bom-ref"].as_str())
            .unwrap()
            .to_string();
        let self_edge = d.cdx["dependencies"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|e| e["ref"] == root_ref.as_str() && e["dependsOn"].as_array().into_iter().flatten().any(|x| x == root_ref.as_str()));
        assert!(!self_edge, "no self-edge");
        assert!(doc_row(&d.cdx, C341).is_none(), "nothing unnamed");
    }

    /// The line names its own project even when that project's
    /// `pyproject.toml` names nothing, so it is dropped, not recorded as a
    /// path that is not a project (found by mutation p5: a named project is
    /// also skipped by the edge's own-name check, so only this case tells
    /// the two rules apart).
    #[test]
    fn us1_a_line_naming_its_own_nameless_project_gives_nothing() {
        let t = tempfile::tempdir().unwrap();
        let r = t.path();
        write(r, "pyproject.toml", "[build-system]\nrequires = [\"setuptools\"]\n");
        write(r, "requirements.txt", ".\n");
        let d = scan(r);
        assert!(doc_row_all(&d, C341).is_none(), "nothing unnamed");
        for (i, set) in purls(&d).iter().enumerate() {
            assert!(!set.iter().any(|p| p.starts_with("pkg:pypi/unknown")), "format {i}");
        }
    }
}

mod us2 {
    //! #2037: a git or local dependency is not presented as a registry
    //! package, in lockfiles npm, yarn, pnpm and bun wrote themselves.
    use super::*;

    const SHA: &str = "ba9a4473850cb367936417e97f1f2191b7cc67dd";

    fn components_named<'a>(cdx: &'a Value, name: &str) -> Vec<&'a Value> {
        cdx_components(cdx).into_iter().filter(|c| c["name"] == name).collect()
    }

    /// The git dependency, for each tool: `vcs_url` names the repository
    /// and commit, the version is the lock's (bun records none), and no
    /// registry claim is made.
    fn us2_a_git_dependency_carries_its_repository_and_commit(scans: &Tools) {
        for (tool, version, commit) in [("npm", Some("5.0.0"), SHA), ("yarn", Some("5.0.0"), SHA), ("pnpm", Some("5.0.0"), SHA), ("bun", None, "ba9a447")] {
            let d = scans.of(tool);
            let gits = components_named(&d.cdx, "waybill-fixture-gitdep");
            assert_eq!(gits.len(), 1, "{tool}: {gits:#?}");
            let c = gits[0];
            let purl = c["purl"].as_str().unwrap();
            let want = match version {
                Some(v) => format!("pkg:npm/waybill-fixture-gitdep@{v}?vcs_url="),
                None => "pkg:npm/waybill-fixture-gitdep?vcs_url=".to_string(),
            };
            assert!(purl.starts_with(&want), "{tool}: {purl}");
            let vcs = waybill_common::types::purl::Purl::new(purl).unwrap().qualifier("vcs_url").unwrap();
            assert!(vcs.contains("waybill-fixture-org/waybill-fixture-gitdep") && vcs.ends_with(&format!("@{commit}")), "{tool}: {vcs}");
            assert!(registry_claims(c).is_empty(), "{tool}: {c}");
            assert_in_all(d, purl);
        }
    }

    /// The `file:` dependency is the project it names, once (pnpm and bun
    /// listed it twice); the registry dependency is unchanged.
    fn us2_a_local_dependency_is_its_project_and_the_registry_one_is_unchanged(scans: &Tools) {
        for tool in ["npm", "yarn", "pnpm", "bun"] {
            let d = scans.of(tool);
            let locals = components_named(&d.cdx, "waybill-fixture-local");
            assert_eq!(locals.len(), 1, "{tool}: {locals:#?}");
            assert_eq!(locals[0]["purl"], "pkg:npm/waybill-fixture-local@0.3.0", "{tool}");
            let reg = component(&d.cdx, "pkg:npm/waybill-fixture-registry");
            assert_eq!(reg["purl"], "pkg:npm/waybill-fixture-registry@7.0.0", "{tool}");
            assert!(!registry_claims(reg).is_empty(), "{tool}: control, a registry package keeps its claims");
        }
    }

    /// No component of any tool's lockfile has a specifier as its version.
    fn us2_no_specifier_is_a_version(scans: &Tools) {
        for tool in ["npm", "yarn", "pnpm", "bun"] {
            let d = scans.of(tool);
            for c in cdx_components(&d.cdx) {
                let v = c["version"].as_str().unwrap_or_default();
                assert!(!(v.contains(':') || v.contains('/') || v.contains('#')), "{tool}: {v} in {}", c["purl"]);
            }
        }
    }

    /// Each tool's committed lockfile fixture, scanned once.
    struct Tools(Vec<(&'static str, Docs)>);

    impl Tools {
        fn of(&self, tool: &str) -> &Docs {
            &self.0.iter().find(|(t, _)| *t == tool).unwrap_or_else(|| panic!("no shared scan of {tool}")).1
        }
    }

    /// Spec 2022: the checks above, each formerly its own test scanning every
    /// tool's fixture, run against one scan of each; a failure names every check
    /// that failed.
    #[test]
    fn us2_the_shared_scans_pass_every_check() {
        let scans = Tools(["npm", "yarn", "pnpm", "bun"].into_iter().map(|tool| (tool, scan(copy_fixture(tool).path()))).collect());
        crate::common::checks::run(
            &scans,
            &[
                ("us2_a_git_dependency_carries_its_repository_and_commit", us2_a_git_dependency_carries_its_repository_and_commit),
                ("us2_a_local_dependency_is_its_project_and_the_registry_one_is_unchanged", us2_a_local_dependency_is_its_project_and_the_registry_one_is_unchanged),
                ("us2_no_specifier_is_a_version", us2_no_specifier_is_a_version),
            ],
        );
    }

    /// yarn Berry's protocols (the committed spec 1271 fixture).
    #[test]
    fn us2_yarn_berry_protocols() {
        let t = tempfile::tempdir().unwrap();
        copy_dir(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/yarn_lock/dev_scope_protocols"), t.path());
        let d = scan(t.path());
        let filed = component(&d.cdx, "pkg:npm/waybill-fixture-filed");
        assert_eq!(filed["purl"], "pkg:npm/waybill-fixture-filed@1.0.0");
        assert!(registry_claims(filed).is_empty(), "{filed}");
        for name in ["waybill-fixture-linked", "waybill-fixture-portal"] {
            let c = component(&d.cdx, &format!("pkg:npm/{name}"));
            assert_eq!(c["purl"], format!("pkg:npm/{name}"), "0.0.0-use.local is no version");
            assert!(registry_claims(c).is_empty(), "{c}");
        }
        let siblings = components_named(&d.cdx, "waybill-fixture-sibling");
        assert_eq!(siblings.len(), 1, "the workspace member once, as its project: {siblings:#?}");
        assert_eq!(siblings[0]["purl"], "pkg:npm/waybill-fixture-sibling@1.0.0");
        assert_eq!(component(&d.cdx, "pkg:npm/waybill-fixture-patched")["purl"], "pkg:npm/waybill-fixture-patched@1.0.0");
        assert_eq!(component(&d.cdx, "pkg:npm/waybill-fixture-runtime")["purl"], "pkg:npm/waybill-fixture-runtime@1.0.0");
        for c in cdx_components(&d.cdx) {
            assert_ne!(c["version"], "0.0.0-use.local", "{}", c["purl"]);
        }
    }
}

mod us3 {
    //! #2036: a Gradle version is a version, not a variable's name.
    use super::*;

    const G: &str = "org.waybillfixture";

    /// A one-project Groovy build declaring `dep` as `implementation "<G>:<artifact>:<ref>"`.
    fn groovy(root: &Path, head: &str, artifact: &str, reference: &str) {
        write(root, "build.gradle", &format!("plugins {{ id 'java-library' }}\n{head}\ndependencies {{\n    implementation \"{G}:{artifact}:{reference}\"\n}}\n"));
    }

    fn version_of(d: &Docs, artifact: &str) -> String {
        let c = component(&d.cdx, &format!("pkg:maven/{G}/{artifact}"));
        let purl = c["purl"].as_str().unwrap();
        assert!(!purl.contains('$') && !c["version"].as_str().unwrap_or_default().contains('$'), "{c}");
        assert!(!c["cpe"].as_str().unwrap_or_default().contains('$'), "{c}");
        c["version"].as_str().unwrap_or_default().to_string()
    }

    #[test]
    fn us3_each_groovy_definition_form() {
        for (head, reference) in [
            ("def v = \"1.1\"", "$v"),
            ("ext.v = \"1.1\"", "${v}"),
            ("ext { v = '1.1' }", "$v"),
            ("ext[\"v\"] = \"1.1\"", "$v"),
        ] {
            let t = tempfile::tempdir().unwrap();
            groovy(t.path(), head, "waybill-fixture-g", reference);
            let d = scan(t.path());
            assert_eq!(version_of(&d, "waybill-fixture-g"), "1.1", "{head}");
            assert_in_all(&d, &format!("pkg:maven/{G}/waybill-fixture-g@1.1"));
        }
    }

    #[test]
    fn us3_a_root_buildscript_ext_reaches_a_subproject() {
        let t = tempfile::tempdir().unwrap();
        let r = t.path();
        write(r, "settings.gradle", "include ':app'\n");
        write(r, "build.gradle", "buildscript { ext.fixture_version = \"4.5.6\" }\nallprojects { repositories { mavenCentral() } }\n");
        write(r, "app/build.gradle", &format!("plugins {{ id 'java-library' }}\ndependencies {{\n    implementation \"{G}:waybill-fixture-root:$fixture_version\"\n}}\n"));
        let d = scan(r);
        assert_eq!(version_of(&d, "waybill-fixture-root"), "4.5.6");
    }

    #[test]
    fn us3_gradle_properties_nearest_first() {
        let t = tempfile::tempdir().unwrap();
        let r = t.path();
        write(r, "settings.gradle", "include ':app'\n");
        write(r, "gradle.properties", "fixtureVersion=1.0\n");
        write(r, "app/gradle.properties", "fixtureVersion=2.0\n");
        write(r, "app/build.gradle", &format!("plugins {{ id 'java-library' }}\ndependencies {{\n    implementation \"{G}:waybill-fixture-p:$fixtureVersion\"\n}}\n"));
        let d = scan(r);
        assert_eq!(version_of(&d, "waybill-fixture-p"), "2.0", "the project's own gradle.properties wins");
    }

    #[test]
    fn us3_kotlin_dsl_forms() {
        let t = tempfile::tempdir().unwrap();
        let r = t.path();
        write(r, "gradle.properties", "otherVersion=7.8.9\n");
        write(
            r,
            "build.gradle.kts",
            &format!("plugins {{ `java-library` }}\nval fixtureVersion = \"3.4.5\"\nextra[\"third\"] = \"6.6\"\ndependencies {{\n    implementation(\"{G}:waybill-fixture-k1:$fixtureVersion\")\n    implementation(\"{G}:waybill-fixture-k2:${{property(\"otherVersion\")}}\")\n    implementation(\"{G}:waybill-fixture-k3:${{extra[\"third\"]}}\")\n}}\n"),
        );
        let d = scan(r);
        assert_eq!(version_of(&d, "waybill-fixture-k1"), "3.4.5");
        assert_eq!(version_of(&d, "waybill-fixture-k2"), "7.8.9", "the property() form, which gave no component before");
        assert_eq!(version_of(&d, "waybill-fixture-k3"), "6.6");
    }

    /// The order Gradle 8.10.2 resolves a name in
    /// (`measurements/gradle_order_probe.sh`): a subproject's own build
    /// file, its `gradle.properties`, the root's `gradle.properties`, the
    /// root build file.
    #[test]
    fn us3_the_order_is_gradles() {
        let t = tempfile::tempdir().unwrap();
        let r = t.path();
        write(r, "settings.gradle", "include ':app'\n");
        write(r, "gradle.properties", "rootBoth=1.0\n");
        write(r, "build.gradle", "ext.rootBoth = '2.0'\n");
        write(r, "app/gradle.properties", "appBoth=4.0\n");
        write(
            r,
            "app/build.gradle",
            &format!("plugins {{ id 'java-library' }}\next.appBoth = '3.0'\ndependencies {{\n    implementation \"{G}:waybill-fixture-a:$appBoth\"\n    implementation \"{G}:waybill-fixture-r:$rootBoth\"\n}}\n"),
        );
        let d = scan(r);
        assert_eq!(version_of(&d, "waybill-fixture-a"), "3.0", "the build file's ext over its gradle.properties");
        assert_eq!(version_of(&d, "waybill-fixture-r"), "1.0", "the root's gradle.properties over the root build file's ext");
    }

    #[test]
    fn us3_an_undefined_kotlin_version_is_versionless_with_its_reason() {
        let t = tempfile::tempdir().unwrap();
        write(
            t.path(),
            "build.gradle.kts",
            &format!("plugins {{ `java-library` }}\ndependencies {{\n    implementation(\"{G}:waybill-fixture-ku:$nowhereVersion\")\n}}\n"),
        );
        let d = scan(t.path());
        let c = component(&d.cdx, &format!("pkg:maven/{G}/waybill-fixture-ku"));
        assert_eq!(c["purl"], format!("pkg:maven/{G}/waybill-fixture-ku"));
        assert!(c["version"].is_null() || c["version"] == "", "{c}");
        assert_eq!(property(c, C151), Some("Gradle variable nowhereVersion has no literal definition"));
    }

    #[test]
    fn us3_an_undefined_version_is_versionless_with_its_reason() {
        let t = tempfile::tempdir().unwrap();
        groovy(t.path(), "", "waybill-fixture-u", "$nowhere_version");
        let d = scan(t.path());
        let c = component(&d.cdx, &format!("pkg:maven/{G}/waybill-fixture-u"));
        assert_eq!(c["purl"], format!("pkg:maven/{G}/waybill-fixture-u"));
        assert!(c["version"].is_null() || c["version"] == "", "{c}");
        assert_eq!(property(c, C151), Some("Gradle variable nowhere_version has no literal definition"));
        assert!(c["cpe"].is_null(), "{c}");
    }

    #[test]
    fn us3_an_unresolved_group_is_recorded_not_emitted() {
        let t = tempfile::tempdir().unwrap();
        write(t.path(), "build.gradle", "plugins { id 'java-library' }\ndependencies {\n    implementation \"$groupVar:waybill-fixture-x:1.0\"\n}\n");
        let d = scan(t.path());
        assert!(!purls(&d)[0].iter().any(|p| p.contains("waybill-fixture-x")), "{:?}", purls(&d)[0]);
        let row = doc_row_all(&d, C341).expect("C341");
        assert_eq!(row, serde_json::json!([{"declaration": "$groupVar:waybill-fixture-x:1.0", "file": "build.gradle", "reason": "gradle-variable-unresolved"}]));
    }

    #[test]
    fn us3_a_one_line_dependencies_block_is_read() {
        let t = tempfile::tempdir().unwrap();
        write(t.path(), "build.gradle", &format!("plugins {{ id 'java-library' }}\ndependencies {{ implementation \"{G}:waybill-fixture-one:1.0\" }}\n"));
        let d = scan(t.path());
        assert_in_all(&d, &format!("pkg:maven/{G}/waybill-fixture-one@1.0"));
    }

    /// Control: the host's `~/.gradle/gradle.properties` is never read, so
    /// a variable only it defines stays unresolved.
    #[test]
    fn us3_the_hosts_gradle_properties_is_not_read() {
        let home = tempfile::tempdir().unwrap();
        write(home.path(), ".gradle/gradle.properties", "hostVersion=9.9\n");
        let t = tempfile::tempdir().unwrap();
        groovy(t.path(), "", "waybill-fixture-h", "$hostVersion");
        let d = scan_with(t.path(), &[], Some(home.path()));
        let c = component(&d.cdx, &format!("pkg:maven/{G}/waybill-fixture-h"));
        assert_eq!(c["purl"], format!("pkg:maven/{G}/waybill-fixture-h"), "{c}");
    }
}

mod us4 {
    //! #2038: a template is not a project.
    use super::*;

    const MARKERS: [&str; 4] = ["{{", "}}", "<%", "%>"];

    /// A real crate at the root and six templates under `templates/`.
    fn templates_tree() -> tempfile::TempDir {
        let t = tempfile::tempdir().unwrap();
        let r = t.path();
        write(r, "Cargo.toml", "[package]\nname = \"waybill-fixture-real\"\nversion = \"1.0.0\"\nedition = \"2021\"\n");
        write(r, "src/main.rs", "fn main() {}\n");
        write(r, "templates/cargo/Cargo.toml", "[package]\nname = \"{{project-name}}\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[dependencies]\n");
        write(r, "templates/cargo/src/main.rs", "fn main() {}\n");
        write(r, "templates/npm/package.json", r#"{"name":"{{name}}","version":"0.0.1","dependencies":{"waybill-fixture-tpldep":"1.0.0"}}"#);
        write(
            r,
            "templates/npm/package-lock.json",
            r#"{"name":"{{name}}","version":"0.0.1","lockfileVersion":3,"requires":true,"packages":{"":{"name":"{{name}}","version":"0.0.1","dependencies":{"waybill-fixture-tpldep":"1.0.0"}},"node_modules/waybill-fixture-tpldep":{"version":"1.0.0","resolved":"https://registry.npmjs.org/waybill-fixture-tpldep/-/waybill-fixture-tpldep-1.0.0.tgz"}}}"#,
        );
        write(r, "templates/go/go.mod", "module {{.ModulePath}}\n\ngo 1.22\n");
        write(r, "templates/gem/fixture.gemspec", "Gem::Specification.new do |s|\n  s.name = '<%= name %>'\n  s.version = '0.1.0'\nend\n");
        write(
            r,
            "templates/pods/Podfile",
            "target '{{app.name}}_iOS' do\nplatform :ios, '{{apple.ios-version}}'\n  pod '{{this.name}}'\nend\n",
        );
        write(r, "templates/py/pyproject.toml", "[project]\nname = \"{{package-name}}\"\nversion = \"0.1.0\"\n");
        t
    }

    fn us4_no_component_is_named_after_a_placeholder(d: &Docs) {
        for (i, set) in purls(d).iter().enumerate() {
            for p in set {
                assert!(!MARKERS.iter().any(|m| p.contains(m) || p.contains(&m.replace('{', "%7B").replace('}', "%7D"))), "format {i}: {p}");
            }
        }
        for c in cdx_components(&d.cdx) {
            let name = c["name"].as_str().unwrap_or_default();
            assert!(!MARKERS.iter().any(|m| name.contains(m)), "{name}");
        }
        assert!(!purls(d)[0].iter().any(|p| p.contains("waybill-fixture-tpldep")), "the template's lockfile goes with it");
        assert_eq!(d.cdx["metadata"]["component"]["name"], "waybill-fixture-real", "the subject is the real project");
    }

    fn us4_each_template_is_listed_and_warned(d: &Docs) {
        let row = doc_row_all(d, C342).expect("C342");
        let files: Vec<&str> = row.as_array().unwrap().iter().map(|i| i["file"].as_str().unwrap()).collect();
        assert_eq!(
            files,
            [
                "templates/cargo/Cargo.toml",
                "templates/gem/fixture.gemspec",
                "templates/go/go.mod",
                "templates/npm/package.json",
                "templates/pods/Podfile",
                "templates/py/pyproject.toml",
            ]
        );
        let npm = row.as_array().unwrap().iter().find(|i| i["file"] == "templates/npm/package.json").unwrap();
        assert_eq!(npm["lockfiles"], serde_json::json!(["templates/npm/package-lock.json"]));
        assert_eq!(npm["marker"], "{{");
        let gem = row.as_array().unwrap().iter().find(|i| i["file"] == "templates/gem/fixture.gemspec").unwrap();
        assert_eq!(gem["marker"], "<%");
        for f in ["Cargo.toml", "fixture.gemspec", "go.mod", "package.json", "Podfile"] {
            assert!(
                d.stderr.lines().any(|l| l.contains("template manifest set aside") && l.contains(f)),
                "no WARN names {f}: {}",
                d.stderr.lines().filter(|l| l.contains("WARN")).collect::<Vec<_>>().join("\n")
            );
        }
    }

    /// Spec 2022: the checks above, each formerly its own test scanning
    /// `templates_tree()`, run against one scan; a failure names every check
    /// that failed.
    #[test]
    fn us4_the_shared_scan_passes_every_check() {
        let t = templates_tree();
        let d = scan(t.path());
        crate::common::checks::run(
            &d,
            &[
                ("us4_no_component_is_named_after_a_placeholder", us4_no_component_is_named_after_a_placeholder),
                ("us4_each_template_is_listed_and_warned", us4_each_template_is_listed_and_warned),
            ],
        );
    }

    /// Control: a lockfile of another ecosystem in a template's directory
    /// belongs to a real project there, and is kept.
    #[test]
    fn us4_a_real_projects_lockfile_beside_a_template_is_kept() {
        let t = tempfile::tempdir().unwrap();
        let r = t.path();
        write(r, "Cargo.toml", "[package]\nname = \"{{project-name}}\"\nversion = \"0.1.0\"\nedition = \"2021\"\n");
        write(r, "src/main.rs", "fn main() {}\n");
        write(r, "package.json", r#"{"name":"waybill-fixture-web","version":"2.0.0","dependencies":{"waybill-fixture-kept":"1.0.0"}}"#);
        write(
            r,
            "package-lock.json",
            r#"{"name":"waybill-fixture-web","version":"2.0.0","lockfileVersion":3,"requires":true,"packages":{"":{"name":"waybill-fixture-web","version":"2.0.0","dependencies":{"waybill-fixture-kept":"1.0.0"}},"node_modules/waybill-fixture-kept":{"version":"1.0.0","resolved":"https://registry.npmjs.org/waybill-fixture-kept/-/waybill-fixture-kept-1.0.0.tgz"}}}"#,
        );
        let d = scan(r);
        assert_in_all(&d, "pkg:npm/waybill-fixture-kept@1.0.0");
        assert!(!purls(&d)[0].iter().any(|p| p.contains("project-name")));
    }

    /// A real gemspec and a template gemspec in one directory: the gem
    /// reader records the directory as each main module's source, so only
    /// the marked entry goes, and C342 names the template's file even
    /// where the real one sorts first (found by mutation t3).
    #[test]
    fn us4_a_real_gemspec_beside_a_template_gemspec_is_kept() {
        let t = tempfile::tempdir().unwrap();
        let r = t.path();
        write(r, "a-real.gemspec", "Gem::Specification.new do |s|\n  s.name = 'waybill-fixture-real'\n  s.version = '1.0.0'\n  s.add_dependency 'waybill-fixture-kept'\nend\n");
        write(r, "z-template.gemspec", "Gem::Specification.new do |s|\n  s.name = '<%= name %>'\n  s.version = '0.1.0'\nend\n");
        write(r, "Gemfile", "source 'https://rubygems.org'\ngemspec\n");
        write(
            r,
            "Gemfile.lock",
            "GEM\n  remote: https://rubygems.org/\n  specs:\n    waybill-fixture-kept (1.2.0)\n\nPLATFORMS\n  ruby\n\nDEPENDENCIES\n  waybill-fixture-kept\n\nBUNDLED WITH\n   2.5.0\n",
        );
        let d = scan(r);
        assert_in_all(&d, "pkg:gem/waybill-fixture-real@1.0.0");
        assert_in_all(&d, "pkg:gem/waybill-fixture-kept@1.2.0");
        for (i, set) in purls(&d).iter().enumerate() {
            assert!(!set.iter().any(|p| p.contains("name %")), "format {i}: {set:?}");
        }
        let row = doc_row_all(&d, C342).expect("C342");
        assert_eq!(row, serde_json::json!([{"file": "z-template.gemspec", "lockfiles": [], "marker": "<%"}]));
    }
}

mod us5 {
    //! #2045: a Dart SDK or git package carries its locked version. SDK
    //! package names are the ones the ecosystem reserves.
    use super::*;

    const SHA: &str = "eb39649a76b87e8451baf75d10ce82ca3a3d5601";

    #[test]
    fn us5_sdk_and_git_packages_carry_the_locks_version() {
        let t = tempfile::tempdir().unwrap();
        let r = t.path();
        write(r, "pubspec.yaml", "name: waybill_fixture_app\nversion: 1.0.0\nenvironment:\n  sdk: \">=3.0.0 <4.0.0\"\ndependencies:\n  flutter:\n    sdk: flutter\n");
        write(
            r,
            "pubspec.lock",
            &format!(
                "packages:\n  _macros:\n    dependency: transitive\n    description: dart\n    source: sdk\n    version: \"0.3.2\"\n  flutter:\n    dependency: \"direct main\"\n    description: flutter\n    source: sdk\n    version: \"0.0.0\"\n  sky_engine:\n    dependency: transitive\n    description: flutter\n    source: sdk\n    version: \"0.0.99\"\n  waybill_fixture_lib:\n    dependency: \"direct main\"\n    description:\n      path: \"plugins/waybill_fixture_lib\"\n      ref: master\n      resolved-ref: \"{SHA}\"\n      url: \"https://git.example.invalid/org/waybill-fixture-lib.git\"\n    source: git\n    version: \"0.1.0\"\nsdks:\n  dart: \">=3.5.0 <4.0.0\"\n"
            ),
        );
        let d = scan(r);
        for purl in ["pkg:pub/_macros@0.3.2", "pkg:pub/sky_engine@0.0.99", "pkg:pub/flutter@0.0.0"] {
            assert_in_all(&d, purl);
        }
        let git = component(&d.cdx, "pkg:pub/waybill_fixture_lib");
        let purl = git["purl"].as_str().unwrap();
        assert!(purl.starts_with("pkg:pub/waybill_fixture_lib@0.1.0?vcs_url="), "{purl}");
        assert!(purl.contains(&format!("waybill-fixture-lib.git@{SHA}")) || purl.contains(&format!("waybill-fixture-lib.git%40{SHA}")), "{purl}");
        assert_eq!(git["version"], "0.1.0");
        for c in cdx_components(&d.cdx) {
            if c["purl"].as_str().is_some_and(|p| p.starts_with("pkg:pub/")) {
                let p = c["purl"].as_str().unwrap();
                let pv = p.split('@').nth(1).map(|v| v.split(['?', '#']).next().unwrap_or(v)).unwrap_or_default();
                assert_eq!(pv, c["version"].as_str().unwrap_or_default(), "purl and version agree: {p}");
            }
        }
    }
}
