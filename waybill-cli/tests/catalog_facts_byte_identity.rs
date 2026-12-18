//! Spec 1690 (#1834, #1483 slice 2a): moving haskell, pants_jvm and gradle
//! onto the `Cataloger` trait, with their summaries as document facts,
//! changes no document.
//!
//! Every expected file under `tests/fixtures/catalog_facts/` was written by
//! this test at the base commit, before any production change
//! (`WAYBILL_UPDATE_CATALOG_FACTS_BASELINE=1`). Spec 1978 regenerated the
//! `gradle` and `merged-archive` files: their one-line `dependencies { … }`
//! block is now read, as the same block on several lines always was
//! (`specs/1978-truthful-identities/measurements/goldens.md`). Each case has a control:
//! the document must carry the reader's document-scope row, so a fixture
//! that does not exercise the reader fails.
//!
//! Every manifest is written here with `waybill-fixture-*` names.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

mod common;
#[path = "corpus_harness_195/mod.rs"]
mod corpus_harness_195;

use std::path::{Path, PathBuf};
use std::process::Command;

use common::archives::{file, tar};
use corpus_harness_195::layer2_golden::mask_nondeterministic;
use serde_json::Value;

const ROOT: &str = "waybill-fixture-root";
const HASKELL_ROW: &str = "waybill:cabal-entries-skipped";
const HPACK_ROW: &str = "waybill:hpack-read-outcome";
const PANTS_ROW: &str = "waybill:resolve-ownership";
const GRADLE_ROW: &str = "waybill:gradle-resolution-tier";

fn write(root: &Path, rel: &str, body: &str) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, body).unwrap();
}

const CABAL: &str = "cabal-version: 2.4\nname: waybill-fixture-hs\nversion: 0.1.0\n\nlibrary\n  build-depends: base, waybill-fixture-dep >=1.0, {{ not a dependency }}\n  default-language: Haskell2010\n";
const PACKAGE_YAML: &str = "name: waybill-fixture-hp\nversion: 0.2.0\ndependencies:\n  - base\n  - waybill-fixture-dep\nlibrary:\n  source-dirs: src\n";
const PEX_LOCK: &str = r#"{"pex_version":"2.10.0","requirements":["waybill-fixture-py"],"locked_resolves":[{"locked_requirements":[{"project_name":"waybill-fixture-py","version":"1.0.0","requires_dists":[],"artifacts":[{"algorithm":"sha256","hash":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","url":"https://files.pythonhosted.org/packages/xx/waybill_fixture_py-1.0.0-py3-none-any.whl"}]}]}]}"#;
const JVM_LOCK: &str = "# --- BEGIN PANTS LOCKFILE METADATA: DO NOT EDIT OR REMOVE ---\n# {\n#   \"version\": 1,\n#   \"generated_with_requirements\": []\n# }\n# --- END PANTS LOCKFILE METADATA ---\n\n[[entries]]\ndirectDependencies = []\ndependencies = []\nfile_name = \"waybill-fixture-jvm-1.0.0.jar\"\n\n[entries.coord]\ngroup = \"dev.waybill.fixture\"\nartifact = \"waybill-fixture-jvm\"\nversion = \"1.0.0\"\n\n[entries.file_digest]\nfingerprint = \"0000000000000000000000000000000000000000000000000000000000000001\"\nserialized_bytes_length = 1000\n\n";
const PANTS_TOML: &str = "[GLOBAL]\npants_version = \"2.20.0\"\n\n[python]\nenable_resolves = true\n\n[python.resolves]\npython-default = \"3rdparty/python/default.lock\"\n\n[jvm.resolves]\njvm-default = \"3rdparty/jvm/default.lock\"\n";
const GRADLE_LOCK: &str = "# This is a Gradle generated file for dependency locking.\ndev.waybill.fixture:waybill-fixture-lib:1.2.3=runtimeClasspath\nempty=\n";
const BUILD_GRADLE: &str = "plugins { id 'java' }\ndependencies { implementation 'dev.waybill.fixture:waybill-fixture-lib:1.2.3' }\n";

fn haskell_tree(root: &Path) {
    write(root, "hs/waybill-fixture-hs.cabal", CABAL);
    write(root, "hp/package.yaml", PACKAGE_YAML);
}

/// A root package and a nested one nothing declares. Under
/// `--project-discovery=root-only` the nested one is dropped by scope, and
/// a step after the reader amends the parse summary with its manifest
/// (spec 1652, FR-006).
fn haskell_scope_dropped_tree(root: &Path) {
    write(root, "package.yaml", &PACKAGE_YAML.replace("waybill-fixture-hp", "waybill-fixture-rootpkg"));
    write(root, "other/package.yaml", &PACKAGE_YAML.replace("waybill-fixture-hp", "waybill-fixture-other"));
}

