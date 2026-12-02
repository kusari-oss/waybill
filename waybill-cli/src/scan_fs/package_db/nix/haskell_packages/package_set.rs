//! Parse a pinned revision's generated Haskell package set (milestone 926).
//!
//! `pkgs/development/haskell-modules/hackage-packages.nix` maps a package
//! name to the exact version and source hash nixpkgs builds it from. At
//! revision `a799d3e3` it is 16,634,427 bytes holding 19,437 derivation
//! blocks that resolve to 19,058 unique names.
//!
//! Shape, verbatim from that revision:
//!
//! ```text
//!   th-compat = callPackage (
//!     { mkDerivation, base, hspec, ... }:
//!     mkDerivation {
//!       pname = "th-compat";
//!       version = "0.1.7";
//!       sha256 = "1zym9yia0is8wxfd6d1ldwvvghwxg4ww3y4lrxnyb2nk60ig29ly";
//! ```
//!
//! Two details a parser gets wrong on the first try:
//!
//! - The attribute name is **unquoted** unless the package name is not a
//!   valid Nix identifier. A parser keyed on `"name" =` finds almost nothing.
//!   This parser reads `pname` from inside the derivation instead, which is
//!   quoted and always present.
//! - A name may be defined more than once (19,437 blocks, 19,058 names).
//!   Later bindings shadow earlier ones in a Nix attribute set, so
//!   construction is last-wins.

use std::collections::HashMap;
use std::sync::OnceLock;

use regex::Regex;

use super::nix_base32;

/// A license as the pinned revision declares it (milestone 1273, FR-010).
///
/// Two states rather than one string, so FR-011's "uncanonicalised" is a
/// property of the type rather than a convention a caller has to remember.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum DeclaredLicense {
    /// Canonicalised through `SpdxExpression::try_canonical`.
    Canonical(waybill_common::types::license::SpdxExpression),
    /// FR-011 — preserved exactly as declared, and recorded as
    /// uncanonicalised rather than presented as a canonical expression.
    ///
    /// Measured population at revision `a799d3e3`: 586 unversioned strings
    /// (`"GPL"` 438, `"LGPL"` 143, `"AGPL"` 5) plus `publicDomain` (313),
    /// which has no clean SPDX identifier.
    Uncanonical(String),
}

impl DeclaredLicense {
    pub(crate) fn as_declared(&self) -> String {
        match self {
            Self::Canonical(e) => e.as_str().to_string(),
            Self::Uncanonical(s) => s.clone(),
        }
    }

    pub(crate) fn is_canonical(&self) -> bool {
        matches!(self, Self::Canonical(_))
    }
}

/// `lib.licenses.<attr>` → SPDX identifier.
///
/// The whole vocabulary at revision `a799d3e3`: **15 names**, measured by
/// `specs/1273-haskell-nixpkgs-truthfulness/measurements/license-shapes.sh`,
/// covering 14,481 of 19,437 declarations. A lookup table, not a nixpkgs
/// evaluation — which is what makes FR-010 affordable without the `nix`
/// binary FR-021 and FR-022 forbid.
///
/// A name absent from this table is NOT guessed at. It becomes
/// `Uncanonical`, carrying the attribute name as declared, because inventing
/// an SPDX id for an attribute nobody measured is how a license field stops
/// being evidence.
fn spdx_for_attribute(attr: &str) -> Option<&'static str> {
    Some(match attr {
        "bsd3" => "BSD-3-Clause",
        "bsd2" => "BSD-2-Clause",
        "bsdOriginal" => "BSD-4-Clause",
        "mit" => "MIT",
        "isc" => "ISC",
        "asl20" => "Apache-2.0",
        "mpl20" => "MPL-2.0",
        "gpl2Only" => "GPL-2.0-only",
        "gpl3Only" => "GPL-3.0-only",
        "lgpl2Only" => "LGPL-2.0-only",
        "lgpl21Only" => "LGPL-2.1-only",
        "lgpl21Plus" => "LGPL-2.1-or-later",
        "lgpl3Only" => "LGPL-3.0-only",
        "agpl3Only" => "AGPL-3.0-only",
        // `publicDomain` is deliberately absent: nixpkgs means "no
        // copyright asserted", and SPDX has no identifier for that. It is
        // FR-011's case and reaches the document as declared.
        _ => return None,
    })
}

/// Classify one `license = ...;` right-hand side.
///
/// Four families, measured to partition the file exactly (14,481 + 3,962 +
/// 994 = 19,437 declarations at revision `a799d3e3`; 14,109 + 981 + 3,564 =
/// 18,654 at `5ae3b07d`):
///
/// 1. `lib.licenses.<attr>` — mapped through [`spdx_for_attribute`].
/// 2. `lib.meta.getLicenseFromSpdxId "<id>"` — already SPDX; canonicalised.
/// 3. a bare string — canonicalised if it parses (48 of 994 do), otherwise
///    preserved.
/// 4. `lib.licensesSpdx."<id>"` (#1477) — family 2's spelling from 2025-11
///    to 2026-03; treated identically.
///
/// `None` for a declaration that asserts the license is **not known**
/// (FR-011a). `"unknown"` is 360 of the 994 bare strings, and publishing the
/// string `unknown` into a `licenses[]` array is worse than an absent field:
/// a consumer filtering for components with no license information would not
/// find it, so the document would answer "what is this licensed under" with
/// a value that is not a license.
pub(crate) fn classify_license(raw: &str) -> Option<DeclaredLicense> {
    use waybill_common::types::license::SpdxExpression;
    let t = raw.trim();

    let canonical_or_declared = |text: &str| -> DeclaredLicense {
        match SpdxExpression::try_canonical(text) {
            Ok(e) => DeclaredLicense::Canonical(e),
            Err(_) => DeclaredLicense::Uncanonical(text.to_string()),
        }
    };

    // Family 2 — an explicit SPDX id. Family 4 (#1477), `lib.licensesSpdx."<id>"`,
    // is the same declaration in the spelling nixpkgs used from 2025-11 to
    // 2026-03 (`5ae3b07d`, `5b2c2d84`), where family 2 has 0 occurrences.
    if let Some(rest) = t
        .strip_prefix("lib.meta.getLicenseFromSpdxId")
        .or_else(|| t.strip_prefix("lib.licensesSpdx."))
    {
        let inner = rest.trim().trim_start_matches('"').trim_end_matches('"');
        if inner.is_empty() {
            return None;
        }
        return Some(canonical_or_declared(inner));
    }
    // Family 1 — a nixpkgs license attribute.
    if let Some(attr) = t.strip_prefix("lib.licenses.") {
        let attr = attr.trim();
        if attr.is_empty() {
            return None;
        }
        return Some(match spdx_for_attribute(attr) {
            Some(id) => canonical_or_declared(id),
            None => DeclaredLicense::Uncanonical(attr.to_string()),
        });
    }
    // Family 3 — a bare string.
    if t.starts_with('"') && t.ends_with('"') && t.len() >= 2 {
        let inner = &t[1..t.len() - 1];
        // FR-011a — a declaration that the license is not known.
        if inner.is_empty() || inner.eq_ignore_ascii_case("unknown") {
            return None;
        }
        return Some(canonical_or_declared(inner));
    }
    // A shape the file was measured not to contain. Not guessed at.
    None
}

