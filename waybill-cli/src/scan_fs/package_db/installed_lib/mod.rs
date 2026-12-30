//! Installed C/C++ library versions from pkg-config (`*.pc`) and CMake
//! package version files (`*ConfigVersion.cmake`, `*-config-version.cmake`).
//! Spec 1531, #1531.
//!
//! Two phases (research R2):
//! - **Walker pass and finalize** ([`registration`], [`finalize`]): collect
//!   matching paths, then parse each into a [`Record`]. Pure; needs no
//!   claims.
//! - **Post-pass** ([`resolve::resolve`]): called from `scan_fs::scan_path`
//!   after the binary scan, where the OS-package claims and the binary
//!   file components are both available. It drops OS-owned records,
//!   resolves `Requires`, builds entries and the coverage record (C225).

pub(crate) use waybill_cmake::cmake_version;
pub(crate) mod contain;
pub(crate) mod vendored;
pub(crate) mod ctest;
pub(crate) mod discovery;
pub(crate) mod location;
pub(crate) mod pkgconfig;
pub(crate) mod resolve;
pub(crate) mod targets;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use crate::scan_fs::walk_registry::{globset_from_patterns, ReaderId, ReaderRegistration, SharedWalkerContext};

/// Files larger than this are `malformed` without being parsed. A real
/// `.pc` or version file is a few hundred bytes to a few KiB.
const MAX_FILE_BYTES: u64 = 1024 * 1024;

/// Which format a record came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum RecordKind {
    PkgConfig,
    CmakeVersion,
    /// Spec 1710 (#1807): a versionless package, made from a directory whose
    /// exported-targets file or hand-written config names shipped files and
    /// which has no version record (`resolve.rs`, research R1).
    CmakeConfig,
}

impl RecordKind {
    /// C55 `waybill:source-mechanism` value.
    pub(crate) fn source_mechanism(self) -> waybill_common::types::vocab::SourceMechanism {
        match self {
            Self::PkgConfig => waybill_common::types::vocab::SourceMechanism::PkgConfig,
            Self::CmakeVersion => waybill_common::types::vocab::SourceMechanism::CmakePackageVersion,
            Self::CmakeConfig => waybill_common::types::vocab::SourceMechanism::CmakePackageConfig,
        }
    }
}

/// Why a matched file produced no component (data-model.md). Serialised
/// in exactly one place, [`SkipReason::as_str`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum SkipReason {
    UnresolvedVersion,
    NoVersion,
    ComputedVersion,
    Malformed,
    OwnedByOsPackage,
    UnrecognisedLocation,
}

impl SkipReason {
    pub(crate) const ALL: [SkipReason; 6] = [
        SkipReason::ComputedVersion,
        SkipReason::Malformed,
        SkipReason::NoVersion,
        SkipReason::OwnedByOsPackage,
        SkipReason::UnrecognisedLocation,
        SkipReason::UnresolvedVersion,
    ];

    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::UnresolvedVersion => "unresolved-version",
            Self::NoVersion => "no-version",
            Self::ComputedVersion => "computed-version",
            Self::Malformed => "malformed",
            Self::OwnedByOsPackage => "owned-by-os-package",
            Self::UnrecognisedLocation => "unrecognised-location",
        }
    }
}

/// One matched file, parsed (data-model.md "Record").
#[derive(Debug, Clone)]
pub(crate) struct Record {
    pub(crate) kind: RecordKind,
    /// The path as the walker saw it.
    pub(crate) path: PathBuf,
    /// The file's own location after root-relative symlink resolution
    /// (`location::resolve_in_root`). `None` when it escapes the root.
    pub(crate) resolved: Option<PathBuf>,
    /// Module or package name, declared case.
    pub(crate) name: String,
    /// Spec 1969 (#2005): a `.pc` file's `Name:` line; `None` for CMake
    /// records and for a module with none.
    pub(crate) module_name: Option<String>,
    /// The install prefix, absolute. `None` for an unrecognised location.
    pub(crate) prefix: Option<PathBuf>,
    pub(crate) version: Result<String, SkipReason>,
    pub(crate) requires: Vec<String>,
    pub(crate) requires_private: Vec<String>,
    /// Spec 1714 (FR-004): a `.pc` file's `Libs:` link names.
    pub(crate) link_names: Vec<pkgconfig::LinkName>,
    /// Spec 1711 (FR-012): the config file that `include()`s this version
    /// file, relative to the scan root, when the file is not one of CMake's
    /// four version-file names. CMake's version selection never reads such a
    /// file (research R4).
    pub(crate) included_by: Option<PathBuf>,
}

