//! Spec 1968: CycloneDX documents that pass their own schema.
//!
//! - #1928: `license.id` takes only identifiers the declared version's own
//!   license list contains. The validator serves each version's real
//!   `spdx.schema.json` (`common::cdx_schema`), so a document with an
//!   unlisted id fails here as it fails the official schema.
//! - #2007: one Maven package found by a Gradle build and a pom is one
//!   component, under one name and one `bom-ref`, in a stable order.

#![cfg(test)]
#![allow(clippy::unwrap_used)]

use crate::common;

use std::path::{Path, PathBuf};
use std::process::Command;

use common::cdx_schema::{cdx17_validation_errors, cdx_validation_errors};
use common::normalize::{apply_fake_home_env, apply_placeholder_version};
use serde_json::{json, Value};

const FIXED: &str = "2026-01-01T00:00:00Z";

/// Every validation error of `doc` against the schema of its own
/// `specVersion`, or `None` for a version this suite has no validator for.
fn errors_for_own_version(doc: &Value) -> Option<Vec<String>> {
    match doc.get("specVersion").and_then(Value::as_str) {
        Some("1.6") => Some(cdx_validation_errors(doc)),
        Some("1.7") => Some(cdx17_validation_errors(doc)),
        _ => None,
    }
}

/// A minimal, otherwise valid document of `version` whose one component
/// carries `license`.
fn doc_with_license(version: &str, license: Value) -> Value {
    json!({
        "bomFormat": "CycloneDX",
        "specVersion": version,
        "serialNumber": "urn:uuid:3e671687-395b-41f5-a30f-a58921a69b79",
        "version": 1,
        "metadata": {"timestamp": FIXED},
        "components": [{
            "type": "library",
            "name": "waybill-fixture-lib",
            "version": "1.0",
            "bom-ref": "pkg:generic/waybill-fixture-lib@1.0",
            "purl": "pkg:generic/waybill-fixture-lib@1.0",
            "licenses": [{"license": license}]
        }]
    })
}

/// FR-007: the validator refuses what the official schema refuses. Under the
/// pre-1968 stub every one of these `id`s passed.
#[test]
fn s1968_the_validator_uses_each_versions_own_list() {
    let smail = json!({"id": "SMAIL-GPL"});
    assert!(
        !cdx_validation_errors(&doc_with_license("1.6", smail.clone())).is_empty(),
        "SMAIL-GPL is not on CycloneDX 1.6's list; the 1.6 validator must refuse it"
    );
    let e17 = cdx17_validation_errors(&doc_with_license("1.7", smail));
    assert!(e17.is_empty(), "SMAIL-GPL is on CycloneDX 1.7's list: {e17:?}");

    let unknown = json!({"id": "waybill-fixture-not-a-licence"});
    assert!(!cdx_validation_errors(&doc_with_license("1.6", unknown.clone())).is_empty());
    assert!(!cdx17_validation_errors(&doc_with_license("1.7", unknown)).is_empty());

    let mit = json!({"id": "MIT"});
    let e16 = cdx_validation_errors(&doc_with_license("1.6", mit.clone()));
    assert!(e16.is_empty(), "{e16:?}");
    let e17 = cdx17_validation_errors(&doc_with_license("1.7", mit));
    assert!(e17.is_empty(), "{e17:?}");

    // The unlisted identifier is valid in `name`, which is where the writer
    // puts it (FR-006).
    let named = cdx_validation_errors(&doc_with_license("1.6", json!({"name": "SMAIL-GPL"})));
    assert!(named.is_empty(), "{named:?}");
}

/// Committed documents that fail their schema for a recorded reason other
/// than this spec's. Each entry: the path under `tests/fixtures`, and why.
/// `specs/1968-cdx-validity-fixes/measurements/committed-validation.md`
/// records the measurement behind each one.
const EXCLUDED: &[(&str, &str)] = &[];

fn json_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let mut entries: Vec<_> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).collect();
    entries.sort();
    for p in entries {
        let meta = std::fs::symlink_metadata(&p).unwrap();
        if meta.is_dir() {
            json_files(&p, out);
        } else if meta.is_file()
            && p.extension().is_some_and(|e| e == "json")
            // A failed regression test's gitignored output, not committed.
            && !p.to_string_lossy().ends_with(".actual.json")
        {
            out.push(p);
        }
    }
}

