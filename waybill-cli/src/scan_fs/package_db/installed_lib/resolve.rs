//! Phase 2 of the installed-library reader (spec 1531, research R2–R6, R9).
//!
//! Called from `scan_fs::scan_path` after the binary scan, with the
//! OS-package claims and the binary file components. It:
//! 1. drops records an OS package owns (FR-015) or that failed to parse;
//! 2. builds one `pkg:generic/<name>@<version>` entry per remaining record;
//! 3. resolves `Requires` / `Requires.private` to exact PURLs (FR-004,
//!    FR-011);
//! 4. lists each library's matching shared-library files in its evidence
//!    (FR-010);
//! 5. counts everything in the coverage record (C225, FR-008).

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

use waybill_common::resolution::BinaryRole;
use waybill_common::types::purl::{encode_purl_segment, Purl};

use super::{ctest, location, targets, CtestFile, Phase1, Record, RecordKind, SkipReason, TargetsFile};
use crate::scan_fs::package_db::PackageDbEntry;
use crate::scan_fs::test_scope::{TestDeclarations, TestRule};

/// C225: the document-scope coverage record.
pub(crate) const ANN_INSTALLED_LIBRARY_COVERAGE: &str = "waybill:installed-library-coverage";
/// C224: the private-only `Requires.private` targets of a component.
pub(crate) const PRIVATE_REQUIRES: &str = "waybill:pkg-config-private-requires";
/// C227 (spec 1534): which evidence files came from embedded source paths.
pub(crate) const EMBEDDED_PATH_BINARIES: &str = "waybill:embedded-path-binaries";
/// Spec 1710: C197's value on a versionless package (spec 1618's value for a
/// CMake package that declares no version).
pub(crate) const NOT_DECLARED: &str = "not-declared";
/// C103, widened (research R5): the declared case of a CMake package name.
const CMAKE_DECLARED_NAME: &str = "waybill:cmake-find-package-name";

/// Spec 1969 (#2005), C336: the `Name:` lines that decided a pkg-config
/// record's identity, `[{"file", "name"}]`. CycloneDX writes it as the
/// `manifest-analysis` identity method's `value`; SPDX as an annotation.
pub(crate) const PKG_CONFIG_NAME_KEY: &str = "waybill:pkg-config-name";
/// Spec 1711 (C261): the config that `include()`s a version file CMake's
/// version selection does not read.
pub(crate) const CMAKE_VERSION_INCLUDED_BY: &str = "waybill:cmake-version-included-by";

/// The OS-package claims (`DbScanResult::os_claimed_*`).
pub(crate) struct OsClaims<'a> {
    pub(crate) paths: &'a HashSet<PathBuf>,
    #[cfg(unix)]
    pub(crate) inodes: &'a HashSet<(u64, u64)>,
}

/// The C225 coverage record (data-model.md).
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct Coverage {
    pub(crate) pkg_config_read: usize,
    pub(crate) pkg_config_emitted: usize,
    pub(crate) cmake_read: usize,
    pub(crate) cmake_emitted: usize,
    pub(crate) skipped: BTreeMap<SkipReason, usize>,
    pub(crate) unresolved_requires: usize,
    pub(crate) version_disagreements: usize,
    /// Spec 1532 FR-007: present only when an exported-targets file was
    /// matched.
    pub(crate) exported_targets: Option<ExportedTargetsCoverage>,
    /// Spec 1710: self-deriving package configs. Present only when one was read.
    pub(crate) package_config: Option<ExportedTargetsCoverage>,
    /// Spec 1534 FR-007: present only when an examined binary carried a
    /// source path (FR-008).
    pub(crate) embedded_paths: Option<EmbeddedPathsCoverage>,
    /// Spec 1705 FR-010, spec 1714 FR-018: present only when some file
    /// component was attributed to a package.
    pub(crate) file_package_containment: Option<FilePackageContainment>,
}

/// Spec 1714 FR-018 (was spec 1705's `FilePackageEdges`): file components
/// contained in the packages that attribute them, and those whose
/// attributing packages state different versions (not contained).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct FilePackageContainment {
    pub(crate) added: usize,
    pub(crate) ambiguous: usize,
}

/// Spec 1714 FR-018: each attributed file component's owners, keyed by the
/// file's PURL and source path (a PURL alone can name two copies), for
/// `contain::contain_listed` to apply after pip ownership (research R8, R10).
pub(crate) type FilePackageOwners = BTreeMap<(String, String), Vec<String>>;

/// Spec 1534 FR-007 (contracts/wire.md). One binary counts in exactly one
/// of the outcome buckets after `read` and `with_paths`.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct EmbeddedPathsCoverage {
    pub(crate) read: usize,
    pub(crate) with_paths: usize,
    pub(crate) attributed: usize,
    pub(crate) shared: usize,
    pub(crate) header_only: usize,
    pub(crate) toolchain_only: usize,
    pub(crate) no_versioned_match: usize,
    /// Spec 1705 FR-008: no versioned package, attributed to the TheRock
    /// submodule its compiled sources lie under. Absent at zero.
    pub(crate) submodule: usize,
    /// Spec 1710: how many of `read` were static libraries. Absent at zero.
    pub(crate) static_libraries: usize,
}

/// Spec 1532 FR-007 (data-model.md). Counts after `read` and
/// `owned_by_os_package` are per (directory, resolved location) pair.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct ExportedTargetsCoverage {
    pub(crate) read: usize,
    pub(crate) owned_by_os_package: usize,
    pub(crate) locations: usize,
    pub(crate) attached: usize,
    pub(crate) not_shipped: usize,
    pub(crate) no_package_version: usize,
    pub(crate) unresolved_location: usize,
    /// Spec 1710: locations attached to a versionless package, and those
    /// given none by research R1's two guards. Each absent at zero.
    pub(crate) versionless: usize,
    pub(crate) version_file_present: usize,
    pub(crate) named_by_versioned_record: usize,
}

impl ExportedTargetsCoverage {
    fn wire(&self) -> serde_json::Value {
        let mut v = serde_json::json!({
            "attached": self.attached,
            "locations": self.locations,
            "no-package-version": self.no_package_version,
            "not-shipped": self.not_shipped,
            "owned-by-os-package": self.owned_by_os_package,
            "read": self.read,
            "unresolved-location": self.unresolved_location,
        });
        for (k, n) in [
            ("named-by-versioned-record", self.named_by_versioned_record),
            ("version-file-present", self.version_file_present),
            ("versionless", self.versionless),
        ] {
            if n > 0 {
                v[k] = n.into();
            }
        }
        v
    }
}

impl Coverage {
    /// The wire value: a JSON object with sorted keys, every skip reason
    /// present.
    pub(crate) fn wire(&self) -> String {
        let mut skipped = serde_json::Map::new();
        for r in SkipReason::ALL {
            skipped.insert(r.as_str().to_string(), self.skipped.get(&r).copied().unwrap_or(0).into());
        }
        let kind = |read: usize, emitted: usize| serde_json::json!({"emitted": emitted, "read": read});
        let mut v: BTreeMap<&str, serde_json::Value> = BTreeMap::from([
            ("cmake-version", kind(self.cmake_read, self.cmake_emitted)),
            ("pkg-config", kind(self.pkg_config_read, self.pkg_config_emitted)),
            ("skipped", serde_json::Value::Object(skipped)),
            ("unresolved-requires", self.unresolved_requires.into()),
            ("version-disagreements", self.version_disagreements.into()),
        ]);
        if let Some(t) = &self.exported_targets {
            v.insert("exported-targets", t.wire());
        }
        // Spec 1710: present only when a self-deriving package config was read.
        if let Some(t) = &self.package_config {
            v.insert("package-config", t.wire());
        }
        if let Some(f) = &self.file_package_containment {
            v.insert("file-package-containment", serde_json::json!({ "added": f.added, "ambiguous": f.ambiguous }));
        }
        if let Some(e) = &self.embedded_paths {
            let mut ep = serde_json::json!({
                    "attributed": e.attributed,
                    "header-only": e.header_only,
                    "no-versioned-match": e.no_versioned_match,
                    "read": e.read,
                    "shared": e.shared,
                    "toolchain-only": e.toolchain_only,
                    "with-paths": e.with_paths,
                });
            if e.submodule > 0 {
                ep["submodule"] = e.submodule.into();
            }
            if e.static_libraries > 0 {
                ep["static-libraries"] = e.static_libraries.into();
            }
            v.insert("embedded-paths", ep);
        }
        serde_json::to_string(&v).unwrap_or_default()
    }

    fn skip(&mut self, r: SkipReason) {
        *self.skipped.entry(r).or_default() += 1;
    }
}

/// Spec 1969 (#2005): the identity-corpus library a pkg-config record's
/// `Name:` line names, when it is not the library the record's file name
/// resolves to. LibreSSL ships `openssl.pc` with `Name: LibreSSL`, and both
/// forks ship `libcrypto.pc` and `libssl.pc`, names two libraries list.
///
/// The `Name:` is matched whole, else by its part before the first `-`
/// (`LibreSSL-libcrypto`), ignoring case, and names a library only when
/// exactly one lists it. It decides only when the file name itself names a
/// corpus library: a different one (LibreSSL's `openssl.pc`), or a name two
/// libraries share (`libcrypto`, `libssl`). `None` otherwise:
/// - a `Name:` naming nothing;
/// - a `Name:` naming the file name's own library (`libtls.pc`'s
///   `LibreSSL-libtls`, `sqlite3.pc`'s `SQLite`);
/// - a file name the corpus does not list (libnl's `libnl-genl-3.0.pc`,
///   `Name: libnl-genl`), which would make a sub-library its project, a
///   separate decision (spec 1969, clarification 4).
fn library_by_name_line(
    record: &Record,
    lname: &str,
    catalog: &crate::scan_fs::binary::identity::IdentityCatalog,
) -> Option<String> {
    if record.kind != RecordKind::PkgConfig {
        return None;
    }
    let value = record.module_name.as_deref()?;
    let named = catalog
        .only_library_named_ignoring_case(value)
        .or_else(|| value.split_once('-').and_then(|(head, _)| catalog.only_library_named_ignoring_case(head)))?;
    let differs = catalog.only_library_named_ignoring_case(lname).is_some_and(|stem| stem != named);
    (differs || catalog.shares_name(lname)).then(|| named.to_string())
}

/// `path` relative to `root`, `/`-separated; the path itself when outside.
fn root_relative(path: &Path, root: &Path) -> String {
    let rel = path.strip_prefix(root).unwrap_or(path);
    rel.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/")
}

/// A record that will become an entry.
struct Live {
    record: Record,
    prefix: PathBuf,
    /// The module or package name, lowercased: what `Requires:`, binary and
    /// link-name matching compare against.
    lname: String,
    /// Spec 1969: the entry's name and the purl's: `lname`, or the library
    /// the record's `Name:` line names (`library_by_name_line`).
    identity: String,
    /// Spec 1969, C336: `(root-relative .pc path, Name:)` when `identity`
    /// came from the `Name:` line.
    name_evidence: Option<(String, String)>,
    version: String,
    purl: Purl,
    /// Spec 1714 (FR-004): the `.pc` file's `-l` names, each with one of its
    /// `-L` directories, relative to the scan root. Directories outside the
    /// root are dropped.
    link_names: Vec<(PathBuf, String)>,
}