/// One exported-targets file (spec 1532, data-model.md `TargetsFile`).
#[derive(Debug, Clone)]
pub(crate) struct TargetsFile {
    pub(crate) path: PathBuf,
    /// The directory holding it: one export set per directory.
    pub(crate) dir: PathBuf,
    pub(crate) role: targets::Role,
    /// The install prefix (CMake search-location rules), or `None` for an
    /// unrecognised location.
    pub(crate) prefix: Option<PathBuf>,
    /// The file's own location after root-relative resolution.
    pub(crate) resolved: Option<PathBuf>,
    /// `None` when the file could not be read (`malformed`).
    pub(crate) parsed: Option<targets::Parsed>,
    /// Spec 1533 FR-004: the package the file is named for declares itself a
    /// test package (`-tests`, `_tests`, `-test`, `_test`).
    pub(crate) test_package: bool,
}

/// One installed `CTestTestfile.cmake` (spec 1533, research R1).
#[derive(Debug, Clone)]
pub(crate) struct CtestFile {
    pub(crate) path: PathBuf,
    /// The directory its relative test paths are resolved from.
    pub(crate) dir: PathBuf,
    /// The file's own location after root-relative resolution.
    pub(crate) resolved: Option<PathBuf>,
    /// `None` when the file could not be read.
    pub(crate) parsed: Option<ctest::Parsed>,
}

/// The file name of an installed CTest file.
pub(crate) const CTEST_FILE_NAME: &str = "CTestTestfile.cmake";

/// Phase 1's output: #1531 records and spec 1532 exported-targets files.
#[derive(Debug, Default)]
pub(crate) struct Phase1 {
    pub(crate) records: Vec<Record>,
    pub(crate) targets: Vec<TargetsFile>,
    /// Spec 1533: installed CTest files.
    pub(crate) ctest: Vec<CtestFile>,
}

/// Whether the walker wants a file of this name.
fn wanted(file_name: &str) -> bool {
    wanted_metadata(file_name) || file_name == CTEST_FILE_NAME
}

/// The package metadata files, which the virtual-environment probe also
/// reads. CTest files are not installed into site-packages.
fn wanted_metadata(file_name: &str) -> bool {
    classify_name(file_name).is_some()
        || targets::classify(file_name).is_some()
        || targets::classify_config(file_name).is_some()
}

/// Walker state: every matched path.
#[derive(Default, Debug)]
pub(crate) struct InstalledLibMarker {
    pub(crate) paths: BTreeSet<PathBuf>,
}

/// CMake's version-file names (spec 1711, research R4): `find_package`
/// reads `<config-file>-version.cmake` or `<config-file>Version.cmake`, for
/// a config file named `<Name>Config.cmake` or `<name>-config.cmake`.
/// Matched with exact case, as CMake does.
pub(crate) const CMAKE_VERSION_SUFFIXES: [&str; 4] =
    ["ConfigVersion.cmake", "Config-version.cmake", "-config-version.cmake", "-configVersion.cmake"];

/// The kind a file name selects, and the name it declares.
pub(crate) fn classify_name(file_name: &str) -> Option<(RecordKind, &str)> {
    if let Some(stem) = file_name.strip_suffix(".pc") {
        return (!stem.is_empty()).then_some((RecordKind::PkgConfig, stem));
    }
    for suffix in CMAKE_VERSION_SUFFIXES {
        if let Some(stem) = file_name.strip_suffix(suffix) {
            return (!stem.is_empty()).then_some((RecordKind::CmakeVersion, stem));
        }
    }
    None
}

