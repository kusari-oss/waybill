//! Spec 1976 (#2020, #2052, #2021): a crate's document holds what its
//! artifact links, with everything else scoped.
//!
//! Fixtures are under `tests/fixtures/artifact_contents/` (synthetic
//! `waybill-fixture-*` crates). Each scan runs on a copy of its fixture, so
//! spec 1975's debug check (a scan that writes into its tree exits 4) holds
//! for every scan here: each asserts exit 0.

#![allow(clippy::unwrap_used)]

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

const PREFIX: &str = "waybill-fixture-";

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/artifact_contents").join(name)
}

fn copy_tree(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_tree(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), &target).unwrap();
        }
    }
}

struct Scan {
    _tmp: tempfile::TempDir,
    out: PathBuf,
    stderr: String,
}

impl Scan {
    fn json(&self, file: &str) -> Value {
        serde_json::from_str(&std::fs::read_to_string(self.out.join(file)).unwrap()).unwrap()
    }
    fn cdx(&self) -> Value {
        self.json("doc.cdx.json")
    }
    fn spdx2(&self) -> Value {
        self.json("doc.spdx.json")
    }
    fn spdx3(&self) -> Value {
        self.json("doc.spdx3.json")
    }
    /// `--split`: each sub-document's CycloneDX by file name, prefix dropped.
    fn split(&self) -> BTreeMap<String, Value> {
        let dir = self.out.join("split");
        std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|f| f.ends_with(".cdx.json"))
            .map(|f| (f.replace(PREFIX, ""), serde_json::from_str(&std::fs::read_to_string(dir.join(&f)).unwrap()).unwrap()))
            .collect()
    }
}

/// Scans a copy of `fixture` twice: once whole (three formats), once with
/// `--split`. `extra` goes on both command lines; `env` on both processes.
fn scan(name: &str, extra: &[&str], env: &[(&str, &str)]) -> Scan {
    let tmp = tempfile::tempdir().unwrap();
    let tree = tmp.path().join(name);
    copy_tree(&fixture(name), &tree);
    let out = tmp.path().join("out");
    std::fs::create_dir_all(&out).unwrap();
    let bin = env!("CARGO_BIN_EXE_waybill");
    let mut whole = Command::new(bin);
    whole.args(["--offline", "sbom", "scan", "--path"]).arg(&tree).args([
        "--format",
        "cyclonedx-json,spdx-2.3-json,spdx-3-json",
    ]);
    whole.arg("--output").arg(format!("cyclonedx-json={}", out.join("doc.cdx.json").display()));
    whole.arg("--output").arg(format!("spdx-2.3-json={}", out.join("doc.spdx.json").display()));
    whole.arg("--output").arg(format!("spdx-3-json={}", out.join("doc.spdx3.json").display()));
    whole.args(extra).envs(env.iter().copied());
    let o = whole.output().unwrap();
    let stderr = String::from_utf8_lossy(&o.stderr).into_owned();
    assert!(o.status.success(), "whole scan of {name}: {:?}\n{stderr}", o.status);
    let mut split = Command::new(bin);
    split.args(["--offline", "sbom", "scan", "--path"]).arg(&tree).args(["--split", "--format", "cyclonedx-json"]);
    split.arg("--output-dir").arg(out.join("split"));
    split.args(extra).envs(env.iter().copied());
    let o = split.output().unwrap();
    assert!(o.status.success(), "split scan of {name}: {:?}\n{}", o.status, String::from_utf8_lossy(&o.stderr));
    Scan { _tmp: tmp, out, stderr }
}

fn walk(cs: &Value) -> Vec<&Value> {
    let mut out = Vec::new();
    for c in cs.as_array().into_iter().flatten() {
        out.push(c);
        out.extend(walk(&c["components"]));
    }
    out
}

fn short(name: &str) -> String {
    name.trim_start_matches(PREFIX).to_string()
}

fn prop<'a>(c: &'a Value, key: &str) -> Option<&'a str> {
    c["properties"].as_array()?.iter().find(|p| p["name"] == key)?["value"].as_str()
}

