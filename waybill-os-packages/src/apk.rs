//! Parse `/lib/apk/db/installed` — Alpine's installed-package database.
//!
//! The format is a sequence of stanzas separated by blank lines. Each
//! stanza has single-letter key lines (`KEY:value`). Keys we consume:
//! - `P:` — package name
//! - `V:` — version
//! - `A:` — architecture
//! - `D:` — whitespace-separated dependency specifiers
//!
//! Other keys (`C:` checksum, `I:` install size, `M:` maintainer, etc.)
//! are ignored. Unlike dpkg, apk has no continuation-line syntax —
//! every line is `<letter>:<value>`.

use std::path::Path;

use anyhow::{Context, Result};
use base64::engine::general_purpose::STANDARD as B64_STANDARD;
use base64::Engine as _;
use waybill_common::types::license::SpdxExpression;
use waybill_common::types::purl::{encode_purl_segment, Purl};

use waybill_catalog::entry::PackageDbEntry;

const APK_INSTALLED_PATH: &str = "lib/apk/db/installed";

/// One file entry from an apk installed-db package stanza —
/// a rootfs-relative path plus optional apk-provided SHA-1
/// extracted from the file's `Z:` companion line. The SHA-1 is
/// `None` when the package's stanza omitted the `Z:` line for
/// this file (rare; very old apk dbs or malformed stanzas) or
/// when the `Z:` line uses a non-`Q1` scheme that waybill
/// doesn't recognize.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ApkFileEntry {
    pub path: String,
    pub sha1: Option<String>,
}

/// Read and parse the apk installed-db beneath `rootfs`. Empty output
/// when the file is absent (typical for Debian/Ubuntu rootfs); errors
/// only on present-but-malformed.
///
/// `namespace` is the PURL namespace, derived by the dispatcher from
/// `/etc/os-release::ID` (`alpine`, `wolfi`, `chainguard`, …) — see
/// #1253. It was hardcoded to `alpine` until then, which put every
/// Wolfi and Chainguard package under a namespace no vulnerability
/// database resolves.
///
/// v6 Phase E: `distro_version` — when `Some`, stamp
/// `&distro=<namespace>-<VERSION_ID>` on every PURL, matching the
/// packaging-purl convention for apk. Callers typically pass the
/// value of `/etc/os-release::VERSION_ID` read by the dispatcher.
pub fn read(
    rootfs: &Path,
    namespace: &str,
    distro_version: Option<&str>,
) -> Result<Vec<PackageDbEntry>> {
    let path = rootfs.join(APK_INSTALLED_PATH);
    if !path.is_file() {
        return Ok(Vec::new());
    }
    let text = std::fs::read_to_string(&path)
        .with_context(|| format!("reading {}", path.display()))?;
    let source = path.to_string_lossy().into_owned();
    Ok(parse(&text, &source, namespace, distro_version))
}

/// Parse `/lib/apk/db/installed` a second time in scan-claim mode —
/// collect every file owned by some installed apk package into
/// `claimed` as a rootfs-joined absolute path.
///
/// apk's installed-db interleaves package fields with file listings:
/// `F:<dirpath>` lines declare a directory, and each subsequent
/// `R:<basename>` line names a regular file inside that directory.
/// A new `F:` resets the current directory; a new package (blank-line
/// delimited stanza) implicitly resets too.
///
/// Milestone 004 post-ship fix — drives binary walker's skip gate.
/// No-op when the file is absent; malformed lines are tolerated
/// (partial claims don't cause a scan failure).
#[cfg(test)]
pub fn collect_claimed_paths(
    rootfs: &Path,
    claimed: &mut std::collections::HashSet<std::path::PathBuf>,
    #[cfg(unix)] claimed_inodes: &mut std::collections::HashSet<(u64, u64)>,
) {
    claims_from(
        rootfs,
        &ownership(rootfs),
        claimed,
        #[cfg(unix)]
        claimed_inodes,
    );
}

/// Spec 2021: each package's `F:`/`R:` files, owned by its `P:`. A file
/// listed before any `P:` in its stanza has no owner, so it is neither owned
/// nor claimed.
pub fn ownership(rootfs: &Path) -> waybill_catalog::catalog::Ownership {
    let mut out = waybill_catalog::catalog::Ownership::default();
    for (name, files) in read_file_lists(rootfs) {
        out.push(
            waybill_catalog::catalog::Owner::Package { ecosystem: "apk", name, arch: None },
            waybill_catalog::catalog::Owned::Files(files.into_iter().map(|f| f.path).collect()),
        );
    }
    out
}

/// The claims of the listing: each file, rootfs-joined, dual-inserted (raw
/// and parent-canonical) so the walker matches regardless of a symlinked
/// layout.
fn claims_from(
    rootfs: &Path,
    listing: &waybill_catalog::catalog::Ownership,
    claimed: &mut std::collections::HashSet<std::path::PathBuf>,
    #[cfg(unix)] claimed_inodes: &mut std::collections::HashSet<(u64, u64)>,
) {
    // Perf: cache canonicalized parents across the whole apk claim loop
    // (see dpkg::claims_from for rationale).
    let mut parent_cache: std::collections::HashMap<
        std::path::PathBuf,
        Option<std::path::PathBuf>,
    > = std::collections::HashMap::new();
    for (_, owned) in &listing.0 {
        let waybill_catalog::catalog::Owned::Files(files) = owned else { continue };
        for rel in files {
            waybill_catalog::catalog::insert_claim_with_canonical_cached(
                claimed,
                #[cfg(unix)]
                claimed_inodes,
                rootfs.join(rel),
                &mut parent_cache,
            );
        }
    }
}