/// Phase 2's output.
#[derive(Debug, Default)]
pub(crate) struct Resolved {
    /// `.pc` entries first, then CMake, each in path order.
    pub(crate) entries: Vec<PackageDbEntry>,
    /// C225; `None` when phase 1 matched no package metadata file.
    pub(crate) coverage: Option<Coverage>,
    /// Spec 1533: what installed test declarations name.
    pub(crate) tests: TestDeclarations,
    /// Spec 1705 FR-010: each file path a record lists by the file's name, a
    /// link name or an exported target, and the record files (`source_path`)
    /// listing it. Embedded-path attribution (spec 1534) is not included: it
    /// says a binary was built from a package's sources, not that the file
    /// is the package's.
    pub(crate) file_attributions: BTreeMap<String, BTreeSet<String>>,
}

/// Spec 1533 FR-015 (research R5): a record sits in a recognised install
/// location and no OS package owns it. Needs only phase 1 and the claims, so
/// `scan_path` can decide before the binary scan whether #1524's test-input
/// skip applies.
pub(crate) fn has_installed_record(phase1: &Phase1, scan_root: &Path, claims: &OsClaims<'_>) -> bool {
    phase1.records.iter().any(|r| r.prefix.is_some() && !os_owned(r, scan_root, claims))
}

/// Spec 1541 (#1593): the install prefixes of the records
/// [`has_installed_record`] counts, deduplicated. #1524's test-input skip
/// spares the binaries under these and nothing else, so one vendored
/// prefix in a source tree does not turn the skip off for the whole tree.
pub(crate) fn installed_prefixes(phase1: &Phase1, scan_root: &Path, claims: &OsClaims<'_>) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = phase1
        .records
        .iter()
        .filter(|r| !os_owned(r, scan_root, claims))
        .filter_map(|r| r.prefix.clone())
        .collect();
    out.sort();
    out.dedup();
    out
}

/// Spec 1534 (research R5): the lowercased names of the records phase 2
/// will turn into versioned components, minus the embedded-path stoplist.
/// Computed before the binary scan so that each binary keeps only the names
/// its embedded paths match.
pub(crate) fn versioned_names(phase1: &Phase1, scan_root: &Path, claims: &OsClaims<'_>) -> BTreeSet<String> {
    phase1
        .records
        .iter()
        .filter(|r| r.prefix.is_some() && r.version.is_ok() && !os_owned(r, scan_root, claims))
        .map(|r| r.name.to_lowercase())
        .filter(|n| !crate::scan_fs::binary::embedded_paths::STOPLIST.contains(&n.as_str()))
        .collect()
}

/// Phase 2. `binaries` are the binary scan's entries.
/// Spec 2008 (#2156, D2): a skipped file the document says was lost. A file
/// an OS package owns, or one outside every prefix, is skipped on purpose and
/// only counted (C225). A version the file gives in a form that is not read is
/// C341 `form-not-read`, under the library's name. A `malformed` file was not
/// read: C255 `limit-reached` when it is over [`super::MAX_FILE_BYTES`], else
/// `unreadable-entry`.
fn record_skip(record: &Record, why: SkipReason) {
    use crate::scan_fs::catalog::losses;
    use crate::scan_fs::walk_registry::ReaderId;
    match why {
        SkipReason::OwnedByOsPackage | SkipReason::UnrecognisedLocation => {}
        SkipReason::UnresolvedVersion | SkipReason::NoVersion | SkipReason::ComputedVersion => {
            losses::form_not_read(ReaderId::INSTALLED_LIB, &record.name, &record.path);
        }
        SkipReason::Malformed => {
            let over = record
                .resolved
                .as_deref()
                .and_then(|p| std::fs::metadata(p).ok())
                .is_some_and(|m| m.is_file() && m.len() > super::MAX_FILE_BYTES);
            let why = if over { losses::Lost::Limit } else { losses::Lost::Unreadable };
            losses::lost(ReaderId::INSTALLED_LIB, &record.path, why);
        }
    }
}

pub(crate) fn resolve(
    phase1: Phase1,
    scan_root: &Path,
    claims: &OsClaims<'_>,
    binaries: &[PackageDbEntry],
    embedded: &BTreeMap<String, crate::scan_fs::binary::embedded_paths::EmbeddedPathFinding>,
    catalog: &crate::scan_fs::binary::identity::IdentityCatalog,
) -> Resolved {
    let Phase1 { records, targets: targets_files, ctest: ctest_files } = phase1;
    // Spec 1711 (research R6): directories holding a CMake version record of
    // any outcome, for spec 1710's guard. Taken before the records are
    // consumed below.
    let version_dirs: BTreeSet<PathBuf> = records
        .iter()
        .filter(|r| r.kind == RecordKind::CmakeVersion)
        .filter_map(|r| r.path.parent().map(Path::to_path_buf))
        .collect();
    // Spec 1710: a package config that derives no prefix of its own (every
    // generated one) is not read at all, so it changes no count and no
    // presence (C225 stays absent on a tree with nothing else).
    let targets_files: Vec<TargetsFile> = targets_files
        .into_iter()
        .filter(|f| f.role != targets::Role::PackageConfig || f.parsed.as_ref().is_some_and(|p| p.var.is_some()))
        .collect();
    let mut out = Resolved::default();
    resolve_ctest(ctest_files, scan_root, claims, &mut out.tests);
    if records.is_empty() && targets_files.is_empty() {
        return out;
    }
    let mut cov = Coverage::default();
    let mut live: Vec<Live> = Vec::new();
    for record in records {
        match record.kind {
            RecordKind::PkgConfig => cov.pkg_config_read += 1,
            RecordKind::CmakeVersion => cov.cmake_read += 1,
            // Made in this phase, never read from a file (spec 1710).
            RecordKind::CmakeConfig => {}
        }
        let owned = record.prefix.is_some() && os_owned(&record, scan_root, claims);
        let outcome = match (&record.prefix, &record.version) {
            (None, _) => Err(SkipReason::UnrecognisedLocation),
            (Some(_), _) if owned => Err(SkipReason::OwnedByOsPackage),
            (Some(_), Err(r)) => Err(*r),
            (Some(prefix), Ok(v)) => Ok((prefix.clone(), v.clone())),
        };
        let (prefix, version) = match outcome {
            Ok(x) => x,
            Err(r) => {
                tracing::warn!(
                    reader = "installed-lib",
                    path = %record.path.display(),
                    reason = r.as_str(),
                    "installed-library file skipped"
                );
                cov.skip(r);
                record_skip(&record, r);
                continue;
            }
        };
        let lname = record.name.to_lowercase();
        let named = library_by_name_line(&record, &lname, catalog);
        let identity = named.clone().unwrap_or_else(|| lname.clone());
        let name_evidence = named.and(record.module_name.clone()).map(|n| (root_relative(&record.path, scan_root), n));
        let purl_str = format!("pkg:generic/{}@{}", encode_purl_segment(&identity), encode_purl_segment(&version));
        let Ok(purl) = Purl::new(&purl_str) else {
            tracing::warn!(reader = "installed-lib", path = %record.path.display(), purl = %purl_str, "unparseable PURL");
            cov.skip(SkipReason::Malformed);
            continue;
        };
        let link_names = link_dirs(&record.link_names, scan_root);
        live.push(Live { record, prefix, lname, identity, name_evidence, version, purl, link_names });
    }
    live.sort_by(|a, b| (a.record.kind, &a.record.path).cmp(&(b.record.kind, &b.record.path)));

    cov.version_disagreements = count_disagreements(&live);
    let deps = resolve_requires(&live, &mut cov);
    let mut evidence = match_binaries(&live, binaries);
    if !targets_files.is_empty() {
        let has_export_set = targets_files.iter().any(|f| f.role != targets::Role::PackageConfig);
        let attached =
            attach_exported_targets(&live, targets_files, &version_dirs, scan_root, claims, &mut evidence, &mut out.tests);
        // C225's `exported-targets` keeps its pre-1710 presence: only when an
        // exported-targets file was matched.
        if has_export_set {
            cov.exported_targets = Some(attached.exported_targets);
        }
        cov.package_config = attached.package_config;
        // Spec 1710: versionless packages join the live records, so the
        // attribution map and the file-to-package edges reach them as any
        // record's (research R1).
        for v in attached.versionless {
            let purl_str = format!("pkg:generic/{}", encode_purl_segment(&v.name));
            let Ok(purl) = Purl::new(&purl_str) else {
                tracing::warn!(reader = "installed-lib", purl = %purl_str, "unparseable PURL");
                continue;
            };
            if v.test {
                out.tests.package_purls.insert(purl.as_str().to_string());
            }
            live.push(Live {
                record: Record {
                    kind: RecordKind::CmakeConfig,
                    path: v.decl,
                    resolved: v.resolved,
                    name: v.name.clone(),
                    module_name: None,
                    prefix: Some(v.prefix.clone()),
                    version: Err(SkipReason::NoVersion),
                    requires: Vec::new(),
                    requires_private: Vec::new(),
                    link_names: Vec::new(),
                    included_by: None,
                },
                prefix: v.prefix,
                identity: v.name.clone(),
                name_evidence: None,
                lname: v.name,
                version: String::new(),
                purl,
                link_names: Vec::new(),
            });
            evidence.insert(live.len() - 1, v.evidence);
        }
    }
    // Spec 1714 (FR-004, FR-004a): `-l` names, after the record names and
    // exported targets they must not override.
    let links = match_link_names(&live, binaries, scan_root, &mut evidence);
    if links != LinkCoverage::default() {
        tracing::info!(
            reader = "installed-lib",
            attributed = links.attributed,
            several_libraries = links.several_libraries,
            already_attributed = links.already_attributed,
            "pkg-config link names (spec 1714)"
        );
    }
    for (i, paths) in &evidence {
        for p in paths {
            out.file_attributions.entry(p.clone()).or_default().insert(live[*i].record.path.to_string_lossy().into_owned());
        }
    }
    let mut embedded_evidence: BTreeMap<usize, Vec<serde_json::Value>> = BTreeMap::new();
    let embedded_cov = attach_embedded_paths(&live, binaries, embedded, scan_root, &mut evidence, &mut embedded_evidence);
    // FR-008: present only when some binary carried a source path, so a scan
    // whose binaries carry none keeps C225 byte-identical.
    cov.embedded_paths = (embedded_cov.with_paths > 0).then_some(embedded_cov);

    let entries: Vec<PackageDbEntry> = live
        .iter()
        .enumerate()
        .map(|(i, l)| {
            match l.record.kind {
                RecordKind::PkgConfig => cov.pkg_config_emitted += 1,
                RecordKind::CmakeVersion => cov.cmake_emitted += 1,
                // Counted as `exported-targets.versionless` / `package-config.versionless`.
                RecordKind::CmakeConfig => {}
            }
            // Spec 1710: versionless packages, added after requirements
            // were resolved, have none.
            let (depends, private_only) = deps.get(i).cloned().unwrap_or_default();
            let mut e = entry(l, depends, private_only, evidence.get(&i).cloned().unwrap_or_default());
            if let Some(mut list) = embedded_evidence.remove(&i) {
                list.sort_by(|a, b| a["path"].as_str().cmp(&b["path"].as_str()));
                e.extra_annotations.insert(EMBEDDED_PATH_BINARIES.to_string(), serde_json::Value::Array(list));
            }
            e
        })
        .collect();
    tracing::info!(reader = "installed-lib", coverage = %cov.wire(), "installed libraries");
    out.entries = entries;
    out.coverage = Some(cov);
    out
}

