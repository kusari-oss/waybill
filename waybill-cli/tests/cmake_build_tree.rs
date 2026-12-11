//! Spec 1653 (#1535): read a CMake build tree to settle what a build used.
//!
//! Contracts: `specs/1653-cmake-build-tree/contracts/{cli,settlement,annotations}.md`.
//! Fixtures under `tests/fixtures/cmake_build_tree/<config>/` are reduced
//! copies of real build trees captured by the spec's probe
//! (`specs/1653-cmake-build-tree/measurements/probe/`, CMake 3.31.6, Ninja):
//! `fetch`, `system`, `confonly`, `failed`. `materialise` copies one into a
//! temp dir and substitutes the `@SRC@`/`@BUILD@`/`@PREFIX@`/`@DEPS@`
//! placeholders `reduce.py` left in place of the probe's absolute paths.

#![allow(clippy::unwrap_used)]

#[allow(unused_imports)]

use crate::common;
#[allow(unused_imports)]
use crate::corpus_harness_195;
#[allow(unused_imports)]
use crate::cmake_bt_harness;

use std::path::{Path, PathBuf};

use common::cmake_fetch::{cdx_components, prop};
use corpus_harness_195::layer2_golden::masked_difference;
use serde_json::Value;

use cmake_bt_harness::*;

const GOLDEN_ENV: &str = "WAYBILL_UPDATE_BUILD_TREE_GOLDENS";

