//! Spec 1691 (#1841): the version a document states.
//!
//! - A real scan states the build's version, in all three formats.
//! - With the placeholder switch, a debug build states `0.0.0-placeholder`
//!   in the same places and the real version nowhere. (That a release
//!   build ignores the switch is unit-tested as a pure function in
//!   `waybill-version/src/lib.rs` and checked end to end by the release workflow.)
//! - One build states one version: `sbom scan`, `sbom edit` and
//!   `repo report` agree with `--version`.
//! - The committed goldens state the placeholder, never the build's
//!   version, so a version bump changes no fixture.
#![allow(clippy::unwrap_used)]

use crate::common;

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

const PLACEHOLDER: &str = "0.0.0-placeholder";

/// What this build is, as `waybill --version` prints it.
fn real_version() -> String {
    let o = Command::new(common::bin()).arg("--version").output().unwrap();
    assert!(o.status.success());
    let s = String::from_utf8(o.stdout).unwrap();
    s.trim().strip_prefix("waybill ").unwrap_or_else(|| panic!("unexpected --version output: {s:?}")).to_string()
}

struct Docs {
    cdx: PathBuf,
    cdx_text: String,
    spdx_text: String,
    spdx3_text: String,
    _dir: tempfile::TempDir,
}

fn scan(placeholder: bool) -> Docs {
    let dir = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let root = dir.path().join("waybill-fixture-root");
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(
        root.join("Gemfile.lock"),
        "GEM\n  remote: https://rubygems.org/\n  specs:\n    waybill-fixture-gem (1.2.3)\n\nPLATFORMS\n  ruby\n\nDEPENDENCIES\n  waybill-fixture-gem\n",
    )
    .unwrap();
    let files = [dir.path().join("o.cdx.json"), dir.path().join("o.spdx.json"), dir.path().join("o.spdx3.json")];
    let mut cmd = Command::new(common::bin());
    cmd.env("HOME", home.path()).env_remove("WAYBILL_PLACEHOLDER_VERSION");
    if placeholder {
        common::normalize::apply_placeholder_version(&mut cmd);
    }
    let o = cmd
        .args(["--offline", "sbom", "scan", "--path"])
        .arg(&root)
        .args(["--no-deep-hash", "--format", "cyclonedx-json,spdx-2.3-json,spdx-3-json"])
        .arg("--output")
        .arg(format!("cyclonedx-json={}", files[0].display()))
        .arg("--output")
        .arg(format!("spdx-2.3-json={}", files[1].display()))
        .arg("--output")
        .arg(format!("spdx-3-json={}", files[2].display()))
        .output()
        .unwrap();
    assert!(o.status.success(), "scan failed: {}", String::from_utf8_lossy(&o.stderr));
    let read = |p: &Path| std::fs::read_to_string(p).unwrap();
    Docs { cdx_text: read(&files[0]), spdx_text: read(&files[1]), spdx3_text: read(&files[2]), cdx: files[0].clone(), _dir: dir }
}

/// The tool version each format states, read structurally.
fn stated_versions(d: &Docs) -> [String; 3] {
    let cdx: Value = serde_json::from_str(&d.cdx_text).unwrap();
    let tools = &cdx["metadata"]["tools"];
    let tool = tools.get("components").and_then(|c| c.get(0)).or_else(|| tools.get(0)).unwrap();
    let cdx_version = tool["version"].as_str().unwrap().to_string();

    let spdx: Value = serde_json::from_str(&d.spdx_text).unwrap();
    let creator = spdx["creationInfo"]["creators"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(Value::as_str)
        .find_map(|c| c.strip_prefix("Tool: waybill-"))
        .unwrap()
        .to_string();

    let spdx3: Value = serde_json::from_str(&d.spdx3_text).unwrap();
    let tool3 = spdx3["@graph"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|e| e.get("name").and_then(Value::as_str))
        .find_map(|n| n.strip_prefix("waybill-"))
        .unwrap()
        .to_string();
    [cdx_version, creator, tool3]
}

fn a_real_scan_states_the_builds_version_in_every_format(d: &Docs) {
    let real = real_version();
    assert_ne!(real, PLACEHOLDER);
    assert_eq!(stated_versions(d), [real.clone(), real.clone(), real]);
    for text in [&d.cdx_text, &d.spdx_text, &d.spdx3_text] {
        assert!(!text.contains(PLACEHOLDER), "a real scan states the placeholder");
    }
}

#[test]
fn with_the_switch_a_debug_build_states_the_placeholder_and_never_the_real_version() {
    // The test profile has debug assertions; a release-profile run of this
    // file would see the switch ignored, which is the intended behaviour
    // there, so the case is skipped by construction rather than asserted.
    if !cfg!(debug_assertions) {
        return;
    }
    let real = real_version();
    let d = scan(true);
    let p = PLACEHOLDER.to_string();
    assert_eq!(stated_versions(&d), [p.clone(), p.clone(), p]);
    for text in [&d.cdx_text, &d.spdx_text, &d.spdx3_text] {
        assert!(!text.contains(&format!("waybill-{real}")), "the real version leaked beside the placeholder");
    }
    // `--version` is what the build is, whatever the switch says.
    let mut cmd = Command::new(common::bin());
    common::normalize::apply_placeholder_version(&mut cmd);
    let o = cmd.arg("--version").output().unwrap();
    assert_eq!(String::from_utf8(o.stdout).unwrap().trim(), format!("waybill {real}"));
}

/// FR-006: `sbom edit` and `repo report` state what `sbom scan` and
/// `--version` do. Before spec 1691 they read the manifest version
/// directly and ignored the build-time override.
fn one_build_states_one_version(d: &Docs) {
    let real = real_version();

    let edited = d.cdx.with_file_name("edited.cdx.json");
    let o = Command::new(common::bin())
        .env_remove("WAYBILL_PLACEHOLDER_VERSION")
        .args(["sbom", "edit"])
        .arg(&d.cdx)
        .arg("-o")
        .arg(&edited)
        .args(["--drop", "name=waybill-fixture-absent"])
        .output()
        .unwrap();
    assert!(o.status.success(), "sbom edit failed: {}", String::from_utf8_lossy(&o.stderr));
    let text = std::fs::read_to_string(&edited).unwrap();
    assert!(text.contains(&format!("waybill {real}")), "sbom edit's derivation record does not name waybill {real}");

    let root = d.cdx.parent().unwrap().join("waybill-fixture-root");
    // Removed with this helper, not left in $TMPDIR (#2225).
    let report_dir = tempfile::tempdir().unwrap();
    let report = report_dir.path().join("out.json");
    let o = Command::new(common::bin())
        .env_remove("WAYBILL_PLACEHOLDER_VERSION")
        .args(["repo", "report", "--path"])
        .arg(&root)
        .arg("--output")
        .arg(&report)
        .output()
        .unwrap();
    assert!(o.status.success(), "repo report failed: {}", String::from_utf8_lossy(&o.stderr));
    let v: Value = serde_json::from_slice(&std::fs::read(&report).unwrap()).unwrap();
    let _ = std::fs::remove_file(&report);
    fn find<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
        match v {
            Value::Object(m) => m.get(key).and_then(Value::as_str).or_else(|| m.values().find_map(|x| find(x, key))),
            Value::Array(a) => a.iter().find_map(|x| find(x, key)),
            _ => None,
        }
    }
    assert_eq!(find(&v, "tool_version"), Some(real.as_str()));
}

