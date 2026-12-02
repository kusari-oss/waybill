//! Spec 1675 (#1763) — overlay pins: versions a repository's own Nix overlay
//! gives a Haskell package, read without evaluating Nix.
//!
//! The pinned nixpkgs package set (m926) is what a Nix-built project starts
//! from, not what it builds. An overlay that replaces an attribute changes the
//! version the build uses, and the document reported the package set's.
//! Measured on the public corpus (`specs/1675-cabal2nix-overlay-versions/
//! measurements/overlay-pins.md`): both overlay pins with a closure to compare
//! agreed with what was built; the package set agreed with neither.
//!
//! Five forms are read, each only inside an overlay binding (FR-008):
//! a cabal2nix file reached by `callPackage ./x.nix` or through
//! `packagesFromDirectory { directory = ./d; }`; inline
//! `callHackage "<name>" "<version>"` and `callHackageDirect { pkg; ver;
//! sha256; }`; and a string value in `packageSourceOverrides { … }`. A version
//! that is not a string literal, or a name two pins bind with different
//! versions or sources, yields no version (FR-007). Pins that agree on both
//! are one answer, not an ambiguity (#1779). A binding in an overlay that
//! rebinds a name to a versioned alias of itself (`name = hfinal.name_1_2;`)
//! gives the name the alias's pins (#1780).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use regex::Regex;

use super::nix_base32;
use super::package_set::{self, DeclaredLicense};
use crate::scan_fs::package_db::haskell::nix_refs;

/// How a pin binds its attribute (C169 `form`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum PinForm {
    Cabal2nixFile,
    PackagesFromDirectory,
    CallHackage,
    CallHackageDirect,
    PackageSourceOverrides,
}

impl PinForm {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            PinForm::Cabal2nixFile => "cabal2nix-file",
            PinForm::PackagesFromDirectory => "packages-from-directory",
            PinForm::CallHackage => "call-hackage",
            PinForm::CallHackageDirect => "call-hackage-direct",
            PinForm::PackageSourceOverrides => "package-source-overrides",
        }
    }
}

/// Where the pinned source comes from (research R3), which decides whether
/// its `sha256` describes the Hackage release.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum PinSrc {
    /// The Hackage release tarball: cabal2nix's default, or a Hackage URL.
    Hackage,
    /// A git checkout with a literal URL and revision.
    Git { url: String, rev: String },
    /// Anything else: a local path, a non-literal fetch.
    Other,
}

impl PinSrc {
    pub(crate) fn as_str(&self) -> &'static str {
        match self {
            PinSrc::Hackage => "hackage",
            PinSrc::Git { .. } => "git",
            PinSrc::Other => "other",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum PinVersion {
    Literal(String),
    NonLiteral,
}

/// One binding that replaces a package-set attribute.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct OverlayPin {
    pub(crate) form: PinForm,
    /// Relative to the scan root, `/`-separated.
    pub(crate) file: String,
    pub(crate) version: PinVersion,
    pub(crate) src: PinSrc,
    /// SHA-256 hex, only when it is the Hackage tarball's (R3).
    pub(crate) source_hash: Option<String>,
    /// The file's runtime relations; `None` for inline forms, which name none.
    pub(crate) relations: Option<Vec<String>>,
    pub(crate) license: Option<DeclaredLicense>,
    /// #1779 — the other files whose pins bind the same version and source.
    pub(crate) agreeing: Vec<String>,
    /// #1780 — the versioned alias whose pin this is, when the attribute was
    /// rebound to it (`name = hfinal.name_1_2;`).
    pub(crate) rebound_from: Option<String>,
}

/// Why a pin yields no version (C169 `overlay-unread.reason`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum UnreadReason {
    NonLiteralVersion,
    SeveralPins,
}

impl UnreadReason {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            UnreadReason::NonLiteralVersion => "non-literal-version",
            UnreadReason::SeveralPins => "several-pins",
        }
    }
}

/// What the repository's overlays say about one attribute.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum PinVerdict {
    /// Boxed: a pin is far larger than the other variant.
    Apply(Box<OverlayPin>),
    Unread { reason: UnreadReason, files: Vec<String> },
}

/// Attribute → verdict, for every attribute an overlay pin binds.
pub(crate) type OverlayPins = BTreeMap<String, PinVerdict>;

