//! Spec 1713 (#1900): licence files an installed package ships in
//! `<P>/share/doc/<name>/`, CMake's `DOCDIR` (`DATAROOTDIR/doc/PROJECT_NAME`).
//!
//! This cataloger only collects the files. Attaching them to packages is a
//! join in `scan_path` ([`attach`]), after installed-library resolution:
//! the CMake and pkg-config records that most of them belong to are entries
//! only from then on (research R2).

pub(crate) mod attach;
pub(crate) mod known;
pub(crate) mod text;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use crate::scan_fs::catalog::facts::{FactDecl, Rule};
use crate::scan_fs::walk_registry::{globset_from_patterns_case_insensitive, ReaderId, ReaderRegistration, SharedWalkerContext};

/// C263: the licence files that gave a component its declared licences
/// (component scope, a JSON array of root-relative paths). SPDX 2.3 and
/// SPDX 3 carry it as an annotation; CycloneDX carries the same paths in
/// each licence's native `url`.
pub(crate) const ANN_LICENCE_FILES: &str = "waybill:licence-files";
/// C264: what was found and not attached, and Homebrew's counts.
pub(crate) const ANN_LICENCE_COVERAGE: &str = "waybill:licence-coverage";
/// Internal: each licence this feature added, keyed by its expression:
/// `{"MIT": {"path": …}, "LicenseRef-…": {"path": …, "text": …}}`. The
/// emitters read it for CycloneDX `url`/`text` and the SPDX extracted
/// texts. Never emitted (`root_selector::is_internal_emission_key`).
pub(crate) const LICENCE_SOURCES_KEY: &str = "waybill:licence-sources";

/// Spec 1713 (FR-005): the text of every text licence this feature added,
/// by reference, over `components`. The SPDX emitters write it where they
/// would otherwise write milestone 153's placeholder.
pub(crate) fn texts(components: &[waybill_common::resolution::ResolvedComponent]) -> std::collections::BTreeMap<String, String> {
    let mut out = std::collections::BTreeMap::new();
    for c in components {
        let Some(sources) = c.extra_annotations.get(LICENCE_SOURCES_KEY).and_then(|v| v.as_object()) else { continue };
        for (reference, source) in sources {
            if let Some(text) = source.get("text").and_then(|v| v.as_str()) {
                out.entry(reference.clone()).or_insert_with(|| text.to_string());
            }
        }
    }
    out
}

/// One licence-named file under `share/doc`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LicenceFile {
    /// Scan-root relative, `/`-separated.
    pub(crate) path: String,
    /// `<P>` in `<P>/share/doc/<name>/`, scan-root relative; empty at the root.
    pub(crate) prefix: String,
    /// `<name>`; `None` for a file directly under `share/doc`.
    pub(crate) name: Option<String>,
    pub(crate) content: Result<Vec<u8>, text::Unread>,
}

/// Internal fact: every licence file found and not claimed by an OS
/// package, sorted by path.
pub(crate) static FILES: FactDecl<Vec<LicenceFile>> = FactDecl { id: "licence-files", rule: Rule::KeepFirst, to_json: None };

/// Spec 1977 (#2050): one licence file directly under the scan root, as
/// classified (`text::classify`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RootLicenceFile {
    /// Its name: it is directly under the scan root.
    pub(crate) path: String,
    pub(crate) licence: text::FileLicence,
}

/// Internal fact: the scan root's licence files, sorted by name.
pub(crate) static ROOT_FILES: FactDecl<Vec<RootLicenceFile>> =
    FactDecl { id: "licence-files-root", rule: Rule::KeepFirst, to_json: None };

/// Spec 1977: [`ROOT_FILES`] carried to the command passes, where
/// `pass:repository-subject` reads it. No rows; the scan's own only.
pub(crate) static ROOT_LICENCES_DOC: crate::scan_fs::catalog::facts::DocumentFact<Vec<RootLicenceFile>> =
    crate::scan_fs::catalog::facts::DocumentFact {
        id: "licence-files-root",
        keys: &[],
        rows: |_| Vec::new(),
        across: crate::scan_fs::catalog::facts::Across::ParentOnly,
        rebase: None,
    };

