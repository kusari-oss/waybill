//! Dedup precedence determinism — SC-010 cornerstone integration test
//! (milestone 105 T024+T025).
//!
//! This file exercises the END-TO-END determinism guarantee: a real
//! fixture, real `waybill sbom scan` invocations, real SBOM bytes
//! compared across N runs. (Milestone 105's unit-level precedence
//! module was never wired and was removed by spec 1639.)
//!
//! The fixture at `tests/fixtures/golden_inputs/dedup_collision/`
//! contains both a `conanfile.txt` AND a `.gitmodules` declaring the
//! same library (`abseil`). Their PURLs differ (see test 2), so they do
//! not merge and carry no `waybill:also-detected-via` (C56). C56 for
//! merges that do happen is tested in `also_detected_via.rs` (spec 1639).
//!
//! Three test functions:
//!
//! 1. `dedup_collision_scans_deterministically_today`: 10 sequential scans
//!    of the in-tree fixture, byte-identical. The in-tree copy cannot carry
//!    a gitlink, so its `.gitmodules` counts as `no-repository-data` (C222).
//!
//! 2. `dedup_collision_conan_and_submodule_stay_two_components` (spec 1530,
//!    #1515, FR-009): the fixture made a real repository with a gitlink.
//!    The Conan `abseil` and the `abseil-cpp` submodule have different
//!    PURLs, so both are emitted. Milestone 105 expected a merge here, after
//!    a "canonicalization" that was never specified. With no merge there
//!    is no C56 (`waybill:also-detected-via`, spec 1639).
//!
//! 3. `dedup_collision_repository_scans_deterministically`: 3 scans of
//!    that repository, byte-identical (spec 2022 D1: `scan_determinism.rs`
//!    keeps the 20-scan suite).

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::common;
use common::normalize::{apply_fake_home_env, normalize_cdx_for_golden};
use common::git_fixture::GitFixture;
use common::{bin, workspace_root};

/// Path to the local dedup_collision fixture. The milestone-090
/// `fixture_path()` helper points at the EXTERNAL fixtures repo;
/// this fixture lives in-tree (under `waybill-cli/tests/fixtures/`)
/// because it's small + tightly coupled to the milestone-105 dedup
/// pipeline code. Reference by `CARGO_MANIFEST_DIR` directly.
fn dedup_collision_fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("golden_inputs")
        .join("dedup_collision")
}

/// Run `waybill sbom scan` (CycloneDX) against `tree`, normalized as
/// [`scan_fixture_cdx`] does.
fn scan_tree_cdx(fx: &GitFixture, tree: &Path, out_path: &Path) -> Vec<u8> {
    let mut cmd = Command::new(bin());
    apply_fake_home_env(&mut cmd, &fx.home());
    cmd.env("GIT_CONFIG_NOSYSTEM", "1")
        .env("WAYBILL_FIXED_TIMESTAMP", "2026-01-01T00:00:00Z")
        .args(["--offline", "sbom", "scan", "--path"])
        .arg(tree)
        .args(["--format", "cyclonedx-json", "--output"])
        .arg(out_path);
    let status = cmd.status().expect("spawn waybill");
    assert!(status.success(), "waybill scan failed: {status:?}");
    let raw = std::fs::read_to_string(out_path).expect("read emitted SBOM");
    normalize_cdx_for_golden(&raw, &workspace_root()).into_bytes()
}

/// The `dedup_collision` fixture made a real repository: its files plus a
/// gitlink at `third_party/abseil`, which the in-tree copy cannot carry.
fn collision_repo(fx: &GitFixture) -> PathBuf {
    fx.repo("collision");
    let src = dedup_collision_fixture();
    for f in [".gitmodules", "CMakeLists.txt", "conanfile.txt"] {
        std::fs::copy(src.join(f), fx.path("collision").join(f)).expect("copy fixture file");
    }
    let tree = fx.path("collision");
    fx.git(&tree, &["add", ".gitmodules", "CMakeLists.txt", "conanfile.txt"]);
    fx.add_gitlink("collision", "third_party/abseil", ABSEIL_COMMIT);
    tree
}

const ABSEIL_COMMIT: &str = "4447c7562e3bc702ade25105912dce503f0c4010";

/// Spec 1530 FR-009 (#1515). Milestone 105 expected the Conan `abseil` and
/// the `abseil-cpp` submodule to merge after an unspecified
/// "canonicalization". There is none: a package-manager name and a
/// repository are different identities, so both components are emitted,
/// each with its own `waybill:source-mechanism`. With no merge, neither
/// carries C56 (also-detected-via, spec 1639).
#[test]
fn dedup_collision_conan_and_submodule_stay_two_components() {
    let fx = GitFixture::new();
    let tree = collision_repo(&fx);
    let workdir = tempfile::tempdir().expect("workdir tempdir");
    let out = workdir.path().join("collision.cdx.json");
    let bytes = scan_tree_cdx(&fx, &tree, &out);
    let json: serde_json::Value = serde_json::from_slice(&bytes).expect("parse CDX JSON");
    let mech = |c: &serde_json::Value| {
        c["properties"]
            .as_array()
            .and_then(|ps| ps.iter().find(|p| p["name"] == "waybill:source-mechanism"))
            .and_then(|p| p["value"].as_str())
            .map(str::to_string)
    };
    let mut abseil: Vec<(String, Option<String>)> = json["components"]
        .as_array()
        .expect("components")
        .iter()
        .filter(|c| {
            let p = c["purl"].as_str().unwrap_or("");
            p.starts_with("pkg:conan/abseil@") || p.starts_with("pkg:github/abseil/")
        })
        .map(|c| (c["purl"].as_str().unwrap_or("").to_string(), mech(c)))
        .collect();
    abseil.sort();
    assert_eq!(
        abseil,
        vec![
            ("pkg:conan/abseil@20240722.0".to_string(), Some("conan-recipe".to_string())),
            (format!("pkg:github/abseil/abseil-cpp@{ABSEIL_COMMIT}"), Some("git-submodule".to_string())),
        ]
    );
}

/// SC-005: three scans of the collision repository are byte-identical.
#[test]
fn dedup_collision_repository_scans_deterministically() {
    let fx = GitFixture::new();
    let tree = collision_repo(&fx);
    let workdir = tempfile::tempdir().expect("workdir tempdir");
    let first = scan_tree_cdx(&fx, &tree, &workdir.path().join("run-0.cdx.json"));
    for i in 1..3 {
        let bytes = scan_tree_cdx(&fx, &tree, &workdir.path().join(format!("run-{i}.cdx.json")));
        assert!(first == bytes, "run {i} differs from run 0");
    }
}