/// CycloneDX: each component's `name@version` → (scope, C42, C62).
fn scopes(doc: &Value) -> BTreeMap<String, (String, Option<String>, Option<String>)> {
    walk(&doc["components"])
        .into_iter()
        .map(|c| {
            (
                format!("{}@{}", short(c["name"].as_str().unwrap_or("")), c["version"].as_str().unwrap_or("")),
                (
                    c["scope"].as_str().unwrap_or("required").to_string(),
                    prop(c, "waybill:lifecycle-scope").map(str::to_string),
                    prop(c, "waybill:lifecycle-scope-derivation").map(str::to_string),
                ),
            )
        })
        .collect()
}

fn scope_of(doc: &Value, name_version: &str) -> String {
    let all = scopes(doc);
    let (scope, c42, _) = all.get(name_version).unwrap_or_else(|| panic!("{name_version} not in {all:?}"));
    c42.clone().unwrap_or_else(|| scope.clone())
}

/// SPDX 2.3 relationships among packages, as `from TYPE to` with names.
fn spdx2_edges(doc: &Value) -> BTreeSet<String> {
    let names: BTreeMap<&str, String> = doc["packages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| (p["SPDXID"].as_str().unwrap(), short(p["name"].as_str().unwrap())))
        .collect();
    doc["relationships"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|r| {
            let a = names.get(r["spdxElementId"].as_str()?)?;
            let b = names.get(r["relatedSpdxElement"].as_str()?)?;
            Some(format!("{a} {} {b}", r["relationshipType"].as_str()?))
        })
        .collect()
}

/// SPDX 3 `dependsOn` edges among packages, as `from -> to [scope]`.
fn spdx3_edges(doc: &Value) -> BTreeSet<String> {
    let graph = doc["@graph"].as_array().unwrap();
    let names: BTreeMap<&str, String> = graph
        .iter()
        .filter(|e| e["type"] == "software_Package")
        .map(|e| (e["spdxId"].as_str().unwrap(), short(e["name"].as_str().unwrap())))
        .collect();
    let mut out = BTreeSet::new();
    for e in graph.iter().filter(|e| e["relationshipType"] == "dependsOn") {
        let Some(from) = names.get(e["from"].as_str().unwrap_or("")) else { continue };
        for to in e["to"].as_array().into_iter().flatten() {
            if let Some(to) = names.get(to.as_str().unwrap_or("")) {
                out.insert(format!("{from} -> {to} [{}]", e["scope"].as_str().unwrap_or("-")));
            }
        }
    }
    out
}

fn split_names(doc: &Value) -> BTreeSet<String> {
    walk(&doc["components"])
        .into_iter()
        .map(|c| format!("{}@{}", short(c["name"].as_str().unwrap_or("")), c["version"].as_str().unwrap_or("")))
        .collect()
}

// ---------------------------------------------------------------------
// User Story 1: dev and build dependencies scoped in a crate's own document
// ---------------------------------------------------------------------

/// #2020 case A (control): a dev dependency no member uses normally.
#[test]
fn us1_a_dev_only_dependency_is_development() {
    let s = scan("case-a", &[], &[]);
    assert_eq!(scope_of(&s.cdx(), "hex@1.0.0"), "development");
    assert!(spdx2_edges(&s.spdx2()).contains("hex DEV_DEPENDENCY_OF fw"));
}

/// #2020 case B: dev in `fw`, normal in `tool`.
fn us1_a_dev_edge_to_what_another_member_ships(s: &Scan) {
    // The whole document: `tool` ships `hex`, so it is runtime; the edge
    // from `fw` is typed by `fw`'s manifest section.
    assert_eq!(scope_of(&s.cdx(), "hex@1.0.0"), "required");
    let e2 = spdx2_edges(&s.spdx2());
    assert!(e2.contains("hex DEV_DEPENDENCY_OF fw"), "{e2:?}");
    assert!(e2.contains("tool DEPENDS_ON hex"), "{e2:?}");
    let e3 = spdx3_edges(&s.spdx3());
    assert!(e3.contains("fw -> hex [development]"), "{e3:?}");
    assert!(e3.contains("tool -> hex [-]"), "{e3:?}");
    // Each member's own document.
    let split = s.split();
    assert_eq!(scope_of(&split["fw.cargo.cdx.json"], "hex@1.0.0"), "development");
    assert_eq!(scope_of(&split["fw.cargo.cdx.json"], "cfgif@1.0.0"), "required");
    assert_eq!(scope_of(&split["tool.cargo.cdx.json"], "hex@1.0.0"), "required");
}

/// #2020 case C: a dev dependency on another member, and what it pulls in.
#[test]
fn us1_a_dev_dependency_on_a_member() {
    let s = scan("case-c", &[], &[]);
    assert!(spdx2_edges(&s.spdx2()).contains("helper DEV_DEPENDENCY_OF fw"));
    let split = s.split();
    let fw = &split["fw.cargo.cdx.json"];
    assert_eq!(scope_of(fw, "helper@0.1.0"), "development");
    assert_eq!(scope_of(fw, "hex@1.0.0"), "development");
    assert_eq!(scope_of(fw, "cfgif@1.0.0"), "required");
    assert_eq!(scope_of(&split["helper.cargo.cdx.json"], "hex@1.0.0"), "required");
}

/// #2020's smaller case: no member has a `[dependencies]` table.
#[test]
fn us1_a_workspace_with_no_normal_dependencies() {
    let s = scan("case-d", &[], &[]);
    assert_eq!(scope_of(&s.cdx(), "hex@1.0.0"), "development");
    assert!(spdx2_edges(&s.spdx2()).contains("hex DEV_DEPENDENCY_OF fw"));
}

/// A proc-macro member and what only it uses are build-time (clarification 3).
#[test]
fn us1_a_proc_macro_is_build() {
    let s = scan("proc-macro", &[], &[]);
    let all = scopes(&s.cdx());
    for name in ["derive@0.1.0", "syn@2.0.0"] {
        let (scope, c42, c62) = &all[name];
        assert_eq!((scope.as_str(), c42.as_deref(), c62.as_deref()), ("excluded", Some("build"), Some("proc-macro")), "{name}");
    }
    assert_eq!(scope_of(&s.cdx(), "cfgif@1.0.0"), "required");
    assert!(spdx2_edges(&s.spdx2()).contains("derive BUILD_DEPENDENCY_OF fw"));
    let fw = &s.split()["fw.cargo.cdx.json"];
    assert_eq!(scope_of(fw, "derive@0.1.0"), "build");
    assert_eq!(scope_of(fw, "syn@2.0.0"), "build");
    assert_eq!(scope_of(fw, "cfgif@1.0.0"), "required");
}

// ---------------------------------------------------------------------
// User Story 2: a project's document follows only its own lockfile
// ---------------------------------------------------------------------

fn assert_own_lockfile(name: &str, eco: &str) {
    let s = scan(name, &[], &[]);
    let split = s.split();
    let app = split_names(&split[&format!("app.{eco}.cdx.json")]);
    let runner = split_names(&split[&format!("runner.{eco}.cdx.json")]);
    assert!(app.contains("leaf@1.0.0") && !app.contains("leaf@1.1.0"), "{name} app: {app:?}");
    assert!(runner.contains("leaf@1.1.0") && !runner.contains("leaf@1.0.0"), "{name} runner: {runner:?}");
    // The whole document keeps both edges of the merged node.
    let whole = s.cdx();
    let shared = whole["dependencies"]
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["ref"].as_str().unwrap_or("").contains("waybill-fixture-shared@1.0.0"))
        .unwrap();
    assert_eq!(shared["dependsOn"].as_array().unwrap().len(), 2, "{name}: {shared}");
}

