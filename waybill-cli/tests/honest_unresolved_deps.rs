//! Spec 2006 (#2157): C115 names only declared dependencies that are missing,
//! for pypi, deb and opkg; those that are missing make the document
//! `partial`. Trees built in code, as `measurements/probe.sh` builds them.
//! Synthetic names only.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

use crate::common;

use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;

use serde_json::Value;

struct Scan {
    cdx: Value,
    spdx2: String,
    spdx3: String,
}

fn put(root: &Path, rel: &str, text: &str) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

/// An `--offline` scan of `root` in all three formats, with a fresh `HOME`.
fn scan(root: &Path) -> Scan {
    let d = tempfile::tempdir().unwrap();
    let out = |f: &str| d.path().join(f);
    let o = Command::new(common::bin())
        .env("HOME", d.path())
        .env_remove("XDG_CACHE_HOME")
        .env("WAYBILL_DEPS_DEV_CACHE_DIR", d.path().join("empty"))
        .arg("--offline")
        .args(["sbom", "scan", "--path"])
        .arg(root)
        .args(["--no-deep-hash", "--format", "cyclonedx-json,spdx-2.3-json,spdx-3-json"])
        .arg("--output")
        .arg(format!("cyclonedx-json={}", out("o.cdx.json").display()))
        .arg("--output")
        .arg(format!("spdx-2.3-json={}", out("o.spdx.json").display()))
        .arg("--output")
        .arg(format!("spdx-3-json={}", out("o.spdx3.json").display()))
        .output()
        .unwrap();
    assert!(o.status.success(), "scan {} failed: {}", root.display(), String::from_utf8_lossy(&o.stderr));
    let read = |f: &str| std::fs::read_to_string(out(f)).unwrap();
    Scan { cdx: serde_json::from_str(&read("o.cdx.json")).unwrap(), spdx2: read("o.spdx.json"), spdx3: read("o.spdx3.json") }
}

fn components(cdx: &Value) -> Vec<&Value> {
    fn walk<'a>(v: &'a Value, out: &mut Vec<&'a Value>) {
        for c in v["components"].as_array().into_iter().flatten() {
            out.push(c);
            walk(c, out);
        }
    }
    let mut out = Vec::new();
    walk(cdx, &mut out);
    out
}

/// A component property, by component name.
fn prop(cdx: &Value, component: &str, key: &str) -> Option<String> {
    components(cdx)
        .into_iter()
        .find(|c| c["name"] == component)?["properties"]
        .as_array()?
        .iter()
        .find(|p| p["name"] == key)?["value"]
        .as_str()
        .map(str::to_string)
}

fn c115(cdx: &Value, component: &str) -> Option<String> {
    prop(cdx, component, "waybill:unresolved-declared-dep")
}

fn c349(cdx: &Value, component: &str) -> Option<String> {
    prop(cdx, component, "waybill:marker-excluded-deps")
}

/// Every component's C115, by name.
fn all_c115(cdx: &Value) -> BTreeMap<String, String> {
    components(cdx)
        .into_iter()
        .filter_map(|c| Some((c["name"].as_str()?.to_string(), c115(cdx, c["name"].as_str()?)?)))
        .collect()
}

/// The names `component` depends on, sorted.
fn deps(cdx: &Value, component: &str) -> Vec<String> {
    let name_of: BTreeMap<&str, &str> = components(cdx)
        .into_iter()
        .filter_map(|c| Some((c["bom-ref"].as_str()?, c["name"].as_str()?)))
        .collect();
    let Some(r) = components(cdx).into_iter().find(|c| c["name"] == component).and_then(|c| c["bom-ref"].as_str()) else {
        return Vec::new();
    };
    let mut out: Vec<String> = cdx["dependencies"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|d| d["ref"] == r)
        .flat_map(|d| d["dependsOn"].as_array().cloned().unwrap_or_default())
        .filter_map(|t| t.as_str().and_then(|t| name_of.get(t)).map(|n| n.to_string()))
        .collect();
    out.sort();
    out
}