fn on_file(path: &Path, ctx: &SharedWalkerContext<'_>) {
    let Some(name) = path.file_name().and_then(|s| s.to_str()) else {
        return;
    };
    if !wanted(name) {
        return;
    }
    let Some(state) = ctx.state::<Mutex<InstalledLibMarker>>(ReaderId::INSTALLED_LIB) else {
        return;
    };
    let mut guard = match state.lock() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    };
    guard.paths.insert(path.to_path_buf());
}

/// Spec 1693: the parsed records, for `installed_lib::resolve` after the
/// binary scan. Internal: working state, never serialised.
pub(crate) static RECORDS: crate::scan_fs::catalog::facts::FactDecl<Phase1> = crate::scan_fs::catalog::facts::FactDecl {
    id: "installed-lib-records",
    rule: crate::scan_fs::catalog::facts::Rule::KeepFirst,
    to_json: None,
};

/// Spec 1693: this reader as a cataloger. The one way a scan runs it.
pub(crate) struct InstalledLibCataloger;

impl crate::scan_fs::catalog::Cataloger for InstalledLibCataloger {
    fn tags(&self) -> &'static [crate::scan_fs::catalog::Tag] {
        use crate::scan_fs::catalog::Tag::{Ecosystem, Evidence, Tier};
        &[Ecosystem("generic"), Tier("deployed"), Evidence("installed-db")]
    }

    fn id(&self) -> crate::scan_fs::catalog::CatalogerId {
        ReaderId::INSTALLED_LIB
    }

    fn covers(&self) -> &'static [&'static str] {
        // The records resolve to `pkg:generic` components (`resolve.rs`).
        &["generic"]
    }

    fn registration(
        &self,
        _ctx: &crate::scan_fs::catalog::CatalogContext<'_>,
    ) -> anyhow::Result<ReaderRegistration> {
        registration()
    }

    fn finalize(
        &self,
        ctx: &crate::scan_fs::catalog::CatalogContext<'_>,
        registration: &ReaderRegistration,
    ) -> Result<crate::scan_fs::catalog::CatalogOutput, crate::scan_fs::catalog::CatalogError> {
        let records = finalize(extract_marker(registration), ctx.root, ctx.exclude_set);
        Ok(crate::scan_fs::catalog::CatalogOutput::default().with_fact(&RECORDS, records))
    }
}

/// Research R1: three basename patterns. Python virtual environments, which
/// the shared walker skips, are reached by [`venv_candidates`] instead of a
/// `descend_into` override: walking a whole environment measured +44% scan
/// time on 50,000 files (task T040, `measurements/venv-walk-timing.md`).
fn registration() -> anyhow::Result<ReaderRegistration> {
    let patterns = globset_from_patterns(&[
        "**/*.pc",
        // Spec 1711: every name in `CMAKE_VERSION_SUFFIXES`.
        "**/*ConfigVersion.cmake",
        "**/*Config-version.cmake",
        "**/*-config-version.cmake",
        "**/*-configVersion.cmake",
        // Spec 1532: CMake exported-targets files.
        "**/*Targets.cmake",
        "**/*Targets-*.cmake",
        "**/*-targets.cmake",
        "**/*-targets-*.cmake",
        "**/*Exports.cmake",
        "**/*Exports-*.cmake",
        // Spec 1710: package config files, read only when they derive their
        // own prefix (`targets::classify_config`, `resolve.rs`).
        "**/*Config.cmake",
        "**/*-config.cmake",
        // Spec 1533: installed CTest files (test declarations).
        "**/CTestTestfile.cmake",
    ])?;
    Ok(ReaderRegistration {
        reader_id: ReaderId::INSTALLED_LIB,
        state: Some(Arc::new(Mutex::new(InstalledLibMarker::default()))),
        patterns,
        on_file: Some(on_file),
        on_dir: None,
        descend_into: None,
    })
}