/// Spec 1977: a repository's own licence file names (spec 1713's, without
/// `NOTICE` and `copyright`, which state no licence of the repository).
fn is_root_licence_name(name: &str) -> bool {
    let upper = name.to_ascii_uppercase();
    ["LICENSE", "LICENCE", "COPYING"].iter().any(|p| upper.starts_with(p))
}

/// The scan root's licence files: directly under `root`, not claimed by
/// an OS package, read and classified.
pub(crate) fn collect_root(paths: &BTreeSet<PathBuf>, root: &Path, os_claims: &crate::scan_fs::catalog::PathClaims) -> Vec<RootLicenceFile> {
    let mut out = Vec::new();
    for path in paths {
        let Ok(rel) = path.strip_prefix(root) else { continue };
        let mut parts = rel.components();
        let (Some(only), None) = (parts.next(), parts.next()) else { continue };
        let name = only.as_os_str().to_string_lossy().into_owned();
        if !is_root_licence_name(&name) || !path.is_file() {
            continue;
        }
        if crate::scan_fs::binary::is_path_claimed(
            path,
            &os_claims.paths,
            #[cfg(unix)]
            &os_claims.inodes,
        ) {
            continue;
        }
        let licence = match read_capped(path) {
            Ok(bytes) => text::classify(&bytes),
            Err(u) => text::FileLicence::Unread(u),
        };
        out.push(RootLicenceFile { path: name, licence });
    }
    out.sort_by(|a, b| a.path.cmp(&b.path));
    out
}

/// A file name the TR and CMake installs use for licences.
fn is_licence_name(name: &str) -> bool {
    let upper = name.to_ascii_uppercase();
    ["LICENSE", "LICENCE", "COPYING", "NOTICE"].iter().any(|p| upper.starts_with(p)) || name.eq_ignore_ascii_case("copyright")
}

/// `(prefix components, Some(name))` for `<P>/share/doc/<name>/<file>`,
/// `(prefix, None)` for `<P>/share/doc/<file>`.
fn placement(rel: &Path) -> Option<(Vec<String>, Option<String>)> {
    let parts: Vec<String> = rel.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
    let n = parts.len();
    if n >= 4 && parts[n - 4] == "share" && parts[n - 3] == "doc" {
        return Some((parts[..n - 4].to_vec(), Some(parts[n - 2].clone())));
    }
    if n >= 3 && parts[n - 3] == "share" && parts[n - 2] == "doc" {
        return Some((parts[..n - 3].to_vec(), None));
    }
    None
}

#[derive(Default)]
struct State {
    paths: BTreeSet<PathBuf>,
}

fn on_file(path: &Path, ctx: &SharedWalkerContext<'_>) {
    let Some(name) = path.file_name().and_then(|s| s.to_str()) else { return };
    if !is_licence_name(name) {
        return;
    }
    let Some(state) = ctx.state::<Mutex<State>>(ReaderId::LICENCE_FILES) else { return };
    let mut guard = match state.lock() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    };
    guard.paths.insert(path.to_path_buf());
}

fn registration() -> anyhow::Result<ReaderRegistration> {
    Ok(ReaderRegistration {
        reader_id: ReaderId::LICENCE_FILES,
        state: Some(Arc::new(Mutex::new(State::default()))),
        // The dispatcher matches base names; `collect` keeps only files in
        // `share/doc` or `share/doc/<name>/` (`placement`).
        patterns: globset_from_patterns_case_insensitive(&["LICENSE*", "LICENCE*", "COPYING*", "NOTICE*", "copyright"])?,
        on_file: Some(on_file),
        on_dir: None,
        descend_into: None,
    })
}