#[test]
fn us2_a_cargo_project_follows_its_own_lockfile() {
    assert_own_lockfile("leak-cargo", "cargo");
}

#[test]
fn us2_an_npm_project_follows_its_own_lockfile() {
    assert_own_lockfile("leak-npm", "npm");
}

fn every_scan_leaves_its_tree_unchanged(s: &Scan) {
    // Spec 1975's check is on for every scan above (`.cargo/config.toml`);
    // a scan that wrote into its copy would have exited 4. This one names
    // the property for the suite: the check is set in this process.
    assert_eq!(std::env::var("WAYBILL_CHECK_SCAN_ROOT_UNCHANGED").as_deref(), Ok("1"));
    assert!(!s.stderr.contains("the scan changed files under the scan root"));
}

/// B2 (spec 1976, R7): SPDX carries the declared dev edge `fw → hex` that
/// CycloneDX cannot state, so the row is `CdxSubsetOfSpdx`. The two SPDX
/// documents agree, and a CycloneDX dev edge SPDX lacks is still reported.
fn us1_b2_parity_holds_for_a_declared_dev_edge(s: &Scan) {
    use waybill::parity::verdict::{row_verdict, Verdict};
    let b2 = waybill::parity::extractors::EXTRACTORS.iter().find(|e| e.row_id == "B2").unwrap();
    let cdx = (b2.cdx)(&s.cdx());
    let spdx23 = (b2.spdx23)(&s.spdx2());
    let spdx3 = (b2.spdx3)(&s.spdx3());
    assert_eq!(spdx23, spdx3, "the SPDX documents agree on dev edges");
    assert!(spdx23.iter().any(|e| e.contains("waybill-fixture-hex")), "{spdx23:?}");
    assert!(cdx.is_subset(&spdx23), "cdx={cdx:?} spdx={spdx23:?}");
    assert!(matches!(row_verdict(Some(b2.directional), true, &cdx, &spdx23, &spdx3), Verdict::Pass));
    // Control: a dev edge CycloneDX states and SPDX does not.
    let mut damaged = cdx.clone();
    damaged.insert("pkg:cargo/waybill-fixture-x@1.0.0->pkg:cargo/waybill-fixture-y@1.0.0".to_string());
    assert!(matches!(row_verdict(Some(b2.directional), true, &damaged, &spdx23, &spdx3), Verdict::Fail));
}

