//! Spec 1978 (R5): one answer to "may this component carry its ecosystem's
//! public registry facts?" (contracts/registry-gate.md).
//!
//! Spec 1971 (#2013) asked it for cargo only ([`from_crates_io`]). The
//! same defect appears wherever a reader records a source other than the
//! registry: a git, local, workspace or tarball npm dependency (#2037), and a
//! pip direct reference (#2049). Such a component must not be given the
//! registry's supplier, download or website, nor be looked up there, because
//! any answer would be about whatever the registry publishes under that name.

use waybill_common::types::purl::Purl;

/// Ecosystems whose package URL alone would claim a public registry.
const REGISTRY_ECOSYSTEMS: &[&str] = &["cargo", "npm", "pypi", "pub"];

/// Qualifiers that say an artifact came from somewhere other than the registry.
const NON_REGISTRY_QUALIFIERS: &[&str] = &["vcs_url", "download_url", "repository_url"];

/// C1 `waybill:source-type` values a reader writes for a non-registry source.
const NON_REGISTRY_SOURCE_TYPES: &[&str] = &["git", "url", "local", "path", "workspace", "file", "link", "portal"];

/// Whether `purl` may carry its ecosystem's public registry facts: its
/// ecosystem has one, it has no non-registry qualifier, and its recorded
/// source (`source_type`, C1) is not a non-registry kind.
pub fn from_public_registry(purl: &Purl, source_type: Option<&str>) -> bool {
    REGISTRY_ECOSYSTEMS.contains(&purl.ecosystem())
        && !NON_REGISTRY_QUALIFIERS.iter().any(|q| purl.qualifier(q).is_some())
        && !source_type.is_some_and(|st| NON_REGISTRY_SOURCE_TYPES.contains(&st))
}

/// Whether a component is a crates.io crate, so may carry crates.io's facts: a
/// `pkg:cargo` URL with no qualifier, from no git, path or workspace source.
/// Spec 1978: the qualifier and source checks are the shared registry gate's,
/// plus "no qualifier at all", which spec 1971's alternate-registry crates rely
/// on (`?repository_url=` is one of the gate's qualifiers; a crate with any
/// other qualifier is not a plain crates.io crate either).
pub fn from_crates_io(purl: &Purl, source_type: Option<&str>) -> bool {
    purl.ecosystem() == "cargo"
        && !purl.has_qualifiers()
        && from_public_registry(purl, source_type)
}

/// Whether a component may carry its ecosystem's registry claims (supplier,
/// registry download or website, a registry lookup). cargo keeps spec 1971's
/// rule (`from_crates_io`); npm, pypi and pub ask the gate; any other
/// ecosystem is outside it and unchanged.
pub fn may_claim_registry(purl: &Purl, source_type: Option<&str>) -> bool {
    match purl.ecosystem() {
        "cargo" => from_crates_io(purl, source_type),
        "npm" | "pypi" | "pub" => from_public_registry(purl, source_type),
        _ => true,
    }
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;

    fn p(s: &str) -> Purl {
        Purl::new(s).unwrap()
    }

    #[test]
    fn s1978_each_registry_ecosystem_with_a_plain_purl() {
        for s in ["pkg:cargo/x@1.0.0", "pkg:npm/x@1.0.0", "pkg:npm/%40s/x@1.0.0", "pkg:pypi/x@1.0", "pkg:pub/x@1.0.0"] {
            assert!(from_public_registry(&p(s), None), "{s}");
        }
    }

    #[test]
    fn s1978_each_non_registry_qualifier() {
        for q in NON_REGISTRY_QUALIFIERS {
            let s = format!("pkg:npm/x@1.0.0?{q}=https%3A%2F%2Fexample.invalid%2Fx");
            assert!(!from_public_registry(&p(&s), None), "{s}");
        }
    }

    #[test]
    fn s1978_each_non_registry_source_type() {
        for st in NON_REGISTRY_SOURCE_TYPES {
            assert!(!from_public_registry(&p("pkg:pypi/x@1.0"), Some(st)), "{st}");
        }
        // Registry-ish or reader-specific C1 values do not withhold it.
        for st in ["pub-hosted", "declared-not-cached", "registry"] {
            assert!(from_public_registry(&p("pkg:pypi/x@1.0"), Some(st)), "{st}");
        }
    }

    #[test]
    fn s1978_may_claim_registry_by_ecosystem() {
        assert!(may_claim_registry(&p("pkg:maven/g/a@1"), Some("git")), "outside the gate");
        assert!(!may_claim_registry(&p("pkg:npm/x@1.0.0?vcs_url=git%2Bhttps%3A%2F%2Fexample.invalid%2Fx"), None));
        assert!(!may_claim_registry(&p("pkg:cargo/x@1.0.0?arch=x86_64"), None), "spec 1971: any cargo qualifier");
        assert!(may_claim_registry(&p("pkg:cargo/x@1.0.0"), None));
    }

    #[test]
    fn s1978_other_ecosystems_are_outside_the_gate() {
        for s in ["pkg:maven/g/a@1", "pkg:golang/example.invalid/m@v1.0.0", "pkg:nuget/x@1.0.0", "pkg:gem/x@1.0.0"] {
            assert!(!from_public_registry(&p(s), None), "{s}");
        }
    }

    #[test]
    fn s1971_only_crates_io_crates_carry_its_facts() {
        let p = |s: &str| Purl::new(s).unwrap();
        assert!(from_crates_io(&p("pkg:cargo/waybill-fixture-dep@1.0.0"), None));
        assert!(from_crates_io(&p("pkg:cargo/waybill-fixture-dep@1.0.0"), Some("declared-not-cached")));
        for st in ["workspace", "path", "git"] {
            assert!(!from_crates_io(&p("pkg:cargo/waybill-fixture-dep@1.0.0"), Some(st)), "{st}");
        }
        for q in ["vcs_url=git%2Bhttps://example.invalid/x%40abc", "repository_url=https://example.invalid/i", "source=local", "source=crates.io"] {
            assert!(!from_crates_io(&p(&format!("pkg:cargo/waybill-fixture-dep@1.0.0?{q}")), None), "{q}");
        }
        assert!(!from_crates_io(&p("pkg:npm/waybill-fixture-dep@1.0.0"), None));
    }
}
