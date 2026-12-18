//! Spec 1977 (#2016): Office Open XML and OpenDocument files are documents,
//! not archives (`contracts/office-documents.md`).
//!
//! Both are zip containers, so archive detection's magic bytes cannot tell
//! them from a jar, a NuGet package or an EPUB book. The zip's own entries
//! can. Measured on real files (`measurements/office_probe.txt`):
//! - Office Open XML has `[Content_Types].xml` and a main part
//!   (`word/document.xml`, `xl/workbook.xml`, `ppt/presentation.xml`).
//!   The content-types part alone also appears in NuGet packages, and in
//!   caliptra-sw's spreadsheet it lies past the first kilobyte, so the
//!   central directory is read;
//! - OpenDocument's first entry is `mimetype`, stored, naming
//!   `application/vnd.oasis.opendocument.*`. EPUB uses the same layout
//!   with `application/epub+zip`.
//!
//! A document is not software and gives no component, so it is not a
//! container the scan failed to open either.

use std::io::Read;
use std::path::Path;

/// The main part one Office Open XML kind cannot be without.
const OOXML_MAIN_PARTS: &[&str] = &["word/document.xml", "xl/workbook.xml", "ppt/presentation.xml"];

const ODF_MIMETYPE_PREFIX: &[u8] = b"application/vnd.oasis.opendocument.";

/// Whether the zip at `path` is an Office Open XML or OpenDocument file.
/// A zip that cannot be read is not (it stays an archive).
pub(crate) fn is_document(path: &Path) -> bool {
    let Ok(file) = std::fs::File::open(path) else { return false };
    let Ok(mut zip) = zip::ZipArchive::new(std::io::BufReader::new(file)) else { return false };
    let names: std::collections::HashSet<&str> = zip.file_names().collect();
    if names.contains("[Content_Types].xml") && OOXML_MAIN_PARTS.iter().any(|p| names.contains(p)) {
        return true;
    }
    let Ok(first) = zip.by_index(0) else { return false };
    if first.name() != "mimetype" || first.compression() != zip::CompressionMethod::Stored {
        return false;
    }
    let mut head = Vec::with_capacity(80);
    if first.take(80).read_to_end(&mut head).is_err() {
        return false;
    }
    head.starts_with(ODF_MIMETYPE_PREFIX)
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;
    use std::io::Write;
    use zip::write::FileOptions;

    /// A zip holding `entries` in order; the first stored when `stored`.
    fn zip_file(dir: &Path, name: &str, entries: &[(&str, &[u8])], stored: bool) -> std::path::PathBuf {
        let p = dir.join(name);
        let mut w = zip::ZipWriter::new(std::fs::File::create(&p).unwrap());
        for (i, (n, body)) in entries.iter().enumerate() {
            let method = if stored && i == 0 { zip::CompressionMethod::Stored } else { zip::CompressionMethod::Deflated };
            w.start_file(*n, FileOptions::default().compression_method(method)).unwrap();
            w.write_all(body).unwrap();
        }
        w.finish().unwrap();
        p
    }

    #[test]
    fn s1977_office_and_opendocument_are_documents() {
        let d = tempfile::tempdir().unwrap();
        let filler = vec![b'x'; 4096];
        // The content-types part last, past the first kilobyte, as in
        // caliptra-sw's spreadsheet.
        let xlsx = zip_file(d.path(), "t.xlsx", &[("xl/comments1.xml", &filler), ("xl/workbook.xml", b"<w/>"), ("[Content_Types].xml", b"<t/>")], false);
        let docx = zip_file(d.path(), "t.docx", &[("[Content_Types].xml", b"<t/>"), ("word/document.xml", b"<d/>")], false);
        let pptx = zip_file(d.path(), "t.pptx", &[("[Content_Types].xml", b"<t/>"), ("ppt/presentation.xml", b"<p/>")], false);
        let odt = zip_file(d.path(), "t.odt", &[("mimetype", b"application/vnd.oasis.opendocument.text"), ("content.xml", b"<c/>")], true);
        for p in [xlsx, docx, pptx, odt] {
            assert!(is_document(&p), "{}", p.display());
        }
    }

    #[test]
    fn s1977_packages_and_books_are_not() {
        let d = tempfile::tempdir().unwrap();
        let nupkg = zip_file(
            d.path(),
            "x.nupkg",
            &[("_rels/.rels", b"<r/>"), ("x.nuspec", b"<n/>"), ("lib/net6.0/x.dll", b"MZ"), ("[Content_Types].xml", b"<t/>")],
            false,
        );
        let epub = zip_file(d.path(), "x.epub", &[("mimetype", b"application/epub+zip"), ("META-INF/container.xml", b"<c/>")], true);
        let jar = zip_file(d.path(), "x.jar", &[("META-INF/MANIFEST.MF", b"Manifest-Version: 1.0\n")], false);
        // ODF's mimetype, but compressed: not the OpenDocument layout.
        let odt_deflated = zip_file(d.path(), "y.odt", &[("mimetype", b"application/vnd.oasis.opendocument.text")], false);
        let broken = d.path().join("broken.zip");
        std::fs::write(&broken, b"PK\x03\x04 not a zip at all").unwrap();
        for p in [nupkg, epub, jar, odt_deflated, broken] {
            assert!(!is_document(&p), "{}", p.display());
        }
    }
}
