//! Integration tests for the Cargo ecosystem (milestone 003 US4).

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn fixture(sub: &str) -> PathBuf {
    // Milestone 090: cargo fixtures moved to waybill-test-fixtures repo,
    // resolved via build.rs's WAYBILL_FIXTURES_DIR env var.
    PathBuf::from(env!("WAYBILL_FIXTURES_DIR"))
        .join("cargo")
        .join(sub)
}

fn run_scan_with_output(path: &Path) -> (Output, tempfile::TempDir, PathBuf) {
    let bin = env!("CARGO_BIN_EXE_waybill");
    let tmp = tempfile::tempdir().expect("tempdir");
    let out_path = tmp.path().join("sbom.cdx.json");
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
    (output, tmp, out_path)
}

fn cargo_purls(sbom_path: &Path) -> Vec<String> {
    let raw = std::fs::read_to_string(sbom_path).expect("read sbom");
    let sbom: serde_json::Value = serde_json::from_str(&raw).expect("valid JSON");
    sbom["components"]
        .as_array()
        .map(|a| a.as_slice())
        .unwrap_or(&[])
        .iter()
        .filter_map(|c| {
            let p = c["purl"].as_str()?;
            if p.starts_with("pkg:cargo/") {
                Some(p.to_string())
            } else {
                None
            }
        })
        .collect()
}

// --- T069: v3 + v4 conformant SBOMs -----------------------------------

#[test]
fn scan_cargo_v3_fixture_emits_conformant_sbom() {
    let (output, _tmp, sbom_path) = run_scan_with_output(&fixture("lockfile-v3"));
    assert!(
        output.status.success(),
        "scan failed: stderr={}",
        String::from_utf8_lossy(&output.stderr),
    );
    let purls = cargo_purls(&sbom_path);
    assert!(
        purls.len() >= 6,
        "expected ≥6 cargo components from v3 fixture, got {}: {purls:?}",
        purls.len(),
    );
    // Registry crate must be present.
    assert!(purls.iter().any(|p| p.starts_with("pkg:cargo/serde@")));
    // Git-sourced crate must be present.
    assert!(purls.iter().any(|p| p.starts_with("pkg:cargo/my-fork@")));
}

#[test]
fn scan_cargo_v4_fixture_emits_conformant_sbom() {
    let (output, _tmp, sbom_path) = run_scan_with_output(&fixture("lockfile-v4"));
    assert!(
        output.status.success(),
        "scan failed: stderr={}",
        String::from_utf8_lossy(&output.stderr),
    );
    let purls = cargo_purls(&sbom_path);
    assert!(
        purls.iter().any(|p| p.starts_with("pkg:cargo/anyhow@")),
        "anyhow missing from v4 scan: {purls:?}",
    );
}

#[test]
fn scan_cargo_v3_git_source_carries_source_type_property() {
    let (_output, _tmp, sbom_path) = run_scan_with_output(&fixture("lockfile-v3"));
    let raw = std::fs::read_to_string(&sbom_path).expect("read sbom");
    let sbom: serde_json::Value = serde_json::from_str(&raw).expect("valid JSON");
    let my_fork = sbom["components"]
        .as_array()
        .expect("components array")
        .iter()
        .find(|c| {
            c["purl"]
                .as_str()
                .is_some_and(|p| p.starts_with("pkg:cargo/my-fork@"))
        })
        .expect("my-fork component present");
    let props = my_fork["properties"]
        .as_array()
        .expect("properties array");
    let source_type = props
        .iter()
        .find(|p| p["name"].as_str() == Some("waybill:source-type"))
        .expect("waybill:source-type property present")
        .get("value")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    assert_eq!(source_type, "git");
}

// Legacy lockfiles must contribute components, not abort the scan.