/// Library-directory names probed below a site-packages directory.
const PROBE_LIB_DIRS: [&str; 5] = ["lib", "lib64", "lib32", "libx32", "share"];
/// How many directory levels below site-packages a wheel's `lib*` may sit:
/// `<pkg>/lib`, `<ns>/<pkg>/lib`, `<ns>/<pkg>/<sub>/lib`.
const PROBE_DEPTH: usize = 3;

/// Spec FR-001 (analysis C1): matching files inside the Python virtual
/// environments the pip reader reads (`.venv`, `venv`), which the shared
/// walker skips. A bounded probe, not a walk: below each site-packages
/// directory it lists directories up to [`PROBE_DEPTH`] levels deep, and
/// reads only `<lib*>/pkgconfig/` and `<lib*>/cmake/` (two levels) where it
/// finds one. Real directories only, no symlinks followed; directories the
/// operator excluded are skipped.
pub(crate) fn venv_candidates(
    scan_root: &Path,
    exclude_set: &crate::scan_fs::package_db::exclude_path::ExclusionSet,
) -> BTreeSet<PathBuf> {
    let mut out = BTreeSet::new();
    let is_venv = |p: &Path| p.components().any(|c| c.as_os_str() == ".venv" || c.as_os_str() == "venv");
    for sp in crate::scan_fs::package_db::pip::candidate_site_packages_roots(scan_root) {
        let Some(rel) = location::relative_to_root(&sp, scan_root) else { continue };
        if !is_venv(&rel) || !sp.is_dir() {
            continue;
        }
        let mut frontier = vec![sp];
        for _ in 0..PROBE_DEPTH {
            let mut next = Vec::new();
            for dir in &frontier {
                for child in real_subdirs(dir) {
                    let excluded = location::relative_to_root(&child, scan_root)
                        .and_then(|r| r.to_str().map(|s| exclude_set.matches(s)))
                        .unwrap_or(false);
                    if excluded {
                        continue;
                    }
                    let name = child.file_name().and_then(|s| s.to_str()).unwrap_or("");
                    if PROBE_LIB_DIRS.contains(&name) {
                        collect_matching(&child.join("pkgconfig"), 0, &mut out);
                        collect_matching(&child.join("cmake"), 2, &mut out);
                    }
                    next.push(child);
                }
            }
            frontier = next;
        }
    }
    out
}

/// Real (non-symlink) subdirectories of `dir`, sorted.
fn real_subdirs(dir: &Path) -> Vec<PathBuf> {
    let Ok(rd) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut v: Vec<PathBuf> =
        rd.flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_dir())).map(|e| e.path()).collect();
    v.sort();
    v
}

/// Matching files in `dir` and, `depth` more levels down, its real
/// subdirectories.
fn collect_matching(dir: &Path, depth: usize, out: &mut BTreeSet<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let Ok(t) = e.file_type() else { continue };
        let p = e.path();
        if t.is_dir() {
            if depth > 0 {
                collect_matching(&p, depth - 1, out);
            }
        } else if p.file_name().and_then(|s| s.to_str()).is_some_and(wanted_metadata) {
            out.insert(p);
        }
    }
}

fn extract_marker(registration: &ReaderRegistration) -> InstalledLibMarker {
    let Some(state_arc) = registration.state.as_ref() else {
        return InstalledLibMarker::default();
    };
    let Some(mutex) = state_arc.downcast_ref::<Mutex<InstalledLibMarker>>() else {
        return InstalledLibMarker::default();
    };
    let mut guard = match mutex.lock() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    };
    std::mem::take(&mut *guard)
}

/// Parse every matched file, plus those in virtual environments
/// ([`venv_candidates`]), in path order: #1531 records and spec 1532
/// exported-targets files.
fn finalize(
    mut marker: InstalledLibMarker,
    scan_root: &Path,
    exclude_set: &crate::scan_fs::package_db::exclude_path::ExclusionSet,
) -> Phase1 {
    marker.paths.extend(venv_candidates(scan_root, exclude_set));
    let mut out = Phase1::default();
    let unread: BTreeSet<PathBuf> = marker.paths.iter().filter(|p| shadowed_version_file(p, &marker.paths)).cloned().collect();
    for p in marker.paths.into_iter().filter(|p| !unread.contains(p)) {
        if let Some(r) = read_record(&p, scan_root) {
            out.records.push(r);
        } else if let Some(t) = read_targets(&p, scan_root) {
            out.targets.push(t);
        } else if let Some(c) = read_ctest(&p, scan_root) {
            out.ctest.push(c);
        }
    }
    let included = included_version_records(&out, scan_root);
    out.records.extend(included);
    out
}

