//! Document-scope facts: what a cataloger states about the whole scan
//! (spec 1690, #1834).
//!
//! Contract: `specs/1690-catalog-document-facts/contracts/facts.md`.
//!
//! A fact is declared once, as a `static` [`FactDecl`] in the module that
//! owns its value's type, and listed in [`DECLARED_FACTS`]. The
//! declaration's type parameter ties the identifier to the value type, so
//! a consumer reads a fact as the type it was written with.
//!
//! In this feature a fact travels from its cataloger to `read_all`'s
//! result. From there each built-in fact is copied into the named field
//! that carried it before; the emitters do not read this channel yet.

use std::any::Any;

/// The declaration of one fact.
pub(crate) struct FactDecl<T> {
    /// Unique among declarations; listed in [`DECLARED_FACTS`].
    pub(crate) id: &'static str,
    /// How several values of this fact become one.
    pub(crate) rule: Rule<T>,
    /// The value's serialised form, for a per-cataloger document (#1485).
    /// `None` declares an internal fact (spec 1693): working state another
    /// cataloger or a later phase reads. It is never serialised, and one
    /// nobody takes is dropped, so it cannot reach a document.
    pub(crate) to_json: Option<fn(&T) -> serde_json::Value>,
}

/// How values of one fact, from several catalogers, become one.
pub(crate) enum Rule<T> {
    /// The first in dispatch order. What the archive merge calls
    /// "parent only".
    KeepFirst,
    /// Fold in dispatch order (for example, add counts).
    #[allow(dead_code)] // no built-in fact combines yet; tests do
    Combine(fn(T, T) -> T),
    /// No single value: the consumer takes every one
    /// ([`super::dispatch::CatalogOutputs::take_fact`]).
    KeepAll,
}

/// Every declared fact's identifier. An output carrying any other is
/// discarded whole, as a failed cataloger's is.
pub(crate) const DECLARED_FACTS: &[&str] =
    &[
    "binary-archives",
    "binary-embedded-findings",
    "binary-owned",
    "binary-test-inputs",
    "brew-licence-counts",
    "cargo-divergences",
    "cmake-declared-downloads",
    "cmake-fetch-coverage",
    "file-tier-walker-stats",
    "git-submodule-coverage",
    "git-submodule-dirs",
    "therock-submodule-paths",
    "go-binary-main-modules",
    "golang-scan-signals",
    "gradle-scan-summary",
    "haskell-parse-summary",
    "helm-extraction-mode",
    "installed-lib-records",
    "licence-files",
    "maven-scan-target-coord",
    "nix-closure-read",
    "opkg-scan-ambiguity",
    "pants-go-build-files",
    "pants-resolve-part",
    "pip-record-owners",
];

/// One fact inside a cataloger's output.
pub(crate) struct Fact {
    pub(crate) id: &'static str,
    pub(crate) value: Box<dyn Any + Send + Sync>,
    /// `None` for an internal fact.
    pub(crate) json: Option<serde_json::Value>,
}

