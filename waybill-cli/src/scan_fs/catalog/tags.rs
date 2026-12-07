//! Spec 1703 (#1484): what a cataloger finds, as tags an operator can
//! select by (`--catalogers ecosystem:npm`) and the listing prints.
//!
//! Every built-in cataloger's tags were derived from what it emits
//! (`specs/1703-cataloger-selection/measurements/emissions.md`,
//! `tags.tsv`), not chosen. The vocabularies below are the measured ones;
//! a tag outside them does not compile into a test that passes.

/// One tag. Written `key:value` on the command line and in the listing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum Tag {
    /// A PURL type the cataloger inventories.
    Ecosystem(&'static str),
    /// A `waybill:sbom-tier` value its components carry (`file` for the
    /// file tier, whose components carry `waybill:component-tier: file`).
    Tier(&'static str),
    /// The kind of input it reads.
    Evidence(&'static str),
}

/// The tag keys, in the order a tag of each sorts.
pub(crate) const KEYS: [&str; 3] = ["ecosystem", "tier", "evidence"];

/// Measured tier values (emissions.md).
#[cfg(test)]
pub(crate) const TIERS: &[&str] = &["analyzed", "build", "deployed", "design", "file", "image", "source"];

/// The kinds of input a cataloger reads (emissions.md).
#[cfg(test)]
pub(crate) const EVIDENCE: &[&str] =
    &["archive", "binary", "build-graph", "file", "installed-db", "lockfile", "manifest"];

impl Tag {
    pub(crate) fn key(self) -> &'static str {
        match self {
            Tag::Ecosystem(_) => KEYS[0],
            Tag::Tier(_) => KEYS[1],
            Tag::Evidence(_) => KEYS[2],
        }
    }

    pub(crate) fn value(self) -> &'static str {
        match self {
            Tag::Ecosystem(v) | Tag::Tier(v) | Tag::Evidence(v) => v,
        }
    }

    /// `key:value`.
    pub(crate) fn render(self) -> String {
        format!("{}:{}", self.key(), self.value())
    }

    /// Whether `key:value` names this tag.
    pub(crate) fn is(self, key: &str, value: &str) -> bool {
        self.key() == key && self.value() == value
    }
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;

    #[test]
    fn a_tag_renders_as_key_colon_value() {
        assert_eq!(Tag::Ecosystem("npm").render(), "ecosystem:npm");
        assert_eq!(Tag::Tier("source").render(), "tier:source");
        assert_eq!(Tag::Evidence("installed-db").render(), "evidence:installed-db");
        assert!(Tag::Tier("design").is("tier", "design"));
        assert!(!Tag::Tier("design").is("ecosystem", "design"));
    }

    #[test]
    fn the_vocabularies_are_sorted_and_distinct() {
        for list in [TIERS, EVIDENCE] {
            let mut sorted = list.to_vec();
            sorted.sort_unstable();
            sorted.dedup();
            assert_eq!(sorted, list);
        }
    }
}