/// Walk `<rootfs>/lib/apk/db/installed` once and build a per-package
/// file-list map. The apk stanza format encodes file ownership
/// inline via interleaved `F:<dir>` (directory), `R:<basename>`
/// (regular file), and `Z:<checksum>` (file's apk-provided SHA-1)
/// lines — no companion files like dpkg's `info/<pkg>.list`.
///
/// Returns a map keyed on package name with each value being a
/// `Vec<ApkFileEntry>` carrying the rootfs-relative path and the
/// optional apk-provided SHA-1. Returns an empty map when the
/// file is absent (typical for Debian/Ubuntu rootfs) or
/// unreadable; never errors.
///
/// Stanza boundaries (blank lines) reset the current package and
/// directory tracking. Files declared without a current `F:` (which
/// shouldn't happen in well-formed databases) are silently skipped
/// to match the `collect_claimed_paths` posture. `Z:` lines without
/// a preceding `R:` in the same stanza are also dropped.
pub fn read_file_lists(
    rootfs: &Path,
) -> std::collections::HashMap<String, Vec<ApkFileEntry>> {
    let path = rootfs.join(APK_INSTALLED_PATH);
    let Ok(text) = std::fs::read_to_string(&path) else {
        return std::collections::HashMap::new();
    };
    let mut out: std::collections::HashMap<String, Vec<ApkFileEntry>> =
        std::collections::HashMap::new();
    let mut current_pkg: Option<String> = None;
    let mut current_dir: Option<String> = None;
    for line in text.lines() {
        if line.is_empty() {
            current_pkg = None;
            current_dir = None;
            continue;
        }
        if line.len() < 2 || line.as_bytes()[1] != b':' {
            continue;
        }
        match line.as_bytes()[0] {
            b'P' => {
                current_pkg = Some(line[2..].to_string());
                current_dir = None;
            }
            b'F' => {
                current_dir = Some(line[2..].to_string());
            }
            b'R' => {
                let basename = &line[2..];
                if let (Some(pkg), Some(dir)) = (&current_pkg, &current_dir) {
                    let rel = if dir.is_empty() {
                        basename.to_string()
                    } else {
                        format!("{dir}/{basename}")
                    };
                    out.entry(pkg.clone()).or_default().push(ApkFileEntry {
                        path: rel,
                        sha1: None,
                    });
                }
            }
            b'Z' => {
                // Attach the apk-provided SHA-1 to the most-recent R:
                // entry for the current package. Z: lines without a
                // preceding R: in the stanza (or with no current_pkg)
                // are silently dropped.
                if let Some(pkg) = current_pkg.as_deref() {
                    if let Some(entries) = out.get_mut(pkg) {
                        if let Some(last) = entries.last_mut() {
                            last.sha1 = parse_apk_z_value(&line[2..]);
                        }
                    }
                }
            }
            _ => {}
        }
    }
    out
}

/// Decode an apk `Z:` line value into a 40-hex-char lowercase
/// SHA-1 string. apk uses `Q1<base64-encoded-20-bytes>` (the only
/// scheme waybill recognizes today). Returns `None` for any other
/// prefix, malformed base64, or wrong-length payload.
fn parse_apk_z_value(z_value: &str) -> Option<String> {
    let payload = z_value.trim().strip_prefix("Q1")?;
    if payload.is_empty() {
        return None;
    }
    let decoded = B64_STANDARD.decode(payload).ok()?;
    if decoded.len() != 20 {
        return None;
    }
    Some(decoded.iter().map(|b| format!("{b:02x}")).collect())
}

fn parse(
    text: &str,
    source_path: &str,
    namespace: &str,
    distro_version: Option<&str>,
) -> Vec<PackageDbEntry> {
    let mut out = Vec::new();
    for stanza in text.split("\n\n") {
        if stanza.trim().is_empty() {
            continue;
        }
        if let Some(entry) = parse_stanza(stanza, source_path, namespace, distro_version) {
            out.push(entry);
        }
    }
    out
}

