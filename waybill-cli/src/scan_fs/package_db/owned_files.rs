//! Spec 2019 (#1926): under `--profile bsi-tr-03183`, on an installed tree
//! or image, every executable file an installed package owns is a component
//! of its own, contained in the package.
//!
//! BSI TR-03183-2 §3.2.1 makes "a single executable file" a component, and
//! §8.1.4 counts compiled binaries, shared libraries and interpreted code as
//! executable. An installed package is a logical component (§3.2.2), which
//! contains them. Without the profile waybill lists a package's files only as
//! its evidence.
//!
//! Each owner's files come from its reader's ownership (spec 2021): dpkg and
//! opkg `info/<name>.list`, apk, rpm, alpm `local/*/files`, pip `RECORD`,
//! and the directories of gems, npm packages and Homebrew kegs. A listed file is executable by its bytes
//! (ELF, PE, Mach-O magic, or a `#!` line), else by an interpreted-code
//! extension (spec D3). Each gets the shape the binary tier gives a
//! file-level binary, `pkg:generic/<name>?file-sha256=<sha>`, so the
//! profile's filename, distribution reference and properties apply (specs
//! 1712, 2017).

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

use waybill_common::resolution::{ResolutionEvidence, ResolutionTechnique, ResolvedComponent};

use crate::scan_fs::catalog::{Owned, Owner, Ownership};
use waybill_common::types::purl::{encode_purl_segment, Purl};

/// Spec D3: interpreted code by §8.1.4's examples and their kin.
pub(crate) const INTERPRETED_EXTENSIONS: &[&str] = &[
    "py", "pyc", "pl", "pm", "sh", "bash", "rb", "js", "mjs", "cjs", "php", "tcl", "lua", "awk", "sed", "ps1",
];

/// Deep hashing's per-file limit (`file_hashes::MAX_PER_FILE_BYTES`).
const MAX_FILE_BYTES: u64 = 256 * 1024 * 1024;

const MACH_O: [[u8; 4]; 5] = [
    [0xfe, 0xed, 0xfa, 0xce],
    [0xfe, 0xed, 0xfa, 0xcf],
    [0xce, 0xfa, 0xed, 0xfe],
    [0xcf, 0xfa, 0xed, 0xfe],
    [0xca, 0xfe, 0xba, 0xbe],
];

/// How a file was judged executable.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Executable {
    /// ELF, PE or Mach-O magic.
    Binary,
    /// A `#!` first line.
    Script,
    /// An interpreted-code extension.
    Extension,
}

/// Spec clarification: by content, then by extension.
pub(crate) fn classify(head: &[u8], path: &Path) -> Option<Executable> {
    if head.starts_with(b"\x7fELF") || head.starts_with(b"MZ") || MACH_O.iter().any(|m| head.starts_with(m)) {
        return Some(Executable::Binary);
    }
    if head.starts_with(b"#!") {
        return Some(Executable::Script);
    }
    let ext = path.extension().and_then(|e| e.to_str())?;
    INTERPRETED_EXTENSIONS.contains(&ext).then_some(Executable::Extension)
}

/// Why a listed file did not become a component (FR-004).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Skipped {
    pub(crate) not_in_tree: usize,
    pub(crate) not_regular: usize,
    pub(crate) too_large: usize,
    pub(crate) unreadable: usize,
    /// A listed path that leaves the scan root: a `..` segment, or a
    /// directory symlink (an image's absolute link resolves on the host).
    /// Never read (SECURITY.md: path traversal from operator-controlled
    /// input).
    pub(crate) outside_root: usize,
    /// A component of an earlier pass already has the path or the bytes.
    pub(crate) already_a_component: usize,
    /// Spec 2021 (D8): of those, a component by the same path with no owner
    /// of its own (a binary the binary tier read in a gem, npm package or
    /// keg, which claim nothing), now contained in the file's owner.
    pub(crate) adopted: usize,
    /// Another path of a file this pass made a component (a hard link, or
    /// the same bytes elsewhere): recorded as one more path of it, as the
    /// binary tier records copies and links (specs 1681, 1709).
    pub(crate) another_path: usize,
}

