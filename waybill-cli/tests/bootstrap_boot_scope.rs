//! Spec 1671 (#1708) — under `--nix-closure`, the bootstrap compiler's boot
//! libraries are not in the artifact; the project compiler's keep milestone
//! 1276's exemption.
//!
//! Contract `specs/1671-boot-library-scope-closure/contracts/c203-bootstrap-compiler.md`.
//! The stub `nix` drives milestone 966's fixtures
//! (`fixtures/nix_closure_boot_versions/`), whose closure holds GHC 9.10.3
//! (the project's) and `ghc-binary-9.8.4` (the bootstrap). Every scan checks
//! `waybill sbom parity-check`.
//!
//! `WAYBILL_1671_DUMP=<dir>` copies each closure scan's three documents there,
//! for the measurement scripts in the spec's `measurements/` (T001a).

#![cfg(unix)]
#![allow(clippy::unwrap_used)]

use crate::common;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use common::nix_stub::{NixStub, Scan};
use serde_json::Value;

const BOOT_CONFIG: &str = "self: super: {\n  base = null;\n  process = null;\n  Win32 = null;\n  stm = null;\n  os-string = null;\n  ghc-prim = null;\n}\n";
const C203: &str = "waybill:scope-classification-source";
const C218: &str = "waybill:boot-library-compiler";
const PROJECT: &str = "ghc-9.10.3";
const BOOTSTRAP: &str = "ghc-binary-9.8.4";
const ROOT: &[&str] = &["--root-name", "waybill-fixture-root"];

fn dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/nix_closure_boot_versions")
}

fn read(name: &str) -> String {
    std::fs::read_to_string(dir().join(name)).unwrap()
}

struct Run {
    scan: Scan,
    _out: tempfile::TempDir,
}

fn scan(flags: &[&str], dump_as: Option<&str>) -> Run {
    let packages = read("hackage-packages.nix");
    let closure = read("closure.json");
    let out = tempfile::tempdir().unwrap();
    let mut argv = vec!["--no-deps-dev", "--no-clearly-defined"];
    argv.extend_from_slice(flags);
    argv.extend_from_slice(ROOT);
    let scan = NixStub {
        project: dir().join("project"),
        closure: &closure,
        package_set: Some((&packages, BOOT_CONFIG)),
        ..Default::default()
    }
    .scan_to(out.path(), "waybill", &argv);
    common::parity::assert_parity(out.path());
    if let (Some(stem), Some(dump)) = (dump_as, std::env::var_os("WAYBILL_1671_DUMP")) {
        let dump = PathBuf::from(dump);
        std::fs::create_dir_all(&dump).unwrap();
        for (doc, ext) in [(&scan.cdx, "cdx"), (&scan.spdx23, "spdx-2.3"), (&scan.spdx3, "spdx-3")] {
            std::fs::write(dump.join(format!("{stem}.{ext}.json")), serde_json::to_vec_pretty(doc).unwrap()).unwrap();
        }
    }
    Run { scan, _out: out }
}

fn closure_scan() -> Run {
    scan(&["--nix-closure"], Some("fixture"))
}

fn components(cdx: &Value) -> Vec<&Value> {
    let mut out = vec![&cdx["metadata"]["component"]];
    let mut stack: Vec<&Value> = cdx["components"].as_array().into_iter().flatten().collect();
    while let Some(c) = stack.pop() {
        out.push(c);
        stack.extend(c["components"].as_array().into_iter().flatten());
    }
    out
}

fn prop(c: &Value, name: &str) -> Option<String> {
    c["properties"]
        .as_array()?
        .iter()
        .find(|p| p["name"] == name)
        .and_then(|p| p["value"].as_str())
        .map(str::to_string)
}

/// CycloneDX boot libraries of one compiler label, by PURL.
fn boot_of<'a>(cdx: &'a Value, label: &str) -> BTreeMap<String, &'a Value> {
    components(cdx)
        .into_iter()
        .filter(|c| prop(c, C218).as_deref() == Some(label))
        .map(|c| (c["purl"].as_str().unwrap().to_string(), c))
        .collect()
}

/// SPDX 2.3 SPDXID -> PURL.
fn spdx23_purls(doc: &Value) -> BTreeMap<String, String> {
    doc["packages"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|p| {
            let purl = p["externalRefs"].as_array()?.iter().find(|r| r["referenceType"] == "purl")?["referenceLocator"].as_str()?;
            Some((p["SPDXID"].as_str()?.to_string(), purl.to_string()))
        })
        .collect()
}

