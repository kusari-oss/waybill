//! Spec 1709 (#1916): a static library is an `ar` archive that is not a
//! package. Debian (`.deb`) and opkg (`.ipk`) packages are `ar` archives
//! too, holding a `debian-binary` member; they keep their own readers'
//! handling. Recognised by content, never by name, and never opened
//! (#1534): only member headers are read, to find a package's member.

use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

/// C10 (`waybill:binary-class`) for a static library.
pub(crate) const CLASS: &str = "ar";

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

    #[test]
    fn a_thin_archive_is_a_static_library_whatever_its_path() {
        assert!(is_static_library(Path::new("/nonexistent"), THIN_MAGIC));
        assert!(!is_static_library(Path::new("/nonexistent"), b"\x7fELF"));
    }
}