/// One package as the pinned revision records it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PackageSetEntry {
    /// Exact version, e.g. `0.1.7`.
    pub(crate) version: String,
    /// Runtime dependency relations this attribute declares (milestone 985).
    ///
    /// `libraryHaskellDepends` + `executableHaskellDepends`, merged and
    /// deduplicated. Test and benchmark relations are deliberately absent —
    /// see `relations_re` and issue #985.
    pub(crate) runtime_relations: Vec<String>,
    /// SHA-256 of the source tarball, **hex**, converted from Nix base32 at
    /// parse time. `None` when the revision records no hash, or records one
    /// that is not 32 bytes — never a malformed value (Principle IX).
    pub(crate) source_hash: Option<String>,
    /// The license this revision declares (milestone 1273, FR-010).
    ///
    /// `None` only when the declaration asserts the license is not known
    /// (FR-011a) or the shape is one the file was measured not to contain —
    /// never because the field went unparsed. Probe B measured that every
    /// one of the 19,437 derivation blocks declares a license, so a `None`
    /// from a parse miss would be indistinguishable from a genuine absence.
    pub(crate) license: Option<DeclaredLicense>,
    /// Spec 1675 — the repository overlay pin that replaced this entry.
    pub(crate) origin: Option<OverlayOrigin>,
    /// Spec 1675 (FR-007) — an overlay pin bound this attribute but could not
    /// be read, so the entry keeps the package set's version.
    pub(crate) overlay_unread: Option<OverlayUnread>,
}

/// Spec 1675 — where an overlay-pinned entry's version came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct OverlayOrigin {
    pub(crate) form: super::overlay_pins::PinForm,
    /// Relative to the scan root, `/`-separated.
    pub(crate) file: String,
    pub(crate) src: super::overlay_pins::PinSrc,
    /// The version the pin replaced (parsed, rebound or evaluated, whichever
    /// was last), when it differed. Kept for the reason C177 keeps its loser.
    pub(crate) superseded: Option<String>,
    /// #1779 — other files whose pins bind the same version and source.
    pub(crate) agreeing: Vec<String>,
    /// #1780 — the versioned alias the attribute was rebound to.
    pub(crate) rebound_from: Option<String>,
}

/// Spec 1675 (FR-007) — why an overlay pin yielded no version, and where.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct OverlayUnread {
    pub(crate) reason: super::overlay_pins::UnreadReason,
    pub(crate) files: Vec<String>,
}

/// What [`PackageSet::apply_overlay_pins`] did.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct OverlayApplied {
    pub(crate) replaced: usize,
    pub(crate) inserted: usize,
    pub(crate) unread: usize,
}

/// The name → (version, hash) mapping carried by one pinned revision.
///
/// `PartialEq`/`Eq` so the set can travel in `EnrichmentSummary` to the
/// milestone 1275 closure-identity pass, which needs the same parsed value.
/// Measured: re-parsing it instead costs 1,121 ms (T005).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct PackageSet {
    entries: HashMap<String, PackageSetEntry>,
}

impl PackageSet {
    pub(crate) fn get(&self, name: &str) -> Option<&PackageSetEntry> {
        self.entries.get(name)
    }

    pub(crate) fn len(&self) -> usize {
        self.entries.len()
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// A top-level attribute binding: `  th-compat = callPackage (` or
/// `  "3d-graphics-examples" = callPackage (`.
///
/// The attribute name is the key, NOT `pname`. See [`parse`].
fn attribute_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r#"(?m)^  (?:"([^"]+)"|([A-Za-z0-9][A-Za-z0-9_.'-]*))\s*=\s*callPackage"#)
            .expect("static attribute regex")
    })
}

fn version_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r#"version\s*=\s*"([^"]+)"\s*;"#).expect("static version regex")
    })
}

/// `license = <expr>;`
///
/// Line-oriented, which Probe B's measurement is what justifies: at revision
/// `a799d3e3` **all 19,437** declarations are single-line, with zero
/// multi-line forms, zero `with lib.licenses; [ ... ]` blocks and zero
/// list-valued declarations. `license-shapes.sh` asserts those zeroes against
/// the real file, so the assumption is re-checkable rather than inherited.
fn license_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r#"license\s*=\s*([^;]+);"#).expect("static license regex")
    })
}

fn sha256_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r#"sha256\s*=\s*"([^"]+)"\s*;"#).expect("static sha256 regex")
    })
}

/// Parse `hackage-packages.nix`, keyed by **attribute name**.
///
/// # Why the attribute name and not `pname` (#970)
///
/// nixpkgs exposes alternative versions of a package as separate attributes
/// that share one `pname`:
///
/// ```text
///   unordered-containers          -> version 0.2.20.1   <- what a build uses
///   unordered-containers_0_2_21   -> version 0.2.21     <- pinned alternative
/// ```
///
/// Keying on `pname` collapses the two, and any tie-break between them is a
/// guess. The original parser took last-wins and therefore emitted 0.2.21 for
/// a project whose build uses 0.2.20.1 — a version the build never sees,
/// carrying a native SHA-256 belonging to the *other* tarball, and provenance
/// asserting it came from the pinned revision. Measured at that revision:
/// 19,429 attributes against 19,058 distinct `pname` values, so 371
/// attributes share a name with another.
///
/// Attribute names are unique (19,429 of 19,429), and a `.cabal` file names
/// the package, which is the unsuffixed attribute. So an exact attribute
/// lookup selects the right one with no suffix heuristic: nothing asks for
/// `unordered-containers_0_2_21`, and if something did, that is what it would
/// get.
///
/// Keying on `pname` was a deliberate earlier choice, because the attribute
/// name is unquoted unless the package name is not a valid Nix identifier and
/// a parser keyed on `"name" =` finds almost nothing. That problem is real;
/// the answer is to parse both spellings, which this does.
/// `libraryHaskellDepends = [ a b c ];` and the executable twin.
///
/// # Why only these two fields (#962, FR-002)
///
/// These two are the **runtime** closure: parsing them reproduces what
/// `nix eval` reports for `propagatedBuildInputs`, exactly, at 167 components
/// on one measured project. That external agreement is what makes the closure
/// checkable against something outside waybill's own assumptions.
///
/// `testHaskellDepends` and `benchmarkHaskellDepends` are **deliberately not
/// extracted**. They are not a runtime concern, they have no equivalent
/// oracle, and they are far larger: measured multipliers are 1.5–3.8× for the
/// runtime closure against 7.3–9.8× including them. Deferred to issue #985 —
/// this omission is a decision, not an oversight.
///
/// The list body is matched non-greedily up to the first `]`, which is safe
/// because these lists contain only identifiers — no nested brackets.
fn relations_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"(?s)(?:library|executable)HaskellDepends\s*=\s*\[([^\]]*)\]")
            .expect("static runtime-relations regex")
    })
}

