//! Spec 1683: what a file is, by its first bytes, never by its name
//! (data-model.md `ArchiveKind`, research R1/R3).

use std::io::Read;
use std::path::Path;

/// How many leading bytes classification needs: the tar magic sits at 257.
pub(crate) const HEAD_LEN: usize = 1024;

const TAR_MAGIC_OFFSET: usize = 257;

/// A compressed-stream format, by magic.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum Compression {
    Gzip,
    Xz,
    Zstd,
    Bzip2,
    Lz4,
    Lzip,
}

impl Compression {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Gzip => "gzip",
            Self::Xz => "xz",
            Self::Zstd => "zstd",
            Self::Bzip2 => "bzip2",
            Self::Lz4 => "lz4",
            Self::Lzip => "lzip",
        }
    }

    fn of(head: &[u8]) -> Option<Self> {
        if head.starts_with(&[0x1f, 0x8b]) {
            Some(Self::Gzip)
        } else if head.starts_with(&[0xfd, b'7', b'z', b'X', b'Z', 0x00]) {
            Some(Self::Xz)
        } else if head.starts_with(&[0x28, 0xb5, 0x2f, 0xfd]) {
            Some(Self::Zstd)
        } else if head.len() >= 4 && head.starts_with(b"BZh") && head[3].is_ascii_digit() {
            Some(Self::Bzip2)
        } else if head.starts_with(&[0x04, 0x22, 0x4d, 0x18]) {
            Some(Self::Lz4)
        } else if head.starts_with(b"LZIP") {
            Some(Self::Lzip)
        } else {
            None
        }
    }
}

/// What an archive candidate is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum ArchiveKind {
    /// A tar, plain or in a compression the scan reads: gzip (spec 1683 R3)
    /// and, since spec 1684, zstd.
    Tar(Option<Compression>),
    Zip,
    SevenZip,
    /// A compressed stream the scan does not decode, so it cannot tell
    /// whether it holds an archive (Clarifications Q1).
    Stream(Compression),
    /// A stream in a compression the scan reads (gzip, zstd) whose first
    /// bytes would not decode.
    BadStream(Compression),
}

impl ArchiveKind {
    /// The `format` of a C252 entry.
    pub(crate) fn format(self) -> &'static str {
        match self {
            Self::Tar(_) => "tar",
            Self::Zip => "zip",
            Self::SevenZip => "7z",
            Self::Stream(_) | Self::BadStream(_) => "stream",
        }
    }

    pub(crate) fn compression(self) -> Option<Compression> {
        match self {
            Self::Tar(c) => c,
            Self::Stream(c) | Self::BadStream(c) => Some(c),
            Self::Zip | Self::SevenZip => None,
        }
    }
}

fn has_tar_magic(head: &[u8]) -> bool {
    head.get(TAR_MAGIC_OFFSET..TAR_MAGIC_OFFSET + 5) == Some(b"ustar")
}

/// `ar` (`!<arch>`, `!<thin>`): recognised only to be excluded (#1534).
pub(crate) fn is_ar(head: &[u8]) -> bool {
    head.starts_with(b"!<arch>\n") || head.starts_with(b"!<thin>\n")
}

/// What `head` says before any decoding. A gzip stream is
/// `Stream(Gzip)` here; [`classify`] decides whether it holds a tar.
pub(crate) fn kind(head: &[u8]) -> Option<ArchiveKind> {
    if is_ar(head) {
        return None;
    }
    if has_tar_magic(head) {
        return Some(ArchiveKind::Tar(None));
    }
    if head.starts_with(b"PK\x03\x04") || head.starts_with(b"PK\x05\x06") {
        return Some(ArchiveKind::Zip);
    }
    if head.starts_with(&[b'7', b'z', 0xbc, 0xaf, 0x27, 0x1c]) {
        return Some(ArchiveKind::SevenZip);
    }
    Compression::of(head).map(ArchiveKind::Stream)
}

/// Whether the first 512 decoded bytes of a gzip stream carry the tar
/// magic. `Err` when they do not decode.
pub(crate) fn gzip_holds_tar(reader: impl Read) -> std::io::Result<bool> {
    let mut decoded = Vec::with_capacity(TAR_MAGIC_OFFSET + 5);
    flate2::read::GzDecoder::new(reader)
        .take((TAR_MAGIC_OFFSET + 5) as u64)
        .read_to_end(&mut decoded)?;
    Ok(has_tar_magic(&decoded))
}

