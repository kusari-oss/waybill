//! Spec 1705: what TheRock's manifest says about the binaries, after the
//! binary scan and installed-library resolution.
//!
//! - **FR-007, FR-008.** Each binary whose compiled sources lie under a
//!   submodule (the embedded-path finding's `submodule`) belongs to that
//!   submodule. Per submodule:
//!   - its binaries all belong to one installed record, and no other
//!     record's: the submodule *is* that record. The record keeps its PURL
//!     and version and gains the repository and pin as its source; the
//!     submodule's own component goes.
//!   - otherwise (several records: a monorepo; or none): the submodule
//!     keeps its component. Each record whose binaries lie under it gains
//!     its repository and pin as its source, and the binaries no record
//!     lists are attributed to the submodule's component.
//! - **FR-009** (US2): a renamed system library no record lists depends on
//!   a versionless component of its upstream library, named from
//!   [`SYSDEPS_NAMES`]: TheRock's own records, measured.
//!
//! Nothing happens in a tree without TheRock's manifest.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use waybill_common::types::purl::{encode_purl_segment, Purl};

use super::{ANN_SUBMODULE, SOURCE_MECHANISM, SYSDEPS_MECHANISM};
use crate::scan_fs::binary::embedded_paths::EmbeddedPathFinding;
use crate::scan_fs::package_db::PackageDbEntry;

/// Internal: the `git+<repository>@<commit>` sources of a component,
/// carried to the native `vcs` external reference
/// (`scan_fs::external_refs_from_purl`). Never emitted as a property.
pub(crate) const SOURCE_VCS_KEY: &str = "waybill:therock-source-vcs";

/// C227 (spec 1534): the binaries attributed through embedded source paths.
const EMBEDDED_PATH_BINARIES: &str = crate::scan_fs::package_db::installed_lib::resolve::EMBEDDED_PATH_BINARIES;

/// FR-009: `librocm_sysdeps_<x>` → the name TheRock's own installed record
/// gives the library. Every row was measured: the record that lists the
/// file in the pinned SDK (`specs/1705-rocm-versions-graph/measurements/
/// sysdeps.md`). A library no record names there has no row.
pub(crate) const SYSDEPS_NAMES: &[(&str, &str)] = &[
    ("blkid", "libblkid"),
    ("drm", "libdrm"),
    ("drm_amdgpu", "libdrm_amdgpu"),
    ("dw", "libdw"),
    ("elf", "libelf"),
    ("expat", "expat"),
    ("formw", "formw"),
    ("gmp", "gmp"),
    ("hwloc", "hwloc"),
    ("liblzma", "liblzma"),
    ("menuw", "menuw"),
    ("mnl", "libmnl"),
    ("mount", "libmount"),
    ("mpfr", "mpfr"),
    ("ncursesw", "ncurses"),
    ("numa", "numa"),
    ("panelw", "panelw"),
    ("pciaccess", "pciaccess"),
    ("sqlite3", "sqlite3"),
    ("va", "libva"),
    ("va-drm", "libva-drm"),
    ("z", "zlib"),
    ("zstd", "zstd"),
];

/// `librocm_sysdeps_<x>.so…` under a `rocm_sysdeps/lib` directory → `<x>`.
fn sysdeps_stem(path: &str) -> Option<&str> {
    let p = Path::new(path);
    let dir = p.parent()?;
    if dir.file_name()?.to_str()? != "lib" || dir.parent()?.file_name()?.to_str()? != "rocm_sysdeps" {
        return None;
    }
    let rest = p.file_name()?.to_str()?.strip_prefix("librocm_sysdeps_")?;
    let stem = &rest[..rest.find(".so")?];
    (!stem.is_empty()).then_some(stem)
}

fn mechanism(e: &PackageDbEntry) -> Option<waybill_common::types::vocab::SourceMechanism> {
    waybill_common::types::vocab::source_mechanism(&e.extra_annotations)
}

fn is_record(e: &PackageDbEntry) -> bool {
    e.binary_class.is_none()
        && e.parent_purl.is_none()
        // Spec 1710 (research R5): not `cmake-package-config`; no source-path
        // evidence ties a package config to a submodule.
        && matches!(mechanism(e), Some(waybill_common::types::vocab::SourceMechanism::PkgConfig | waybill_common::types::vocab::SourceMechanism::CmakePackageVersion))
}

fn is_file_level(e: &PackageDbEntry) -> bool {
    e.parent_purl.is_none() && e.purl.as_str().contains("?file-sha256=")
}