#[test]
fn source_only_is_byte_identical_to_main() {
    let f = materialise("fetch");
    let (out, files, _dir) = run(&f.fx, &f.src, &[]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let read = |p: &Path| serde_json::from_slice::<Value>(&std::fs::read(p).unwrap()).unwrap();
    let dir = fixture_dir("ctl-golden");
    let docs = [("cdx.json", read(&files[0])), ("spdx-2.3.json", read(&files[1])), ("spdx-3.json", read(&files[2]))];
    assert!(!docs[0].1.to_string().contains(C246), "no C246 without the flag");
    if std::env::var_os(GOLDEN_ENV).is_some() {
        std::fs::create_dir_all(&dir).unwrap();
        for (name, doc) in &docs {
            std::fs::write(dir.join(name), serde_json::to_string_pretty(&masked(doc, &f)).unwrap() + "\n").unwrap();
        }
        return;
    }
    for (name, doc) in &docs {
        let want: Value = serde_json::from_str(&std::fs::read_to_string(dir.join(name)).unwrap()).unwrap();
        let got = masked(doc, &f);
        assert!(got == want, "control {name} differs from main's golden; {}", masked_difference(&want, &got).unwrap_or_default());
    }
}

// ---------------------------------------------------------------------
// US1 (T014, T015): a fallback's outcome is stated, not guessed.
// ---------------------------------------------------------------------
#[test]
fn fetchcontent_fallback_taken_is_in_scope() {
    let f = materialise("fetch");
    let s = checked(&f, &[&f.build]);
    let c = named(&s, "hdronly");
    assert_eq!(scope(c), "required", "taken: in scope: {c}");
    assert!(prop(c, C122).is_none(), "taken: no C122: {c}");
    let v = settlement(&s, "hdronly");
    assert_eq!(v["state"], "taken");
    // `compile-include` is US3's: the project's unit includes its population.
    assert_eq!(basis(&v), ["cache-source-dir", "compile-include", "deps-src-dir", "fetchcontent-source-dir-entry"]);
    assert_eq!(v["builds"], serde_json::json!(["build:."]));
    assert_eq!(v["build-only"], false);
    let cov = coverage_bt(&s).unwrap();
    assert_eq!(cov["build-dirs"], 1, "sub-builds are not build directories: {cov}");
    assert_eq!(cov["signal-disagreements"], 0, "{cov}");
    assert_eq!(cov["source-mismatch"], 0, "{cov}");
    // T021: the INFO summary, with no host path in it (FR-006).
    let line = s.log.lines().find(|l| l.contains("fetch declarations settled (spec 1653)")).unwrap_or_else(|| panic!("no settlement summary in: {}", s.log));
    assert!(line.contains("taken=") && line.contains("build_dirs=1"), "{line}");
    assert!(!line.contains(&*f.fx.path("").to_string_lossy()), "{line}");
}

#[test]
fn fetchcontent_found_on_the_system_is_not_taken() {
    let f = materialise("system");
    let s = checked(&f, &[&f.build]);
    let c = named(&s, "hdronly");
    assert_eq!(scope(c), "excluded", "not taken: source scope kept: {c}");
    assert_eq!(prop(c, C122), Some("cmake-find-package-args"), "{c}");
    let v = settlement(&s, "hdronly");
    assert_eq!(v["state"], "not-taken");
    assert_eq!(basis(&v), ["cache-package-dir", "compile-include"]);
}

#[test]
fn declared_never_made_available_has_no_evidence() {
    let f = materialise("fetch");
    let s = scan_bt(&f, &[&f.build]);
    let v = settlement(&s, "neverused");
    assert_eq!(v, serde_json::json!({"basis": [], "build-only": false, "state": "no-evidence"}));
    assert_eq!(scope(named(&s, "neverused")), "required", "no evidence never narrows scope");
}

#[test]
fn externalproject_taken_and_mixed_case_names() {
    let f = materialise("fetch");
    let s = scan_bt(&f, &[&f.build]);
    for n in ["extproj", "extgit", "ExtMixed"] {
        let v = settlement(&s, n);
        assert_eq!(v["state"], "taken", "{n}: {v}");
        assert_eq!(basis(&v), ["download-stamp"], "{n}");
    }
    assert_eq!(settlement(&s, "MixedCase")["state"], "taken", "FetchContent keys fold case (R1, T004)");
}

#[test]
fn externalproject_without_download_is_incomplete() {
    for config in ["confonly", "failed"] {
        let f = materialise(config);
        let s = scan_bt(&f, &[&f.build]);
        let v = settlement(&s, "extproj");
        assert_eq!(v["state"], "incomplete", "{config}: {v}");
        assert_eq!(basis(&v), ["stamp-dir-only"], "{config}");
        assert_eq!(scope(named(&s, "extproj")), "required", "{config}: scope unchanged");
        // FetchContent populates at configure time (R1).
        assert_eq!(settlement(&s, "hdronly")["state"], "taken", "{config}");
    }
}

#[test]
fn a_source_dir_override_is_taken_and_its_path_is_not_emitted() {
    let f = materialise("fetch");
    let cache = f.build.join("CMakeCache.txt");
    let local = f.fx.path("local-urldep");
    std::fs::create_dir_all(&local).unwrap();
    let text = std::fs::read_to_string(&cache)
        .unwrap()
        .replace("FETCHCONTENT_SOURCE_DIR_URLDEP:PATH=\n", &format!("FETCHCONTENT_SOURCE_DIR_URLDEP:PATH={}\n", local.display()));
    std::fs::write(&cache, text).unwrap();
    let s = checked(&f, &[&f.build]);
    let v = settlement(&s, "urldep");
    assert_eq!(v["state"], "taken");
    assert!(basis(&v).contains(&"source-dir-override"), "{v}");
}

#[test]
fn a_population_no_declaration_accounts_for_is_build_only() {
    let f = materialise("fetch");
    std::fs::create_dir_all(f.build.join("_deps/orphan-src")).unwrap();
    let s = checked(&f, &[&f.build]);
    let c = named(&s, "orphan");
    assert_eq!(scope(c), "required");
    assert_eq!(prop(c, "waybill:source-mechanism"), Some("cmake-fetchcontent"));
    let v = settlement(&s, "orphan");
    assert_eq!(v["build-only"], true);
    assert_eq!(v["state"], "taken");
    assert_eq!(coverage_bt(&s).unwrap()["build-only"], 1);
}

#[test]
fn two_build_trees_taken_wins_and_the_conflict_is_counted() {
    let f = materialise("fetch");
    // A second tree configured from the same source, where hdronly was found.
    let g = materialise("system");
    let second = f.fx.path("build-system");
    copy_tree(&g.build, &second, &|t: &str| {
        t.replace(&g.src.to_string_lossy().to_string(), &f.src.to_string_lossy())
            .replace(&g.build.to_string_lossy().to_string(), &second.to_string_lossy())
    });
    let s = checked(&f, &[&f.build, &second]);
    let v = settlement(&s, "hdronly");
    assert_eq!(v["state"], "taken");
    assert_eq!(v["builds"], serde_json::json!(["build1:."]), "only the tree that took it gave evidence");
    let cov = coverage_bt(&s).unwrap();
    assert_eq!(cov["build-trees"], 2);
    assert_eq!(cov["build-dirs"], 2);
    assert!(cov["conflicts"].as_u64().unwrap() >= 1, "{cov}");
}

#[test]
fn a_taken_fetch_under_build_testing_keeps_test_scope() {
    let f = materialise("fetch");
    let lists = f.src.join("CMakeLists.txt");
    let text = std::fs::read_to_string(&lists).unwrap();
    // Wrap urldep's declaration in BUILD_TESTING.
    let text = text.replacen("FetchContent_Declare(urldep", "if(BUILD_TESTING)\nFetchContent_Declare(urldep", 1).replacen(
        "URL_HASH SHA256=${URLDEP_SHA256})",
        "URL_HASH SHA256=${URLDEP_SHA256})\nendif()",
        1,
    );
    std::fs::write(&lists, text).unwrap();
    let s = scan_bt(&f, &[&f.build]);
    let c = named(&s, "urldep");
    assert_eq!(settlement(&s, "urldep")["state"], "taken");
    assert_eq!(prop(c, "waybill:lifecycle-scope-derivation"), Some("cmake-build-testing"), "Test outranks taken: {c}");
}

#[test]
fn repeatable() {
    let f = materialise("fetch");
    let first = scan_bt(&f, &[&f.build]);
    for _ in 1..5 {
        let again = scan_bt(&f, &[&f.build]);
        for (name, a, b) in [("cdx", &first.cdx, &again.cdx), ("spdx23", &first.spdx23, &again.spdx23), ("spdx3", &first.spdx3, &again.spdx3)] {
            let (a, b) = (masked(a, &f), masked(b, &f));
            assert!(a == b, "{name}: two scans differ; {}", masked_difference(&a, &b).unwrap_or_default());
        }
    }
}

#[test]
fn a_missing_build_tree_is_an_operator_error() {
    let f = materialise("fetch");
    let missing = f.fx.path("nope");
    let (out, _, _d) = run(&f.fx, &f.src, &["--cmake-build-tree".as_ref(), missing.as_os_str()]);
    assert_eq!(out.status.code(), Some(2), "{}", String::from_utf8_lossy(&out.stderr));
    assert!(String::from_utf8_lossy(&out.stderr).contains("--cmake-build-tree"));
}

// ---------------------------------------------------------------------
// US2 (T022): conditions are evaluated against the configuration built.
// ---------------------------------------------------------------------

/// Replace one cache line in `f`'s build tree.
fn set_cache(f: &Fixture, from: &str, to: &str) {
    let cache = f.build.join("CMakeCache.txt");
    let text = std::fs::read_to_string(&cache).unwrap();
    assert!(text.contains(from), "fixture cache has {from}");
    std::fs::write(&cache, text.replace(from, to)).unwrap();
}

#[test]
fn a_cache_string_comparison_is_decided_by_the_configured_value() {
    // #1656: source-only, `BACKEND STREQUAL B` is unknown and bdep is in scope.
    let f = materialise("fetch");
    let s = checked(&f, &[&f.build]);
    let c = named(&s, "bdep");
    assert_eq!(scope(c), "excluded", "BACKEND=A configured: bdep is optional: {c}");
    assert_eq!(prop(c, C122), Some("cmake-conditional"), "{c}");
    assert_eq!(settlement(&s, "bdep")["state"], "no-evidence");
    let cov = coverage_bt(&s).unwrap();
    assert!(cov["configured-values-applied"].as_u64().unwrap() >= 1, "{cov}");

    let g = materialise("system");
    let s = checked(&g, &[&g.build]);
    assert_eq!(scope(named(&s, "bdep")), "required", "BACKEND=B configured: in scope");
}

#[test]
fn a_default_off_option_configured_on_is_in_scope_without_a_population() {
    let f = materialise("fetch");
    set_cache(&f, "WITH_EXTRA:BOOL=OFF", "WITH_EXTRA:BOOL=ON");
    let s = checked(&f, &[&f.build]);
    let c = named(&s, "extra");
    assert_eq!(scope(c), "required", "configured ON: in scope: {c}");
    assert!(prop(c, C122).is_none(), "{c}");
    assert_eq!(settlement(&s, "extra")["state"], "no-evidence", "decided by the condition, not by a population");
}

#[test]
fn builds_that_configured_different_values_leave_the_condition_unknown() {
    // Two builds of one source, neither populating bdep: BACKEND is A in one
    // and B in the other, so the comparison is unknown and bdep stays in
    // scope (spec 1641 FR-004). One build alone (A) makes it optional.
    let f = materialise("fetch");
    let second = f.fx.path("build-b");
    let (b1, b2) = (f.build.to_string_lossy().to_string(), second.to_string_lossy().to_string());
    copy_tree(&f.build, &second, &|t: &str| t.replace(&b1, &b2).replace("BACKEND:STRING=A", "BACKEND:STRING=B"));
    let s = checked(&f, &[&f.build, &second]);
    let c = named(&s, "bdep");
    assert_eq!(scope(c), "required", "{c}");
    assert_eq!(settlement(&s, "bdep")["state"], "no-evidence", "decided by the conflict, not by a population");
}

#[test]
fn a_package_search_follows_the_configured_value() {
    let f = materialise("fetch");
    let lists = f.src.join("CMakeLists.txt");
    let text = std::fs::read_to_string(&lists).unwrap() + "if(WITH_EXTRA)\n  find_package(WaybillFixtureSearched)\nendif()\n";
    std::fs::write(&lists, text).unwrap();
    let s = scan_bt(&f, &[&f.build]);
    let c = named(&s, "waybillfixturesearched");
    assert_eq!(scope(c), "excluded", "WITH_EXTRA=OFF configured: {c}");
    set_cache(&f, "WITH_EXTRA:BOOL=OFF", "WITH_EXTRA:BOOL=ON");
    let s = scan_bt(&f, &[&f.build]);
    assert_eq!(scope(named(&s, "waybillfixturesearched")), "required");
}


// ---------------------------------------------------------------------
// US3: compile edges (FR-009)
// ---------------------------------------------------------------------

fn purl_of_named(s: &Scan, name: &str) -> String {
    named(s, name)["purl"].as_str().unwrap().to_string()
}

fn cdx_edges(cdx: &Value) -> std::collections::BTreeSet<(String, String)> {
    cdx["dependencies"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|d| {
            let from = d["ref"].as_str().unwrap().to_string();
            d["dependsOn"].as_array().into_iter().flatten().filter_map(move |t| t.as_str().map(|t| (from.clone(), t.to_string())))
        })
        .collect()
}

fn spdx23_edges(doc: &Value) -> std::collections::BTreeSet<(String, String)> {
    let purl_of: std::collections::BTreeMap<&str, &str> = doc["packages"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|p| {
            let purl = p["externalRefs"].as_array()?.iter().find(|r| r["referenceType"] == "purl")?["referenceLocator"].as_str()?;
            Some((p["SPDXID"].as_str()?, purl))
        })
        .collect();
    // An edge to an optional or test component is written reversed, as
    // `<dep> OPTIONAL_DEPENDENCY_OF <project>` (milestone 179).
    doc["relationships"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|r| {
            let a = purl_of.get(r["spdxElementId"].as_str()?)?;
            let b = purl_of.get(r["relatedSpdxElement"].as_str()?)?;
            match r["relationshipType"].as_str()? {
                "DEPENDS_ON" => Some((a.to_string(), b.to_string())),
                t if t.ends_with("_DEPENDENCY_OF") => Some((b.to_string(), a.to_string())),
                _ => None,
            }
        })
        .collect()
}

fn spdx3_edges(doc: &Value) -> std::collections::BTreeSet<(String, String)> {
    let graph = doc["@graph"].as_array().unwrap();
    let purl_of: std::collections::BTreeMap<&str, &str> =
        graph.iter().filter_map(|e| Some((e["spdxId"].as_str()?, e["software_packageUrl"].as_str()?))).collect();
    graph
        .iter()
        .filter(|e| e["type"] == "Relationship" && e["relationshipType"] == "dependsOn")
        .flat_map(|e| {
            let from = e["from"].as_str().and_then(|f| purl_of.get(f)).map(|s| s.to_string());
            e["to"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|t| purl_of.get(t.as_str()?).map(|s| s.to_string()))
                .filter_map(move |to| from.clone().map(|f| (f, to)))
                .collect::<Vec<_>>()
        })
        .collect()
}

/// The edge `from → to` in all three formats.
fn assert_edge(s: &Scan, from: &str, to: &str) {
    let e = (from.to_string(), to.to_string());
    assert!(cdx_edges(&s.cdx).contains(&e), "CycloneDX: {from} -> {to}");
    assert!(spdx23_edges(&s.spdx23).contains(&e), "SPDX 2.3: {from} -> {to}");
    assert!(spdx3_edges(&s.spdx3).contains(&e), "SPDX 3: {from} -> {to}");
}

fn edit_compile_db(f: &Fixture, from: &str, to: &str) {
    let p = f.build.join("compile_commands.json");
    let text = std::fs::read_to_string(&p).unwrap();
    assert!(text.contains(from), "fixture drift: {from}");
    std::fs::write(&p, text.replacen(from, to, 1)).unwrap();
}

/// The project's own translation unit includes `hdronly` and `urldep` from
/// their populations: two compile edges, and `compile-include` in both
/// bases. `MixedCase` is only compiled against itself, by its own unit.
#[test]
fn includes_into_populations_are_compile_edges() {
    let f = materialise("fetch");
    let s = checked(&f, &[&f.build]);
    let probe = purl_of_named(&s, "probe");
    for dep in ["hdronly", "urldep"] {
        assert_edge(&s, &probe, &purl_of_named(&s, dep));
        let v = settlement(&s, dep);
        assert!(basis(&v).contains(&"compile-include"), "{dep}: {v}");
        assert_eq!(v["state"], "taken", "{dep}: {v}");
    }
    let mixed = settlement(&s, "MixedCase");
    assert!(!basis(&mixed).contains(&"compile-include"), "a dependency compiling itself is not the project compiling against it: {mixed}");
    let cov = coverage_bt(&s).unwrap();
    assert_eq!(cov["compile-edges"], 2, "{cov}");
    assert_eq!(cov["include-dirs-unresolved"], 0, "{cov}");
    assert_eq!(cov["unreadable-files"], 0, "{cov}");
}

/// FX/system: `hdronly` came from the install prefix its `hdronly_DIR`
/// names. The edge is the same; the fetch stays *not taken* and out of
/// scope, because compile evidence alone changes no scope (FR-009).
#[test]
fn an_include_under_a_package_prefix_is_a_compile_edge_and_scope_is_unchanged() {
    let f = materialise("system");
    let s = checked(&f, &[&f.build]);
    let hdronly = named(&s, "hdronly");
    assert_eq!(scope(hdronly), "excluded", "compile evidence changes no scope: {hdronly}");
    assert_edge(&s, &purl_of_named(&s, "probe"), &purl_of_named(&s, "hdronly"));
    let v = settlement(&s, "hdronly");
    assert_eq!(v["state"], "not-taken", "{v}");
    assert_eq!(basis(&v), ["cache-package-dir", "compile-include"]);
    assert_eq!(coverage_bt(&s).unwrap()["compile-edges"], 2);
}

/// No compilation database, or TheRock's 0-byte one (measurements/therock.md):
/// no compile edge is claimed, and nothing is unreadable.
#[test]
fn without_a_compile_database_nothing_is_claimed() {
    for contents in [None, Some("")] {
        let f = materialise("fetch");
        let db = f.build.join("compile_commands.json");
        match contents {
            None => std::fs::remove_file(&db).unwrap(),
            Some(c) => std::fs::write(&db, c).unwrap(),
        }
        let s = checked(&f, &[&f.build]);
        let cov = coverage_bt(&s).unwrap();
        assert_eq!(cov["compile-edges"], 0, "{contents:?}: {cov}");
        assert_eq!(cov["unreadable-files"], 0, "{contents:?}: {cov}");
        assert!(!basis(&settlement(&s, "hdronly")).contains(&"compile-include"));
    }
}

#[test]
fn a_malformed_compile_database_is_counted_not_fatal() {
    let f = materialise("fetch");
    std::fs::write(f.build.join("compile_commands.json"), "[{\"directory\": ").unwrap();
    let s = checked(&f, &[&f.build]);
    let cov = coverage_bt(&s).unwrap();
    assert_eq!(cov["unreadable-files"], 1, "{cov}");
    assert_eq!(cov["compile-edges"], 0, "{cov}");
}

/// An include directory no component accounts for is counted, never
/// emitted. The project's own directories are not counted.
#[test]
fn an_unresolved_include_directory_is_counted_and_not_emitted() {
    let f = materialise("fetch");
    let outside = f.fx.path("elsewhere/include");
    std::fs::create_dir_all(&outside).unwrap();
    std::fs::create_dir_all(f.src.join("include")).unwrap();
    let extra = format!("-isystem {} -I{}/include -Igenerated -I", outside.display(), f.src.display());
    edit_compile_db(&f, "-I", &extra);
    let s = checked(&f, &[&f.build]);
    let cov = coverage_bt(&s).unwrap();
    assert_eq!(cov["include-dirs-unresolved"], 1, "{cov}");
    assert_eq!(cov["compile-edges"], 2, "{cov}");
}

/// Rule 4: an include directory inside a git submodule is an edge to the
/// submodule's component. Declarations alone give no such edge.
#[test]
fn an_include_inside_a_submodule_is_an_edge_to_it() {
    let f = materialise("fetch");
    f.fx.repo("subdep");
    f.fx.write("subdep/include/sub.h", "\n");
    f.fx.git(&f.fx.path("subdep"), &["add", "."]);
    f.fx.git(&f.fx.path("subdep"), &["commit", "-q", "-m", "headers"]);
    f.fx.add_submodule("tree", "subdep", "vendor/sub");
    let before = scan_bt(&f, &[&f.build]);
    let sub = cdx_components(&before.cdx)
        .into_iter()
        .find(|c| c["purl"].as_str().is_some_and(|p| p.contains("subdep")))
        .unwrap_or_else(|| panic!("no submodule component: {:#?}", cdx_components(&before.cdx)))["purl"]
        .as_str()
        .unwrap()
        .to_string();
    let probe = purl_of_named(&before, "probe");
    assert!(!cdx_edges(&before.cdx).contains(&(probe.clone(), sub.clone())), "control: no edge before");
    edit_compile_db(&f, "-I", &format!("-I{}/vendor/sub/include -I", f.src.display()));
    // Not `checked`: a submodule added by local path carries that path in
    // its own identity (spec 1530), which is not this feature's output.
    let s = scan_bt(&f, &[&f.build]);
    parity(&s);
    assert_edge(&s, &probe, &sub);
    assert_eq!(coverage_bt(&s).unwrap()["compile-edges"], 3);
}

/// #1717 review, finding 2: a Find-module cache entry is not a package
/// directory. `ZLIB_INCLUDE_DIR=<prefix>/include` shares `hdronly_DIR`'s
/// prefix; counted as a package, it tied with `hdronly` in rule 3, which
/// then resolved the include to nothing and dropped `compile-include`.
#[test]
fn a_find_module_include_dir_is_not_a_package_prefix() {
    let f = materialise("system");
    let cache = f.build.join("CMakeCache.txt");
    let text = std::fs::read_to_string(&cache).unwrap();
    let dir = text.lines().find_map(|l| l.strip_prefix("hdronly_DIR:PATH=")).expect("fixture drift: hdronly_DIR").to_string();
    let prefix = dir.strip_suffix("/lib/cmake/hdronly").expect("fixture drift: hdronly_DIR layout");
    std::fs::write(&cache, format!("{text}\n//Path to a file.\nZLIB_INCLUDE_DIR:PATH={prefix}/include\n")).unwrap();
    // The fixture has a file-API reply, which is preferred (US4): the same
    // entry goes into its cache, with the `HELPSTRING` a Find module writes.
    let reply = reply_file(&f, "cache-v2-");
    let mut v: Value = serde_json::from_str(&std::fs::read_to_string(&reply).unwrap()).unwrap();
    v["entries"].as_array_mut().expect("fixture drift: cache-v2 entries").push(serde_json::json!({
        "name": "ZLIB_INCLUDE_DIR", "type": "PATH", "value": format!("{prefix}/include"),
        "properties": [{ "name": "HELPSTRING", "value": "Path to a file." }],
    }));
    std::fs::write(&reply, serde_json::to_string(&v).unwrap()).unwrap();
    for source in ["the reply", "CMakeCache.txt"] {
        let s = checked(&f, &[&f.build]);
        assert_eq!(coverage_bt(&s).unwrap()["file-api-replies"], u64::from(source == "the reply"), "{source}");
        assert_eq!(basis(&settlement(&s, "hdronly")), ["cache-package-dir", "compile-include"], "{source}");
        let cov = coverage_bt(&s).unwrap();
        assert_eq!(cov["include-dirs-unresolved"], 0, "{source}: {cov}");
        std::fs::remove_dir_all(f.build.join(".cmake")).ok();
    }
}

// ---------------------------------------------------------------------
// US4: the file API (FR-010)
// ---------------------------------------------------------------------

fn reply_dir(f: &Fixture) -> PathBuf {
    f.build.join(".cmake/api/v1/reply")
}

fn reply_file(f: &Fixture, prefix: &str) -> PathBuf {
    std::fs::read_dir(reply_dir(f))
        .unwrap()
        .map(|e| e.unwrap().path())
        .find(|p| p.file_name().unwrap().to_string_lossy().starts_with(prefix))
        .unwrap_or_else(|| panic!("fixture drift: no {prefix}* reply"))
}

/// Every C245 value by component name, and the compile edges: what the
/// reply and the files must agree on.
fn outcome(s: &Scan) -> (Vec<(String, Value)>, Value) {
    let mut settled: Vec<(String, Value)> = cdx_components(&s.cdx)
        .into_iter()
        .filter_map(|c| Some((c["name"].as_str()?.to_string(), serde_json::from_str(prop(c, C245)?).ok()?)))
        .collect();
    settled.sort_by(|a, b| a.0.cmp(&b.0));
    (settled, coverage_bt(s).unwrap()["compile-edges"].clone())
}

/// FX/system has a reply: it is read, and it gives the settlement and the
/// edges the cache and the compilation database give.
#[test]
fn a_file_api_reply_is_read_and_agrees_with_the_files() {
    let f = materialise("system");
    let with = checked(&f, &[&f.build]);
    let cov = coverage_bt(&with).unwrap();
    assert_eq!(cov["file-api-replies"], 1, "{cov}");
    assert_eq!(cov["unreadable-files"], 0, "{cov}");
    assert_edge(&with, &purl_of_named(&with, "probe"), &purl_of_named(&with, "hdronly"));
    std::fs::remove_dir_all(f.build.join(".cmake")).unwrap();
    let without = checked(&f, &[&f.build]);
    assert_eq!(coverage_bt(&without).unwrap()["file-api-replies"], 0);
    assert_eq!(outcome(&with), outcome(&without));
    assert_eq!(cdx_edges(&with.cdx), cdx_edges(&without.cdx));
}

/// Sets `name`'s value in the reply's `cache-v2` through its JSON, not its
/// byte layout (#1735 review).
fn set_reply_cache(f: &Fixture, name: &str, value: &str) {
    let path = reply_file(f, "cache-v2-");
    let mut v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let e = v["entries"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|e| e["name"] == name)
        .unwrap_or_else(|| panic!("fixture drift: {name} in the reply"));
    e["value"] = serde_json::json!(value);
    std::fs::write(&path, serde_json::to_string_pretty(&v).unwrap()).unwrap();
}

fn with_backend_search(f: &Fixture) {
    let lists = f.src.join("CMakeLists.txt");
    let text = std::fs::read_to_string(&lists).unwrap() + "if(BACKEND STREQUAL \"B\")\n  find_package(WaybillFixtureSearched)\nendif()\n";
    std::fs::write(&lists, text).unwrap();
}

/// What `CMakeCache.txt` lacks, the reply supplies. A package search under
/// `if(BACKEND STREQUAL "B")`, with `BACKEND` only in the reply.
#[test]
fn the_reply_cache_is_preferred_over_cmakecache() {
    let f = materialise("system");
    with_backend_search(&f);
    let s = checked(&f, &[&f.build]);
    assert_eq!(scope(named(&s, "waybillfixturesearched")), "required", "both say B");
    let cache = f.build.join("CMakeCache.txt");
    let text = std::fs::read_to_string(&cache).unwrap();
    assert!(text.contains("BACKEND:STRING=B"), "fixture drift: BACKEND in CMakeCache.txt");
    std::fs::write(&cache, text.replace("BACKEND:STRING=B\n", "")).unwrap();
    set_reply_cache(&f, "BACKEND", "A");
    let s = checked(&f, &[&f.build]);
    assert_eq!(scope(named(&s, "waybillfixturesearched")), "excluded", "only the reply has BACKEND, and it says A");
    assert_eq!(coverage_bt(&s).unwrap()["file-api-replies"], 1);
}

/// #1735 review: a reply that disagrees with `CMakeCache.txt` is from an
/// earlier run (measured, CMake 4.4.5: a configure whose generate failed
/// leaves the old reply, while 0 of 82 shared entries differ after a
/// successful run). It is set aside and counted, and the files decide.
#[test]
fn a_reply_that_disagrees_with_cmakecache_is_stale() {
    let f = materialise("system");
    with_backend_search(&f);
    set_reply_cache(&f, "BACKEND", "A");
    let s = checked(&f, &[&f.build]);
    assert_eq!(scope(named(&s, "waybillfixturesearched")), "required", "CMakeCache.txt says B");
    let cov = coverage_bt(&s).unwrap();
    assert_eq!(cov["file-api-stale-replies"], 1, "{cov}");
    assert_eq!(cov["file-api-replies"], 0, "{cov}");
}

/// A malformed reply is counted, and the files are used instead.
#[test]
fn a_malformed_reply_falls_back_to_the_files() {
    let f = materialise("system");
    let good = outcome(&checked(&f, &[&f.build]));
    std::fs::write(reply_file(&f, "codemodel-v2-"), "{\"configurations\": [").unwrap();
    let s = checked(&f, &[&f.build]);
    let cov = coverage_bt(&s).unwrap();
    assert_eq!(cov["file-api-replies"], 0, "{cov}");
    assert_eq!(cov["unreadable-files"], 1, "{cov}");
    assert_eq!(outcome(&s), good);
}

/// The reply's codemodel replaces the compilation database: without the
/// database, the reply alone gives the same compile edges.
#[test]
fn the_reply_codemodel_gives_compile_edges_without_a_database() {
    let f = materialise("system");
    let good = outcome(&checked(&f, &[&f.build]));
    std::fs::remove_file(f.build.join("compile_commands.json")).unwrap();
    let s = checked(&f, &[&f.build]);
    assert_eq!(coverage_bt(&s).unwrap()["compile-edges"], 2);
    assert_eq!(outcome(&s), good);
}

/// #1735 review: an include passed as a flag (`add_compile_options(-I…)`,
/// `CMAKE_<LANG>_FLAGS`) is in a compile group's `compileCommandFragments`,
/// not its `includes[]` (measured, CMake 4.4.5). Moving every include of the
/// app target into fragments must give the same edges as before.
#[test]
fn includes_passed_as_flags_in_the_reply_are_read() {
    let f = materialise("system");
    let good = outcome(&checked(&f, &[&f.build]));
    std::fs::remove_file(f.build.join("compile_commands.json")).unwrap();
    let path = reply_file(&f, "target-app-");
    let mut v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let mut moved = 0;
    for g in v["compileGroups"].as_array_mut().unwrap() {
        let incs: Vec<String> =
            g["includes"].as_array().into_iter().flatten().filter_map(|i| i["path"].as_str().map(str::to_string)).collect();
        moved += incs.len();
        let frags = g["compileCommandFragments"].as_array().cloned().unwrap_or_default();
        let mut frags: Vec<serde_json::Value> = frags;
        frags.extend(incs.iter().map(|i| serde_json::json!({"fragment": format!("-isystem {i}")})));
        g["compileCommandFragments"] = serde_json::Value::Array(frags);
        g["includes"] = serde_json::json!([]);
    }
    assert!(moved > 0, "fixture drift: the app target has no includes");
    std::fs::write(&path, serde_json::to_string_pretty(&v).unwrap()).unwrap();
    let s = checked(&f, &[&f.build]);
    assert_eq!(coverage_bt(&s).unwrap()["compile-edges"], 2);
    assert_eq!(outcome(&s), good);
}

/// #1735 review: a malformed reply is counted even when `CMakeCache.txt`
/// cannot be read either.
#[test]
fn a_malformed_reply_beside_an_unreadable_cache_is_counted_twice() {
    let f = materialise("system");
    std::fs::write(reply_file(&f, "codemodel-v2-"), "{\"configurations\": [").unwrap();
    std::fs::write(f.build.join("CMakeCache.txt"), "").unwrap();
    let s = scan_bt(&f, &[&f.build]);
    assert_eq!(coverage_bt(&s).unwrap()["unreadable-files"], 2);
}

#[test]
fn without_a_reply_none_is_counted() {
    let f = materialise("fetch");
    let s = checked(&f, &[&f.build]);
    assert_eq!(coverage_bt(&s).unwrap()["file-api-replies"], 0);
}
