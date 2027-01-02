//! The operator's overrides of the root component's identity (milestone
//! 077): `--root-name`, `--root-version`, `--root-purl-type`, `--no-root-purl`,
//! `--root-purl` and `--root-cpe`. Spec 2025 moved it here from
//! `waybill-sbom/src/generate/mod.rs`, which re-exports it, because the root
//! selector reads it.

/// Milestone 077 — operator-supplied overrides for the root component
/// identity. See `ScanArtifacts::root_override`.
///
/// When `is_active()` returns true, per-format builders MUST:
/// 1. Replace the auto-derived root component name/version with the
///    override values (where each is `Some(_)`); the unset half falls
///    through to the existing auto-derivation.
/// 2. Filter manifest-derived main-module components (identified by
///    `waybill:component-role = main-module`) from the emitted
///    `components[]` array per the 2026-05-06 clean-replacement
///    clarification (Q2). The future demote-to-library follow-up is
///    tracked as GitHub issue #151.
#[derive(Debug, Clone, Default)]
pub struct RootComponentOverride {
    /// When `Some(name)`, replaces the auto-derived
    /// `metadata.component.name` (CDX) / main-module `Package.name`
    /// (SPDX 2.3) / root element name (SPDX 3) with `name`. Validated
    /// at CLI parse per VR-077-001.
    pub name: Option<String>,
    /// When `Some(version)`, replaces the auto-derived version field
    /// across all three formats. Validated at CLI parse per VR-077-001.
    pub version: Option<String>,
    /// Override the type segment of the root component's PURL.
    /// `None` keeps the default `generic`. `Some("golang")` produces
    /// `pkg:golang/<name>@<version>` instead of `pkg:generic/...`.
    /// Validated at CLI parse against the purl-spec type charset
    /// (`^[a-z][a-z0-9.+-]*$`). REQUIRES `name` to be `Some`.
    /// Mutually exclusive with `omit_purl`.
    pub purl_type: Option<String>,
    /// When `true`, the root component is emitted WITHOUT a PURL at
    /// all. CDX: `metadata.component.purl` field absent. SPDX 2.3: no
    /// `purl` entry in the root Package's `externalRefs[]`. SPDX 3:
    /// no `software_packageUrl` AND no `externalIdentifier[]` entry
    /// with `externalIdentifierType: "packageUrl"`. REQUIRES `name`
    /// to be `Some`. Mutually exclusive with `purl_type`.
    pub omit_purl: bool,
    /// Issue #359 — operator-supplied full PURL string. When `Some(_)`,
    /// it WINS over every other field on this struct:
    /// `build_subject_purl` returns the value verbatim, and the BOM
    /// subject's name/version are parsed from the PURL itself (the
    /// `Purl` newtype validates at construction time, so the parse
    /// can't fail at emission). Mutually exclusive at the CLI layer
    /// with `name`/`version`/`purl_type`/`omit_purl` (clap
    /// `conflicts_with`) so combinations of "full PURL" + "override
    /// one piece of the PURL" can't reach the emission code.
    pub full_purl: Option<String>,
    /// Name parsed out of `full_purl` at CLI-flag construction time.
    /// Surfaces in `metadata.component.name` (CDX) / root
    /// `Package.name` (SPDX 2.3) / root element name (SPDX 3). Set
    /// only when `full_purl` is `Some(_)`.
    pub full_purl_name: Option<String>,
    /// Version parsed out of `full_purl` at CLI-flag construction
    /// time. Surfaces in `metadata.component.version` / `versionInfo`
    /// / `software_packageVersion`. Set only when `full_purl` is
    /// `Some(_)`.
    pub full_purl_version: Option<String>,
    /// Spec 1491 (#1413): `--root-cpe` values, for a subject that is not a
    /// scanned component (a synthetic placeholder, or one named by
    /// `--root-name` / `--root-purl`). The first is the primary CPE. Empty
    /// for a main-module subject, whose component carries them instead.
    /// Not part of `is_active`: a CPE names the subject, it does not replace
    /// it.
    pub cpes: Vec<waybill_common::types::cpe::Cpe>,
}

impl RootComponentOverride {
    /// Returns true iff at least one field is set. Used by per-format
    /// builders to decide whether to filter manifest-derived main-
    /// module components from the emitted `components[]` array per
    /// the 2026-05-06 clean-replacement clarification.
    pub fn is_active(&self) -> bool {
        self.name.is_some()
            || self.version.is_some()
            || self.purl_type.is_some()
            || self.omit_purl
            || self.full_purl.is_some()
    }

    /// Build the PURL string for the BOM subject given the resolved
    /// name + version. Issue #359 takes precedence: when `full_purl`
    /// is `Some(_)` the operator's verbatim PURL string is returned
    /// (already validated by `Purl::new` at CLI parse time, so
    /// downstream emission can trust it). Otherwise the existing
    /// milestone-077 behavior applies — `None` for `omit_purl`,
    /// `pkg:<type>/<name>@<version>` for everything else, with name +
    /// version percent-encoded per RFC 3986.
    pub fn build_subject_purl(&self, name: &str, version: &str) -> Option<String> {
        if let Some(full) = &self.full_purl {
            return Some(full.clone());
        }
        if self.omit_purl {
            return None;
        }
        let type_token = self.purl_type.as_deref().unwrap_or("generic");
        Some(format!(
            "pkg:{type_token}/{}@{}",
            percent_encode_purl_name(name),
            percent_encode_purl_name(version),
        ))
    }

