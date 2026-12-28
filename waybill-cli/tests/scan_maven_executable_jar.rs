//! Integration tests for feature 007 US4 — Maven fat-jar project-self
//! filter via `Main-Class:` manifest heuristic.
//!
//! Spec 1972 (#2022) removed that heuristic and the fat-JAR one: in a
//! directory of applications they made one application's library the
//! subject. A directory scan now takes a JAR as its subject only when it
//! matches the target name or is the root's own `target/` output; the
//! assertions below say which.
//!
//! Background: the pre-existing fat-jar heuristic (M3 + refinement)
//! suppresses a JAR's primary coord from `components[]` when the JAR
//! has ≥2 embedded `META-INF/maven/` entries (i.e. a shade-plugin
//! classic fat-jar) AND is not claimed by an OS package db. But
//! Spring-Boot-style executable JARs and some `maven-assembly-plugin`
//! layouts bundle their dependencies under non-standard paths
//! (`BOOT-INF/lib/*.jar`, flat `lib/*`) that don't expose nested
//! `META-INF/maven/<g>/<a>/` dirs — so waybill sees only the
//! project's own primary coord and `meta_list.len() >= 2` fails.
//!
//! US4 extends the heuristic: an unclaimed JAR whose manifest
//! declares `Main-Class:` is a build output and its primary coord
//! must not leak into `components[]`.

use std::path::PathBuf;
use std::process::Command;

fn fixture_root() -> PathBuf {
    PathBuf::from(env!("WAYBILL_FIXTURES_DIR")).join("maven/executable_jar")
}