/// What the pass did.
#[derive(Clone, Debug, Default)]
pub(crate) struct Outcome {
    pub(crate) components: Vec<ResolvedComponent>,
    /// Spec 2021 (D8): existing components, by index, that the owner by
    /// this PURL now contains.
    pub(crate) adopted: Vec<(usize, String)>,
    pub(crate) skipped: Skipped,
    pub(crate) not_executable: usize,
}

/// The rootfs-relative paths each package owns, keyed by the index of its
/// component in `components`. Spec 2021: from the readers' ownership, found
/// by the file the component was read from and by its PURL, else by the OS
/// package's name.
fn owner_lists(root: &Path, components: &[ResolvedComponent], ownership: &Ownership) -> Vec<(usize, Vec<String>)> {
    let canonical_root = std::fs::canonicalize(root).ok();
    let rel = |p: &Path| rootfs_relative(root, canonical_root.as_deref(), p);
    let mut by_source: BTreeMap<String, Vec<&Owned>> = BTreeMap::new();
    let mut by_purl: BTreeMap<&str, Vec<&Owned>> = BTreeMap::new();
    let mut by_package: BTreeMap<(&str, &str, Option<&str>), &Owned> = BTreeMap::new();
    for (owner, owned) in &ownership.0 {
        match owner {
            Owner::Source(p) => by_source.entry(rel(p)).or_default().push(owned),
            Owner::Purl(p) => by_purl.entry(p.as_str()).or_default().push(owned),
            Owner::Package { ecosystem, name, arch } => {
                // The last listing of a name wins, as rpm's file-list map
                // kept it (multilib packages share a name).
                by_package.insert((ecosystem, name.as_str(), arch.as_deref()), owned);
            }
        }
    }
    let mut out = Vec::new();
    for (i, c) in components.iter().enumerate() {
        let mut owned: Vec<&Owned> = Vec::new();
        for p in &c.evidence.source_file_paths {
            if let Some(o) = by_source.get(relative(p)) {
                owned.extend(o.iter().copied());
            }
        }
        if let Some(o) = by_purl.get(c.purl.as_str()) {
            owned.extend(o.iter().copied());
        }
        if owned.is_empty() {
            let (eco, name) = (c.purl.ecosystem(), c.purl.name());
            let arch = c.purl.qualifier("arch");
            // dpkg and opkg: `<name>.list`, then `<name>:<arch>.list`.
            if let Some(o) = by_package.get(&(eco, name, None)).or_else(|| by_package.get(&(eco, name, arch.as_deref()))) {
                owned.push(o);
            }
        }
        let paths: Vec<String> = owned.into_iter().flat_map(|o| expand(o, &rel)).collect();
        if !paths.is_empty() {
            out.push((i, paths));
        }
    }
    out
}

/// The paths an [`Owned`] names. A directory is walked by `safe_walk`
/// rooted at it, so no symlink out of it is followed (spec 2020); its file
/// symlinks inside it are listed, and skipped as not regular.
fn expand(owned: &Owned, rel: &dyn Fn(&Path) -> String) -> Vec<String> {
    match owned {
        Owned::Files(f) => f.clone(),
        Owned::Under { dir, skip_dirs } => {
            let mut out: Vec<PathBuf> = Vec::new();
            if std::fs::symlink_metadata(dir).is_ok_and(|m| m.is_dir()) {
                let skip = |candidate: &Path, _: &Path| candidate.file_name().is_some_and(|n| skip_dirs.iter().any(|s| n == *s));
                let none = super::exclude_path::ExclusionSet::default();
                let cfg = crate::scan_fs::walk::WalkConfig { max_depth: MAX_OWNED_DEPTH, should_skip: &skip, exclude_set: &none };
                crate::scan_fs::walk::safe_walk(dir, &cfg, |p| {
                    if std::fs::symlink_metadata(p).is_ok_and(|m| !m.is_dir()) {
                        out.push(p.to_path_buf());
                    }
                });
            }
            out.sort();
            out.dedup();
            out.iter().map(|p| rel(p)).collect()
        }
    }
}