/// Read every overlay pin under `root` from the given `.nix` files.
pub(crate) fn read(root: &Path, nix_files: &[PathBuf]) -> OverlayPins {
    let mut found: BTreeMap<String, Vec<OverlayPin>> = BTreeMap::new();
    let mut rebinds: Vec<(String, String)> = Vec::new();
    for nix in nix_files {
        let Ok(raw) = std::fs::read_to_string(nix) else { continue };
        let text = nix_refs::strip_comments(&raw);
        for (attribute, pin) in pins_in(root, nix, &text) {
            found.entry(attribute).or_default().push(pin);
        }
        rebinds.extend(rebinds_in(&text));
    }
    // #1780 — a rebound name builds what its alias's pins build. The alias's
    // pins join the name's own, so a rebind and a direct pin that disagree
    // are `several-pins`, as two direct pins are. One level: an alias that is
    // itself rebound is not followed.
    rebinds.sort();
    rebinds.dedup();
    for (name, alias) in rebinds {
        let Some(alias_pins) = found.get(&alias).cloned() else { continue };
        let carried = alias_pins.into_iter().map(|p| OverlayPin { rebound_from: Some(alias.clone()), ..p });
        found.entry(name).or_default().extend(carried);
    }
    found
        .into_iter()
        .map(|(attribute, mut pins)| {
            pins.sort_by(|a, b| a.file.cmp(&b.file));
            pins.dedup_by(|a, b| a.file == b.file && a.version == b.version);
            let verdict = match pins.as_slice() {
                [p] if p.version == PinVersion::NonLiteral => PinVerdict::Unread {
                    reason: UnreadReason::NonLiteralVersion,
                    files: vec![p.file.clone()],
                },
                [p] => PinVerdict::Apply(Box::new(p.clone())),
                several => match agreed(several) {
                    Some(pin) => PinVerdict::Apply(Box::new(pin)),
                    None => PinVerdict::Unread {
                        reason: UnreadReason::SeveralPins,
                        files: several.iter().map(|p| p.file.clone()).collect(),
                    },
                },
            };
            (attribute, verdict)
        })
        .collect()
}

/// #1779 — several pins as one, when every one has a literal version and
/// all name the same version and source; `None` otherwise. Pins at one
/// version from different sources (a git checkout and the Hackage tarball)
/// are different identities, so they stay ambiguous.
///
/// The first pin that names its runtime relations (a cabal2nix file) speaks
/// for them, else the first by file. A hash, relation list or license is kept
/// only when no two pins give different ones.
fn agreed(pins: &[OverlayPin]) -> Option<OverlayPin> {
    fn unique<T: Clone + PartialEq>(values: impl Iterator<Item = Option<T>>) -> Option<T> {
        let mut found: Option<T> = None;
        for v in values.flatten() {
            match &found {
                Some(f) if *f != v => return None,
                Some(_) => {}
                None => found = Some(v),
            }
        }
        found
    }
    let first = pins.first()?;
    if !matches!(first.version, PinVersion::Literal(_))
        || pins.iter().any(|p| p.version != first.version || p.src != first.src)
    {
        return None;
    }
    let lead = pins.iter().find(|p| p.relations.is_some()).unwrap_or(first);
    let mut agreeing: Vec<String> = pins.iter().map(|p| p.file.clone()).filter(|f| *f != lead.file).collect();
    agreeing.dedup();
    Some(OverlayPin {
        source_hash: unique(pins.iter().map(|p| p.source_hash.clone())),
        relations: unique(pins.iter().map(|p| p.relations.clone())),
        license: unique(pins.iter().map(|p| p.license.clone())),
        agreeing,
        ..lead.clone()
    })
}

fn re(cell: &'static OnceLock<Regex>, pattern: &str) -> &'static Regex {
    cell.get_or_init(|| Regex::new(pattern).expect("static overlay-pin regex"))
}

fn call_package_re() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    re(&R, r"\bcallPackage\s+(\.{1,2}/[^\s;{}()\[\]]+)")
}

fn packages_from_directory_re() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    re(&R, r"\bpackagesFromDirectory\s*\{[^}]*?\bdirectory\s*=\s*([^;]+);")
}

fn path_literal_re() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    // A Nix path literal: not inside a string, not part of a longer token.
    re(&R, r#"(?:^|[^\w"./'-])(\.{1,2}/[^\s;\[\](){}"]+)"#)
}

fn call_hackage_re() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    re(&R, r"\bcallHackage\s+(\S+)\s+(\S+)")
}

fn call_hackage_direct_re() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    re(&R, r"\bcallHackageDirect\s*\{([^}]*)\}")
}

fn package_source_overrides_re() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    re(&R, r"\bpackageSourceOverrides\s*\{([^}]*)\}")
}

fn attr_value_re() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    re(&R, r#""?([A-Za-z_][\w'-]*)"?\s*=\s*([^;]+);"#)
}