/// Every runtime relation named in one attribute's body, deduplicated and
/// sorted so the closure walk is deterministic (FR-013).
pub(crate) fn runtime_relations_of(body: &str) -> Vec<String> {
    let mut out: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    for c in relations_re().captures_iter(body) {
        let Some(list) = c.get(1) else { continue };
        for name in list.as_str().split_whitespace() {
            // Nix identifiers only; anything else is not a package reference.
            if !name.is_empty() {
                out.insert(name.to_string());
            }
        }
    }
    out.into_iter().collect()
}

pub(crate) fn parse(text: &str) -> PackageSet {
    let mut entries: HashMap<String, PackageSetEntry> = HashMap::new();

    let heads: Vec<(usize, String)> = attribute_re()
        .captures_iter(text)
        .filter_map(|c| {
            let m = c.get(0)?;
            let name = c
                .get(1)
                .or_else(|| c.get(2))
                .map(|g| g.as_str().to_string())?;
            Some((m.start(), name))
        })
        .collect();

    for (i, (start, name)) in heads.iter().enumerate() {
        // One attribute's body runs to the next attribute's head. Bounding it
        // this way is what keeps one package's `version` from pairing with a
        // later package's `sha256`.
        let end = heads.get(i + 1).map(|(s, _)| *s).unwrap_or(text.len());
        let body = &text[*start..end];

        let Some(version) = version_re()
            .captures(body)
            .and_then(|c| c.get(1))
            .map(|m| m.as_str().to_string())
        else {
            continue; // no version: nothing worth recording
        };
        let source_hash = sha256_re()
            .captures(body)
            .and_then(|c| c.get(1))
            // A hash that does not decode to 32 bytes yields None rather than
            // a value that would be emitted in a field labelled SHA-256
            // (Principle IX).
            .and_then(|m| nix_base32::sha256_to_hex(m.as_str()));

        // Milestone 1273 (FR-010) — the license this revision declares. The
        // body is already bounded to one attribute, which is what keeps one
        // package's `license` from pairing with a later package's.
        let license = license_re()
            .captures(body)
            .and_then(|c| c.get(1))
            .and_then(|m| classify_license(m.as_str()));

        entries.insert(
            name.clone(),
            PackageSetEntry {
                version,
                source_hash,
                license,
                runtime_relations: runtime_relations_of(body),
                origin: None,
                overlay_unread: None,
            },
        );
    }

    PackageSet { entries }
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    /// A package set with two known versions, built through the public parse
    /// path so the test cannot drift from the real entry shape.
    fn two_package_set() -> PackageSet {
        parse(
            r#"
  "waybill-fixture-alpha" = callPackage ({ mkDerivation }: mkDerivation {
     pname = "waybill-fixture-alpha"; version = "1.0.0";
   }) {};
  "waybill-fixture-beta" = callPackage ({ mkDerivation }: mkDerivation {
     pname = "waybill-fixture-beta"; version = "2.0.0";
   }) {};
"#,
        )
    }

    #[test]
    fn evaluation_supersedes_a_file_parsed_version_and_reports_the_loser() {
        let mut set = two_package_set();
        // Control: the fixture really does start where we think it does. A
        // parse that silently produced nothing would make every assertion
        // below vacuous.
        assert_eq!(set.get("waybill-fixture-alpha").map(|e| e.version.as_str()), Some("1.0.0"));

        let mut evaluated = BTreeMap::new();
        evaluated.insert("waybill-fixture-alpha".to_string(), Some("1.5.0".to_string()));

        let diverged = set.apply_evaluated_versions(&evaluated);

        assert_eq!(diverged.len(), 1, "one component disagreed");
        assert_eq!(diverged[0].name, "waybill-fixture-alpha");
        assert_eq!(diverged[0].file_parsed, "1.0.0", "the loser is retained, not dropped");
        assert_eq!(diverged[0].evaluated, "1.5.0");
        assert_eq!(
            set.get("waybill-fixture-alpha").map(|e| e.version.as_str()),
            Some("1.5.0"),
            "evaluation wins: in nix, evaluation is what is real"
        );
        assert_eq!(
            set.get("waybill-fixture-beta").map(|e| e.version.as_str()),
            Some("2.0.0"),
            "an untouched package must not move"
        );
    }

    #[test]
    fn agreement_produces_no_divergence_record() {
        let mut set = two_package_set();
        let mut evaluated = BTreeMap::new();
        evaluated.insert("waybill-fixture-alpha".to_string(), Some("1.0.0".to_string()));
        assert!(set.apply_evaluated_versions(&evaluated).is_empty());
    }

    #[test]
    fn a_null_evaluation_result_never_disturbs_a_parsed_version() {
        // `null` means the attribute was absent or `tryEval` caught it. It is
        // not a version, and treating it as one would erase good data.
        let mut set = two_package_set();
        let mut evaluated = BTreeMap::new();
        evaluated.insert("waybill-fixture-alpha".to_string(), None);
        assert!(set.apply_evaluated_versions(&evaluated).is_empty());
        assert_eq!(set.get("waybill-fixture-alpha").map(|e| e.version.as_str()), Some("1.0.0"));
    }

    #[test]
    fn an_evaluated_name_absent_from_the_parsed_set_is_ignored_here() {
        // Principle XII constraint 1 is about component introduction, which
        // is the caller's concern; this function only reconciles versions for
        // entries the set already has.
        let mut set = two_package_set();
        let mut evaluated = BTreeMap::new();
        evaluated.insert("waybill-fixture-unknown".to_string(), Some("9.9.9".to_string()));
        assert!(set.apply_evaluated_versions(&evaluated).is_empty());
        assert_eq!(set.len(), 2);
    }

    /// Shaped exactly like the real file, including the unquoted attribute
    /// name that a `"name" =` parser would miss, and a quoted one.
    const SAMPLE: &str = r#"
  th-compat = callPackage (
    {
      mkDerivation,
      base,
      template-haskell,
    }:
    mkDerivation {
      pname = "th-compat";
      version = "0.1.7";
      sha256 = "1zym9yia0is8wxfd6d1ldwvvghwxg4ww3y4lrxnyb2nk60ig29ly";
      libraryHaskellDepends = [ base template-haskell ];
      description = "Backward- and forward-compatible Quote and Code types";
    }
  ) { };

  "3d-graphics-examples" = callPackage (
    { mkDerivation }:
    mkDerivation {
      pname = "3d-graphics-examples";
      version = "0.0.0.2";
      sha256 = "091h1ifc1srv803rrkzc8mgvhpsnw6cn6r0mqqs44ss1shjaan6r";
    }
  ) { };
"#;

    #[test]
    fn m926_parses_unquoted_and_quoted_attribute_names_alike() {
        let ps = parse(SAMPLE);
        assert_eq!(ps.len(), 2);
        assert_eq!(ps.get("th-compat").unwrap().version, "0.1.7");
        assert_eq!(ps.get("3d-graphics-examples").unwrap().version, "0.0.0.2");
    }

    /// The hash arrives as Nix base32 and must be stored as hex, because that
    /// is what the native SHA-256 field in every format expects (R2 / C3).
    #[test]
    fn m926_source_hash_is_stored_as_hex() {
        let ps = parse(SAMPLE);
        assert_eq!(
            ps.get("th-compat").unwrap().source_hash.as_deref(),
            Some("9e26f12230d38ae56dcf94f8c139799dc3b7376f3434d35ce74847a0a24fd5ff")
        );
    }

    /// **#970.** nixpkgs exposes alternative versions as separate attributes
    /// sharing one `pname`. Verbatim shape from nixpkgs `a799d3e3`, where the
    /// default attribute is 0.2.20.1 and the pinned alternative is 0.2.21.
    ///
    /// A `pname`-keyed parser collapses these and must guess; last-wins picked
    /// 0.2.21, which is a version the build never uses, carrying the *other*
    /// tarball's hash. 371 attributes at that revision share a name.
    const ALTERNATIVES: &str = r#"
  unordered-containers = callPackage (
    { mkDerivation }:
    mkDerivation {
      pname = "unordered-containers";
      version = "0.2.20.1";
      sha256 = "1zym9yia0is8wxfd6d1ldwvvghwxg4ww3y4lrxnyb2nk60ig29ly";
    }
  ) { };

  unordered-containers_0_2_21 = callPackage (
    { mkDerivation }:
    mkDerivation {
      pname = "unordered-containers";
      version = "0.2.21";
      sha256 = "091h1ifc1srv803rrkzc8mgvhpsnw6cn6r0mqqs44ss1shjaan6r";
    }
  ) { };
"#;

    #[test]
    fn m970_the_default_attribute_wins_over_a_pinned_alternative() {
        let ps = parse(ALTERNATIVES);
        let e = ps.get("unordered-containers").unwrap();
        assert_eq!(
            e.version, "0.2.20.1",
            "a .cabal naming `unordered-containers` must get the default \
             attribute, not the pinned alternative that shares its pname"
        );
        // And the hash must be the default attribute's, not the other's.
        assert_eq!(
            e.source_hash.as_deref(),
            Some("9e26f12230d38ae56dcf94f8c139799dc3b7376f3434d35ce74847a0a24fd5ff")
        );
    }

    /// Both attributes survive, keyed separately. Order must not decide which
    /// one an ordinary lookup returns.
    #[test]
    fn m970_both_attributes_are_retained_and_distinct() {
        let ps = parse(ALTERNATIVES);
        assert_eq!(ps.len(), 2);
        assert_eq!(ps.get("unordered-containers_0_2_21").unwrap().version, "0.2.21");
    }

    /// The same two attributes with the alternative written FIRST must give
    /// the same answer. Under `pname` keying with last-wins, reordering
    /// flipped the result — which is what made the bug invisible to a fixture
    /// author, who had no reason to write them in either order.
    #[test]
    fn m970_declaration_order_does_not_change_the_answer() {
        const REVERSED: &str = r#"
  unordered-containers_0_2_21 = callPackage (
    { mkDerivation }:
    mkDerivation {
      pname = "unordered-containers";
      version = "0.2.21";
      sha256 = "091h1ifc1srv803rrkzc8mgvhpsnw6cn6r0mqqs44ss1shjaan6r";
    }
  ) { };

  unordered-containers = callPackage (
    { mkDerivation }:
    mkDerivation {
      pname = "unordered-containers";
      version = "0.2.20.1";
      sha256 = "1zym9yia0is8wxfd6d1ldwvvghwxg4ww3y4lrxnyb2nk60ig29ly";
    }
  ) { };
"#;
        assert_eq!(
            parse(REVERSED).get("unordered-containers").unwrap().version,
            "0.2.20.1"
        );
        assert_eq!(
            parse(ALTERNATIVES).get("unordered-containers").unwrap().version,
            parse(REVERSED).get("unordered-containers").unwrap().version
        );
    }

    /// A version without a hash is still worth having: it is what moves a
    /// component from design tier to source tier.
    #[test]
    fn m926_version_without_hash_is_kept_with_no_hash() {
        let no_hash = r#"
  hashless = callPackage ({ mkDerivation }: mkDerivation {
      pname = "hashless"; version = "3.1";
  }) { };
"#;
        let e = parse(no_hash).get("hashless").cloned().unwrap();
        assert_eq!(e.version, "3.1");
        assert_eq!(e.source_hash, None);
    }

    /// A malformed hash must yield no hash, never a malformed one.
    #[test]
    fn m926_undecodable_hash_yields_no_hash_not_a_bad_one() {
        let bad = r#"
  bad = callPackage ({ mkDerivation }: mkDerivation {
      pname = "bad"; version = "1.0"; sha256 = "not-valid-base32-eout";
  }) { };
"#;
        let e = parse(bad).get("bad").cloned().unwrap();
        assert_eq!(e.version, "1.0");
        assert_eq!(e.source_hash, None);
    }

    #[test]
    fn m926_empty_input_yields_empty_set() {
        assert!(parse("").is_empty());
    }
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod relation_tests {
    use super::*;

    const SAMPLE: &str = r#"
  alpha = callPackage ({ mkDerivation }: mkDerivation {
      pname = "alpha";
      version = "1.0.0";
      libraryHaskellDepends = [ base text ];
      executableHaskellDepends = [ optparse-applicative ];
      testHaskellDepends = [ hspec QuickCheck ];
      benchmarkHaskellDepends = [ criterion ];
  }) { };
  beta = callPackage ({ mkDerivation }: mkDerivation {
      pname = "beta";
      version = "2.0.0";
  }) { };
  gamma = callPackage ({ mkDerivation }: mkDerivation {
      pname = "gamma";
      version = "3.0.0";
      libraryHaskellDepends = [
        multi
        line
        list
      ];
  }) { };
  Delta = callPackage ({ mkDerivation }: mkDerivation {
      pname = "Delta";
      version = "4.0.0";
      libraryHaskellDepends = [ Diff ];
  }) { };
"#;

    /// Library and executable relations are both collected, merged, sorted.
    #[test]
    fn m985_library_and_executable_relations_are_collected() {
        let set = parse(SAMPLE);
        let a = set.get("alpha").unwrap();
        assert_eq!(a.runtime_relations, vec!["base", "optparse-applicative", "text"]);
    }

    /// **The scope boundary, enforced by a test rather than by memory.**
    ///
    /// `testHaskellDepends` and `benchmarkHaskellDepends` must not leak into
    /// the runtime closure. On one measured project, test relations alone take
    /// the closure from 32 components to 153 — a 4.8× difference that would
    /// misstate what the project ships. Deferred to issue #985.
    #[test]
    fn m985_test_and_benchmark_relations_are_not_collected() {
        let set = parse(SAMPLE);
        let a = set.get("alpha").unwrap();
        for leaked in ["hspec", "QuickCheck", "criterion"] {
            assert!(
                !a.runtime_relations.iter().any(|r| r == leaked),
                "{leaked} is a test/benchmark relation and must not be in the \
                 runtime closure; got {:?}",
                a.runtime_relations
            );
        }
    }

    /// An attribute with no relations yields an empty list, not an error.
    #[test]
    fn m985_an_attribute_with_no_relations_is_empty_not_absent() {
        let set = parse(SAMPLE);
        assert!(set.get("beta").unwrap().runtime_relations.is_empty());
    }

    /// Real lists span lines; a line-oriented reading would take only the first.
    #[test]
    fn m985_a_multi_line_relation_list_is_read_whole() {
        let set = parse(SAMPLE);
        assert_eq!(
            set.get("gamma").unwrap().runtime_relations,
            vec!["line", "list", "multi"]
        );
    }

    /// Hackage names are case-sensitive: `Diff` and `diff` are different
    /// packages, and folding case here would resolve one to the other's
    /// version (#943).
    #[test]
    fn m985_relation_names_are_case_preserving() {
        let set = parse(SAMPLE);
        assert_eq!(set.get("Delta").unwrap().runtime_relations, vec!["Diff"]);
    }

    /// Relations are sorted and deduplicated, because the walk's output order
    /// reaches the emitted document and two scans must be byte-identical
    /// (FR-013).
    #[test]
    fn m985_relations_are_deterministic() {
        let dup = r#"
  x = callPackage ({ mkDerivation }: mkDerivation {
      pname = "x";
      version = "1.0";
      libraryHaskellDepends = [ zeta alpha zeta ];
      executableHaskellDepends = [ alpha mid ];
  }) { };
"#;
        let set = parse(dup);
        assert_eq!(set.get("x").unwrap().runtime_relations, vec!["alpha", "mid", "zeta"]);
    }
}

/// Issue #1033 — the top-level version rebinds in `configuration-common.nix`.
///
/// `hackage-packages.nix` is generated from Hackage and carries, under the
/// plain attribute name, whatever version the generator chose. nixpkgs then
/// **rebinds** some of those names to a pinned alternative:
///
/// ```nix
/// ghc-typelits-natnormalise = doDistribute self.ghc-typelits-natnormalise_0_7_12;
/// ```
///
/// The composed package set therefore has `0.7.12` where the generated file
/// still says `0.7.10` under that name. waybill read only the generated file,
/// so it emitted the superseded version and said nothing — measured on
/// `haskell-language-server`, where both of the revision's top-level rebinds
/// appeared in the dependency set and both were wrong.
///
/// # Why only the top level
///
/// The same `<name> = self.<name>_<version>;` shape appears **20 more times**
/// in that file at deeper indentation, inside `overrideScope` blocks and
/// per-package overlays. Those are one package's private view, not a rebind of
/// the shared set. Applying them globally would introduce twenty new wrong
/// versions — strictly worse than the bug this fixes.
///
/// So the rule is: after the file's top-level `in`, at an indentation of
/// exactly two spaces. Measured at revision `cbb5cf35…`: 22 matches of the
/// shape, of which exactly 2 satisfy this and they are precisely the two that
/// were wrong.
///
/// # This is a heuristic, and its failure direction is deliberate
///
/// Indentation is a proxy for "direct member of the override set" and a
/// reformatting of nixpkgs would break it. It breaks toward matching
/// **nothing**, which is exactly today's behaviour, rather than toward
/// applying an override that does not apply. A parser that tracked brace depth
/// would be sturdier; the rest of this module is regex over Nix source, and a
/// rule whose failure mode is "no change" is the one to prefer while that
/// stays true.
///
/// Returns plain-name → alias-attribute-name.
pub(crate) fn parse_top_level_version_rebinds(text: &str) -> HashMap<String, String> {
    let mut out = HashMap::new();
    let mut seen_in = false;
    for line in text.lines() {
        // The `let ... in` that opens the override set. Bindings before it are
        // `let` bindings and are not members of the set.
        if !seen_in {
            if line == "in" || line.starts_with("in ") {
                seen_in = true;
            }
            continue;
        }
        // Exactly two spaces of indent, and not three.
        let Some(rest) = line.strip_prefix("  ") else {
            continue;
        };
        if rest.starts_with(' ') {
            continue;
        }
        let Some((lhs, rhs)) = rest.split_once(" = ") else {
            continue;
        };
        let name = lhs.trim().trim_matches('"');
        if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || "-_.'".contains(c))
        {
            continue;
        }
        // `self.<alias>;` optionally wrapped in `doDistribute`.
        let rhs = rhs.trim().trim_end_matches(';').trim();
        let rhs = rhs.strip_prefix("doDistribute ").unwrap_or(rhs).trim();
        let Some(alias) = rhs.strip_prefix("self.") else {
            continue;
        };
        // Only a versioned alias OF THE SAME PACKAGE. `foo = self.bar_1_2` is
        // an aliasing decision, not a version pin, and is left alone.
        let Some(suffix) = alias.strip_prefix(name) else {
            continue;
        };
        if !suffix.starts_with('_') || !suffix[1..].chars().all(|c| c.is_ascii_digit() || c == '_') {
            continue;
        }
        out.insert(name.to_string(), alias.to_string());
    }
    out
}