/// Spec 1705 FR-010 (#1894), spec 1714 FR-018: the packages that own each
/// file component (`attributions`, from [`resolve`]), when they all state
/// one version. Two packages of one release can export one file (`hip` and
/// `hip-lang` both name `libamdhip64`); packages stating different versions
/// contradict each other, and the file has no owner.
///
/// Spec 1705 gave the file a `dependsOn` edge to each owner. That edge
/// pointed away from the file, so it never made the file reachable, and it
/// stated a dependency that does not exist. The owners now contain the file
/// instead (`contain::contain_listed`), and nothing here changes `entries`.
/// Runs after spec 1645's and 1685's reconciliation, which can rewrite a
/// record's PURL in place, so a package is found by its record file. The
/// counts are `None` when nothing was attributed.
pub(crate) fn file_package_owners(
    entries: &[PackageDbEntry],
    attributions: &BTreeMap<String, BTreeSet<String>>,
) -> (FilePackageOwners, Option<FilePackageContainment>) {
    let mut owners_of = FilePackageOwners::new();
    if attributions.is_empty() {
        return (owners_of, None);
    }
    // (PURL, version, versionless). Spec 1710: a versionless package
    // (`cmake-package-config`) owns a file only when no versioned record does
    // (data-model "File-to-package edge, extended").
    let record_purl: HashMap<&str, (String, String, bool)> = entries
        .iter()
        .filter(|e| e.binary_class.is_none() && e.parent_purl.is_none())
        .filter_map(|e| {
            let m = waybill_common::types::vocab::source_mechanism(&e.extra_annotations)?;
            let versionless = m == RecordKind::CmakeConfig.source_mechanism();
            let record = m == RecordKind::PkgConfig.source_mechanism() || m == RecordKind::CmakeVersion.source_mechanism();
            (record || versionless)
                .then(|| (e.source_path.as_str(), (e.purl.as_str().to_string(), e.version.clone(), versionless)))
        })
        .collect();
    let mut out = FilePackageContainment::default();
    for e in entries {
        if e.parent_purl.is_some() || !e.purl.as_str().contains("?file-sha256=") {
            continue;
        }
        let all: BTreeSet<&(String, String, bool)> = std::iter::once(&e.source_path)
            .chain(&e.extra_source_paths)
            .filter_map(|p| attributions.get(p))
            .flatten()
            .filter_map(|r| record_purl.get(r.as_str()))
            .collect();
        let versioned: BTreeSet<&(String, String, bool)> = all.iter().copied().filter(|(_, _, vl)| !vl).collect();
        let owners = if versioned.is_empty() { all } else { versioned };
        if owners.is_empty() {
            continue;
        }
        // Versioned owners must state one version (spec 1705); versionless
        // owners must be one package (spec 1710).
        let versions: BTreeSet<&str> = owners.iter().map(|(_, v, _)| v.as_str()).collect();
        let versionless_only = owners.iter().all(|(_, _, vl)| *vl);
        if versions.len() > 1 || (versionless_only && owners.len() > 1) {
            out.ambiguous += 1;
            continue;
        }
        let targets: Vec<String> = owners
            .into_iter()
            .map(|(purl, _, _)| purl)
            .filter(|purl| purl.as_str() != e.purl.as_str())
            .cloned()
            .collect();
        if !targets.is_empty() {
            out.added += 1;
            owners_of.insert((e.purl.as_str().to_string(), e.source_path.clone()), targets);
        }
    }
    (owners_of, Some(out))
}

/// Spec 1705 FR-011 (#1820): C259, why a bundled tree beside an installed
/// record of the same name was not joined to it.
pub(crate) const ANN_BUNDLED_CANDIDATE: &str = "waybill:bundled-candidate";

/// Spec 1705: what [`join_bundled`] did.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct BundledOutcome {
    pub(crate) joined: usize,
    pub(crate) candidates: usize,
}

/// Spec 1705 FR-011 (#1820): a bundled tree (spec 1534) beside an installed
/// record of the same name joins it only on evidence beyond the name. The
/// evidence measured to hold is the record listing the container file: the
/// tree is then the package's own source (`flatc` is built from
/// flatbuffers' tree, and flatbuffers' exported target names it), the
/// nested component goes, and the record's C227 lists the container with
/// `"bundled": true`. Otherwise the tree stays versionless and records the
/// candidate and why it was not joined: `container-not-listed`, or
/// `several-records` when same-named records disagree on the version
/// (`measurements/bundled.md`).
pub(crate) fn join_bundled(entries: &mut Vec<PackageDbEntry>, scan_root: &Path) -> BundledOutcome {
    let mut out = BundledOutcome::default();
    let mut records: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for (i, e) in entries.iter().enumerate() {
        let mech = waybill_common::types::vocab::source_mechanism(&e.extra_annotations);
        if e.binary_class.is_none()
            && e.parent_purl.is_none()
            && matches!(mech, Some(m) if m == RecordKind::PkgConfig.source_mechanism() || m == RecordKind::CmakeVersion.source_mechanism())
        {
            records.entry(e.name.as_str()).or_default().push(i);
        }
    }
    let mut join_into: Vec<(usize, usize)> = Vec::new();
    let mut candidate: Vec<(usize, serde_json::Value)> = Vec::new();
    for (i, e) in entries.iter().enumerate() {
        if e.evidence_kind != Some(waybill_common::types::vocab::EvidenceKind::EmbeddedSourcePath) || e.parent_purl.is_none() {
            continue;
        }
        let Some(recs) = records.get(e.name.as_str()) else { continue };
        let purls: BTreeSet<&str> = recs.iter().map(|r| entries[*r].purl.as_str()).collect();
        if purls.len() > 1 {
            candidate.push((i, serde_json::json!({ "candidates": purls, "reason": "several-records" })));
            continue;
        }
        match recs.iter().find(|r| entries[**r].extra_source_paths.contains(&e.source_path)) {
            Some(r) => join_into.push((i, *r)),
            None => candidate.push((i, serde_json::json!({ "candidates": purls, "reason": "container-not-listed" }))),
        }
    }
    for (i, v) in candidate {
        entries[i].extra_annotations.insert(ANN_BUNDLED_CANDIDATE.to_string(), v);
        out.candidates += 1;
    }
    let mut remove: BTreeSet<usize> = BTreeSet::new();
    for (i, r) in join_into {
        let rel = location::relative_to_root(Path::new(&entries[i].source_path), scan_root)
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_else(|| entries[i].source_path.clone());
        let mut list: Vec<serde_json::Value> = entries[r]
            .extra_annotations
            .get(EMBEDDED_PATH_BINARIES)
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();
        let item = serde_json::json!({ "bundled": true, "path": rel });
        if !list.contains(&item) {
            list.push(item);
        }
        list.sort_by(|a, b| a["path"].as_str().cmp(&b["path"].as_str()).then(a.to_string().cmp(&b.to_string())));
        entries[r].extra_annotations.insert(EMBEDDED_PATH_BINARIES.to_string(), serde_json::Value::Array(list));
        remove.insert(i);
        out.joined += 1;
    }
    for i in remove.iter().rev() {
        entries.remove(*i);
    }
    if out.joined + out.candidates > 0 {
        tracing::info!(joined = out.joined, candidates = out.candidates, "bundled trees beside a same-named record (spec 1705)");
    }
    out
}

/// Spec 1534 (#1532, data-model "Attribution"): attach each binary file
/// component whose compiled-source paths name versioned package(s) to those
/// packages' records. A binary already in some record's evidence (#1531 name
/// match, #1563 exported targets) is not examined. `findings` is keyed by the
/// binary's `source_path`.
fn attach_embedded_paths(
    live: &[Live],
    binaries: &[PackageDbEntry],
    findings: &BTreeMap<String, crate::scan_fs::binary::embedded_paths::EmbeddedPathFinding>,
    scan_root: &Path,
    evidence: &mut BTreeMap<usize, Vec<String>>,
    c227: &mut BTreeMap<usize, Vec<serde_json::Value>>,
) -> EmbeddedPathsCoverage {
    let mut cov = EmbeddedPathsCoverage::default();
    if live.is_empty() {
        return cov;
    }
    // The record a name attributes to: the CMake version record first, then a
    // same-name `.pc` (as spec 1532's `package_record`).
    let mut by_name: BTreeMap<&str, usize> = BTreeMap::new();
    for (i, l) in live.iter().enumerate() {
        let slot = by_name.entry(l.lname.as_str()).or_insert(i);
        if l.record.kind == RecordKind::CmakeVersion && live[*slot].record.kind != RecordKind::CmakeVersion {
            *slot = i;
        }
    }
    let attributed: HashSet<String> = evidence.values().flatten().cloned().collect();
    let mut seen: HashSet<&str> = HashSet::new();
    for b in binaries.iter().filter(|b| b.binary_class.is_some()) {
        let sp = b.source_path.as_str();
        if attributed.contains(sp) || !seen.insert(sp) {
            continue;
        }
        cov.read += 1;
        if b.binary_role == Some(BinaryRole::StaticLibrary) {
            cov.static_libraries += 1;
        }
        let Some(f) = findings.get(sp) else { continue };
        if f.has_paths {
            cov.with_paths += 1;
        }
        let matched: Vec<(&str, usize)> =
            f.packages.iter().filter_map(|n| by_name.get(n.as_str()).map(|i| (n.as_str(), *i))).collect();
        let rel = location::relative_to_root(Path::new(sp), scan_root)
            .map(|r| r.to_string_lossy().into_owned())
            .unwrap_or_else(|| sp.to_string());
        match matched.len() {
            0 if f.submodule.is_some() => cov.submodule += 1,
            0 if f.header_only => cov.header_only += 1,
            0 if f.toolchain_only => cov.toolchain_only += 1,
            0 if f.has_paths => cov.no_versioned_match += 1,
            0 => {}
            n => {
                if n == 1 {
                    cov.attributed += 1;
                } else {
                    cov.shared += 1;
                }
                for (name, i) in &matched {
                    evidence.entry(*i).or_default().push(sp.to_string());
                    let mut v = serde_json::json!({ "path": rel });
                    if n > 1 {
                        let others: Vec<&str> = matched.iter().map(|(m, _)| *m).filter(|m| m != name).collect();
                        v["shared-with"] = serde_json::json!(others);
                    }
                    c227.entry(*i).or_default().push(v);
                }
            }
        }
    }
    for v in evidence.values_mut() {
        v.sort();
        v.dedup();
    }
    cov
}

