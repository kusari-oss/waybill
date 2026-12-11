//! Spec 1686 (#1574): an installed CTest file's `include()`d discovery
//! script of the one recognised shape scopes the executable it names.
//!
//! Synthetic prefixes in a tempdir, built on spec 1533's setup (an installed
//! library, so the directory is an installed tree). Each tree has a control:
//! the same tree without the `include()` scopes nothing, so a passing case is
//! not vacuous.

#![allow(clippy::unwrap_used)]

#[allow(unused_imports)]

use crate::common;

use std::path::Path;

use common::installed_lib::{components, doc_field_all_formats, dpkg_owning, elf_shared_lib, prop, write, Docs};
use serde_json::Value;

const C226: &str = "waybill:test-scope-coverage";
const DIR: &str = "opt/sdk/share/waybill-fixture/catch_tests";

/// The measured shape (`specs/1686-catch-discovery-scope/measurements/census.md`),
/// naming `exe`.
fn hip_script(exe: &str) -> String {
    format!(
        "file(REAL_PATH ${{CMAKE_CURRENT_LIST_FILE}} FULL_FILE_PATH)\n\
         get_filename_component(CTEST_CURRENT_DIR ${{FULL_FILE_PATH}} DIRECTORY)\n\
         file(REAL_PATH ${{CTEST_CURRENT_DIR}}/.. EXE_PATH)\n\
         \n\
         set(LIB_PATH ${{EXE_PATH}}/../../../lib)\n\
         file(GLOB HIP_LIBS \"${{LIB_PATH}}/libamdhip64*\")\n\
         if(EXISTS \"{exe}\")\n\
           include(\"${{CTEST_CURRENT_DIR}}/CatchAddTests.cmake\")\n\
           catch_discover_tests_impl(\n\
             TEST_EXECUTABLE  ${{EXE_PATH}}/{exe}\n\
             TEST_EXECUTOR [==[]==]\n\
             TEST_WORKING_DIR  ${{EXE_PATH}}\n\
             TEST_PROPERTIES [==[SKIP_RETURN_CODE;4]==]\n\
             CTEST_FILE ${{CTEST_CURRENT_DIR}}/{exe}-b12d07c_tests.cmake\n\
             TEST_DL_PATHS  ${{LIB_PATH}}\n\
           )\n\
           include(\"${{CTEST_CURRENT_DIR}}/{exe}-b12d07c_tests.cmake\")\n\
         else()\n\
           add_test({exe}_NOT_BUILT {exe}_NOT_BUILT)\n\
         endif()\n"
    )
}

fn elf(root: &Path, rel: &str) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, elf_shared_lib(format!("\0{rel}\0").as_bytes())).unwrap();
}

/// An installed tree (spec 1533's recognition): one installed library, and
/// one product binary that must never be scoped.
fn installed(root: &Path) {
    write(root, "opt/sdk/lib/pkgconfig/waybill-fixture-p.pc", "Version: 1.0\n");
    elf(root, "opt/sdk/lib/libwaybill-fixture-p.so.1");
    elf(root, "opt/sdk/bin/waybill-fixture-p-tool");
}

/// A catch_tests directory: `exes` ELF files, and a CTest file whose lines
/// are `ctest`. Each `(script, exe)` writes `script/<script>_include.cmake`
/// naming `exe`.
fn catch_tree(root: &Path, exes: &[&str], scripts: &[(&str, &str)], ctest: &str) {
    installed(root);
    for e in exes {
        elf(root, &format!("{DIR}/{e}"));
    }
    for (s, e) in scripts {
        write(root, &format!("{DIR}/script/{s}_include.cmake"), &hip_script(e));
    }
    write(root, &format!("{DIR}/CTestTestfile.cmake"), ctest);
}

fn named<'a>(cdx: &'a Value, name: &str) -> &'a Value {
    let found: Vec<&Value> = components(cdx).into_iter().filter(|c| c["name"] == name).collect();
    assert_eq!(found.len(), 1, "exactly one component named {name}");
    found[0]
}

/// The test scope as CycloneDX carries it, and the C62 reason; `None` when unscoped.
fn scope_of(c: &Value) -> Option<String> {
    if c["scope"] != "excluded" {
        assert!(prop(c, "waybill:lifecycle-scope").is_none(), "{}: C42 without scope", c["name"]);
        return None;
    }
    assert_eq!(prop(c, "waybill:lifecycle-scope"), Some("test"), "{}", c["name"]);
    prop(c, "waybill:lifecycle-scope-derivation").map(str::to_string)
}

fn spdx3_purpose(doc: &Value, name: &str) -> Option<String> {
    let el = doc["@graph"].as_array().unwrap().iter().find(|e| e["name"] == name).unwrap_or_else(|| panic!("{name}"));
    el["software_primaryPurpose"].as_str().map(str::to_string)
}