impl PackageSet {
    /// Apply issue #1033's rebinds: a rebound name takes the alias's version.
    ///
    /// A rebind naming an alias this revision does not carry is ignored rather
    /// than guessed at — the generated file is the authority on what exists.
    /// Returns the number of entries whose version changed.
    pub(crate) fn apply_version_rebinds(&mut self, rebinds: &HashMap<String, String>) -> usize {
        let mut changed = 0usize;
        for (name, alias) in rebinds {
            let Some(alias_entry) = self.entries.get(alias).cloned() else {
                continue;
            };
            if let Some(target) = self.entries.get_mut(name) {
                if target.version != alias_entry.version {
                    target.version = alias_entry.version;
                    // The alias's own relations and hash describe the alias's
                    // source, which is what the rebound name now resolves to.
                    target.runtime_relations = alias_entry.runtime_relations;
                    target.source_hash = alias_entry.source_hash;
                    changed += 1;
                }
            }
        }
        changed
    }

    /// Spec 1675 (#1763) — apply the repository's overlay pins.
    ///
    /// Called after [`Self::apply_version_rebinds`] and
    /// [`Self::apply_evaluated_versions`], so a pin outranks both: neither
    /// sees the repository's overlay, and the build uses what the overlay
    /// binds. A pinned entry takes the pin's version, hash (only a Hackage
    /// tarball's, research R3) and license, and a cabal2nix file's own runtime
    /// relations, so the m985 walk follows what the overlay's version depends
    /// on. Inline forms name no relations and keep the set's. A pin for an
    /// attribute the set lacks inserts it. An unreadable pin changes no
    /// version and is only recorded (FR-007).
    pub(crate) fn apply_overlay_pins(
        &mut self,
        pins: &super::overlay_pins::OverlayPins,
    ) -> OverlayApplied {
        use super::overlay_pins::{PinVerdict, PinVersion};
        let mut done = OverlayApplied::default();
        for (attribute, verdict) in pins {
            match verdict {
                PinVerdict::Apply(pin) => {
                    let PinVersion::Literal(version) = &pin.version else { continue };
                    let existing = self.entries.get(attribute);
                    let superseded = existing.map(|e| e.version.clone()).filter(|v| v != version);
                    let entry = PackageSetEntry {
                        version: version.clone(),
                        runtime_relations: match (&pin.relations, existing) {
                            (Some(r), _) => r.clone(),
                            (None, Some(e)) => e.runtime_relations.clone(),
                            (None, None) => Vec::new(),
                        },
                        source_hash: pin.source_hash.clone(),
                        license: pin.license.clone().or_else(|| existing.and_then(|e| e.license.clone())),
                        origin: Some(OverlayOrigin {
                            form: pin.form,
                            file: pin.file.clone(),
                            src: pin.src.clone(),
                            superseded,
                            agreeing: pin.agreeing.clone(),
                            rebound_from: pin.rebound_from.clone(),
                        }),
                        overlay_unread: None,
                    };
                    if existing.is_some() {
                        done.replaced += 1;
                    } else {
                        done.inserted += 1;
                    }
                    self.entries.insert(attribute.clone(), entry);
                }
                PinVerdict::Unread { reason, files } => {
                    if let Some(e) = self.entries.get_mut(attribute) {
                        e.overlay_unread = Some(OverlayUnread { reason: *reason, files: files.clone() });
                        done.unread += 1;
                    }
                }
            }
        }
        done
    }