#[test]
fn scan_cargo_warns_once_per_lockfile_on_read_or_parse_failure() {
    for (body, warning) in [
        (&b"[[package]\n"[..], "Cargo.lock parse failed"),
        (&b"\xff"[..], "Cargo.lock read failed"),
    ] {
        let dir = tempfile::tempdir().expect("tempdir");
        let lock_path = dir.path().join("Cargo.lock");
        std::fs::write(&lock_path, body).expect("invalid lockfile");
        let (output, _tmp, _sbom_path) = run_scan_with_output(dir.path());
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "scan failed: {stderr}");
        let warnings: Vec<_> = stderr.lines().filter(|line| line.contains(warning)).collect();
        assert_eq!(warnings.len(), 1, "expected one diagnostic: {stderr}");
        assert!(
            warnings[0].contains(&lock_path.display().to_string()),
            "diagnostic must identify the lockfile: {stderr}",
        );
    }
}

/// The one fail-closed cargo case. Exit 1 is the contract (#828): the
/// refusal is not distinguished from other fatal errors. The message
/// must appear once (#748) and no partial SBOM may be written.
#[test]
fn scan_cargo_unsupported_lockfile_version_fails_closed_with_exit_1() {
    let dir = tempfile::tempdir().expect("tempdir");
    let lock_path = dir.path().join("Cargo.lock");
    std::fs::write(
        &lock_path,
        "version = 5\n\n[[package]]\nname = \"x\"\nversion = \"0.1.0\"\n",
    )
    .expect("write lockfile");
    let (output, _tmp, sbom_path) = run_scan_with_output(dir.path());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(1), "stderr: {stderr}");
    assert_eq!(
        stderr.matches("unsupported Cargo.lock format version 5").count(),
        1,
        "refusal must be reported once: {stderr}",
    );
    assert!(!sbom_path.exists(), "no SBOM may be written on refusal");
}

#[test]
fn scan_cargo_v1_lockfile_emits_components() {
    let (output, _tmp, sbom_path) = run_scan_with_output(&fixture("lockfile-v1-refused"));
    assert!(
        output.status.success(),
        "v1 scan failed: {}",
        String::from_utf8_lossy(&output.stderr),
    );
    assert!(cargo_purls(&sbom_path).contains(&"pkg:cargo/anyhow@1.0.0".to_string()));
}

#[test]
fn scan_cargo_v2_lockfile_emits_components() {
    let (output, _tmp, sbom_path) = run_scan_with_output(&fixture("lockfile-v2-refused"));
    assert!(
        output.status.success(),
        "v2 scan failed: {}",
        String::from_utf8_lossy(&output.stderr),
    );
    assert!(cargo_purls(&sbom_path).contains(&"pkg:cargo/anyhow@1.0.0".to_string()));
}

