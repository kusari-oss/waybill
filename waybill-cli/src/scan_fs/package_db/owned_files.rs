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
//! Each owner's files come from its database on disk (research R2): dpkg and
//! opkg `info/<name>.list`, apk and rpm through their readers, alpm
//! `local/*/files`, pip `RECORD`. A listed file is executable by its bytes
//! (ELF, PE, Mach-O magic, or a `#!` line), else by an interpreted-code
//! extension (spec D3). Each gets the shape the binary tier gives a
//! file-level binary, `pkg:generic/<name>?file-sha256=<sha>`, so the
//! profile's filename, distribution reference and properties apply (specs
//! 1712, 2017).

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

use waybill_common::resolution::{ResolutionEvidence, ResolutionTechnique, ResolvedComponent};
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
    /// Another path of a file this pass made a component (a hard link, or
    /// the same bytes elsewhere): recorded as one more path of it, as the
    /// binary tier records copies and links (specs 1681, 1709).
    pub(crate) another_path: usize,
}

/// What the pass did.
#[derive(Clone, Debug, Default)]
pub(crate) struct Outcome {
    pub(crate) components: Vec<ResolvedComponent>,
    pub(crate) skipped: Skipped,
    pub(crate) not_executable: usize,
}

/// The rootfs-relative paths each package lists, keyed by the index of its
/// component in `components`.
fn owner_lists(root: &Path, components: &[ResolvedComponent]) -> Vec<(usize, Vec<String>)> {
    let apk = super::apk::read_file_lists(root);
    let rpm = super::rpm::read_file_lists(root);
    let alpm = alpm_lists(root);
    let mut out = Vec::new();
    for (i, c) in components.iter().enumerate() {
        let name = c.purl.name();
        let paths: Vec<String> = match c.purl.ecosystem() {
            "deb" => dpkg_list(root, "var/lib/dpkg/info", name, c.purl.qualifier("arch").as_deref()),
            "opkg" => ["usr/lib/opkg/info", "var/lib/opkg/info"]
                .iter()
                .map(|d| dpkg_list(root, d, name, c.purl.qualifier("arch").as_deref()))
                .find(|l| !l.is_empty())
                .unwrap_or_default(),
            "apk" => apk.get(name).map(|l| l.iter().map(|e| e.path.clone()).collect()).unwrap_or_default(),
            "rpm" => rpm.get(name).map(|l| l.iter().map(|e| e.path.clone()).collect()).unwrap_or_default(),
            "alpm" => alpm.get(name).cloned().unwrap_or_default(),
            "pypi" => {
                let Some(dist_info) = dist_info_of(root, c) else { continue };
                record_files(root, &dist_info)
            }
            _ => continue,
        };
        if !paths.is_empty() {
            out.push((i, paths));
        }
    }
    out
}

/// A dpkg-style `<dir>/<name>.list`, then `<name>:<arch>.list`.
fn dpkg_list(root: &Path, dir: &str, name: &str, arch: Option<&str>) -> Vec<String> {
    let mut candidates = vec![root.join(dir).join(format!("{name}.list"))];
    if let Some(a) = arch {
        candidates.push(root.join(dir).join(format!("{name}:{a}.list")));
    }
    for p in candidates {
        if let Ok(text) = std::fs::read_to_string(&p) {
            return text.lines().map(str::trim).filter(|l| !l.is_empty() && *l != "/.").map(str::to_string).collect();
        }
    }
    Vec::new()
}

/// alpm: `local/<dir>/desc`'s `%NAME%` → `local/<dir>/files`' `%FILES%`.
fn alpm_lists(root: &Path) -> BTreeMap<String, Vec<String>> {
    let mut out = BTreeMap::new();
    let Ok(dirs) = std::fs::read_dir(root.join("var/lib/pacman/local")) else { return out };
    for d in dirs.flatten() {
        let (Ok(desc), Ok(files)) =
            (std::fs::read_to_string(d.path().join("desc")), std::fs::read_to_string(d.path().join("files")))
        else {
            continue;
        };
        let Some(name) = section(&desc, "%NAME%").into_iter().next() else { continue };
        out.insert(name, section(&files, "%FILES%"));
    }
    out
}

/// The lines of one `%SECTION%` block.
fn section(text: &str, header: &str) -> Vec<String> {
    text.lines()
        .skip_while(|l| l.trim() != header)
        .skip(1)
        .take_while(|l| !l.trim().is_empty() && !l.trim().starts_with('%'))
        .map(|l| l.trim().to_string())
        .collect()
}