/// Spec 2022: the checks of `case-b`, each formerly its own test scanning
/// it (whole and `--split`), run against one scan; a failure names every
/// check that failed.
#[test]
fn case_b_passes_every_check() {
    let s = scan("case-b", &[], &[]);
    crate::common::checks::run(
        &s,
        &[
            ("us1_a_dev_edge_to_what_another_member_ships", us1_a_dev_edge_to_what_another_member_ships),
            ("every_scan_leaves_its_tree_unchanged", every_scan_leaves_its_tree_unchanged),
            ("us1_b2_parity_holds_for_a_declared_dev_edge", us1_b2_parity_holds_for_a_declared_dev_edge),
        ],
    );
}

// ---------------------------------------------------------------------
// User Story 3: an operator says what a crate is built as
// ---------------------------------------------------------------------

const ROM: &str = "-p waybill-fixture-rom --target riscv32imc-unknown-none-elf";

fn inclusion(doc: &Value, name_version: &str) -> (Option<String>, Option<String>) {
    let c = walk(&doc["components"])
        .into_iter()
        .find(|c| format!("{}@{}", short(c["name"].as_str().unwrap_or("")), c["version"].as_str().unwrap_or("")) == name_version)
        .unwrap_or_else(|| panic!("{name_version} not in the document"));
    (prop(c, "waybill:build-inclusion").map(str::to_string), prop(c, "waybill:build-inclusion-derivation").map(str::to_string))
}

fn not_needed(doc: &Value, name_version: &str) -> bool {
    inclusion(doc, name_version) == (Some("not-needed".into()), Some("cargo-configuration".into()))
}

/// The configured crate's own document: cargo's sets as scopes.
/// The configuration must have been applied: otherwise say why (C338's
/// record, and the scan's warning carrying cargo's own error).
fn assert_applied(s: &Scan) {
    let record = c338(&s.cdx());
    let applied = record[0]["results"].as_array().is_some_and(|r| !r.is_empty() && r.iter().all(|x| x["status"] == "applied"));
    assert!(applied, "not applied: {record}\nstderr:\n{}", s.stderr);
}