fn coverage(docs: &Docs) -> Value {
    doc_field_all_formats(docs, C226).expect("C226 in all three formats, equal")
}

/// Build a tree with `f`, scan it in all three formats, and check parity
/// (FR-008) on the written documents.
fn scan_tree(f: impl FnOnce(&Path)) -> Docs {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("sdk");
    f(&root);
    let out = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let files = [out.path().join("waybill.cdx.json"), out.path().join("waybill.spdx.json"), out.path().join("waybill.spdx3.json")];
    let run = std::process::Command::new(common::bin())
        .env("HOME", home.path())
        .env("WAYBILL_FIXED_TIMESTAMP", "2026-01-01T00:00:00Z")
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
    assert!(run.status.success(), "scan failed: {}", String::from_utf8_lossy(&run.stderr));
    common::parity::assert_parity(out.path());
    let read = |p: &Path| -> Value { serde_json::from_slice(&std::fs::read(p).unwrap()).unwrap() };
    Docs {
        cdx: read(&files[0]),
        spdx23: read(&files[1]),
        spdx3: read(&files[2]),
        stderr: String::from_utf8_lossy(&run.stderr).into_owned(),
    }
}

// ---------------------------------------------------------------------
// US1
// ---------------------------------------------------------------------

/// The control: the same tree with an `add_test`-free CTest file and no
/// `include()` scopes nothing; C226 reads one CTest file and no location.
#[test]
fn s1686_us1_control_without_the_include() {
    let docs = scan_tree(|r| catch_tree(r, &["waybill-fixture-t"], &[("waybill-fixture-t-b12d07c", "waybill-fixture-t")], "# no tests\n"));
    assert_eq!(scope_of(named(&docs.cdx, "waybill-fixture-t")), None);
    let cov = coverage(&docs);
    assert_eq!(cov["declarations"]["ctest"], 1);
    assert_eq!(cov["locations"]["resolved"], 0);
    assert_eq!(cov["locations"]["unresolved"], 0);
    assert_eq!(cov["scoped"]["ctest-discovery-script"], 0);
}

#[test]
fn s1686_us1_a_recognised_script_scopes_its_executable() {
    let docs = scan_tree(|r| {
        catch_tree(
            r,
            &["waybill-fixture-t"],
            &[("waybill-fixture-t-b12d07c", "waybill-fixture-t")],
            "include(script/waybill-fixture-t-b12d07c_include.cmake)\n",
        )
    });
    assert_eq!(scope_of(named(&docs.cdx, "waybill-fixture-t")).as_deref(), Some("ctest-discovery-script"));
    assert_eq!(spdx3_purpose(&docs.spdx3, "waybill-fixture-t").as_deref(), Some("test"));
    assert_eq!(scope_of(named(&docs.cdx, "waybill-fixture-p-tool")), None);
    let cov = coverage(&docs);
    assert_eq!(cov["locations"]["resolved"], 1);
    assert_eq!(cov["locations"]["unresolved"], 0);
    assert_eq!(cov["scoped"]["ctest-discovery-script"], 1);
}

#[test]
fn s1686_us1_a_missing_executable_is_not_shipped() {
    let docs = scan_tree(|r| {
        catch_tree(r, &[], &[("waybill-fixture-t-b12d07c", "waybill-fixture-t")], "include(script/waybill-fixture-t-b12d07c_include.cmake)\n")
    });
    let cov = coverage(&docs);
    assert_eq!(cov["locations"]["not-shipped"], 1);
    assert_eq!(cov["locations"]["resolved"], 0);
    assert_eq!(cov["scoped"]["ctest-discovery-script"], 0);
}

/// A script included twice: one component scoped, two locations counted.
#[test]
fn s1686_us1_a_script_included_twice_scopes_once() {
    let line = "include(script/waybill-fixture-t-b12d07c_include.cmake)\n";
    let docs = scan_tree(|r| {
        catch_tree(r, &["waybill-fixture-t"], &[("waybill-fixture-t-b12d07c", "waybill-fixture-t")], &format!("{line}{line}"))
    });
    assert_eq!(scope_of(named(&docs.cdx, "waybill-fixture-t")).as_deref(), Some("ctest-discovery-script"));
    let cov = coverage(&docs);
    assert_eq!(cov["locations"]["resolved"], 2);
    assert_eq!(cov["scoped"]["ctest-discovery-script"], 1);
}