/// Reads one file, capped (research R6).
fn read_capped(path: &Path) -> Result<Vec<u8>, text::Unread> {
    match std::fs::metadata(path) {
        Ok(m) if m.len() > text::MAX_LICENCE_TEXT_BYTES as u64 => return Err(text::Unread::OverSizeLimit),
        Ok(_) => {}
        Err(_) => return Err(text::Unread::Unreadable),
    }
    std::fs::read(path).map_err(|_| text::Unread::Unreadable)
}

/// The files found, minus those an OS package database claims (FR-010),
/// compared as found and after resolving symlinks.
pub(crate) fn collect(paths: &BTreeSet<PathBuf>, root: &Path, os_claims: &crate::scan_fs::catalog::PathClaims) -> Vec<LicenceFile> {
    let mut out = Vec::new();
    for path in paths {
        let Ok(rel) = path.strip_prefix(root) else { continue };
        let Some((prefix, name)) = placement(rel) else { continue };
        if crate::scan_fs::binary::is_path_claimed(
            path,
            &os_claims.paths,
            #[cfg(unix)]
            &os_claims.inodes,
        ) {
            continue;
        }
        out.push(LicenceFile {
            path: rel.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/"),
            prefix: prefix.join("/"),
            name,
            content: read_capped(path),
        });
    }
    out.sort_by(|a, b| a.path.cmp(&b.path));
    out
}

/// Spec 1713: this reader as a cataloger.
pub(crate) struct LicenceFilesCataloger;

impl crate::scan_fs::catalog::Cataloger for LicenceFilesCataloger {
    fn tags(&self) -> &'static [crate::scan_fs::catalog::Tag] {
        use crate::scan_fs::catalog::Tag::{Ecosystem, Evidence, Tier};
        // As the binary tier: tagged `generic`, the packages it reaches, and
        // covering nothing, because it emits no entries.
        &[Ecosystem("generic"), Tier("deployed"), Evidence("file")]
    }

    fn id(&self) -> crate::scan_fs::catalog::CatalogerId {
        ReaderId::LICENCE_FILES
    }

    fn reads_claims(&self) -> bool {
        true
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
        let paths = registration
            .state
            .as_ref()
            .and_then(|s| s.downcast_ref::<Mutex<State>>())
            .map(|m| match m.lock() {
                Ok(mut g) => std::mem::take(&mut g.paths),
                Err(p) => std::mem::take(&mut p.into_inner().paths),
            })
            .unwrap_or_default();
        // Spec 1960 (clarification 5): a file an import claims is not
        // read, as an OS-claimed one is not.
        let mut paths = paths;
        paths.retain(|p| !ctx.imported_claims.holds(p));
        let files = collect(&paths, ctx.root, ctx.os_claims);
        let root_files = collect_root(&paths, ctx.root, ctx.os_claims);
        let mut out = crate::scan_fs::catalog::CatalogOutput::from_entries(Vec::new());
        if !files.is_empty() {
            out = out.with_fact(&FILES, files);
        }
        if !root_files.is_empty() {
            out = out.with_fact(&ROOT_FILES, root_files);
        }
        Ok(out)
    }
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;

    #[test]
    fn licence_names() {
        for n in ["LICENSE", "LICENSE.md", "License.txt", "licence", "COPYING", "COPYING.LESSER", "NOTICE", "NOTICES.txt", "copyright"] {
            assert!(is_licence_name(n), "{n}");
        }
        assert!(!is_licence_name("README.md"));
        assert!(!is_licence_name("AUTHORS"));
    }

    #[test]
    fn placements() {
        assert_eq!(placement(Path::new("share/doc/x/LICENSE")), Some((vec![], Some("x".into()))));
        assert_eq!(
            placement(Path::new("lib/sysdeps/share/doc/z/COPYING")),
            Some((vec!["lib".into(), "sysdeps".into()], Some("z".into())))
        );
        assert_eq!(placement(Path::new("share/doc/NOTICES.txt")), Some((vec![], None)));
        assert_eq!(placement(Path::new("share/doc/x/sub/LICENSE")), None, "only directly in share/doc/<name>/");
        assert_eq!(placement(Path::new("doc/x/LICENSE")), None);
    }
}