/// Every `"timestamp": "<masked>"` in `doc` becomes a valid date-time.
fn unmask_timestamps(v: &mut Value) {
    match v {
        Value::Object(o) => {
            for (k, x) in o.iter_mut() {
                if k == "timestamp" && x.as_str() == Some("<masked>") {
                    *x = json!(FIXED);
                } else {
                    unmask_timestamps(x);
                }
            }
        }
        Value::Array(a) => a.iter_mut().for_each(unmask_timestamps),
        _ => {}
    }
}

/// Spec 2018: the corpus golden masks the SHA-256 of the OpenVEX sidecar its
/// `exploitability-statement` reference names (it rotates with the sidecar's
/// timestamp, `layer2_golden::mask_nondeterministic`); it becomes a valid
/// hash, as a masked `timestamp` becomes a valid date-time. No other hash.
fn unmask_sidecar_hashes(v: &mut Value) {
    for r in v.get_mut("externalReferences").and_then(Value::as_array_mut).into_iter().flatten() {
        if r.get("type").and_then(Value::as_str) != Some("exploitability-statement") {
            continue;
        }
        for h in r.get_mut("hashes").and_then(Value::as_array_mut).into_iter().flatten() {
            if h.get("content").and_then(Value::as_str) == Some("<masked>") {
                h["content"] = json!("0".repeat(64));
            }
        }
    }
}

/// SC-001: every committed CycloneDX document validates against the
/// official schema of the version it declares, with the real license list.
/// Before spec 1968 two failed (research R6): `public_corpus/image-postgres16`
/// and `installed_tree_licences/brew_forms`. SC-003: and none repeats a
/// `bom-ref`.
#[test]
fn s1968_every_committed_cyclonedx_document_validates() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let mut files = Vec::new();
    json_files(&root, &mut files);
    let uuid = regex::Regex::new(r"^urn:uuid:[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$").unwrap();

    let (mut checked, mut other_versions) = (0usize, Vec::new());
    let mut failures: Vec<String> = Vec::new();
    for path in &files {
        let Ok(mut doc) = serde_json::from_slice::<Value>(&std::fs::read(path).unwrap()) else { continue };
        if doc.get("bomFormat").and_then(Value::as_str) != Some("CycloneDX") {
            continue;
        }
        let rel = path.strip_prefix(&root).unwrap().to_string_lossy().replace('\\', "/");
        // Goldens mask the per-scan random serial and the timestamps; give
        // them valid values, as spec 1708's validation did for the serial.
        // Measured: of 388 documents, 374 mask `metadata.timestamp` and one
        // three annotation timestamps, and nothing else failed but R6's two.
        if let Some(s) = doc.get("serialNumber").and_then(Value::as_str) {
            if !uuid.is_match(s) {
                doc["serialNumber"] = json!("urn:uuid:00000000-0000-4000-8000-000000000000");
            }
        }
        unmask_timestamps(&mut doc);
        unmask_sidecar_hashes(&mut doc);
        let Some(errors) = errors_for_own_version(&doc) else {
            other_versions.push(format!("{rel} ({})", doc["specVersion"]));
            continue;
        };
        checked += 1;
        // SC-003: CycloneDX requires every `bom-ref` to be unique, which the
        // JSON schema cannot check. Before spec 1968, 9 committed documents
        // repeated one (#1633) and #2007 could add more.
        let repeated = repeated_bom_refs(&doc);
        if !repeated.is_empty() {
            failures.push(format!("{rel}: repeated bom-ref {repeated:?}"));
        }
        // Spec 1972 FR-005: before it, the scan-target baseline's root
        // entry named a component no document contained (#1980).
        let dangling = dangling_refs(&doc);
        if !dangling.is_empty() {
            failures.push(format!("{rel}: dependencies name {dangling:?}, which no component carries"));
        }
        // Spec 1972 FR-013: a reachable component carries no orphan reason.
        let stale = reachable_with_reason(&doc);
        if !stale.is_empty() {
            failures.push(format!("{rel}: reachable yet carries waybill:orphan-reason: {stale:?}"));
        }
        let excluded = EXCLUDED.iter().any(|(p, _)| *p == rel);
        if errors.is_empty() == excluded {
            failures.push(if excluded {
                format!("{rel}: listed in EXCLUDED but now validates; remove it")
            } else {
                format!("{rel}: {} error(s)\n    {}", errors.len(), errors.join("\n    "))
            });
        }
    }
    println!("checked {checked} CycloneDX documents; other versions not validated: {other_versions:?}");
    assert!(checked > 0, "no CycloneDX document found under {}", root.display());
    assert!(failures.is_empty(), "{} document(s):\n  {}", failures.len(), failures.join("\n  "));
}