fn us3_a_configuration_scopes_the_crate_s_build(s: &Scan) {
    assert_applied(s);
    let split = s.split();
    let rom = &split["rom.cargo.cdx.json"];
    assert_eq!(scope_of(rom, "drivers@0.1.0"), "required");
    assert_eq!(scope_of(rom, "macros@0.1.0"), "build");
    assert_eq!(scope_of(rom, "macrohelp@0.1.0"), "build");
    assert_eq!(scopes(rom)["macros@0.1.0"].2.as_deref(), Some("proc-macro"));
    assert_eq!(scope_of(rom, "buildhelp@0.1.0"), "build");
    assert_eq!(scope_of(rom, "testkit@0.1.0"), "development");
    assert!(not_needed(rom, "winonly@0.1.0"), "the Windows-only crate is outside a RISC-V build");
    assert!(not_needed(rom, "featopt@0.1.0"), "the feature is not enabled");
    assert_eq!(scopes(rom)["winonly@0.1.0"].0, "excluded");
    // Another crate's document walks `drivers` unconfigured.
    let tool = &split["tool.cargo.cdx.json"];
    assert_eq!(scope_of(tool, "winonly@0.1.0"), "required");
    assert_eq!(inclusion(tool, "winonly@0.1.0"), (None, None));
    // The whole document: `tool` reaches `drivers`, so `winonly` ships.
    assert_eq!(inclusion(&s.cdx(), "winonly@0.1.0"), (None, None));
    // `featopt` has its own `Cargo.toml` under the scan root, so it is a
    // project of the repository: runtime there, with no mark.
    assert_eq!(scope_of(&s.cdx(), "featopt@0.1.0"), "required");
    assert_eq!(inclusion(&s.cdx(), "featopt@0.1.0"), (None, None));
}

/// Compile flags in the scanner's own environment do not reach the
/// configured build (macOS CI sets `RUSTFLAGS=-C split-debuginfo=unpacked`,
/// which rustc refuses for a RISC-V target).
#[test]
fn us3_ambient_rustflags_do_not_reach_the_configured_build() {
    let s = scan(
        "configured",
        &["--cargo-build-args", ROM],
        &[("RUSTFLAGS", "-C split-debuginfo=unpacked"), ("CARGO_BUILD_TARGET", "x86_64-pc-windows-msvc")],
    );
    assert_applied(&s);
    assert!(not_needed(&s.split()["rom.cargo.cdx.json"], "winonly@0.1.0"));
}

/// Features and targets change the configured build.
#[test]
fn us3_features_and_targets_select_crates() {
    let with_feature = scan("configured", &["--cargo-build-args", &format!("{ROM} --features extra")], &[]);
    assert_applied(&with_feature);
    let rom = &with_feature.split()["rom.cargo.cdx.json"];
    assert_eq!(scope_of(rom, "featopt@0.1.0"), "required");
    assert_eq!(inclusion(rom, "featopt@0.1.0"), (None, None));
    let windows = scan("configured", &["--cargo-build-args", "-p waybill-fixture-rom --target x86_64-pc-windows-msvc"], &[]);
    let rom = &windows.split()["rom.cargo.cdx.json"];
    assert_eq!(scope_of(rom, "winonly@0.1.0"), "required");
    assert_eq!(inclusion(rom, "winonly@0.1.0"), (None, None));
}

fn c338(doc: &Value) -> Value {
    let raw = doc["metadata"]["properties"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|p| p["name"] == "waybill:cargo-build-configurations")
        .and_then(|p| p["value"].as_str())
        .unwrap_or_else(|| panic!("no C338"));
    serde_json::from_str(raw).unwrap()
}

// ---------------------------------------------------------------------
// User Story 4: the document says what its scopes describe
// ---------------------------------------------------------------------

/// C338 for an applied configuration, the same in three formats.
fn us4_the_configuration_is_recorded(s: &Scan) {
    assert_applied(s);
    let record = c338(&s.cdx());
    let entry = &record[0];
    assert_eq!(entry["package"], "waybill-fixture-rom");
    assert_eq!(entry["target"], "riscv32imc-unknown-none-elf");
    let result = &entry["results"][0];
    assert_eq!(result["status"], "applied");
    assert_eq!(result["crate"], "pkg:cargo/waybill-fixture-rom@0.1.0");
    assert_eq!(result["unmatched"], 0);
    let c338 = waybill::parity::extractors::EXTRACTORS.iter().find(|e| e.row_id == "C338").unwrap();
    let (a, b, c) = ((c338.cdx)(&s.cdx()), (c338.spdx23)(&s.spdx2()), (c338.spdx3)(&s.spdx3()));
    assert!(!a.is_empty());
    assert_eq!(a, b);
    assert_eq!(b, c);
}

