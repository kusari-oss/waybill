//! Spec 1714 (#1914) US3: a binary built wholly from one vendored tree is
//! shipped by the project that vendors it.
//!
//! The binary reader gives each binary's `sole_tree` (`embedded_paths`): the
//! chain `[project, tree, …]` that every compiled, non-toolchain source path
//! shares. When nothing else owns the binary (no C227 listing, no record
//! attributing it, no pip owner), the project's installed record contains it,
//! through `contain::contain_listed`'s owner map. The binary keeps the nested
//! tree identity spec 1534 gives it (`pkg:generic/dyninst` inside each Dyninst
//! library).
//!
//! Only libraries qualify (clarification, T025). A program whose only
//! embedded compiled paths are one tree's links that tree's library: on the
//! ROCm SDK, 48 test programs carry only googletest's paths and are not
//! googletest builds. Every true case measured is a shared or static library.
//!
//! No component is made for the tree (clarification, T018): it would carry
//! the PURL of spec 1534's nested copies of the same tree, and CycloneDX
//! nesting and SPDX both key containers by PURL. On the ROCm SDK `timemory` is
//! nested in ten other binaries, so a `timemory` container would have put
//! `libgotcha.so.2.4.2` inside each of them.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use super::contain::{is_binary_file, listers, rel};
use super::resolve::FilePackageOwners;
use super::RecordKind;
use crate::scan_fs::binary::embedded_paths::{EmbeddedPathFinding, STOPLIST};
use crate::scan_fs::package_db::PackageDbEntry;
use waybill_common::resolution::BinaryRole;

/// Internal: on a vendored-tree build whose project has no installed record,
/// the project's directory name. `orphan_reason.rs` gives such a build, when
/// unreachable and uncontained, `unrecorded-vendoring-project`. Filtered from
/// every document (`is_internal_emission_key`).
pub(crate) const VENDORING_PROJECT_KEY: &str = "waybill:vendoring-project";

/// What [`vendored_owners`] did, for its INFO line.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct VendoredCoverage {
    /// Builds given their project's record as owner.
    pub(crate) owned: usize,
    /// Builds whose project has no installed record (the internal marker).
    pub(crate) no_record: usize,
    /// Builds whose project name matches records stating different PURLs.
    pub(crate) ambiguous: usize,
    /// Binaries with a `sole_tree` that something else already owns.
    pub(crate) already_owned: usize,
    /// Binaries with a `sole_tree` that are not libraries (programs).
    pub(crate) not_a_library: usize,
}

/// Each installed versioned record, by lowercase name: its PURLs.
fn records_by_name(entries: &[PackageDbEntry]) -> BTreeMap<String, BTreeSet<String>> {
    let mut out: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for e in entries.iter().filter(|e| e.binary_class.is_none() && e.parent_purl.is_none() && !e.version.is_empty()) {
        let m = e.extra_annotations.get("waybill:source-mechanism").and_then(|v| v.as_str());
        if m == Some(RecordKind::PkgConfig.source_mechanism()) || m == Some(RecordKind::CmakeVersion.source_mechanism()) {
            out.entry(e.name.to_ascii_lowercase()).or_default().insert(e.purl.as_str().to_string());
        }
    }
    out
}