/// Spec 2022: the checks above, each formerly its own test making a scan without the placeholder switch,
/// run against one scan; a failure names every check that failed.
#[test]
fn a_real_scan_passes_every_check() {
    let d = scan(false);
    crate::common::checks::run(
        &d,
        &[
            ("a_real_scan_states_the_builds_version_in_every_format", a_real_scan_states_the_builds_version_in_every_format),
            ("one_build_states_one_version", one_build_states_one_version),
        ],
    );
}

fn json_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        // Not followed: one fixture holds a deliberate symlink loop.
        let meta = std::fs::symlink_metadata(&p).unwrap();
        if meta.is_dir() {
            json_files(&p, out);
        } else if meta.is_file()
            && p.extension().is_some_and(|x| x == "json")
            // A failing golden test leaves its output beside the golden as
            // `*.actual.json` (ignored by git); it is not a fixture.
            && !p.to_string_lossy().ends_with(".actual.json")
        {
            out.push(p);
        }
    }
}

/// True when the document states `version` as waybill's own: the
/// `waybill-<v>` form, or a `"version"` in an object that names waybill.
/// A dependency that merely happens to be at that version does not count.
fn states_tool_version(text: &str, version: &str) -> bool {
    if text.contains(&format!("waybill-{version}")) || text.contains(&format!("waybill {version}")) {
        return true;
    }
    fn walk(v: &Value, version: &str) -> bool {
        match v {
            Value::Object(m) => {
                let names_waybill = ["name", "vendor", "group"]
                    .iter()
                    .any(|k| m.get(*k).and_then(Value::as_str).is_some_and(|s| s.eq_ignore_ascii_case("waybill")));
                (names_waybill && m.get("version").and_then(Value::as_str) == Some(version))
                    || m.values().any(|x| walk(x, version))
            }
            Value::Array(a) => a.iter().any(|x| walk(x, version)),
            _ => false,
        }
    }
    serde_json::from_str::<Value>(text).map(|v| walk(&v, version)).unwrap_or(false)
}

/// SC-001: no committed fixture states the build's version, so changing
/// the version changes no fixture. `sbom_edit/` is excluded: its documents
/// are inputs a test reads, and name the build that once emitted them.
#[test]
fn no_committed_fixture_states_the_builds_version() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let mut files = Vec::new();
    json_files(&fixtures, &mut files);
    let inputs = fixtures.join("sbom_edit");
    let versions = [real_version(), env!("CARGO_PKG_VERSION").to_string()];
    let mut offenders = Vec::new();
    let mut placeholders = 0;
    for f in files.iter().filter(|f| !f.starts_with(&inputs)) {
        let Ok(text) = std::fs::read_to_string(f) else { continue };
        if versions.iter().any(|v| states_tool_version(&text, v)) {
            offenders.push(f.display().to_string());
        }
        if states_tool_version(&text, PLACEHOLDER) {
            placeholders += 1;
        }
    }
    assert!(offenders.is_empty(), "fixtures stating the build's version (a bump would change them):\n{}", offenders.join("\n"));
    // Control: the sweep finds the goldens by their placeholder.
    assert!(placeholders >= 34, "only {placeholders} fixtures state the placeholder; the sweep is not finding the goldens");
}

#[test]
fn the_sweep_tells_the_tool_from_a_dependency_at_the_same_version() {
    let tool = r#"{"metadata":{"tools":{"components":[{"name":"waybill","version":"1.2.3"}]}}}"#;
    let dependency = r#"{"components":[{"name":"waybill-fixture-dep","version":"1.2.3"}]}"#;
    assert!(states_tool_version(tool, "1.2.3"));
    assert!(!states_tool_version(dependency, "1.2.3"));
    assert!(states_tool_version(r#"{"annotator":"Tool: waybill-1.2.3"}"#, "1.2.3"));
}