/// Spec 2022: the checks of `configured` with `--cargo-build-args ROM` and
/// no added environment, each formerly its own test scanning it, run
/// against one scan; a failure names every check that failed.
/// `us3_ambient_rustflags_do_not_reach_the_configured_build` sets compile
/// flags in the environment, so it scans for itself.
#[test]
fn the_rom_configuration_passes_every_check() {
    let s = scan("configured", &["--cargo-build-args", ROM], &[]);
    crate::common::checks::run(
        &s,
        &[
            ("us3_a_configuration_scopes_the_crate_s_build", us3_a_configuration_scopes_the_crate_s_build),
            ("us4_the_configuration_is_recorded", us4_the_configuration_is_recorded),
        ],
    );
}

/// A document with C338 and the volatile fields removed.
fn without_c338(mut doc: Value) -> Value {
    doc["serialNumber"] = Value::Null;
    doc["metadata"]["timestamp"] = Value::Null;
    if let Some(props) = doc["metadata"]["properties"].as_array_mut() {
        props.retain(|p| p["name"] != "waybill:cargo-build-configurations");
    }
    doc
}

fn assert_not_applied(env: &[(&str, &str)], args: &str, reason: &str) {
    let with = scan("configured", &["--cargo-build-args", args], env);
    let record = c338(&with.cdx());
    let got = record[0]["results"][0]["reason"].as_str().or(record[0]["reason"].as_str()).unwrap_or("");
    assert_eq!(got, reason, "{record}");
    let without = scan("configured", &[], env);
    assert_eq!(without_c338(with.cdx()), without_c338(without.cdx()), "a configuration not applied changes nothing else");
}

#[test]
fn us4_an_unknown_package_is_recorded() {
    assert_not_applied(&[], "-p waybill-fixture-nope", "package-not-found");
}

#[cfg(unix)]
fn fake_cargo(dir: &Path, stderr: &str) -> String {
    use std::os::unix::fs::PermissionsExt;
    let bin = dir.join("cargo");
    std::fs::write(&bin, format!("#!/bin/sh\necho '{stderr}' >&2\nexit 101\n")).unwrap();
    std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o755)).unwrap();
    dir.display().to_string()
}

#[cfg(unix)]
#[test]
fn us4_cargo_absent_is_recorded() {
    let empty = tempfile::tempdir().unwrap();
    let path = empty.path().display().to_string();
    assert_not_applied(&[("PATH", path.as_str())], ROM, "cargo-not-found");
}

#[cfg(unix)]
#[test]
fn us4_a_toolchain_not_installed_is_recorded() {
    let dir = tempfile::tempdir().unwrap();
    let path = fake_cargo(dir.path(), "error: toolchain '1.94.1-x86_64-unknown-linux-gnu' is not installed");
    assert_not_applied(&[("PATH", path.as_str())], ROM, "toolchain-not-installed");
}

#[cfg(unix)]
#[test]
fn us4_an_incomplete_cache_is_recorded() {
    let dir = tempfile::tempdir().unwrap();
    let path = fake_cargo(dir.path(), "error: failed to download `x v0.1.0`; attempting to make an HTTP request, but --offline was specified");
    assert_not_applied(&[("PATH", path.as_str())], ROM, "cache-incomplete");
}

#[test]
fn us3_a_repeated_package_is_refused() {
    let tmp = tempfile::tempdir().unwrap();
    let o = Command::new(env!("CARGO_BIN_EXE_waybill"))
        .args(["--offline", "sbom", "scan", "--path"])
        .arg(fixture("configured"))
        .args(["--cargo-build-args", ROM, "--cargo-build-args", "-p waybill-fixture-rom", "--output"])
        .arg(tmp.path().join("x.json"))
        .output()
        .unwrap();
    assert!(!o.status.success());
    assert!(String::from_utf8_lossy(&o.stderr).contains("names `waybill-fixture-rom` twice"));
    let bad = Command::new(env!("CARGO_BIN_EXE_waybill"))
        .args(["--offline", "sbom", "scan", "--path"])
        .arg(fixture("configured"))
        .args(["--cargo-build-args", "-p waybill-fixture-rom --release"])
        .output()
        .unwrap();
    assert_eq!(bad.status.code(), Some(2), "a refused argument is a usage error");
    assert!(String::from_utf8_lossy(&bad.stderr).contains("`--release` is not accepted"));
}
