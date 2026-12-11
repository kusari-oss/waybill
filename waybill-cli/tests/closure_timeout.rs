//! #1785 — `--nix-closure-timeout-secs` sets the closure tier's budget.
//!
//! The closure tier's budget was fixed at 300 s: `scan_cmd` passed `None` to
//! `ClosureConfig::from_flags`, and no flag reached it. Every assertion is on
//! the emitted document, through a stub `nix` whose `derivation show` sleeps.

#![cfg(unix)]
#![allow(clippy::unwrap_used)]

#[allow(unused_imports)]

use crate::common;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use common::nix_stub::{NixStub, Rows, Scan, DEFAULT_ATTR};

fn project() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/closure_role_scope/project")
}

fn fixture(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/nix_closure_subject")
        .join(name);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()))
}

/// A closure scan whose `derivation show` answers after `delay` seconds.
fn scan(delay: u32, extra: &[&str]) -> Scan {
    let closure = fixture("closure.json");
    let rows = fixture("rows.json");
    let mut args = vec!["--nix-closure"];
    args.extend_from_slice(extra);
    NixStub {
        project: project(),
        closure: &closure,
        rows: Rows::Json(&rows),
        attr: DEFAULT_ATTR,
        closure_delay_secs: Some(delay),
        ..Default::default()
    }
    .scan(&args)
}

fn doc_props(s: &Scan) -> HashMap<String, String> {
    s.cdx["metadata"]["properties"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|p| {
                    Some((p["name"].as_str()?.to_string(), p["value"].as_str()?.to_string()))
                })
                .collect()
        })
        .unwrap_or_default()
}

#[test]
fn i1785_the_flag_bounds_the_closure() {
    // CONTROL: the same slow `nix` under the default budget yields a closure,
    // so the degradation below is the flag's doing and not the stub's.
    let control = scan(2, &[]);
    let props = doc_props(&control);
    assert!(
        props.contains_key("waybill:nix-closure") && !props.contains_key("waybill:nix-closure-degraded"),
        "under the default budget a 2 s closure query succeeds; doc props: {:?}\nstderr:\n{}",
        props.keys().collect::<Vec<_>>(),
        control.stderr
    );

    let bounded = scan(3, &["--nix-closure-timeout-secs", "1"]);
    let props = doc_props(&bounded);
    let degraded = props.get("waybill:nix-closure-degraded").unwrap_or_else(|| {
        panic!(
            "a 3 s closure query under a 1 s budget must degrade; doc props: {:?}\nstderr:\n{}",
            props.keys().collect::<Vec<_>>(),
            bounded.stderr
        )
    });
    let value: serde_json::Value = serde_json::from_str(degraded).unwrap();
    assert_eq!(value["reason"], "budget-exceeded", "C190: {degraded}");
    assert!(
        bounded.stderr.contains("exceeded its 1s budget"),
        "the log names the budget the operator set:\n{}",
        bounded.stderr
    );
}

#[test]
fn i1785_the_flag_requires_the_closure_and_rejects_zero() {
    let bin = env!("CARGO_BIN_EXE_waybill");
    let without = Command::new(bin)
        .args(["sbom", "scan", "--path"])
        .arg(project())
        .args(["--nix-closure-timeout-secs", "30"])
        .output()
        .unwrap();
    assert!(!without.status.success(), "the flag alone is an argument error");
    assert!(
        String::from_utf8_lossy(&without.stderr).contains("--nix-closure"),
        "the error names the missing flag: {}",
        String::from_utf8_lossy(&without.stderr)
    );

    let zero = Command::new(bin)
        .args(["sbom", "scan", "--path"])
        .arg(project())
        .args(["--nix-closure", "--nix-closure-timeout-secs", "0"])
        .output()
        .unwrap();
    assert!(!zero.status.success(), "0 would be an unbounded closure; it is rejected");
    assert!(String::from_utf8_lossy(&zero.stderr).contains("0 is not in"));
}
