//! Spec 1713 (research R2, R7): attach each `<P>/share/doc/<name>/`
//! directory's licences to the one package of that name with files under
//! `<P>`, and report every licence file not attached.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use waybill_common::types::license::SpdxExpression;

use super::text::{classify, FileLicence};
use super::{LicenceFile, ANN_LICENCE_FILES, LICENCE_SOURCES_KEY};
use crate::scan_fs::package_db::PackageDbEntry;

/// Why a licence file was not attached (C264).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Unattached {
    NoComponent,
    SeveralComponents,
    NotInAPackageDirectory,
    AlreadyLicensed,
    Unread(super::text::Unread),
}

impl Unattached {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::NoComponent => "no-component",
            Self::SeveralComponents => "several-components",
            Self::NotInAPackageDirectory => "not-in-a-package-directory",
            Self::AlreadyLicensed => "already-licensed",
            Self::Unread(u) => u.as_str(),
        }
    }
}

/// Homebrew's part of C264 (FR-012).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct HomebrewCoverage {
    /// Formula sources read.
    pub(crate) read: usize,
    /// Of those, with no `license` stanza.
    pub(crate) absent: usize,
    /// `(formula, reason)`, for a stanza not read.
    pub(crate) unread: Vec<(String, &'static str)>,
}

/// C264's value (research R7).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Coverage {
    /// Directories whose licences were attached.
    pub(crate) attached: usize,
    /// `(path, reason)` for every licence file not attached.
    pub(crate) unattributed: Vec<(String, Unattached)>,
    /// `None` when no formula source was read.
    pub(crate) homebrew: Option<HomebrewCoverage>,
}

impl Coverage {
    /// Nothing to report: no licence file found, no formula read.
    pub(crate) fn is_empty(&self) -> bool {
        self.attached == 0 && self.unattributed.is_empty() && self.homebrew.is_none()
    }

    /// Adds `other`, a sub-scan's coverage with its paths already moved.
    pub(crate) fn merge(&mut self, other: Coverage) {
        self.attached += other.attached;
        self.unattributed.extend(other.unattributed);
        if let Some(h) = other.homebrew {
            let mine = self.homebrew.get_or_insert_with(HomebrewCoverage::default);
            mine.read += h.read;
            mine.absent += h.absent;
            mine.unread.extend(h.unread);
        }
    }

    /// The C264 string: sorted keys, sorted lists. `None` when empty (FR-016).
    pub(crate) fn wire(&self) -> Option<String> {
        if self.is_empty() {
            return None;
        }
        let mut unattributed = self.unattributed.clone();
        unattributed.sort();
        let mut v = serde_json::Map::new();
        v.insert("attached".into(), serde_json::json!(self.attached));
        if let Some(h) = &self.homebrew {
            let mut unread = h.unread.clone();
            unread.sort();
            let mut hb = serde_json::Map::new();
            hb.insert("absent".into(), serde_json::json!(h.absent));
            hb.insert("read".into(), serde_json::json!(h.read));
            if !unread.is_empty() {
                hb.insert(
                    "unread".into(),
                    serde_json::Value::Array(
                        unread.iter().map(|(f, r)| serde_json::json!({"formula": f, "reason": r})).collect(),
                    ),
                );
            }
            v.insert("homebrew".into(), serde_json::Value::Object(hb));
        }
        v.insert(
            "unattributed".into(),
            serde_json::Value::Array(
                unattributed.iter().map(|(p, r)| serde_json::json!({"path": p, "reason": r.as_str()})).collect(),
            ),
        );
        Some(serde_json::Value::Object(v).to_string())
    }
}

/// A path an entry records, scan-root relative and `/`-separated.
fn rel(path: &str, root: &Path) -> String {
    let p = Path::new(path);
    let p = p.strip_prefix(root).unwrap_or(p);
    p.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/")
}

/// A package component: not a file-level component (binary, static
/// library, archive, device code).
fn is_package(e: &PackageDbEntry) -> bool {
    !e.purl.as_str().contains("?file-sha256=")
}

/// A PURL without its version (or qualifiers): `pkg:generic/hip@7.14` and a
/// versionless `pkg:generic/hip` from a `find_package(hip)` are one package
/// before the deduplicator merges them.
fn identity(purl: &str) -> &str {
    let end = purl.find(['@', '?', '#']).unwrap_or(purl.len());
    &purl[..end]
}

fn under_prefix(e: &PackageDbEntry, prefix: &str, root: &Path) -> bool {
    if prefix.is_empty() {
        return true;
    }
    let want = format!("{prefix}/");
    std::iter::once(&e.source_path).chain(e.extra_source_paths.iter()).any(|p| rel(p, root).starts_with(&want))
}