/// Spec 1711 (FR-012, research R5): the version files package configs
/// `include()` from their own directory (`targets::Parsed::version_includes`),
/// read as version records named for the config. None is read for a config
/// whose directory already holds a version record of that name under one of
/// CMake's four names, since that file is the version CMake selects.
fn included_version_records(out: &Phase1, scan_root: &Path) -> Vec<Record> {
    let mut found = Vec::new();
    for t in out.targets.iter().filter(|t| t.role == targets::Role::PackageConfig) {
        let Some(parsed) = &t.parsed else { continue };
        let Some(name) = t.path.file_name().and_then(|n| n.to_str()).and_then(targets::classify_config) else {
            continue;
        };
        let named = out
            .records
            .iter()
            .chain(&found)
            .any(|r: &Record| r.kind == RecordKind::CmakeVersion && r.name == name && r.path.parent() == Some(&t.dir));
        if named {
            continue;
        }
        let Some(file) = parsed.version_includes.iter().map(|f| t.dir.join(f)).find(|p| {
            location::relative_to_root(p, scan_root)
                .and_then(|rel| location::resolve_in_root(scan_root, &rel))
                .is_some_and(|r| r.is_file())
        }) else {
            continue;
        };
        let Some(config) = location::relative_to_root(&t.path, scan_root) else { continue };
        if let Some(mut r) = read_record_as(&file, scan_root, RecordKind::CmakeVersion, name) {
            r.included_by = Some(config);
            found.push(r);
        }
    }
    found
}

/// Spec 1711 (research R4, FR-011): `<X>Version.cmake` when `<X>-version.cmake`
/// sits beside it for the same config file stem `<X>`. CMake reads the
/// `-version` file and never opens the other (measured with CMake 4.5.1).
fn shadowed_version_file(path: &Path, all: &BTreeSet<PathBuf>) -> bool {
    let Some(name) = path.file_name().and_then(|n| n.to_str()) else { return false };
    let Some(config) = name.strip_suffix("Version.cmake").filter(|c| c.ends_with("Config") || c.ends_with("-config")) else {
        return false;
    };
    all.contains(&path.with_file_name(format!("{config}-version.cmake")))
}

fn read_targets(path: &Path, scan_root: &Path) -> Option<TargetsFile> {
    let file_name = path.file_name()?.to_str()?;
    let (role, base) = targets::classify_with_base(file_name)
        .or_else(|| targets::classify_config(file_name).map(|base| (targets::Role::PackageConfig, base)))?;
    let rel = location::relative_to_root(path, scan_root)?;
    let dir = path.parent()?.to_path_buf();
    // A `find_package` location matches either the package the file is
    // named for or its directory's name. Both occur on the ROCm SDK:
    // `share/elfio/cmake/elfioTargets.cmake` (directory `cmake`), and
    // `lib/cmake/composable_kernel/composable_kerneldevice_conv_operationsTargets.cmake`
    // (file named for a component of the package in its directory).
    let dir_name = rel.parent().and_then(|p| p.file_name()).and_then(|s| s.to_str()).unwrap_or("");
    let prefix = location::prefix_of(&rel, RecordKind::CmakeVersion, base)
        .or_else(|| location::prefix_of(&rel, RecordKind::CmakeVersion, dir_name))
        .map(|p| if p.as_os_str().is_empty() { scan_root.to_path_buf() } else { scan_root.join(p) });
    let resolved = location::resolve_in_root(scan_root, &rel);
    let parsed = resolved.as_deref().and_then(read_bounded).map(|c| targets::parse(&c));
    let test_package = is_test_package(base);
    Some(TargetsFile { path: path.to_path_buf(), dir, role, prefix, resolved, parsed, test_package })
}

