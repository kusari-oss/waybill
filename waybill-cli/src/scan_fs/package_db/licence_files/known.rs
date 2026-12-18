//! Spec 1977 (#2050, research R3): a licence file whose whole text is a
//! known licence's, identified by the SHA-256 of its normalised body.
//!
//! Spec 1713 rejected naming a licence from its text: approximate matching
//! misidentified real files. This is not that. A body must equal the SPDX
//! reference text's exactly, after the normalisation the SPDX matching
//! guidelines treat as equivalent (case, whitespace, quote and dash
//! variants, `http`/`https`). Only copyright notices and a short title may
//! precede it, and only Apache-2.0's appendix may follow. Variable parts
//! the SPDX templates allow (BSD-3's named holder) are not matched: such a
//! file stays a `LicenseRef` carrying its text.
//!
//! No licence text is embedded, only each body's hash
//! (`specs/1977-repository-document/measurements/licence_bodies.txt`,
//! from SPDX license-list-data `v3.27.0`). On the root licence files of
//! the 17 corpus repositories and caliptra-sw's, the rule identified 15 of
//! 20 and named none wrongly (`measurements/licence_match.txt`).

use sha2::{Digest, Sha256};
use waybill_common::types::license::SpdxExpression;

/// `(id, start phrase, end phrase, SHA-256 of the normalised body)`.
/// BSD-2 and BSD-3 share their phrases and differ in body.
const KNOWN: &[(&str, &str, &str, &str)] = &[
    (
        "Apache-2.0",
        "apache license version 2.0, january 2004",
        "end of terms and conditions",
        "95cef6332b35354c12f9d666ab9ff47002e6f7ef937924896882b2e0cdb7a0d6",
    ),
    (
        "MIT",
        "permission is hereby granted, free of charge,",
        "or other dealings in the software.",
        "56959050891f7b737ac4e803051170c7197f02df73d80bd9a78d968e305bf558",
    ),
    (
        "BSD-2-Clause",
        "redistribution and use in source and binary forms",
        "even if advised of the possibility of such damage.",
        "a63ef1112ebbd402f4b08567180951af8e947e407c24ee835882c6ffa65195d0",
    ),
    (
        "BSD-3-Clause",
        "redistribution and use in source and binary forms",
        "even if advised of the possibility of such damage.",
        "e67a28b98bc45809b4963df778c62512492386503bfb2d148039abcf2d3525a7",
    ),
    (
        "ISC",
        "permission to use, copy, modify, and",
        "performance of this software.",
        "adb32713ffc84150d6a957c34528233536ce29dd918e04322753d8856a2adfb4",
    ),
    (
        "MPL-2.0",
        "mozilla public license version 2.0",
        "defined by the mozilla public license, v. 2.0.",
        "90e024818361d7a2343eb595cc9deaa86a051550dcafa36d585e5665af28f0d5",
    ),
];

/// Apache-2.0's appendix, which may follow its body.
const APACHE_APPENDIX: &str = "appendix: how to apply";

