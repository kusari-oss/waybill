//! Milestone 172 (T018): SC-001..SC-005 integration test — Go
//! step-5-fallback count doc-scope annotation
//! (`waybill:go-transitive-fallback-count`) end-to-end via the release
//! binary.
//!
//! Three FR-006 scenarios are covered:
//!
//! * **Healthy Go scan** (fallback = 0): A synthesized `go.mod`-only
//!   Go project with no `require` entries and no `go.sum`. Nothing to
//!   resolve → 0 modules → 0 step-5 fallbacks. Annotation present
//!   with value `"0"` per Q1 clarification.
//!
//! * **Degraded Go scan** (fallback > 0): The vendored
//!   `simple-module` fixture in `--offline` mode. Offline mode is
//!   the deterministic path that forces every go.sum module onto
//!   step 5 (proxy fetches unavailable → GoSumFallback). Annotation
//!   present with value > 0.
//!
//! * **Non-Go scan**: A synthesized `Cargo.toml`-only Rust project.
//!   No Go components → no Go resolver run → annotation absent per
//!   FR-002.
//!
//! Plus the SC-005 count-sum invariant: for the degraded scan,
//! the doc-scope count MUST equal the number of components tagged
//! `waybill:go-transitive-source == "go-sum-fallback"`.

use std::path::{Path, PathBuf};

use crate::warm_go_cache::scan;

/// A scan's document and stderr (`warm_go_cache::scan` with no
/// `--warm-go-cache`: a fake `$HOME`, so `$GOMODCACHE` is an empty tempdir,
/// which is what makes offline mode deterministically produce step-5
/// fallbacks).
type Scan = (serde_json::Value, String);

fn go_fixture(sub: &str) -> PathBuf {
    PathBuf::from(env!("WAYBILL_FIXTURES_DIR")).join("go").join(sub)
}

fn doc_property<'a>(sbom: &'a serde_json::Value, name: &str) -> Option<&'a str> {
    sbom["metadata"]["properties"]
        .as_array()?
        .iter()
        .find(|p| p["name"] == name)?["value"]
        .as_str()
}

fn component_property<'a>(component: &'a serde_json::Value, name: &str) -> Option<&'a str> {
    component["properties"]
        .as_array()?
        .iter()
        .find(|p| p["name"] == name)?["value"]
        .as_str()
}

/// Write a minimal `go.mod`-only Go project into `dir`. No `require`
/// entries, no `go.sum` → nothing to resolve → 0 step-5 fallbacks.
fn write_empty_go_project(dir: &Path) {
    std::fs::write(
        dir.join("go.mod"),
        "module example.com/empty\n\ngo 1.21\n",
    )
    .expect("write go.mod");
}

/// Write a minimal `Cargo.toml`-only Rust project into `dir`. No Go
/// files → no Go resolver run → C117 absent per FR-002.
fn write_empty_rust_project(dir: &Path) {
    std::fs::create_dir_all(dir.join("src")).expect("mkdir src");
    std::fs::write(
        dir.join("Cargo.toml"),
        "[package]\nname = \"empty-rust\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[dependencies]\n",
    )
    .expect("write Cargo.toml");
    std::fs::write(dir.join("src/lib.rs"), "").expect("write lib.rs");
}

/// SC-001 + SC-003: healthy Go scan emits C117 with value `"0"`.
fn t018_healthy_go_scan_emits_zero(scan: &Scan) {
    let (sbom, _stderr) = scan;
    let c117 = doc_property(sbom, "waybill:go-transitive-fallback-count");
    assert_eq!(
        c117,
        Some("0"),
        "SC-003: healthy Go scan MUST emit C117 with value \"0\" \
         (Q1 emit-0-explicit rule); got {c117:?}"
    );
}