fn parse_stanza(
    stanza: &str,
    source_path: &str,
    namespace: &str,
    distro_version: Option<&str>,
) -> Option<PackageDbEntry> {
    let mut name = None;
    let mut version = None;
    let mut arch = None;
    let mut depends_raw: Option<String> = None;
    let mut origin: Option<String> = None;
    let mut maintainer: Option<String> = None;
    let mut license_raw: Option<String> = None;
    for line in stanza.lines() {
        if line.len() < 2 || line.as_bytes()[1] != b':' {
            continue;
        }
        let key = line.as_bytes()[0];
        let val = line[2..].to_string();
        match key {
            b'P' => name = Some(val),
            b'V' => version = Some(val),
            b'A' => arch = Some(val),
            b'D' => depends_raw = Some(val),
            // `o:` (lowercase) — origin, the aport this package was
            // built from. Alpine advisories are published against it
            // rather than the installed name: `libcrypto3` and
            // `libssl3` both carry `o:openssl`, and OSV answers for
            // `openssl` only. Subpackages always share their aport's
            // version, so the `V:` field above is also the origin's
            // version — apk records no separate one. See #1248.
            b'o' => origin = Some(val),
            // `m:` (lowercase) — package maintainer, e.g.
            // `Natanael Copa <ncopa@alpinelinux.org>`. Note: Alpine
            // uses lowercase for this field; capital M is unused in
            // the installed-db format. Freeform, passed through
            // verbatim.
            b'm' => maintainer = Some(val),
            // `L:` (uppercase) — license string. Usually an SPDX
            // expression (`MIT`, `MIT AND BSD-2-Clause`), occasionally
            // prose like `GPL-2.0-only OR GPL-3.0-only`. Canonicalised
            // below; non-canonical values drop silently.
            b'L' => license_raw = Some(val),
            _ => {}
        }
    }
    let name = name?;
    let raw_version = version?;
    if name.is_empty() || raw_version.is_empty() {
        return None;
    }

    // Milestone 197 US2 (#563): split epoch prefix out of the raw
    // `V:` field before PURL construction, mirroring the m190 opkg
    // / m197 US1 dpkg fix pattern. Epoch flows into the PURL as
    // `?epoch=<N>` qualifier per purl-spec.
    let (epoch, version) = parse_apk_version_with_epoch(&raw_version);

    let purl_str =
        build_apk_purl(namespace, &name, &version, arch.as_deref(), distro_version, epoch);
    let purl = Purl::new(&purl_str).ok()?;

    let depends = depends_raw
        .as_deref()
        .map(parse_depends)
        .unwrap_or_default();

    // #1248 — the origin's own PURL, distinguished from this
    // package's by `arch=source` per purl-spec's deb/apk type
    // definitions. Built with the same builder, so the `distro` and
    // `epoch` qualifiers stay consistent with the installed entry.
    let mut extra_annotations: std::collections::BTreeMap<String, serde_json::Value> =
        Default::default();
    if let Some(origin) = origin
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let source_purl = build_apk_purl(
            namespace,
            origin,
            &version,
            Some("source"),
            distro_version,
            epoch,
        );
        waybill_catalog::os_source_package::annotate(&mut extra_annotations, &source_purl);
    }

    let licenses: Vec<SpdxExpression> = license_raw
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .and_then(|s| SpdxExpression::try_canonical(s).ok())
        .into_iter()
        .collect();

    Some(PackageDbEntry {
        extra_source_paths: Vec::new(),
        depends_ecosystem: None,
        build_inclusion: None,
        purl,
        name,
        version,
        arch,
        source_path: source_path.to_string(),
        depends,
        maintainer: maintainer.filter(|s| !s.is_empty()),
        licenses,
        lifecycle_scope: None,
        requirement_ranges: Vec::new(),
        source_type: None,
        buildinfo_status: None,
        evidence_kind: None,
        binary_class: None,
        binary_stripped: None,
        linkage_kind: None,
        detected_go: None,
        confidence: None,
        binary_packed: None,
        raw_version: None,
        parent_purl: None,
        npm_role: None,
        co_owned_by: None,
        hashes: Vec::new(),
        sbom_tier: Some(waybill_common::types::vocab::SbomTier::Deployed),
        shade_relocation: None,
        extra_annotations,
        binary_role: None,
    })
}

/// Assemble an apk PURL.
///
/// Shape:
/// `pkg:apk/<namespace>/<name>@<version>[?arch=<arch>][{&|?}distro=<namespace>-<ver>]`.
///
/// - `namespace`: the distro's `/etc/os-release::ID`, lowercased by the
///   dispatcher — `alpine`, `wolfi`, `chainguard`. Fills both the PURL
///   namespace and the `distro=` prefix, exactly as `build_deb_purl`
///   does for deb (#1253).
/// - `arch`: Optional `arch` qualifier stamped first.
/// - `distro_version`: Optional raw `VERSION_ID` (e.g. `3.20.9`) — when
///   present, emitted as `distro=<namespace>-<version_id>` per the
///   purl-spec apk convention. Prefix-delimited by `?` or `&` depending
///   on whether arch already opened the qualifier list.
fn build_apk_purl(
    namespace: &str,
    name: &str,
    version: &str,
    arch: Option<&str>,
    distro_version: Option<&str>,
    epoch: Option<u32>,
) -> String {
    // purl-spec § Character encoding: name and version are
    // percent-encoded strings. `+` in apk names (e.g. `libxml++`) and
    // versions (e.g. `3.2.0+alpine1`) MUST encode to `%2B`.
    let mut s = format!(
        "pkg:apk/{}/{}@{}",
        namespace,
        encode_purl_segment(name),
        encode_purl_segment(version),
    );
    let mut qualifier_open = false;
    if let Some(a) = arch {
        if !a.is_empty() {
            s.push_str(&format!("?arch={a}"));
            qualifier_open = true;
        }
    }
    if let Some(dv) = distro_version {
        if !dv.is_empty() {
            s.push(if qualifier_open { '&' } else { '?' });
            s.push_str("distro=");
            s.push_str(namespace);
            s.push('-');
            s.push_str(dv);
            qualifier_open = true;
        }
    }
    // Milestone 197 US2 (#563): epoch qualifier per purl-spec —
    // omitted when None or Some(0) per m190 opkg convention.
    if let Some(e) = epoch {
        if e != 0 {
            s.push(if qualifier_open { '&' } else { '?' });
            s.push_str(&format!("epoch={e}"));
        }
    }
    s
}