#[test]
fn scan_cargo_nested_legacy_and_modern_lockfiles_preserves_graph_and_hashes() {
    let dir = tempfile::tempdir().expect("tempdir");
    let v1_dir = dir.path().join("third_party/legacy-v1");
    let v2_dir = dir.path().join("third_party/legacy-v2");
    std::fs::create_dir_all(&v1_dir).expect("v1 directory");
    std::fs::create_dir_all(&v2_dir).expect("v2 directory");
    let checksum = "1234567890abcdef".repeat(4);
    let v1 = format!(r#"
[root]
name = "legacy-app"
version = "0.1.0"
dependencies = ["legacy-dep 1.0.0 (registry+https://github.com/rust-lang/crates.io-index)"]

[[package]]
name = "legacy-dep"
version = "1.0.0"
source = "registry+https://github.com/rust-lang/crates.io-index"
dependencies = ["legacy-leaf 2.0.0 (registry+https://github.com/rust-lang/crates.io-index)"]

[[package]]
name = "legacy-leaf"
version = "2.0.0"
source = "registry+https://github.com/rust-lang/crates.io-index"

[metadata]
"checksum legacy-dep 1.0.0 (registry+https://github.com/rust-lang/crates.io-index)" = "{checksum}"
"checksum legacy-leaf 2.0.0 (registry+https://github.com/rust-lang/crates.io-index)" = "{checksum}"
"#);
    let v2 = format!(r#"
[[package]]
name = "v2-dep"
version = "1.0.0"
source = "registry+https://github.com/rust-lang/crates.io-index"
checksum = "{checksum}"
"#);
    let modern = r#"
version = 4
[[package]]
name = "modern-dep"
version = "1.0.0"
source = "registry+https://github.com/rust-lang/crates.io-index"
"#;
    std::fs::write(dir.path().join("Cargo.lock"), modern).expect("modern lockfile");
    std::fs::write(v1_dir.join("Cargo.lock"), &v1).expect("v1 lockfile");
    std::fs::write(v2_dir.join("Cargo.lock"), &v2).expect("v2 lockfile");
    let (output, _tmp, sbom_path) = run_scan_with_output(dir.path());
    assert!(output.status.success(), "scan failed: {}", String::from_utf8_lossy(&output.stderr));
    let sbom: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(sbom_path).expect("SBOM"),
    ).expect("JSON");
    let components = sbom["components"].as_array().expect("components");
    // #1778: the v1 lock's sourceless `legacy-app` is that lock's root and the
    // scan's only main module, so it is the document root, not a component.
    let root = &sbom["metadata"]["component"];
    assert_eq!(root["purl"], "pkg:cargo/legacy-app@0.1.0", "the lock's root is the document root");
    let component = |purl: &str| {
        components
            .iter()
            .chain(std::iter::once(root))
            .find(|c| c["purl"] == purl)
            .expect("component present")
    };
    component("pkg:cargo/modern-dep@1.0.0");
    for purl in ["pkg:cargo/legacy-dep@1.0.0", "pkg:cargo/legacy-leaf@2.0.0", "pkg:cargo/v2-dep@1.0.0"] {
        assert!(component(purl)["hashes"].as_array().expect("hashes").iter()
            .any(|h| h["alg"] == "SHA-256" && h["content"] == checksum));
    }
    let dependencies = sbom["dependencies"].as_array().expect("dependencies");
    for (from, to) in [
        ("pkg:cargo/legacy-app@0.1.0", "pkg:cargo/legacy-dep@1.0.0"),
        ("pkg:cargo/legacy-dep@1.0.0", "pkg:cargo/legacy-leaf@2.0.0"),
    ] {
        assert!(dependencies.iter().any(|edge| {
            edge["ref"] == component(from)["bom-ref"]
                && edge["dependsOn"].as_array().is_some_and(|targets| targets.contains(&component(to)["bom-ref"]))
        }), "missing edge {from} -> {to}");
    }
    assert_eq!(std::fs::read_to_string(v1_dir.join("Cargo.lock")).expect("v1 unchanged"), v1);
    assert_eq!(std::fs::read_to_string(v2_dir.join("Cargo.lock")).expect("v2 unchanged"), v2);
}

// ---------------------------------------------------------------------------
// Milestone 051 — cargo dev/build dep tagging
// ---------------------------------------------------------------------------

/// Run waybill against `path` with optional extra args (e.g.
/// `--exclude-scope dev,build,test`). Returns the parsed SBOM JSON.
fn run_scan_args(path: &Path, extra_args: &[&str]) -> serde_json::Value {
    let bin = env!("CARGO_BIN_EXE_waybill");
    let tmp = tempfile::tempdir().expect("tempdir");
    let out_path = tmp.path().join("sbom.cdx.json");
    let mut cmd = Command::new(bin);
    cmd.arg("--offline")
        .arg("sbom")
        .arg("scan")
        .arg("--path")
        .arg(path)
        .arg("--output")
        .arg(&out_path)
        .arg("--no-deep-hash");
    for a in extra_args {
        cmd.arg(a);
    }
    let output = cmd.output().expect("waybill should run");
    assert!(
        output.status.success(),
        "scan failed: stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
    let raw = std::fs::read_to_string(&out_path).expect("read sbom");
    serde_json::from_str(&raw).expect("valid JSON")
}

fn cargo_component_named<'a>(sbom: &'a serde_json::Value, name: &str) -> Option<&'a serde_json::Value> {
    sbom["components"]
        .as_array()?
        .iter()
        .find(|c| c["name"].as_str() == Some(name))
}