/// How deep an owned directory is walked: npm's nesting is under the
/// package's `node_modules/`, which is skipped, so a package's own tree is
/// shallow; a bound, not a limit any measured package reaches.
const MAX_OWNED_DEPTH: usize = 32;

/// A reader's absolute path, relative to the root as given or as resolved
/// (a reader may have joined either; macOS's temporary directory is behind
/// `/var` → `/private/var`).
fn rootfs_relative(root: &Path, canonical_root: Option<&Path>, p: &Path) -> String {
    let base = match canonical_root {
        Some(c) if !p.starts_with(root) && p.starts_with(c) => c,
        _ => root,
    };
    crate::scan_fs::sbom_path::normalize_sbom_path_relative(&p.to_string_lossy(), Some(base))
}

/// A path as the database wrote it, rootfs-relative.
fn relative(p: &str) -> &str {
    p.trim_start_matches('/')
}

/// Spec 2019's pass body: the new components, and what was skipped.
pub(crate) fn components(root: &Path, existing: &[ResolvedComponent], ownership: &Ownership) -> Outcome {
    let mut have_paths: BTreeMap<String, usize> = BTreeMap::new();
    let mut have_hashes: HashSet<String> = HashSet::new();
    for (i, c) in existing.iter().enumerate() {
        for p in &c.evidence.source_file_paths {
            have_paths.entry(relative(p).to_string()).or_insert(i);
        }
        have_hashes.extend(
            c.hashes
                .iter()
                .filter(|h| h.algorithm == waybill_common::types::hash::HashAlgorithm::Sha256)
                .map(|h| h.value.as_str().to_string()),
        );
    }
    // Owners in PURL order, so a file two packages list goes to the first (D5).
    let mut lists = owner_lists(root, existing, ownership);
    lists.sort_by(|a, b| existing[a.0].purl.as_str().cmp(existing[b.0].purl.as_str()));

    let mut out = Outcome::default();
    // Containment: every file read must resolve under the root.
    let Ok(canonical_root) = std::fs::canonicalize(root) else { return out };
    // A file this pass made a component, by inode and by SHA-256.
    let mut by_inode: BTreeMap<(u64, u64), usize> = BTreeMap::new();
    let mut by_sha: BTreeMap<String, usize> = BTreeMap::new();
    let mut seen_paths: HashSet<String> = HashSet::new();
    for (owner, paths) in lists {
        for listed in paths {
            let rel = relative(&listed).to_string();
            if !seen_paths.insert(rel.clone()) {
                continue;
            }
            if Path::new(&rel).components().any(|c| matches!(c, std::path::Component::ParentDir)) {
                out.skipped.outside_root += 1;
                continue;
            }
            let abs = root.join(&rel);
            let Ok(meta) = std::fs::symlink_metadata(&abs) else {
                out.skipped.not_in_tree += 1;
                continue;
            };
            if !meta.file_type().is_file() {
                if !meta.is_dir() {
                    out.skipped.not_regular += 1;
                }
                continue;
            }
            // A directory on the way may be a symlink; the file is read only
            // if it resolves under the root.
            if !std::fs::canonicalize(&abs).is_ok_and(|c| c.starts_with(&canonical_root)) {
                out.skipped.outside_root += 1;
                continue;
            }
            #[cfg(unix)]
            let inode = {
                use std::os::unix::fs::MetadataExt;
                (meta.dev(), meta.ino())
            };
            #[cfg(not(unix))]
            let inode = (0u64, out.components.len() as u64 + u64::MAX / 2);
            if let Some(&i) = by_inode.get(&inode) {
                another_path(&mut out, i, &rel);
                continue;
            }
            if meta.len() > MAX_FILE_BYTES {
                out.skipped.too_large += 1;
                continue;
            }
            let head = read_head(&abs);
            let Some(head) = head else {
                out.skipped.unreadable += 1;
                continue;
            };
            let Some(kind) = classify(&head, &abs) else {
                out.not_executable += 1;
                continue;
            };
            if let Some(&i) = have_paths.get(&rel) {
                out.skipped.already_a_component += 1;
                if existing[i].parent_purl.is_none()
                    && existing[i].purl != existing[owner].purl
                    && !out.adopted.iter().any(|(j, _)| *j == i)
                {
                    out.skipped.adopted += 1;
                    out.adopted.push((i, existing[owner].purl.as_str().to_string()));
                }
                continue;
            }
            let Ok(digests) = crate::scan_fs::binary::digest_file(&abs) else {
                out.skipped.unreadable += 1;
                continue;
            };
            if let Some(&i) = by_sha.get(&digests.sha256) {
                by_inode.insert(inode, i);
                another_path(&mut out, i, &rel);
                continue;
            }
            if have_hashes.contains(&digests.sha256) {
                out.skipped.already_a_component += 1;
                continue;
            }
            by_inode.insert(inode, out.components.len());
            by_sha.insert(digests.sha256.clone(), out.components.len());
            out.components.push(component(&rel, &digests, &existing[owner].purl, kind));
        }
    }
    out
}

