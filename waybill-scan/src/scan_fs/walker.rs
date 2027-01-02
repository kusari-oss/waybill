//! Cross-platform directory walker used by both trace mode's post-exit
//! artifact scan and the standalone `sbom scan` subcommand.
//!
//! This module has no eBPF or OS-privileged dependencies — it is just
//! directory traversal + SHA-256 hashing. It runs unchanged on macOS,
//! Linux, and Windows.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use rayon::prelude::*;
use waybill_common::types::hash::ContentHash;

use crate::scan_fs::package_db::exclude_path::ExclusionSet;

/// File-extension allowlist. A path only becomes a hashing candidate if
/// its lowercased basename ends with one of these. Keeps the walker from
/// stream-hashing random logs and build intermediates.
pub const ARTIFACT_SUFFIXES: &[&str] = &[
    ".deb", ".udeb", ".crate", ".whl", ".tar.gz", ".tgz", ".tar.bz2", ".tar.xz",
    ".jar", ".war", ".aar", ".gem", ".zip", ".egg",
];

/// Default upper bound on per-file hashing. 256 MB covers the largest
/// realistic package artifact (fat Rust crates, monolithic .jars, Debian
/// kernel packages) while keeping a bounded worst-case stall.
pub const DEFAULT_SIZE_CAP_BYTES: u64 = 256 * 1024 * 1024;

/// A single artifact the walker found: absolute path, size on disk,
/// SHA-256 content hash, and file modification time.
///
/// `hash` is `None` when the file is larger than the walker's size cap.
/// The cap bounds hashing only: such an artifact is still returned, so
/// callers that identify packages from the path (wheel, `.deb`, `.crate`
/// filenames) still see it (#1528).
#[allow(dead_code)] // size + mtime are diagnostic fields populated for downstream use; not consumed by the current trace flow.
#[derive(Clone, Debug)]
pub struct HashedArtifact {
    pub path: PathBuf,
    pub size: u64,
    pub hash: Option<ContentHash>,
    /// Spec 1712 (#1905): the same file's SHA-512, from the same read;
    /// `None` exactly when `hash` is. Read only by `sbom scan`.
    pub sha512: Option<ContentHash>,
    pub mtime: SystemTime,
}

/// Walk `root` recursively for files matching [`ARTIFACT_SUFFIXES`] and
/// stream-hash each one. Symlinks are intentionally not followed to avoid
/// escaping the scan scope.
///
/// * `since` — if `Some(t)`, skip any file whose mtime precedes `t`.
///   Used by the post-trace artifact scan to ignore pre-existing files
///   on disk. `None` returns every matching file.
/// * `size_cap` — files larger than this are returned without a hash.
pub fn walk_and_hash(
    root: &Path,
    since: Option<SystemTime>,
    size_cap: u64,
    exclude: &ExclusionSet,
) -> Vec<HashedArtifact> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    walk(root, root, exclude, &mut candidates);

    // Parallel per-file hashing via rayon. `.par_iter().filter_map(...).collect()`
    // preserves input order because `candidates` is an indexed source
    // (Vec) — rayon's ordered collect from indexed sources emits in the
    // sequential order, so the emitted SBOM stays byte-identical to the
    // pre-parallel path. Verified locally via cargo test --workspace.
    let out: Vec<HashedArtifact> = candidates
        .par_iter()
        .filter_map(|path| {
            let name = path.file_name().and_then(|s| s.to_str())?;
            let lc = name.to_ascii_lowercase();
            if !ARTIFACT_SUFFIXES.iter().any(|s| lc.ends_with(s)) {
                return None;
            }
            let meta = path.metadata().ok()?;
            let mtime = meta.modified().ok()?;
            if let Some(t) = since {
                if mtime < t {
                    return None;
                }
            }
            if meta.len() > size_cap {
                tracing::debug!(
                    target: "waybill::scan_fs::walker",
                    path = %path.display(),
                    size = meta.len(),
                    size_cap,
                    "walk_and_hash: artifact exceeds the size cap; not hashing it"
                );
                return Some(HashedArtifact {
                    path: path.clone(),
                    size: meta.len(),
                    hash: None,
                    sha512: None,
                    mtime,
                });
            }
            // The size cap was checked above; both digests in one read.
            let digests = match crate::scan_fs::binary::digest_file(path) {
                Ok(d) => d,
                Err(e) => {
                    tracing::debug!(target: "waybill::scan_fs::walker", path = %path.display(), error = %e, "hash failed");
                    return None;
                }
            };
            let sha512 = ContentHash::with_algorithm(waybill_common::types::hash::HashAlgorithm::Sha512, &digests.sha512).ok();
            let hash = match ContentHash::sha256(&digests.sha256) {
                Ok(h) => h,
                Err(e) => {
                    tracing::debug!(target: "waybill::scan_fs::walker", error = %e, "invalid sha256 hex");
                    return None;
                }
            };
            Some(HashedArtifact {
                path: path.clone(),
                size: meta.len(),
                hash: Some(hash),
                sha512,
                mtime,
            })
        })
        .collect();
    out
}

