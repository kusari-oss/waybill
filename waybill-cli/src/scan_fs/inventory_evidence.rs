//! Spec 1677 (#1765, #1766) — which ecosystems a scan read an entry for that
//! enumerates the whole ecosystem.
//!
//! CycloneDX `compositions` marks an ecosystem's `assemblies` `complete` only
//! with this evidence, and only when no reason code says its inventory may be
//! missing members (`generate::cyclonedx::compositions::coverage`).
//!
//! The nine ecosystems covered before spec 1677 keep their own rules, which
//! encode what each source can enumerate: a dpkg/apk database or an rpmdb is
//! the whole installed set; a Go binary's BuildInfo is every linked module; a
//! JAR scan is not the whole maven ecosystem. Every other ecosystem takes a
//! default: an entry of tier `source`, `deployed` or `build` (a lockfile, an
//! installed tree, a build closure).
//!
//! **A first-party main module is never evidence.** It is `source`-tier because
//! it is read from the project's own manifest, which says nothing about whether
//! its dependencies were resolved. Counting it marked a `pyproject.toml` with
//! two unresolved declarations `complete` (#1766), and an `npm-express` with 43
//! (`specs/1677-cdx-compositions/measurements/compositions.md`).

use std::collections::BTreeSet;

use crate::scan_fs::package_db::PackageDbEntry;

fn is_main_module(e: &PackageDbEntry) -> bool {
    e.extra_annotations.get("waybill:component-role").and_then(|v| v.as_str()) == Some("main-module")
}

/// Whether one entry is whole-inventory evidence for its ecosystem, and which.
fn evidence_of(e: &PackageDbEntry) -> Option<&str> {
    if is_main_module(e) {
        return None;
    }
    if e.source_path.contains("dpkg/status") {
        return Some("deb");
    }
    if e.source_path.contains("apk/db/installed") {
        return Some("apk");
    }
    use waybill_common::types::vocab::SbomTier::{Analyzed, Build, Deployed, Source};
    let tier = e.sbom_tier;
    let eco = e.purl.ecosystem();
    let whole = match eco {
        // Only through their database path, above.
        "deb" | "apk" => false,
        // Lockfile (`source`) or installed tree (`deployed`); `design` is an
        // unresolved range (FR-019 / research R13 of the pip milestone).
        "pypi" | "npm" => matches!(tier, Some(Deployed | Source)),
        // go.sum, or a binary's BuildInfo: the binary is the whole ecosystem
        // on a scratch or distroless image.
        "golang" => matches!(tier, Some(Analyzed | Source)),
        // Cargo.lock / Gemfile.lock / a resolved pom; a JAR scan (`analyzed`)
        // is a subset (T054).
        "cargo" | "gem" | "maven" => matches!(tier, Some(Source)),
        // rpmdb entries cover the whole installed set.
        "rpm" => true,
        _ => matches!(tier, Some(Source | Deployed | Build)),
    };
    whole.then_some(eco)
}

/// The ecosystems with whole-inventory evidence, sorted.
pub(crate) fn inventory_evidence(entries: &[PackageDbEntry]) -> Vec<String> {
    entries.iter().filter_map(evidence_of).map(str::to_string).collect::<BTreeSet<_>>().into_iter().collect()
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;
    use waybill_common::types::purl::Purl;

    fn base(purl: &str, source: &str) -> PackageDbEntry {
        PackageDbEntry {
            extra_source_paths: Vec::new(),
            depends_ecosystem: None,
            build_inclusion: None,
            purl: Purl::new(purl).unwrap(),
            name: String::new(),
            version: String::new(),
            arch: None,
            source_path: source.into(),
            depends: Vec::new(),
            maintainer: None,
            licenses: Vec::new(),
            lifecycle_scope: None,
            requirement_ranges: Vec::new(),
            source_type: None,
            buildinfo_status: None,
            evidence_kind: None,
            binary_class: None,
            binary_stripped: None,
            linkage_kind: None,
            detected_go: None,
            confidence: None,
            binary_packed: None,
            raw_version: None,
            parent_purl: None,
            npm_role: None,
            co_owned_by: None,
            hashes: Vec::new(),
            sbom_tier: None,
            shade_relocation: None,
            extra_annotations: Default::default(),
            binary_role: None,
        }
    }

    fn entry(purl: &str, tier: &str, source_path: &str) -> PackageDbEntry {
        let mut e = base(purl, source_path);
        e.sbom_tier = Some(tier.parse().unwrap());
        e
    }

    fn main_module(purl: &str) -> PackageDbEntry {
        let mut e = entry(purl, "source", "/p/pyproject.toml");
        e.extra_annotations.insert("waybill:component-role".into(), serde_json::json!("main-module"));
        e
    }

    #[test]
    fn s1677_a_main_module_is_not_evidence() {
        assert!(inventory_evidence(&[main_module("pkg:pypi/app@0.1.0")]).is_empty());
        assert_eq!(
            inventory_evidence(&[main_module("pkg:pypi/app@0.1.0"), entry("pkg:pypi/a@1.0", "source", "/p/uv.lock")]),
            vec!["pypi"]
        );
    }

    #[test]
    fn s1677_the_nine_keep_their_rules() {
        let ev = |e: PackageDbEntry| inventory_evidence(&[e]);
        assert_eq!(ev(entry("pkg:deb/debian/jq@1.6", "deployed", "/var/lib/dpkg/status")), vec!["deb"]);
        assert!(ev(entry("pkg:deb/debian/jq@1.6", "analyzed", "/x/jq.deb")).is_empty());
        assert_eq!(ev(entry("pkg:golang/example.com/m@v1.0.0", "analyzed", "/bin/app")), vec!["golang"]);
        assert!(ev(entry("pkg:maven/g/a@1.0", "analyzed", "/x/a.jar")).is_empty());
        assert_eq!(ev(entry("pkg:maven/g/a@1.0", "source", "/p/pom.xml")), vec!["maven"]);
        assert!(ev(entry("pkg:cargo/a@1.0", "build", "/nix/store/x")).is_empty());
        assert_eq!(ev(entry("pkg:rpm/redhat/bash@5", "deployed", "/var/lib/rpm")), vec!["rpm"]);
        assert!(ev(entry("pkg:pypi/a", "design", "/p/requirements.txt")).is_empty());
    }

    #[test]
    fn s1677_other_ecosystems_take_the_default() {
        let ev = |e: PackageDbEntry| inventory_evidence(&[e]);
        assert_eq!(ev(entry("pkg:hackage/a@1.0", "source", "/p/stack.yaml.lock")), vec!["hackage"]);
        assert_eq!(ev(entry("pkg:generic/a@1", "build", "/nix/store/x")), vec!["generic"]);
        assert!(ev(entry("pkg:hackage/a", "design", "/p/package.yaml")).is_empty());
        assert!(ev(entry("pkg:generic/a@1", "analyzed", "/bin/a")).is_empty());
    }
}
