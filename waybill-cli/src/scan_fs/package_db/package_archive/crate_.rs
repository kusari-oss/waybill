//! Spec 1970: a cached `.crate`, read from its own `Cargo.toml`.
//!
//! A crate is a gzip tar of one directory, `<name>-<version>/`, holding the
//! normalized `Cargo.toml` cargo wrote at publication, with literal
//! `[package] name` and `version` (2,041 of 2,041 measured).

use std::path::{Component, Path};

use flate2::read::GzDecoder;
use waybill_common::types::vocab::EvidenceKind;

use super::{Metadata, Unread};
use crate::scan_fs::catalog::{CatalogContext, CatalogError, CatalogOutput, ClaimKind, Tag};
use crate::scan_fs::package_db::declared_license;
use crate::scan_fs::walk_registry::{ReaderId, ReaderRegistration, SharedWalkerContext};

/// Spec 1970: cached `.crate` files as their packages.
pub(crate) struct CrateFileCataloger;

impl crate::scan_fs::catalog::Cataloger for CrateFileCataloger {
    fn tags(&self) -> &'static [Tag] {
        &[Tag::Ecosystem("cargo"), Tag::Tier("analyzed"), Tag::Evidence("archive")]
    }

    fn id(&self) -> crate::scan_fs::catalog::CatalogerId {
        ReaderId::CRATE_FILE
    }

    fn covers(&self) -> &'static [&'static str] {
        &["cargo"]
    }

    fn claims(&self) -> ClaimKind {
        ClaimKind::Other
    }

    fn registration(&self, _ctx: &CatalogContext<'_>) -> anyhow::Result<ReaderRegistration> {
        super::registration(ReaderId::CRATE_FILE, "**/*.crate", on_file)
    }

    fn finalize(
        &self,
        ctx: &CatalogContext<'_>,
        registration: &ReaderRegistration,
    ) -> Result<CatalogOutput, CatalogError> {
        Ok(super::finalize(
            ctx,
            registration,
            EvidenceKind::CrateFile,
            read,
            crate::scan_fs::package_db::cargo::build_cargo_purl,
        ))
    }
}

fn on_file(path: &Path, ctx: &SharedWalkerContext<'_>) {
    super::record(path, ctx, ReaderId::CRATE_FILE);
}

/// Whether a member is `<top>/Cargo.toml`, one directory deep.
fn is_manifest(member: &Path) -> bool {
    let parts: Vec<Component<'_>> = member.components().collect();
    matches!(parts.as_slice(), [Component::Normal(_), Component::Normal(file)] if *file == "Cargo.toml")
}

/// The crate's name, version and declared licence, from its `Cargo.toml`.
pub(crate) fn read(path: &Path) -> Result<Metadata, Unread> {
    let file = std::fs::File::open(path).map_err(|_| Unread::Unreadable)?;
    let mut archive = tar::Archive::new(GzDecoder::new(file));
    for member in archive.entries().map_err(|_| Unread::Undecodable)? {
        let member = member.map_err(|_| Unread::Undecodable)?;
        if !member.path().is_ok_and(|p| is_manifest(&p)) {
            continue;
        }
        let bytes = super::read_capped(member)?;
        let text = String::from_utf8(bytes).map_err(|_| Unread::Undecodable)?;
        return parse(&text, path);
    }
    Err(Unread::NoMetadata)
}

fn parse(text: &str, path: &Path) -> Result<Metadata, Unread> {
    let value: toml::Value = toml::from_str(text).map_err(|_| Unread::Unparsable)?;
    let package = value.get("package").ok_or(Unread::NoNameOrVersion)?;
    let field = |key: &str| {
        package.get(key).and_then(toml::Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string)
    };
    let name = field("name").ok_or(Unread::NoNameOrVersion)?;
    let version = field("version").ok_or(Unread::NoNameOrVersion)?;
    let licenses = field("license").map(|l| declared_license::resolve(&l, path).into_licenses()).unwrap_or_default();
    Ok(Metadata { name, version, licenses })
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;

    /// The `[package]` shape of `anyhow-1.0.102.crate`'s manifest
    /// (measurements.md), with synthetic values.
    const MANIFEST: &str = "[package]
edition = \"2021\"
rust-version = \"1.68\"
name = \"waybill-fixture-crate\"
version = \"1.0.1\"
authors = [\"Waybill Fixture\"]
build = \"build.rs\"
license = \"MIT OR Apache-2.0\"

[dev-dependencies.waybill-fixture-dev]
version = \"1.0\"
";

    fn p() -> &'static Path {
        Path::new("waybill-fixture-crate-1.0.1.crate")
    }

    #[test]
    fn s1970_the_measured_shape_reads() {
        let m = parse(MANIFEST, p()).unwrap();
        assert_eq!((m.name.as_str(), m.version.as_str()), ("waybill-fixture-crate", "1.0.1"));
        let licenses: Vec<String> = m.licenses.iter().map(|l| l.as_str().to_string()).collect();
        assert_eq!(licenses, ["MIT OR Apache-2.0"]);
    }

    #[test]
    fn s1970_what_is_not_a_published_manifest_is_unread() {
        assert_eq!(parse("[workspace]\nmembers = []\n", p()), Err(Unread::NoNameOrVersion));
        assert_eq!(
            parse("[package]\nname = \"x\"\nversion.workspace = true\n", p()),
            Err(Unread::NoNameOrVersion)
        );
        assert_eq!(parse("[package\n", p()), Err(Unread::Unparsable));
    }

    #[test]
    fn s1970_only_the_manifest_one_directory_deep_counts() {
        assert!(is_manifest(Path::new("waybill-fixture-crate-1.0.1/Cargo.toml")));
        assert!(!is_manifest(Path::new("Cargo.toml")));
        assert!(!is_manifest(Path::new("waybill-fixture-crate-1.0.1/sub/Cargo.toml")));
        assert!(!is_manifest(Path::new("waybill-fixture-crate-1.0.1/Cargo.toml.orig")));
    }

    fn crate_with(members: &[(&str, &[u8])]) -> tempfile::NamedTempFile {
        let file = tempfile::NamedTempFile::new().unwrap();
        let encoder = flate2::write::GzEncoder::new(file.reopen().unwrap(), flate2::Compression::default());
        let mut builder = tar::Builder::new(encoder);
        for (name, data) in members {
            let mut header = tar::Header::new_gnu();
            header.set_size(data.len() as u64);
            header.set_mode(0o644);
            header.set_cksum();
            builder.append_data(&mut header, name, *data).unwrap();
        }
        builder.into_inner().unwrap().finish().unwrap();
        file
    }

    #[test]
    fn s1970_a_crate_file_reads_through_its_manifest_member() {
        let good = crate_with(&[
            ("waybill-fixture-crate-1.0.1/Cargo.lock", b"version = 4\n"),
            ("waybill-fixture-crate-1.0.1/Cargo.toml", MANIFEST.as_bytes()),
        ]);
        assert_eq!(read(good.path()).unwrap().version, "1.0.1");
        let deep = crate_with(&[("waybill-fixture-crate-1.0.1/sub/Cargo.toml", MANIFEST.as_bytes())]);
        assert_eq!(read(deep.path()), Err(Unread::NoMetadata));
        let not_gzip = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(not_gzip.path(), b"not a crate").unwrap();
        assert!(read(not_gzip.path()).is_err());
    }
}