/// Spec 1533 (research R1): each installed CTest file's `add_test` locations,
/// resolved from its own directory inside the root. Not tied to an install
/// location: a declaration counts wherever it is found.
fn resolve_ctest(files: Vec<CtestFile>, scan_root: &Path, claims: &OsClaims<'_>, tests: &mut TestDeclarations) {
    for f in files {
        if path_os_owned(&f.path, f.resolved.as_deref(), scan_root, claims) {
            tests.coverage.owned_by_os_package += 1;
            continue;
        }
        let (Some(parsed), Some(dir_rel)) = (f.parsed, location::relative_to_root(&f.dir, scan_root)) else {
            continue;
        };
        tests.coverage.ctest += 1;
        // Spec 1686: an `include()` whose script is the one recognised
        // discovery shape names its executable; any other is unresolved.
        for words in &parsed.includes {
            match resolve_include(words, &dir_rel, scan_root) {
                Include::Resolved(rel, abs) => {
                    tests.coverage.resolved += 1;
                    declare(tests, scan_root, rel, &abs, TestRule::CtestDiscoveryScript);
                }
                Include::NotShipped => tests.coverage.not_shipped += 1,
                Include::OutsideRoot => tests.coverage.outside_root += 1,
                Include::Unresolved => tests.coverage.unresolved += 1,
            }
        }
        for command in &parsed.tests {
            match ctest::named(command) {
                ctest::Named::Unresolved => tests.coverage.unresolved += 1,
                ctest::Named::Direct(word) => match join_within(&dir_rel, &word) {
                    None => tests.coverage.outside_root += 1,
                    Some(rel) => match shipped(scan_root, &rel) {
                        Some(abs) => {
                            tests.coverage.resolved += 1;
                            declare(tests, scan_root, rel, &abs, TestRule::CtestDeclaration);
                        }
                        None => tests.coverage.not_shipped += 1,
                    },
                },
                ctest::Named::Interpreter(words) => {
                    let mut any = false;
                    for word in words {
                        let Some(rel) = join_within(&dir_rel, &word) else { continue };
                        if let Some(abs) = shipped(scan_root, &rel) {
                            declare(tests, scan_root, rel, &abs, TestRule::CtestDeclaration);
                            any = true;
                        }
                    }
                    if any {
                        tests.coverage.resolved += 1;
                    } else {
                        tests.coverage.unresolved += 1;
                    }
                }
            }
        }
    }
}

/// Spec 1686: what one `include()` in an installed CTest file names.
enum Include {
    /// The executable a recognised script names: root-relative and resolved.
    Resolved(PathBuf, PathBuf),
    NotShipped,
    OutsideRoot,
    Unresolved,
}

/// Spec 1686 (research R4): resolve an `include()` the way CMake's
/// `file(REAL_PATH)` would inside the root.
/// - The argument must be one plain relative word.
/// - The script is resolved with `resolve_in_root`. A script that is not a
///   regular file, or not the recognised shape (`discovery::recognise`), is
///   unresolved.
/// - The executable is `<real script dir>/../<name>`, through `shipped()`
///   as an `add_test` location is.
///
/// `..` climbing above the root lexically is `OutsideRoot`. A path that
/// cannot be resolved inside the root (missing, or a link that escapes it)
/// is `NotShipped` for the executable, as for `add_test`.
fn resolve_include(words: &[String], dir_rel: &Path, scan_root: &Path) -> Include {
    let [word] = words else { return Include::Unresolved };
    if word.is_empty() || word.contains('$') || word.starts_with('/') {
        return Include::Unresolved;
    }
    let Some(script_rel) = join_within(dir_rel, word) else {
        return Include::OutsideRoot;
    };
    let Some(script) = location::resolve_in_root(scan_root, &script_rel).filter(|p| p.is_file()) else {
        return Include::Unresolved;
    };
    let Some(name) = std::fs::read_to_string(&script).ok().and_then(|t| super::discovery::recognise(&t)) else {
        return Include::Unresolved;
    };
    let Some(dir_real) = script.parent().and_then(|d| d.strip_prefix(scan_root).ok()) else {
        return Include::Unresolved;
    };
    let Some(exe_dir_rel) = join_within(dir_real, "..") else {
        return Include::OutsideRoot;
    };
    let Some(exe_dir) = location::resolve_in_root(scan_root, &exe_dir_rel) else {
        return Include::NotShipped;
    };
    let Ok(exe_dir_real) = exe_dir.strip_prefix(scan_root) else {
        return Include::NotShipped;
    };
    let rel = exe_dir_real.join(&name);
    match shipped(scan_root, &rel) {
        Some(abs) => Include::Resolved(rel, abs),
        None => Include::NotShipped,
    }
}

/// The regular file `rel` names inside the root, resolved.
fn shipped(scan_root: &Path, rel: &Path) -> Option<PathBuf> {
    location::resolve_in_root(scan_root, rel).filter(|p| p.is_file())
}

/// Declare both spellings of a file: as named, and resolved. The binary
/// scan reports a file under its resolved root-relative spelling (spec 1532
/// M7), and a file-tier path may be either.
fn declare(tests: &mut TestDeclarations, scan_root: &Path, rel: PathBuf, abs: &Path, rule: TestRule) {
    if let Ok(r) = abs.strip_prefix(scan_root) {
        tests.declare(r.to_path_buf(), rule);
    }
    tests.declare(rel, rule);
}

/// `rest` joined onto the root-relative `dir_rel`, lexically. `None` when
/// `..` climbs above the root or `rest` is not relative.
fn join_within(dir_rel: &Path, rest: &str) -> Option<PathBuf> {
    let mut parts: Vec<std::ffi::OsString> = dir_rel.components().map(|c| c.as_os_str().to_os_string()).collect();
    for c in Path::new(rest).components() {
        match c {
            std::path::Component::Normal(s) => parts.push(s.to_os_string()),
            std::path::Component::ParentDir => {
                parts.pop()?;
            }
            std::path::Component::CurDir => {}
            _ => return None,
        }
    }
    Some(parts.iter().collect())
}

/// FR-015: listed by dpkg/apk/alpm/opkg/rpm, or inside a Homebrew keg.
fn os_owned(record: &Record, scan_root: &Path, claims: &OsClaims<'_>) -> bool {
    path_os_owned(&record.path, record.resolved.as_deref(), scan_root, claims)
}

fn path_os_owned(path: &Path, resolved: Option<&Path>, scan_root: &Path, claims: &OsClaims<'_>) -> bool {
    let claimed = |p: &Path| {
        crate::scan_fs::binary::is_path_claimed(
            p,
            claims.paths,
            #[cfg(unix)]
            claims.inodes,
        )
    };
    if claimed(path) || resolved.is_some_and(claimed) {
        return true;
    }
    resolved.is_some_and(|r| in_homebrew_keg(r, scan_root))
}

/// Spec 1710 (research R1): a package that names shipped files but states no
/// version, made as a versionless component its files depend on.
pub(crate) struct Versionless {
    /// The directory's name, lowercased.
    name: String,
    /// The first declaring file, as the walker saw it, and resolved.
    decl: PathBuf,
    resolved: Option<PathBuf>,
    prefix: PathBuf,
    /// Shipped files it names, root-relative-resolved, sorted.
    evidence: Vec<String>,
    /// Each named location, and whether a package config (not an export
    /// set) named it, for counting once the package is known to be made.
    named: Vec<(String, bool)>,
    /// Named as a test package (spec 1533 FR-004).
    test: bool,
}

/// Spec 1710 (research R1): why a directory with no record gets a
/// versionless package, or does not.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NoRecord {
    Versionless,
    /// A CMake version record came from its directory but gave no usable
    /// version (`computed-version`, an empty one): a version file is there.
    /// Spec 1711 narrowed this from any file named `*version.cmake`.
    VersionFilePresent,
    /// A versioned record of the same name exists elsewhere in the scan.
    NamedByVersionedRecord,
}

/// What [`attach_exported_targets`] found: exported-targets files, spec 1710's
/// self-deriving package configs (present only when one was read), and the
/// versionless packages made.
pub(crate) struct Attached {
    pub(crate) exported_targets: ExportedTargetsCoverage,
    pub(crate) package_config: Option<ExportedTargetsCoverage>,
    pub(crate) versionless: Vec<Versionless>,
}