/// One more path of the `i`th new component, kept sorted (its first sorted
/// path is the one the profile names, spec 1712).
fn another_path(out: &mut Outcome, i: usize, rel: &str) {
    out.skipped.another_path += 1;
    let paths = &mut out.components[i].evidence.source_file_paths;
    if !paths.iter().any(|p| p == rel) {
        paths.push(rel.to_string());
        paths.sort();
    }
}

fn read_head(path: &Path) -> Option<Vec<u8>> {
    use std::io::Read;
    let mut f = std::fs::File::open(path).ok()?;
    let mut buf = [0u8; 4];
    let n = f.read(&mut buf).ok()?;
    Some(buf[..n].to_vec())
}

fn component(
    rel: &str,
    digests: &crate::scan_fs::binary::FileDigests,
    owner: &Purl,
    kind: Executable,
) -> ResolvedComponent {
    let name = Path::new(rel).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let purl = Purl::new(&format!("pkg:generic/{}?file-sha256={}", encode_purl_segment(&name), digests.sha256))
        .or_else(|_| Purl::new(&format!("pkg:generic/file?file-sha256={}", digests.sha256)))
        .expect("a bare pkg:generic PURL parses");
    let mut extra_annotations = BTreeMap::new();
    if kind != Executable::Binary {
        // The profile's executable property for interpreted code (spec 2017).
        extra_annotations
            .insert(waybill_catalog::entry::INTERPRETED_KEY.to_string(), serde_json::Value::Bool(true));
    }
    ResolvedComponent {
        purl,
        name,
        version: String::new(),
        evidence: ResolutionEvidence {
            technique: ResolutionTechnique::PackageDatabase,
            confidence: 0.85,
            source_connection_ids: vec![],
            source_file_paths: vec![rel.to_string()],
            deps_dev_match: None,
            also: Vec::new(),
        },
        licenses: vec![],
        concluded_licenses: vec![],
        hashes: digests.hashes(),
        supplier: None,
        cpes: vec![],
        advisories: vec![],
        occurrences: vec![],
        lifecycle_scope: None,
        build_inclusion: None,
        artifact_presence: None,
        scope_evidence: None,
        requirement_ranges: Vec::new(),
        source_type: None,
        sbom_tier: None,
        buildinfo_status: None,
        evidence_kind: None,
        binary_class: None,
        binary_stripped: None,
        linkage_kind: None,
        detected_go: None,
        confidence: None,
        binary_packed: None,
        npm_role: None,
        raw_version: None,
        parent_purl: Some(owner.as_str().to_string()),
        co_owned_by: None,
        shade_relocation: None,
        external_references: vec![],
        extra_annotations,
        binary_role: None,
    }
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;

    #[test]
    fn content_first_then_extension() {
        let p = Path::new("x/run.conf");
        assert_eq!(classify(b"\x7fELF", p), Some(Executable::Binary));
        assert_eq!(classify(b"MZ\x90\x00", p), Some(Executable::Binary));
        assert_eq!(classify(&[0xcf, 0xfa, 0xed, 0xfe], p), Some(Executable::Binary));
        assert_eq!(classify(b"#!/b", p), Some(Executable::Script));
        assert_eq!(classify(b"use ", Path::new("x/Foo.pm")), Some(Executable::Extension));
        assert_eq!(classify(b"key:", p), None, "configuration is not executable");
        assert_eq!(classify(b"\x89PNG", Path::new("x/logo.png")), None);
        // Content wins over a misleading extension.
        assert_eq!(classify(b"\x7fELF", Path::new("x/lib.txt")), Some(Executable::Binary));
    }

    fn component(purl: &str, source: &str) -> ResolvedComponent {
        let t = tempfile::NamedTempFile::new().unwrap();
        let digests = crate::scan_fs::binary::digest_file(t.path()).unwrap();
        let purl = Purl::new(purl).unwrap();
        let mut c = super::component("x", &digests, &purl, Executable::Binary);
        c.purl = purl;
        c.evidence.source_file_paths = vec![source.to_string()];
        c
    }

    /// Spec 2021: a component's listing is found by the file it was read
    /// from, else by its OS package name (`<name>`, then `<name>:<arch>`);
    /// a directory is walked less its skipped directories, and a directory
    /// symlink out of it is not followed.
    #[test]
    fn listings_by_source_then_package_and_directories_walked_in_place() {
        let t = tempfile::tempdir().unwrap();
        let root = t.path();
        let pkg = root.join("app/node_modules/waybill-fixture-n");
        std::fs::create_dir_all(pkg.join("lib")).unwrap();
        std::fs::create_dir_all(pkg.join("node_modules/waybill-fixture-dep")).unwrap();
        std::fs::write(pkg.join("package.json"), "{}").unwrap();
        std::fs::write(pkg.join("lib/a.js"), "x").unwrap();
        std::fs::write(pkg.join("node_modules/waybill-fixture-dep/b.js"), "x").unwrap();
        std::fs::create_dir_all(root.join("elsewhere")).unwrap();
        std::fs::write(root.join("elsewhere/c.js"), "x").unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(root.join("elsewhere"), pkg.join("linked")).unwrap();
        let mut ownership = Ownership::default();
        ownership.push(
            Owner::Source(pkg.join("package.json")),
            Owned::Under { dir: pkg.clone(), skip_dirs: &["node_modules"] },
        );
        ownership.push(
            Owner::Package { ecosystem: "deb", name: "waybill-fixture-d".into(), arch: Some("amd64".into()) },
            Owned::Files(vec!["/usr/bin/d".into()]),
        );
        let components = [
            component("pkg:npm/waybill-fixture-n@1.0.0", "app/node_modules/waybill-fixture-n/package.json"),
            component("pkg:deb/debian/waybill-fixture-d@1?arch=amd64", "var/lib/dpkg/status"),
            component("pkg:deb/debian/waybill-fixture-e@1?arch=amd64", "var/lib/dpkg/status"),
        ];
        let lists = owner_lists(root, &components, &ownership);
        assert_eq!(lists.len(), 2, "{lists:?}");
        assert_eq!(lists[0].0, 0);
        // `linked` leaves the package directory, so it is not walked.
        let want = vec![
            "app/node_modules/waybill-fixture-n/lib/a.js".to_string(),
            "app/node_modules/waybill-fixture-n/package.json".to_string(),
        ];
        assert_eq!(lists[0].1, want);
        assert_eq!(lists[1], (1, vec!["/usr/bin/d".to_string()]));
    }
}