fn has_dev_property(component: &serde_json::Value) -> bool {
    // Milestone 052/part-2: native CDX `scope: "excluded"` is the
    // primary signal; the new `waybill:lifecycle-scope` property
    // carries the finer dev/build/test distinction. Either signal
    // proves the component is non-Runtime-scoped.
    if component["scope"].as_str() == Some("excluded") {
        return true;
    }
    component["properties"]
        .as_array()
        .map(|props| {
            props.iter().any(|p| {
                p["name"].as_str() == Some("waybill:lifecycle-scope")
            })
        })
        .unwrap_or(false)
}

#[test]
fn scan_cargo_dev_dependency_is_tagged_and_droppable() {
    // Milestone 052 FR-001 / FR-002: a crate declared in
    // [dev-dependencies] emits in default mode tagged with native
    // CDX scope: "excluded" + waybill:lifecycle-scope: "development",
    // and is dropped under --exclude-scope dev,build,test.
    let dir = tempfile::tempdir().expect("tempdir");
    std::fs::write(
        dir.path().join("Cargo.toml"),
        r#"
[package]
name = "demo"
version = "0.1.0"

[dependencies]
serde = "1.0.197"

[dev-dependencies]
criterion = "0.5.1"
"#,
    )
    .unwrap();
    std::fs::write(
        dir.path().join("Cargo.lock"),
        r#"
version = 3

[[package]]
name = "demo"
version = "0.1.0"
dependencies = ["serde"]

[[package]]
name = "serde"
version = "1.0.197"
source = "registry+https://github.com/rust-lang/crates.io-index"
checksum = "3fb1c753"

[[package]]
name = "criterion"
version = "0.5.1"
source = "registry+https://github.com/rust-lang/crates.io-index"
checksum = "f2b12d09"
"#,
    )
    .unwrap();

    // Milestone 052/part-3: default scan now emits ALL scopes
    // (criterion present + tagged with native CDX scope: "excluded"
    // and waybill:lifecycle-scope: "development"). Pre-052 default
    // dropped criterion silently.
    let sbom = run_scan_args(dir.path(), &[]);
    let criterion =
        cargo_component_named(&sbom, "criterion").expect("criterion present in default scan");
    assert!(
        has_dev_property(criterion),
        "criterion must carry native CDX scope: \"excluded\" + waybill:lifecycle-scope: {criterion:?}",
    );
    assert!(
        cargo_component_named(&sbom, "serde").is_some(),
        "serde (prod-dep) must be retained",
    );

    // --exclude-scope dev,build,test reproduces the alpha.9-equivalent
    // strict deployed-runtime view: criterion dropped.
    let sbom_strict = run_scan_args(dir.path(), &["--exclude-scope", "dev,build,test"]);
    assert!(
        cargo_component_named(&sbom_strict, "criterion").is_none(),
        "criterion (dev-dep) must be dropped under --exclude-scope dev,build,test",
    );
}

