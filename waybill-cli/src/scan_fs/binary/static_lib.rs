//! Spec 1709 (#1916): a static library is an `ar` archive that is not a
//! package. Debian (`.deb`) and opkg (`.ipk`) packages are `ar` archives
//! too, holding a `debian-binary` member; they keep their own readers'
//! handling. Recognised by content, never by name, and never opened
//! (#1534): only member headers are read, to find a package's member.

use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

/// Spec 1710 (research R3): the cap on a static library's string region,
/// the same as a binary's (`scan.rs::collect_string_region`).
const REGION_CAP: usize = 16 * 1024 * 1024;

/// Spec 1710 (#1914, research R3): a static library's string region: each
/// ELF member's read-only string sections (`.rodata*`, `.data.rel.ro*`),
/// in member order, capped at [`REGION_CAP`]. These are the sections a
/// linked library's `.rodata` and `.data.rel.ro` are made of, so a source
/// path counts in a `.a` exactly where it would in the `.so`; debug
/// sections are never read.
///
/// Members are read in place through a read cache, each parsed over its own
/// byte range, so only member headers, section headers and the chosen
/// sections are read: a 1.76 GB archive is never loaded whole. Nothing is
/// extracted, and no member becomes a component (#1534). A thin archive
/// stores no member data and gives nothing; so does a file that does not
/// parse.
pub(crate) fn string_region(path: &Path) -> Vec<u8> {
    use object::read::archive::ArchiveFile;
    use object::read::ReadCache;
    use object::{Object, ObjectSection};
    let Ok(file) = std::fs::File::open(path) else {
        return Vec::new();
    };
    let cache = ReadCache::new(file);
    let Ok(archive) = ArchiveFile::parse(&cache) else {
        return Vec::new();
    };
    if archive.is_thin() {
        return Vec::new();
    }
    let mut out: Vec<u8> = Vec::new();
    for member in archive.members() {
        let Ok(member) = member else { break };
        let (offset, size) = member.file_range();
        let Ok(obj) = object::File::parse(cache.range(offset, size)) else {
            continue;
        };
        if obj.format() != object::BinaryFormat::Elf {
            continue;
        }
        for section in obj.sections() {
            let Ok(name) = section.name() else { continue };
            if !(name.starts_with(".rodata") || name.starts_with(".data.rel.ro")) {
                continue;
            }
            let Ok(data) = section.data() else { continue };
            let room = REGION_CAP.saturating_sub(out.len());
            out.extend_from_slice(&data[..data.len().min(room)]);
            // Strings from different sections never run together.
            out.push(0);
            if out.len() >= REGION_CAP {
                return out;
            }
        }
    }
    out
}

/// C10 (`waybill:binary-class`) for a static library.
pub(crate) const CLASS: waybill_common::types::vocab::BinaryClass = waybill_common::types::vocab::BinaryClass::Ar;

/// How many member headers are read looking for `debian-binary`. A package
/// has three members, and `dpkg-deb` requires `debian-binary` first; a
/// static library can have thousands.
const MAX_MEMBERS: usize = 8;

const AR_MAGIC: &[u8] = b"!<arch>\n";
const THIN_MAGIC: &[u8] = b"!<thin>\n";
const HEADER_LEN: usize = 60;

/// Whether `path`, whose first bytes are `head`, is a static library.
pub(crate) fn is_static_library(path: &Path, head: &[u8]) -> bool {
    if head.starts_with(THIN_MAGIC) {
        // A thin archive stores no member data; no package is thin.
        return true;
    }
    if !head.starts_with(AR_MAGIC) {
        return false;
    }
    match std::fs::File::open(path) {
        Ok(f) => !has_package_member(f),
        // Unreadable: reported as a static library, whose hash then fails
        // and is logged, as for any unreadable binary.
        Err(_) => true,
    }
}