    /// Apply versions obtained by evaluating Nix, superseding what parsing the
    /// package-set files produced.
    ///
    /// Evaluation wins. In Nix, evaluation is what is real: the files are an
    /// approximation of it, and issue #1033 is the proof that the
    /// approximation can be wrong -- two components shipped wrong versions
    /// because a file that supersedes the generated set was not read.
    ///
    /// Returns one record per component where the two disagreed. The losing
    /// value is returned rather than dropped so the caller can keep it in the
    /// document: that divergence is how #1033 was found, and hiding it would
    /// remove the signal that catches the next one.
    pub(crate) fn apply_evaluated_versions(
        &mut self,
        evaluated: &std::collections::BTreeMap<String, Option<String>>,
    ) -> Vec<EvaluatedDivergence> {
        let mut diverged = Vec::new();
        for (name, version) in evaluated {
            // `None` means the attribute was absent or `tryEval` caught it --
            // not a version, and not a reason to disturb what parsing found.
            let Some(evaluated_version) = version else {
                continue;
            };
            let Some(target) = self.entries.get_mut(name) else {
                continue;
            };
            if &target.version != evaluated_version {
                diverged.push(EvaluatedDivergence {
                    name: name.clone(),
                    file_parsed: target.version.clone(),
                    evaluated: evaluated_version.clone(),
                });
                target.version = evaluated_version.clone();
            }
        }
        diverged
    }
}