/// Spec 1533 FR-004: a package named as a test package.
pub(crate) fn is_test_package(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    ["-tests", "_tests", "-test", "_test"].iter().any(|s| n.len() > s.len() && n.ends_with(s))
}

fn read_ctest(path: &Path, scan_root: &Path) -> Option<CtestFile> {
    if path.file_name()?.to_str()? != CTEST_FILE_NAME {
        return None;
    }
    let rel = location::relative_to_root(path, scan_root)?;
    let resolved = location::resolve_in_root(scan_root, &rel);
    let parsed = resolved.as_deref().and_then(read_bounded).map(|c| ctest::parse(&c));
    Some(CtestFile { path: path.to_path_buf(), dir: path.parent()?.to_path_buf(), resolved, parsed })
}

fn read_record(path: &Path, scan_root: &Path) -> Option<Record> {
    let file_name = path.file_name()?.to_str()?;
    let (kind, name) = classify_name(file_name)?;
    read_record_as(path, scan_root, kind, name)
}

/// [`read_record`] for a file whose kind and name are already known.
fn read_record_as(path: &Path, scan_root: &Path, kind: RecordKind, name: &str) -> Option<Record> {
    let name = name.to_string();
    let rel = location::relative_to_root(path, scan_root)?;
    let prefix = location::prefix_of(&rel, kind, &name)
        .map(|p| if p.as_os_str().is_empty() { scan_root.to_path_buf() } else { scan_root.join(p) });
    let resolved = location::resolve_in_root(scan_root, &rel);
    let mut record = Record {
        kind,
        path: path.to_path_buf(),
        resolved: resolved.clone(),
        name,
        module_name: None,
        prefix,
        version: Err(SkipReason::Malformed),
        requires: Vec::new(),
        requires_private: Vec::new(),
        link_names: Vec::new(),
        included_by: None,
    };
    if record.prefix.is_none() {
        record.version = Err(SkipReason::UnrecognisedLocation);
        return Some(record);
    }
    let Some(content) = resolved.as_deref().and_then(read_bounded) else {
        return Some(record);
    };
    match kind {
        RecordKind::PkgConfig => {
            // `${pcfiledir}`: the directory as walked, as pkg-config uses the
            // path it opened.
            let dir = path.parent().map(|d| d.to_string_lossy().into_owned());
            let pc = pkgconfig::parse_in(&content, dir.as_deref());
            record.module_name = pc.name;
            record.version = pc.version;
            record.requires = pc.requires;
            record.requires_private = pc.requires_private;
            record.link_names = pc.libs;
        }
        RecordKind::CmakeVersion => record.version = cmake_version::parse(&content).ok_or(SkipReason::ComputedVersion),
        // Never classified from a file name (`classify_name`); spec 1710 makes
        // it in `resolve.rs`.
        RecordKind::CmakeConfig => {}
    }
    Some(record)
}