    /// Issue #359 — resolved BOM-subject name. Returns the
    /// PURL-parsed name when `full_purl` is set; otherwise falls back
    /// to the discrete `name` override; otherwise `None` (caller uses
    /// the auto-derived name). Callers MUST prefer this over reading
    /// `self.name` directly so the new flag's parsed name is honored.
    pub fn resolved_name(&self) -> Option<&str> {
        if let Some(n) = self.full_purl_name.as_deref() {
            return Some(n);
        }
        self.name.as_deref()
    }

    /// Issue #359 — resolved BOM-subject version. See
    /// [`Self::resolved_name`] for the precedence contract.
    pub fn resolved_version(&self) -> Option<&str> {
        if let Some(v) = self.full_purl_version.as_deref() {
            return Some(v);
        }
        self.version.as_deref()
    }
}

/// Milestone 077 — RFC 3986 percent-encoding for the PURL `name`
/// segment when the operator-supplied `--root-name` / `--root-version`
/// override is in play.
///
/// Per RFC 3986 §2.3 (Unreserved Characters), preserves
/// `[A-Za-z0-9._~-]` verbatim and percent-encodes everything else
/// (UTF-8-aware: non-ASCII characters expand to multi-byte
/// percent-encoded runs of `%XX` per RFC 3986 §2.5).
///
/// This helper is **only** used on the override-active emission path.
/// Non-override paths continue to use `encode_purl_segment` (CDX) or
/// `url_friendly` (SPDX 3) to preserve byte-identical alpha.17 output
/// per FR-009 / SC-002 / SC-010. Per research §1, the existing helpers
/// are not refactored to use percent-encoding because consolidating
/// would risk regressing existing fixture goldens.
pub fn percent_encode_purl_name(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for byte in s.bytes() {
        let is_unreserved = byte.is_ascii_alphanumeric()
            || matches!(byte, b'-' | b'.' | b'_' | b'~');
        if is_unreserved {
            out.push(byte as char);
        } else {
            // Uppercase hex per RFC 3986 §2.1 ("uppercase letters
            // SHOULD be used"); matches the CDX `encode_purl_segment`
            // helper's case convention.
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;

    // -------- Milestone 077 — RootComponentOverride::is_active --------

    #[test]
    fn root_override_default_is_inactive() {
        let o = RootComponentOverride::default();
        assert!(!o.is_active());
    }

    #[test]
    fn root_override_name_only_is_active() {
        let o = RootComponentOverride {
            name: Some("widget-svc".to_string()),
            version: None,
        ..Default::default()
    };
        assert!(o.is_active());
    }

    #[test]
    fn root_override_version_only_is_active() {
        let o = RootComponentOverride {
            name: None,
            version: Some("1.2.3".to_string()),
        ..Default::default()
    };
        assert!(o.is_active());
    }

    #[test]
    fn root_override_both_fields_is_active() {
        let o = RootComponentOverride {
            name: Some("widget-svc".to_string()),
            version: Some("1.2.3".to_string()),
        ..Default::default()
    };
        assert!(o.is_active());
    }

    // -------- Milestone 077 — percent_encode_purl_name --------

    #[test]
    fn percent_encode_purl_name_passthrough_for_unreserved() {
        // RFC 3986 §2.3 unreserved set: ALPHA / DIGIT / "-" / "." / "_" / "~"
        let s = "abc-123_xyz.foo~bar";
        assert_eq!(percent_encode_purl_name(s), s);
    }

    #[test]
    fn percent_encode_purl_name_encodes_ascii_reserved() {
        // npm-scoped name shape: `@` and `/` percent-encoded.
        assert_eq!(
            percent_encode_purl_name("@acme/widget-svc"),
            "%40acme%2Fwidget-svc"
        );
    }

    #[test]
    fn percent_encode_purl_name_encodes_utf8_multibyte() {
        // UTF-8 multi-byte run for an emoji (4 bytes) → four `%XX`
        // sequences.
        let encoded = percent_encode_purl_name("foo🎉bar");
        // The emoji 🎉 (U+1F389) encodes as 0xF0 0x9F 0x8E 0x89.
        assert_eq!(encoded, "foo%F0%9F%8E%89bar");
    }

    #[test]
    fn percent_encode_purl_name_empty_returns_empty() {
        assert_eq!(percent_encode_purl_name(""), "");
    }

    #[test]
    fn percent_encode_purl_name_all_url_syntax_chars() {
        // `?` and `#` are rejected at parse, but other URL-reserved
        // characters (e.g., `@`, `/`, `:`, `+`, ` `) MUST encode.
        assert_eq!(
            percent_encode_purl_name("a@b/c:d+e f"),
            "a%40b%2Fc%3Ad%2Be%20f"
        );
    }
}
