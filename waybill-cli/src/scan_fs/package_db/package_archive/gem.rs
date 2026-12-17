//! Spec 1970: a cached `.gem`, read from its `metadata.gz`.
//!
//! A gem is a plain tar of `metadata.gz`, `data.tar.gz` and
//! `checksums.yaml.gz`. `metadata.gz` is the gem's specification as gzipped
//! YAML, tagged `!ruby/object:Gem::Specification`, with `version` a mapping
//! tagged `!ruby/object:Gem::Version`. `platform` is not read: the installed
//! gem reader does not read it either, so a platform gem merges with its
//! installed copy.

use std::path::Path;

use flate2::read::GzDecoder;
use serde_yaml::Value;
use waybill_common::types::vocab::EvidenceKind;

use super::{Metadata, Unread};
use crate::scan_fs::catalog::{CatalogContext, CatalogError, CatalogOutput, ClaimKind, Tag};
use crate::scan_fs::package_db::declared_license::{self, LicenseJoin};
use crate::scan_fs::walk_registry::{ReaderId, ReaderRegistration, SharedWalkerContext};

/// Spec 1970: cached `.gem` files as their packages.
pub(crate) struct GemFileCataloger;

impl crate::scan_fs::catalog::Cataloger for GemFileCataloger {
    fn tags(&self) -> &'static [Tag] {
        &[Tag::Ecosystem("gem"), Tag::Tier("analyzed"), Tag::Evidence("archive")]
    }

    fn id(&self) -> crate::scan_fs::catalog::CatalogerId {
        ReaderId::GEM_FILE
    }

    fn covers(&self) -> &'static [&'static str] {
        &["gem"]
    }

    fn claims(&self) -> ClaimKind {
        ClaimKind::Other
    }

    fn registration(&self, _ctx: &CatalogContext<'_>) -> anyhow::Result<ReaderRegistration> {
        super::registration(ReaderId::GEM_FILE, "**/*.gem", on_file)
    }

    fn finalize(
        &self,
        ctx: &CatalogContext<'_>,
        registration: &ReaderRegistration,
    ) -> Result<CatalogOutput, CatalogError> {
        Ok(super::finalize(
            ctx,
            registration,
            EvidenceKind::GemFile,
            read,
            crate::scan_fs::package_db::gem::build_gem_purl,
        ))
    }
}

fn on_file(path: &Path, ctx: &SharedWalkerContext<'_>) {
    super::record(path, ctx, ReaderId::GEM_FILE);
}

/// The gem's name, version and declared licences, from its `metadata.gz`.
pub(crate) fn read(path: &Path) -> Result<Metadata, Unread> {
    let file = std::fs::File::open(path).map_err(|_| Unread::Unreadable)?;
    let mut archive = tar::Archive::new(file);
    for member in archive.entries().map_err(|_| Unread::Undecodable)? {
        let member = member.map_err(|_| Unread::Undecodable)?;
        if member.path().ok().as_deref() != Some(Path::new("metadata.gz")) {
            continue;
        }
        let bytes = super::read_capped(GzDecoder::new(member))?;
        let text = String::from_utf8(bytes).map_err(|_| Unread::Undecodable)?;
        return parse(&text, path);
    }
    Err(Unread::NoMetadata)
}

fn untag(value: &Value) -> &Value {
    match value {
        Value::Tagged(tagged) => untag(&tagged.value),
        other => other,
    }
}

fn non_empty(value: Option<&Value>) -> Option<String> {
    value.and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string)
}