/// Research R5: an `add_test` naming the same file keeps the direct declaration.
#[test]
fn s1686_us1_an_add_test_keeps_precedence() {
    let docs = scan_tree(|r| {
        catch_tree(
            r,
            &["waybill-fixture-t"],
            &[("waybill-fixture-t-b12d07c", "waybill-fixture-t")],
            "include(script/waybill-fixture-t-b12d07c_include.cmake)\nadd_test(t \"./waybill-fixture-t\")\n",
        )
    });
    assert_eq!(scope_of(named(&docs.cdx, "waybill-fixture-t")).as_deref(), Some("ctest-declaration"));
}

/// FR-004: an OS-owned executable is declared and refused by the scope pass,
/// as an `add_test` location is.
#[test]
fn s1686_us1_an_os_owned_executable_is_not_scoped() {
    let docs = scan_tree(|r| {
        write(r, "etc/os-release", "ID=debian\nVERSION_ID=\"12\"\n");
        dpkg_owning(r, "waybill-fixture-o", &[&format!("{DIR}/waybill-fixture-t")]);
        catch_tree(
            r,
            &["waybill-fixture-t"],
            &[("waybill-fixture-t-b12d07c", "waybill-fixture-t")],
            "include(script/waybill-fixture-t-b12d07c_include.cmake)\n",
        )
    });
    // Not vacuous: the include resolved, so the file was declared and the
    // scope pass refused it.
    let cov = coverage(&docs);
    assert_eq!(cov["locations"]["resolved"], 1);
    assert!(components(&docs.cdx).iter().filter(|c| c["name"] == "waybill-fixture-t").all(|c| scope_of(c).is_none()));
    assert_eq!(cov["scoped"]["ctest-discovery-script"], 0);
}

// ---------------------------------------------------------------------
// US2
// ---------------------------------------------------------------------

/// Each deviation leaves the executable unscoped and the include unresolved.
#[test]
fn s1686_us2_deviations_stay_unresolved() {
    let base = hip_script("waybill-fixture-t");
    let cases: Vec<(&str, String)> = vec![
        ("a command before the three", format!("set(X 1)\n{base}")),
        (
            "the three reordered",
            base.replacen(
                "get_filename_component(CTEST_CURRENT_DIR ${FULL_FILE_PATH} DIRECTORY)\nfile(REAL_PATH ${CTEST_CURRENT_DIR}/.. EXE_PATH)",
                "file(REAL_PATH ${CTEST_CURRENT_DIR}/.. EXE_PATH)\nget_filename_component(CTEST_CURRENT_DIR ${FULL_FILE_PATH} DIRECTORY)",
                1,
            ),
        ),
        ("<C> rebound", base.replacen("set(LIB_PATH ${EXE_PATH}/../../../lib)", "set(EXE_PATH /elsewhere)", 1)),
        ("two TEST_EXECUTABLEs", base.replacen("TEST_EXECUTOR [==[]==]", "TEST_EXECUTABLE ${EXE_PATH}/other", 1)),
        ("${} in the name", base.replacen("${EXE_PATH}/waybill-fixture-t\n", "${EXE_PATH}/${X}\n", 1)),
        ("an absolute name", base.replacen("${EXE_PATH}/waybill-fixture-t\n", "/opt/waybill-fixture-t\n", 1)),
    ];
    for (why, text) in cases {
        let docs = scan_tree(|r| {
            installed(r);
            elf(r, &format!("{DIR}/waybill-fixture-t"));
            write(r, &format!("{DIR}/script/s_include.cmake"), &text);
            write(r, &format!("{DIR}/CTestTestfile.cmake"), "include(script/s_include.cmake)\n");
        });
        assert_eq!(scope_of(named(&docs.cdx, "waybill-fixture-t")), None, "{why}");
        let cov = coverage(&docs);
        assert_eq!(cov["locations"]["unresolved"], 1, "{why}");
        assert_eq!(cov["locations"]["resolved"], 0, "{why}");
    }
}

/// An `include()` argument that is not one plain relative word is unresolved.
#[test]
fn s1686_us2_a_variable_include_argument_is_unresolved() {
    let docs = scan_tree(|r| {
        catch_tree(
            r,
            &["waybill-fixture-t"],
            &[("waybill-fixture-t-b12d07c", "waybill-fixture-t")],
            "include(${WAYBILL_FIXTURE_DIR}/script/waybill-fixture-t-b12d07c_include.cmake)\n",
        )
    });
    assert_eq!(scope_of(named(&docs.cdx, "waybill-fixture-t")), None);
    assert_eq!(coverage(&docs)["locations"]["unresolved"], 1);
}

/// `..` climbing above the root lexically is outside the root.
#[test]
fn s1686_us2_an_include_above_the_root_is_outside_root() {
    let docs = scan_tree(|r| {
        installed(r);
        write(r, "CTestTestfile.cmake", "include(../../escape_include.cmake)\n");
    });
    assert_eq!(coverage(&docs)["locations"]["outside-root"], 1);
}