/// A pip component's `.dist-info` directory, from its source `METADATA`.
fn dist_info_of(root: &Path, c: &ResolvedComponent) -> Option<PathBuf> {
    c.evidence.source_file_paths.iter().find_map(|p| {
        let p = Path::new(p);
        let abs = if p.is_absolute() { p.to_path_buf() } else { root.join(p) };
        let parent = abs.parent()?;
        parent.extension().is_some_and(|e| e == "dist-info").then(|| parent.to_path_buf())
    })
}

/// pip: the files a `.dist-info`'s `RECORD` lists, rootfs-relative. Each row
/// is `path,hash,size`, the path relative to `site-packages` (the
/// directory's parent), and CSV-quoted when it holds a comma. A row that
/// leaves the root is dropped. Read here rather than through the pip
/// reader's owner index, which only the Cataloger interface may reach
/// (`tests/cataloger_reachability.rs`, spec 1696).
fn record_files(root: &Path, dist_info: &Path) -> Vec<String> {
    let Some(site_packages) = dist_info.parent() else { return Vec::new() };
    let Ok(text) = std::fs::read_to_string(dist_info.join("RECORD")) else { return Vec::new() };
    let mut out = Vec::new();
    for line in text.lines() {
        let field = match line.strip_prefix('"') {
            Some(rest) => rest.split('"').next().unwrap_or(""),
            None => line.split(',').next().unwrap_or(""),
        };
        if field.is_empty() {
            continue;
        }
        let mut parts: Vec<std::ffi::OsString> = Vec::new();
        for comp in site_packages.join(field).components() {
            match comp {
                std::path::Component::ParentDir => {
                    parts.pop();
                }
                std::path::Component::CurDir => {}
                other => parts.push(other.as_os_str().to_os_string()),
            }
        }
        let abs: PathBuf = parts.iter().collect();
        if let Ok(rel) = abs.strip_prefix(root) {
            out.push(rel.to_string_lossy().into_owned());
        }
    }
    out
}

/// A path as the database wrote it, rootfs-relative.
fn relative(p: &str) -> &str {
    p.trim_start_matches('/')
}

/// Spec 2019's pass body: the new components, and what was skipped.
pub(crate) fn components(root: &Path, existing: &[ResolvedComponent]) -> Outcome {
    let mut have_paths: HashSet<String> = HashSet::new();
    let mut have_hashes: HashSet<String> = HashSet::new();
    for c in existing {
        have_paths.extend(c.evidence.source_file_paths.iter().map(|p| relative(p).to_string()));
        have_hashes.extend(
            c.hashes
                .iter()
                .filter(|h| h.algorithm == waybill_common::types::hash::HashAlgorithm::Sha256)
                .map(|h| h.value.as_str().to_string()),
        );
    }
    // Owners in PURL order, so a file two packages list goes to the first (D5).
    let mut lists = owner_lists(root, existing);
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
            if have_paths.contains(&rel) {
                out.skipped.already_a_component += 1;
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
            .insert(crate::generate::bsi::INTERPRETED_KEY.to_string(), serde_json::Value::Bool(true));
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

    #[test]
    fn a_record_row_is_read_relative_to_site_packages() {
        let t = tempfile::tempdir().unwrap();
        let root = t.path();
        let di = root.join("usr/lib/python3.12/site-packages/waybill_fixture_py-1.0.0.dist-info");
        std::fs::create_dir_all(&di).unwrap();
        std::fs::write(
            di.join("RECORD"),
            "waybill_fixture_py/__init__.py,sha256=x,1\n\"waybill_fixture_py/a,b.py\",,\n../../../bin/waybill-fixture,,\n../../../../../../../../outside,,\n",
        )
        .unwrap();
        assert_eq!(
            record_files(root, &di),
            vec![
                "usr/lib/python3.12/site-packages/waybill_fixture_py/__init__.py",
                "usr/lib/python3.12/site-packages/waybill_fixture_py/a,b.py",
                "usr/bin/waybill-fixture",
            ]
        );
    }

    #[test]
    fn an_alpm_section_is_read_to_its_end() {
        let files = "%FILES%\nusr/\nusr/bin/tool\nusr/lib/x.so\n\n%BACKUP%\netc/x\n";
        assert_eq!(section(files, "%FILES%"), vec!["usr/", "usr/bin/tool", "usr/lib/x.so"]);
        assert!(section(files, "%NONE%").is_empty());
    }
}
