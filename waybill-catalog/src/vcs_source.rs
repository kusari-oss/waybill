//! Spec 2025: a VCS checkout's URL and revision. The Nix closure tier builds
//! it from a derivation and the Cargo reader from a git lockfile source; it
//! sits here because neither family crate may depend on the other.

/// #1046 — a fetch that records a repository URL **and** a revision: a VCS
/// checkout, as `fetchgit` produces.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VcsSource {
    pub url: String,
    pub rev: String,
}

impl VcsSource {
    /// The SPDX VCS-location form, `git+<url>@<rev>`, which is also the
    /// purl-spec `vcs_url` value and A10's `vcs` reference.
    pub fn location(&self) -> String {
        format!("git+{}@{}", self.url, self.rev)
    }

    /// The A10 external reference: CycloneDX `vcs`, SPDX 2.3 `externalRefs`
    /// `OTHER`/`vcs`, SPDX 3 `software_sourceInfo`.
    pub fn reference(&self) -> waybill_common::resolution::ExternalReference {
        waybill_common::resolution::ExternalReference {
            ref_type: "vcs".to_string(),
            url: self.location(),
        }
    }
}
