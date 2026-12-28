//! Milestone 1050 — the paths that do not need a declaration.
//!
//! Statement and annotation *shapes* are unit-tested next to the code that
//! builds them, because no fixture can drive a declaration: waybill resolves
//! them against plain nixpkgs at the pinned revision, so a fixture's own
//! packages resolve to nothing (research R8). What a fixture *can* prove is
//! that a scan completes, degrades with a reason, emits nothing when the
//! flag is absent, and never reaches for an advisory database.

use std::path::PathBuf;
use std::process::Command;

use tempfile::tempdir;

fn fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/nix_declarations")
}

fn waybill_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_waybill"))
}

/// `nix` is not present on every runner, and this milestone's paths need it.
fn nix_available() -> bool {
    Command::new("nix")
        .arg("--version")
        .output()
        .is_ok_and(|o| o.status.success())
}

/// Returns (emitted CDX bytes, combined stderr+stdout).
fn run_scan(extra: &[&str]) -> (Vec<u8>, String) {
    let (bytes, log, _) = run_scan_with_sidecar(extra);
    (bytes, log)
}

/// As [`run_scan`], plus the OpenVEX sidecar the scan wrote beside the
/// document (spec 2018: CycloneDX alone writes it), if any.
fn run_scan_with_sidecar(extra: &[&str]) -> (Vec<u8>, String, Option<serde_json::Value>) {
    let out_dir = tempdir().expect("output tempdir");
    let home = tempdir().expect("home tempdir");
    let out_path = out_dir.path().join("out.cdx.json");
    let mut cmd = {
            // #1046: never reach Hackage from a test (Principle VII).
            let mut c = Command::new(waybill_bin());
            c.env("WAYBILL_HACKAGE_URL", "http://127.0.0.1:9");
            c
        };
    cmd.env_remove("HOME")
        .env_remove("XDG_CACHE_HOME")
        .env("HOME", home.path())
        .env("WAYBILL_FIXTURES_DIR", env!("WAYBILL_FIXTURES_DIR"))
        .env("RUST_LOG", "info")
        .env("NO_COLOR", "1")
        .arg("sbom")
        .arg("scan")
        .arg("--path")
        .arg(fixture())
        .arg("--format")
        .arg("cyclonedx-json")
        .arg("--output")
        .arg(&out_path)
        // The only external enrichers. Disabled so a completed scan proves
        // the feature needs no advisory or registry lookup of its own.
        .arg("--no-deps-dev")
        .arg("--no-clearly-defined")
        .args(extra);
    let output = cmd.output().expect("waybill invokes");
    assert!(
        output.status.success(),
        "waybill failed (extra={extra:?}): {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let bytes = std::fs::read(&out_path).expect("read emitted CDX");
    let mut combined = String::from_utf8_lossy(&output.stderr).to_string();
    combined.push('\n');
    combined.push_str(&String::from_utf8_lossy(&output.stdout));
    let sidecar = std::fs::read(out_dir.path().join("out.openvex.json"))
        .ok()
        .map(|b| serde_json::from_slice(&b).expect("sidecar parses"));
    (bytes, combined, sidecar)
}

fn parse(bytes: &[u8]) -> serde_json::Value {
    serde_json::from_slice(bytes).expect("emitted CDX parses")
}

fn property_names(cdx: &serde_json::Value) -> Vec<String> {
    let doc: Vec<String> = cdx["metadata"]["properties"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|p| p["name"].as_str())
                .map(String::from)
                .collect()
        })
        .unwrap_or_default();
    let per_component = cdx["components"]
        .as_array()
        .map(|a| {
            a.iter()
                .flat_map(|c| c["properties"].as_array().cloned().unwrap_or_default())
                .filter_map(|p| p["name"].as_str().map(String::from))
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    doc.into_iter().chain(per_component).collect()
}

/// T043 / FR-020 — without the flag, nothing.
#[test]
fn without_nix_closure_no_declaration_output_appears() {
    let (bytes, logs) = run_scan(&[]);
    let names = property_names(&parse(&bytes));
    for n in &names {
        assert!(
            !n.starts_with("waybill:nixpkgs-declaration")
                && !n.starts_with("waybill:nixpkgs-accepted")
                && !n.starts_with("waybill:nixpkgs-security"),
            "declaration output leaked into a flag-off scan: {n}"
        );
    }
    assert!(
        !logs.contains("nixpkgs-declarations:"),
        "the pass ran without being asked:\n{logs}"
    );
}

/// T042 / FR-019 — with the flag, the scan completes and says what happened.
/// One `--nix-closure` scan in all three formats, for the four properties
/// below (spec 2022 D3: they each ran this 30-second real-nix scan, and the
/// format test ran it three times more): (emitted documents in CycloneDX,
/// SPDX 2.3 and SPDX 3 order, combined stderr+stdout, the OpenVEX sidecar).
fn run_closure_scan() -> ([String; 3], String, Option<serde_json::Value>) {
    let out_dir = tempdir().expect("output tempdir");
    let home = tempdir().expect("home tempdir");
    let paths = ["out.cdx.json", "out.spdx.json", "out.spdx3.json"].map(|n| out_dir.path().join(n));
    // #1046: never reach Hackage from a test (Principle VII).
    let output = Command::new(waybill_bin())
        .env("WAYBILL_HACKAGE_URL", "http://127.0.0.1:9")
        .env_remove("HOME")
        .env_remove("XDG_CACHE_HOME")
        .env("HOME", home.path())
        .env("WAYBILL_FIXTURES_DIR", env!("WAYBILL_FIXTURES_DIR"))
        .env("RUST_LOG", "info")
        .env("NO_COLOR", "1")
        .args(["sbom", "scan", "--path"])
        .arg(fixture())
        .args(["--format", "cyclonedx-json,spdx-2.3-json,spdx-3-json"])
        .arg("--output")
        .arg(format!("cyclonedx-json={}", paths[0].display()))
        .arg("--output")
        .arg(format!("spdx-2.3-json={}", paths[1].display()))
        .arg("--output")
        .arg(format!("spdx-3-json={}", paths[2].display()))
        // The only external enrichers. Disabled so a completed scan proves
        // the feature needs no advisory or registry lookup of its own.
        .args(["--no-deps-dev", "--no-clearly-defined", "--nix-closure"])
        .output()
        .expect("waybill invokes");
    assert!(output.status.success(), "waybill --nix-closure failed: {}", String::from_utf8_lossy(&output.stderr));
    let docs = paths.map(|p| std::fs::read_to_string(p).expect("read emitted document"));
    let mut logs = String::from_utf8_lossy(&output.stderr).to_string();
    logs.push('\n');
    logs.push_str(&String::from_utf8_lossy(&output.stdout));
    let sidecar = std::fs::read(out_dir.path().join("out.openvex.json"))
        .ok()
        .map(|b| serde_json::from_slice(&b).expect("sidecar parses"));
    (docs, logs, sidecar)
}

/// With `--nix-closure`, one scan, four properties:
///
/// 1. **The pass runs or degrades, and never fails the scan.** Either way it
///    says so: silence would leave a reader unable to tell "nixpkgs said
///    nothing" from "nobody asked".
/// 2. **T027 / FR-017, SC-008, as milestone 1068 restated it: no
///    vulnerability *match*.** Milestone 1050 required `vulnerabilities[]`
///    to stay empty; milestone 1068 (#1039) carried waybill's own VEX
///    statements into it, while keeping the rule that waybill does not match
///    components against an advisory database. So every statement is one of
///    waybill's graded VEX statements, and a build claim names the
///    document's subject. The golden check cannot catch this: goldens are
///    generated with the flag off.
/// 3. **T048: the document-scope signals reach every format, or none does.**
///    Per-component annotations ride the `extra_annotations` pass-through;
///    document-scope ones need explicit emission in each emitter, which is
///    what breaks when one emitter is forgotten.
/// 4. **T044 / FR-018, SC-009: no advisory database is consulted.** Proven by
///    the path running with every external enricher disabled, not by reading
///    the source. It does not establish that no byte leaves the host: `nix`
///    itself fetches the pinned nixpkgs.
///
/// A real `nix` closure scan, about 30 s: it runs nightly, in
/// `public-corpus.yml`'s "nixpkgs declarations against real nix" step, not in
/// every gate (spec 2022). Run it here with
/// `cargo nextest run -p waybill --test it --run-ignored only -E 'test(/^nixpkgs_declarations::/)'`.
/// Asked for, it fails without `nix` rather than passing having checked nothing.
#[test]
#[ignore = "real nix closure scan, ~30 s: runs nightly in public-corpus.yml (spec 2022)"]
fn with_nix_closure_one_scan_runs_degrades_grades_agrees_and_needs_no_advisory_database() {
    assert!(nix_available(), "no `nix` on PATH: this test needs it, and was asked to run");
    let ([cdx_text, spdx23_text, spdx3_text], logs, sidecar) = run_closure_scan();
    let cdx = parse(cdx_text.as_bytes());

    // 1. CONTROL: a document was produced at all; the pass said what it did.
    assert!(cdx["components"].is_array(), "1: no components array in the emitted document");
    assert!(logs.contains("nixpkgs-declarations:"), "1: the pass neither ran nor reported degrading:\n{logs}");

    // 2. Spec 2018 (#1921): the statements are in the sidecar only.
    assert!(cdx.get("vulnerabilities").is_none(), "2: {}", cdx["vulnerabilities"]);
    let sidecar = sidecar.expect("2: a scan with statements writes the OpenVEX sidecar");
    let statements = sidecar["statements"].as_array().cloned().unwrap_or_default();
    // CONTROL: the pinned closure applies CVE-named patches, so there are
    // statements to check; without this the loop could pass over nothing,
    // which is what this check did before #1436.
    assert!(!statements.is_empty(), "2: no VEX statement reached the sidecar");
    let subject = cdx["metadata"]["component"]["purl"].as_str().unwrap_or_default();
    for st in &statements {
        let note = st["impact_statement"].as_str().unwrap_or_default();
        assert!(
            note.contains("filename-derived") || note.contains("nixpkgs-declared"),
            "2: a statement carries no evidence grade, so it is not one of waybill's VEX statements: {st:#}"
        );
        if st["status"] == "not_affected" {
            let products: Vec<&str> =
                st["products"].as_array().into_iter().flatten().filter_map(|p| p["@id"].as_str()).collect();
            assert_eq!(products, vec![subject], "2: a build claim names the document subject: {st:#}");
        }
    }

    // 3. The three formats agree about whether the record was emitted.
    let seen = [
        ("cyclonedx-json", cdx_text.contains("waybill:nixpkgs-security")),
        ("spdx-2.3-json", spdx23_text.contains("waybill:nixpkgs-security")),
        ("spdx-3-json", spdx3_text.contains("waybill:nixpkgs-security")),
    ];
    for (fmt, present) in &seen {
        assert_eq!(
            *present, seen[0].1,
            "3: {fmt} disagrees with the others about whether the record was emitted; a \
             document-scope signal added to one emitter and forgotten in another looks like this: {seen:?}"
        );
    }

    // 4. No advisory database was contacted.
    for probe in ["osv.dev", "nvd.nist.gov", "api.osv", "cve.circl"] {
        assert!(!logs.contains(probe), "4: an advisory database was contacted ({probe}):\n{logs}");
    }
}