fn scan_path(path: &std::path::Path) -> serde_json::Value {
    let bin = env!("CARGO_BIN_EXE_waybill");
    let tmp = tempfile::NamedTempFile::new().expect("tempfile");
    let out_path = tmp.path().to_path_buf();
    let output = Command::new(bin)
        .arg("--offline")
        .arg("sbom")
        .arg("scan")
        .arg("--path")
        .arg(path)
        .arg("--output")
        .arg(&out_path)
        .arg("--no-deep-hash")
        .output()
        .expect("waybill should run");
    assert!(
        output.status.success(),
        "scan failed: stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
    let raw = std::fs::read_to_string(&out_path).expect("read sbom");
    serde_json::from_str(&raw).expect("valid JSON")
}

fn maven_purls(sbom: &serde_json::Value) -> Vec<String> {
    sbom["components"]
        .as_array()
        .expect("components array")
        .iter()
        .filter_map(|c| {
            let p = c["purl"].as_str()?;
            if p.starts_with("pkg:maven/") {
                Some(p.to_string())
            } else {
                None
            }
        })
        .collect()
}

/// The fixture is a JAR with:
/// - META-INF/maven/com.example/sbom-fixture/pom.properties
///   declaring the project's own coord (com.example:sbom-fixture:1.0.0)
/// - META-INF/MANIFEST.MF with `Main-Class: com.example.Main`
/// - NO vendored dep META-INF/maven/ entries (Spring-Boot-style)
///
/// Pre-US4: the classic fat-jar heuristic `meta_list.len() >= 2`
/// would be false (only 1 coord), so the primary coord would emit
/// as a regular Maven component.
///
/// Post-US4: the Main-Class manifest attribute identified this as an
/// executable build output and suppressed its primary coord.
///
/// Spec 1972: a `Main-Class` no longer makes a JAR the subject, so its
/// coordinate is a component.
fn executable_jar_primary_coord_is_a_component(sbom: &serde_json::Value) {
    let purls = maven_purls(sbom);
    assert!(
        purls.iter().any(|p| p.contains("com.example/sbom-fixture")),
        "an executable JAR in a directory is a component (spec 1972); got {purls:?}"
    );
}

// --- 008 US3: Maven `target/`-dir path heuristic ---------------------------

/// Build a synthetic Maven build-output JAR: single primary coord,
/// NO `Main-Class:` in the manifest (i.e., ordinary `mvn package`
/// output — matches the polyglot sbom-fixture-1.0.0.jar shape).
/// The JAR is placed under `<root>/opt/app/target/<a>-<v>.jar`.
fn build_ordinary_maven_jar(target_dir: &std::path::Path, artifact: &str, version: &str) {
    use std::io::Write;
    std::fs::create_dir_all(target_dir).unwrap();
    let jar_path = target_dir.join(format!("{artifact}-{version}.jar"));
    let file = std::fs::File::create(&jar_path).unwrap();
    let mut zip = zip::ZipWriter::new(file);
    let options = zip::write::FileOptions::default()
        .compression_method(zip::CompressionMethod::Stored);
    // Plain Maven JAR Plugin manifest — no Main-Class.
    zip.start_file("META-INF/MANIFEST.MF", options).unwrap();
    zip.write_all(
        b"Manifest-Version: 1.0\n\
          Created-By: Maven JAR Plugin 3.3.0\n\
          Build-Jdk-Spec: 21\n",
    )
    .unwrap();
    // The primary coord's pom.properties.
    let pom_dir = format!("META-INF/maven/com.example/{artifact}/");
    zip.start_file(format!("{pom_dir}pom.properties"), options)
        .unwrap();
    zip.write_all(
        format!(
            "groupId=com.example\nartifactId={artifact}\nversion={version}\n"
        )
        .as_bytes(),
    )
    .unwrap();
    zip.start_file(format!("{pom_dir}pom.xml"), options).unwrap();
    zip.write_all(
        format!(
            "<?xml version=\"1.0\"?><project xmlns=\"http://maven.apache.org/POM/4.0.0\">\
             <modelVersion>4.0.0</modelVersion>\
             <groupId>com.example</groupId>\
             <artifactId>{artifact}</artifactId>\
             <version>{version}</version></project>"
        )
        .as_bytes(),
    )
    .unwrap();
    zip.finish().unwrap();
}

#[test]
fn ordinary_maven_target_jar_at_the_root_is_the_subject() {
    // A single-coord Maven JAR under the scan root's own `target/`, named
    // after its coordinate: the root's build output, so the subject
    // (spec 1972), and not a component.
    let dir = tempfile::tempdir().expect("tempdir");
    build_ordinary_maven_jar(&dir.path().join("target"), "sbom-fixture", "1.0.0");
    let sbom = scan_path(dir.path());
    assert!(
        !maven_purls(&sbom).iter().any(|p| p.contains("com.example/sbom-fixture")),
        "the root's own target/ JAR is the subject, not a component"
    );
    assert_eq!(
        sbom["metadata"]["component"]["purl"].as_str(),
        Some("pkg:maven/com.example/sbom-fixture@1.0.0")
    );
}

#[test]
fn a_nested_projects_target_jar_is_a_component() {
    // Spec 1972: a JAR under a nested project's `target/` is that
    // project's output, not the scan's.
    let dir = tempfile::tempdir().expect("tempdir");
    build_ordinary_maven_jar(&dir.path().join("opt/javaapp/target"), "sbom-fixture", "1.0.0");
    let sbom = scan_path(dir.path());
    let purls = maven_purls(&sbom);
    assert!(purls.iter().any(|p| p.contains("com.example/sbom-fixture")), "{purls:?}");
}

#[test]
fn ordinary_maven_jar_outside_target_dir_is_emitted() {
    // Regression guard: a dependency JAR sitting at a non-`target/`
    // path must NOT be suppressed, even if it has a single primary
    // coord + no Main-Class (same shape as the suppression case
    // except for the path).
    let dir = tempfile::tempdir().expect("tempdir");
    let lib_dir = dir.path().join("usr/share/java");
    build_ordinary_maven_jar(&lib_dir, "commons-lib", "2.5.0");
    // Rename to match `<artifact>-<version>.jar` — already the
    // default from build_ordinary_maven_jar. The parent dir name
    // (`java/`, not `target/`) is what keeps US3 from firing.

    let sbom = scan_path(dir.path());
    let purls = maven_purls(&sbom);
    assert!(
        purls
            .iter()
            .any(|p| p.contains("com.example/commons-lib")),
        "dependency JAR outside target/ must still be emitted: {purls:?}"
    );
}

#[test]
fn maven_target_dir_jar_with_mismatched_stem_is_emitted() {
    // Edge case: a JAR under `target/` whose filename stem does
    // NOT match the primary coord. This happens with custom
    // finalName Maven configs. US3 does NOT suppress (only the
    // narrow canonical-naming case triggers). If the user wants
    // suppression for renamed JARs, `--scan-target-name` covers it.
    let dir = tempfile::tempdir().expect("tempdir");
    let target_dir = dir.path().join("opt/custom/target");
    std::fs::create_dir_all(&target_dir).unwrap();
    // Build the JAR at a path that won't match the stem (we rename
    // after creating).
    build_ordinary_maven_jar(&target_dir, "sbom-fixture", "1.0.0");
    let original = target_dir.join("sbom-fixture-1.0.0.jar");
    let renamed = target_dir.join("my-custom-name.jar");
    std::fs::rename(&original, &renamed).unwrap();

    let sbom = scan_path(dir.path());
    let purls = maven_purls(&sbom);
    assert!(
        purls
            .iter()
            .any(|p| p.contains("com.example/sbom-fixture")),
        "JAR under target/ with mismatched filename stem must NOT \
         be suppressed by US3 alone: {purls:?}"
    );
}

fn an_executable_jar_does_not_become_the_directorys_subject(sbom: &serde_json::Value) {
    // Spec 1972 (#2022): before, the suppressed coordinate was promoted
    // into `metadata.component`, so a directory scan described one of its
    // JARs. The subject is now the directory.
    let mc_purl = sbom["metadata"]["component"]["purl"].as_str().unwrap_or_default();
    assert!(!mc_purl.contains("sbom-fixture"), "the subject is {mc_purl}");
}

/// Spec 2022: the checks above, each formerly its own test scanning `fixture_root()`, run
/// against one scan; a failure names every check that failed.
#[test]
fn the_fixture_passes_every_check() {
    let sbom = scan_path(&fixture_root());
    crate::common::checks::run(
        &sbom,
        &[
            ("an_executable_jar_does_not_become_the_directorys_subject", an_executable_jar_does_not_become_the_directorys_subject),
            ("executable_jar_primary_coord_is_a_component", executable_jar_primary_coord_is_a_component),
        ],
    );
}