/// Spec 1972 FR-005: every `dependencies` reference (`ref`, `dependsOn`,
/// `provides`) that names no component, the subject or a service.
fn dangling_refs(doc: &Value) -> Vec<String> {
    let mut have: std::collections::HashSet<&str> = all_components(doc)
        .into_iter()
        .filter_map(|c| c["bom-ref"].as_str())
        .collect();
    have.extend(doc.pointer("/metadata/component/bom-ref").and_then(Value::as_str));
    have.extend(doc["services"].as_array().into_iter().flatten().filter_map(|s| s["bom-ref"].as_str()));
    let mut out: Vec<String> = Vec::new();
    for d in doc["dependencies"].as_array().into_iter().flatten() {
        let refs = std::iter::once(&d["ref"])
            .chain(d["dependsOn"].as_array().into_iter().flatten())
            .chain(d["provides"].as_array().into_iter().flatten());
        out.extend(refs.filter_map(Value::as_str).filter(|r| !have.contains(r)).map(str::to_string));
    }
    out.sort();
    out.dedup();
    out
}

/// Spec 1972 FR-013: components the subject reaches (by `dependencies`, or
/// as the nested component of a reached one) that carry
/// `waybill:orphan-reason`.
fn reachable_with_reason(doc: &Value) -> Vec<String> {
    let Some(root) = doc.pointer("/metadata/component/bom-ref").and_then(Value::as_str) else {
        return Vec::new();
    };
    let edges: std::collections::HashMap<&str, Vec<&str>> = doc["dependencies"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|d| {
            Some((d["ref"].as_str()?, d["dependsOn"].as_array().into_iter().flatten().filter_map(Value::as_str).collect()))
        })
        .collect();
    let mut seen: std::collections::HashSet<&str> = std::collections::HashSet::new();
    let mut queue = vec![root];
    while let Some(r) = queue.pop() {
        if seen.insert(r) {
            queue.extend(edges.get(r).into_iter().flatten());
        }
    }
    let mut out = Vec::new();
    fn walk(cs: &Value, reached: bool, seen: &std::collections::HashSet<&str>, out: &mut Vec<String>) {
        for c in cs.as_array().into_iter().flatten() {
            let here = reached || c["bom-ref"].as_str().is_some_and(|r| seen.contains(r));
            if here && property(c, "waybill:orphan-reason").is_some() {
                out.push(c["bom-ref"].as_str().unwrap_or_default().to_string());
            }
            walk(&c["components"], here, seen, out);
        }
    }
    walk(&doc["components"], false, &seen, &mut out);
    out
}

/// Spec 1972: the two whole-corpus checks fire on the defects they exist
/// for (controls for `dangling_refs` and `reachable_with_reason`).
#[test]
fn s1972_the_reference_and_reason_checks_fire() {
    let doc = json!({
        "metadata": {"component": {"bom-ref": "R"}},
        "components": [
            {"bom-ref": "a", "properties": [{"name": "waybill:orphan-reason", "value": "hoisted-unused"}]},
            {"bom-ref": "b", "properties": [{"name": "waybill:orphan-reason", "value": "hoisted-unused"}]}
        ],
        "dependencies": [{"ref": "R", "dependsOn": ["a", "ghost"]}]
    });
    assert_eq!(dangling_refs(&doc), vec!["ghost".to_string()]);
    assert_eq!(reachable_with_reason(&doc), vec!["a".to_string()], "b is unreachable, so its reason stands");
}

/// A hermetic scan of `path`; returns the CycloneDX document.
fn scan_cdx(path: &Path, extra: &[&str], env: &[(&str, &str)]) -> Value {
    let out = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_waybill"));
    apply_fake_home_env(&mut cmd, home.path());
    apply_placeholder_version(&mut cmd);
    cmd.env("WAYBILL_FIXED_TIMESTAMP", FIXED).env_remove("WAYBILL_CYCLONEDX_VERSION");
    for (k, v) in env {
        cmd.env(k, v);
    }
    let o = cmd
        .args(["--offline", "sbom", "scan", "--path"])
        .arg(path)
        .args(["--no-deep-hash", "--format", "cyclonedx-json"])
        .args(extra)
        .current_dir(out.path())
        .output()
        .unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    serde_json::from_slice(&std::fs::read(out.path().join("waybill.cdx.json")).unwrap()).unwrap()
}