/// Spec 1684 (research R7): whether the first 512 decoded bytes of a zstd
/// stream carry the tar magic. `Err` when they do not decode, or the frame's
/// window is over the bound offload bundles use.
pub(crate) fn zstd_holds_tar(reader: impl Read) -> std::io::Result<bool> {
    let decoder = ruzstd::decoding::StreamingDecoder::new_with_max_window_size(
        reader,
        crate::scan_fs::binary::device_code::MAX_ZSTD_WINDOW,
    )
    .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e.to_string()))?;
    let mut decoded = Vec::with_capacity(TAR_MAGIC_OFFSET + 5);
    decoder.take((TAR_MAGIC_OFFSET + 5) as u64).read_to_end(&mut decoded)?;
    Ok(has_tar_magic(&decoded))
}

/// The candidate kind of the file at `path`, given its first bytes.
/// `None`: not an archive candidate, which includes a gzip-compressed
/// single file (spec Edge Cases).
pub(crate) fn classify(path: &Path, head: &[u8]) -> Option<ArchiveKind> {
    match kind(head)? {
        ArchiveKind::Stream(Compression::Gzip) => {
            let file = std::fs::File::open(path).ok()?;
            match gzip_holds_tar(std::io::BufReader::new(file)) {
                Ok(true) => Some(ArchiveKind::Tar(Some(Compression::Gzip))),
                Ok(false) => None,
                Err(_) => Some(ArchiveKind::BadStream(Compression::Gzip)),
            }
        }
        ArchiveKind::Stream(Compression::Zstd) => {
            let file = std::fs::File::open(path).ok()?;
            match zstd_holds_tar(std::io::BufReader::new(file)) {
                Ok(true) => Some(ArchiveKind::Tar(Some(Compression::Zstd))),
                Ok(false) => None,
                Err(_) => Some(ArchiveKind::BadStream(Compression::Zstd)),
            }
        }
        // Spec 1977 (#2016): an Office or OpenDocument file is a document,
        // not an archive candidate.
        ArchiveKind::Zip if super::documents::is_document(path) => None,
        other => Some(other),
    }
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;
    use std::io::Write;

    fn tar_bytes(header_kind: &str) -> Vec<u8> {
        let mut builder = tar::Builder::new(Vec::new());
        let mut header = match header_kind {
            "gnu" => tar::Header::new_gnu(),
            _ => tar::Header::new_ustar(),
        };
        header.set_size(3);
        header.set_mode(0o644);
        header.set_cksum();
        builder.append_data(&mut header, "waybill-fixture.txt", &b"abc"[..]).unwrap();
        builder.into_inner().unwrap()
    }

    fn gzip(bytes: &[u8]) -> Vec<u8> {
        let mut enc = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        enc.write_all(bytes).unwrap();
        enc.finish().unwrap()
    }

    #[test]
    fn magics() {
        assert_eq!(kind(&tar_bytes("ustar")), Some(ArchiveKind::Tar(None)));
        assert_eq!(kind(&tar_bytes("gnu")), Some(ArchiveKind::Tar(None)));
        assert_eq!(kind(b"PK\x03\x04rest"), Some(ArchiveKind::Zip));
        assert_eq!(kind(b"PK\x05\x06rest"), Some(ArchiveKind::Zip));
        assert_eq!(kind(&[b'7', b'z', 0xbc, 0xaf, 0x27, 0x1c, 0]), Some(ArchiveKind::SevenZip));
        assert_eq!(kind(&[0xfd, b'7', b'z', b'X', b'Z', 0, 1]), Some(ArchiveKind::Stream(Compression::Xz)));
        assert_eq!(kind(&[0x28, 0xb5, 0x2f, 0xfd, 1]), Some(ArchiveKind::Stream(Compression::Zstd)));
        assert_eq!(kind(b"BZh91AY"), Some(ArchiveKind::Stream(Compression::Bzip2)));
        assert_eq!(kind(b"BZhx"), None);
        assert_eq!(kind(&[0x04, 0x22, 0x4d, 0x18, 0]), Some(ArchiveKind::Stream(Compression::Lz4)));
        assert_eq!(kind(b"LZIP\x01"), Some(ArchiveKind::Stream(Compression::Lzip)));
        assert_eq!(kind(&[0x1f, 0x8b, 8]), Some(ArchiveKind::Stream(Compression::Gzip)));
        assert_eq!(kind(b"\x7fELF"), None);
    }

    #[test]
    fn pax_header_is_tar() {
        let mut builder = tar::Builder::new(Vec::new());
        builder.append_pax_extensions([("path", &b"waybill-fixture-long"[..])]).unwrap();
        let mut header = tar::Header::new_ustar();
        header.set_size(0);
        header.set_cksum();
        builder.append_data(&mut header, "x", &b""[..]).unwrap();
        assert_eq!(kind(&builder.into_inner().unwrap()), Some(ArchiveKind::Tar(None)));
    }

    #[test]
    fn ar_is_excluded() {
        assert!(is_ar(b"!<arch>\nrest"));
        assert_eq!(kind(b"!<arch>\nrest"), None);
        assert_eq!(kind(b"!<thin>\nrest"), None);
    }

    #[test]
    fn short_input() {
        assert_eq!(kind(b"BZh"), None);
        assert_eq!(kind(b""), None);
        assert_eq!(kind(b"PK"), None);
    }

    #[test]
    fn gzip_peek() {
        assert!(gzip_holds_tar(&gzip(&tar_bytes("ustar"))[..]).unwrap());
        assert!(!gzip_holds_tar(&gzip(b"waybill-fixture man page text")[..]).unwrap());
        let mut truncated = gzip(&tar_bytes("ustar"));
        truncated.truncate(12);
        assert!(gzip_holds_tar(&truncated[..]).is_err());
    }

    #[test]
    fn classify_files() {
        let dir = tempfile::tempdir().unwrap();
        let tgz = dir.path().join("a");
        std::fs::write(&tgz, gzip(&tar_bytes("ustar"))).unwrap();
        let text = dir.path().join("b");
        std::fs::write(&text, gzip(b"plain")).unwrap();
        let bad = dir.path().join("c");
        std::fs::write(&bad, [0x1f, 0x8b, 0xff, 0xff, 0xff]).unwrap();
        let head = |p: &Path| std::fs::read(p).unwrap();
        assert_eq!(classify(&tgz, &head(&tgz)), Some(ArchiveKind::Tar(Some(Compression::Gzip))));
        assert_eq!(classify(&text, &head(&text)), None);
        assert_eq!(classify(&bad, &head(&bad)), Some(ArchiveKind::BadStream(Compression::Gzip)));
    }

    /// Spec 1684 (research R7): zstd is peeked as gzip is.
    #[test]
    fn zstd_streams_are_peeked() {
        use crate::scan_fs::binary::device_code::tests::zstd_frame;
        let dir = tempfile::tempdir().unwrap();
        let tar = tar_bytes("ustar");
        let tzst = dir.path().join("a");
        std::fs::write(&tzst, zstd_frame(&tar, Some(tar.len() as u64), None)).unwrap();
        let text = dir.path().join("b");
        std::fs::write(&text, zstd_frame(b"waybill-fixture text", Some(20), None)).unwrap();
        let bad = dir.path().join("c");
        std::fs::write(&bad, [0x28, 0xb5, 0x2f, 0xfd, 0xff, 0xff, 0xff, 0xff]).unwrap();
        let wide = dir.path().join("d");
        std::fs::write(&wide, zstd_frame(&tar, Some(tar.len() as u64), Some(29))).unwrap();
        let head = |p: &Path| std::fs::read(p).unwrap();
        assert_eq!(classify(&tzst, &head(&tzst)), Some(ArchiveKind::Tar(Some(Compression::Zstd))));
        assert_eq!(classify(&text, &head(&text)), None, "a single compressed file is not an archive");
        assert_eq!(classify(&bad, &head(&bad)), Some(ArchiveKind::BadStream(Compression::Zstd)));
        assert_eq!(classify(&wide, &head(&wide)), Some(ArchiveKind::BadStream(Compression::Zstd)), "window over the bound");
        assert_eq!(ArchiveKind::BadStream(Compression::Zstd).format(), "stream");
        assert_eq!(ArchiveKind::BadStream(Compression::Zstd).compression(), Some(Compression::Zstd));
    }
}
