//! Spec 1683 (#1530): archives built at test time with `waybill-fixture-*`
//! names. Tar archives are written by hand (ustar), because the `tar`
//! crate refuses the escaping names US3 needs.

use std::io::Write;
use std::path::Path;

/// One tar member.
pub enum Member {
    File(String, Vec<u8>),
    Symlink(String, String),
    Dir(String),
}

pub fn file(name: &str, bytes: &[u8]) -> Member {
    Member::File(name.to_string(), bytes.to_vec())
}

pub fn symlink(name: &str, target: &str) -> Member {
    Member::Symlink(name.to_string(), target.to_string())
}

fn octal(field: &mut [u8], value: u64) {
    let width = field.len() - 1;
    let text = format!("{value:0width$o}");
    field[..width].copy_from_slice(text.as_bytes());
    field[width] = 0;
}

fn header(name: &str, kind: u8, size: u64, link: &str) -> [u8; 512] {
    assert!(name.len() <= 100 && link.len() <= 100, "fixture names fit the ustar header");
    let mut h = [0u8; 512];
    h[..name.len()].copy_from_slice(name.as_bytes());
    octal(&mut h[100..108], 0o644);
    octal(&mut h[108..116], 0);
    octal(&mut h[116..124], 0);
    octal(&mut h[124..136], size);
    octal(&mut h[136..148], 0);
    h[156] = kind;
    h[157..157 + link.len()].copy_from_slice(link.as_bytes());
    h[257..263].copy_from_slice(b"ustar\0");
    h[263..265].copy_from_slice(b"00");
    h[148..156].copy_from_slice(b"        ");
    let sum: u32 = h.iter().map(|&b| u32::from(b)).sum();
    let text = format!("{sum:06o}\0 ");
    h[148..156].copy_from_slice(text.as_bytes());
    h
}

/// A ustar archive of `members`, in order, with the two end blocks.
pub fn tar(members: &[Member]) -> Vec<u8> {
    let mut out = Vec::new();
    for m in members {
        match m {
            Member::File(name, bytes) => {
                out.extend_from_slice(&header(name, b'0', bytes.len() as u64, ""));
                out.extend_from_slice(bytes);
                out.resize(out.len().div_ceil(512) * 512, 0);
            }
            Member::Symlink(name, target) => out.extend_from_slice(&header(name, b'2', 0, target)),
            Member::Dir(name) => out.extend_from_slice(&header(name, b'5', 0, "")),
        }
    }
    out.extend_from_slice(&[0u8; 1024]);
    out
}

pub fn gzip(bytes: &[u8]) -> Vec<u8> {
    let mut enc = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    enc.write_all(bytes).expect("gzip");
    enc.finish().expect("gzip")
}

/// An xz stream header followed by bytes: only the magic matters, since
/// the scan does not decode xz (research R3).
pub fn xz_stream() -> Vec<u8> {
    let mut v = vec![0xfd, b'7', b'z', b'X', b'Z', 0x00, 0x00, 0x04];
    v.extend_from_slice(b"waybill-fixture xz payload");
    v
}

pub fn zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut w = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let opts = zip::write::FileOptions::default().compression_method(zip::CompressionMethod::Stored);
    for (name, bytes) in entries {
        w.start_file(*name, opts).expect("zip entry");
        w.write_all(bytes).expect("zip write");
    }
    w.finish().expect("zip finish").into_inner()
}

pub const PC: &str = "prefix=/usr\nName: waybill-fixture\nDescription: fixture\nVersion: 1.2.3\nLibs: -lwaybill-fixture\n";
pub const CMAKE_VERSION: &str = "set(PACKAGE_VERSION \"1.2.3\")\n";
/// The identity the pkg-config file and the CMake version file both give.
pub const RECORD_PURL: &str = "pkg:generic/waybill-fixture@1.2.3";

pub fn elf() -> Vec<u8> {
    super::installed_lib::elf_shared_lib(b"waybill-fixture-library")
}

/// The devel payload: a shared library and its link, a pkg-config file
/// and a CMake package version file.
pub fn devel_members() -> Vec<Member> {
    vec![
        file("lib/libwaybill-fixture.so.1", &elf()),
        symlink("lib/libwaybill-fixture.so", "libwaybill-fixture.so.1"),
        file("lib/pkgconfig/waybill-fixture.pc", PC.as_bytes()),
        file("lib/cmake/waybill-fixture/waybill-fixtureConfigVersion.cmake", CMAKE_VERSION.as_bytes()),
    ]
}

/// The same members written to disk, as extracting them would.
pub fn write_extracted(root: &Path) {
    for m in devel_members() {
        match m {
            Member::File(name, bytes) => {
                let p = root.join(name);
                std::fs::create_dir_all(p.parent().expect("parent")).expect("mkdir");
                std::fs::write(p, bytes).expect("write");
            }
            Member::Symlink(name, target) => {
                #[cfg(unix)]
                std::os::unix::fs::symlink(target, root.join(name)).expect("symlink");
                #[cfg(not(unix))]
                let _ = (name, target);
            }
            Member::Dir(name) => std::fs::create_dir_all(root.join(name)).expect("mkdir"),
        }
    }
}

pub fn put(root: &Path, rel: &str, bytes: &[u8]) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().expect("parent")).expect("mkdir");
    std::fs::write(p, bytes).expect("write");
}