/// One component whose evaluated version differed from the file-parsed one.
///
/// Not to be confused with the milestone-926 disagreement record (catalogue
/// row C172), which compares a *locally established* version against the
/// pinned revision's and lets the local value win. This compares two readings
/// of the same revision -- one by evaluation, one by file-parsing -- and the
/// evaluated value wins. Opposite precedence, different pair of sources.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct EvaluatedDivergence {
    pub(crate) name: String,
    /// The version parsing produced, superseded but retained.
    pub(crate) file_parsed: String,
    /// The version Nix reported, which is what the component now carries.
    pub(crate) evaluated: String,
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod rebind_tests {
    //! Issue #1033. The fixture is the real shape of
    //! `configuration-common.nix` at nixpkgs `cbb5cf35…`, including the
    //! nested bindings that must NOT be applied — those are the trap: the
    //! same syntax appears 20 more times inside `overrideScope` blocks, and
    //! applying them globally would be worse than the bug.

    use super::*;

    const REAL_SHAPE: &str = r#"# COMMON OVERRIDES FOR THE HASKELL PACKAGE SET IN NIXPKGS
{ pkgs, haskellLib }:

self: super:

let
  inherit (pkgs) fetchpatch lib;
  # A `let` binding of the same shape, before the `in`. Not a member of the
  # override set, and must not be read as one.
  trap-let-binding = self.trap-let-binding_9_9_9;
in
{
  ghc-tcplugins-extra = doDistribute self.ghc-tcplugins-extra_0_5;
  ghc-typelits-natnormalise = doDistribute self.ghc-typelits-natnormalise_0_7_12;

  cabal-install = super.cabal-install.overrideScope (self: super: {
    Cabal = self.Cabal_3_16_1_0;
    Cabal-syntax = self.Cabal-syntax_3_16_1_0;
  });

  some-package = super.some-package.override {
    hnix-store-core = self.hnix-store-core_0_8_0_0;
  };

  # An alias to a DIFFERENT package: a naming decision, not a version pin.
  foo = self.bar_1_2_3;

  # Not a version alias at all.
  plain-override = doJailbreak super.plain-override;
}
"#;

    #[test]
    fn only_top_level_same_package_version_rebinds_are_read() {
        let got = parse_top_level_version_rebinds(REAL_SHAPE);
        let mut keys: Vec<&str> = got.keys().map(String::as_str).collect();
        keys.sort();
        assert_eq!(
            keys,
            vec!["ghc-tcplugins-extra", "ghc-typelits-natnormalise"],
            "got {got:?}",
        );
        assert_eq!(got["ghc-tcplugins-extra"], "ghc-tcplugins-extra_0_5");
        assert_eq!(
            got["ghc-typelits-natnormalise"],
            "ghc-typelits-natnormalise_0_7_12"
        );
    }

    #[test]
    fn a_nested_rebind_is_not_applied() {
        let got = parse_top_level_version_rebinds(REAL_SHAPE);
        for n in ["Cabal", "Cabal-syntax", "hnix-store-core"] {
            assert!(
                !got.contains_key(n),
                "{n} is scoped to one package's override and must not rebind the shared set",
            );
        }
    }

    #[test]
    fn a_let_binding_before_the_in_is_not_a_member() {
        let got = parse_top_level_version_rebinds(REAL_SHAPE);
        assert!(!got.contains_key("trap-let-binding"));
    }

    #[test]
    fn an_alias_to_another_package_is_left_alone() {
        let got = parse_top_level_version_rebinds(REAL_SHAPE);
        assert!(!got.contains_key("foo"), "foo = self.bar_1_2_3 is not a version pin");
        assert!(!got.contains_key("plain-override"));
    }

    fn entry(v: &str) -> PackageSetEntry {
        PackageSetEntry {
            version: v.to_string(),
            runtime_relations: vec![],
            source_hash: None,
            license: None,
            origin: None,
            overlay_unread: None,
        }
    }

    #[test]
    fn applying_a_rebind_takes_the_alias_version() {
        let mut ps = PackageSet::default();
        ps.entries.insert("ghc-typelits-natnormalise".into(), entry("0.7.10"));
        ps.entries.insert("ghc-typelits-natnormalise_0_7_12".into(), entry("0.7.12"));
        let rebinds = parse_top_level_version_rebinds(REAL_SHAPE);
        let changed = ps.apply_version_rebinds(&rebinds);
        assert_eq!(changed, 1);
        assert_eq!(ps.get("ghc-typelits-natnormalise").unwrap().version, "0.7.12");
        // The alias itself is untouched and still addressable.
        assert_eq!(ps.get("ghc-typelits-natnormalise_0_7_12").unwrap().version, "0.7.12");
    }

    #[test]
    fn a_rebind_naming_an_absent_alias_changes_nothing() {
        let mut ps = PackageSet::default();
        ps.entries.insert("ghc-tcplugins-extra".into(), entry("0.4.6"));
        let rebinds = parse_top_level_version_rebinds(REAL_SHAPE);
        assert_eq!(ps.apply_version_rebinds(&rebinds), 0);
        assert_eq!(ps.get("ghc-tcplugins-extra").unwrap().version, "0.4.6");
    }

    #[test]
    fn a_file_with_no_rebinds_is_a_no_op() {
        assert!(parse_top_level_version_rebinds("self: super: {\n}\n").is_empty());
        assert!(parse_top_level_version_rebinds("").is_empty());
    }
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod license_tests {
    //! Milestone 1273 US3 (#1280) — the three license-declaration families.
    //!
    //! Over inline `&str` literals, so these need **no cache at all**. The
    //! parser's own coverage belongs here rather than in an integration test:
    //! a unit test over a literal cannot accidentally read the host's
    //! `~/.cache/waybill/nixpkgs/`, which Principle VII forbids.
    //!
    //! Every form below is one `license-shapes.sh` found in the real file at
    //! revision `a799d3e3`, not an invented shape.

    use super::*;

    fn declared(raw: &str) -> Option<String> {
        classify_license(raw).map(|l| l.as_declared())
    }

    /// Family 1 — `lib.licenses.<attr>`, 14,481 of 19,437 declarations.
    #[test]
    fn family_1_attributes_map_to_spdx_ids() {
        assert_eq!(declared("lib.licenses.bsd3").as_deref(), Some("BSD-3-Clause"));
        assert_eq!(declared("lib.licenses.mit").as_deref(), Some("MIT"));
        assert_eq!(declared("lib.licenses.asl20").as_deref(), Some("Apache-2.0"));
        assert_eq!(
            declared("lib.licenses.gpl3Only").as_deref(),
            Some("GPL-3.0-only")
        );
        assert_eq!(
            declared("lib.licenses.lgpl21Plus").as_deref(),
            Some("LGPL-2.1-or-later")
        );
        assert!(classify_license("lib.licenses.bsd3").unwrap().is_canonical());
    }

    /// `publicDomain` (313 occurrences) has no clean SPDX identifier, so it
    /// is FR-011's case: preserved as declared, flagged uncanonicalised.
    /// Inventing an id for it would make the field stop being evidence.
    #[test]
    fn family_1_public_domain_is_preserved_not_invented() {
        let l = classify_license("lib.licenses.publicDomain").unwrap();
        assert!(!l.is_canonical());
        assert_eq!(l.as_declared(), "publicDomain");
    }

    /// An attribute nobody measured is not guessed at.
    #[test]
    fn family_1_an_unmeasured_attribute_is_not_guessed() {
        let l = classify_license("lib.licenses.somethingNewInNixpkgs").unwrap();
        assert!(!l.is_canonical());
        assert_eq!(l.as_declared(), "somethingNewInNixpkgs");
    }

    /// Family 4 (#1477) — `lib.licensesSpdx."<id>"`, the explicit-SPDX form
    /// nixpkgs used in place of family 2 between revisions `5ae3b07d`
    /// (2025-11-24, 3,564 declarations) and `5b2c2d84` (2026-03-16, 3,745),
    /// both with 0 family-2 declarations. `nix-closure-slack-web` pins
    /// `5ae3b07d`.
    #[test]
    fn m1477_family_4_licenses_spdx_ids_pass_through() {
        for id in ["BSD-3-Clause", "MIT", "MPL-2.0", "Apache-2.0", "GPL-3.0-or-later"] {
            let raw = format!("lib.licensesSpdx.\"{id}\"");
            let l = classify_license(&raw)
                .unwrap_or_else(|| panic!("{raw} must classify, not be dropped"));
            assert!(l.is_canonical(), "{raw} is already an SPDX id");
            assert_eq!(l.as_declared(), id);
        }
    }

    /// An empty `lib.licensesSpdx.""` asserts nothing, like an empty family 2.
    #[test]
    fn m1477_family_4_an_empty_id_is_no_license() {
        assert_eq!(declared(r#"lib.licensesSpdx."""#), None);
    }

    /// Family 2 — an explicit SPDX id, 3,962 declarations. Pass-through.
    #[test]
    fn family_2_spdx_ids_pass_through() {
        for id in ["MIT", "Apache-2.0", "BSD-3-Clause", "0BSD", "EUPL-1.2"] {
            let raw = format!("lib.meta.getLicenseFromSpdxId \"{id}\"");
            let l = classify_license(&raw)
                .unwrap_or_else(|| panic!("{id} must classify"));
            assert!(l.is_canonical(), "{id} must canonicalise");
        }
    }

    /// Family 3 — a bare string. 48 of 994 are real SPDX expressions,
    /// several compound.
    #[test]
    fn family_3_compound_expressions_canonicalise() {
        for expr in [
            "(BSD-2-Clause OR Apache-2.0)",
            "(Apache-2.0 OR MPL-2.0)",
            "GPL-2.0-or-later AND BSD-3-Clause",
            "(MIT OR Apache-2.0)",
        ] {
            let l = classify_license(&format!("\"{expr}\""))
                .unwrap_or_else(|| panic!("{expr} must classify"));
            assert!(l.is_canonical(), "{expr} must canonicalise; got {l:?}");
        }
    }

    /// FR-011 — 586 unversioned declarations. Real, but not expressions.
    #[test]
    fn family_3_unversioned_strings_are_preserved_uncanonicalised() {
        for s in ["GPL", "LGPL", "AGPL"] {
            let l = classify_license(&format!("\"{s}\""))
                .unwrap_or_else(|| panic!("{s} must classify"));
            assert!(!l.is_canonical(), "{s} must NOT canonicalise");
            assert_eq!(l.as_declared(), s, "and must survive as declared");
        }
    }

    /// FR-011a — `"unknown"` is 360 of 994, and is not a license.
    ///
    /// Publishing the string into a `licenses[]` array is worse than an
    /// absent field: a consumer filtering for components with no license
    /// information would not find it.
    #[test]
    fn family_3_unknown_is_absent_not_uncanonicalised() {
        assert_eq!(classify_license("\"unknown\""), None);
        assert_eq!(classify_license("\"\""), None);
    }

    /// The three families partition the file. A shape outside them is not
    /// guessed at — Probe B asserted there are none at the pinned revision,
    /// and `license-shapes.sh` re-checks that against the real file.
    #[test]
    fn a_shape_outside_the_three_families_yields_nothing() {
        assert_eq!(classify_license("with lib.licenses; [ mit bsd3 ]"), None);
        assert_eq!(classify_license("[ mit ]"), None);
        assert_eq!(classify_license("someFn arg"), None);
    }

    /// End to end over a derivation block in the real file's shape: the
    /// license must pair with its own attribute, not a neighbour's.
    #[test]
    fn the_license_pairs_with_its_own_attribute() {
        let text = r#"
  waybill-fixture-one = callPackage ({ mkDerivation }: mkDerivation {
      pname = "waybill-fixture-one";
      version = "1.0.0";
      license = lib.licenses.bsd3;
  }) { };
  waybill-fixture-two = callPackage ({ mkDerivation }: mkDerivation {
      pname = "waybill-fixture-two";
      version = "2.0.0";
      license = lib.meta.getLicenseFromSpdxId "MIT";
  }) { };
  waybill-fixture-three = callPackage ({ mkDerivation }: mkDerivation {
      pname = "waybill-fixture-three";
      version = "3.0.0";
      license = "unknown";
  }) { };
"#;
        let set = parse(text);
        assert_eq!(
            set.get("waybill-fixture-one")
                .unwrap()
                .license
                .as_ref()
                .map(|l| l.as_declared()),
            Some("BSD-3-Clause".to_string())
        );
        assert_eq!(
            set.get("waybill-fixture-two")
                .unwrap()
                .license
                .as_ref()
                .map(|l| l.as_declared()),
            Some("MIT".to_string())
        );
        // FR-011a — absent, not the string `unknown`.
        assert!(set.get("waybill-fixture-three").unwrap().license.is_none());
    }
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod overlay_tests {
    //! Spec 1675 (T011) — applying overlay pins to the parsed set.

    use super::super::overlay_pins::{OverlayPin, OverlayPins, PinForm, PinSrc, PinVerdict, PinVersion, UnreadReason};
    use super::*;

    fn set() -> PackageSet {
        parse(
            r#"
  waybill-fixture-liba = callPackage ({ mkDerivation }: mkDerivation {
      pname = "waybill-fixture-liba"; version = "1.2.3";
      sha256 = "1zym9yia0is8wxfd6d1ldwvvghwxg4ww3y4lrxnyb2nk60ig29ly";
      libraryHaskellDepends = [ waybill-fixture-mid ];
      license = lib.licenses.mit;
  }) { };
"#,
        )
    }

    fn pin(version: &str, relations: Option<Vec<&str>>) -> OverlayPin {
        OverlayPin {
            form: PinForm::Cabal2nixFile,
            file: "nix/deps/waybill-fixture-liba.nix".into(),
            version: PinVersion::Literal(version.into()),
            src: PinSrc::Git { url: "https://example.invalid/liba".into(), rev: "0".repeat(40) },
            source_hash: None,
            relations: relations.map(|r| r.into_iter().map(String::from).collect()),
            license: None,
            agreeing: Vec::new(),
            rebound_from: None,
        }
    }

    fn pins(name: &str, v: PinVerdict) -> OverlayPins {
        [(name.to_string(), v)].into_iter().collect()
    }

    #[test]
    fn s1675_a_pin_replaces_version_relations_and_hash_and_keeps_the_superseded_version() {
        let mut s = set();
        let done = s.apply_overlay_pins(&pins("waybill-fixture-liba", PinVerdict::Apply(Box::new(pin("1.5.0", Some(vec!["waybill-fixture-leaf"]))))));
        assert_eq!(done, OverlayApplied { replaced: 1, inserted: 0, unread: 0 });
        let e = s.get("waybill-fixture-liba").unwrap();
        assert_eq!(e.version, "1.5.0");
        assert_eq!(e.runtime_relations, vec!["waybill-fixture-leaf"]);
        assert_eq!(e.source_hash, None, "a git pin never carries the set's tarball hash");
        assert!(e.license.is_some(), "no license in the pin keeps the set's");
        let o = e.origin.as_ref().unwrap();
        assert_eq!((o.form, o.file.as_str(), o.superseded.as_deref()), (PinForm::Cabal2nixFile, "nix/deps/waybill-fixture-liba.nix", Some("1.2.3")));
    }

    #[test]
    fn s1675_an_inline_pin_keeps_the_sets_relations_and_a_same_version_pin_supersedes_nothing() {
        let mut s = set();
        s.apply_overlay_pins(&pins("waybill-fixture-liba", PinVerdict::Apply(Box::new(pin("1.2.3", None)))));
        let e = s.get("waybill-fixture-liba").unwrap();
        assert_eq!(e.runtime_relations, vec!["waybill-fixture-mid"]);
        assert_eq!(e.origin.as_ref().unwrap().superseded, None);
    }

    #[test]
    fn s1675_a_pin_for_an_absent_name_inserts_it() {
        let mut s = set();
        let done = s.apply_overlay_pins(&pins("waybill-fixture-overlayonly", PinVerdict::Apply(Box::new(pin("0.1", Some(vec![]))))));
        assert_eq!(done.inserted, 1);
        assert_eq!(s.get("waybill-fixture-overlayonly").unwrap().version, "0.1");
    }

    #[test]
    fn s1675_an_unread_pin_changes_no_version() {
        let mut s = set();
        let done = s.apply_overlay_pins(&pins(
            "waybill-fixture-liba",
            PinVerdict::Unread { reason: UnreadReason::NonLiteralVersion, files: vec!["x.nix".into()] },
        ));
        assert_eq!(done.unread, 1);
        let e = s.get("waybill-fixture-liba").unwrap();
        assert_eq!(e.version, "1.2.3");
        assert!(e.origin.is_none());
        assert_eq!(e.overlay_unread.as_ref().unwrap().files, vec!["x.nix"]);
    }

    #[test]
    fn s1675_a_pin_applied_after_evaluation_supersedes_the_evaluated_version() {
        let mut s = set();
        let evaluated = [("waybill-fixture-liba".to_string(), Some("1.3.0".to_string()))].into_iter().collect();
        s.apply_evaluated_versions(&evaluated);
        s.apply_overlay_pins(&pins("waybill-fixture-liba", PinVerdict::Apply(Box::new(pin("1.5.0", None)))));
        let e = s.get("waybill-fixture-liba").unwrap();
        assert_eq!(e.version, "1.5.0");
        assert_eq!(e.origin.as_ref().unwrap().superseded.as_deref(), Some("1.3.0"));
    }
}