fn c104(cdx: &Value) -> (String, String) {
    let p = |n: &str| {
        cdx["metadata"]["properties"]
            .as_array()
            .and_then(|a| a.iter().find(|p| p["name"] == n))
            .and_then(|p| p["value"].as_str())
            .unwrap_or_default()
            .to_string()
    };
    (p("waybill:graph-completeness"), p("waybill:graph-completeness-reason"))
}

fn assert_counted(s: &Scan, code: &str) {
    let (value, why) = c104(&s.cdx);
    assert_eq!(value, "partial", "{why}");
    assert!(why.contains(code), "{why}");
    for (doc, n) in [(&s.spdx2, "SPDX 2.3"), (&s.spdx3, "SPDX 3")] {
        assert!(doc.contains(code), "{code} missing from {n}");
    }
}

fn assert_not_counted(s: &Scan) {
    let (_, why) = c104(&s.cdx);
    assert!(!why.contains("declared-dependencies-unresolved"), "{why}");
}

// ---------------------------------------------------------------------------
// pypi
// ---------------------------------------------------------------------------

const PANTS: &str = "[python]\ninterpreter_constraints = [\">=3.11\"]\n\n[python.resolves]\napp = \"3rdparty/python/app.lock\"\n";

/// A pex lock whose `waybill-fixture-app` requires `requires`, beside a
/// locked `waybill-fixture-leaf`.
fn pex_tree(root: &Path, requires: &[&str]) {
    let req = |name: &str, dists: &[&str]| {
        serde_json::json!({
            "project_name": name,
            "version": "1.0.0",
            "requires_dists": dists,
            "artifacts": [{"algorithm": "sha256", "hash": "0".repeat(64), "url": format!("https://files.pythonhosted.org/packages/xx/{name}-1.0.0-py3-none-any.whl")}],
        })
    };
    let lock = serde_json::json!({
        "pex_version": "2.10.0",
        "requirements": ["waybill-fixture-app==1.0.0"],
        "locked_resolves": [{"locked_requirements": [req("waybill-fixture-app", requires), req("waybill-fixture-leaf", &[])]}],
    });
    put(root, "pants.toml", PANTS);
    put(root, "3rdparty/python/app.lock", &lock.to_string());
}