#[test]
fn scan_cargo_build_dependency_is_treated_as_dev() {
    // FR-001 (build-deps): per the cargo book, build-deps don't
    // ship in the runtime artifact — same SBOM-filter semantic
    // as dev-deps.
    let dir = tempfile::tempdir().expect("tempdir");
    std::fs::write(
        dir.path().join("Cargo.toml"),
        r#"
[package]
name = "demo"
version = "0.1.0"

[dependencies]
serde = "1.0.197"

[build-dependencies]
cc = "1.0.83"
"#,
    )
    .unwrap();
    std::fs::write(
        dir.path().join("Cargo.lock"),
        r#"
version = 3

[[package]]
name = "demo"
version = "0.1.0"
dependencies = ["serde"]

[[package]]
name = "serde"
version = "1.0.197"
source = "registry+https://github.com/rust-lang/crates.io-index"
checksum = "3fb1c753"

[[package]]
name = "cc"
version = "1.0.83"
source = "registry+https://github.com/rust-lang/crates.io-index"
checksum = "deadbeef"
"#,
    )
    .unwrap();

    // Milestone 052/part-3: default scan emits cc with native
    // CDX scope: "excluded" + waybill:lifecycle-scope: "build".
    let sbom = run_scan_args(dir.path(), &[]);
    let cc = cargo_component_named(&sbom, "cc").expect("cc present in default scan");
    assert!(has_dev_property(cc), "cc must be tagged non-runtime: {cc:?}");
    // --exclude-scope build drops cc; --exclude-scope dev does not.
    let sbom_no_build = run_scan_args(dir.path(), &["--exclude-scope", "build"]);
    assert!(
        cargo_component_named(&sbom_no_build, "cc").is_none(),
        "cc (build-dep) must be dropped under --exclude-scope build",
    );
    let sbom_no_dev = run_scan_args(dir.path(), &["--exclude-scope", "dev"]);
    assert!(
        cargo_component_named(&sbom_no_dev, "cc").is_some(),
        "cc (build-dep) survives --exclude-scope dev — Build is distinct from Development",
    );
}

#[test]
fn scan_cargo_production_wins_over_dev() {
    // FR-003: a crate listed in BOTH [dependencies] and
    // [dev-dependencies] is treated as production.
    let dir = tempfile::tempdir().expect("tempdir");
    std::fs::write(
        dir.path().join("Cargo.toml"),
        r#"
[package]
name = "demo"
version = "0.1.0"

[dependencies]
serde = "1.0.197"

[dev-dependencies]
serde = "1.0.197"
"#,
    )
    .unwrap();
    std::fs::write(
        dir.path().join("Cargo.lock"),
        r#"
version = 3

[[package]]
name = "demo"
version = "0.1.0"
dependencies = ["serde"]

[[package]]
name = "serde"
version = "1.0.197"
source = "registry+https://github.com/rust-lang/crates.io-index"
checksum = "3fb1c753"
"#,
    )
    .unwrap();

    let sbom = run_scan_args(dir.path(), &[]);
    let serde =
        cargo_component_named(&sbom, "serde").expect("serde must be retained (prod wins)");
    assert!(
        !has_dev_property(serde),
        "serde must NOT be tagged dev when also present in [dependencies]: {serde:?}",
    );
}

#[test]
fn scan_cargo_workspace_member_dev_dep_is_tagged() {
    // FR-001 + workspace traversal: a dev-dep declared by a
    // workspace member crate gets correctly classified.
    let dir = tempfile::tempdir().expect("tempdir");
    std::fs::write(
        dir.path().join("Cargo.toml"),
        r#"
[workspace]
members = ["member-a"]
"#,
    )
    .unwrap();
    std::fs::create_dir_all(dir.path().join("member-a")).unwrap();
    std::fs::write(
        dir.path().join("member-a/Cargo.toml"),
        r#"
[package]
name = "member-a"
version = "0.1.0"

[dependencies]
serde = "1.0.197"

[dev-dependencies]
proptest = "1.4.0"
"#,
    )
    .unwrap();
    std::fs::write(
        dir.path().join("Cargo.lock"),
        r#"
version = 3

[[package]]
name = "member-a"
version = "0.1.0"
dependencies = ["serde"]

[[package]]
name = "serde"
version = "1.0.197"
source = "registry+https://github.com/rust-lang/crates.io-index"
checksum = "3fb1c753"

[[package]]
name = "proptest"
version = "1.4.0"
source = "registry+https://github.com/rust-lang/crates.io-index"
checksum = "abcd1234"
"#,
    )
    .unwrap();

    // Milestone 052/part-3: default scan emits the workspace
    // member's dev-dep with native scope: "excluded" + lifecycle-
    // scope property; --exclude-scope dev,build,test drops it.
    let sbom = run_scan_args(dir.path(), &[]);
    let proptest =
        cargo_component_named(&sbom, "proptest").expect("proptest present in default scan");
    assert!(has_dev_property(proptest), "proptest must be tagged non-runtime");
    let sbom_strict = run_scan_args(dir.path(), &["--exclude-scope", "dev,build,test"]);
    assert!(
        cargo_component_named(&sbom_strict, "proptest").is_none(),
        "workspace member's dev-dep dropped under --exclude-scope dev,build,test",
    );
}