// SAFETY (milestone-054 walker audit): symlink-loop protection
// comes from `entry.file_type()` (lstat-equivalent — does NOT
// dereference symlinks). `ft.is_dir()` is false for any symlinked
// directory, so the walker physically cannot follow a symlink loop.
// No visited-set or depth-limit needed; the lstat skip is the
// invariant. Per FR-001 audit rubric option (b).
/// #1627: a directory `--exclude-path` matches is not descended, as in
/// the shared walker (`walk_registry/walker.rs`).
fn walk(root: &Path, dir: &Path, exclude: &ExclusionSet, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        let Ok(ft) = entry.file_type() else { continue };
        if ft.is_file() {
            out.push(p);
        } else if ft.is_dir() {
            if !exclude.is_empty() {
                if let Ok(rel) = p.strip_prefix(root) {
                    if exclude.matches(&rel.to_string_lossy()) {
                        continue;
                    }
                }
            }
            walk(root, &p, exclude, out);
        }
        // Symlinks are intentionally skipped.
    }
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;

    /// #1627: `--exclude-path` reaches the archive walker. A literal entry
    /// is anchored at the root; a pattern matches at any depth. Archives
    /// outside excluded directories are still found.
    #[test]
    fn excluded_directories_are_not_walked() {
        let dir = tempfile::tempdir().expect("tempdir");
        let r = dir.path();
        for rel in ["keep/a.crate", "specs/x/b.deb", "deep/skipme/c.whl", "keep/skipme-not/d.tgz"] {
            let p = r.join(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(&p, b"bytes").unwrap();
        }
        let exclude = ExclusionSet::from_iter(["specs", "**/skipme"]).unwrap();
        let mut names: Vec<String> = walk_and_hash(r, None, 1024, &exclude)
            .iter()
            .map(|a| a.path.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        names.sort();
        assert_eq!(names, ["a.crate", "d.tgz"]);
        let all = walk_and_hash(r, None, 1024, &ExclusionSet::new_empty());
        assert_eq!(all.len(), 4, "control: without exclusions every archive is found");
    }

    #[test]
    fn picks_up_matching_suffixes_only() {
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::write(dir.path().join("serde-1.0.0.crate"), b"crate-bytes").unwrap();
        std::fs::write(dir.path().join("jq_1.6_arm64.deb"), b"deb-bytes").unwrap();
        std::fs::write(dir.path().join("notes.txt"), b"ignored").unwrap();

        let out = walk_and_hash(dir.path(), None, 1024, &ExclusionSet::new_empty());
        assert_eq!(out.len(), 2, "expected 2 artifacts, got {out:?}");
        let names: Vec<String> = out
            .iter()
            .map(|a| a.path.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert!(names.contains(&"serde-1.0.0.crate".to_string()));
        assert!(names.contains(&"jq_1.6_arm64.deb".to_string()));
    }

    #[test]
    fn hashes_match_content() {
        let dir = tempfile::tempdir().expect("tempdir");
        let p = dir.path().join("x-1.0.0.crate");
        std::fs::write(&p, b"abc").unwrap();
        // Known SHA-256 of "abc"
        let expected = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

        let out = walk_and_hash(dir.path(), None, 1024, &ExclusionSet::new_empty());
        assert_eq!(out.len(), 1);
        // ContentHash renders as a hex-encoded digest in its Display;
        // we compare via its underlying string representation.
        let h = out[0].hash.as_ref().expect("under-cap artifact is hashed");
        assert!(
            format!("{h:?}").contains(expected) || format!("{h}").contains(expected),
            "hash should match NIST sha256 vector for 'abc': {h:?}"
        );
    }

    #[test]
    fn since_filter_excludes_older_files() {
        let dir = tempfile::tempdir().expect("tempdir");
        let p = dir.path().join("old-1.0.0.crate");
        std::fs::write(&p, b"bytes").unwrap();

        // Pick a time safely in the future
        let future =
            SystemTime::now() + std::time::Duration::from_secs(60 * 60 * 24 * 365);
        let out = walk_and_hash(dir.path(), Some(future), 1024, &ExclusionSet::new_empty());
        assert!(out.is_empty(), "future since should exclude all files");
    }

    #[test]
    fn size_cap_skips_hashing_but_keeps_the_artifact() {
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::write(dir.path().join("big-1.0.0.crate"), vec![0u8; 4096]).unwrap();
        // Control: a file under the cap in the same walk is hashed.
        std::fs::write(dir.path().join("small-1.0.0.crate"), b"abc").unwrap();

        let out = walk_and_hash(dir.path(), None, 1024, &ExclusionSet::new_empty()); // cap below the big file
        assert_eq!(out.len(), 2, "both artifacts must be returned: {out:?}");
        let by_name = |n: &str| {
            out.iter()
                .find(|a| a.path.file_name().unwrap() == n)
                .unwrap_or_else(|| panic!("{n} missing from {out:?}"))
        };
        let big = by_name("big-1.0.0.crate");
        assert!(big.hash.is_none(), "oversized artifact must not be hashed");
        assert_eq!(big.size, 4096);
        assert!(by_name("small-1.0.0.crate").hash.is_some());
    }

    #[test]
    fn recurses_into_subdirectories() {
        let dir = tempfile::tempdir().expect("tempdir");
        let sub = dir.path().join("nested/deeper");
        std::fs::create_dir_all(&sub).unwrap();
        std::fs::write(sub.join("a-1.0.0.crate"), b"bytes").unwrap();

        let out = walk_and_hash(dir.path(), None, 1024, &ExclusionSet::new_empty());
        assert_eq!(out.len(), 1);
    }

    #[test]
    fn empty_dir_returns_empty() {
        let dir = tempfile::tempdir().expect("tempdir");
        let out = walk_and_hash(dir.path(), None, 1024, &ExclusionSet::new_empty());
        assert!(out.is_empty());
    }

    #[test]
    fn nonexistent_root_returns_empty() {
        let p = Path::new("/definitely/does/not/exist/anywhere/xyz123");
        let out = walk_and_hash(p, None, 1024, &ExclusionSet::new_empty());
        assert!(out.is_empty());
    }
}
