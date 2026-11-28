//! Spec 1669 (#1686): dependency edges keep names that differ only in case,
//! in every ecosystem whose names are case-sensitive.

#![allow(clippy::unwrap_used)]

mod common;

use std::path::Path;
use std::process::Command;

use serde_json::Value;

const P: &str = "waybill-fixture-";

fn write(p: &Path, text: &str) {
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

fn cabal(dir: &Path, deps: &[String]) {
    let mut bd = String::from("base");
    for d in deps {
        bd.push_str(", ");
        bd.push_str(d);
    }
    write(
        &dir.join(format!("{P}app.cabal")),
        &format!("cabal-version: 2.4\nname: {P}app\nversion: 0.1.0\nlibrary\n  build-depends: {bd}\n"),
    );
}

fn names(xs: &[&str]) -> Vec<String> {
    xs.iter().map(|x| format!("{P}{x}")).collect()
}

/// Scan in all three formats, assert parity, return the CycloneDX document.
fn scan(root: &Path) -> Value {
    scan_with(root, true)
}

fn scan_with(root: &Path, parity: bool) -> Value {
    let out = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let f = |n: &str| out.path().join(n);
    let o = Command::new(env!("CARGO_BIN_EXE_waybill"))
        .env("HOME", home.path())
        .env("WAYBILL_FIXED_TIMESTAMP", "2026-01-01T00:00:00Z")
        .args(["--offline", "sbom", "scan", "--path"])
        .arg(root)
        .args(["--no-deep-hash", "--format", "cyclonedx-json,spdx-2.3-json,spdx-3-json"])
        .arg("--output")
        .arg(format!("cyclonedx-json={}", f("waybill.cdx.json").display()))
        .arg("--output")
        .arg(format!("spdx-2.3-json={}", f("waybill.spdx.json").display()))
        .arg("--output")
        .arg(format!("spdx-3-json={}", f("waybill.spdx3.json").display()))
        .output()
        .unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    if parity {
        common::parity::assert_parity(out.path());
    }
    serde_json::from_slice(&std::fs::read(f("waybill.cdx.json")).unwrap()).unwrap()
}

fn purls(doc: &Value) -> Vec<String> {
    fn walk(cs: &[Value], out: &mut Vec<String>) {
        for c in cs {
            if let Some(p) = c["purl"].as_str() {
                out.push(p.to_string());
            }
            if let Some(n) = c["components"].as_array() {
                walk(n, out);
            }
        }
    }
    let mut out = Vec::new();
    walk(doc["components"].as_array().map(Vec::as_slice).unwrap_or(&[]), &mut out);
    out.sort();
    out
}

/// Every edge target of the component whose PURL starts with `from`,
/// excluding `base` and Go's stdlib.
fn targets(doc: &Value, from: &str) -> Vec<String> {
    let mut out: Vec<String> = doc["dependencies"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|d| d["ref"].as_str().unwrap().starts_with(from))
        .flat_map(|d| d["dependsOn"].as_array().cloned().unwrap_or_default())
        .map(|x| x.as_str().unwrap().to_string())
        .filter(|x| !x.starts_with("pkg:hackage/base") && !x.contains("/stdlib@"))
        .collect();
    out.sort();
    out
}

fn hackage(xs: &[&str]) -> Vec<String> {
    let mut v: Vec<String> = xs.iter().map(|x| format!("pkg:hackage/{P}{x}")).collect();
    v.sort();
    v
}

const APP: &str = "pkg:hackage/waybill-fixture-app";

/// SC-001: four declared names, four components, four edges.
#[test]
fn cabal_case_pair_both_edges() {
    let t = tempfile::tempdir().unwrap();
    cabal(t.path(), &names(&["QuickCheck >=2", "quickcheck <3", "Text", "text"]));
    let doc = scan(t.path());
    let four = hackage(&["QuickCheck", "Text", "quickcheck", "text"]);
    for p in &four {
        assert!(purls(&doc).contains(p), "{p} missing: {:#?}", purls(&doc));
    }
    assert_eq!(targets(&doc, APP), four);
}

/// FR-007: the hpack reader gives the same edges as the `.cabal` reader.
#[test]
fn hpack_case_pair_matches_cabal() {
    let t = tempfile::tempdir().unwrap();
    write(
        &t.path().join("package.yaml"),
        &format!(
            "name: {P}app\nversion: 0.1.0\nlibrary:\n  dependencies: [base, \"{P}QuickCheck >=2\", \"{P}quickcheck <3\", {P}Text, {P}text]\n"
        ),
    );
    let doc = scan(t.path());
    assert_eq!(targets(&doc, APP), hackage(&["QuickCheck", "Text", "quickcheck", "text"]));
}

/// Negative control: a single-case declaration is unchanged from `main`
/// (`measurements/main.md`, tree (c)).
#[test]
fn single_case_unchanged() {
    let t = tempfile::tempdir().unwrap();
    cabal(t.path(), &names(&["QuickCheck >=2", "Text"]));
    let doc = scan(t.path());
    assert_eq!(targets(&doc, APP), hackage(&["QuickCheck", "Text"]));
}

/// FR-006: a name that matched only by folding still resolves, as on `main`
/// (`measurements/main.md`, trees (d1) and (d2)).
#[test]
fn fold_only_still_resolves() {
    for declared in [vec!["quickcheck"], vec!["quickcheck", "QuickCheck"]] {
        let t = tempfile::tempdir().unwrap();
        cabal(t.path(), &names(&declared));
        write(&t.path().join("cabal.project"), "packages: .\n");
        write(
            &t.path().join("cabal.project.freeze"),
            &format!("constraints: {P}QuickCheck ==2.0\n"),
        );
        let doc = scan(t.path());
        assert_eq!(
            targets(&doc, APP),
            vec![format!("pkg:hackage/{P}QuickCheck@2.0")],
            "declared {declared:?}"
        );
    }
}

/// FR-003 for maven's `group:artifact` key: both artifacts keep their edge.
#[test]
fn maven_case_pair_both_edges() {
    let t = tempfile::tempdir().unwrap();
    let g = format!("org.{P}g");
    write(
        &t.path().join("pom.xml"),
        &format!(
            "<project><modelVersion>4.0.0</modelVersion><groupId>{g}</groupId><artifactId>{P}app</artifactId><version>1.0.0</version>\
             <dependencies>\
             <dependency><groupId>{g}</groupId><artifactId>{P}Lib</artifactId><version>1.0.0</version></dependency>\
             <dependency><groupId>{g}</groupId><artifactId>{P}lib</artifactId><version>2.0.0</version></dependency>\
             </dependencies></project>"
        ),
    );
    let doc = scan(t.path());
    assert_eq!(
        targets(&doc, &format!("pkg:maven/{g}/{P}app")),
        vec![format!("pkg:maven/{g}/{P}Lib@1.0.0"), format!("pkg:maven/{g}/{P}lib@2.0.0")]
    );
}

/// npm `name version` keys: both packages keep their edge (both did on `main`).
#[test]
fn npm_case_pair_both_edges() {
    let t = tempfile::tempdir().unwrap();
    let deps = format!("{{\"{P}JSONStream\":\"1.0.0\",\"{P}jsonstream\":\"2.0.0\"}}");
    write(
        &t.path().join("package.json"),
        &format!("{{\"name\":\"{P}app\",\"version\":\"1.0.0\",\"dependencies\":{deps}}}"),
    );
    write(
        &t.path().join("package-lock.json"),
        &format!(
            "{{\"name\":\"{P}app\",\"version\":\"1.0.0\",\"lockfileVersion\":3,\"packages\":{{\
             \"\":{{\"name\":\"{P}app\",\"version\":\"1.0.0\",\"dependencies\":{deps}}},\
             \"node_modules/{P}JSONStream\":{{\"version\":\"1.0.0\"}},\
             \"node_modules/{P}jsonstream\":{{\"version\":\"2.0.0\"}}}}}}"
        ),
    );
    let doc = scan(t.path());
    assert_eq!(
        targets(&doc, &format!("pkg:npm/{P}app")),
        vec![format!("pkg:npm/{P}JSONStream@1.0.0"), format!("pkg:npm/{P}jsonstream@2.0.0")]
    );
}

/// golang `name version` keys: both modules keep their edge.
#[test]
fn golang_case_pair_both_edges() {
    let t = tempfile::tempdir().unwrap();
    let m = format!("github.com/{P}org");
    write(
        &t.path().join("go.mod"),
        &format!("module example.com/{P}app\ngo 1.21\nrequire (\n\t{m}/Logrus v1.0.0\n\t{m}/logrus v2.0.0\n)\n"),
    );
    write(
        &t.path().join("go.sum"),
        &format!(
            "{m}/Logrus v1.0.0 h1:AAAA=\n{m}/Logrus v1.0.0/go.mod h1:AAAA=\n{m}/logrus v2.0.0 h1:BBBB=\n{m}/logrus v2.0.0/go.mod h1:BBBB=\n"
        ),
    );
    let doc = scan(t.path());
    assert_eq!(
        targets(&doc, &format!("pkg:golang/example.com/{P}app")),
        vec![format!("pkg:golang/{m}/Logrus@v1.0.0"), format!("pkg:golang/{m}/logrus@v2.0.0")]
    );
}

/// A Fold ecosystem (cargo, research R2) still matches across case. Parity
/// is not asserted here: this cargo shape has an A9 homepage-count gap
/// (CycloneDX 1, SPDX 2); edges are not involved.
#[test]
fn fold_ecosystem_still_matches_across_case() {
    let t = tempfile::tempdir().unwrap();
    write(
        &t.path().join("Cargo.toml"),
        &format!("[package]\nname = \"{P}app\"\nversion = \"0.1.0\"\n\n[dependencies]\n{P}serde = \"1\"\n"),
    );
    write(
        &t.path().join("Cargo.lock"),
        &format!(
            "version = 3\n\n[[package]]\nname = \"{P}app\"\nversion = \"0.1.0\"\ndependencies = [\"{P}Serde\"]\n\n\
             [[package]]\nname = \"{P}serde\"\nversion = \"1.0.0\"\n"
        ),
    );
    let doc = scan_with(t.path(), false);
    assert_eq!(
        targets(&doc, &format!("pkg:cargo/{P}app")),
        vec![format!("pkg:cargo/{P}serde@1.0.0")]
    );
}

/// #910 survives: a scoped match found only by folding beats a flat exact
/// match in another resolve.
#[test]
fn scoped_beats_flat_across_case() {
    let t = tempfile::tempdir().unwrap();
    let g = "dev.waybill.fixture";
    let entry = |artifact: &str, version: &str, deps: &str, n: u32| {
        format!(
            "[[entries]]\ndirectDependencies = [{deps}]\ndependencies = [{deps}]\nfile_name = \"{artifact}-{version}.jar\"\n\n\
             [entries.coord]\ngroup = \"{g}\"\nartifact = \"{artifact}\"\nversion = \"{version}\"\n\n\
             [entries.file_digest]\nfingerprint = \"{n:064}\"\nserialized_bytes_length = 1000\n\n"
        )
    };
    let header = "# --- BEGIN PANTS LOCKFILE METADATA: DO NOT EDIT OR REMOVE ---\n# {\n#   \"version\": 1,\n#   \"generated_with_requirements\": []\n# }\n# --- END PANTS LOCKFILE METADATA ---\n\n";
    write(
        &t.path().join("3rdparty/jvm/app.lock"),
        &format!(
            "{header}{}{}",
            entry(&format!("{P}consumer"), "1.0.0", &format!("\"{g}:{P}Lib:1.0.0\""), 1),
            entry(&format!("{P}lib"), "1.0.0", "", 2)
        ),
    );
    write(
        &t.path().join("3rdparty/jvm/tools.lock"),
        &format!("{header}{}", entry(&format!("{P}Lib"), "2.0.0", "", 3)),
    );
    let doc = scan(t.path());
    assert_eq!(
        targets(&doc, &format!("pkg:maven/{g}/{P}consumer")),
        vec![format!("pkg:maven/{g}/{P}lib@1.0.0")]
    );
}