/// Lowercase; one quote and one dash character; `https://` as `http://`;
/// whitespace runs collapsed; trimmed.
fn normalise(text: &str) -> String {
    let mapped: String = text
        .chars()
        .map(|c| match c {
            '\'' | '`' | '\u{2018}' | '\u{2019}' | '\u{201a}' | '\u{201b}' | '\u{201c}' | '\u{201d}' | '\u{201e}' | '\u{2033}' => '"',
            '\u{2010}'..='\u{2015}' | '\u{2212}' => '-',
            c => c,
        })
        .flat_map(char::to_lowercase)
        .collect();
    let mapped = mapped.replace("https://", "http://");
    mapped.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Whether every line before the one the body starts on is blank, a
/// copyright notice, or a title (at most 80 characters, naming a licence).
fn preamble_ok(text: &str, start: &str) -> bool {
    let head: String = start.split(' ').take(2).collect::<Vec<_>>().join(" ");
    for line in text.lines() {
        let n = normalise(line);
        if n.starts_with(&head) {
            return true;
        }
        let lower = line.to_lowercase();
        let notice = lower.contains("copyright") || lower.contains("(c)") || line.contains('\u{a9}') || lower.contains("all rights reserved");
        if n.is_empty() || notice || (n.chars().count() <= 80 && n.contains("licen")) {
            continue;
        }
        return false;
    }
    false
}

/// The SPDX identifier whose exact body `text` is, if exactly one is.
pub(crate) fn identify(text: &str) -> Option<SpdxExpression> {
    let t = normalise(text);
    let mut hits = KNOWN.iter().filter(|(id, start, end, hash)| {
        let Some(i) = t.find(start) else { return false };
        let Some(j) = t[i..].find(end).map(|j| i + j + end.len()) else { return false };
        let body = &t[i..j];
        if hex(&Sha256::digest(body.as_bytes())) != *hash {
            return false;
        }
        let after = t[j..].trim();
        if !after.is_empty() && !(*id == "Apache-2.0" && after.starts_with(APACHE_APPENDIX)) {
            return false;
        }
        preamble_ok(text, start)
    });
    let (id, ..) = hits.next()?;
    if hits.next().is_some() {
        return None;
    }
    SpdxExpression::try_canonical(id).ok()
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;

    /// waybill's own `LICENSE`: the Apache-2.0 text, measured as an exact
    /// body match (`measurements/licence_match.py`).
    const APACHE: &str = include_str!("../../../../../LICENSE");

    const MIT_BODY: &str = "Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the \"Software\"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED \"AS IS\", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
";

    const BSD3_BODY: &str = "Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are met:

1. Redistributions of source code must retain the above copyright notice, this
   list of conditions and the following disclaimer.

2. Redistributions in binary form must reproduce the above copyright notice,
   this list of conditions and the following disclaimer in the documentation
   and/or other materials provided with the distribution.

3. Neither the name of the copyright holder nor the names of its
   contributors may be used to endorse or promote products derived from
   this software without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS \"AS IS\"
AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE
IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE
DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE
FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL
DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR
SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER
CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY,
OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
";

    fn id(text: &str) -> Option<String> {
        identify(text).map(|e| e.as_str().to_string())
    }

    #[test]
    fn s1977_known_bodies_are_identified() {
        assert_eq!(id(APACHE).as_deref(), Some("Apache-2.0"));
        assert_eq!(id(&format!("MIT License\n\nCopyright (c) 2026 waybill-fixture\n\n{MIT_BODY}")).as_deref(), Some("MIT"));
        assert_eq!(id(&format!("Copyright 2026 waybill-fixture. All rights reserved.\n\n{BSD3_BODY}")).as_deref(), Some("BSD-3-Clause"));
    }

    /// BSD-2 is BSD-3 without its third clause (measured: the SPDX texts
    /// differ only there); the hashes tell them apart.
    #[test]
    fn s1977_bsd2_and_bsd3_are_distinguished() {
        let start = BSD3_BODY.find("3. Neither").unwrap();
        let end = BSD3_BODY.find("THIS SOFTWARE").unwrap();
        let bsd2 = format!("{}{}", &BSD3_BODY[..start], &BSD3_BODY[end..]);
        assert_eq!(id(&bsd2).as_deref(), Some("BSD-2-Clause"));
        assert_eq!(id(BSD3_BODY).as_deref(), Some("BSD-3-Clause"));
    }

    #[test]
    fn s1977_near_misses_are_not_identified() {
        // A changed word.
        assert_eq!(id(&APACHE.replacen("perpetual", "temporary", 1)), None);
        // Text after the body.
        assert_eq!(id(&format!("{MIT_BODY}\nExcept for the following files, which are GPL-3.0.\n")), None);
        // A line before the body that is neither a notice nor a title.
        assert_eq!(id(&format!("This project bundles third-party code under other terms, listed below.\n\n{MIT_BODY}")), None);
        // BSD-3 naming its holder: SPDX's template allows it; exact does not.
        assert_eq!(id(&BSD3_BODY.replace("the copyright holder nor the names of its", "Waybill Fixture nor the names of its")), None);
    }

    #[test]
    fn s1977_whitespace_quotes_and_case_do_not_matter() {
        // Re-wrapped at 40 columns.
        let mut reflowed = String::new();
        let mut width = 0;
        for word in MIT_BODY.split_whitespace() {
            if width + word.len() > 40 {
                reflowed.push('\n');
                width = 0;
            } else if width > 0 {
                reflowed.push(' ');
                width += 1;
            }
            reflowed.push_str(word);
            width += word.len();
        }
        assert_eq!(id(&reflowed).as_deref(), Some("MIT"));
        assert_eq!(id(&MIT_BODY.replace('"', "\u{201c}")).as_deref(), Some("MIT"));
    }
}