/// A root `cabal.project` that declares a nested member. Project discovery
/// reads the summary's member directories to keep it under `root-only`
/// (spec 1652, FR-003).
fn haskell_declared_member_tree(root: &Path) {
    write(root, "cabal.project", "packages: . member\n");
    write(root, "package.yaml", &PACKAGE_YAML.replace("waybill-fixture-hp", "waybill-fixture-rootpkg"));
    write(root, "member/package.yaml", &PACKAGE_YAML.replace("waybill-fixture-hp", "waybill-fixture-member"));
}

fn pants_tree(root: &Path) {
    write(root, "pants.toml", PANTS_TOML);
    write(root, "3rdparty/python/default.lock", PEX_LOCK);
    write(root, "3rdparty/jvm/default.lock", JVM_LOCK);
}

fn gradle_tree(root: &Path) {
    write(root, "jvmapp/build.gradle", BUILD_GRADLE);
    write(root, "jvmapp/gradle.lockfile", GRADLE_LOCK);
}

fn malformed_tree(root: &Path) {
    write(root, "hs/waybill-fixture-hs.cabal", "cabal-version: 2.4\nname: waybill-fixture-hs\nlibrary\n  build-depends: ((((\n\u{0}");
    write(root, "hp/package.yaml", "name: [waybill-fixture-hp\ndependencies: : :\n");
    write(root, "pants.toml", "[GLOBAL\npants_version = ");
    write(root, "3rdparty/python/default.lock", "{\"pex_version\": \"2.10.0\", \"locked_resolves\": [ {");
    write(root, "3rdparty/jvm/default.lock", "[[entries]]\ncoord = { group = \n");
    write(root, "jvmapp/build.gradle", "plugins { id 'java' \n");
    write(root, "jvmapp/gradle.lockfile", "not a lockfile line\n=\n:::=\n");
}

/// The members of a tar holding all three readers' inputs.
fn archive_members() -> Vec<common::archives::Member> {
    vec![
        file("inner/hs/waybill-fixture-inner.cabal", CABAL.replace("waybill-fixture-hs", "waybill-fixture-inner").as_bytes()),
        file("inner/pants.toml", PANTS_TOML.as_bytes()),
        file("inner/3rdparty/python/default.lock", PEX_LOCK.as_bytes()),
        file("inner/3rdparty/jvm/default.lock", JVM_LOCK.as_bytes()),
        file("inner/jvmapp/build.gradle", BUILD_GRADLE.as_bytes()),
        file("inner/jvmapp/gradle.lockfile", GRADLE_LOCK.as_bytes()),
    ]
}

struct Run {
    cdx: Value,
    spdx: Value,
    spdx3: Value,
    warnings: Vec<String>,
}

fn scan(root: &Path, extra: &[&str]) -> Run {
    scan_with(root, extra, true)
}

/// `parity: false` for the malformed tree only: its one component is a
/// versionless main module that becomes the CycloneDX root, where a
/// parity gap exists at the base commit (evidence identity is on the SPDX
/// package and not on the CycloneDX root; #1844). That is outside this feature;
/// the case compares documents and warnings with the base commit's.
fn scan_with(root: &Path, extra: &[&str], parity: bool) -> Run {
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
        // No `gradle` on PATH: a system Gradle (CI has one) must not
        // change what the gradle reader does with these fixtures.
        .env("PATH", out.path())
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
    assert!(o.status.success(), "scan failed: {}", String::from_utf8_lossy(&o.stderr));
    if parity {
        common::parity::assert_parity(out.path());
    }
    let read = |p: &PathBuf| -> Value { serde_json::from_slice(&std::fs::read(p).unwrap()).unwrap() };
    let real = std::fs::canonicalize(root).unwrap();
    let mut warnings: Vec<String> = String::from_utf8_lossy(&o.stderr)
        .lines()
        .filter_map(|l| l.split_once(" WARN ").map(|(_, rest)| rest.to_string()))
        .map(|l| l.replace(real.to_str().unwrap(), "<root>").replace(root.to_str().unwrap(), "<root>"))
        .collect();
    warnings.sort();
    Run { cdx: read(&files[0]), spdx: read(&files[1]), spdx3: read(&files[2]), warnings }
}

/// The CycloneDX document without what differs between runs or releases:
/// serial, timestamp, and the tool's own name and version.
fn stable_cdx(doc: &Value) -> String {
    let mut v = mask_nondeterministic(doc);
    if let Some(meta) = v.get_mut("metadata").and_then(Value::as_object_mut) {
        meta.remove("tools");
    }
    serde_json::to_string_pretty(&v).unwrap() + "\n"
}

