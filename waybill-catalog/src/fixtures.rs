//! Test fixtures other crates' tests share (spec 2025): the smallest files
//! the Go binary reader accepts, a minimal ELF with one section, and a
//! [`ResolvedComponent`] with every field empty, and a dependency edge. Synthetic by policy: names
//! are `waybill-fixture-*` or `example.test/*`, never real coordinates.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use waybill_common::resolution::{
    EnrichmentProvenance, Relationship, RelationshipType, ResolutionEvidence, ResolutionTechnique, ResolvedComponent,
};
use waybill_common::types::purl::Purl;

fn uvarint(mut v: u64) -> Vec<u8> {
    let mut out = Vec::new();
    while v >= 0x80 {
        out.push((v as u8) | 0x80);
        v >>= 7;
    }
    out.push(v as u8);
    out
}

/// A file the Go reader accepts: ELF magic, padding past the size floor,
/// then an inline BuildInfo blob the magic-prefix scan finds.
pub fn go_binary(main: &str, main_version: &str, deps: &[(&str, &str)]) -> Vec<u8> {
    let mut mod_info = format!("path\t{main}/cmd\nmod\t{main}\t{main_version}\t\n");
    for (name, version) in deps {
        mod_info.push_str(&format!("dep\t{name}\t{version}\th1:fixture=\n"));
    }
    let mut v = vec![0u8; 2048];
    v[..4].copy_from_slice(b"\x7fELF");
    v.extend_from_slice(b"\xff Go buildinf:");
    v.push(8);
    v.push(0x2);
    v.extend_from_slice(&[0u8; 16]);
    let build = b"go1.22.1";
    v.extend(uvarint(build.len() as u64));
    v.extend_from_slice(build);
    v.extend(uvarint(mod_info.len() as u64));
    v.extend_from_slice(mod_info.as_bytes());
    v
}

/// A minimal ELF64 with one named section holding `data`.
pub fn elf_with_section(name: &str, data: &[u8]) -> Vec<u8> {
    let mut shstrtab = vec![0u8];
    let name_off = shstrtab.len() as u32;
    shstrtab.extend_from_slice(name.as_bytes());
    shstrtab.push(0);
    let shstr_off = shstrtab.len() as u32;
    shstrtab.extend_from_slice(b".shstrtab\0");

    // Pad the payload area so the file clears the 1 KiB size floor.
    let data_off = 64u64;
    let pad = 2048usize.saturating_sub(data.len());
    let strtab_off = data_off + data.len() as u64 + pad as u64;
    let shoff = strtab_off + shstrtab.len() as u64;

    let mut f = Vec::new();
    f.extend_from_slice(b"\x7fELF");
    f.extend_from_slice(&[2, 1, 1, 0]); // 64-bit, little-endian, v1, SysV
    f.extend_from_slice(&[0u8; 8]);
    f.extend_from_slice(&2u16.to_le_bytes()); // ET_EXEC
    f.extend_from_slice(&62u16.to_le_bytes()); // x86-64
    f.extend_from_slice(&1u32.to_le_bytes());
    f.extend_from_slice(&0u64.to_le_bytes()); // entry
    f.extend_from_slice(&0u64.to_le_bytes()); // phoff
    f.extend_from_slice(&shoff.to_le_bytes());
    f.extend_from_slice(&0u32.to_le_bytes()); // flags
    f.extend_from_slice(&64u16.to_le_bytes()); // ehsize
    f.extend_from_slice(&0u16.to_le_bytes()); // phentsize
    f.extend_from_slice(&0u16.to_le_bytes()); // phnum
    f.extend_from_slice(&64u16.to_le_bytes()); // shentsize
    f.extend_from_slice(&3u16.to_le_bytes()); // shnum
    f.extend_from_slice(&2u16.to_le_bytes()); // shstrndx
    debug_assert_eq!(f.len(), 64);
    f.extend_from_slice(data);
    f.extend(std::iter::repeat_n(0u8, pad));
    f.extend_from_slice(&shstrtab);

    let mut sh = |name: u32, ty: u32, off: u64, size: u64| {
        f.extend_from_slice(&name.to_le_bytes());
        f.extend_from_slice(&ty.to_le_bytes());
        f.extend_from_slice(&0u64.to_le_bytes()); // flags
        f.extend_from_slice(&0u64.to_le_bytes()); // addr
        f.extend_from_slice(&off.to_le_bytes());
        f.extend_from_slice(&size.to_le_bytes());
        f.extend_from_slice(&0u32.to_le_bytes()); // link
        f.extend_from_slice(&0u32.to_le_bytes()); // info
        f.extend_from_slice(&1u64.to_le_bytes()); // addralign
        f.extend_from_slice(&0u64.to_le_bytes()); // entsize
    };
    sh(0, 0, 0, 0);
    sh(name_off, 1, data_off, data.len() as u64); // SHT_PROGBITS
    sh(shstr_off, 3, strtab_off, shstrtab.len() as u64); // SHT_STRTAB
    f
}


pub fn mk_component(purl_str: &str) -> ResolvedComponent {
    let purl = Purl::new(purl_str).expect("valid purl");
    ResolvedComponent {
        build_inclusion: None,
        artifact_presence: None,
        scope_evidence: None,
        name: purl.name().to_string(),
        version: purl.version().unwrap_or("0.0.0").to_string(),
        purl,
        evidence: ResolutionEvidence {
            technique: ResolutionTechnique::PackageDatabase,
            confidence: 0.85,
            source_connection_ids: vec![],
            source_file_paths: vec![],
            deps_dev_match: None,
            also: Vec::new(),
        },
        licenses: vec![],
        concluded_licenses: Vec::new(),
        hashes: vec![],
        supplier: None,
        cpes: vec![],
        advisories: vec![],
        occurrences: vec![],
        lifecycle_scope: None,
        requirement_ranges: Vec::new(),
        source_type: None,
        sbom_tier: None,
        buildinfo_status: None,
        evidence_kind: None,
        binary_class: None,
        binary_stripped: None,
        linkage_kind: None,
        detected_go: None,
        confidence: None,
        binary_packed: None,
        npm_role: None,
        raw_version: None,
        parent_purl: None,
        co_owned_by: None,
        shade_relocation: None,
        external_references: Vec::new(),
        extra_annotations: Default::default(),
        binary_role: None,
    }
}

/// A `depends-on` edge from `from` to `to` (spec 2025: moved from
/// `waybill-sbom/src/generate/graph_completeness/test_support.rs`).
pub fn mk_rel(from: &str, to: &str) -> Relationship {
    Relationship {
        from: from.to_string(),
        to: to.to_string(),
        relationship_type: RelationshipType::DependsOn,
        provenance: EnrichmentProvenance {
            source: "test-support".to_string(),
            data_type: "dependency-graph".to_string(),
        },
    }
}