/// Spec 1532 phase 2 (data-model.md "Resolution"): resolve each export
/// set's locations, find its package's live record, and add each shipped
/// file to that record's evidence. Spec 1710: a directory's self-deriving
/// package configs are a set of their own, read the same way; a directory
/// with no record gets a versionless package (research R1).
fn attach_exported_targets(
    live: &[Live],
    files: Vec<TargetsFile>,
    version_dirs: &BTreeSet<PathBuf>,
    scan_root: &Path,
    claims: &OsClaims<'_>,
    evidence: &mut BTreeMap<usize, Vec<String>>,
    tests: &mut TestDeclarations,
) -> Attached {
    let mut cov = ExportedTargetsCoverage::default();
    let mut pcov: Option<ExportedTargetsCoverage> = None;
    // One set per (directory, export set or package config), OS-owned files
    // skipped. A package config that derives no prefix is not read at all,
    // so a generated config leaves every count as it was.
    let mut by_dir: BTreeMap<(PathBuf, bool), Vec<TargetsFile>> = BTreeMap::new();
    for f in files {
        if f.prefix.is_none() {
            continue;
        }
        let config = f.role == targets::Role::PackageConfig;
        if config && f.parsed.as_ref().and_then(|p| p.var.as_ref()).is_none() {
            continue;
        }
        let c = if config { pcov.get_or_insert_with(Default::default) } else { &mut cov };
        if path_os_owned(&f.path, f.resolved.as_deref(), scan_root, claims) {
            c.owned_by_os_package += 1;
            if f.test_package {
                tests.coverage.owned_by_os_package += 1;
            }
            continue;
        }
        c.read += 1;
        if f.test_package {
            tests.coverage.exported_targets += 1;
        }
        by_dir.entry((f.dir.clone(), config)).or_default().push(f);
    }
    let mut versionless: BTreeMap<String, Versionless> = BTreeMap::new();
    for ((dir, config), set) in by_dir {
        let c = if config { pcov.get_or_insert_with(Default::default) } else { &mut cov };
        // An export set's per-configuration files use the main file's
        // derived variable; a package config uses its own.
        let main = set
            .iter()
            .find(|f| f.role == targets::Role::Main)
            .and_then(|f| f.parsed.as_ref())
            .and_then(|p| Some((p.var.clone()?, p.raise?)));
        let prefix = set.iter().find_map(|f| f.prefix.clone());
        let component = package_record(live, &dir, prefix.as_deref());
        let name = dir.file_name().and_then(|n| n.to_str()).unwrap_or("").to_lowercase();
        let no_record = if version_dirs.contains(&dir) {
            NoRecord::VersionFilePresent
        } else if live.iter().any(|l| l.lname == name && l.record.kind != RecordKind::CmakeConfig) {
            NoRecord::NamedByVersionedRecord
        } else {
            NoRecord::Versionless
        };
        // Spec 1533 FR-004: a test package's export set declares its files,
        // and its own component, test payload.
        let test_set = set.iter().any(|f| f.test_package);
        if let (true, Some(idx)) = (test_set, component) {
            tests.package_purls.insert(live[idx].purl.as_str().to_string());
        }
        let mut locations: BTreeSet<(&str, Option<(&str, usize)>)> = BTreeSet::new();
        for f in &set {
            let Some(p) = f.parsed.as_ref() else { continue };
            let base = match f.role {
                targets::Role::Config(_) => main.as_ref().map(|(v, n)| (v.as_str(), *n)),
                targets::Role::Main | targets::Role::PackageConfig => p.var.as_deref().zip(p.raise),
            };
            for loc in &p.locations {
                locations.insert((loc.as_str(), base));
            }
        }
        let mut found: Vec<String> = Vec::new();
        for (loc, base) in locations {
            c.locations += 1;
            let rel = match (base, location::relative_to_root(&dir, scan_root)) {
                (Some((var, n)), Some(dir_rel)) => import_location(&dir_rel, var, n, loc),
                _ => None,
            };
            let Some(rel) = rel else {
                c.unresolved_location += 1;
                if test_set {
                    tests.coverage.unresolved += 1;
                }
                continue;
            };
            let Some(resolved) = shipped(scan_root, &rel) else {
                c.not_shipped += 1;
                if test_set {
                    tests.coverage.not_shipped += 1;
                }
                continue;
            };
            if test_set {
                tests.coverage.resolved += 1;
                declare(tests, scan_root, rel.clone(), &resolved, TestRule::ExportedTargetsTestPackage);
            }
            // The binary scan reports a file under this same root-relative
            // spelling, so the evidence-hash cache it seeds is hit
            // (`an_attributed_binary_keeps_the_binary_components_spelling`).
            let path = resolved.to_string_lossy().into_owned();
            match (component, no_record) {
                (Some(idx), _) => {
                    evidence.entry(idx).or_default().push(path);
                    c.attached += 1;
                }
                // Counted below, once it is known whether the package is made.
                (None, NoRecord::Versionless) => found.push(path),
                (None, NoRecord::VersionFilePresent) => {
                    c.no_package_version += 1;
                    c.version_file_present += 1;
                }
                (None, NoRecord::NamedByVersionedRecord) => {
                    c.no_package_version += 1;
                    c.named_by_versioned_record += 1;
                }
            }
        }
        if found.is_empty() {
            continue;
        }
        let Some(prefix) = prefix else { continue };
        let first = &set[0];
        let v = versionless.entry(name.clone()).or_insert_with(|| Versionless {
            name,
            decl: first.path.clone(),
            resolved: first.resolved.clone(),
            prefix,
            evidence: Vec::new(),
            named: Vec::new(),
            test: false,
        });
        v.named.extend(found.iter().map(|p| (p.clone(), config)));
        v.evidence.extend(found);
        v.test |= test_set;
    }
    for v in evidence.values_mut() {
        v.sort();
        v.dedup();
    }
    // A versionless package exists only to own files: one whose every file a
    // versioned record already names would own nothing (data-model), and is
    // not made.
    let versioned: BTreeSet<&String> = evidence.values().flatten().collect();
    let mut versionless: Vec<Versionless> = versionless.into_values().collect();
    for v in &mut versionless {
        v.evidence.retain(|p| !versioned.contains(p));
        v.evidence.sort();
        v.evidence.dedup();
        let made = !v.evidence.is_empty();
        for (p, config) in &v.named {
            let c = if *config { pcov.get_or_insert_with(Default::default) } else { &mut cov };
            if made && !versioned.contains(p) {
                c.versionless += 1;
            } else {
                // Owned by a versioned record instead: as before spec 1710.
                c.no_package_version += 1;
            }
        }
    }
    versionless.retain(|v| !v.evidence.is_empty());
    Attached { exported_targets: cov, package_config: pcov, versionless }
}

/// FR-004: the live record a targets directory belongs to. First the CMake
/// version record in the same directory, then a same-prefix record whose
/// name is the directory's lowercased name.
fn package_record(live: &[Live], dir: &Path, prefix: Option<&Path>) -> Option<usize> {
    if let Some(i) = live
        .iter()
        .position(|l| l.record.kind == RecordKind::CmakeVersion && l.record.path.parent() == Some(dir))
    {
        return Some(i);
    }
    let name = dir.file_name()?.to_str()?.to_lowercase();
    let prefix = prefix?;
    live.iter().position(|l| l.prefix == prefix && l.lname == name)
}

/// FR-003: `${_IMPORT_PREFIX}/<rest>` with `_IMPORT_PREFIX` = `dir_rel` raised
/// `raise` times, as a root-relative path. `None` for any other variable,
/// for raising above the root, or for `..` that climbs above the root.
fn import_location(dir_rel: &Path, var: &str, raise: usize, loc: &str) -> Option<PathBuf> {
    let rest = loc.strip_prefix(&format!("${{{var}}}/"))?;
    if rest.contains("${") || rest.contains("$<") {
        return None;
    }
    let mut parts: Vec<std::ffi::OsString> = dir_rel.components().map(|c| c.as_os_str().to_os_string()).collect();
    for _ in 0..raise {
        parts.pop()?;
    }
    for c in Path::new(rest).components() {
        match c {
            std::path::Component::Normal(s) => parts.push(s.to_os_string()),
            std::path::Component::ParentDir => {
                parts.pop()?;
            }
            std::path::Component::CurDir => {}
            _ => return None,
        }
    }
    Some(parts.iter().collect())
}

/// `<root>/<brew-prefix>/Cellar/<name>/<version>/…` with that version
/// directory holding `INSTALL_RECEIPT.json` (research R3). `resolved` is
/// already root-relative-resolved, so this reads nothing outside the root.
fn in_homebrew_keg(resolved: &Path, scan_root: &Path) -> bool {
    let Some(rel) = location::relative_to_root(resolved, scan_root) else {
        return false;
    };
    crate::scan_fs::package_db::brew::HOMEBREW_PREFIXES.iter().any(|bp| {
        let cellar = Path::new(bp).join("Cellar");
        let Ok(in_cellar) = rel.strip_prefix(&cellar) else {
            return false;
        };
        let mut it = in_cellar.components();
        match (it.next(), it.next()) {
            (Some(name), Some(version)) => scan_root
                .join(&cellar)
                .join(name.as_os_str())
                .join(version.as_os_str())
                .join("INSTALL_RECEIPT.json")
                .is_file(),
            _ => false,
        }
    })
}

/// The `.pc` and CMake versions stated for one name in one prefix.
type VersionsByKind<'a> = (BTreeSet<&'a str>, BTreeSet<&'a str>);

/// Names whose `.pc` and CMake versions differ within one prefix.
fn count_disagreements(live: &[Live]) -> usize {
    let mut by_key: BTreeMap<(&Path, &str), VersionsByKind<'_>> = BTreeMap::new();
    for l in live {
        let e = by_key.entry((l.prefix.as_path(), l.lname.as_str())).or_default();
        match l.record.kind {
            RecordKind::PkgConfig => e.0.insert(l.version.as_str()),
            RecordKind::CmakeVersion => e.1.insert(l.version.as_str()),
            // A versionless package states no version to disagree with.
            RecordKind::CmakeConfig => false,
        };
    }
    by_key.values().filter(|(pc, cm)| !pc.is_empty() && !cm.is_empty() && pc != cm).count()
}

/// Per live record: (sorted exact `depends` PURLs, sorted private-only
/// PURLs). Only `.pc` records have requirements, and only `.pc` modules can
/// be their targets: `Requires` names pkg-config modules (data-model.md).
fn resolve_requires(live: &[Live], cov: &mut Coverage) -> Vec<(Vec<String>, Vec<String>)> {
    let modules: Vec<&Live> = live.iter().filter(|l| l.record.kind == RecordKind::PkgConfig).collect();
    let lookup = |name: &str, prefix: &Path| -> Option<String> {
        let lname = name.to_lowercase();
        let unique = |cands: BTreeSet<&str>| (cands.len() == 1).then(|| cands.into_iter().next().map(str::to_string)).flatten();
        let same_prefix: BTreeSet<&str> = modules
            .iter()
            .filter(|m| m.lname == lname && m.prefix == prefix)
            .map(|m| m.purl.as_str())
            .collect();
        if !same_prefix.is_empty() {
            return unique(same_prefix);
        }
        unique(modules.iter().filter(|m| m.lname == lname).map(|m| m.purl.as_str()).collect())
    };
    live.iter()
        .map(|l| {
            let mut public: BTreeSet<String> = BTreeSet::new();
            let mut private: BTreeSet<String> = BTreeSet::new();
            for (names, set) in [(&l.record.requires, &mut public), (&l.record.requires_private, &mut private)] {
                for name in names {
                    match lookup(name, &l.prefix) {
                        Some(p) if p != l.purl.as_str() => {
                            set.insert(p);
                        }
                        Some(_) => {}
                        None => {
                            tracing::warn!(
                                reader = "installed-lib",
                                path = %l.record.path.display(),
                                module = %name,
                                "Requires names no single module in the scan"
                            );
                            cov.unresolved_requires += 1;
                        }
                    }
                }
            }
            let private_only: Vec<String> = private.difference(&public).cloned().collect();
            let depends: Vec<String> = public.union(&private).cloned().collect();
            (depends, private_only)
        })
        .collect()
}

/// Whether `file_name` is a shared-library file of module `lname`
/// (research R9): `lib<m>.so`, `lib<m>.so.<N…>`, `lib<m>.dylib`,
/// `lib<m>.<N…>.dylib`; `<m>` already beginning with `lib` is not doubled.
pub(crate) fn names_library(file_name: &str, lname: &str) -> bool {
    let f = file_name.to_lowercase();
    let base = if lname.starts_with("lib") { lname.to_string() } else { format!("lib{lname}") };
    let numeric = |s: &str| !s.is_empty() && s.split('.').all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()));
    if f == format!("{base}.so") || f == format!("{base}.dylib") {
        return true;
    }
    if let Some(v) = f.strip_prefix(&format!("{base}.so.")) {
        return numeric(v);
    }
    if let Some(mid) = f.strip_prefix(&format!("{base}.")).and_then(|r| r.strip_suffix(".dylib")) {
        return numeric(mid);
    }
    false
}