fn parse(text: &str, path: &Path) -> Result<Metadata, Unread> {
    let value: Value = serde_yaml::from_str(text).map_err(|_| Unread::Unparsable)?;
    let spec = untag(&value);
    let name = non_empty(spec.get("name")).ok_or(Unread::NoNameOrVersion)?;
    let version = spec.get("version").map(untag);
    let version = non_empty(version)
        .or_else(|| non_empty(version.and_then(|v| v.get("version"))))
        .ok_or(Unread::NoNameOrVersion)?;
    let terms: Vec<&str> = spec
        .get("licenses")
        .and_then(Value::as_sequence)
        .map(|s| s.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    let licenses = declared_license::resolve_many(&terms, LicenseJoin::Conjunction, path).into_licenses();
    Ok(Metadata { name, version, licenses })
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;

    /// The shape of `debug-1.11.0.gem`'s metadata (measurements.md), with
    /// synthetic values.
    const METADATA: &str = "--- !ruby/object:Gem::Specification
name: waybill-fixture-gem
version: !ruby/object:Gem::Version
  version: 1.2.3
platform: ruby
authors:
- Waybill Fixture
bindir: exe
cert_chain: []
date: 2025-06-17 00:00:00.000000000 Z
dependencies:
- !ruby/object:Gem::Dependency
  name: waybill-fixture-dep
  requirement: !ruby/object:Gem::Requirement
    requirements:
    - - \">=\"
      - !ruby/object:Gem::Version
        version: 1.0.0
  type: :runtime
  prerelease: false
licenses:
- Ruby
- BSD-2-Clause
";

    fn p() -> &'static Path {
        Path::new("waybill-fixture-gem-1.2.3.gem")
    }

    #[test]
    fn s1970_the_measured_shape_reads() {
        let m = parse(METADATA, p()).unwrap();
        assert_eq!((m.name.as_str(), m.version.as_str()), ("waybill-fixture-gem", "1.2.3"));
        let licenses: Vec<String> = m.licenses.iter().map(|l| l.as_str().to_string()).collect();
        assert_eq!(licenses, ["Ruby AND BSD-2-Clause"]);
    }

    #[test]
    fn s1970_a_plain_string_version_reads() {
        let m = parse("name: waybill-fixture-gem\nversion: 2.0.0\n", p()).unwrap();
        assert_eq!(m.version, "2.0.0");
        assert!(m.licenses.is_empty());
    }

    #[test]
    fn s1970_what_is_not_a_gem_specification_is_unread() {
        assert_eq!(parse("version: 1.0.0\n", p()), Err(Unread::NoNameOrVersion));
        assert_eq!(parse("name: waybill-fixture-gem\n", p()), Err(Unread::NoNameOrVersion));
        assert_eq!(parse("name: waybill-fixture-gem\nversion: ''\n", p()), Err(Unread::NoNameOrVersion));
        assert_eq!(
            parse("name: waybill-fixture-gem\nversion: !ruby/object:Gem::Version\n  version: ''\n", p()),
            Err(Unread::NoNameOrVersion)
        );
        assert_eq!(parse("name: [unclosed\n", p()), Err(Unread::Unparsable));
    }

    fn gem_with(members: &[(&str, &[u8])]) -> tempfile::NamedTempFile {
        let file = tempfile::NamedTempFile::new().unwrap();
        let mut builder = tar::Builder::new(file.reopen().unwrap());
        for (name, data) in members {
            let mut header = tar::Header::new_gnu();
            header.set_size(data.len() as u64);
            header.set_mode(0o644);
            header.set_cksum();
            builder.append_data(&mut header, name, *data).unwrap();
        }
        builder.finish().unwrap();
        file
    }

    fn gzip(bytes: &[u8]) -> Vec<u8> {
        use std::io::Write;
        let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        encoder.write_all(bytes).unwrap();
        encoder.finish().unwrap()
    }

    #[test]
    fn s1970_a_gem_file_reads_through_its_metadata_member() {
        let gem = gem_with(&[("metadata.gz", &gzip(METADATA.as_bytes())), ("data.tar.gz", b"")]);
        assert_eq!(read(gem.path()).unwrap().name, "waybill-fixture-gem");
        let no_metadata = gem_with(&[("data.tar.gz", b"")]);
        assert_eq!(read(no_metadata.path()), Err(Unread::NoMetadata));
        let empty = gem_with(&[("metadata.gz", b"")]);
        assert!(read(empty.path()).is_err());
        let over = gem_with(&[("metadata.gz", &gzip(&vec![b' '; (super::super::METADATA_LIMIT + 1) as usize]))]);
        assert_eq!(read(over.path()), Err(Unread::OverSizeLimit));
    }
}