/// What the join did, for its INFO line and the tests.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Outcome {
    pub(crate) merged: usize,
    pub(crate) records_sourced: usize,
    pub(crate) binaries_attributed: usize,
    pub(crate) sysdeps_named: usize,
    /// Spec 1714 (FR-018): each renamed system library named, with the
    /// upstream components that contain it, for `contain::contain_listed`.
    pub(crate) sysdeps_owners: Vec<((String, String), Vec<String>)>,
}

/// Spec 1705: see the module comment. `None` (and nothing changed) without
/// TheRock's manifest.
pub(crate) fn join(
    entries: &mut Vec<PackageDbEntry>,
    findings: &BTreeMap<String, EmbeddedPathFinding>,
    root: &Path,
) -> Option<Outcome> {
    if !entries.iter().any(|e| mechanism(e) == Some(SOURCE_MECHANISM)) {
        return None;
    }
    let mut out = Outcome::default();

    // The submodules, by path: their entry, repository and pin.
    let mut submodules: BTreeMap<String, usize> = BTreeMap::new();
    for (i, e) in entries.iter().enumerate() {
        if let Some(p) = e.extra_annotations.get(ANN_SUBMODULE).and_then(|v| v["path"].as_str()) {
            submodules.entry(p.trim_matches('/').to_string()).or_insert(i);
        }
    }
    // The records each binary belongs to.
    let mut owners: BTreeMap<&str, BTreeSet<usize>> = BTreeMap::new();
    for (i, e) in entries.iter().enumerate().filter(|(_, e)| is_record(e)) {
        for p in &e.extra_source_paths {
            owners.entry(p.as_str()).or_default().insert(i);
        }
    }
    // Per submodule: the records and the unowned binaries under it.
    let mut by_sub: BTreeMap<&str, (BTreeSet<usize>, BTreeSet<String>)> = BTreeMap::new();
    for e in entries.iter().filter(|e| is_file_level(e)) {
        let Some(sub) = findings.get(&e.source_path).and_then(|f| f.submodule.as_deref()) else { continue };
        let slot = by_sub.entry(sub).or_default();
        match owners.get(e.source_path.as_str()) {
            Some(rs) => slot.0.extend(rs.iter().copied()),
            None => {
                slot.1.insert(e.source_path.clone());
            }
        }
    }

    let mut remove: BTreeSet<usize> = BTreeSet::new();
    let mut rename: BTreeMap<String, String> = BTreeMap::new();
    let mut sources: BTreeMap<usize, BTreeSet<String>> = BTreeMap::new();
    let mut attributed: BTreeMap<usize, BTreeSet<String>> = BTreeMap::new();
    for (sub, (records, unowned)) in &by_sub {
        let Some(&si) = submodules.get(*sub) else { continue };
        let s = &entries[si];
        let Some(url) = s.extra_annotations.get(ANN_SUBMODULE).and_then(|v| v["url"].as_str()) else { continue };
        let vcs = format!("git+{url}@{}", s.version);
        for r in records {
            sources.entry(*r).or_default().insert(vcs.clone());
        }
        if records.len() == 1 && unowned.is_empty() {
            let r = *records.iter().next().unwrap_or(&si);
            remove.insert(si);
            rename.insert(s.purl.as_str().to_string(), entries[r].purl.as_str().to_string());
            let ann = s.extra_annotations.get(ANN_SUBMODULE).cloned();
            if let Some(ann) = ann {
                entries[r].extra_annotations.insert(ANN_SUBMODULE.to_string(), ann);
            }
            out.merged += 1;
        } else if !unowned.is_empty() {
            attributed.entry(si).or_default().extend(unowned.iter().cloned());
        }
    }
    for (r, vcs) in sources {
        let mut all: BTreeSet<String> = entries[r]
            .extra_annotations
            .get(SOURCE_VCS_KEY)
            .and_then(|v| v.as_array())
            .map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect())
            .unwrap_or_default();
        all.extend(vcs);
        entries[r].extra_annotations.insert(SOURCE_VCS_KEY.to_string(), serde_json::json!(all));
        out.records_sourced += 1;
    }
    for (si, paths) in attributed {
        let e = &mut entries[si];
        let mut c227: Vec<serde_json::Value> = Vec::new();
        for p in &paths {
            let rel = Path::new(p).strip_prefix(root).unwrap_or(Path::new(p)).to_string_lossy().replace('\\', "/");
            c227.push(serde_json::json!({ "path": rel }));
            e.extra_source_paths.push(p.clone());
        }
        c227.sort_by(|a, b| a["path"].as_str().cmp(&b["path"].as_str()));
        out.binaries_attributed += paths.len();
        e.extra_annotations.insert(EMBEDDED_PATH_BINARIES.to_string(), serde_json::Value::Array(c227));
    }
    for i in remove.iter().rev() {
        entries.remove(*i);
    }
    if !rename.is_empty() {
        for e in entries.iter_mut() {
            for d in e.depends.iter_mut() {
                if let Some(to) = rename.get(d) {
                    *d = to.clone();
                }
            }
        }
    }

    let (named, owners) = name_sysdeps(entries, findings);
    out.sysdeps_named = named;
    out.sysdeps_owners = owners;
    tracing::info!(
        reader = "therock",
        merged = out.merged,
        records_sourced = out.records_sourced,
        binaries_attributed = out.binaries_attributed,
        sysdeps_named = out.sysdeps_named,
        "TheRock manifest joined"
    );
    Some(out)
}

