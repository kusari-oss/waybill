//! Spec 1713 (research R3, R5, R6): what one licence file gives.
//!
//! In order: an `SPDX-License-Identifier` header in the first 4 KiB; a
//! Debian machine-readable copyright file; otherwise the file's text,
//! carried under a `LicenseRef-` named for its bytes. A licence is never
//! named from an approximate match of its text: measured, that
//! misidentifies real files
//! (`specs/1713-installed-tree-licences/measurements/licence_probe.txt`).
//! Spec 1977 adds one step before the text: a known licence's exact body
//! (`known.rs`).

use data_encoding::BASE32_NOPAD;
use sha2::{Digest, Sha256};
use waybill_common::types::license::SpdxExpression;

/// Cap on bytes read for an `SPDX-License-Identifier:` header (milestone
/// 057): the header is conventionally on the first line.
pub(crate) const LICENSE_READ_LIMIT: usize = 4 * 1024;

/// SPDX header marker per <https://spdx.dev/specifications/>.
pub(crate) const SPDX_HEADER_MARKER: &str = "SPDX-License-Identifier:";

/// Research R6: the largest licence file carried. Measured largest on the
/// ROCm SDK is 15,014 bytes; Debian copyright files are capped the same.
pub(crate) const MAX_LICENCE_TEXT_BYTES: usize = 128 * 1024;

/// The value of an `SPDX-License-Identifier:` header in `text`, without a
/// trailing comment closer (`-->`, `*/`). `None` when absent or empty.
/// Milestone 057's parser, shared since spec 1713.
pub(crate) fn extract_spdx_header(text: &str) -> Option<&str> {
    let idx = text.find(SPDX_HEADER_MARKER)?;
    let after = &text[idx + SPDX_HEADER_MARKER.len()..];
    let line_end = after.find(['\n', '\r']).unwrap_or(after.len());
    let mut s = after[..line_end].trim();
    if let Some(stripped) = s.strip_suffix("-->") {
        s = stripped.trim();
    }
    if let Some(stripped) = s.strip_suffix("*/") {
        s = stripped.trim();
    }
    if s.is_empty() {
        None
    } else {
        Some(s)
    }
}

/// `LicenseRef-` plus 16 base32 characters of SHA-256 of the bytes (R5):
/// one text gives one reference, in every document and every package.
pub(crate) fn licence_ref(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let encoded = BASE32_NOPAD.encode(&digest);
    format!("LicenseRef-{}", &encoded[..16])
}

/// Why a licence file gave nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Unread {
    Unreadable,
    OverSizeLimit,
    NotUtf8,
}

impl Unread {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Unreadable => "unreadable",
            Self::OverSizeLimit => "over-size-limit",
            Self::NotUtf8 => "not-utf8",
        }
    }
}

/// What a licence file gives (data-model "Licence").
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum FileLicence {
    /// The file names its licence: an SPDX header or Debian `License:` values.
    Stated(Vec<SpdxExpression>),
    /// The file's text, under its reference.
    Text { reference: String, text: String },
    Unread(Unread),
}

impl FileLicence {
    /// Spec 1977: what the file gave, for C339's `licence-files`: its
    /// expression(s), its `LicenseRef`, or `unread:<reason>`.
    pub(crate) fn describe(&self) -> String {
        match self {
            Self::Stated(v) => v.iter().map(|e| e.as_str().to_string()).collect::<Vec<_>>().join(" AND "),
            Self::Text { reference, .. } => reference.clone(),
            Self::Unread(u) => format!("unread:{}", u.as_str()),
        }
    }
}

/// Research R3. `bytes` are the file's whole contents, already capped by
/// the reader (a larger file never reaches here).
pub(crate) fn classify(bytes: &[u8]) -> FileLicence {
    let Ok(text) = std::str::from_utf8(bytes) else {
        return FileLicence::Unread(Unread::NotUtf8);
    };
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut head_end = text.len().min(LICENSE_READ_LIMIT);
    while !text.is_char_boundary(head_end) {
        head_end -= 1;
    }
    if let Some(raw) = extract_spdx_header(&text[..head_end]) {
        if let Ok(expr) = SpdxExpression::try_canonical(raw) {
            return FileLicence::Stated(vec![expr]);
        }
    }
    if let Some(stated) = crate::scan_fs::package_db::copyright::dep5_licenses(text) {
        if !stated.is_empty() {
            return FileLicence::Stated(stated);
        }
    }
    // Spec 1977 (research R3): a known licence's exact body.
    if let Some(expr) = super::known::identify(text) {
        return FileLicence::Stated(vec![expr]);
    }
    FileLicence::Text { reference: licence_ref(bytes), text: text.to_string() }
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;

    #[test]
    fn a_valid_header_is_stated() {
        let f = classify(b"SPDX-License-Identifier: MIT\n\nsome text\n");
        assert_eq!(f, FileLicence::Stated(vec![SpdxExpression::try_canonical("MIT").unwrap()]));
    }

    #[test]
    fn a_header_after_4_kib_is_not_read() {
        let mut b = "x\n".repeat(2100).into_bytes();
        b.extend_from_slice(b"SPDX-License-Identifier: MIT\n");
        assert!(matches!(classify(&b), FileLicence::Text { .. }));
    }

    #[test]
    fn an_invalid_header_falls_back_to_text() {
        let b = b"SPDX-License-Identifier: Not A Valid ( Expression\n";
        assert!(matches!(classify(b), FileLicence::Text { .. }));
    }

    #[test]
    fn a_dep5_file_is_stated() {
        let b = b"Format: https://www.debian.org/doc/packaging-manuals/copyright-format/1.0/\n\nFiles: *\nCopyright: x\nLicense: Apache-2.0\n";
        assert_eq!(classify(b), FileLicence::Stated(vec![SpdxExpression::try_canonical("Apache-2.0").unwrap()]));
    }

    #[test]
    fn plain_text_keeps_the_text_under_a_stable_reference() {
        let b = b"Waybill fixture licence\n";
        let FileLicence::Text { reference, text } = classify(b) else { panic!("expected text") };
        assert_eq!(text, "Waybill fixture licence\n");
        assert_eq!(reference, licence_ref(b));
        assert_eq!(reference, licence_ref(b), "deterministic");
        assert_ne!(reference, licence_ref(b"other"));
        assert!(reference.len() == "LicenseRef-".len() + 16);
        assert!(reference["LicenseRef-".len()..].chars().all(|c| c.is_ascii_alphanumeric()), "SPDX idstring");
        assert!(SpdxExpression::try_canonical(&reference).is_ok(), "{reference}");
    }

    #[test]
    fn non_utf8_is_unread() {
        assert_eq!(classify(b"licence \xff\xfe"), FileLicence::Unread(Unread::NotUtf8));
    }

    #[test]
    fn a_bom_is_ignored_for_the_header() {
        let f = classify("\u{feff}SPDX-License-Identifier: MIT\n".as_bytes());
        assert!(matches!(f, FileLicence::Stated(_)));
    }
}