impl Fact {
    pub(crate) fn new<T: Send + Sync + 'static>(decl: &'static FactDecl<T>, value: T) -> Self {
        let json = decl.to_json.map(|to_json| to_json(&value));
        Self { id: decl.id, value: Box::new(value), json }
    }
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;

    #[test]
    fn declared_facts_are_unique() {
        let mut ids = DECLARED_FACTS.to_vec();
        ids.sort_unstable();
        let before = ids.len();
        ids.dedup();
        assert_eq!(before, ids.len(), "a fact identifier is declared twice");
    }

    /// FR-006: every built-in declaration is listed, so an output carrying
    /// one is never discarded as undeclared. FR-008: each serialises.
    #[test]
    fn every_builtin_declaration_is_listed_and_serialises() {
        use crate::scan_fs::package_db::{
            cargo, cmake, cmake_download, git_submodule, go_binary, golang, gradle, haskell, helm, installed_lib, maven,
            opkg,
            pants, pants_go, pip,
        };
        let haskell_json = (haskell::PARSE_SUMMARY.to_json.unwrap())(&haskell::HaskellParseSummary {
            skipped_entries: 2,
            ..Default::default()
        });
        assert_eq!(haskell_json["skipped_entries"], 2);
        let part_json = (pants::RESOLVE_PART.to_json.unwrap())(&pants::ResolveSummaryPart {
            namespace: crate::scan_fs::package_db::pants_resolve::LanguageNamespace::Jvm,
            declared: vec!["waybill-fixture".to_string()],
            discovered: Vec::new(),
            weak_classification: 0,
            unanchored_lockfiles: 0,
        });
        assert_eq!(part_json["namespace"], "jvm");
        let gradle_json = (gradle::SCAN_SUMMARY.to_json.unwrap())(&gradle::ladder::GradleScanSummary::empty());
        assert!(gradle_json.is_object() && gradle_json.get("aggregate_tier").is_some());

        let divergences_json = (cargo::DIVERGENCES.to_json.unwrap())(&Vec::new());
        assert!(divergences_json.is_array());

        // Spec 1693: the coverage counts serialise as row C222 does.
        let coverage_json = (git_submodule::COVERAGE.to_json.unwrap())(&git_submodule::SubmoduleCoverage::default());
        assert_eq!(coverage_json["pinned"], 0);
        // Internal facts have no serialised form: absolute paths and
        // working state must not be one missed `take` from a document.
        assert!(git_submodule::DIRS.to_json.is_none());
        assert!(installed_lib::RECORDS.to_json.is_none());
        assert!(cmake::FETCHES.to_json.is_none());
        assert!(pants_go::BUILD_FILES.to_json.is_none());
        assert!(golang::SIGNALS.to_json.is_none());
        assert!(opkg::SCAN_AMBIGUITY.to_json.is_none());
        assert!(pip::RECORD_OWNERS.to_json.is_none());
        assert!(go_binary::MAIN_MODULES.to_json.is_none());
        assert!(maven::SCAN_TARGET_COORD.to_json.is_none());
        assert!(helm::EXTRACTION_MODE.to_json.is_none());
        // Spec 1699: the binary tier's four facts are working state for
        // the steps after it.
        use crate::scan_fs::binary;
        assert!(binary::OWNED.to_json.is_none());
        assert!(binary::ARCHIVES.to_json.is_none());
        assert!(binary::EMBEDDED_FINDINGS.to_json.is_none());
        assert!(binary::TEST_INPUTS.to_json.is_none());
        // Spec 1700: the file tier's counters reach the document through
        // their own field, never this channel.
        assert!(crate::scan_fs::file_tier::WALKER_STATS.to_json.is_none());
        // Spec 1701: the closure read is working state for the scan command.
        assert!(crate::scan_fs::package_db::nix::closure::READ.to_json.is_none());
        // Spec 1705: the submodule paths the binary scan matches.
        assert!(crate::scan_fs::package_db::therock::SUBMODULE_PATHS.to_json.is_none());
        let downloads_json = (cmake_download::DECLARED_DOWNLOADS.to_json.unwrap())(&r#"{"read":1}"#.to_string());
        assert_eq!(downloads_json["read"], 1);

        let ids = [
            haskell::PARSE_SUMMARY.id,
            pants::RESOLVE_PART.id,
            gradle::SCAN_SUMMARY.id,
            cargo::DIVERGENCES.id,
            git_submodule::COVERAGE.id,
            git_submodule::DIRS.id,
            installed_lib::RECORDS.id,
            cmake::FETCHES.id,
            cmake_download::DECLARED_DOWNLOADS.id,
            pants_go::BUILD_FILES.id,
            golang::SIGNALS.id,
            opkg::SCAN_AMBIGUITY.id,
            pip::RECORD_OWNERS.id,
            go_binary::MAIN_MODULES.id,
            maven::SCAN_TARGET_COORD.id,
            helm::EXTRACTION_MODE.id,
            binary::OWNED.id,
            binary::ARCHIVES.id,
            binary::EMBEDDED_FINDINGS.id,
            binary::TEST_INPUTS.id,
            crate::scan_fs::file_tier::WALKER_STATS.id,
            crate::scan_fs::package_db::nix::closure::READ.id,
            crate::scan_fs::package_db::therock::SUBMODULE_PATHS.id,
            crate::scan_fs::package_db::licence_files::FILES.id,
            crate::scan_fs::package_db::brew::LICENCE_COUNTS.id,
        ];
        for id in ids {
            assert!(DECLARED_FACTS.contains(&id), "{id} is not in DECLARED_FACTS");
        }
        assert_eq!(DECLARED_FACTS.len(), ids.len(), "a declared fact has no declaration checked here");
    }
}