/// Every component of `doc`, `metadata.component` included, nested ones too.
fn all_components(doc: &Value) -> Vec<&Value> {
    fn walk<'a>(v: &'a Value, out: &mut Vec<&'a Value>) {
        out.push(v);
        for c in v.get("components").and_then(Value::as_array).into_iter().flatten() {
            walk(c, out);
        }
    }
    let mut out = Vec::new();
    if let Some(m) = doc.pointer("/metadata/component") {
        walk(m, &mut out);
    }
    for c in doc.get("components").and_then(Value::as_array).into_iter().flatten() {
        walk(c, &mut out);
    }
    out
}

/// Every `bom-ref` that appears more than once in `doc`.
fn repeated_bom_refs(doc: &Value) -> Vec<String> {
    let mut seen = std::collections::BTreeMap::<String, usize>::new();
    for c in all_components(doc) {
        if let Some(r) = c.get("bom-ref").and_then(Value::as_str) {
            *seen.entry(r.to_string()).or_default() += 1;
        }
    }
    seen.into_iter().filter(|(_, n)| *n > 1).map(|(r, _)| r).collect()
}

fn property<'a>(c: &'a Value, name: &str) -> Option<&'a str> {
    c.get("properties")?
        .as_array()?
        .iter()
        .find(|p| p["name"] == name)
        .and_then(|p| p["value"].as_str())
}

fn comparable(doc: &Value) -> Value {
    let mut v = doc.clone();
    v.as_object_mut().unwrap().remove("serialNumber");
    v
}

fn write(path: &Path, body: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, body).unwrap();
}

/// Every `(ref, dependsOn)` edge of `doc`.
fn edges(doc: &Value) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for d in doc.get("dependencies").and_then(Value::as_array).into_iter().flatten() {
        let from = d["ref"].as_str().unwrap_or_default().to_string();
        for to in d.get("dependsOn").and_then(Value::as_array).into_iter().flatten() {
            out.push((from.clone(), to.as_str().unwrap_or_default().to_string()));
        }
    }
    out
}

/// #2007's reproduction. The coordinate is real because the reproduction
/// needs a dependency both builds declare; every other name is synthetic.
const SHARED: &str = "pkg:maven/com.amazonaws/aws-lambda-java-core@1.2.0";

fn gradle_and_pom_tree() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    write(
        &dir.path().join("gradle/build.gradle"),
        "plugins { id 'java' }\ndependencies {\n    implementation 'com.amazonaws:aws-lambda-java-core:1.2.0'\n}\n",
    );
    write(
        &dir.path().join("maven/pom.xml"),
        r#"<project xmlns="http://maven.apache.org/POM/4.0.0">
  <modelVersion>4.0.0</modelVersion>
  <groupId>waybill.fixture</groupId>
  <artifactId>waybill-fixture-hello</artifactId>
  <version>1.0</version>
  <dependencies>
    <dependency>
      <groupId>com.amazonaws</groupId>
      <artifactId>aws-lambda-java-core</artifactId>
      <version>1.2.0</version>
    </dependency>
  </dependencies>
</project>
"#,
    );
    dir
}

/// US1, SC-002, SC-003: one package declared by a Gradle build and a pom is
/// one component, named as the pom reader and the package URL name it, at the
/// pom's `source` tier; no `bom-ref` repeats; three scans agree.
#[test]
fn s1968_one_package_one_component() {
    let tree = gradle_and_pom_tree();
    let docs: Vec<Value> = (0..3).map(|_| scan_cdx(tree.path(), &[], &[])).collect();
    for doc in &docs {
        let shared: Vec<&Value> = all_components(doc).into_iter().filter(|c| c["purl"] == SHARED).collect();
        assert_eq!(
            shared.iter().map(|c| c["name"].as_str().unwrap_or_default()).collect::<Vec<_>>(),
            ["aws-lambda-java-core"],
            "one component for {SHARED}, named by its artifact"
        );
        assert_eq!(property(shared[0], "waybill:sbom-tier"), Some("source"));
        assert_eq!(repeated_bom_refs(doc), Vec::<String>::new());
        let errors = cdx_validation_errors(doc);
        assert!(errors.is_empty(), "{errors:?}");
    }
    assert_eq!(comparable(&docs[0]), comparable(&docs[1]));
    assert_eq!(comparable(&docs[0]), comparable(&docs[2]));
}