/// Milestone 197 US2 (#563): extract an optional epoch prefix from a
/// raw apk `V:` version string. Same shape as dpkg / opkg:
/// `<digits>:<upstream-version>-<release>`. Mirrors
/// `dpkg::parse_deb_version_with_epoch`.
fn parse_apk_version_with_epoch(raw: &str) -> (Option<u32>, String) {
    if let Some(colon_pos) = raw.find(':') {
        let (prefix, rest) = raw.split_at(colon_pos);
        if !prefix.is_empty() && prefix.chars().all(|c| c.is_ascii_digit()) {
            if let Ok(v) = prefix.parse::<u32>() {
                return (Some(v), rest[1..].to_string());
            }
        }
    }
    (None, raw.to_string())
}

/// Tokenise apk's `D:` field. Format is whitespace-separated; tokens
/// may embed version constraints (`libc>=1.2`) or look like
/// `provides=value`. Filter rules:
/// - Leading `!` is a **conflict**, not a dependency — skip entirely.
/// - Tokens starting with `/` are file-path dependencies (`/bin/sh`) —
///   not packages, skip.
/// - Tokens containing `:` are pkgconfig/sonames (`so:libc.so.6`) —
///   not packages, skip.
/// - Otherwise, truncate at the first version-constraint operator.
fn parse_depends(raw: &str) -> Vec<String> {
    let mut out = Vec::new();
    for tok in raw.split_whitespace() {
        if tok.starts_with('!') {
            continue;
        }
        let end = tok
            .find(['<', '>', '=', '~'])
            .unwrap_or(tok.len());
        let name = &tok[..end];
        if name.is_empty() || name.starts_with('/') || name.contains(':') {
            continue;
        }
        out.push(name.to_string());
    }
    out
}

/// Spec 1696: the apk installed-package database as a cataloger. The one way a scan runs it.
pub struct ApkCataloger;

impl waybill_catalog::catalog::Cataloger for ApkCataloger {
    fn tags(&self) -> &'static [waybill_catalog::catalog::Tag] {
        use waybill_catalog::catalog::Tag::{Ecosystem, Evidence, Tier};
        &[Ecosystem("apk"), Tier("deployed"), Evidence("installed-db")]
    }

    fn id(&self) -> waybill_catalog::catalog::CatalogerId {
        waybill_catalog::walk_registry::ReaderId::APK
    }

    fn covers(&self) -> &'static [&'static str] {
        &["apk"]
    }

    fn claims(&self) -> waybill_catalog::catalog::ClaimKind {
        waybill_catalog::catalog::ClaimKind::Os
    }

    fn registration(
        &self,
        _ctx: &waybill_catalog::catalog::CatalogContext<'_>,
    ) -> anyhow::Result<waybill_catalog::walk_registry::ReaderRegistration> {
        Ok(waybill_catalog::walk_registry::ReaderRegistration::no_walk(self.id()))
    }

    fn finalize(
        &self,
        ctx: &waybill_catalog::catalog::CatalogContext<'_>,
        _registration: &waybill_catalog::walk_registry::ReaderRegistration,
    ) -> Result<waybill_catalog::catalog::CatalogOutput, waybill_catalog::catalog::CatalogError> {
        let entries = match read(ctx.root, ctx.os_id.unwrap_or("alpine"), ctx.distro_version) {
            Ok(entries) => entries,
            // An absent database is `Ok` and empty; this one is there and could
            // not be read (spec 1696, FR-017).
            Err(e) => {
                return Err(waybill_catalog::catalog::CatalogError::recoverable(
                    waybill_catalog::catalog::Reason::UnreadableInput,
                    format!("the apk installed file could not be read: {e:#}"),
                )
                .at(ctx.root.join(APK_INSTALLED_PATH)));
            }
        };
        let owned = ownership(ctx.root);
        let mut claims = waybill_catalog::catalog::PathClaims::default();
        claims_from(
            ctx.root,
            &owned,
            &mut claims.paths,
            #[cfg(unix)]
            &mut claims.inodes,
        );
        Ok(waybill_catalog::catalog::CatalogOutput::from_entries(entries).with_os_claims(claims).with_ownership(owned))
    }
}


