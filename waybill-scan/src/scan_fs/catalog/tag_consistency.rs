//! Spec 1703 (T014, research R4): a cataloger's tags cannot drift from
//! what it emits. Every entry and component a tree-phase cataloger keeps,
//! on the trees the measurement saw it emit on, must have its PURL type
//! among the cataloger's ecosystem tags and its tier among its tier tags.
//! Two kinds of identity are not an ecosystem tag (`emissions.md`, found by
//! this test):
//! - main modules: the scan's subjects, not its inventory;
//! - a package of the cataloger's ecosystem whose identity falls back to
//!   its source (`SOURCE_FALLBACK`): a uv.lock package from git, a path or a
//!   URL (`pkg:generic`), a Yocto recipe fetched from GitHub
//!   (`pkg:github`), and pants' resolve-namespace components. Tagging these
//!   would make `-ecosystem:generic` remove pip.
#![allow(clippy::unwrap_used)]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use super::builtin::ALL_CATALOGERS;
use super::dispatch::emitted;
use super::Tag;
use crate::scan_fs::{scan_path, ScanMode};

/// PURL types a package's identity falls back to when it comes from a
/// source rather than its ecosystem's registry.
const SOURCE_FALLBACK: &[&str] = &["generic", "github", "gitlab", "bitbucket", "codeberg", "sourcehut"];

/// In-repo fixture directories the measurement saw catalogers emit on.
const TREES: &[&str] = &[
    "golden_inputs",
    "produces_binaries",
    "scope_propagation",
    "pants_namespace_collision",
    "pants_shell",
    "ipk-files",
    "opkg-installed-db",
    "nix",
    "haskell_hpack",
    "cmake_tree_finds",
    "pants_coursier_jvm",
    "uv_lock",
    "yocto_recipe_enrich",
    "split_heterogeneous",
];

/// A dpkg database and an ELF library: what the in-repo trees lack.
fn os_and_binary_tree(root: &Path) {
    let put = |rel: &str, bytes: &[u8]| {
        let p = root.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, bytes).unwrap();
    };
    put(
        "var/lib/dpkg/status",
        b"Package: waybill-fixture-libalpha\nStatus: install ok installed\nPriority: optional\nSection: libs\n\
Installed-Size: 10\nMaintainer: Fixture <fixture@example.invalid>\nArchitecture: amd64\nVersion: 1.2.3-1\n\
Description: fixture package\n\n",
    );
    put("etc/os-release", b"ID=debian\nVERSION_ID=12\n");
    put("lib/libwaybill-fixture-free.so.1", &elf_shared_lib(b"libwaybill-fixture-free.so.1"));
}

/// A minimal ELF64 shared library, copied from `tests/common/installed_lib.rs`
/// (an integration-test helper the library's unit tests cannot import).
fn elf_shared_lib(rodata: &[u8]) -> Vec<u8> {
    let mut shstrtab = vec![0u8];
    let name_off = shstrtab.len() as u32;
    shstrtab.extend_from_slice(b".rodata\0");
    let shstr_off = shstrtab.len() as u32;
    shstrtab.extend_from_slice(b".shstrtab\0");
    let data_off = 64u64;
    let pad = 1024usize.saturating_sub(rodata.len());
    let strtab_off = data_off + rodata.len() as u64 + pad as u64;
    let shoff = strtab_off + shstrtab.len() as u64;
    let mut f = Vec::new();
    f.extend_from_slice(b"\x7fELF");
    f.extend_from_slice(&[2, 1, 1, 0]);
    f.extend_from_slice(&[0u8; 8]);
    f.extend_from_slice(&3u16.to_le_bytes()); // ET_DYN
    f.extend_from_slice(&62u16.to_le_bytes()); // x86_64
    f.extend_from_slice(&1u32.to_le_bytes());
    f.extend_from_slice(&0u64.to_le_bytes());
    f.extend_from_slice(&0u64.to_le_bytes());
    f.extend_from_slice(&shoff.to_le_bytes());
    f.extend_from_slice(&0u32.to_le_bytes());
    f.extend_from_slice(&64u16.to_le_bytes());
    f.extend_from_slice(&0u16.to_le_bytes());
    f.extend_from_slice(&0u16.to_le_bytes());
    f.extend_from_slice(&64u16.to_le_bytes());
    f.extend_from_slice(&3u16.to_le_bytes());
    f.extend_from_slice(&2u16.to_le_bytes());
    f.extend_from_slice(rodata);
    f.extend(std::iter::repeat_n(0u8, pad));
    f.extend_from_slice(&shstrtab);
    let mut sh = |name: u32, ty: u32, flags: u64, off: u64, size: u64| {
        f.extend_from_slice(&name.to_le_bytes());
        f.extend_from_slice(&ty.to_le_bytes());
        f.extend_from_slice(&flags.to_le_bytes());
        f.extend_from_slice(&0u64.to_le_bytes());
        f.extend_from_slice(&off.to_le_bytes());
        f.extend_from_slice(&size.to_le_bytes());
        f.extend_from_slice(&0u32.to_le_bytes());
        f.extend_from_slice(&0u32.to_le_bytes());
        f.extend_from_slice(&1u64.to_le_bytes());
        f.extend_from_slice(&0u64.to_le_bytes());
    };
    sh(0, 0, 0, 0, 0);
    sh(name_off, 1, 2, data_off, rodata.len() as u64); // PROGBITS, SHF_ALLOC
    sh(shstr_off, 3, 0, strtab_off, shstrtab.len() as u64);
    f
}