/// Research R2 and R3: the join. Returns C264's file part.
pub(crate) fn attach(entries: &mut [PackageDbEntry], files: Vec<LicenceFile>, root: &Path) -> Coverage {
    let mut cov = Coverage::default();
    let mut dirs: BTreeMap<(String, String), Vec<LicenceFile>> = BTreeMap::new();
    for f in files {
        match f.name.clone() {
            Some(name) => dirs.entry((f.prefix.clone(), name)).or_default().push(f),
            None => cov.unattributed.push((f.path, Unattached::NotInAPackageDirectory)),
        }
    }
    for ((prefix, name), files) in dirs {
        let candidates: Vec<usize> = entries
            .iter()
            .enumerate()
            .filter(|(_, e)| is_package(e) && e.name.eq_ignore_ascii_case(&name) && under_prefix(e, &prefix, root))
            .map(|(i, _)| i)
            .collect();
        // One package: one identity, and at most one stated version (a
        // versionless reference to it merges into the versioned record).
        let identities: BTreeSet<&str> = candidates.iter().map(|&i| identity(entries[i].purl.as_str())).collect();
        let versions: BTreeSet<&str> =
            candidates.iter().map(|&i| entries[i].version.as_str()).filter(|v| !v.is_empty()).collect();
        let reason = match (identities.len(), versions.len()) {
            (0, _) => Some(Unattached::NoComponent),
            (1, 0 | 1) if candidates.iter().any(|&i| !entries[i].licenses.is_empty()) => Some(Unattached::AlreadyLicensed),
            (1, 0 | 1) => None,
            _ => Some(Unattached::SeveralComponents),
        };
        if let Some(r) = reason {
            cov.unattributed.extend(files.into_iter().map(|f| (f.path, r)));
            continue;
        }
        let mut licences: Vec<SpdxExpression> = Vec::new();
        let mut sources = serde_json::Map::new();
        let mut paths: BTreeSet<String> = BTreeSet::new();
        for f in files {
            let bytes = match f.content {
                Ok(b) => b,
                Err(u) => {
                    cov.unattributed.push((f.path, Unattached::Unread(u)));
                    continue;
                }
            };
            match classify(&bytes) {
                FileLicence::Unread(u) => cov.unattributed.push((f.path, Unattached::Unread(u))),
                FileLicence::Stated(stated) => {
                    for expr in stated {
                        sources.entry(expr.as_str().to_string()).or_insert_with(|| serde_json::json!({"path": f.path}));
                        if !licences.contains(&expr) {
                            licences.push(expr);
                        }
                    }
                    paths.insert(f.path);
                }
                FileLicence::Text { reference, text } => {
                    let Ok(expr) = SpdxExpression::try_canonical(&reference) else {
                        cov.unattributed.push((f.path, Unattached::Unread(super::text::Unread::Unreadable)));
                        continue;
                    };
                    sources.entry(reference).or_insert_with(|| serde_json::json!({"path": f.path, "text": text}));
                    if !licences.contains(&expr) {
                        licences.push(expr);
                    }
                    paths.insert(f.path);
                }
            }
        }
        if licences.is_empty() {
            continue;
        }
        cov.attached += 1;
        let paths = serde_json::Value::Array(paths.into_iter().map(serde_json::Value::String).collect());
        for i in candidates {
            let e = &mut entries[i];
            e.licenses = licences.clone();
            e.extra_annotations.insert(ANN_LICENCE_FILES.to_string(), paths.clone());
            e.extra_annotations.insert(LICENCE_SOURCES_KEY.to_string(), serde_json::Value::Object(sources.clone()));
        }
    }
    cov
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;
    use waybill_common::types::purl::Purl;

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

    fn file(path: &str, bytes: &[u8]) -> LicenceFile {
        let (prefix, name) = super::super::placement(Path::new(path)).unwrap();
        LicenceFile { path: path.into(), prefix: prefix.join("/"), name, content: Ok(bytes.to_vec()) }
    }

    const ROOT: &str = "/r";

    #[test]
    fn exactly_one_purl_attaches_and_marks_every_entry_of_it() {
        let mut es = vec![
            entry("a", "pkg:generic/a@1", "/r/lib/cmake/a/a-config-version.cmake"),
            entry("a", "pkg:generic/a@1", "/r/lib/pkgconfig/a.pc"),
        ];
        let cov = attach(&mut es, vec![file("share/doc/a/LICENSE", b"text a\n")], Path::new(ROOT));
        assert_eq!(cov.attached, 1);
        assert!(cov.unattributed.is_empty());
        for e in &es {
            assert_eq!(e.licenses.len(), 1);
            assert!(e.licenses[0].as_str().starts_with("LicenseRef-"));
            assert_eq!(e.extra_annotations[ANN_LICENCE_FILES], serde_json::json!(["share/doc/a/LICENSE"]));
        }
    }

    #[test]
    fn none_several_case_prefix_and_already() {
        let mut es = vec![
            entry("dup", "pkg:generic/dup@1", "/r/lib/cmake/dup/x.cmake"),
            entry("dup", "pkg:pypi/dup@2", "/r/usr/lib/python3/site-packages/dup-2.dist-info/METADATA"),
            entry("mxdatagenerator", "pkg:generic/mxdatagenerator@0.1.0", "/r/lib/cmake/mxDataGenerator/x.cmake"),
            entry("z", "pkg:generic/z@2", "/r/lib/sysdeps/lib/pkgconfig/z.pc"),
            entry("z", "pkg:pypi/z@1", "/r/usr/lib/python3/site-packages/z-1.dist-info/METADATA"),
            // As the SDK's `rocm-smi-lib`/`rocm_smi`: only letter case is ignored.
            entry("rocm_smi", "pkg:generic/rocm_smi@1", "/r/lib/cmake/rocm_smi/x.cmake"),
        ];
        let mut lic = entry("pkg", "pkg:pypi/pkg@1", "/r/usr/lib/python3/site-packages/pkg-1.dist-info/METADATA");
        lic.licenses = vec![SpdxExpression::try_canonical("MIT").unwrap()];
        es.push(lic);
        let files = vec![
            file("share/doc/proj/LICENSE", b"p"),
            file("share/doc/dup/LICENSE", b"d"),
            file("share/doc/mxDataGenerator/LICENSE.md", b"m"),
            file("lib/sysdeps/share/doc/z/COPYING", b"z"),
            file("share/doc/pkg/LICENSE", b"k"),
            file("share/doc/NOTICES.txt", b"n"),
            file("share/doc/rocm-smi/LICENSE.md", b"r"),
        ];
        let cov = attach(&mut es, files, Path::new(ROOT));
        assert_eq!(cov.attached, 2, "mxDataGenerator by case, z inside its prefix");
        let reasons: BTreeMap<&str, &str> = cov.unattributed.iter().map(|(p, r)| (p.as_str(), r.as_str())).collect();
        assert_eq!(reasons["share/doc/proj/LICENSE"], "no-component");
        assert_eq!(reasons["share/doc/dup/LICENSE"], "several-components");
        assert_eq!(reasons["share/doc/pkg/LICENSE"], "already-licensed");
        assert_eq!(reasons["share/doc/NOTICES.txt"], "not-in-a-package-directory");
        assert_eq!(reasons["share/doc/rocm-smi/LICENSE.md"], "no-component", "no fuzzy matching (FR-003)");
        assert!(es[3].licenses.len() == 1 && es[4].licenses.is_empty(), "only the package under the prefix");
        assert_eq!(es[6].licenses, vec![SpdxExpression::try_canonical("MIT").unwrap()], "FR-008");
    }

    #[test]
    fn identical_texts_give_one_reference_and_paths_are_ordered() {
        let mut es = vec![entry("a", "pkg:generic/a@1", "/r/x")];
        let files = vec![file("share/doc/a/NOTICE", b"same"), file("share/doc/a/LICENSE", b"same")];
        attach(&mut es, files, Path::new(ROOT));
        assert_eq!(es[0].licenses.len(), 1);
        assert_eq!(es[0].extra_annotations[ANN_LICENCE_FILES], serde_json::json!(["share/doc/a/LICENSE", "share/doc/a/NOTICE"]));
    }

    /// A versionless `find_package` reference and the versioned record are
    /// one package (they merge later); two versions are two.
    #[test]
    fn a_versionless_reference_is_the_same_package() {
        let mut v = entry("hip", "pkg:generic/hip@7.14", "/r/lib/cmake/hip/hip-config-version.cmake");
        v.version = "7.14".into();
        let reference = entry("hip", "pkg:generic/hip", "/r/lib/cmake/x/CMakeLists.txt");
        let mut es = vec![v, reference];
        let cov = attach(&mut es, vec![file("share/doc/hip/LICENSE.md", b"h")], Path::new(ROOT));
        assert_eq!(cov.attached, 1, "{cov:?}");
        assert!(es.iter().all(|e| e.licenses.len() == 1));
        let mut a = entry("x", "pkg:generic/x@1", "/r/a");
        a.version = "1".into();
        let mut b = entry("x", "pkg:generic/x@2", "/r/b");
        b.version = "2".into();
        let mut es = vec![a, b];
        let cov = attach(&mut es, vec![file("share/doc/x/LICENSE", b"x")], Path::new(ROOT));
        assert_eq!(cov.unattributed[0].1, Unattached::SeveralComponents);
    }

    #[test]
    fn file_level_components_are_not_candidates() {
        let mut es = vec![entry("a", "pkg:generic/a?file-sha256=00", "/r/lib/liba.so")];
        let cov = attach(&mut es, vec![file("share/doc/a/LICENSE", b"t")], Path::new(ROOT));
        assert_eq!(cov.unattributed[0].1, Unattached::NoComponent);
    }

    #[test]
    fn wire_is_absent_when_empty_and_sorted_otherwise() {
        assert_eq!(Coverage::default().wire(), None);
        let cov = Coverage {
            attached: 1,
            unattributed: vec![("b".into(), Unattached::NoComponent), ("a".into(), Unattached::AlreadyLicensed)],
            homebrew: None,
        };
        assert_eq!(
            cov.wire().unwrap(),
            r#"{"attached":1,"unattributed":[{"path":"a","reason":"already-licensed"},{"path":"b","reason":"no-component"}]}"#
        );
    }
}