/// The document-scope rows named `row`, from each format, as text. SPDX
/// documents hash the tool version into their identifiers, so the whole
/// document cannot be compared across releases; the rows can.
fn rows(run: &Run, row: &str) -> String {
    fn collect(v: &Value, row: &str, out: &mut Vec<String>) {
        match v {
            Value::String(s) if s.contains(row) => out.push(s.clone()),
            Value::Object(m) => {
                if m.get("name").and_then(Value::as_str) == Some(row) {
                    out.push(format!("{}={}", row, m.get("value").map(Value::to_string).unwrap_or_default()));
                }
                m.values().for_each(|x| collect(x, row, out));
            }
            Value::Array(a) => a.iter().for_each(|x| collect(x, row, out)),
            _ => {}
        }
    }
    let mut text = String::new();
    for (format, doc) in [("cyclonedx", &run.cdx), ("spdx-2.3", &run.spdx), ("spdx-3", &run.spdx3)] {
        let mut found = Vec::new();
        collect(doc, row, &mut found);
        found.sort();
        found.dedup();
        text.push_str(&format!("== {format} {row}: {}\n", found.len()));
        for f in found {
            text.push_str(&f);
            text.push('\n');
        }
    }
    text
}

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/catalog_facts")
}

/// Compares `actual` with the saved file, or writes it when the update
/// variable is set.
fn check(name: &str, actual: &str) {
    let path = fixtures().join(name);
    if std::env::var_os("WAYBILL_UPDATE_CATALOG_FACTS_BASELINE").is_some() {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, actual).unwrap();
        return;
    }
    let want = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    assert_eq!(want, actual, "{name} differs from the base commit's");
}

/// One case: scan, require the control rows, compare the CycloneDX
/// document and the rows of all three formats with the saved files.
fn case(name: &str, build: impl Fn(&Path), controls: &[&str], extra: &[&str]) -> Run {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join(ROOT);
    std::fs::create_dir_all(&root).unwrap();
    build(&root);
    let run = scan(&root, extra);
    let cdx = stable_cdx(&run.cdx);
    let mut all_rows = String::new();
    for row in controls {
        assert!(cdx.contains(row), "{name}: no {row} row; the fixture does not exercise the reader");
        all_rows.push_str(&rows(&run, row));
    }
    check(&format!("{name}.cdx.json"), &cdx);
    check(&format!("{name}.rows.txt"), &all_rows);
    run
}

#[test]
fn haskell_documents_are_unchanged() {
    case("haskell", haskell_tree, &[HASKELL_ROW, HPACK_ROW], &[]);
}

/// FR-011: the summary as amended after the reader.
#[test]
fn haskell_summary_amended_after_the_reader_is_unchanged() {
    let run = case("haskell-scope-dropped", haskell_scope_dropped_tree, &[HPACK_ROW], &["--project-discovery=root-only"]);
    // Control: the amendment is in the row.
    let row = rows(&run, HPACK_ROW);
    assert!(row.contains("manifests-dropped-by-scope") && row.contains("other/package.yaml"), "{row}");
}

/// FR-011: the summary's member directories as project discovery reads them.
#[test]
fn haskell_declared_member_is_kept_as_before() {
    let run = case("haskell-declared-member", haskell_declared_member_tree, &[HPACK_ROW], &["--project-discovery=root-only"]);
    // Control: the declared member survived `root-only`, which it does
    // only because discovery read its directory from the summary.
    let cdx = stable_cdx(&run.cdx);
    assert!(cdx.contains("waybill-fixture-member"), "the declared member was dropped");
    assert!(!rows(&run, HPACK_ROW).contains("manifests-dropped-by-scope"), "{}", rows(&run, HPACK_ROW));
}

#[test]
fn pants_documents_are_unchanged() {
    case("pants", pants_tree, &[PANTS_ROW], &[]);
}

#[test]
fn gradle_documents_are_unchanged() {
    case("gradle", gradle_tree, &[GRADLE_ROW], &[]);
}

/// The archive merge keeps the parent's value for all three facts.
#[test]
fn merged_archive_documents_are_unchanged() {
    case(
        "merged-archive",
        |root| {
            haskell_tree(root);
            pants_tree(root);
            gradle_tree(root);
            std::fs::write(root.join("waybill-fixture-inner.tar"), tar(&archive_members())).unwrap();
        },
        &[HASKELL_ROW, PANTS_ROW, GRADLE_ROW],
        &[],
    );
}

#[test]
fn malformed_inputs_give_the_document_and_warnings_they_gave_before() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join(ROOT);
    std::fs::create_dir_all(&root).unwrap();
    malformed_tree(&root);
    let run = scan_with(&root, &[], false);
    check("malformed.cdx.json", &stable_cdx(&run.cdx));
    check("malformed.warnings.txt", &(run.warnings.join("\n") + "\n"));
}