fn trigger_re() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    re(
        &R,
        r"\boverrides\s*=|\bpackageOverrides\s*=|\.extend\b|\boverrideScope\b|\bcomposeExtensions\b|\bcomposeManyExtensions\b|\b[A-Za-z_][\w']*\s*:\s*[A-Za-z_][\w']*\s*:[^/]",
    )
}

/// The string a `"…"` literal holds, with no interpolation; `None` otherwise.
fn literal(value: &str) -> Option<String> {
    let v = value.trim();
    let inner = v.strip_prefix('"')?.strip_suffix('"')?;
    (!inner.contains('"') && !inner.contains("${") && !inner.contains('\\')).then(|| inner.to_string())
}

/// Nesting depth before each byte, counting `{[(` outside strings.
fn depths(text: &str) -> Vec<i32> {
    let b = text.as_bytes();
    let mut out = vec![0; b.len() + 1];
    let (mut d, mut i, mut in_str) = (0i32, 0usize, false);
    while i < b.len() {
        out[i] = d;
        let c = b[i];
        if in_str {
            if c == b'\\' {
                if i + 1 < b.len() {
                    out[i + 1] = d;
                }
                i += 2;
                continue;
            }
            if c == b'"' {
                in_str = false;
            }
        } else if c == b'"' {
            in_str = true;
        } else if matches!(c, b'{' | b'[' | b'(') {
            d += 1;
        } else if matches!(c, b'}' | b']' | b')') {
            d -= 1;
        }
        i += 1;
    }
    out[b.len()] = d;
    out
}

fn is_ident_byte(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_' || c == b'\'' || c == b'-'
}

/// Byte spans inside an overlay binding: from a trigger to the end of its
/// expression, which is where the depth drops below the trigger's, or the
/// first `;` at its depth that closes no `let` opened after it. Measured on
/// the corpus: an overlay written `hfinal: hprev: let … in { … }` has `;` at
/// the lambda's own depth inside its `let`.
fn overlay_spans(text: &str) -> Vec<(usize, usize)> {
    let dep = depths(text);
    let b = text.as_bytes();
    let mut spans = Vec::new();
    for m in trigger_re().find_iter(text) {
        let (s, d) = (m.start(), dep[m.start()]);
        let (mut e, mut lets) = (m.end(), 0u32);
        while e < b.len() {
            if dep[e] < d {
                break;
            }
            if dep[e] == d {
                let starts_word = e == 0 || !is_ident_byte(b[e - 1]);
                // Bytes, not `&text[e..]`: `e` can sit inside a multi-byte
                // character (a `⚠` in a string panicked the reader).
                if starts_word && b[e..].starts_with(b"let") && !b.get(e + 3).is_some_and(|c| is_ident_byte(*c)) {
                    lets += 1;
                    e += 3;
                    continue;
                }
                if starts_word && b[e..].starts_with(b"in") && !b.get(e + 2).is_some_and(|c| is_ident_byte(*c)) {
                    lets = lets.saturating_sub(1);
                    e += 2;
                    continue;
                }
                if b[e] == b';' && lets == 0 {
                    break;
                }
            }
            e += 1;
        }
        spans.push((s, e));
    }
    spans
}

fn in_spans(pos: usize, spans: &[(usize, usize)]) -> bool {
    spans.iter().any(|(s, e)| *s <= pos && pos < *e)
}