/// SPDX 2.3 relationships as (type, subject PURL, object PURL).
fn spdx23_rels(doc: &Value) -> Vec<(String, String, String)> {
    let purl = spdx23_purls(doc);
    doc["relationships"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|r| {
            Some((
                r["relationshipType"].as_str()?.to_string(),
                purl.get(r["spdxElementId"].as_str()?)?.clone(),
                purl.get(r["relatedSpdxElement"].as_str()?)?.clone(),
            ))
        })
        .collect()
}

/// SPDX 2.3 C203 value per PURL.
fn spdx23_c203(doc: &Value) -> BTreeMap<String, String> {
    let purl = spdx23_purls(doc);
    let mut out = BTreeMap::new();
    for p in doc["packages"].as_array().into_iter().flatten() {
        for a in p["annotations"].as_array().into_iter().flatten() {
            let Ok(v) = serde_json::from_str::<Value>(a["comment"].as_str().unwrap_or("")) else { continue };
            if v["field"] == C203 {
                if let Some(pu) = purl.get(p["SPDXID"].as_str().unwrap()) {
                    out.insert(pu.clone(), v["value"].as_str().unwrap_or("").to_string());
                }
            }
        }
    }
    out
}

struct Spdx3 {
    /// (relationshipType, scope or "", from PURL, to PURL) for every
    /// relationship whose both ends are packages.
    rels: Vec<(String, String, String, String)>,
    c203: BTreeMap<String, String>,
}

fn spdx3(doc: &Value) -> Spdx3 {
    let graph = doc["@graph"].as_array().unwrap();
    let purl: BTreeMap<&str, &str> = graph.iter().filter_map(|e| Some((e["spdxId"].as_str()?, e["software_packageUrl"].as_str()?))).collect();
    let mut rels = Vec::new();
    let mut c203 = BTreeMap::new();
    for e in graph {
        match e["type"].as_str() {
            Some("Relationship" | "LifecycleScopedRelationship") => {
                let Some(from) = e["from"].as_str().and_then(|f| purl.get(f)) else { continue };
                for t in e["to"].as_array().into_iter().flatten() {
                    if let Some(to) = t.as_str().and_then(|t| purl.get(t)) {
                        rels.push((
                            e["relationshipType"].as_str().unwrap_or("").to_string(),
                            e["scope"].as_str().unwrap_or("").to_string(),
                            from.to_string(),
                            to.to_string(),
                        ));
                    }
                }
            }
            Some("Annotation") => {
                let Ok(v) = serde_json::from_str::<Value>(e["statement"].as_str().unwrap_or("")) else { continue };
                if v["field"] == C203 {
                    if let Some(p) = e["subject"].as_str().and_then(|s| purl.get(s)) {
                        c203.insert(p.to_string(), v["value"].as_str().unwrap_or("").to_string());
                    }
                }
            }
            _ => {}
        }
    }
    Spdx3 { rels, c203 }
}

fn root_purl(cdx: &Value) -> String {
    cdx["metadata"]["component"]["purl"].as_str().unwrap().to_string()
}

// ---------------------------------------------------------------------
// US1: bootstrap boot libraries are not in the artifact (FR-005, FR-007)
// ---------------------------------------------------------------------

/// The precondition that lets the tests below fail: both compilers have
/// boot libraries in the document.
fn the_fixture_holds_both_compilers_boot_libraries(run: &Run) {
    assert!(!boot_of(&run.scan.cdx, PROJECT).is_empty(), "no {PROJECT} boot libraries");
    assert!(!boot_of(&run.scan.cdx, BOOTSTRAP).is_empty(), "no {BOOTSTRAP} boot libraries");
}

fn bootstrap_boot_libraries_are_excluded_in_cyclonedx(run: &Run) {
    for (purl, c) in boot_of(&run.scan.cdx, BOOTSTRAP) {
        assert_eq!(c["scope"], "excluded", "{purl}");
        assert_eq!(prop(c, C203).as_deref(), Some("bootstrap-compiler"), "{purl}");
    }
}

/// SPDX 2.3: a `BUILD_TOOL_OF` to the root, the C203 value, and no plain
/// `DEPENDS_ON` into the library (spec 1654's edge typing follows the scope).
fn bootstrap_boot_libraries_are_build_typed_in_spdx23(run: &Run) {
    let root = root_purl(&run.scan.cdx);
    let rels = spdx23_rels(&run.scan.spdx23);
    let c203 = spdx23_c203(&run.scan.spdx23);
    let bootstrap = boot_of(&run.scan.cdx, BOOTSTRAP);
    let mut incoming_build = 0usize;
    for purl in bootstrap.keys() {
        assert!(rels.iter().any(|(t, s, o)| t == "BUILD_TOOL_OF" && s == purl && *o == root), "no BUILD_TOOL_OF {purl} -> {root}");
        assert!(!rels.iter().any(|(t, _, o)| t == "DEPENDS_ON" && o == purl), "a plain DEPENDS_ON into {purl}");
        incoming_build += rels.iter().filter(|(t, s, _)| t == "BUILD_DEPENDENCY_OF" && s == purl).count();
        assert_eq!(c203.get(purl).map(String::as_str), Some("bootstrap-compiler"), "{purl}");
    }
    assert!(incoming_build > 0, "CONTROL: no dependency edge into any bootstrap library was retyped");
}