/// A Gradle cache entry: `<cache>/<group>/<artifact>/<version>/<sha>/<artifact>-<version>.pom`.
fn cached_pom(cache: &Path, group: &str, artifact: &str, version: &str, deps: &[(&str, &str, &str)]) {
    let deps: String = deps
        .iter()
        .map(|(g, a, v)| {
            format!("    <dependency><groupId>{g}</groupId><artifactId>{a}</artifactId><version>{v}</version><scope>compile</scope></dependency>\n")
        })
        .collect();
    write(
        &cache.join(format!("{group}/{artifact}/{version}/dummysha/{artifact}-{version}.pom")),
        &format!(
            "<project xmlns=\"http://maven.apache.org/POM/4.0.0\">\n  <modelVersion>4.0.0</modelVersion>\n  <groupId>{group}</groupId>\n  <artifactId>{artifact}</artifactId>\n  <version>{version}</version>\n  <dependencies>\n{deps}  </dependencies>\n</project>\n"
        ),
    );
}

/// The spec's edge case (research R1): two groups ship an artifact of one
/// name. The Gradle cache reader writes each seed's dependency as
/// `group:artifact`, so each edge lands on its own group's package, before
/// and after Gradle components are named by artifact alone.
#[test]
fn s1968_two_groups_one_artifact() {
    let tree = tempfile::tempdir().unwrap();
    write(
        &tree.path().join("app/build.gradle"),
        "plugins { id 'java' }\ndependencies {\n    implementation 'waybill-fixture.one:seed-one:1.0'\n    implementation 'waybill-fixture.two:seed-two:1.0'\n}\n",
    );
    let cache = tempfile::tempdir().unwrap();
    cached_pom(cache.path(), "waybill-fixture.one", "seed-one", "1.0", &[("waybill-fixture.one", "common", "1.0")]);
    cached_pom(cache.path(), "waybill-fixture.two", "seed-two", "1.0", &[("waybill-fixture.two", "common", "2.0")]);
    cached_pom(cache.path(), "waybill-fixture.one", "common", "1.0", &[]);
    cached_pom(cache.path(), "waybill-fixture.two", "common", "2.0", &[]);

    // Spec 1987 (#2120): the override names the cache; the flag opens it.
    let doc = scan_cdx(tree.path(), &["--gradle-host-cache"], &[("WAYBILL_TEST_GRADLE_CACHE", cache.path().to_str().unwrap())]);
    let got = edges(&doc);
    let seed_one = "pkg:maven/waybill-fixture.one/seed-one@1.0";
    let seed_two = "pkg:maven/waybill-fixture.two/seed-two@1.0";
    let common_one = "pkg:maven/waybill-fixture.one/common@1.0";
    let common_two = "pkg:maven/waybill-fixture.two/common@2.0";
    for (from, to) in [(seed_one, common_one), (seed_two, common_two)] {
        assert!(got.contains(&(from.to_string(), to.to_string())), "missing {from} -> {to}; edges: {got:?}");
    }
    for (from, to) in [(seed_one, common_two), (seed_two, common_one)] {
        assert!(!got.contains(&(from.to_string(), to.to_string())), "wrong group: {from} -> {to}");
    }
    assert_eq!(repeated_bom_refs(&doc), Vec::<String>::new());
}

/// A crate at `dir` licensed `license`.
fn crate_at(dir: &Path, name: &str, license: &str) {
    write(
        &dir.join("Cargo.toml"),
        &format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2021\"\nlicense = \"{license}\"\n"),
    );
    write(&dir.join("src/lib.rs"), "");
}

/// Every license entry of the component with package URL `purl`, as
/// `(slot, value)`: `("id", "MIT")`, `("name", "SMAIL-GPL")`.
fn license_slots(doc: &Value, purl: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for c in all_components(doc).into_iter().filter(|c| c["purl"] == purl) {
        for l in c.get("licenses").and_then(Value::as_array).into_iter().flatten() {
            if let Some(o) = l.get("license").and_then(Value::as_object) {
                for slot in ["id", "name"] {
                    if let Some(v) = o.get(slot).and_then(Value::as_str) {
                        out.push((slot.to_string(), v.to_string()));
                    }
                }
            } else if let Some(e) = l.get("expression").and_then(Value::as_str) {
                out.push(("expression".to_string(), e.to_string()));
            }
        }
    }
    out.sort();
    out.dedup();
    out
}

fn slots(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = pairs.iter().map(|(s, x)| (s.to_string(), x.to_string())).collect();
    v.sort();
    v
}

