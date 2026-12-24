//! Spec 1958 (#1836): the example plugin under
//! `examples/plugins/waybill-fixture-deps/`.
//!
//! The import test reads the committed output, so it needs no Python. The
//! reproduction test runs the script and compares its output with the
//! committed copy byte for byte, so the two cannot drift apart.
#![allow(clippy::unwrap_used)]

use crate::common;

use std::path::PathBuf;
use std::process::Command;

use common::installed_lib::{component, components, prop, row_all_formats, scan_with};
use serde_json::Value;

fn example() -> PathBuf {
    common::workspace_root().join("examples/plugins/waybill-fixture-deps")
}

fn committed() -> PathBuf {
    example().join("expected/waybill-fixture-deps.json")
}

#[test]
fn s1958_us4_the_example_imports() {
    let project = std::fs::canonicalize(example().join("project")).unwrap();
    let doc = committed();
    let docs = scan_with("--path", &project, &["--import-catalogers", doc.to_str().unwrap()]);

    assert_eq!(docs.cdx["metadata"]["component"]["purl"], "pkg:generic/waybill-fixture-app@1.0.0");
    for (name, version, owner) in [
        ("waybill-fixture-left", "1.2.0", "Ann"),
        ("waybill-fixture-right", "0.4.1", "Bob"),
        ("waybill-fixture-util", "2.0.0", "Ann"),
    ] {
        let c = component(&docs.cdx, &format!("pkg:generic/{name}@{version}")).unwrap_or_else(|| panic!("{name} missing"));
        assert_eq!(prop(c, "waybill-fixture-deps:owner"), Some(owner), "{name}");
    }
    // SC-001: every imported component carries its provenance.
    let imported: Vec<&Value> = components(&docs.cdx).into_iter().filter(|c| c["purl"].as_str().is_some_and(|p| p.starts_with("pkg:generic/waybill-fixture-"))).collect();
    assert_eq!(imported.len(), 3, "the root is metadata.component; its three packages are components");
    for c in imported {
        assert!(prop(c, "waybill:imported-by").is_some_and(|v| v.contains("waybill-fixture-deps")), "{c}");
    }
    assert!(!row_all_formats(&docs, "C325").is_empty());
    assert!(!row_all_formats(&docs, "C326").is_empty());
}

/// `python3` on `PATH`, if any.
fn python3() -> Option<PathBuf> {
    std::env::split_paths(&std::env::var_os("PATH")?).map(|d| d.join("python3")).find(|p| p.is_file())
}

#[test]
fn s1958_us4_the_script_reproduces_its_output() {
    let Some(python) = python3() else {
        // CI's Linux and macOS runners have Python: there, its absence
        // means this test would exercise nothing (analyze U3).
        let ci = std::env::var_os("CI").is_some();
        assert!(!(ci && cfg!(any(target_os = "linux", target_os = "macos"))), "python3 is not on PATH on a CI runner that has it");
        println!("S1958-PYTHON-ABSENT: the reproduction test did not run");
        return;
    };
    let script = example().join("waybill_fixture_deps.py");
    let o = Command::new(python)
        .args(["-I", "-B"])
        .arg(&script)
        .arg(example().join("project"))
        .output()
        .unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let expected = std::fs::read(committed()).unwrap();
    assert!(
        o.stdout == expected,
        "the script's output differs from {}; regenerate it with `python3 -I -B {} {} > {}`",
        committed().display(),
        script.display(),
        example().join("project").display(),
        committed().display()
    );
}