/// Live-record index → matched shared-library paths, sorted. A binary is
/// considered against the records of the deepest prefix holding it, and is
/// listed only when exactly one library name matches it (FR-010).
///
/// Spec 1681 (#1805): a shared-library file component carries the links that
/// lead to it in `extra_source_paths`. Each of those names is tried too,
/// after the file's own: a renamed bundled library
/// (`librocm_sysdeps_drm.so.2`) is named only by its development link
/// (`libdrm.so`). A match records the file's path, which spec 1645's
/// `library_identity` compares, and the link path that matched.
fn match_binaries(live: &[Live], binaries: &[PackageDbEntry]) -> BTreeMap<usize, Vec<String>> {
    let mut out: BTreeMap<usize, Vec<String>> = BTreeMap::new();
    for b in binaries {
        if b.binary_role != Some(BinaryRole::SharedLibrary) {
            continue;
        }
        for candidate in std::iter::once(&b.source_path).chain(&b.extra_source_paths) {
            let Some(matched) = match_one(live, Path::new(candidate)) else { continue };
            for i in matched {
                let paths = out.entry(i).or_default();
                paths.push(b.source_path.clone());
                if candidate != &b.source_path {
                    paths.push(candidate.clone());
                }
            }
            break;
        }
    }
    for v in out.values_mut() {
        v.sort();
        v.dedup();
    }
    out
}

/// What [`match_link_names`] did, for its INFO line.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
struct LinkCoverage {
    /// Files attributed by a `-l` name.
    attributed: usize,
    /// `Libs:` lines naming more than one library with a file in the tree,
    /// which attribute nothing (FR-004a).
    several_libraries: usize,
    /// Files a `-l` name matched that a record already attributes by its
    /// name or an exported target, left with that record (FR-004a).
    already_attributed: usize,
}

/// `path` with `.` and `..` removed lexically, as pkg-config's `-L` value
/// is a string, not a file the reader opens.
fn lexical(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in path.components() {
        match c {
            std::path::Component::ParentDir => {
                if !out.pop() {
                    out.push("..");
                }
            }
            std::path::Component::CurDir => {}
            other => out.push(other.as_os_str()),
        }
    }
    out
}

/// A record's link names as (root-relative directory, name), one pair per
/// `-L` directory. A directory outside the scan root is dropped.
fn link_dirs(names: &[super::pkgconfig::LinkName], scan_root: &Path) -> Vec<(PathBuf, String)> {
    let mut out = Vec::new();
    for l in names {
        for d in &l.dirs {
            if let Some(rel) = location::relative_to_root(&lexical(d), scan_root) {
                if !rel.components().any(|c| c == std::path::Component::ParentDir) {
                    out.push((rel, l.name.clone()));
                }
            }
        }
    }
    out
}

/// `lib<name>.so`, `lib<name>.so.<digits>(.<digits>)*` or `lib<name>.a`.
fn names_link_file(file_name: &str, name: &str) -> bool {
    let Some(rest) = file_name.strip_prefix("lib").and_then(|r| r.strip_prefix(name)) else {
        return false;
    };
    if rest == ".a" || rest == ".so" {
        return true;
    }
    rest.strip_prefix(".so.")
        .is_some_and(|v| v.split('.').all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit())))
}

/// Spec 1714 (FR-004, FR-004a, FR-006): the files each pkg-config record's
/// `Libs:` `-l` names, found in the `-L` directories before them, whatever
/// the file's binary role (the record names the file itself). A record
/// attributes only when exactly one of its names has a file in the tree, and
/// never a file a record already attributes (`evidence`, by name or exported
/// target).
fn match_link_names(
    live: &[Live],
    binaries: &[PackageDbEntry],
    scan_root: &Path,
    evidence: &mut BTreeMap<usize, Vec<String>>,
) -> LinkCoverage {
    let mut cov = LinkCoverage::default();
    if live.iter().all(|l| l.link_names.is_empty()) {
        return cov;
    }
    // Root-relative directory -> (file name, binary source path, candidate).
    let mut by_dir: BTreeMap<PathBuf, Vec<(String, &str, &str)>> = BTreeMap::new();
    for b in binaries.iter().filter(|b| b.binary_class.is_some()) {
        for candidate in std::iter::once(&b.source_path).chain(&b.extra_source_paths) {
            let Some(rel) = location::relative_to_root(&lexical(Path::new(candidate)), scan_root) else { continue };
            let (Some(dir), Some(file)) = (rel.parent(), rel.file_name().and_then(|f| f.to_str())) else { continue };
            by_dir.entry(dir.to_path_buf()).or_default().push((file.to_string(), &b.source_path, candidate));
        }
    }
    let already: BTreeSet<String> = evidence.values().flatten().cloned().collect();
    for (i, l) in live.iter().enumerate() {
        if l.link_names.is_empty() {
            continue;
        }
        let mut per_name: BTreeMap<&str, BTreeSet<(&str, &str)>> = BTreeMap::new();
        for (dir, name) in &l.link_names {
            for (file, source, candidate) in by_dir.get(dir).into_iter().flatten() {
                if names_link_file(file, name) {
                    per_name.entry(name.as_str()).or_default().insert((source, candidate));
                }
            }
        }
        if per_name.len() > 1 {
            cov.several_libraries += 1;
            continue;
        }
        let Some((_, files)) = per_name.into_iter().next() else { continue };
        let mut added = false;
        for (source, candidate) in files {
            if already.contains(source) {
                cov.already_attributed += 1;
                continue;
            }
            let paths = evidence.entry(i).or_default();
            paths.push(source.to_string());
            if candidate != source {
                paths.push(candidate.to_string());
            }
            added = true;
            cov.attributed += 1;
        }
        if added {
            if let Some(v) = evidence.get_mut(&i) {
                v.sort();
                v.dedup();
            }
        }
    }
    cov
}

/// Spec 1681: the live records `path`'s file name names, within the deepest
/// prefix holding `path`, when exactly one library name matches (FR-010).
fn match_one(live: &[Live], path: &Path) -> Option<Vec<usize>> {
    let file_name = path.file_name().and_then(|s| s.to_str())?;
    let deepest = live
        .iter()
        .filter(|l| path.starts_with(&l.prefix))
        .map(|l| l.prefix.components().count())
        .max()?;
    let in_prefix: Vec<(usize, &Live)> = live
        .iter()
        .enumerate()
        .filter(|(_, l)| path.starts_with(&l.prefix) && l.prefix.components().count() == deepest)
        .collect();
    let names: BTreeSet<&str> = in_prefix
        .iter()
        .filter(|(_, l)| names_library(file_name, &l.lname))
        .map(|(_, l)| l.lname.as_str())
        .collect();
    if names.len() != 1 {
        return None;
    }
    Some(in_prefix.iter().filter(|(_, l)| names.contains(l.lname.as_str())).map(|(i, _)| *i).collect())
}

