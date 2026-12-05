//! Spec 1691 (#1841): the version a build reports when nobody named one.
//!
//! The pure rule is `waybill-cli/build_version.rs`, included here by path:
//! the file under test is the file `build.rs` runs.
#![allow(clippy::unwrap_used)]

mod common;

#[path = "../build_version.rs"]
mod build_version;

use std::cmp::Ordering;
use std::process::Command;

use build_version::{choose_tag, decide, next_dev, GitState};

fn tags(names: &[&str]) -> Vec<String> {
    names.iter().map(|s| s.to_string()).collect()
}

fn git(names: &[&str], clean: bool) -> GitState {
    GitState { tags_at_head: tags(names), clean }
}

#[test]
fn a_development_build_is_the_next_patch_with_dev() {
    assert_eq!(next_dev("0.20.0").unwrap(), "0.20.1-dev");
    assert_eq!(next_dev("0.20.9").unwrap(), "0.20.10-dev");
    assert_eq!(next_dev("1.0.0-rc.1").unwrap(), "1.0.1-dev");
    assert!(next_dev("0.20").is_err());
    assert_eq!(decide("0.20.0", Some(&git(&[], true))).unwrap(), "0.20.1-dev");
}

#[test]
fn the_tag_at_head_decides_only_when_the_tree_is_clean() {
    let at_release = ["v0.20.0", "v0.20.1-nightly.20261205", "waybill-fixture-other"];
    assert_eq!(decide("0.20.0", Some(&git(&at_release, true))).unwrap(), "0.20.0");
    assert_eq!(decide("0.20.0", Some(&git(&at_release, false))).unwrap(), "0.20.1-dev");
    assert_eq!(
        decide("0.20.0", Some(&git(&["v0.20.1-nightly.20261205"], true))).unwrap(),
        "0.20.1-nightly.20261205"
    );
    // Tags that are not `v<SemVer>` are not release tags.
    assert_eq!(choose_tag(&tags(&["waybill-fixture-other", "v1", "vnext", "0.20.0"]), "0.20.0").unwrap(), None);
}

#[test]
fn a_stable_tag_that_disagrees_with_the_manifest_is_an_error_naming_both() {
    let err = decide("0.20.0", Some(&git(&["v0.99.0"], true))).unwrap_err();
    assert!(err.contains("v0.99.0") && err.contains("0.20.0"), "{err}");
}

#[test]
fn without_git_metadata_the_build_is_the_manifests_version() {
    assert_eq!(decide("0.20.0", None).unwrap(), "0.20.0");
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

fn git_here(args: &[&str]) -> Option<String> {
    let o = Command::new("git").args(args).current_dir(env!("CARGO_MANIFEST_DIR")).output().ok()?;
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).trim().to_string())
}

/// This build, whatever checkout it was made from, reports what the rule
/// says for that checkout.
#[test]
fn this_build_reports_what_the_rule_says_for_this_checkout() {
    let o = Command::new(common::bin()).arg("--version").output().unwrap();
    let reported = String::from_utf8(o.stdout).unwrap().trim().strip_prefix("waybill ").unwrap().to_string();
    if option_env!("WAYBILL_VERSION").is_some() {
        return; // An explicit version was given at build time; the rule did not run.
    }
    let manifest = env!("CARGO_PKG_VERSION");
    let dev = next_dev(manifest).unwrap();
    let release_tags: Option<Vec<String>> = git_here(&["tag", "--points-at", "HEAD"]).map(|t| {
        t.lines()
            .filter_map(|l| l.strip_prefix('v'))
            .filter(|v| build_version::is_valid_semver(v))
            .map(str::to_string)
            .collect()
    });
    match release_tags.as_deref() {
        // No git, or no repository: a source archive.
        None => assert_eq!(reported, manifest),
        Some([]) => {
            assert_eq!(reported, dev);
            assert_eq!(semver_cmp(manifest, &reported), Ordering::Less);
        }
        // At a release tag the answer depends on whether the tree was clean
        // when the build script ran; either is the rule's.
        Some(at_head) => assert!(reported == dev || at_head.contains(&reported), "{reported} is neither {dev} nor a tag at HEAD"),
    }
}