/// SC-001 + SC-004: degraded Go scan emits C117 with value > 0.
fn t018_degraded_go_scan_emits_positive(scan: &Scan) {
    let (sbom, _stderr) = scan;
    let c117 = doc_property(sbom, "waybill:go-transitive-fallback-count");
    let value = c117.expect("SC-001: degraded scan MUST emit C117");
    let count: usize = value.parse().expect("C117 value must parse as integer");
    assert!(
        count > 0,
        "SC-004: offline (degraded) scan MUST emit C117 with value > 0; got \"{value}\""
    );
}

/// SC-002: non-Go scan omits C117 entirely.
fn t018_non_go_scan_omits_annotation(scan: &Scan) {
    let (sbom, _stderr) = scan;
    let c117 = doc_property(sbom, "waybill:go-transitive-fallback-count");
    assert_eq!(
        c117, None,
        "SC-002: non-Go scan MUST NOT emit C117 (annotation absent per FR-002); \
         got {c117:?}"
    );
}

/// SC-005: the doc-scope C117 count MUST equal the number of components
/// tagged `waybill:go-transitive-source == "go-sum-fallback"`.
fn t018_sc005_count_sum_invariant(scan: &Scan) {
    let (sbom, _stderr) = scan;
    let doc_count: usize = doc_property(sbom, "waybill:go-transitive-fallback-count")
        .expect("C117 must be present on degraded scan")
        .parse()
        .expect("C117 value must parse");

    let per_component_count = sbom["components"]
        .as_array()
        .expect("components array")
        .iter()
        .filter(|c| component_property(c, "waybill:go-transitive-source") == Some("go-sum-fallback"))
        .count();

    assert_eq!(
        doc_count, per_component_count,
        "SC-005 invariant violated: doc-scope C117 = {doc_count} but per-component \
         `waybill:go-transitive-source == go-sum-fallback` count = {per_component_count}"
    );
}

/// Spec 2023: the checks above and `warm_go_cache`'s on the same scans, each
/// formerly its own test, run against one scan per scenario; a failure names
/// every check that failed.
#[test]
fn the_degraded_scan_passes_every_check() {
    let scan = scan(&go_fixture("simple-module"), None, /* offline */ true);
    crate::common::checks::run(
        &scan,
        &[
            ("t018_degraded_go_scan_emits_positive", t018_degraded_go_scan_emits_positive),
            ("t018_sc005_count_sum_invariant", t018_sc005_count_sum_invariant),
            ("warm_go_cache::t025_us2_advisory_suppressed_in_offline_mode", crate::warm_go_cache::t025_us2_advisory_suppressed_in_offline_mode),
        ],
    );
}

#[test]
fn the_healthy_scan_passes_every_check() {
    let tmp = tempfile::tempdir().expect("tempdir");
    write_empty_go_project(tmp.path());
    let scan = scan(tmp.path(), None, /* offline */ false);
    crate::common::checks::run(
        &scan,
        &[
            ("t018_healthy_go_scan_emits_zero", t018_healthy_go_scan_emits_zero),
            ("warm_go_cache::t021_us1_healthy_go_scan_default_mode_off", crate::warm_go_cache::t021_us1_healthy_go_scan_default_mode_off),
            ("warm_go_cache::t025_us2_advisory_suppressed_when_c117_zero", crate::warm_go_cache::t025_us2_advisory_suppressed_when_c117_zero),
        ],
    );
}

#[test]
fn the_non_go_scan_passes_every_check() {
    let tmp = tempfile::tempdir().expect("tempdir");
    write_empty_rust_project(tmp.path());
    let scan = scan(tmp.path(), None, /* offline */ false);
    crate::common::checks::run(
        &scan,
        &[
            ("t018_non_go_scan_omits_annotation", t018_non_go_scan_omits_annotation),
            ("warm_go_cache::t025_us2_advisory_suppressed_on_non_go_scan", crate::warm_go_cache::t025_us2_advisory_suppressed_on_non_go_scan),
        ],
    );
}