fn entry(l: &Live, depends: Vec<String>, private_only: Vec<String>, binaries: Vec<String>) -> PackageDbEntry {
    let mut extra_annotations: BTreeMap<String, serde_json::Value> = BTreeMap::new();
    waybill_common::types::vocab::set_source_mechanism(&mut extra_annotations, l.record.kind.source_mechanism());
    if !private_only.is_empty() {
        extra_annotations.insert(
            PRIVATE_REQUIRES.to_string(),
            serde_json::Value::Array(private_only.into_iter().map(serde_json::Value::String).collect()),
        );
    }
    // Spec 1710: a versionless package says why it has no version (C197).
    if l.record.kind == RecordKind::CmakeConfig {
        extra_annotations.insert(
            crate::scan_fs::package_db::pants_resolve::VERSION_ABSENCE_KEY.to_string(),
            serde_json::json!(NOT_DECLARED),
        );
    }
    if let Some(config) = &l.record.included_by {
        let rel = config.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/");
        extra_annotations.insert(CMAKE_VERSION_INCLUDED_BY.to_string(), serde_json::json!(rel));
    }
    if l.record.kind == RecordKind::CmakeVersion && l.record.name != l.lname {
        extra_annotations.insert(CMAKE_DECLARED_NAME.to_string(), serde_json::json!(l.record.name));
    }
    if let Some((file, name)) = &l.name_evidence {
        extra_annotations.insert(PKG_CONFIG_NAME_KEY.to_string(), serde_json::json!([{ "file": file, "name": name }]));
    }
    PackageDbEntry {
        extra_source_paths: binaries,
        depends_ecosystem: None,
        build_inclusion: None,
        purl: l.purl.clone(),
        name: l.identity.clone(),
        version: l.version.clone(),
        arch: None,
        source_path: l.record.path.to_string_lossy().into_owned(),
        depends,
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
        sbom_tier: Some(waybill_common::types::vocab::SbomTier::Deployed),
        shade_relocation: None,
        extra_annotations,
        binary_role: None,
    }
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;

    fn rec(kind: RecordKind, path: &str, name: &str, prefix: &str, version: &str, req: &[&str], private: &[&str]) -> Record {
        Record {
            kind,
            path: PathBuf::from(path),
            resolved: Some(PathBuf::from(path)),
            name: name.into(),
            module_name: None,
            prefix: Some(PathBuf::from(prefix)),
            version: Ok(version.into()),
            requires: req.iter().map(|s| s.to_string()).collect(),
            requires_private: private.iter().map(|s| s.to_string()).collect(),
            link_names: Vec::new(),
            included_by: None,
        }
    }

    fn pc(path: &str, name: &str, prefix: &str, version: &str, req: &[&str], private: &[&str]) -> Record {
        rec(RecordKind::PkgConfig, path, name, prefix, version, req, private)
    }

    fn run(records: Vec<Record>, binaries: &[PackageDbEntry]) -> (Vec<PackageDbEntry>, Coverage) {
        let paths = HashSet::new();
        #[cfg(unix)]
        let inodes = HashSet::new();
        let claims = OsClaims {
            paths: &paths,
            #[cfg(unix)]
            inodes: &inodes,
        };
        let r = resolve(Phase1 { records, ..Phase1::default() }, Path::new("/nonexistent-root"), &claims, binaries, &BTreeMap::new(), crate::scan_fs::binary::identity::embedded());
        (r.entries, r.coverage.unwrap())
    }

    fn deps_of<'a>(entries: &'a [PackageDbEntry], purl: &str) -> &'a [String] {
        &entries.iter().find(|e| e.purl.as_str() == purl).unwrap().depends
    }

    // T022: resolution.
    #[test]
    fn same_prefix_wins() {
        let (e, cov) = run(
            vec![
                pc("/r/a/lib/pkgconfig/x.pc", "x", "/r/a", "1", &["c"], &[]),
                pc("/r/a/lib/pkgconfig/c.pc", "c", "/r/a", "2", &[], &[]),
                pc("/r/b/lib/pkgconfig/c.pc", "c", "/r/b", "3", &[], &[]),
            ],
            &[],
        );
        assert_eq!(deps_of(&e, "pkg:generic/x@1"), ["pkg:generic/c@2"]);
        assert_eq!(cov.unresolved_requires, 0);
    }

    #[test]
    fn a_name_unique_across_the_scan_resolves() {
        let (e, _) = run(
            vec![
                pc("/r/a/lib/pkgconfig/x.pc", "x", "/r/a", "1", &["c"], &[]),
                pc("/r/b/lib/pkgconfig/c.pc", "c", "/r/b", "3", &[], &[]),
            ],
            &[],
        );
        assert_eq!(deps_of(&e, "pkg:generic/x@1"), ["pkg:generic/c@3"]);
    }

    #[test]
    fn two_candidates_elsewhere_are_unresolved() {
        let (e, cov) = run(
            vec![
                pc("/r/a/lib/pkgconfig/x.pc", "x", "/r/a", "1", &["c"], &[]),
                pc("/r/b/lib/pkgconfig/c.pc", "c", "/r/b", "2", &[], &[]),
                pc("/r/d/lib/pkgconfig/c.pc", "c", "/r/d", "3", &[], &[]),
            ],
            &[],
        );
        assert!(deps_of(&e, "pkg:generic/x@1").is_empty());
        assert_eq!(cov.unresolved_requires, 1);
    }

    #[test]
    fn a_missing_name_is_unresolved_and_counted() {
        let (e, cov) = run(vec![pc("/r/a/lib/pkgconfig/x.pc", "x", "/r/a", "1", &["gone"], &["gone2"])], &[]);
        assert!(deps_of(&e, "pkg:generic/x@1").is_empty());
        assert_eq!(cov.unresolved_requires, 2);
    }

    #[test]
    fn a_module_in_both_lists_is_one_edge_and_not_private() {
        let (e, _) = run(
            vec![
                pc("/r/a/lib/pkgconfig/x.pc", "x", "/r/a", "1", &["c"], &["c", "d"]),
                pc("/r/a/lib/pkgconfig/c.pc", "c", "/r/a", "2", &[], &[]),
                pc("/r/a/lib/pkgconfig/d.pc", "d", "/r/a", "3", &[], &[]),
            ],
            &[],
        );
        let x = e.iter().find(|e| e.purl.as_str() == "pkg:generic/x@1").unwrap();
        assert_eq!(x.depends, ["pkg:generic/c@2", "pkg:generic/d@3"]);
        assert_eq!(x.extra_annotations[PRIVATE_REQUIRES], serde_json::json!(["pkg:generic/d@3"]));
    }

    #[test]
    fn a_cmake_record_is_not_a_requires_target() {
        let (e, cov) = run(
            vec![
                pc("/r/a/lib/pkgconfig/x.pc", "x", "/r/a", "1", &["c"], &[]),
                rec(RecordKind::CmakeVersion, "/r/a/lib/cmake/c/c-config-version.cmake", "c", "/r/a", "2", &[], &[]),
            ],
            &[],
        );
        assert!(deps_of(&e, "pkg:generic/x@1").is_empty());
        assert_eq!(cov.unresolved_requires, 1);
    }

    #[test]
    fn version_disagreements_are_counted() {
        let (_, cov) = run(
            vec![
                pc("/r/a/lib/pkgconfig/c.pc", "c", "/r/a", "2", &[], &[]),
                rec(RecordKind::CmakeVersion, "/r/a/lib/cmake/C/CConfigVersion.cmake", "C", "/r/a", "2.1", &[], &[]),
                pc("/r/a/lib/pkgconfig/d.pc", "d", "/r/a", "3", &[], &[]),
                rec(RecordKind::CmakeVersion, "/r/a/lib/cmake/d/d-config-version.cmake", "d", "/r/a", "3", &[], &[]),
            ],
            &[],
        );
        assert_eq!(cov.version_disagreements, 1, "C (case-folded) disagrees; d agrees");
    }

    #[test]
    fn entries_are_pc_first_and_carry_mechanism_tier_and_declared_case() {
        let (e, cov) = run(
            vec![
                rec(RecordKind::CmakeVersion, "/r/a/lib/cmake/Foo/FooConfigVersion.cmake", "Foo", "/r/a", "4.5.6", &[], &[]),
                pc("/r/a/lib/pkgconfig/z.pc", "z", "/r/a", "1", &[], &[]),
            ],
            &[],
        );
        assert_eq!(e[0].purl.as_str(), "pkg:generic/z@1");
        assert_eq!(e[1].purl.as_str(), "pkg:generic/foo@4.5.6");
        assert_eq!(e[1].extra_annotations["waybill:source-mechanism"], "cmake-package-version");
        assert_eq!(e[1].extra_annotations[CMAKE_DECLARED_NAME], "Foo");
        assert!(!e[0].extra_annotations.contains_key(CMAKE_DECLARED_NAME));
        assert_eq!(e[0].sbom_tier, Some(waybill_common::types::vocab::SbomTier::Deployed));
        assert_eq!((cov.pkg_config_emitted, cov.cmake_emitted), (1, 1));
    }

    #[test]
    fn the_wire_value_lists_every_reason_with_sorted_keys() {
        let mut c = Coverage { pkg_config_read: 3, pkg_config_emitted: 2, ..Default::default() };
        c.skip(SkipReason::UnresolvedVersion);
        assert_eq!(
            c.wire(),
            r#"{"cmake-version":{"emitted":0,"read":0},"pkg-config":{"emitted":2,"read":3},"skipped":{"computed-version":0,"malformed":0,"no-version":0,"owned-by-os-package":0,"unrecognised-location":0,"unresolved-version":1},"unresolved-requires":0,"version-disagreements":0}"#
        );
    }

    // Spec 1532 (T010): the exported-targets object, present only when set.
    #[test]
    fn the_wire_value_gains_exported_targets_only_when_present() {
        let c = Coverage {
            exported_targets: Some(ExportedTargetsCoverage {
                read: 2, owned_by_os_package: 1, locations: 3, attached: 2, not_shipped: 1, ..Default::default()
            }),
            ..Default::default()
        };
        assert_eq!(
            c.wire(),
            r#"{"cmake-version":{"emitted":0,"read":0},"exported-targets":{"attached":2,"locations":3,"no-package-version":0,"not-shipped":1,"owned-by-os-package":1,"read":2,"unresolved-location":0},"pkg-config":{"emitted":0,"read":0},"skipped":{"computed-version":0,"malformed":0,"no-version":0,"owned-by-os-package":0,"unrecognised-location":0,"unresolved-version":0},"unresolved-requires":0,"version-disagreements":0}"#
        );
    }

    // Spec 1532 FR-003: prefix arithmetic.
    #[test]
    fn import_locations() {
        let d = Path::new("opt/sdk/lib/cmake/WaybillFixtureP");
        assert_eq!(import_location(d, "_IMPORT_PREFIX", 3, "${_IMPORT_PREFIX}/lib/libops.a"), Some(PathBuf::from("opt/sdk/lib/libops.a")));
        assert_eq!(import_location(d, "_IMPORT_PREFIX", 3, "${_IMPORT_PREFIX}/bin/tool"), Some(PathBuf::from("opt/sdk/bin/tool")));
        assert_eq!(import_location(d, "_IMPORT_PREFIX", 5, "${_IMPORT_PREFIX}/x"), Some(PathBuf::from("x")), "raised to the root");
        assert_eq!(import_location(d, "_IMPORT_PREFIX", 6, "${_IMPORT_PREFIX}/x"), None, "raised above the root");
        assert_eq!(import_location(d, "_IMPORT_PREFIX", 3, "${_IMPORT_PREFIX}/../../../../x"), None, "climbs above the root");
        assert_eq!(import_location(d, "_IMPORT_PREFIX", 3, "${CMAKE_INSTALL_PREFIX}/lib/x.so"), None);
        assert_eq!(import_location(d, "_IMPORT_PREFIX", 3, "${_IMPORT_PREFIX}/lib/${FOO}.so"), None);
        assert_eq!(import_location(d, "_IMPORT_PREFIX", 3, "/usr/lib/x.so"), None);
    }

    // T026: binary matching.
    #[test]
    fn library_file_names() {
        for f in ["libwaybill-fixture-a.so", "libwaybill-fixture-a.so.1", "libwaybill-fixture-a.so.1.2.3",
                  "libwaybill-fixture-a.dylib", "libwaybill-fixture-a.1.dylib"] {
            assert!(names_library(f, "waybill-fixture-a"), "{f}");
        }
        assert!(names_library("libfoo.so.1", "libfoo"));
        for f in ["libwaybill-fixture-ab.so", "libwaybill-fixture-a.so.x", "waybill-fixture-a.so",
                  "libwaybill-fixture-a.a", "libwaybill-fixture-a-extra.so"] {
            assert!(!names_library(f, "waybill-fixture-a"), "{f}");
        }
    }

    fn shared_lib(path: &str) -> PackageDbEntry {
        let mut e = entry(
            &Live {
                record: pc(path, "bin", "/", "0", &[], &[]),
                prefix: PathBuf::from("/"),
                lname: "bin".into(),
                identity: "bin".into(),
                name_evidence: None,
                version: "0".into(),
                purl: Purl::new("pkg:generic/bin@0").unwrap(),
                link_names: Vec::new(),
            },
            vec![],
            vec![],
            vec![],
        );
        e.binary_role = Some(BinaryRole::SharedLibrary);
        e
    }

    // ---- Spec 1714 US2 (T015): `-l` names --------------------------------

    fn pc_libs(name: &str, version: &str, libs: &[(&str, &str)]) -> Record {
        let mut r = pc(&format!("/r/lib/pkgconfig/{name}.pc"), name, "/r", version, &[], &[]);
        r.link_names = libs
            .iter()
            .map(|(d, n)| super::super::pkgconfig::LinkName { dirs: vec![PathBuf::from(d)], name: n.to_string() })
            .collect();
        r
    }

    fn file(path: &str, role: BinaryRole) -> PackageDbEntry {
        let mut e = shared_lib(path);
        e.binary_role = Some(role);
        e.binary_class = Some(if path.ends_with(".a") { waybill_common::types::vocab::BinaryClass::Ar } else { waybill_common::types::vocab::BinaryClass::Elf });
        e
    }

    fn run_at_r(records: Vec<Record>, binaries: &[PackageDbEntry]) -> Vec<PackageDbEntry> {
        let paths = HashSet::new();
        #[cfg(unix)]
        let inodes = HashSet::new();
        let claims = OsClaims {
            paths: &paths,
            #[cfg(unix)]
            inodes: &inodes,
        };
        resolve(Phase1 { records, ..Phase1::default() }, Path::new("/r"), &claims, binaries, &BTreeMap::new(), crate::scan_fs::binary::identity::embedded()).entries
    }

    fn listed(entries: &[PackageDbEntry], purl: &str) -> Vec<String> {
        entries.iter().find(|e| e.purl.as_str() == purl).unwrap().extra_source_paths.clone()
    }

    #[test]
    fn s1714_l_names_a_file_whatever_its_role() {
        let bins = [
            file("/r/lib/libcap.so.2.69", BinaryRole::Application),
            file("/r/lib/libcap.a", BinaryRole::StaticLibrary),
            file("/r/lib/libcapx.so", BinaryRole::SharedLibrary),
        ];
        let entries = run_at_r(vec![pc_libs("cap", "2.69", &[("/r/lib", "cap")])], &bins);
        assert_eq!(listed(&entries, "pkg:generic/cap@2.69"), ["/r/lib/libcap.a", "/r/lib/libcap.so.2.69"]);
    }

    #[test]
    fn s1714_l_matches_a_link_alias() {
        let mut f = file("/r/lib/librocm_sysdeps_nl-3.so.200", BinaryRole::SharedLibrary);
        f.extra_source_paths = vec!["/r/lib/libnl-3.so".into()];
        let entries = run_at_r(vec![pc_libs("libnl-3.0", "3.12.0", &[("/r/sdk/../lib", "nl-3")])], &[f]);
        assert_eq!(listed(&entries, "pkg:generic/libnl-3.0@3.12.0"), ["/r/lib/libnl-3.so", "/r/lib/librocm_sysdeps_nl-3.so.200"]);
    }

    #[test]
    fn s1714_two_records_naming_one_file_both_list_it() {
        let bins = [file("/r/lib/libwaybill-fixture-s.so.1", BinaryRole::SharedLibrary)];
        let entries = run_at_r(
            vec![pc_libs("one", "1.0", &[("/r/lib", "waybill-fixture-s")]), pc_libs("two", "1.0", &[("/r/lib", "waybill-fixture-s")])],
            &bins,
        );
        assert_eq!(listed(&entries, "pkg:generic/one@1.0"), ["/r/lib/libwaybill-fixture-s.so.1"]);
        assert_eq!(listed(&entries, "pkg:generic/two@1.0"), ["/r/lib/libwaybill-fixture-s.so.1"]);
    }

    /// FR-004a: `mpfr.pc` names `-lmpfr -lgmp`, both in the tree, so it
    /// attributes nothing; `gmp.pc` owns `libgmp`. A second `-l` with no file
    /// in the tree does not count.
    #[test]
    fn s1714_a_line_naming_two_libraries_attributes_nothing() {
        let bins = [
            file("/r/lib/libmpfr.so.6", BinaryRole::SharedLibrary),
            file("/r/lib/libgmp.so.10", BinaryRole::SharedLibrary),
            file("/r/lib/libx.so.1", BinaryRole::SharedLibrary),
        ];
        let entries = run_at_r(
            vec![
                pc_libs("waybill-fixture-mp", "4.2", &[("/r/lib", "mpfr"), ("/r/lib", "gmp")]),
                pc_libs("waybill-fixture-gm", "6.3", &[("/r/lib", "gmp")]),
                pc_libs("waybill-fixture-x", "1.0", &[("/r/lib", "x"), ("/r/lib", "notthere")]),
            ],
            &bins,
        );
        assert!(listed(&entries, "pkg:generic/waybill-fixture-mp@4.2").is_empty());
        assert_eq!(listed(&entries, "pkg:generic/waybill-fixture-gm@6.3"), ["/r/lib/libgmp.so.10"]);
        assert_eq!(listed(&entries, "pkg:generic/waybill-fixture-x@1.0"), ["/r/lib/libx.so.1"]);
    }

    /// FR-004a: a file a record attributes by its name is not attributed again
    /// by another record's `-l`; its own record lists it once.
    #[test]
    fn s1714_l_never_overrides_a_record_name() {
        let bins = [file("/r/lib/libwaybill-fixture-n.so.1", BinaryRole::SharedLibrary)];
        let entries = run_at_r(
            vec![
                pc_libs("waybill-fixture-n", "1.0", &[("/r/lib", "waybill-fixture-n")]),
                pc_libs("waybill-fixture-other", "2.0", &[("/r/lib", "waybill-fixture-n")]),
            ],
            &bins,
        );
        assert_eq!(listed(&entries, "pkg:generic/waybill-fixture-n@1.0"), ["/r/lib/libwaybill-fixture-n.so.1"]);
        assert!(listed(&entries, "pkg:generic/waybill-fixture-other@2.0").is_empty());
    }

    #[test]
    fn s1714_a_directory_outside_the_root_attributes_nothing() {
        let bins = [file("/r/lib/libwaybill-fixture-o.so", BinaryRole::SharedLibrary)];
        for dir in ["/opt/outside/lib", "/r/../lib", "/r/lib/../../r/lib/.."] {
            let entries = run_at_r(vec![pc_libs("waybill-fixture-out", "1.0", &[(dir, "waybill-fixture-o")])], &bins);
            assert!(listed(&entries, "pkg:generic/waybill-fixture-out@1.0").is_empty(), "{dir}");
        }
        let entries = run_at_r(vec![pc_libs("waybill-fixture-out", "1.0", &[("/r/lib/../lib", "waybill-fixture-o")])], &bins);
        assert_eq!(listed(&entries, "pkg:generic/waybill-fixture-out@1.0"), ["/r/lib/libwaybill-fixture-o.so"], "control");
    }

    #[test]
    fn s1714_link_file_names() {
        for f in ["libz.so", "libz.so.1", "libz.so.1.3.1", "libz.a"] {
            assert!(names_link_file(f, "z"), "{f}");
        }
        for f in ["libz.so.x", "libz.so.", "libz.so.1..2", "libzz.so", "libz.dylib", "z.so", "libz.a.1", "libz-1.so"] {
            assert!(!names_link_file(f, "z"), "{f}");
        }
    }

    /// Spec 1710 (data-model "File-to-package edge, extended"): versioned
    /// owners win, one versionless owner gives an edge, two give none.
    #[test]
    fn s1710_owner_table() {
        let record = |kind: RecordKind, path: &str, name: &str, version: &str| {
            entry(
                &Live {
                    record: rec(kind, path, name, "/r", version, &[], &[]),
                    prefix: PathBuf::from("/r"),
                    lname: name.into(),
                    identity: name.into(),
                    name_evidence: None,
                    version: version.into(),
                    purl: Purl::new(&if version.is_empty() { format!("pkg:generic/{name}") } else { format!("pkg:generic/{name}@{version}") })
                        .unwrap(),
                    link_names: Vec::new(),
                },
                vec![],
                vec![],
                vec![],
            )
        };
        let file = || {
            let mut e = shared_lib("/r/lib/libwaybill-fixture-f.so");
            e.purl = Purl::new("pkg:generic/libwaybill-fixture-f.so?file-sha256=00").unwrap();
            e
        };
        // Spec 1714 FR-018: the owners chosen; no `depends` is added.
        let depends = |owners: &[(RecordKind, &str, &str, &str)]| -> (Vec<String>, FilePackageContainment) {
            let mut entries = vec![file()];
            let mut attributions: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
            for (kind, path, name, version) in owners {
                entries.push(record(*kind, path, name, version));
                attributions.entry("/r/lib/libwaybill-fixture-f.so".into()).or_default().insert((*path).into());
            }
            let (owned, out) = file_package_owners(&entries, &attributions);
            assert!(entries[0].depends.is_empty(), "no dependsOn edge (FR-018)");
            let key = (entries[0].purl.as_str().to_string(), entries[0].source_path.clone());
            (owned.get(&key).cloned().unwrap_or_default(), out.unwrap())
        };
        let v = (RecordKind::CmakeVersion, "/r/lib/cmake/v/vConfigVersion.cmake", "v", "1.0");
        let a = (RecordKind::CmakeConfig, "/r/lib/cmake/a/aTargets.cmake", "a", "");
        let b = (RecordKind::CmakeConfig, "/r/lib/cmake/b/bTargets.cmake", "b", "");
        assert_eq!(depends(&[v, a]).0, ["pkg:generic/v@1.0"], "a versioned owner wins");
        assert_eq!(depends(&[a]).0, ["pkg:generic/a"], "one versionless owner");
        let (d, out) = depends(&[a, b]);
        assert!(d.is_empty(), "two versionless owners: {d:?}");
        assert_eq!(out.ambiguous, 1);
    }

    #[test]
    fn binaries_match_within_their_own_prefix_and_ambiguity_lists_none() {
        let binaries = [
            shared_lib("/r/a/lib/libx.so.1"),
            shared_lib("/r/b/lib/libx.so.1"),
            shared_lib("/r/a/lib/libgone.so"),
        ];
        let (e, _) = run(
            vec![
                pc("/r/a/lib/pkgconfig/x.pc", "x", "/r/a", "1", &[], &[]),
                pc("/r/b/lib/pkgconfig/y.pc", "y", "/r/b", "1", &[], &[]),
            ],
            &binaries,
        );
        let x = e.iter().find(|e| e.purl.as_str() == "pkg:generic/x@1").unwrap();
        assert_eq!(x.extra_source_paths, ["/r/a/lib/libx.so.1"], "the /r/b copy is in another prefix");
        let y = e.iter().find(|e| e.purl.as_str() == "pkg:generic/y@1").unwrap();
        assert!(y.extra_source_paths.is_empty());

        // `libfoo.so` matches both module `foo` and module `libfoo`: ambiguous.
        let (e, _) = run(
            vec![
                pc("/r/a/lib/pkgconfig/foo.pc", "foo", "/r/a", "1", &[], &[]),
                pc("/r/a/lib/pkgconfig/libfoo.pc", "libfoo", "/r/a", "2", &[], &[]),
            ],
            &[shared_lib("/r/a/lib/libfoo.so")],
        );
        assert!(e.iter().all(|e| e.extra_source_paths.is_empty()), "an ambiguous binary is listed under none");
    }

    /// Spec 1534 T005: the names handed to the binary scan are exactly the
    /// versioned components phase 2 emits, minus the stoplist.
    #[test]
    fn versioned_names_are_the_emitted_components() {
        let mut no_prefix = pc("/r/x/a.pc", "WaybillFixtureNoPrefix", "/r/x", "1", &[], &[]);
        no_prefix.prefix = None;
        let mut no_version = pc("/r/lib/pkgconfig/b.pc", "waybill-fixture-nover", "/r", "1", &[], &[]);
        no_version.version = Err(SkipReason::NoVersion);
        let records = vec![
            pc("/r/lib/pkgconfig/WaybillFixtureP.pc", "WaybillFixtureP", "/r", "1.2.3", &[], &[]),
            pc("/r/lib/pkgconfig/amd.pc", "AMD", "/r", "3.3.3", &[], &[]),
            no_prefix,
            no_version,
        ];
        let paths = HashSet::new();
        #[cfg(unix)]
        let inodes = HashSet::new();
        let claims = OsClaims {
            paths: &paths,
            #[cfg(unix)]
            inodes: &inodes,
        };
        let phase1 = Phase1 { records: records.clone(), ..Phase1::default() };
        let names = versioned_names(&phase1, Path::new("/nonexistent-root"), &claims);
        assert_eq!(names, ["waybillfixturep".to_string()].into_iter().collect());
        let (entries, _) = run(records, &[]);
        let emitted: BTreeSet<String> = entries.iter().map(|e| e.name.to_lowercase()).collect();
        let stop: BTreeSet<String> = ["amd".to_string()].into_iter().collect();
        assert_eq!(names, emitted.difference(&stop).cloned().collect());
    }
}