/// FR-009: each renamed system library no record lists belongs to its
/// upstream library: the installed records of that name, when the tree has
/// them and they state one version (the SDK ships `zlib.pc` while its
/// library is `librocm_sysdeps_z`, which no name match reaches), else a
/// versionless component of that name (one per name).
///
/// Spec 1714: the upstream is the [`SYSDEPS_NAMES`] row for the stem, else
/// (FR-011) the file's own `third-party/sysdeps/linux/<name>/` build
/// directory (`EmbeddedPathFinding::sysdeps_dir`). The table wins because its
/// rows are the tree's record names, which the build directory is not always
/// (`dw` → `libdw`, built in `elfutils/`). The upstream contains the file
/// (FR-018), where spec 1705 gave the file a `dependsOn` edge to it. Returns
/// how many files were named, and each file's owners.
type SysdepsOwners = Vec<((String, String), Vec<String>)>;

fn name_sysdeps(entries: &mut Vec<PackageDbEntry>, findings: &BTreeMap<String, EmbeddedPathFinding>) -> (usize, SysdepsOwners) {
    let listed: BTreeSet<String> =
        entries.iter().filter(|e| is_record(e)).flat_map(|e| e.extra_source_paths.iter().cloned()).collect();
    let mut by_name: BTreeMap<&str, BTreeSet<(String, String)>> = BTreeMap::new();
    for e in entries.iter().filter(|e| is_record(e)) {
        by_name.entry(e.name.as_str()).or_default().insert((e.purl.as_str().to_string(), e.version.clone()));
    }
    let by_name: BTreeMap<String, BTreeSet<(String, String)>> =
        by_name.into_iter().map(|(k, v)| (k.to_string(), v)).collect();
    let mut added: BTreeMap<String, usize> = BTreeMap::new();
    let mut named = 0;
    let mut owners: SysdepsOwners = Vec::new();
    let mut new_entries: Vec<PackageDbEntry> = Vec::new();
    for e in entries.iter_mut() {
        if !is_file_level(e)
            || std::iter::once(&e.source_path).chain(&e.extra_source_paths).any(|p| listed.contains(p))
        {
            continue;
        }
        let Some(stem) = sysdeps_stem(&e.source_path) else { continue };
        let name: String = match SYSDEPS_NAMES.iter().find(|(x, _)| *x == stem) {
            Some(&(_, name)) => name.to_string(),
            None => match findings.get(&e.source_path).and_then(|f| f.sysdeps_dir.clone()) {
                Some(dir) => dir,
                None => continue,
            },
        };
        let key = (e.purl.as_str().to_string(), e.source_path.clone());
        if let Some(recs) = by_name.get(&name) {
            let versions: BTreeSet<&str> = recs.iter().map(|(_, v)| v.as_str()).collect();
            if versions.len() == 1 {
                owners.push((key, recs.iter().map(|(purl, _)| purl.clone()).collect()));
                named += 1;
            }
            continue;
        }
        let at = match added.get(&name) {
            Some(&k) => k,
            None => {
                let Ok(purl) = Purl::new(&format!("pkg:generic/{}", encode_purl_segment(&name))) else { continue };
                let mut c = super::entry(
                    purl,
                    name.clone(),
                    String::new(),
                    Path::new(&e.source_path),
                    Vec::new(),
                    {
                        let mut ann = BTreeMap::new();
                        waybill_common::types::vocab::set_source_mechanism(&mut ann, SYSDEPS_MECHANISM);
                        ann
                    },
                );
                c.sbom_tier = Some(waybill_common::types::vocab::SbomTier::Analyzed);
                new_entries.push(c);
                added.insert(name.clone(), new_entries.len() - 1);
                new_entries.len() - 1
            }
        };
        let path = e.source_path.clone();
        let target = new_entries[at].purl.as_str().to_string();
        if !new_entries[at].extra_source_paths.contains(&path) {
            new_entries[at].extra_source_paths.push(path);
        }
        owners.push((key, vec![target]));
        named += 1;
    }
    entries.extend(new_entries);
    (named, owners)
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;

    fn file(stem: &str) -> PackageDbEntry {
        let path = format!("/r/lib/rocm_sysdeps/lib/librocm_sysdeps_{stem}.so.1");
        let purl = Purl::new(&format!("pkg:generic/librocm_sysdeps_{stem}.so.1?file-sha256=00")).unwrap();
        super::super::entry(purl, String::new(), String::new(), Path::new(&path), Vec::new(), BTreeMap::new())
    }

    fn with_dir(stems_dirs: &[(&str, &str)]) -> BTreeMap<String, EmbeddedPathFinding> {
        stems_dirs
            .iter()
            .map(|(stem, dir)| {
                let f = EmbeddedPathFinding { sysdeps_dir: Some(dir.to_string()), ..Default::default() };
                (format!("/r/lib/rocm_sysdeps/lib/librocm_sysdeps_{stem}.so.1"), f)
            })
            .collect()
    }

    fn owner_of(owners: &SysdepsOwners, stem: &str) -> Option<Vec<String>> {
        owners.iter().find(|((p, _), _)| p.contains(&format!("librocm_sysdeps_{stem}."))).map(|(_, o)| o.clone())
    }

    /// Spec 1714 FR-011: the table first; the build directory only for a stem
    /// without a row; neither, nothing. The upstream owns the file (FR-018)
    /// and no edge is added.
    #[test]
    fn s1714_sysdeps_names_table_first_then_build_directory() {
        let mut entries = vec![file("dw"), file("asm"), file("bz2")];
        let findings = with_dir(&[("dw", "elfutils"), ("asm", "elfutils")]);
        let (named, owners) = name_sysdeps(&mut entries, &findings);
        assert_eq!(named, 2);
        assert_eq!(owner_of(&owners, "dw"), Some(vec!["pkg:generic/libdw".to_string()]), "the table's name wins");
        assert_eq!(owner_of(&owners, "asm"), Some(vec!["pkg:generic/elfutils".to_string()]));
        assert_eq!(owner_of(&owners, "bz2"), None, "no row and no build directory");
        assert!(entries.iter().all(|e| e.depends.is_empty()), "no edges");
        let made: Vec<&str> = entries.iter().filter(|e| mechanism(e) == Some(SYSDEPS_MECHANISM)).map(|e| e.name.as_str()).collect();
        assert_eq!(made, ["libdw", "elfutils"]);
    }

    /// Records of the upstream's name in one version own the file.
    #[test]
    fn s1714_sysdeps_records_own_the_file() {
        let rec = |v: &str| {
            let mut e = super::super::entry(
                Purl::new(&format!("pkg:generic/elfutils@{v}")).unwrap(),
                "elfutils".into(),
                v.into(),
                Path::new("/r/lib/pkgconfig/elfutils.pc"),
                Vec::new(),
                BTreeMap::from([("waybill:source-mechanism".to_string(), serde_json::json!("pkg-config"))]),
            );
            e.version = v.into();
            e
        };
        let mut entries = vec![file("asm"), rec("0.192")];
        let (_, owners) = name_sysdeps(&mut entries, &with_dir(&[("asm", "elfutils")]));
        assert_eq!(owner_of(&owners, "asm"), Some(vec!["pkg:generic/elfutils@0.192".to_string()]));
        let mut entries = vec![file("asm"), rec("0.192"), rec("0.193")];
        let (named, owners) = name_sysdeps(&mut entries, &with_dir(&[("asm", "elfutils")]));
        assert_eq!((named, owners.len()), (0, 0), "two versions: no owner");
    }

    #[test]
    fn s1705_sysdeps_stem_reads_the_rename() {
        assert_eq!(sysdeps_stem("/x/lib/rocm_sysdeps/lib/librocm_sysdeps_z.so.1"), Some("z"));
        assert_eq!(sysdeps_stem("/x/lib/rocm_sysdeps/lib/librocm_sysdeps_va-drm.so.2.2200.0"), Some("va-drm"));
        assert_eq!(sysdeps_stem("/x/lib/rocm_sysdeps/lib/librocm_sysdeps_bz2.so"), Some("bz2"));
        assert_eq!(sysdeps_stem("/x/lib/librocm_sysdeps_z.so.1"), None, "not under rocm_sysdeps/lib");
        assert_eq!(sysdeps_stem("/x/lib/rocm_sysdeps/lib/libz.so.1"), None);
    }

    #[test]
    fn s1705_the_sysdeps_table_is_sorted_and_unique() {
        let stems: Vec<&str> = SYSDEPS_NAMES.iter().map(|(x, _)| *x).collect();
        let mut sorted = stems.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(stems, sorted);
        assert_eq!(SYSDEPS_NAMES.len(), 23, "the 23 measured in the SDK");
    }
}