/// The attribute a call at `pos` is bound to: the last `name =` after the
/// last `;`, `{` or `[` before it. The last, not the first: a binding that
/// follows `let` has the keyword between it and the delimiter.
fn binding_name(text: &str, pos: usize) -> Option<String> {
    let start = text[..pos].rfind([';', '{', '[']).map(|i| i + 1).unwrap_or(0);
    static R: OnceLock<Regex> = OnceLock::new();
    let caps = re(&R, r#""?([A-Za-z_][\w'-]*)"?\s*=(?:[^=]|$)"#).captures_iter(&text[start..pos]).last()?;
    Some(caps.get(1)?.as_str().to_string())
}

fn relative(root: &Path, path: &Path) -> Option<String> {
    let rel = path.strip_prefix(root).ok()?;
    Some(rel.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/"))
}

/// A SHA-256 as Nix writes it: base32, or SRI `sha256-<base64>`.
fn sha256_hex(value: &str) -> Option<String> {
    let v = literal(value)?;
    if let Some(b64) = v.strip_prefix("sha256-") {
        let bytes = data_encoding::BASE64.decode(b64.as_bytes()).ok()?;
        return (bytes.len() == 32).then(|| data_encoding::HEXLOWER.encode(&bytes));
    }
    nix_base32::sha256_to_hex(&v)
}

fn attr(body: &str, key: &str) -> Option<String> {
    attr_value_re()
        .captures_iter(body)
        .find(|c| c.get(1).is_some_and(|k| k.as_str() == key))
        .and_then(|c| c.get(2))
        .map(|m| m.as_str().trim().to_string())
}

/// A cabal2nix file: a function whose argument set names `mkDerivation`,
/// calling it bare. `stdenv.mkDerivation` is not one (measured: two
/// `stdenvNoCC.mkDerivation` Go packages in the corpus).
fn cabal2nix_file(root: &Path, path: &Path) -> Option<OverlayPin> {
    let text = nix_refs::strip_comments(&std::fs::read_to_string(path).ok()?);
    static HEAD: OnceLock<Regex> = OnceLock::new();
    let head = re(&HEAD, r"^\s*\{([^}]*)\}\s*:").captures(&text)?;
    if !head.get(1)?.as_str().split([',', ' ', '\n', '\t']).any(|a| a.trim() == "mkDerivation") {
        return None;
    }
    static CALL: OnceLock<Regex> = OnceLock::new();
    let call = re(&CALL, r"(?:^|[^\w.])mkDerivation\s*\{").find(&text)?;
    let body = &text[call.end()..];
    let version = match attr(body, "version").and_then(|v| literal(&v)) {
        Some(v) => PinVersion::Literal(v),
        None => PinVersion::NonLiteral,
    };
    let src = src_of(body);
    let source_hash = match src {
        PinSrc::Hackage => attr(body, "sha256").and_then(|v| sha256_hex(&v)),
        PinSrc::Git { .. } | PinSrc::Other => None,
    };
    Some(OverlayPin {
        form: PinForm::Cabal2nixFile,
        file: relative(root, path)?,
        version,
        src,
        source_hash,
        relations: Some(package_set::runtime_relations_of(body)),
        license: attr(body, "license").and_then(|l| package_set::classify_license(&l)),
        agreeing: Vec::new(),
        rebound_from: None,
    })
}

/// R3: no `src` is cabal2nix's Hackage default.
fn src_of(body: &str) -> PinSrc {
    static SRC: OnceLock<Regex> = OnceLock::new();
    let Some(m) = re(&SRC, r"\bsrc\s*=\s*([A-Za-z_.]+)\s*(\{[^}]*\})?").captures(body) else {
        return PinSrc::Hackage;
    };
    let fetcher = m.get(1).map(|f| f.as_str()).unwrap_or_default();
    let args = m.get(2).map(|a| a.as_str()).unwrap_or_default();
    let lit = |k: &str| attr(args, k).and_then(|v| literal(&v));
    // Spec 1640 (#1647): a checkout URL never carries its userinfo.
    let clean = |u: &str| waybill::identifiers::sanitize::sanitize_declared_url(u, "overlay pin").into_owned();
    if fetcher.ends_with("fetchgit") {
        if let (Some(url), Some(rev)) = (lit("url"), lit("rev")) {
            return PinSrc::Git { url: clean(&url), rev };
        }
    } else if fetcher.ends_with("fetchFromGitHub") {
        if let (Some(owner), Some(repo), Some(rev)) = (lit("owner"), lit("repo"), lit("rev")) {
            return PinSrc::Git { url: format!("https://github.com/{owner}/{repo}"), rev };
        }
    } else if fetcher.ends_with("fetchurl")
        && lit("url").is_some_and(|u| u.starts_with("mirror://hackage/") || u.contains("hackage.haskell.org"))
    {
        return PinSrc::Hackage;
    }
    PinSrc::Other
}

fn rebind_re() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    re(
        &R,
        r#"(?:^|[{;\s])"?([A-Za-z_][\w'-]*)"?\s*=\s*(?:doDistribute\s+)?[A-Za-z_][\w']*\.([A-Za-z_][\w'-]*)\s*;"#,
    )
}

/// #1780 — `name = <arg>.<alias>;` inside an overlay, where `<alias>` is a
/// versioned alias of the same package (`name_1_2_3`), the rule issue #1033
/// applies to the package set. Any other `a = b.c;` is an aliasing decision,
/// not a version pin, and is left alone.
fn rebinds_in(text: &str) -> Vec<(String, String)> {
    let spans = overlay_spans(text);
    rebind_re()
        .captures_iter(text)
        .filter_map(|c| {
            let (m, name, alias) = (c.get(0)?, c.get(1)?.as_str(), c.get(2)?.as_str());
            if !in_spans(m.start(), &spans) {
                return None;
            }
            let suffix = alias.strip_prefix(name)?.strip_prefix('_')?;
            let versioned = !suffix.is_empty() && suffix.split('_').all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()));
            versioned.then(|| (name.to_string(), alias.to_string()))
        })
        .collect()
}