/// The file's text, or `None` (→ `malformed`) when unreadable, over
/// [`MAX_FILE_BYTES`], or not UTF-8.
fn read_bounded(path: &Path) -> Option<String> {
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() > MAX_FILE_BYTES {
        return None;
    }
    String::from_utf8(std::fs::read(path).ok()?).ok()
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;

    /// Spec 1711: the walker matches every version-file name the reader
    /// classifies (a name only `classify_name` knew was never walked).
    #[test]
    fn s1711_the_walker_matches_every_version_file_name() {
        let r = registration().unwrap();
        for suffix in CMAKE_VERSION_SUFFIXES {
            let name = format!("Foo{suffix}");
            assert!(classify_name(&name).is_some(), "{name}");
            assert!(r.patterns.is_match(format!("lib/cmake/Foo/{name}")), "{name}");
        }
        assert!(!r.patterns.is_match("lib/cmake/Foo/FooConfig-Version.cmake"));
    }

    /// Spec 1711 (FR-011): CMake's order, `-version` before `Version`, per
    /// config file stem.
    #[test]
    fn s1711_dash_version_shadows_version_for_the_same_config() {
        let all: BTreeSet<PathBuf> = [
            "/r/lib/cmake/Foo/FooConfigVersion.cmake",
            "/r/lib/cmake/Foo/FooConfig-version.cmake",
            "/r/lib/cmake/bar/bar-configVersion.cmake",
            "/r/lib/cmake/bar/bar-config-version.cmake",
            "/r/lib/cmake/baz/bazConfigVersion.cmake",
            "/r/lib/cmake/baz/baz-config-version.cmake",
            "/r/lib/cmake/qux/QuxConfigVersion.cmake",
        ]
        .into_iter()
        .map(PathBuf::from)
        .collect();
        let shadowed: Vec<&str> =
            all.iter().filter(|p| shadowed_version_file(p, &all)).map(|p| p.to_str().unwrap()).collect();
        // `bazConfigVersion` and `baz-config-version` belong to two config
        // files (`bazConfig.cmake`, `baz-config.cmake`): neither shadows.
        assert_eq!(shadowed, ["/r/lib/cmake/Foo/FooConfigVersion.cmake", "/r/lib/cmake/bar/bar-configVersion.cmake"]);
    }

    #[test]
    fn classify_name_selects_kind_and_stem() {
        assert_eq!(classify_name("zlib.pc"), Some((RecordKind::PkgConfig, "zlib")));
        assert_eq!(classify_name("FooConfigVersion.cmake"), Some((RecordKind::CmakeVersion, "Foo")));
        assert_eq!(classify_name("foo-config-version.cmake"), Some((RecordKind::CmakeVersion, "foo")));
        // Spec 1711: the two other names CMake reads, exact case only.
        assert_eq!(classify_name("FooConfig-version.cmake"), Some((RecordKind::CmakeVersion, "Foo")));
        assert_eq!(classify_name("foo-configVersion.cmake"), Some((RecordKind::CmakeVersion, "foo")));
        assert_eq!(classify_name("FooConfig-Version.cmake"), None);
        assert_eq!(classify_name("fooconfigversion.cmake"), None);
        assert_eq!(classify_name("Config-version.cmake"), None);
        assert_eq!(classify_name("FooConfig-version.cmake.in"), None);
        assert!(wanted_metadata("FooConfig-version.cmake") && wanted_metadata("foo-configVersion.cmake"));
        assert_eq!(classify_name("x.pc.in"), None);
        assert_eq!(classify_name("FooConfigVersion.cmake.in"), None);
        assert_eq!(classify_name(".pc"), None);
        assert_eq!(classify_name("ConfigVersion.cmake"), None);
        assert_eq!(classify_name("FooConfig.cmake"), None);
        // Spec 1532: exported-targets files are not #1531 records, but the
        // reader wants them.
        assert_eq!(classify_name("FooTargets.cmake"), None);
        // Spec 1710: package configs are wanted too; one that derives no
        // prefix of its own is filtered in `resolve.rs`.
        for n in ["FooTargets.cmake", "foo-targets-release.cmake", "LLVMExports.cmake", "zlib.pc", "FooConfigVersion.cmake",
                  "FooConfig.cmake", "foo-config.cmake"] {
            assert!(wanted(n), "{n}");
        }
        for n in ["FooTargets.cmake.in", "FooConfig.cmake.in", "targets.cmake"] {
            assert!(!wanted(n), "{n}");
        }
    }

    /// Spec 1533 FR-004 and research R9.
    #[test]
    fn test_packages_and_ctest_files() {
        for n in ["rocprofiler-sdk-tests", "waybill_fixture_p_tests", "Waybill-Fixture-Test", "x_test"] {
            assert!(is_test_package(n), "{n}");
        }
        for n in ["hipdnn_test_sdk", "attest", "contest", "testing", "-tests", "tests", "latest"] {
            assert!(!is_test_package(n), "{n}");
        }
        assert!(wanted(CTEST_FILE_NAME));
        assert!(!wanted_metadata(CTEST_FILE_NAME));
        assert!(!wanted("CTestTestfile.cmake.in"));
    }
}