/// SPDX 3: a `usesTool` from the root with `scope: build`, and every incoming
/// dependency edge `scope: build`.
fn bootstrap_boot_libraries_are_build_scoped_in_spdx3(run: &Run) {
    let root = root_purl(&run.scan.cdx);
    let doc = spdx3(&run.scan.spdx3);
    for purl in boot_of(&run.scan.cdx, BOOTSTRAP).keys() {
        assert!(
            doc.rels.iter().any(|(t, sc, f, to)| t == "usesTool" && sc == "build" && *f == root && to == purl),
            "no usesTool {root} -> {purl}"
        );
        for (t, sc, f, _) in doc.rels.iter().filter(|(t, _, _, to)| t == "dependsOn" && to == purl) {
            assert_eq!(sc, "build", "{t} {f} -> {purl}");
        }
        assert_eq!(doc.c203.get(purl).map(String::as_str), Some("bootstrap-compiler"), "{purl}");
    }
}

// ---------------------------------------------------------------------
// US2: project boot libraries keep their exemption (FR-006)
// ---------------------------------------------------------------------

fn project_boot_libraries_are_unscoped_in_every_format(run: &Run) {
    let project = boot_of(&run.scan.cdx, PROJECT);
    let rels = spdx23_rels(&run.scan.spdx23);
    let c203_23 = spdx23_c203(&run.scan.spdx23);
    let doc3 = spdx3(&run.scan.spdx3);
    for (purl, c) in &project {
        assert!(c.get("scope").is_none(), "{purl}: {}", c["scope"]);
        assert!(prop(c, C203).is_none(), "{purl}");
        assert!(!c203_23.contains_key(purl), "{purl}");
        assert!(!doc3.c203.contains_key(purl), "{purl}");
        assert!(!rels.iter().any(|(t, s, _)| t == "BUILD_TOOL_OF" && s == purl), "{purl}");
        assert!(!doc3.rels.iter().any(|(t, _, _, to)| t == "usesTool" && to == purl), "{purl}");
    }
}

// ---------------------------------------------------------------------
// US3: nothing else moves (FR-009, FR-010)
// ---------------------------------------------------------------------

/// FR-010: without `--nix-closure`, no boot library is marked.
#[test]
fn without_the_closure_no_boot_library_is_marked() {
    let run = scan(&[], None);
    for c in components(&run.scan.cdx).into_iter().filter(|c| prop(c, C218).is_some()) {
        assert!(c.get("scope").is_none(), "{}", c["purl"]);
        assert_ne!(prop(c, C203).as_deref(), Some("bootstrap-compiler"), "{}", c["purl"]);
    }
    assert!(!run.scan.spdx23.to_string().contains("bootstrap-compiler"));
    assert!(!run.scan.spdx3.to_string().contains("bootstrap-compiler"));
}

/// FR-009: the dependency edge set is the same in every format once types
/// are set aside — the pass retypes edges, it never adds or removes one.
fn the_edge_set_is_the_same_in_every_format(run: &Run) {
    let cdx: BTreeSet<(String, String)> = run.scan.cdx["dependencies"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|d| {
            let from = d["ref"].as_str().unwrap().to_string();
            d["dependsOn"].as_array().into_iter().flatten().filter_map(move |t| Some((from.clone(), t.as_str()?.to_string())))
        })
        .filter(|(a, b)| a.starts_with("pkg:hackage/") && b.starts_with("pkg:hackage/"))
        .collect();
    let spdx23: BTreeSet<(String, String)> = spdx23_rels(&run.scan.spdx23)
        .into_iter()
        .filter_map(|(t, s, o)| match t.as_str() {
            "DEPENDS_ON" => Some((s, o)),
            "BUILD_DEPENDENCY_OF" => Some((o, s)),
            _ => None,
        })
        .filter(|(a, b)| a.starts_with("pkg:hackage/") && b.starts_with("pkg:hackage/"))
        .collect();
    let spdx3: BTreeSet<(String, String)> = spdx3(&run.scan.spdx3)
        .rels
        .into_iter()
        .filter(|(t, ..)| t == "dependsOn")
        .map(|(_, _, f, to)| (f, to))
        .filter(|(a, b)| a.starts_with("pkg:hackage/") && b.starts_with("pkg:hackage/"))
        .collect();
    assert!(!cdx.is_empty());
    let into_bootstrap = boot_of(&run.scan.cdx, BOOTSTRAP);
    assert!(cdx.iter().any(|(_, b)| into_bootstrap.contains_key(b)), "CONTROL: no edge into a bootstrap library");
    assert_eq!(cdx, spdx23, "CycloneDX vs SPDX 2.3");
    assert_eq!(cdx, spdx3, "CycloneDX vs SPDX 3");
}