// --- Milestone 064: cargo main-module emission ------------------------

/// US1 AS#1 + SC-001: a single-crate cargo project with `[package]`
/// emits exactly one main-module component with the manifest-derived
/// PURL placed in CDX `metadata.component`.
#[test]
fn scan_cargo_single_crate_emits_main_module_in_metadata_component() {
    let dir = tempfile::tempdir().expect("tempdir");
    std::fs::write(
        dir.path().join("Cargo.toml"),
        r#"
[package]
name = "demo-app"
version = "1.2.3"
edition = "2021"
"#,
    )
    .unwrap();
    let (output, _tmp, sbom_path) = run_scan_with_output(dir.path());
    assert!(
        output.status.success(),
        "scan failed: stderr={}",
        String::from_utf8_lossy(&output.stderr),
    );
    let raw = std::fs::read_to_string(&sbom_path).expect("read sbom");
    let sbom: serde_json::Value = serde_json::from_str(&raw).expect("valid JSON");
    // metadata.component MUST be the main-module per FR-001a.
    let meta = &sbom["metadata"]["component"];
    assert_eq!(meta["type"].as_str(), Some("application"));
    assert_eq!(meta["purl"].as_str(), Some("pkg:cargo/demo-app@1.2.3"));
    assert_eq!(meta["name"].as_str(), Some("demo-app"));
    assert_eq!(meta["version"].as_str(), Some("1.2.3"));
    // C40 supplementary tag must be on metadata.component.properties.
    let props = meta["properties"]
        .as_array()
        .expect("metadata.component.properties array");
    let role = props
        .iter()
        .find(|p| p["name"].as_str() == Some("waybill:component-role"));
    assert!(
        role.is_some(),
        "C40 waybill:component-role property missing from metadata.component"
    );
    assert_eq!(
        role.unwrap()["value"].as_str(),
        Some("main-module"),
        "C40 value must be \"main-module\""
    );
    // Same PURL must NOT also appear in components[] (FR-001a).
    let components = sbom["components"]
        .as_array()
        .map(|a| a.as_slice())
        .unwrap_or(&[]);
    assert!(
        !components
            .iter()
            .any(|c| c["purl"].as_str() == Some("pkg:cargo/demo-app@1.2.3")),
        "main-module's PURL must not double-emit in components[]"
    );
}

/// US1 AS#3: `version.workspace = true` resolves against the
/// enclosing workspace root's `[workspace.package].version`.
#[test]
fn scan_cargo_workspace_inherited_version_resolves() {
    let path = PathBuf::from(env!("WAYBILL_FIXTURES_DIR")).join("cargo-workspace");
    let (output, _tmp, sbom_path) = run_scan_with_output(&path);
    assert!(
        output.status.success(),
        "scan failed: stderr={}",
        String::from_utf8_lossy(&output.stderr),
    );
    let raw = std::fs::read_to_string(&sbom_path).expect("read sbom");
    let sbom: serde_json::Value = serde_json::from_str(&raw).expect("valid JSON");
    let main_module_purls: Vec<String> = sbom["components"]
        .as_array()
        .map(|a| a.as_slice())
        .unwrap_or(&[])
        .iter()
        .filter(|c| {
            c["properties"]
                .as_array()
                .map(|p| {
                    p.iter().any(|prop| {
                        prop["name"].as_str() == Some("waybill:component-role")
                            && prop["value"].as_str() == Some("main-module")
                    })
                })
                .unwrap_or(false)
        })
        .filter_map(|c| c["purl"].as_str().map(|s| s.to_string()))
        .collect();
    // Both members carry the workspace-inherited version (0.5.0).
    assert!(
        main_module_purls.iter().any(|p| p == "pkg:cargo/a@0.5.0"),
        "expected pkg:cargo/a@0.5.0 in main-module set: {main_module_purls:?}"
    );
    assert!(
        main_module_purls.iter().any(|p| p == "pkg:cargo/b@0.5.0"),
        "expected pkg:cargo/b@0.5.0 in main-module set: {main_module_purls:?}"
    );
    // Neither uses the 0.0.0-unknown placeholder — workspace inheritance
    // is the whole point of FR-001's resolver step 2.
    assert!(
        !main_module_purls
            .iter()
            .any(|p| p.contains("0.0.0-unknown")),
        "no main-module should fall back to placeholder when workspace \
         inheritance is resolvable: {main_module_purls:?}"
    );
}