#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;

    /// Spec 2021 (FR-002): the claims derived from the listing equal the
    /// claims of the producer before it (a frozen copy).
    #[test]
    fn claims_from_the_listing_equal_the_old_producers() {
        fn old(rootfs: &Path, claimed: &mut HashSet<PathBuf>, #[cfg(unix)] inodes: &mut HashSet<(u64, u64)>) {
            let text = std::fs::read_to_string(rootfs.join(APK_INSTALLED_PATH)).unwrap();
            let mut cache = std::collections::HashMap::new();
            let mut current_dir: Option<String> = None;
            for line in text.lines() {
                if line.is_empty() {
                    current_dir = None;
                    continue;
                }
                if line.len() < 2 || line.as_bytes()[1] != b':' {
                    continue;
                }
                match line.as_bytes()[0] {
                    b'F' => current_dir = Some(line[2..].to_string()),
                    b'R' => {
                        if let Some(dir) = &current_dir {
                            let rel = if dir.is_empty() { line[2..].to_string() } else { format!("{dir}/{}", &line[2..]) };
                            waybill_catalog::catalog::insert_claim_with_canonical_cached(
                                claimed,
                                #[cfg(unix)]
                                inodes,
                                rootfs.join(&rel),
                                &mut cache,
                            );
                        }
                    }
                    _ => {}
                }
            }
        }
        use std::collections::HashSet;
        use std::path::PathBuf;
        let d = tempfile::tempdir().unwrap();
        let db = d.path().join(APK_INSTALLED_PATH);
        std::fs::create_dir_all(db.parent().unwrap()).unwrap();
        std::fs::create_dir_all(d.path().join("usr/bin")).unwrap();
        std::fs::write(d.path().join("usr/bin/waybill-fixture-a"), "x").unwrap();
        std::fs::write(
            &db,
            "P:waybill-fixture-a\nV:1.0-r0\nF:usr/bin\nR:waybill-fixture-a\nZ:Q1abc=\nR:gone\nF:\nR:top\n\nP:waybill-fixture-b\nV:2\nF:usr/lib\nR:libb.so\n",
        )
        .unwrap();
        let (mut a, mut b) = (HashSet::new(), HashSet::new());
        #[cfg(unix)]
        let (mut ai, mut bi) = (HashSet::new(), HashSet::new());
        old(d.path(), &mut a, #[cfg(unix)] &mut ai);
        collect_claimed_paths(d.path(), &mut b, #[cfg(unix)] &mut bi);
        assert_eq!(a, b);
        #[cfg(unix)]
        assert_eq!(ai, bi);
        assert!(a.iter().any(|p| p.ends_with("usr/lib/libb.so")) && a.iter().any(|p| p.ends_with("top")));
    }

    const SOURCE: &str = "/lib/apk/db/installed";

    #[test]
    fn parses_single_package_stanza() {
        let text = "\
C:Q1hfcDK11P2x+nDzvAZKQl8oV4QFE=
P:musl
V:1.2.4-r2
A:aarch64
T:the musl c library (libc) implementation
";
        let entries = parse(text, SOURCE, "alpine", None);
        assert_eq!(entries.len(), 1);
        let e = &entries[0];
        assert_eq!(e.name, "musl");
        assert_eq!(e.version, "1.2.4-r2");
        assert_eq!(e.arch.as_deref(), Some("aarch64"));
        assert_eq!(
            e.purl.as_str(),
            "pkg:apk/alpine/musl@1.2.4-r2?arch=aarch64"
        );
    }

    #[test]
    fn parses_maintainer_and_license_fields() {
        // Real APK installed-db entries carry `M:` (maintainer) and
        // `L:` (license) — lifts sbomqs NTIA 2025 `comp_supplier`
        // and `comp_license` on alpine fixtures.
        let text = "\
P:musl
V:1.2.4-r2
A:aarch64
m:Timo Teras <timo.teras@iki.fi>
L:MIT
";
        let entries = parse(text, SOURCE, "alpine", None);
        assert_eq!(entries.len(), 1);
        let e = &entries[0];
        assert_eq!(e.maintainer.as_deref(), Some("Timo Teras <timo.teras@iki.fi>"));
        assert_eq!(e.licenses.len(), 1);
        assert_eq!(e.licenses[0].as_str(), "MIT");
    }

    #[test]
    fn parses_compound_license_expression() {
        let text = "\
P:gnu-utils
V:1.0-r0
A:x86_64
L:GPL-2.0-only OR GPL-3.0-only
";
        let entries = parse(text, SOURCE, "alpine", None);
        assert_eq!(entries.len(), 1);
        assert_eq!(
            entries[0].licenses[0].as_str(),
            "GPL-2.0-only OR GPL-3.0-only"
        );
    }

    #[test]
    fn non_canonical_license_drops_silently() {
        // Freeform prose that can't be canonicalised to SPDX
        // shouldn't fail the whole record — the component still
        // surfaces with no license, same as today's baseline.
        let text = "\
P:obscure-pkg
V:1.0-r0
A:x86_64
L:custom internal license see LICENSE file
";
        let entries = parse(text, SOURCE, "alpine", None);
        assert_eq!(entries.len(), 1);
        assert!(entries[0].licenses.is_empty());
    }

    #[test]
    fn parses_multiple_stanzas_with_depends() {
        let text = "\
P:alpine-baselayout
V:3.4.3-r1
A:aarch64
D:alpine-baselayout-data=3.4.3-r1 /bin/sh so:libc.musl-aarch64.so.1

P:busybox
V:1.36.1-r5
A:aarch64
D:so:libc.musl-aarch64.so.1
";
        let entries = parse(text, SOURCE, "alpine", None);
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].depends, vec!["alpine-baselayout-data"]);
        // so:... and /bin/sh are pseudo-deps; both filtered out.
        assert!(entries[1].depends.is_empty());
    }

    #[test]
    fn depends_parser_handles_version_constraints() {
        assert_eq!(
            parse_depends("libc>=1.2 zlib~=1.0 openssl=3.1"),
            vec!["libc", "zlib", "openssl"]
        );
    }

    #[test]
    fn depends_parser_drops_conflict_markers_and_pseudo_deps() {
        assert_eq!(
            parse_depends("!bad-pkg /bin/sh so:libcrypto.so.3 curl"),
            vec!["curl"]
        );
    }

    #[test]
    fn missing_required_fields_skip_entry() {
        let text = "C:hash\nV:1.0\n";
        let entries = parse(text, SOURCE, "alpine", None);
        assert!(entries.is_empty());
    }

    #[test]
    fn read_function_returns_empty_when_file_missing() {
        let dir = tempfile::tempdir().unwrap();
        let out = read(dir.path(), "alpine", None).unwrap();
        assert!(out.is_empty());
    }

    /// #1248 — the non-equal case this feature exists for:
    /// `libcrypto3` is built from the `openssl` aport, and OSV answers
    /// only for the latter.
    #[test]
    fn origin_differing_from_name_emits_a_source_package_purl() {
        // Synthetic coordinates, real shape: a subpackage whose
        // origin differs from its own name. Real ones (`libcrypto3`
        // built from `openssl`) trip Kusari Inspector's advisory scan
        // — see PRs #285 and #640.
        let stanza = "P:waybill-fixture-libcrypto\nV:1.2.3-r0\nA:x86_64\no:waybill-fixture-ssl\nL:Apache-2.0";
        let e = parse_stanza(stanza, "/lib/apk/db/installed", "alpine", Some("3.23.4")).unwrap();
        assert_eq!(
            e.purl.as_str(),
            "pkg:apk/alpine/waybill-fixture-libcrypto@1.2.3-r0?arch=x86_64&distro=alpine-3.23.4"
        );
        assert_eq!(
            e.extra_annotations
                .get(waybill_catalog::os_source_package::ANN_SOURCE_PACKAGE)
                .and_then(|v| v.as_str()),
            Some("pkg:apk/alpine/waybill-fixture-ssl@1.2.3-r0?arch=source&distro=alpine-3.23.4"),
            "the origin's PURL must carry arch=source and the same distro qualifier"
        );
    }

    /// The common case. Emitted deliberately: see
    /// `os_source_package::annotate` for why the equal case is not
    /// suppressed.
    #[test]
    fn origin_equal_to_name_still_emits() {
        let stanza = "P:waybill-fixture-z\nV:1.3.2-r0\nA:x86_64\no:waybill-fixture-z";
        let e = parse_stanza(stanza, "/lib/apk/db/installed", "alpine", Some("3.23.4")).unwrap();
        assert_eq!(
            e.extra_annotations
                .get(waybill_catalog::os_source_package::ANN_SOURCE_PACKAGE)
                .and_then(|v| v.as_str()),
            Some("pkg:apk/alpine/waybill-fixture-z@1.3.2-r0?arch=source&distro=alpine-3.23.4")
        );
    }

    /// Negative control. A stanza with no `o:` must not have one
    /// synthesized from the package name — that would assert
    /// something the packaging metadata never said, and would make
    /// the annotation useless as a signal of whether a consumer may
    /// fall back to the installed name.
    #[test]
    fn absent_origin_synthesizes_nothing() {
        let stanza = "P:waybill-fixture-keys\nV:2.5-r0\nA:x86_64";
        let e = parse_stanza(stanza, "/lib/apk/db/installed", "alpine", Some("3.23.4")).unwrap();
        assert!(
            !e.extra_annotations
                .contains_key(waybill_catalog::os_source_package::ANN_SOURCE_PACKAGE),
            "no o: field means no source package, not the package's own name"
        );
    }

    /// An empty `o:` is the same as absent, not an origin named "".
    #[test]
    fn blank_origin_synthesizes_nothing() {
        let stanza = "P:waybill-fixture-keys\nV:2.5-r0\nA:x86_64\no:   ";
        let e = parse_stanza(stanza, "/lib/apk/db/installed", "alpine", Some("3.23.4")).unwrap();
        assert!(!e
            .extra_annotations
            .contains_key(waybill_catalog::os_source_package::ANN_SOURCE_PACKAGE));
    }

    #[test]
    fn build_apk_purl_stamps_distro_qualifier_after_arch() {
        let p = build_apk_purl(
            "alpine",
            "busybox",
            "1.36.1-r31",
            Some("aarch64"),
            Some("3.20.9"),
            None,
        );
        assert_eq!(p, "pkg:apk/alpine/busybox@1.36.1-r31?arch=aarch64&distro=alpine-3.20.9");
    }

    #[test]
    fn build_apk_purl_stamps_distro_when_no_arch() {
        let p = build_apk_purl("alpine", "busybox", "1.36.1-r31", None, Some("3.20.9"), None);
        assert_eq!(p, "pkg:apk/alpine/busybox@1.36.1-r31?distro=alpine-3.20.9");
    }

    /// #1253 — the namespace fills BOTH slots. Asserting only the
    /// `pkg:apk/wolfi/` prefix would pass with the `distro=` prefix still
    /// hardcoded, and a consumer that maps the qualifier to an advisory
    /// ecosystem reads that half, not the namespace.
    #[test]
    fn build_apk_purl_uses_the_namespace_for_both_slots() {
        let p = build_apk_purl(
            "wolfi",
            "waybill-fixture-ssl",
            "3.0.0-r1",
            Some("x86_64"),
            Some("20230201"),
            None,
        );
        assert_eq!(
            p,
            "pkg:apk/wolfi/waybill-fixture-ssl@3.0.0-r1?arch=x86_64&distro=wolfi-20230201"
        );
    }

    /// #1253 — and with no `VERSION_ID` the namespace still moves, since
    /// that is the half OSV resolves by PURL at all.
    #[test]
    fn build_apk_purl_honours_the_namespace_without_a_distro_version() {
        let p = build_apk_purl(
            "chainguard",
            "waybill-fixture-ssl",
            "3.0.0-r1",
            Some("x86_64"),
            None,
            None,
        );
        assert_eq!(
            p,
            "pkg:apk/chainguard/waybill-fixture-ssl@3.0.0-r1?arch=x86_64"
        );
    }

    /// #1253 — the `arch=source` PURL from #1248 goes through the same
    /// builder, so it must carry the namespace too. A Wolfi SBOM whose
    /// source rows still said `alpine` would reintroduce the whole bug
    /// for exactly the identifier OS advisory feeds are keyed by.
    #[test]
    fn parse_threads_the_namespace_to_the_source_purl() {
        let text = "P:waybill-fixture-libssl\nV:1.2.3-r0\nA:x86_64\no:waybill-fixture-ssl\n";
        let entries = parse(text, SOURCE, "wolfi", Some("20230201"));
        assert_eq!(entries.len(), 1);
        assert_eq!(
            entries[0].purl.as_str(),
            "pkg:apk/wolfi/waybill-fixture-libssl@1.2.3-r0?arch=x86_64&distro=wolfi-20230201"
        );
        assert_eq!(
            entries[0]
                .extra_annotations
                .get(waybill_catalog::os_source_package::ANN_SOURCE_PACKAGE)
                .and_then(|v| v.as_str()),
            Some("pkg:apk/wolfi/waybill-fixture-ssl@1.2.3-r0?arch=source&distro=wolfi-20230201"),
        );
    }

    #[test]
    fn build_apk_purl_without_distro_unchanged() {
        let p = build_apk_purl("alpine", "busybox", "1.36.1-r31", Some("aarch64"), None, None);
        assert_eq!(p, "pkg:apk/alpine/busybox@1.36.1-r31?arch=aarch64");
    }

    #[test]
    fn parse_threads_distro_version_to_stanza_purls() {
        let text = "P:busybox\nV:1.36.1-r31\nA:aarch64\n";
        let entries = parse(text, SOURCE, "alpine", Some("3.20.9"));
        assert_eq!(entries.len(), 1);
        assert_eq!(
            entries[0].purl.as_str(),
            "pkg:apk/alpine/busybox@1.36.1-r31?arch=aarch64&distro=alpine-3.20.9"
        );
    }

    // Milestone 100: `#[cfg(unix)]` — apk is Alpine-only.
    #[cfg(unix)]
    #[test]
    fn read_function_reads_from_rootfs_relative_path() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join(APK_INSTALLED_PATH);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(
            &p,
            "P:zlib\nV:1.3-r0\nA:x86_64\n",
        )
        .unwrap();
        let out = read(dir.path(), "alpine", None).unwrap();
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].name, "zlib");
        assert!(out[0].source_path.ends_with("/lib/apk/db/installed"));
    }

    // ---- Milestone 039: per-package file-list extraction ----------------

    /// Helper: write a synthetic apk installed-db at the rootfs-
    /// relative path used in production.
    fn write_installed_db(rootfs: &std::path::Path, body: &str) {
        let p = rootfs.join(APK_INSTALLED_PATH);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(&p, body).unwrap();
    }

    #[test]
    fn read_file_lists_extracts_per_package_paths() {
        let dir = tempfile::tempdir().unwrap();
        // Two packages, each owning two files. apk stanza format:
        // P: package, V: version, F: directory, R: basename.
        write_installed_db(
            dir.path(),
            "P:foo\n\
             V:1.0\n\
             F:usr/bin\n\
             R:foo\n\
             F:etc\n\
             R:foo.conf\n\
             \n\
             P:bar\n\
             V:2.0\n\
             F:usr/lib\n\
             R:libbar.so.1\n\
             R:libbar.so\n",
        );
        let map = read_file_lists(dir.path());
        assert_eq!(map.len(), 2);

        let foo = map.get("foo").expect("foo entry");
        assert_eq!(foo.len(), 2);
        let foo_paths: Vec<&str> = foo.iter().map(|e| e.path.as_str()).collect();
        assert!(foo_paths.contains(&"usr/bin/foo"));
        assert!(foo_paths.contains(&"etc/foo.conf"));

        let bar = map.get("bar").expect("bar entry");
        assert_eq!(bar.len(), 2);
        let bar_paths: Vec<&str> = bar.iter().map(|e| e.path.as_str()).collect();
        assert!(bar_paths.contains(&"usr/lib/libbar.so.1"));
        assert!(bar_paths.contains(&"usr/lib/libbar.so"));
    }

    #[test]
    fn read_file_lists_handles_empty_dir_for_root_level_files() {
        // Some packages (e.g. baselayout-data) have F: with empty
        // value followed by R: lines for files at the rootfs root.
        let dir = tempfile::tempdir().unwrap();
        write_installed_db(
            dir.path(),
            "P:baselayout-data\n\
             V:0.1\n\
             F:\n\
             R:.profile\n",
        );
        let map = read_file_lists(dir.path());
        let entries = map.get("baselayout-data").expect("entry");
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].path, ".profile");
        assert_eq!(entries[0].sha1, None);
    }

    #[test]
    fn read_file_lists_returns_empty_when_db_absent() {
        let dir = tempfile::tempdir().unwrap();
        // No installed-db file at all.
        let map = read_file_lists(dir.path());
        assert!(map.is_empty());
    }

    #[test]
    fn read_file_lists_resets_state_on_blank_line_between_stanzas() {
        // If state-reset is broken, baz's R: would attribute to foo
        // because no F: was seen for baz before blank-line boundary.
        let dir = tempfile::tempdir().unwrap();
        write_installed_db(
            dir.path(),
            "P:foo\n\
             V:1.0\n\
             F:usr/bin\n\
             R:foo\n\
             \n\
             P:baz\n\
             V:1.0\n\
             R:orphan\n",
        );
        let map = read_file_lists(dir.path());
        // foo should have its 1 file. baz has no F: before R:, so the
        // R: line is silently dropped — same posture as
        // `collect_claimed_paths`.
        assert_eq!(map.get("foo").map(|v| v.len()), Some(1));
        assert!(
            !map.contains_key("baz") || map.get("baz").is_none_or(|v| v.is_empty()),
            "orphan R: without preceding F: should be skipped"
        );
    }

    // ---- Milestone 040 US2: Z:-line SHA-1 cross-ref ---------------------

    /// Z: line carrying the apk-provided SHA-1 surfaces on the
    /// preceding R: file's `sha1` field.
    ///
    /// Test value: SHA-1("hello world") = 2aae6c35c94fcfb415dbe95f408b9ce91ee846ed
    /// Base64 of those 20 bytes: Kq5sNclPz7QV2+lfQIuc6R7oRu0=
    #[test]
    fn read_file_lists_extracts_z_line_sha1() {
        let dir = tempfile::tempdir().unwrap();
        write_installed_db(
            dir.path(),
            "P:foo\n\
             V:1.0\n\
             F:usr/bin\n\
             R:foo\n\
             Z:Q1Kq5sNclPz7QV2+lfQIuc6R7oRu0=\n",
        );
        let map = read_file_lists(dir.path());
        let foo = map.get("foo").expect("foo entry");
        assert_eq!(foo.len(), 1);
        assert_eq!(foo[0].path, "usr/bin/foo");
        assert_eq!(
            foo[0].sha1.as_deref(),
            Some("2aae6c35c94fcfb415dbe95f408b9ce91ee846ed"),
            "Z: line SHA-1 should decode to lowercase 40-hex"
        );
    }

    /// Multiple R: lines without intervening Z: each have sha1=None.
    /// Adding a Z: only attaches to the IMMEDIATELY preceding R:.
    #[test]
    fn read_file_lists_handles_missing_z_line() {
        let dir = tempfile::tempdir().unwrap();
        write_installed_db(
            dir.path(),
            "P:foo\n\
             V:1.0\n\
             F:usr/bin\n\
             R:foo\n\
             R:bar\n",
        );
        let map = read_file_lists(dir.path());
        let foo = map.get("foo").expect("foo entry");
        assert_eq!(foo.len(), 2);
        for entry in foo {
            assert_eq!(
                entry.sha1, None,
                "no Z: line in stanza → all entries should have sha1=None"
            );
        }
    }

    /// Defensive: only the documented `Q1` prefix is recognized.
    /// Hypothetical future schemes (Q2, Q3, ...) are silently
    /// ignored — file's sha1 stays None rather than mis-decoding.
    #[test]
    fn read_file_lists_rejects_non_q1_prefix() {
        let dir = tempfile::tempdir().unwrap();
        write_installed_db(
            dir.path(),
            "P:foo\n\
             V:1.0\n\
             F:usr/bin\n\
             R:foo\n\
             Z:Q2Kq5sNclPz7QV2+lfQIuc6R7oRu0=\n",
        );
        let map = read_file_lists(dir.path());
        let foo = map.get("foo").expect("foo entry");
        assert_eq!(foo.len(), 1);
        assert_eq!(
            foo[0].sha1, None,
            "Q2-prefixed scheme is unknown → sha1 must be None"
        );
    }

    // ---------------------------------------------------------------
    // Milestone 197 US2 (#563): epoch qualifier emission tests
    // ---------------------------------------------------------------

    #[test]
    fn parse_apk_version_with_epoch_extracts_epoch() {
        assert_eq!(parse_apk_version_with_epoch("1:2.0-r0"), (Some(1), "2.0-r0".to_string()));
    }

    #[test]
    fn parse_apk_version_with_epoch_preserves_explicit_zero() {
        assert_eq!(parse_apk_version_with_epoch("0:1.0"), (Some(0), "1.0".to_string()));
    }

    #[test]
    fn parse_apk_version_with_epoch_no_epoch_returns_raw() {
        assert_eq!(parse_apk_version_with_epoch("1.36.1-r31"), (None, "1.36.1-r31".to_string()));
    }

    #[test]
    fn parse_apk_version_with_epoch_graceful_on_non_digit_prefix() {
        assert_eq!(parse_apk_version_with_epoch("not:1.0"), (None, "not:1.0".to_string()));
    }

    #[test]
    fn build_apk_purl_emits_epoch_qualifier_when_nonzero() {
        let p =
            build_apk_purl("alpine", "test-pkg", "2.0-r0", Some("amd64"), Some("3.20.9"), Some(1));
        assert_eq!(p, "pkg:apk/alpine/test-pkg@2.0-r0?arch=amd64&distro=alpine-3.20.9&epoch=1");
    }

    #[test]
    fn build_apk_purl_omits_epoch_qualifier_when_zero() {
        let p =
            build_apk_purl("alpine", "test-pkg", "1.0", Some("amd64"), Some("3.20.9"), Some(0));
        assert_eq!(p, "pkg:apk/alpine/test-pkg@1.0?arch=amd64&distro=alpine-3.20.9");
    }

    #[test]
    fn scan_epoch_versioned_apk_stanza_emits_qualifier_purl() {
        // Full parse-path integration: synthetic apk stanza with
        // V:1:2.0-r0 must emit pkg:apk/alpine/test-pkg@2.0-r0?arch=amd64&distro=alpine-3.20.9&epoch=1.
        // Regression test for m197 US2 / #563.
        let text = "P:test-pkg\nV:1:2.0-r0\nA:amd64\n";
        let entries = parse(text, SOURCE, "alpine", Some("3.20.9"));
        assert_eq!(entries.len(), 1);
        assert_eq!(
            entries[0].purl.as_str(),
            "pkg:apk/alpine/test-pkg@2.0-r0?arch=amd64&distro=alpine-3.20.9&epoch=1"
        );
    }
}