/// The bootstrap compiler's components this fixture held before spec 1679,
/// measured on the binary before the step existed (spec 1679 T007 CONTROL,
/// `measurements/affected-tests.md`).
const BOOTSTRAP_BEFORE_1679: &[&str] = &["pkg:hackage/base@4.19.2.0", "pkg:hackage/ghc-prim@0.11.0"];

/// Spec 1679 (#1759): the bootstrap compiler's whole set is in the document,
/// build-only in every format, and no component that is not build-only
/// depends on one it added (FR-001, FR-002, FR-004).
fn s1679_the_bootstrap_set_is_build_only_in_all_formats(r: &Run) {
    let cdx = &r.scan.cdx;
    let boot = boot_of(cdx, BOOTSTRAP);
    let added: BTreeSet<&str> =
        boot.keys().map(String::as_str).filter(|p| !BOOTSTRAP_BEFORE_1679.contains(p)).collect();
    let cabal = "pkg:hackage/Cabal@3.10.3.0";
    assert!(added.contains(cabal), "{cabal} is added: {added:?}");

    let c = boot[cabal];
    assert_eq!(c["scope"], "excluded");
    assert_eq!(prop(c, C203).as_deref(), Some("bootstrap-compiler"));
    assert_eq!(prop(c, "waybill:sbom-tier").as_deref(), Some("build"));

    let root = root_purl(cdx);
    let rels = spdx23_rels(&r.scan.spdx23);
    assert!(rels.iter().any(|(t, s, o)| t == "BUILD_TOOL_OF" && s == cabal && *o == root), "SPDX 2.3 BUILD_TOOL_OF");
    let doc3 = spdx3(&r.scan.spdx3);
    assert!(
        doc3.rels.iter().any(|(t, sc, f, to)| t == "usesTool" && sc == "build" && *f == root && to == cabal),
        "SPDX 3 usesTool, scope build"
    );

    // FR-004: whoever depends on an added component is itself build-only.
    let by_ref: BTreeMap<&str, &Value> =
        components(cdx).into_iter().filter_map(|c| Some((c["bom-ref"].as_str()?, c))).collect();
    let mut checked = 0;
    for d in cdx["dependencies"].as_array().into_iter().flatten() {
        let Some(from) = by_ref.get(d["ref"].as_str().unwrap_or("")) else { continue };
        for to in d["dependsOn"].as_array().into_iter().flatten().filter_map(|t| by_ref.get(t.as_str()?)) {
            if added.contains(to["purl"].as_str().unwrap_or("")) {
                checked += 1;
                assert_eq!(from["scope"], "excluded", "{} -> {} (FR-004)", from["purl"], to["purl"]);
            }
        }
    }
    assert!(checked > 0, "CONTROL: an added component is depended on by another added one");
}

/// Spec 2022: the checks above, each formerly its own test running `closure_scan()`,
/// run against one scan; a failure names every check that failed.
#[test]
fn the_shared_scan_passes_every_check() {
    let scan = closure_scan();
    crate::common::checks::run(
        &scan,
        &[
            ("the_fixture_holds_both_compilers_boot_libraries", the_fixture_holds_both_compilers_boot_libraries),
            ("bootstrap_boot_libraries_are_excluded_in_cyclonedx", bootstrap_boot_libraries_are_excluded_in_cyclonedx),
            ("bootstrap_boot_libraries_are_build_typed_in_spdx23", bootstrap_boot_libraries_are_build_typed_in_spdx23),
            ("bootstrap_boot_libraries_are_build_scoped_in_spdx3", bootstrap_boot_libraries_are_build_scoped_in_spdx3),
            ("project_boot_libraries_are_unscoped_in_every_format", project_boot_libraries_are_unscoped_in_every_format),
            ("the_edge_set_is_the_same_in_every_format", the_edge_set_is_the_same_in_every_format),
            ("s1679_the_bootstrap_set_is_build_only_in_all_formats", s1679_the_bootstrap_set_is_build_only_in_all_formats),
        ],
    );
}
