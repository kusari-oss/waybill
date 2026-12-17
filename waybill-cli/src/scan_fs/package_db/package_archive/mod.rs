//! Spec 1970 (#2008): a cached `.gem` or `.crate` is the package it holds.
//!
//! Both are tar files, so the archive descent (spec 1683) would open them and
//! scan their contents as a project: a gem's own gemspec became a versionless
//! main module, a crate's own `Cargo.lock` added its development dependencies.
//! These catalogers read the archive's metadata instead, report one package,
//! and claim the archive so binary discovery neither lists it as a `file`
//! component nor opens it. An archive whose metadata cannot be read is not
//! claimed, and is opened as before.
//!
//! Their reach is binary discovery's, except dot-directories other than
//! Ruby's gem homes: the shared walker skips more directories by default than
//! discovery does, so the catalogers descend into the difference
//! ([`widened_dirs`]).

pub(crate) mod crate_;
pub(crate) mod gem;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use waybill_common::types::license::SpdxExpression;
use waybill_common::types::purl::Purl;
use waybill_common::types::vocab::{EvidenceKind, SbomTier};

use crate::scan_fs::catalog::{CatalogContext, CatalogOutput, PathClaims};
use crate::scan_fs::package_db::PackageDbEntry;
use crate::scan_fs::walk_registry::{globset_from_patterns, ReaderId, ReaderRegistration, SharedWalkerContext};

/// The most metadata read from one archive, decompressed (research R4: the
/// largest measured is a 69,072-byte `Cargo.toml`).
pub(crate) const METADATA_LIMIT: u64 = 1 << 20;

/// What an archive's metadata says about its package.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Metadata {
    pub(crate) name: String,
    pub(crate) version: String,
    pub(crate) licenses: Vec<SpdxExpression>,
}

/// Why an archive was not read as a package. It is then opened as before.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Unread {
    NoMetadata,
    OverSizeLimit,
    Undecodable,
    Unparsable,
    NoNameOrVersion,
    Unreadable,
}

impl Unread {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Unread::NoMetadata => "no-metadata",
            Unread::OverSizeLimit => "over-size-limit",
            Unread::Undecodable => "undecodable",
            Unread::Unparsable => "unparsable",
            Unread::NoNameOrVersion => "no-name-or-version",
            Unread::Unreadable => "unreadable",
        }
    }
}

/// Directory names the shared walker skips by default and binary discovery
/// enters, other than dot-directories.
const WIDENED_NAMES: [&str; 7] = ["bower_components", "vendor", "dist", "build", "out", "coverage", "venv"];

/// The dot-directories Ruby installs gems under: `~/.gem`, `~/.local/share/gem`,
/// Bundler's `.bundle`, and the version managers' trees. Discovery enters
/// every dot-directory but `.git`, `.cargo` and `.venv`; entering all of them
/// here measured 5% slower on a tree with 20,000 files in one (research R12),
/// so a cached gem under any other dot-directory is opened as before.
const RUBY_GEM_HOMES: [&str; 6] = [".gem", ".local", ".rbenv", ".rvm", ".asdf", ".bundle"];

/// The directories these catalogers descend into although the shared walker
/// skips them by default.
pub(crate) fn widened_dirs() -> anyhow::Result<globset::GlobSet> {
    let names: Vec<&str> = WIDENED_NAMES.iter().chain(RUBY_GEM_HOMES.iter()).copied().collect();
    globset_from_patterns(&names)
}

/// The walker registration both catalogers share.
pub(crate) fn registration(
    id: ReaderId,
    pattern: &str,
    on_file: fn(&Path, &SharedWalkerContext<'_>),
) -> anyhow::Result<ReaderRegistration> {
    Ok(ReaderRegistration {
        reader_id: id,
        state: Some(Arc::new(Mutex::new(Vec::<PathBuf>::new()))),
        patterns: globset_from_patterns(&[pattern])?,
        on_file: Some(on_file),
        on_dir: None,
        descend_into: Some(widened_dirs()?.into()),
    })
}

/// Record one archive the walker found. A link is skipped, as discovery
/// skips one: the file it names is found on its own if it is in the tree.
pub(crate) fn record(path: &Path, ctx: &SharedWalkerContext<'_>, id: ReaderId) {
    if std::fs::symlink_metadata(path).map(|m| m.file_type().is_symlink()).unwrap_or(true) {
        return;
    }
    let Some(state) = ctx.state::<Mutex<Vec<PathBuf>>>(id) else {
        return;
    };
    let mut found = match state.lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    };
    found.push(path.to_path_buf());
}

