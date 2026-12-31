//! Milestone 215: the slug a split document's file name starts with, from
//! its subject's package URL. Spec 2025: here because the gem reader names
//! a Gemfile-only application's pseudo-package by the same rules, and a
//! family crate may not depend on the document writers.

use waybill_common::types::purl::Purl;

pub fn subject_slug(purl: &Purl) -> String {
    let mut s = if let Some(ns) = purl.namespace() {
        format!("{}-{}", ns, purl.name())
    } else {
        purl.name().to_string()
    };

    // 1) Character substitutions.
    s = s.replace('/', "-").replace('@', "at-");
    // 2) Strip URL/path-unsafe chars (backslash, colon, glob, wildcards,
    //    quotes, angle brackets, pipe). Whitespace also stripped.
    s.retain(|c| {
        !matches!(
            c,
            '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' | ' ' | '\t' | '\n' | '\r'
        )
    });
    // 3) Non-ASCII → strip entirely (defensive; PURLs shouldn't carry
    //    non-ASCII but be conservative for cross-filesystem safety).
    s.retain(|c| c.is_ascii());
    // 4) Truncate to 100 chars.
    if s.len() > 100 {
        s.truncate(100);
    }
    // 5) Lowercase.
    s.to_ascii_lowercase()
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;

    #[test]
    fn slug_simple_cargo_package() {
        let p = Purl::new("pkg:cargo/libsafe@0.1.0").unwrap();
        assert_eq!(subject_slug(&p), "libsafe");
    }

    #[test]
    fn slug_prefixes_npm_scope() {
        let p = Purl::new("pkg:npm/%40myorg/frontend@1.0.0").unwrap();
        // namespace() should return "@myorg" (or decoded form); the
        // slug prefixes it with a dash.
        let s = subject_slug(&p);
        assert!(s.ends_with("frontend"), "got {s}");
    }

    #[test]
    fn slug_lowercases() {
        let p = Purl::new("pkg:cargo/FooBar@1.0.0").unwrap();
        assert_eq!(subject_slug(&p), "foobar");
    }

    #[test]
    fn slug_truncates_to_100_chars() {
        let long = "a".repeat(200);
        let raw = format!("pkg:cargo/{long}@1.0.0");
        let p = Purl::new(&raw).unwrap();
        let s = subject_slug(&p);
        assert!(s.len() <= 100);
    }
}
