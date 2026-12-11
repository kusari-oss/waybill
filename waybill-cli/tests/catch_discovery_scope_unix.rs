//! Spec 1686 (#1574): discovery-script paths that leave the scanned tree.
//!
//! Paths are resolved inside the root the way `location::resolve_in_root`
//! resolves an `add_test` location, as a chroot would. A link that escapes
//! the root cannot be resolved there, and is treated as `add_test` treats
//! it: a script that cannot be read is `unresolved`; an executable that
//! cannot be resolved is `not-shipped`. `..` climbing above the root is
//! `outside-root`.

#![cfg(unix)]
#![allow(clippy::unwrap_used)]

#[allow(unused_imports)]

use crate::common;

use std::os::unix::fs::symlink;
use std::path::Path;

use common::installed_lib::{doc_field_all_formats, elf_shared_lib, scan, write};
use serde_json::Value;

const C226: &str = "waybill:test-scope-coverage";
const DIR: &str = "opt/sdk/share/waybill-fixture/catch_tests";

fn hip_script(exe: &str) -> String {
    format!(
        "file(REAL_PATH ${{CMAKE_CURRENT_LIST_FILE}} FULL_FILE_PATH)\n\
         get_filename_component(CTEST_CURRENT_DIR ${{FULL_FILE_PATH}} DIRECTORY)\n\
         file(REAL_PATH ${{CTEST_CURRENT_DIR}}/.. EXE_PATH)\n\
         catch_discover_tests_impl(TEST_EXECUTABLE ${{EXE_PATH}}/{exe} TEST_EXECUTOR [==[]==])\n"
    )
}

fn installed(root: &Path) {
    write(root, "opt/sdk/lib/pkgconfig/waybill-fixture-p.pc", "Version: 1.0\n");
    let p = root.join("opt/sdk/lib/libwaybill-fixture-p.so.1");
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, elf_shared_lib(b"\0waybill-fixture-p\0")).unwrap();
}

fn coverage(root: &Path) -> Value {
    doc_field_all_formats(&scan(root), C226).unwrap()
}

/// A script reached through a link leaving the root cannot be read: unresolved.
#[test]
fn s1686_us2_symlink_script_outside_the_root_is_unresolved() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("sdk");
    installed(&root);
    write(tmp.path(), "outside/s_include.cmake", &hip_script("waybill-fixture-t"));
    std::fs::create_dir_all(root.join(DIR)).unwrap();
    symlink("../../../../../../outside", root.join(DIR).join("script")).unwrap();
    write(&root, &format!("{DIR}/CTestTestfile.cmake"), "include(script/s_include.cmake)\n");
    let cov = coverage(&root);
    assert_eq!(cov["locations"]["unresolved"], 1);
    assert_eq!(cov["locations"]["resolved"], 0);
}

/// An executable that is a link leaving the root: not shipped, as for `add_test`.
#[test]
fn s1686_us2_symlink_executable_outside_the_root_is_not_shipped() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("sdk");
    installed(&root);
    std::fs::write(tmp.path().join("outside-exe"), elf_shared_lib(b"\0outside\0")).unwrap();
    write(&root, &format!("{DIR}/script/s_include.cmake"), &hip_script("waybill-fixture-t"));
    symlink("../../../../../outside-exe", root.join(DIR).join("waybill-fixture-t")).unwrap();
    write(&root, &format!("{DIR}/CTestTestfile.cmake"), "include(script/s_include.cmake)\n");
    let cov = coverage(&root);
    assert_eq!(cov["locations"]["not-shipped"], 1);
    assert_eq!(cov["scoped"]["ctest-discovery-script"], 0);
}

/// A script at the root: its `..` climbs above the root, so outside-root.
#[test]
fn s1686_us2_a_script_at_the_root_names_outside_the_root() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("sdk");
    installed(&root);
    write(&root, "s_include.cmake", &hip_script("waybill-fixture-t"));
    write(&root, "CTestTestfile.cmake", "include(s_include.cmake)\n");
    assert_eq!(coverage(&root)["locations"]["outside-root"], 1);
}

/// A script reached through a link that stays inside the root is read at its
/// real location, as `file(REAL_PATH)` reads it: the executable is beside the
/// real script directory's parent.
#[test]
fn s1686_us1_a_script_linked_inside_the_root_resolves_from_its_real_path() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("sdk");
    installed(&root);
    let real = "opt/sdk/share/waybill-fixture/real/script";
    write(&root, &format!("{real}/s_include.cmake"), &hip_script("waybill-fixture-t"));
    let p = root.join("opt/sdk/share/waybill-fixture/real/waybill-fixture-t");
    std::fs::write(&p, elf_shared_lib(b"\0real-t\0")).unwrap();
    std::fs::create_dir_all(root.join(DIR)).unwrap();
    symlink("../real/script", root.join(DIR).join("script")).unwrap();
    write(&root, &format!("{DIR}/CTestTestfile.cmake"), "include(script/s_include.cmake)\n");
    let cov = coverage(&root);
    assert_eq!(cov["locations"]["resolved"], 1);
    assert_eq!(cov["scoped"]["ctest-discovery-script"], 1);
}