/// US2, FR-005, FR-006: `license.id` holds an identifier only when the
/// written version's own list has it; any other goes to `license.name`, and
/// a listed identifier of the same component stays in `id`. Both writers:
/// `components[]` (a three-crate workspace) and `metadata.component` (a lone
/// crate, promoted).
#[test]
fn s1968_license_ids_follow_the_version() {
    let ws = tempfile::tempdir().unwrap();
    write(&ws.path().join("Cargo.toml"), "[workspace]\nmembers = [\"smail\", \"artistic\", \"mixed\"]\nresolver = \"2\"\n");
    crate_at(&ws.path().join("smail"), "waybill-fixture-smail", "SMAIL-GPL");
    crate_at(&ws.path().join("artistic"), "waybill-fixture-artistic", "Artistic-dist");
    crate_at(&ws.path().join("mixed"), "waybill-fixture-mixed", "MIT AND SMAIL-GPL");
    let lone = tempfile::tempdir().unwrap();
    crate_at(lone.path(), "waybill-fixture-lone", "MIT AND SMAIL-GPL");

    let smail = "pkg:cargo/waybill-fixture-smail@0.1.0";
    let artistic = "pkg:cargo/waybill-fixture-artistic@0.1.0";
    let mixed = "pkg:cargo/waybill-fixture-mixed@0.1.0";
    let lone_purl = "pkg:cargo/waybill-fixture-lone@0.1.0";

    for (version, unlisted_slot) in [("1.6", "name"), ("1.7", "id")] {
        let flag = ["--cyclonedx-version", version];
        let doc = scan_cdx(ws.path(), &flag, &[]);
        let one = scan_cdx(lone.path(), &flag, &[]);
        assert_eq!(doc["specVersion"], version);
        assert_eq!(license_slots(&doc, smail), slots(&[(unlisted_slot, "SMAIL-GPL")]), "{version}: {smail}");
        assert_eq!(license_slots(&doc, artistic), slots(&[(unlisted_slot, "Artistic-dist")]), "{version}: {artistic}");
        assert_eq!(
            license_slots(&doc, mixed),
            slots(&[("id", "MIT"), (unlisted_slot, "SMAIL-GPL")]),
            "{version}: {mixed}"
        );
        assert_eq!(one.pointer("/metadata/component/purl").and_then(Value::as_str), Some(lone_purl), "the lone crate is the subject");
        assert_eq!(
            license_slots(&one, lone_purl),
            slots(&[("id", "MIT"), (unlisted_slot, "SMAIL-GPL")]),
            "{version}: metadata.component"
        );
        for d in [&doc, &one] {
            let errors = errors_for_own_version(d).unwrap();
            assert!(errors.is_empty(), "{version}: {errors:?}");
        }
    }
}

/// #1633: a root the selector picks from several main modules is
/// `metadata.component` and nothing else. Before spec 1968 the builder held a
/// main module back from `components[]` only when it was the only one, so
/// this workspace's root crate appeared twice under one `bom-ref`.
#[test]
fn s1968_a_root_picked_from_several_main_modules_appears_once() {
    let ws = tempfile::tempdir().unwrap();
    write(
        &ws.path().join("Cargo.toml"),
        "[package]\nname = \"waybill-fixture-app\"\nversion = \"1.0.0\"\nedition = \"2021\"\n\n[workspace]\nmembers = [\"a\", \"b\"]\n",
    );
    write(&ws.path().join("src/lib.rs"), "");
    crate_at(&ws.path().join("a"), "waybill-fixture-a", "MIT");
    crate_at(&ws.path().join("b"), "waybill-fixture-b", "MIT");
    let root = "pkg:cargo/waybill-fixture-app@1.0.0";

    let doc = scan_cdx(ws.path(), &[], &[]);
    assert_eq!(doc.pointer("/metadata/component/purl").and_then(Value::as_str), Some(root));
    assert_eq!(repeated_bom_refs(&doc), Vec::<String>::new());
    let listed: Vec<&str> = doc["components"].as_array().unwrap().iter().filter_map(|c| c["purl"].as_str()).collect();
    assert!(!listed.contains(&root), "the root is not also a components[] entry: {listed:?}");
    for member in ["pkg:cargo/waybill-fixture-a@0.1.0", "pkg:cargo/waybill-fixture-b@0.1.0"] {
        assert!(listed.contains(&member), "{member} stays in components[]: {listed:?}");
    }
    // The root's own dependency entry is still there, under its bom-ref.
    let root_entries = doc["dependencies"].as_array().unwrap().iter().filter(|d| d["ref"] == root).count();
    assert_eq!(root_entries, 1);
    let errors = cdx_validation_errors(&doc);
    assert!(errors.is_empty(), "{errors:?}");
}
