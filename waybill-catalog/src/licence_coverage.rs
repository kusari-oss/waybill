//! Licence coverage a reader reports (spec 2025: moved from
//! `package_db::licence_files::attach`, so the Homebrew reader can fill it).

/// Homebrew's part of C264 (FR-012).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HomebrewCoverage {
    /// Formula sources read.
    pub read: usize,
    /// Of those, with no `license` stanza.
    pub absent: usize,
    /// `(formula, reason)`, for a stanza not read.
    pub unread: Vec<(String, &'static str)>,
}