/// FR-007 + FR-011 + #126: cargo workspace-root entries' lockfile
/// `dependencies = [...]` declarations now emit as direct-dep edges
/// from the milestone-064 main-module. For the cargo-workspace
/// fixture, member `b`'s path-dep on `a` (via `[dependencies] a =
/// { path = "../a" }`) MUST emit a `DependsOn` edge from `b`'s
/// main-module to `a`'s main-module.
#[test]
fn scan_cargo_workspace_path_dep_emits_main_module_to_main_module_edge() {
    let path = PathBuf::from(env!("WAYBILL_FIXTURES_DIR")).join("cargo-workspace");
    let (_output, _tmp, sbom_path) = run_scan_with_output(&path);
    let raw = std::fs::read_to_string(&sbom_path).expect("read sbom");
    let sbom: serde_json::Value = serde_json::from_str(&raw).expect("valid JSON");
    let deps = sbom["dependencies"].as_array().expect("deps array");
    let b_to_a = deps.iter().find(|d| {
        d["ref"].as_str() == Some("pkg:cargo/b@0.5.0")
            && d["dependsOn"]
                .as_array()
                .map(|arr| {
                    arr.iter().any(|x| x.as_str() == Some("pkg:cargo/a@0.5.0"))
                })
                .unwrap_or(false)
    });
    assert!(
        b_to_a.is_some(),
        "expected b → a workspace-member path-dep edge in cargo workspace SBOM. \
         dependencies array: {deps:#?}"
    );
}

/// FR-002: workspace-only `Cargo.toml` (no `[package]`) MUST NOT emit
/// a main-module for the root. Only members emit.
#[test]
fn scan_cargo_workspace_only_root_emits_no_main_module_for_root() {
    let path = PathBuf::from(env!("WAYBILL_FIXTURES_DIR")).join("cargo-workspace");
    let (_output, _tmp, sbom_path) = run_scan_with_output(&path);
    let raw = std::fs::read_to_string(&sbom_path).expect("read sbom");
    let sbom: serde_json::Value = serde_json::from_str(&raw).expect("valid JSON");
    // No main-module should carry the workspace-root's name (the dir
    // is named "cargo-workspace"; no [package] declared at that
    // level, so no `pkg:cargo/cargo-workspace@*` should emit).
    let main_modules: Vec<&serde_json::Value> = sbom["components"]
        .as_array()
        .map(|a| a.as_slice())
        .unwrap_or(&[])
        .iter()
        .filter(|c| {
            c["properties"]
                .as_array()
                .map(|p| {
                    p.iter().any(|prop| {
                        prop["name"].as_str() == Some("waybill:component-role")
                            && prop["value"].as_str() == Some("main-module")
                    })
                })
                .unwrap_or(false)
        })
        .collect();
    assert_eq!(
        main_modules.len(),
        2,
        "expected exactly 2 main-modules (members a + b); workspace root \
         (no [package]) MUST be skipped per FR-002. Got: {main_modules:?}"
    );
}