/// Read every recorded archive: one entry and one claim for each whose
/// metadata reads, and a DEBUG line for each that does not.
pub(crate) fn finalize(
    ctx: &CatalogContext<'_>,
    registration: &ReaderRegistration,
    kind: EvidenceKind,
    read: fn(&Path) -> Result<Metadata, Unread>,
    purl: fn(&str, &str) -> Option<Purl>,
) -> CatalogOutput {
    let mut paths: Vec<PathBuf> = registration
        .state
        .as_ref()
        .and_then(|s| s.downcast_ref::<Mutex<Vec<PathBuf>>>())
        .map(|m| match m.lock() {
            Ok(guard) => guard.clone(),
            Err(poisoned) => poisoned.into_inner().clone(),
        })
        .unwrap_or_default();
    paths.sort();
    paths.dedup();
    paths.retain(|p| !ctx.imported_claims.holds(p));

    let mut entries = Vec::new();
    let mut claims = PathClaims::default();
    for path in paths {
        let read_entry = read(&path).and_then(|m| {
            let purl = purl(&m.name, &m.version).ok_or(Unread::NoNameOrVersion)?;
            let digests = crate::scan_fs::binary::digest_file(&path).map_err(|_| Unread::Unreadable)?;
            Ok(entry(&path, m, purl, digests.hashes(), kind))
        });
        match read_entry {
            Ok(entry) => {
                #[cfg(unix)]
                if let Ok(meta) = std::fs::metadata(&path) {
                    use std::os::unix::fs::MetadataExt;
                    claims.inodes.insert((meta.dev(), meta.ino()));
                }
                claims.paths.insert(path);
                entries.push(entry);
            }
            Err(reason) => tracing::debug!(
                target: "waybill::package_archive",
                path = %path.display(),
                reason = reason.as_str(),
                "package archive not read; it is opened as an archive",
            ),
        }
    }
    CatalogOutput::from_entries(entries).with_claims(claims)
}

fn entry(
    path: &Path,
    metadata: Metadata,
    purl: Purl,
    hashes: Vec<waybill_common::types::hash::ContentHash>,
    kind: EvidenceKind,
) -> PackageDbEntry {
    PackageDbEntry {
        extra_source_paths: Vec::new(),
        depends_ecosystem: None,
        build_inclusion: None,
        purl,
        name: metadata.name,
        version: metadata.version,
        arch: None,
        source_path: path.to_string_lossy().into_owned(),
        depends: Vec::new(),
        maintainer: None,
        licenses: metadata.licenses,
        lifecycle_scope: None,
        requirement_ranges: Vec::new(),
        source_type: None,
        buildinfo_status: None,
        evidence_kind: Some(kind),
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
        hashes,
        sbom_tier: Some(SbomTier::Analyzed),
        shade_relocation: None,
        extra_annotations: Default::default(),
        binary_role: None,
    }
}

/// Read one member's bytes, at most [`METADATA_LIMIT`].
pub(crate) fn read_capped(mut reader: impl std::io::Read) -> Result<Vec<u8>, Unread> {
    use std::io::Read;
    let mut bytes = Vec::new();
    reader.by_ref().take(METADATA_LIMIT + 1).read_to_end(&mut bytes).map_err(|_| Unread::Undecodable)?;
    if bytes.len() as u64 > METADATA_LIMIT {
        return Err(Unread::OverSizeLimit);
    }
    Ok(bytes)
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;
    use crate::scan_fs::package_db::project_roots::should_skip_default_descent;

    /// Research R2, R12: the catalogers enter the directories the shared
    /// walker skips and binary discovery enters, except the dot-directories
    /// that are not Ruby's gem homes.
    #[test]
    fn s1970_widened_dirs_are_the_walkers_skips_discovery_enters() {
        let set = widened_dirs().unwrap();
        let names = [
            "node_modules", "bower_components", "vendor", "target", "dist", "build", "out", "coverage",
            "__pycache__", "venv", ".git", ".cargo", ".venv", ".gem", ".bundle", ".local", ".rbenv", ".rvm", ".asdf",
            ".github", ".cache", ".npm", ".gradle", "src", "lib", "cache",
        ];
        for n in names {
            let difference = should_skip_default_descent(n) && !crate::scan_fs::binary::DISCOVERY_SKIPPED_DIRS.contains(&n);
            let expected = difference && (!n.starts_with('.') || RUBY_GEM_HOMES.contains(&n));
            assert_eq!(set.is_match(n), expected, "{n}");
        }
        for n in WIDENED_NAMES.iter().chain(RUBY_GEM_HOMES.iter()) {
            assert!(should_skip_default_descent(n) && !crate::scan_fs::binary::DISCOVERY_SKIPPED_DIRS.contains(n), "{n}");
        }
    }

    #[test]
    fn s1970_a_member_over_the_limit_is_not_read() {
        let big = vec![b'a'; (METADATA_LIMIT + 1) as usize];
        assert_eq!(read_capped(&big[..]), Err(Unread::OverSizeLimit));
        let fits = vec![b'a'; METADATA_LIMIT as usize];
        assert_eq!(read_capped(&fits[..]).unwrap().len(), METADATA_LIMIT as usize);
    }
}