/// FR-001, FR-006: a requirement behind an environment marker that the lock
/// omits is C349, as written, in all three formats; not C115, not counted.
#[test]
fn a_marker_excluded_requirement_is_recorded_apart() {
    let t = tempfile::tempdir().unwrap();
    pex_tree(
        t.path(),
        &["waybill-fixture-leaf", "waybill-fixture-win; platform_system == \"Windows\"", "waybill-fixture-old; python_version < \"3.11\""],
    );
    let s = scan(t.path());
    assert_eq!(c115(&s.cdx, "waybill-fixture-app"), None);
    assert_eq!(
        c349(&s.cdx, "waybill-fixture-app").as_deref(),
        Some(r#"["waybill-fixture-old; python_version < \"3.11\"","waybill-fixture-win; platform_system == \"Windows\""]"#)
    );
    assert_eq!(c104(&s.cdx).0, "complete", "{:?}", c104(&s.cdx));
    for (doc, n) in [(&s.spdx2, "SPDX 2.3"), (&s.spdx3, "SPDX 3")] {
        assert!(doc.contains("waybill:marker-excluded-deps"), "C349 missing from {n}");
    }
}

/// FR-005: a requirement with no marker that the lock omits is missing.
#[test]
fn a_missing_pypi_requirement_is_counted() {
    let t = tempfile::tempdir().unwrap();
    pex_tree(t.path(), &["waybill-fixture-leaf", "waybill-fixture-gone"]);
    let s = scan(t.path());
    assert_eq!(c115(&s.cdx, "waybill-fixture-app").as_deref(), Some("waybill-fixture-gone"));
    assert_eq!(c349(&s.cdx, "waybill-fixture-app"), None);
    assert_counted(&s, "declared-dependencies-unresolved: 1 pypi");
}

/// D1: a marker-gated requirement that is locked is an edge, as before.
#[test]
fn a_locked_marker_gated_requirement_is_an_edge() {
    let t = tempfile::tempdir().unwrap();
    pex_tree(t.path(), &["waybill-fixture-leaf; python_version >= \"3.8\""]);
    let s = scan(t.path());
    assert_eq!(deps(&s.cdx, "waybill-fixture-app"), ["waybill-fixture-leaf"]);
    assert_eq!(c349(&s.cdx, "waybill-fixture-app"), None);
}

/// FR-001 for installed `.dist-info`; an inactive extra stays left out.
#[test]
fn an_installed_environment_records_its_marker_exclusions_apart() {
    let t = tempfile::tempdir().unwrap();
    let sp = "usr/local/lib/python3.12/site-packages";
    put(
        t.path(),
        &format!("{sp}/waybill_fixture_app-1.0.0.dist-info/METADATA"),
        "Metadata-Version: 2.1\nName: waybill-fixture-app\nVersion: 1.0.0\nRequires-Dist: waybill-fixture-leaf\nRequires-Dist: waybill-fixture-win; platform_system == \"Windows\"\nRequires-Dist: waybill-fixture-dev; extra == \"dev\"\nRequires-Dist: waybill-fixture-gone\n",
    );
    put(t.path(), &format!("{sp}/waybill_fixture_leaf-1.0.0.dist-info/METADATA"), "Metadata-Version: 2.1\nName: waybill-fixture-leaf\nVersion: 1.0.0\n");
    let s = scan(t.path());
    assert_eq!(c349(&s.cdx, "waybill-fixture-app").as_deref(), Some("waybill-fixture-win; platform_system == \"Windows\""));
    assert_eq!(c115(&s.cdx, "waybill-fixture-app").as_deref(), Some("waybill-fixture-gone"));
    assert_counted(&s, "declared-dependencies-unresolved: 1 pypi");
}

// ---------------------------------------------------------------------------
// deb and opkg
// ---------------------------------------------------------------------------

/// A status database of (package, extra field) stanzas.
fn status_tree(root: &Path, db: &str, os_release: &str, arch: &str, stanzas: &[(&str, &str)]) {
    put(root, "etc/os-release", os_release);
    let text: String = stanzas
        .iter()
        .map(|(name, extra)| {
            let extra = if extra.is_empty() { String::new() } else { format!("{extra}\n") };
            format!("Package: {name}\nStatus: install ok installed\nVersion: 1.0-1\nArchitecture: {arch}\n{extra}\n")
        })
        .collect();
    put(root, db, &text);
}

const DEBIAN: &str = "ID=debian\nVERSION_ID=\"12\"\nNAME=\"Debian GNU/Linux\"\n";
const POKY: &str = "ID=poky\nVERSION_ID=5.0\nNAME=\"Poky (Yocto Project Reference Distro)\"\n";

fn deb(stanzas: &[(&str, &str)]) -> Scan {
    let t = tempfile::tempdir().unwrap();
    status_tree(t.path(), "var/lib/dpkg/status", DEBIAN, "amd64", stanzas);
    scan(t.path())
}

fn opkg(stanzas: &[(&str, &str)]) -> Scan {
    let t = tempfile::tempdir().unwrap();
    status_tree(t.path(), "var/lib/opkg/status", POKY, "x86_64", stanzas);
    scan(t.path())
}

/// FR-002, D3: a provided name is an edge to each provider, versioned
/// `Provides:` included; nothing is unresolved.
#[test]
fn a_provided_deb_name_is_an_edge_to_each_provider() {
    let s = deb(&[
        ("waybill-fixture-app", "Depends: waybill-fixture-virtual, waybill-fixture-versioned (>= 1.0)"),
        ("waybill-fixture-p1", "Provides: waybill-fixture-virtual, waybill-fixture-versioned (= 2.0)"),
        ("waybill-fixture-p2", "Provides: waybill-fixture-virtual"),
    ]);
    assert_eq!(deps(&s.cdx, "waybill-fixture-app"), ["waybill-fixture-p1", "waybill-fixture-p2"]);
    assert!(all_c115(&s.cdx).is_empty(), "{:?}", all_c115(&s.cdx));
    assert_not_counted(&s);
}

/// FR-003, D4: a group with an installed member adds nothing to C115, and
/// one satisfied through a provided member has one edge, not two.
#[test]
fn a_satisfied_deb_alternative_is_not_unresolved() {
    let s = deb(&[
        ("waybill-fixture-app", "Depends: waybill-fixture-cur | waybill-fixture-alt, waybill-fixture-cur | waybill-fixture-virtual"),
        ("waybill-fixture-cur", "Provides: waybill-fixture-virtual"),
    ]);
    assert_eq!(deps(&s.cdx, "waybill-fixture-app"), ["waybill-fixture-cur"]);
    assert!(all_c115(&s.cdx).is_empty(), "{:?}", all_c115(&s.cdx));
    assert_not_counted(&s);
}

/// FR-004, FR-005: an unsatisfied group is one entry, and missing deb
/// dependencies are counted.
#[test]
fn missing_deb_dependencies_are_named_and_counted() {
    let s = deb(&[("waybill-fixture-app", "Depends: waybill-fixture-gone, waybill-fixture-gone2 | waybill-fixture-gone3")]);
    assert_eq!(
        c115(&s.cdx, "waybill-fixture-app").as_deref(),
        Some(r#"["waybill-fixture-gone","waybill-fixture-gone2 | waybill-fixture-gone3"]"#)
    );
    assert_counted(&s, "declared-dependencies-unresolved: 2 deb");
}

/// FR-002, FR-003, D5: opkg resolves a provided name, and a group whose
/// first member is absent gets its edge from a later one.
#[test]
fn opkg_resolves_provided_names_and_later_alternatives() {
    let s = opkg(&[
        ("waybill-fixture-app", "Depends: waybill-fixture-virtual, waybill-fixture-alt | waybill-fixture-cur"),
        ("waybill-fixture-provider", "Provides: waybill-fixture-virtual"),
        ("waybill-fixture-cur", ""),
    ]);
    assert_eq!(deps(&s.cdx, "waybill-fixture-app"), ["waybill-fixture-cur", "waybill-fixture-provider"]);
    assert!(all_c115(&s.cdx).is_empty(), "{:?}", all_c115(&s.cdx));
    assert_not_counted(&s);
}

/// FR-004, FR-005 for opkg.
#[test]
fn missing_opkg_dependencies_are_named_and_counted() {
    let s = opkg(&[("waybill-fixture-app", "Depends: waybill-fixture-gone, waybill-fixture-a | waybill-fixture-b")]);
    assert_eq!(
        c115(&s.cdx, "waybill-fixture-app").as_deref(),
        Some(r#"["waybill-fixture-a | waybill-fixture-b","waybill-fixture-gone"]"#)
    );
    assert_counted(&s, "declared-dependencies-unresolved: 2 opkg");
}

/// The control: dependencies that are installed resolve as before.
#[test]
fn installed_dependencies_resolve_as_before() {
    let s = deb(&[("waybill-fixture-app", "Depends: waybill-fixture-leaf (>= 1.0)"), ("waybill-fixture-leaf", "")]);
    assert_eq!(deps(&s.cdx, "waybill-fixture-app"), ["waybill-fixture-leaf"]);
    assert!(all_c115(&s.cdx).is_empty());
    assert_eq!(c104(&s.cdx).0, "complete", "{:?}", c104(&s.cdx));
}