/// Spec 1714 FR-007, FR-008: add each qualifying build's project record to
/// `owners`, or mark the build when the project has no record. A build
/// qualifies when its finding has a `sole_tree` and it is a shared or static
/// library file that is uncontained, listed in no C227 and has no owner yet.
pub(crate) fn vendored_owners(
    entries: &mut [PackageDbEntry],
    findings: &BTreeMap<String, EmbeddedPathFinding>,
    owners: &mut FilePackageOwners,
    root: &Path,
) -> VendoredCoverage {
    let mut cov = VendoredCoverage::default();
    if !findings.values().any(|f| f.sole_tree.is_some()) {
        return cov;
    }
    let listed = listers(entries);
    let records = records_by_name(entries);
    for e in entries.iter_mut().filter(|e| is_binary_file(e)) {
        let Some(chain) = findings.get(&e.source_path).and_then(|f| f.sole_tree.as_ref()) else { continue };
        let Some(project) = chain.first() else { continue };
        let key = (e.purl.as_str().to_string(), e.source_path.clone());
        let is_listed = std::iter::once(&e.source_path).chain(&e.extra_source_paths).any(|p| listed.contains_key(&rel(p, root)));
        if e.parent_purl.is_some() || is_listed || owners.contains_key(&key) {
            cov.already_owned += 1;
            continue;
        }
        if !matches!(e.binary_role, Some(BinaryRole::SharedLibrary | BinaryRole::StaticLibrary)) {
            cov.not_a_library += 1;
            continue;
        }
        let candidates = if STOPLIST.contains(&project.as_str()) { None } else { records.get(project) };
        match candidates.map(|c| c.iter().collect::<Vec<_>>()).as_deref() {
            Some([one]) => {
                owners.insert(key, vec![(*one).clone()]);
                cov.owned += 1;
            }
            Some(_) => cov.ambiguous += 1,
            None => {
                e.extra_annotations.insert(VENDORING_PROJECT_KEY.to_string(), serde_json::json!(project));
                cov.no_record += 1;
            }
        }
    }
    cov
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;
    use crate::scan_fs::package_db::installed_lib::resolve::EMBEDDED_PATH_BINARIES;
    use waybill_common::types::purl::Purl;

    const ROOT: &str = "/r";

    /// Copied from `licence_files::attach`'s tests.
    fn entry(name: &str, purl: &str, source: &str) -> PackageDbEntry {
        PackageDbEntry {
            extra_source_paths: Vec::new(),
            depends_ecosystem: None,
            build_inclusion: None,
            purl: Purl::new(purl).unwrap(),
            name: name.into(),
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

    fn build(file: &str) -> PackageDbEntry {
        let mut e = entry(file, &format!("pkg:generic/{file}?file-sha256=01"), &format!("/r/lib/{file}"));
        e.binary_class = Some(waybill_common::types::vocab::BinaryClass::Elf);
        e.binary_role = Some(BinaryRole::SharedLibrary);
        e
    }

    fn record(name: &str, version: &str, mechanism: &str) -> PackageDbEntry {
        let mut e = entry(name, &format!("pkg:generic/{name}@{version}"), &format!("/r/lib/cmake/{name}/{name}-config-version.cmake"));
        e.version = version.into();
        e.extra_annotations.insert("waybill:source-mechanism".into(), serde_json::json!(mechanism));
        e
    }

    fn findings(file: &str, chain: &[&str]) -> BTreeMap<String, EmbeddedPathFinding> {
        let f = EmbeddedPathFinding { sole_tree: Some(chain.iter().map(|s| s.to_string()).collect()), ..Default::default() };
        BTreeMap::from([(format!("/r/lib/{file}"), f)])
    }

    fn run(entries: &mut [PackageDbEntry], chain: &[&str]) -> (FilePackageOwners, VendoredCoverage) {
        let mut owners = FilePackageOwners::new();
        let cov = vendored_owners(entries, &findings("libdyn.so", chain), &mut owners, Path::new(ROOT));
        (owners, cov)
    }

    #[test]
    fn a_qualifying_build_is_owned_by_its_project() {
        let mut entries = vec![build("libdyn.so"), record("waybill-fixture-proj", "1.7.0", "cmake-package-version")];
        let (owners, cov) = run(&mut entries, &["waybill-fixture-proj", "dyn"]);
        assert_eq!(
            owners.get(&("pkg:generic/libdyn.so?file-sha256=01".to_string(), "/r/lib/libdyn.so".to_string())),
            Some(&vec!["pkg:generic/waybill-fixture-proj@1.7.0".to_string()])
        );
        assert_eq!(cov.owned, 1);
        assert!(!entries[0].extra_annotations.contains_key(VENDORING_PROJECT_KEY));
    }

    #[test]
    fn an_owned_build_is_left() {
        // Listed in a C227, attributed by a record, or owned by pip.
        let mut listed = vec![build("libdyn.so"), record("waybill-fixture-proj", "1.7.0", "pkg-config")];
        listed[1].extra_annotations.insert(EMBEDDED_PATH_BINARIES.into(), serde_json::json!([{"path": "lib/libdyn.so"}]));
        let (owners, cov) = run(&mut listed, &["waybill-fixture-proj", "dyn"]);
        assert!(owners.is_empty());
        assert_eq!(cov.already_owned, 1);

        let mut piped = vec![build("libdyn.so"), record("waybill-fixture-proj", "1.7.0", "pkg-config")];
        piped[0].parent_purl = Some("pkg:pypi/waybill-fixture-wheel@1".into());
        let (owners, _) = run(&mut piped, &["waybill-fixture-proj", "dyn"]);
        assert!(owners.is_empty());

        let mut attributed = vec![build("libdyn.so"), record("waybill-fixture-proj", "1.7.0", "pkg-config")];
        let mut owners = FilePackageOwners::new();
        let key = ("pkg:generic/libdyn.so?file-sha256=01".to_string(), "/r/lib/libdyn.so".to_string());
        owners.insert(key.clone(), vec!["pkg:generic/other@2".into()]);
        vendored_owners(&mut attributed, &findings("libdyn.so", &["waybill-fixture-proj", "dyn"]), &mut owners, Path::new(ROOT));
        assert_eq!(owners.get(&key), Some(&vec!["pkg:generic/other@2".to_string()]), "the record's attribution stays");
    }

    /// Clarification (T025): a program is not a build of the one tree whose
    /// paths it carries; a static library is.
    #[test]
    fn only_libraries_qualify() {
        let mut program = vec![build("libdyn.so"), record("waybill-fixture-proj", "1.7.0", "pkg-config")];
        program[0].binary_role = Some(BinaryRole::Application);
        let (owners, cov) = run(&mut program, &["waybill-fixture-proj", "dyn"]);
        assert!(owners.is_empty());
        assert_eq!((cov.not_a_library, cov.no_record), (1, 0));
        assert!(!program[0].extra_annotations.contains_key(VENDORING_PROJECT_KEY), "no reason either");
        let mut archive = vec![build("libdyn.so"), record("waybill-fixture-proj", "1.7.0", "pkg-config")];
        archive[0].binary_role = Some(BinaryRole::StaticLibrary);
        let (owners, _) = run(&mut archive, &["waybill-fixture-proj", "dyn"]);
        assert_eq!(owners.len(), 1);
    }

    #[test]
    fn records_of_two_versions_contain_nothing() {
        let mut entries = vec![
            build("libdyn.so"),
            record("waybill-fixture-proj", "1.7.0", "cmake-package-version"),
            record("waybill-fixture-proj", "1.8.0", "pkg-config"),
        ];
        let (owners, cov) = run(&mut entries, &["waybill-fixture-proj", "dyn"]);
        assert!(owners.is_empty());
        assert_eq!(cov.ambiguous, 1);
    }

    #[test]
    fn no_record_marks_the_build() {
        let mut entries = vec![build("libdyn.so"), record("waybill-fixture-other", "1.0", "pkg-config")];
        let (owners, cov) = run(&mut entries, &["waybill-fixture-proj", "dyn"]);
        assert!(owners.is_empty());
        assert_eq!(cov.no_record, 1);
        assert_eq!(entries[0].extra_annotations.get(VENDORING_PROJECT_KEY), Some(&serde_json::json!("waybill-fixture-proj")));
    }

    /// The project is matched by whole name, as spec 1534 matches a path
    /// segment: a record whose name is part of the project's is not it.
    #[test]
    fn a_record_named_by_a_substring_does_not_match() {
        let mut entries = vec![build("libdyn.so"), record("waybill-fixture-pro", "1.0", "pkg-config")];
        let (owners, cov) = run(&mut entries, &["waybill-fixture-proj", "dyn"]);
        assert!(owners.is_empty());
        assert_eq!(cov.no_record, 1);
    }

    #[test]
    fn a_stoplisted_name_never_matches() {
        let mut entries = vec![build("libdyn.so"), record("amd", "1.0", "pkg-config")];
        let (owners, cov) = run(&mut entries, &["amd", "dyn"]);
        assert!(owners.is_empty());
        assert_eq!(cov.no_record, 1);
    }

    #[test]
    fn a_versionless_package_is_not_a_project_record() {
        let mut entries = vec![build("libdyn.so"), record("waybill-fixture-proj", "", "cmake-package-config")];
        let (owners, cov) = run(&mut entries, &["waybill-fixture-proj", "dyn"]);
        assert!(owners.is_empty());
        assert_eq!(cov.no_record, 1);
    }
}
