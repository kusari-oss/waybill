//! Spec 1691 (#1841): the version a build reports when nobody named one.
//!
//! The pure rule is `waybill-version/build_version.rs`, included here by
//! path: the file under test is the file `waybill-version/build.rs` runs.
#![allow(clippy::unwrap_used)]

use crate::common;

#[path = "../../waybill-version/build_version.rs"]
mod build_version;

use std::cmp::Ordering;
use std::process::Command;

use build_version::{decide, next_dev};

#[test]
fn a_development_build_is_the_next_patch_with_dev() {
    assert_eq!(next_dev("0.20.0").unwrap(), "0.20.1-dev");
    assert_eq!(next_dev("0.20.9").unwrap(), "0.20.10-dev");
    assert_eq!(next_dev("1.0.0-rc.1").unwrap(), "1.0.1-dev");
    assert!(next_dev("0.20").is_err());
    assert_eq!(decide("0.20.0", true).unwrap(), "0.20.1-dev");
}

#[test]
fn without_a_git_checkout_the_build_is_the_manifests_version() {
    assert_eq!(decide("0.20.0", false).unwrap(), "0.20.0");
}

/// The rule has two inputs and reads no git state, so nothing about the
/// checked-out commit can change the answer: the build script runs no
/// `git` and watches no path under `.git`. A version read from tags or the
/// tree's state goes stale, because cargo re-runs a build script only when
/// a watched file changes (a build made at a nightly's tag kept reporting
/// the nightly after later commits).
#[test]
fn the_build_script_reads_no_git_state() {
    let script = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../waybill-version/build.rs")).unwrap();
    let start = script.find("fn decided_version()").unwrap();
    let end = start + script[start..].find("fn write_version_file").unwrap();
    let rule = &script[start..end];
    assert!(rule.contains("is_own_git_checkout"), "control: this is the version rule's code");
    for forbidden in ["Command::new", "rev-parse", "--points-at", "packed-refs", "refs/tags", "\"HEAD\""] {
        assert!(!rule.contains(forbidden), "the version rule reads git state again: {forbidden}");
    }
    let pure = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../waybill-version/build_version.rs")).unwrap();
    assert!(!pure.contains("tags_at_head") && !pure.contains("GitState"), "the pure rule takes git state again");
}

/// SemVer 2.0.0 §11 precedence, written here so the ordering claim does
/// not rest on the code that produces the versions.
fn semver_cmp(a: &str, b: &str) -> Ordering {
    fn split(v: &str) -> (Vec<u64>, Option<&str>) {
        let v = v.split('+').next().unwrap();
        let (core, pre) = match v.split_once('-') {
            Some((c, p)) => (c, Some(p)),
            None => (v, None),
        };
        (core.split('.').map(|n| n.parse().unwrap()).collect(), pre)
    }
    fn ident(a: &str, b: &str) -> Ordering {
        match (a.parse::<u64>(), b.parse::<u64>()) {
            (Ok(x), Ok(y)) => x.cmp(&y),
            (Ok(_), Err(_)) => Ordering::Less,
            (Err(_), Ok(_)) => Ordering::Greater,
            (Err(_), Err(_)) => a.cmp(b),
        }
    }
    let ((ca, pa), (cb, pb)) = (split(a), split(b));
    ca.cmp(&cb).then_with(|| match (pa, pb) {
        (None, None) => Ordering::Equal,
        (None, Some(_)) => Ordering::Greater,
        (Some(_), None) => Ordering::Less,
        (Some(x), Some(y)) => {
            let (xs, ys): (Vec<&str>, Vec<&str>) = (x.split('.').collect(), y.split('.').collect());
            xs.iter()
                .zip(&ys)
                .map(|(p, q)| ident(p, q))
                .find(|o| o.is_ne())
                .unwrap_or_else(|| xs.len().cmp(&ys.len()))
        }
    })
}

#[test]
fn a_development_build_orders_after_the_release_and_before_the_next() {
    let released = "0.20.0";
    let dev = next_dev(released).unwrap();
    let chain = [released, dev.as_str(), "0.20.1-nightly.20261205", "0.20.1", "0.21.0"];
    for pair in chain.windows(2) {
        assert_eq!(semver_cmp(pair[0], pair[1]), Ordering::Less, "{} < {}", pair[0], pair[1]);
    }
    // Control: why the suffix is not put on the released version.
    assert_eq!(semver_cmp("0.20.0-dev", "0.20.0"), Ordering::Less);
    assert_eq!(semver_cmp("0.20.0", "0.20.0"), Ordering::Equal);
}

/// This build reports what the rule says: a checkout reports the next
/// patch with `-dev`, whatever commit or tag is checked out and whenever
/// the build script last ran.
#[test]
fn this_build_reports_what_the_rule_says_for_this_checkout() {
    let o = Command::new(common::bin()).arg("--version").output().unwrap();
    let reported = String::from_utf8(o.stdout).unwrap().trim().strip_prefix("waybill ").unwrap().to_string();
    if option_env!("WAYBILL_VERSION").is_some() {
        return; // An explicit version was given at build time; the rule did not run.
    }
    let manifest = env!("CARGO_PKG_VERSION");
    let workspace = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let expected = decide(manifest, workspace.join(".git").exists()).unwrap();
    assert_eq!(reported, expected);
    if workspace.join(".git").exists() {
        assert_eq!(semver_cmp(manifest, &reported), Ordering::Less);
    }
}