/// Whether one of the first [`MAX_MEMBERS`] members of an `ar` stream is
/// named `debian-binary`.
fn has_package_member(mut r: impl Read + Seek) -> bool {
    let mut offset = AR_MAGIC.len() as u64;
    for _ in 0..MAX_MEMBERS {
        let mut header = [0u8; HEADER_LEN];
        if r.seek(SeekFrom::Start(offset)).is_err() || r.read_exact(&mut header).is_err() {
            return false;
        }
        let name = String::from_utf8_lossy(&header[..16]);
        let name = name.trim_end();
        if name.trim_end_matches('/') == "debian-binary" {
            return true;
        }
        let Some(size) = std::str::from_utf8(&header[48..58]).ok().and_then(|s| s.trim().parse::<u64>().ok()) else {
            return false;
        };
        offset += HEADER_LEN as u64 + size + (size & 1);
    }
    false
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn ar(members: &[(&str, &[u8])]) -> Vec<u8> {
        let mut out = AR_MAGIC.to_vec();
        for (name, data) in members {
            let mut h = [b' '; 60];
            h[..name.len()].copy_from_slice(name.as_bytes());
            h[48..58].copy_from_slice(format!("{:<10}", data.len()).as_bytes());
            h[58..60].copy_from_slice(b"`\n");
            out.extend_from_slice(&h);
            out.extend_from_slice(data);
            if data.len() % 2 == 1 {
                out.push(b'\n');
            }
        }
        out
    }

    #[test]
    fn a_package_has_a_debian_binary_member() {
        let pkg = ar(&[("debian-binary", b"2.0\n"), ("control.tar.gz", b"x"), ("data.tar.gz", b"y")]);
        assert!(has_package_member(Cursor::new(pkg)));
        let gnu = ar(&[("debian-binary/", b"2.0\n")]);
        assert!(has_package_member(Cursor::new(gnu)));
    }

    #[test]
    fn the_member_is_found_after_odd_sized_members() {
        let pkg = ar(&[("a.o/", b"abc"), ("b.o/", b"d"), ("debian-binary", b"2.0\n")]);
        assert!(has_package_member(Cursor::new(pkg)));
    }

    #[test]
    fn a_static_library_has_none() {
        assert!(!has_package_member(Cursor::new(ar(&[("/", b"\0\0\0\0"), ("x.o/", b"\x7fELF")]))));
        assert!(!has_package_member(Cursor::new(AR_MAGIC.to_vec())));
    }

    #[test]
    fn only_the_first_members_are_read() {
        let mut members: Vec<(String, Vec<u8>)> = (0..MAX_MEMBERS).map(|i| (format!("m{i}.o/"), vec![b'x'; 2])).collect();
        members.push(("debian-binary".to_string(), b"2.0\n".to_vec()));
        let refs: Vec<(&str, &[u8])> = members.iter().map(|(n, d)| (n.as_str(), d.as_slice())).collect();
        assert!(!has_package_member(Cursor::new(ar(&refs))));
    }

    fn elf_with_sections(e_type: u16, e_machine: u16, e_flags: u32, os_abi: u8, abi_version: u8, sections: &[(&str, &[u8])]) -> Vec<u8> {
        let mut shstrtab = vec![0u8];
        let mut names = Vec::new();
        for (n, _) in sections.iter().map(|(n, b)| (*n, *b)).chain([(".shstrtab", &[][..])]) {
            names.push(shstrtab.len() as u32);
            shstrtab.extend_from_slice(n.as_bytes());
            shstrtab.push(0);
        }
        let align8 = |v: usize| (v + 7) & !7;
        let mut offs = Vec::new();
        let mut off = 64usize;
        for (_, b) in sections {
            offs.push(off);
            off = align8(off + b.len());
        }
        offs.push(off);
        off = align8(off + shstrtab.len());
        let shoff = off;
        let shnum = sections.len() + 2;
    
        let mut f = Vec::new();
        f.extend_from_slice(b"\x7fELF");
        f.extend_from_slice(&[2, 1, 1, os_abi, abi_version, 0, 0, 0, 0, 0, 0, 0]);
        f.extend_from_slice(&e_type.to_le_bytes());
        f.extend_from_slice(&e_machine.to_le_bytes());
        f.extend_from_slice(&1u32.to_le_bytes());
        f.extend_from_slice(&0u64.to_le_bytes());
        f.extend_from_slice(&0u64.to_le_bytes());
        f.extend_from_slice(&(shoff as u64).to_le_bytes());
        f.extend_from_slice(&e_flags.to_le_bytes());
        f.extend_from_slice(&64u16.to_le_bytes());
        f.extend_from_slice(&0u16.to_le_bytes());
        f.extend_from_slice(&0u16.to_le_bytes());
        f.extend_from_slice(&64u16.to_le_bytes());
        f.extend_from_slice(&(shnum as u16).to_le_bytes());
        f.extend_from_slice(&((shnum - 1) as u16).to_le_bytes());
        for ((_, b), at) in sections.iter().zip(&offs) {
            f.resize(*at, 0);
            f.extend_from_slice(b);
        }
        f.resize(offs[sections.len()], 0);
        f.extend_from_slice(&shstrtab);
        f.resize(shoff, 0);
        f.extend_from_slice(&[0u8; 64]); // the null section
        let mut sh = |name: u32, ty: u32, off: usize, size: usize| {
            f.extend_from_slice(&name.to_le_bytes());
            f.extend_from_slice(&ty.to_le_bytes());
            f.extend_from_slice(&0u64.to_le_bytes());
            f.extend_from_slice(&0u64.to_le_bytes());
            f.extend_from_slice(&(off as u64).to_le_bytes());
            f.extend_from_slice(&(size as u64).to_le_bytes());
            f.extend_from_slice(&0u32.to_le_bytes());
            f.extend_from_slice(&0u32.to_le_bytes());
            f.extend_from_slice(&1u64.to_le_bytes());
            f.extend_from_slice(&0u64.to_le_bytes());
        };
        for (i, (n, b)) in sections.iter().enumerate() {
            sh(names[i], if n.starts_with(".note") { 7 } else { 1 }, offs[i], b.len());
        }
        sh(names[sections.len()], 3, offs[sections.len()], shstrtab.len());
        f
    }

    const ET_REL: u16 = 1;
    const EM_X86_64: u16 = 62;

    fn strings(items: &[&str]) -> Vec<u8> {
        let mut v = Vec::new();
        for s in items {
            v.extend_from_slice(s.as_bytes());
            v.push(0);
        }
        v
    }

    fn write(bytes: &[u8]) -> (tempfile::TempDir, std::path::PathBuf) {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("libwaybill-fixture.a");
        std::fs::write(&p, bytes).unwrap();
        (d, p)
    }

    fn contains(region: &[u8], s: &str) -> bool {
        region.split(|b| *b == 0).any(|x| x == s.as_bytes())
    }

    /// Spec 1710 (research R3): member read-only string sections are read;
    /// debug sections are not.
    #[test]
    fn s1710_member_rodata_is_read_and_debug_is_not() {
        let rodata = strings(&["/w/src/a.c"]);
        let relro = strings(&["/w/src/r.c"]);
        let debug = strings(&["/w/src/d.c"]);
        let o = elf_with_sections(ET_REL, EM_X86_64, 0, 0, 0, &[(".rodata.str1.1", &rodata), (".data.rel.ro", &relro), (".debug_str", &debug)]);
        let (_d, p) = write(&ar(&[("/", b"\0\0\0\0"), ("a.o/", &o)]));
        let r = string_region(&p);
        assert!(contains(&r, "/w/src/a.c") && contains(&r, "/w/src/r.c"), "{r:?}");
        assert!(!contains(&r, "/w/src/d.c"));
    }

    #[test]
    fn s1710_non_elf_members_and_thin_archives_give_nothing() {
        let (_d, p) = write(&ar(&[("x.txt/", b"/w/src/text.c\0")]));
        assert!(string_region(&p).is_empty());
        let (_d2, p2) = write(THIN_MAGIC);
        assert!(string_region(&p2).is_empty());
        let (_d3, p3) = write(b"not an archive");
        assert!(string_region(&p3).is_empty());
    }

    #[test]
    fn s1710_every_member_is_read_in_order() {
        let a = elf_with_sections(ET_REL, EM_X86_64, 0, 0, 0, &[(".rodata", &strings(&["/w/a.c"]))]);
        let b = elf_with_sections(ET_REL, EM_X86_64, 0, 0, 0, &[(".rodata.str1.8", &strings(&["/w/b.c"]))]);
        let (_d, p) = write(&ar(&[("a.o/", &a), ("b.o/", &b)]));
        let r = string_region(&p);
        let i = |s: &str| r.windows(s.len()).position(|w| w == s.as_bytes()).unwrap();
        assert!(i("/w/a.c") < i("/w/b.c"));
    }

    /// Spec 1710 T012: the SC-002 prediction, from this reader and spec
    /// 1534's own extraction, before either is wired into the scan. Reads a
    /// path list from `WAYBILL_S1710_PROBE` (one path per line) and the
    /// submodule path from `WAYBILL_S1710_SUBMODULE`.
    #[test]
    #[ignore = "measurement probe over the local SDK copy (spec 1710 T012)"]
    fn s1710_probe_static_runtimes() {
        let list = std::fs::read_to_string(std::env::var("WAYBILL_S1710_PROBE").unwrap()).unwrap();
        let sub: std::collections::BTreeSet<String> = [std::env::var("WAYBILL_S1710_SUBMODULE").unwrap()].into();
        let names = std::collections::BTreeSet::new();
        let lookup = super::super::embedded_paths::Lookup { names: &names, submodules: &sub };
        let (mut files, mut with_paths, mut submodule, mut header_only, mut bundled) = (0, 0, 0, 0, 0);
        for path in list.lines().filter(|l| !l.is_empty()) {
            files += 1;
            let f = super::super::embedded_paths::extract_with(&string_region(Path::new(path)), lookup);
            with_paths += usize::from(f.has_paths);
            submodule += usize::from(f.submodule.is_some());
            header_only += usize::from(f.has_paths && f.submodule.is_none() && f.packages.is_empty() && !f.toolchain_only);
            bundled += f.bundled_components().len();
            println!("S1710-PROBE {} paths={} submodule={:?} bundled={:?}", path, f.has_paths, f.submodule, f.bundled);
        }
        println!("S1710-PROBE-SUMMARY files={files} with-paths={with_paths} submodule={submodule} paths-but-no-submodule={header_only} bundled={bundled}");
    }

    #[test]
    fn a_thin_archive_is_a_static_library_whatever_its_path() {
        assert!(is_static_library(Path::new("/nonexistent"), THIN_MAGIC));
        assert!(!is_static_library(Path::new("/nonexistent"), b"\x7fELF"));
    }
}