/// Every pin one `.nix` file binds, keyed by attribute.
fn pins_in(root: &Path, nix: &Path, text: &str) -> Vec<(String, OverlayPin)> {
    let spans = overlay_spans(text);
    let mut out = Vec::new();
    for c in call_package_re().captures_iter(text) {
        let (Some(m), Some(lit)) = (c.get(0), c.get(1)) else { continue };
        if !in_spans(m.start(), &spans) {
            continue;
        }
        let Some(name) = binding_name(text, m.start()) else { continue };
        let Some(target) = nix_refs::resolve(nix, lit.as_str(), root) else { continue };
        let file = if target.is_dir() { target.join("default.nix") } else { target };
        if let Some(pin) = cabal2nix_file(root, &file) {
            out.push((name, pin));
        }
    }
    for c in packages_from_directory_re().captures_iter(text) {
        let (Some(m), Some(value)) = (c.get(0), c.get(1)) else { continue };
        if !in_spans(m.start(), &spans) {
            continue;
        }
        // `directory = ./d;`, or a filter over one literal directory such as
        // `lib.sourceFilesBySuffices ./d [ ".nix" ]`, which selects the same
        // `.nix` files. Any other value names no directory statically.
        let mut paths = path_literal_re().captures_iter(value.as_str()).filter_map(|p| p.get(1));
        let (Some(lit), None) = (paths.next(), paths.next()) else { continue };
        let Some(dir) = nix_refs::resolve(nix, lit.as_str(), root) else { continue };
        let Ok(entries) = std::fs::read_dir(&dir) else { continue };
        let mut files: Vec<PathBuf> = entries.filter_map(|e| e.ok().map(|e| e.path())).collect();
        files.sort();
        for f in files {
            let Some(name) = f.file_name().and_then(|n| n.to_str()).and_then(|n| n.strip_suffix(".nix")) else {
                continue;
            };
            if let Some(mut pin) = cabal2nix_file(root, &f) {
                pin.form = PinForm::PackagesFromDirectory;
                out.push((name.to_string(), pin));
            }
        }
    }
    let Some(here) = relative(root, nix) else { return out };
    let inline = |form, version: Option<String>, source_hash| OverlayPin {
        form,
        file: here.clone(),
        version: version.map(PinVersion::Literal).unwrap_or(PinVersion::NonLiteral),
        src: PinSrc::Hackage,
        source_hash,
        relations: None,
        license: None,
        agreeing: Vec::new(),
        rebound_from: None,
    };
    for c in call_hackage_re().captures_iter(text) {
        let (Some(m), Some(name_arg), Some(ver)) = (c.get(0), c.get(1), c.get(2)) else { continue };
        if !in_spans(m.start(), &spans) {
            continue;
        }
        let Some(name) = binding_name(text, m.start()).or_else(|| literal(name_arg.as_str())) else { continue };
        out.push((name, inline(PinForm::CallHackage, literal(ver.as_str()), None)));
    }
    for c in call_hackage_direct_re().captures_iter(text) {
        let (Some(m), Some(body)) = (c.get(0), c.get(1)) else { continue };
        if !in_spans(m.start(), &spans) {
            continue;
        }
        let body = body.as_str();
        let pkg = attr(body, "pkg").and_then(|v| literal(&v));
        let Some(name) = binding_name(text, m.start()).or(pkg) else { continue };
        let ver = attr(body, "ver").and_then(|v| literal(&v));
        let hash = attr(body, "sha256").and_then(|v| sha256_hex(&v));
        out.push((name, inline(PinForm::CallHackageDirect, ver, hash)));
    }
    for c in package_source_overrides_re().captures_iter(text) {
        let (Some(m), Some(body)) = (c.get(0), c.get(1)) else { continue };
        if !in_spans(m.start(), &spans) {
            continue;
        }
        for a in attr_value_re().captures_iter(body.as_str()) {
            let (Some(k), Some(v)) = (a.get(1), a.get(2)) else { continue };
            let v = v.as_str().trim();
            // A path is the project's own source (#1032, spec 1664), not a pin.
            if v.starts_with("./") || v.starts_with("../") || v.starts_with('/') {
                continue;
            }
            out.push((k.as_str().to_string(), inline(PinForm::PackageSourceOverrides, literal(v), None)));
        }
    }
    out
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests;