/// Spec 1970: a cached gem and a cached crate, so `gem_file` and
/// `crate_file` emit something on the trees.
fn package_archives_tree(root: &Path) {
    use std::io::Write;
    fn tar(members: &[(&str, &[u8])]) -> Vec<u8> {
        let mut builder = tar::Builder::new(Vec::new());
        for (name, data) in members {
            let mut header = tar::Header::new_gnu();
            header.set_size(data.len() as u64);
            header.set_mode(0o644);
            header.set_cksum();
            builder.append_data(&mut header, name, *data).unwrap();
        }
        builder.into_inner().unwrap()
    }
    fn gzip(bytes: &[u8]) -> Vec<u8> {
        let mut e = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        e.write_all(bytes).unwrap();
        e.finish().unwrap()
    }
    let metadata = b"--- !ruby/object:Gem::Specification\nname: waybill-fixture-gem\nversion: !ruby/object:Gem::Version\n  version: 1.0.0\n";
    let gem = tar(&[("metadata.gz", &gzip(metadata)), ("data.tar.gz", &gzip(&tar(&[("x.rb", b"1\n")])))]);
    let manifest = b"[package]\nname = \"waybill-fixture-crate\"\nversion = \"1.0.0\"\n";
    let krate = gzip(&tar(&[("waybill-fixture-crate-1.0.0/Cargo.toml", manifest)]));
    std::fs::create_dir_all(root.join("cache")).unwrap();
    std::fs::write(root.join("cache/waybill-fixture-gem-1.0.0.gem"), gem).unwrap();
    std::fs::write(root.join("cache/waybill-fixture-crate-1.0.0.crate"), krate).unwrap();
}

fn scan(root: &Path) -> Vec<emitted::Emission> {
    emitted::during(|| {
        scan_path(root, None, 1 << 30, true, false, false, ScanMode::Path, true, None, None, None, &Default::default(), None)
            .unwrap();
    })
}

#[test]
fn s1703_every_emission_is_within_its_catalogers_tags() {
    // Spec 1991 (#2140): removes the scratch root this test's `go` or
    // filter children create; only `scan_cmd` holds one otherwise.
    let _scratch = crate::scan_fs::package_db::golang::scratch::ScratchRootGuard::new();
    // Under the shared lock, and restored when the test ends: set bare, it
    // stayed set for every later test in a `cargo test` process and turned
    // the Go resolver's mock-proxy tests offline (#1888).
    let mut env = waybill_catalog::env_guard::EnvGuard::acquire();
    env.set("WAYBILL_OFFLINE", "1");
    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../waybill-cli/tests/fixtures");
    let extra = tempfile::tempdir().unwrap();
    os_and_binary_tree(extra.path());
    package_archives_tree(extra.path());
    let mut roots: Vec<PathBuf> = TREES.iter().map(|t| fixtures.join(t)).collect();
    roots.push(extra.path().to_path_buf());

    let mut seen: BTreeMap<&str, usize> = BTreeMap::new();
    let mut wrong = Vec::new();
    for root in &roots {
        assert!(root.is_dir(), "{} is gone", root.display());
        for (id, ecosystem, tier, main) in scan(root) {
            let cataloger = ALL_CATALOGERS.iter().find(|c| c.id() == id).unwrap();
            *seen.entry(id.as_str()).or_default() += 1;
            if main {
                continue;
            }
            let tags = cataloger.tags();
            let tagged = tags.iter().any(|t| matches!(t, Tag::Ecosystem(e) if *e == ecosystem));
            if !tagged && !SOURCE_FALLBACK.contains(&ecosystem.as_str()) {
                wrong.push(format!("{}: PURL type {ecosystem} in {}", id.as_str(), root.display()));
            }
            match tier.as_deref() {
                Some(t) if tags.iter().any(|tag| tag.is("tier", t)) => {}
                other => wrong.push(format!("{}: tier {other:?} in {}", id.as_str(), root.display())),
            }
        }
    }
    wrong.sort();
    wrong.dedup();
    assert!(wrong.is_empty(), "emissions outside their cataloger's tags:\n{}", wrong.join("\n"));
    // A tree that stopped exercising its catalogers would pass vacuously.
    for id in [
        "cargo", "npm", "pip", "golang", "gem", "haskell", "nix", "cmake", "dpkg", "binary", "opkg", "ipk_file", "gem_file",
        "crate_file",
    ] {
        assert!(seen.contains_key(id), "{id} emitted nothing on the trees: {seen:?}");
    }
}
