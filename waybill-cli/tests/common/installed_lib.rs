//! Helpers for the installed-library reader tests (spec 1531, #1531):
//! synthetic install prefixes built in a tempdir and scanned in all three
//! formats. Nothing is fetched.

use std::path::Path;
use std::process::Command;

use serde_json::Value;

/// The three documents of one scan, plus its log.
pub struct Docs {
    pub cdx: Value,
    pub spdx23: Value,
    pub spdx3: Value,
    pub stderr: String,
}

/// Write `content` to `root/rel`, creating parent directories.
pub fn write(root: &Path, rel: &str, content: &str) {
    let p = root.join(rel);
    std::fs::create_dir_all(p.parent().expect("parent")).expect("mkdir");
    std::fs::write(p, content).expect("write");
}

/// Scan `target` with `mode` (`--path` or `--image`) in all three formats.
pub fn scan_with(mode: &str, target: &Path, extra: &[&str]) -> Docs {
    let out_dir = tempfile::tempdir().expect("tempdir");
    let (c, s2, s3) = (
        out_dir.path().join("o.cdx.json"),
        out_dir.path().join("o.spdx.json"),
        out_dir.path().join("o.spdx3.json"),
    );
    let home = tempfile::tempdir().expect("home");
    let out = Command::new(super::bin())
        .env("HOME", home.path())
        .env("WAYBILL_FIXED_TIMESTAMP", "2026-01-01T00:00:00Z")
        .args(["--offline", "sbom", "scan", mode])
        .arg(target)
        .args(["--no-deep-hash", "--format", "cyclonedx-json,spdx-2.3-json,spdx-3-json"])
        .arg("--output")
        .arg(format!("cyclonedx-json={}", c.display()))
        .arg("--output")
        .arg(format!("spdx-2.3-json={}", s2.display()))
        .arg("--output")
        .arg(format!("spdx-3-json={}", s3.display()))
        .args(extra)
        .output()
        .expect("spawn waybill");
    assert!(out.status.success(), "scan failed: {}", String::from_utf8_lossy(&out.stderr));
    let read = |p: &Path| -> Value {
        serde_json::from_slice(&std::fs::read(p).expect("read output")).expect("parse output")
    };
    Docs {
        cdx: read(&c),
        spdx23: read(&s2),
        spdx3: read(&s3),
        stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
    }
}

pub fn scan(target: &Path) -> Docs {
    scan_with("--path", target, &[])
}

/// A CycloneDX property value.
pub fn prop<'a>(c: &'a Value, name: &str) -> Option<&'a str> {
    c["properties"].as_array()?.iter().find(|p| p["name"] == name)?["value"].as_str()
}

/// Every CycloneDX component, nested ones included.
pub fn components(cdx: &Value) -> Vec<&Value> {
    fn walk<'a>(v: &'a Value, out: &mut Vec<&'a Value>) {
        for c in v["components"].as_array().into_iter().flatten() {
            out.push(c);
            walk(c, out);
        }
    }
    let mut out = Vec::new();
    walk(cdx, &mut out);
    out
}

pub fn component<'a>(cdx: &'a Value, purl: &str) -> Option<&'a Value> {
    components(cdx).into_iter().find(|c| c["purl"] == purl)
}

/// Sorted PURLs of components starting with `prefix`.
pub fn purls_with_prefix(cdx: &Value, prefix: &str) -> Vec<String> {
    let mut v: Vec<String> = components(cdx)
        .into_iter()
        .filter_map(|c| c["purl"].as_str())
        .filter(|p| p.starts_with(prefix))
        .map(str::to_string)
        .collect();
    v.sort();
    v.dedup();
    v
}

/// The `dependsOn` list of the component with `purl`, sorted.
pub fn depends_on(cdx: &Value, purl: &str) -> Vec<String> {
    let Some(c) = component(cdx, purl) else { return Vec::new() };
    let r = c["bom-ref"].as_str().unwrap_or("");
    let mut v: Vec<String> = cdx["dependencies"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|d| d["ref"] == r)
        .and_then(|d| d["dependsOn"].as_array())
        .into_iter()
        .flatten()
        .filter_map(|x| x.as_str())
        .filter_map(|r| {
            components(cdx).into_iter().find(|c| c["bom-ref"] == r).and_then(|c| c["purl"].as_str())
        })
        .map(str::to_string)
        .collect();
    v.sort();
    v
}

/// A document-scope waybill field from CycloneDX metadata properties,
/// parsed as JSON.
pub fn cdx_doc_field(cdx: &Value, field: &str) -> Option<Value> {
    let v = cdx["metadata"]["properties"].as_array()?.iter().find(|p| p["name"] == field)?["value"].as_str()?;
    serde_json::from_str(v).ok()
}

/// A document-scope waybill field from an SPDX 2.3 or SPDX 3 document's
/// annotation envelopes, parsed as JSON.
pub fn spdx_doc_field(doc: &Value, field: &str) -> Option<Value> {
    let anns: Vec<&Value> = doc["annotations"]
        .as_array()
        .into_iter()
        .flatten()
        .chain(doc["@graph"].as_array().into_iter().flatten().filter(|e| e["type"] == "Annotation"))
        .collect();
    anns.iter().find_map(|a| {
        let env = a["comment"].as_str().or_else(|| a["statement"].as_str())?;
        let env: Value = serde_json::from_str(env).ok()?;
        if env["field"] != field {
            return None;
        }
        serde_json::from_str(env["value"].as_str()?).ok()
    })
}

/// The same document-scope field from all three formats; panics if they
/// disagree. `None` when absent from all three.
pub fn doc_field_all_formats(docs: &Docs, field: &str) -> Option<Value> {
    let c = cdx_doc_field(&docs.cdx, field);
    let s2 = spdx_doc_field(&docs.spdx23, field);
    let s3 = spdx_doc_field(&docs.spdx3, field);
    assert_eq!(c, s2, "{field}: CycloneDX and SPDX 2.3 disagree");
    assert_eq!(c, s3, "{field}: CycloneDX and SPDX 3 disagree");
    c
}

/// Spec 1966: C283's counts, `M/T`, read from where CycloneDX states them:
/// the purl identity entry's `binary-analysis` method value, `defines M of
/// the T symbols in …`. `None` without symbol evidence.
pub fn symbols_matched(c: &Value) -> Option<String> {
    c.pointer("/evidence/identity")?
        .as_array()?
        .iter()
        .filter(|i| i["field"] == "purl")
        .flat_map(|i| i["methods"].as_array().into_iter().flatten())
        .filter(|m| m["technique"] == "binary-analysis")
        .filter_map(|m| m["value"].as_str())
        .find_map(|v| {
            let (matched, rest) = v.strip_prefix("defines ")?.split_once(" of the ")?;
            let (total, _) = rest.split_once(" symbols in the ")?;
            Some(format!("{matched}/{total}"))
        })
}

/// Source files (C18) of a component, sorted.
pub fn source_files(c: &Value) -> Vec<String> {
    let Some(v) = prop(c, "waybill:source-files") else { return Vec::new() };
    let mut out: Vec<String> = serde_json::from_str::<Vec<String>>(v)
        .unwrap_or_else(|_| v.split(',').map(str::to_string).collect());
    out.sort();
    out
}

/// Catalog row `row`'s values from all three formats, through the parity
/// extractors; panics if the formats disagree.
pub fn row_all_formats(docs: &Docs, row: &str) -> std::collections::BTreeSet<String> {
    let e = waybill::parity::extractors::EXTRACTORS
        .iter()
        .find(|e| e.row_id == row)
        .unwrap_or_else(|| panic!("no extractor for {row}"));
    let (a, b, c) = ((e.cdx)(&docs.cdx), (e.spdx23)(&docs.spdx23), (e.spdx3)(&docs.spdx3));
    assert_eq!(a, b, "{row}: CycloneDX and SPDX 2.3 disagree");
    assert_eq!(a, c, "{row}: CycloneDX and SPDX 3 disagree");
    a
}

/// A dpkg database at `root` owning `owned` (paths relative to the root,
/// without a leading `/`) through package `pkg`.
pub fn dpkg_owning(root: &Path, pkg: &str, owned: &[&str]) {
    write(
        root,
        "var/lib/dpkg/status",
        &format!("Package: {pkg}\nStatus: install ok installed\nVersion: 1.0\nArchitecture: amd64\n"),
    );
    let list: String = owned.iter().map(|p| format!("/{p}\n")).collect();
    write(root, &format!("var/lib/dpkg/info/{pkg}:amd64.list"), &list);
}

/// The `waybill:installed-library-coverage` record, agreeing across formats.
pub fn coverage(docs: &Docs) -> Option<Value> {
    doc_field_all_formats(docs, "waybill:installed-library-coverage")
}

pub fn skipped(cov: &Value, reason: &str) -> u64 {
    cov["skipped"][reason].as_u64().unwrap_or(u64::MAX)
}

/// A minimal ELF64 shared library (`ET_DYN`, no program headers, so no
/// `PT_INTERP`) whose `.rodata` section holds `rodata`. Adapted from the
/// cargo-auditable fixture in `closure_binary_contents.rs`.
pub fn elf_shared_lib(rodata: &[u8]) -> Vec<u8> {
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

/// Spec 1644: [`elf_shared_lib`] plus a `.dynsym` (with `.dynstr`) holding
/// `defined` as global functions in `.rodata` and `undefined` as
/// `SHN_UNDEF` imports. Section 1 is `.rodata`, as in `elf_shared_lib`.
pub fn elf_shared_lib_with_dynsym(rodata: &[u8], defined: &[&str], undefined: &[&str]) -> Vec<u8> {
    let mut shstrtab = vec![0u8];
    let mut name = |n: &str| {
        let off = shstrtab.len() as u32;
        shstrtab.extend_from_slice(n.as_bytes());
        shstrtab.push(0);
        off
    };
    let (n_rodata, n_dynsym, n_dynstr, n_shstr) = (name(".rodata"), name(".dynsym"), name(".dynstr"), name(".shstrtab"));

    let mut dynstr = vec![0u8];
    let mut dynsym = vec![0u8; 24]; // the null symbol
    for (names, shndx) in [(defined, 1u16), (undefined, 0u16)] {
        for n in names {
            let st_name = dynstr.len() as u32;
            dynstr.extend_from_slice(n.as_bytes());
            dynstr.push(0);
            dynsym.extend_from_slice(&st_name.to_le_bytes());
            dynsym.push(0x12); // STB_GLOBAL << 4 | STT_FUNC
            dynsym.push(0);
            dynsym.extend_from_slice(&shndx.to_le_bytes());
            dynsym.extend_from_slice(&0u64.to_le_bytes());
            dynsym.extend_from_slice(&0u64.to_le_bytes());
        }
    }

    let align8 = |v: usize| (v + 7) & !7;
    let rodata_off = 64usize;
    let dynsym_off = align8(rodata_off + rodata.len().max(1024));
    let dynstr_off = dynsym_off + dynsym.len();
    let shstr_off = dynstr_off + dynstr.len();
    let shoff = align8(shstr_off + shstrtab.len());

    let mut f = Vec::new();
    f.extend_from_slice(b"\x7fELF");
    f.extend_from_slice(&[2, 1, 1, 0]);
    f.extend_from_slice(&[0u8; 8]);
    f.extend_from_slice(&3u16.to_le_bytes()); // ET_DYN
    f.extend_from_slice(&62u16.to_le_bytes()); // x86_64
    f.extend_from_slice(&1u32.to_le_bytes());
    f.extend_from_slice(&0u64.to_le_bytes());
    f.extend_from_slice(&0u64.to_le_bytes());
    f.extend_from_slice(&(shoff as u64).to_le_bytes());
    f.extend_from_slice(&0u32.to_le_bytes());
    f.extend_from_slice(&64u16.to_le_bytes());
    f.extend_from_slice(&0u16.to_le_bytes());
    f.extend_from_slice(&0u16.to_le_bytes());
    f.extend_from_slice(&64u16.to_le_bytes());
    f.extend_from_slice(&5u16.to_le_bytes()); // e_shnum
    f.extend_from_slice(&4u16.to_le_bytes()); // e_shstrndx
    f.extend_from_slice(rodata);
    f.resize(dynsym_off, 0);
    f.extend_from_slice(&dynsym);
    f.extend_from_slice(&dynstr);
    f.extend_from_slice(&shstrtab);
    f.resize(shoff, 0);
    #[allow(clippy::too_many_arguments)]
    let mut sh = |name: u32, ty: u32, flags: u64, off: usize, size: usize, link: u32, info: u32, entsize: u64| {
        f.extend_from_slice(&name.to_le_bytes());
        f.extend_from_slice(&ty.to_le_bytes());
        f.extend_from_slice(&flags.to_le_bytes());
        f.extend_from_slice(&0u64.to_le_bytes());
        f.extend_from_slice(&(off as u64).to_le_bytes());
        f.extend_from_slice(&(size as u64).to_le_bytes());
        f.extend_from_slice(&link.to_le_bytes());
        f.extend_from_slice(&info.to_le_bytes());
        f.extend_from_slice(&8u64.to_le_bytes());
        f.extend_from_slice(&entsize.to_le_bytes());
    };
    sh(0, 0, 0, 0, 0, 0, 0, 0);
    sh(n_rodata, 1, 2, rodata_off, rodata.len(), 0, 0, 0); // PROGBITS, SHF_ALLOC
    sh(n_dynsym, 11, 2, dynsym_off, dynsym.len(), 3, 1, 24); // SHT_DYNSYM, link .dynstr
    sh(n_dynstr, 3, 2, dynstr_off, dynstr.len(), 0, 0, 0);
    sh(n_shstr, 3, 0, shstr_off, shstrtab.len(), 0, 0, 0);
    f
}

/// Spec 1681: an ELF64 file of type `e_type` (2 = `ET_EXEC`, 3 = `ET_DYN`)
/// whose dynamic linking names libraries the way waybill reads them.
///
/// `object`'s ELF `imports()` names a library only through symbol
/// versioning, not through `DT_NEEDED` alone. So each library in `needed`
/// gets one undefined `.dynsym` symbol whose `.gnu.version` index points at
/// a `.gnu.version_r` entry naming the library file. `.dynamic` carries
/// `DT_NEEDED` for each library, `DT_SONAME` when `soname` is given, and one
/// `DT_RUNPATH` holding `runpath` joined by `:`. `.rodata` holds `rodata`,
/// padded to 1024 bytes so the file passes the binary tier's size floor.
pub fn elf_with_dynamic(e_type: u16, soname: Option<&str>, needed: &[&str], runpath: &[&str], rodata: &[u8]) -> Vec<u8> {
    elf_with_dynamic_impl(e_type, soname, needed, runpath, rodata, &[])
}

/// Spec 1688: an ELF64 program (`ET_EXEC`) whose `.dynamic` needs `needed`,
/// as [`elf_with_dynamic`] builds it, and whose `.dynsym` also holds
/// `undefined` as `SHN_UNDEF` imports at the global version: a program that
/// calls those functions from a library it links dynamically.
pub fn elf_program_importing(needed: &[&str], undefined: &[&str]) -> Vec<u8> {
    elf_with_dynamic_impl(2, None, needed, &[], &[], undefined)
}

fn elf_with_dynamic_impl(
    e_type: u16,
    soname: Option<&str>,
    needed: &[&str],
    runpath: &[&str],
    rodata: &[u8],
    undefined: &[&str],
) -> Vec<u8> {
    const SHT_DYNAMIC: u32 = 6;
    const SHT_GNU_VERNEED: u32 = 0x6fff_fffe;
    const SHT_GNU_VERSYM: u32 = 0x6fff_ffff;

    let mut dynstr = vec![0u8];
    let mut s = |v: &str| {
        let off = dynstr.len() as u32;
        dynstr.extend_from_slice(v.as_bytes());
        dynstr.push(0);
        off
    };
    let libs: Vec<u32> = needed.iter().map(|n| s(n)).collect();
    let syms: Vec<u32> = (0..needed.len()).map(|i| s(&format!("waybill_fixture_import_{i}"))).collect();
    let extra: Vec<u32> = undefined.iter().map(|n| s(n)).collect();
    let version = s("WAYBILL_FIXTURE_1");
    let soname_off = soname.map(&mut s);
    let runpath_off = (!runpath.is_empty()).then(|| s(&runpath.join(":")));

    // .dynsym: the null symbol, then one undefined global function per
    // library, then the named imports.
    let mut dynsym = vec![0u8; 24];
    for &name in syms.iter().chain(&extra) {
        dynsym.extend_from_slice(&name.to_le_bytes());
        dynsym.push(0x12); // STB_GLOBAL << 4 | STT_FUNC
        dynsym.push(0);
        dynsym.extend_from_slice(&0u16.to_le_bytes()); // SHN_UNDEF
        dynsym.extend_from_slice(&0u64.to_le_bytes());
        dynsym.extend_from_slice(&0u64.to_le_bytes());
    }
    // .gnu.version: one index per .dynsym entry; library i is version i + 2.
    let mut versym = 0u16.to_le_bytes().to_vec();
    for i in 0..needed.len() {
        versym.extend_from_slice(&((i + 2) as u16).to_le_bytes());
    }
    for _ in &extra {
        versym.extend_from_slice(&1u16.to_le_bytes()); // VER_NDX_GLOBAL
    }
    // .gnu.version_r: one Verneed with one Vernaux per library.
    let mut verneed = Vec::new();
    for (i, &file) in libs.iter().enumerate() {
        let last = i + 1 == libs.len();
        verneed.extend_from_slice(&1u16.to_le_bytes()); // vn_version
        verneed.extend_from_slice(&1u16.to_le_bytes()); // vn_cnt
        verneed.extend_from_slice(&file.to_le_bytes()); // vn_file
        verneed.extend_from_slice(&16u32.to_le_bytes()); // vn_aux
        verneed.extend_from_slice(&(if last { 0u32 } else { 32 }).to_le_bytes()); // vn_next
        verneed.extend_from_slice(&0u32.to_le_bytes()); // vna_hash
        verneed.extend_from_slice(&0u16.to_le_bytes()); // vna_flags
        verneed.extend_from_slice(&((i + 2) as u16).to_le_bytes()); // vna_other
        verneed.extend_from_slice(&version.to_le_bytes()); // vna_name
        verneed.extend_from_slice(&0u32.to_le_bytes()); // vna_next
    }
    // .dynamic
    let mut dynamic = Vec::new();
    let mut d = |tag: u64, val: u64| {
        dynamic.extend_from_slice(&tag.to_le_bytes());
        dynamic.extend_from_slice(&val.to_le_bytes());
    };
    for &lib in &libs {
        d(1, u64::from(lib)); // DT_NEEDED
    }
    if let Some(off) = soname_off {
        d(14, u64::from(off)); // DT_SONAME
    }
    if let Some(off) = runpath_off {
        d(29, u64::from(off)); // DT_RUNPATH
    }
    d(0, 0); // DT_NULL

    let mut shstrtab = vec![0u8];
    let mut name = |n: &str| {
        let off = shstrtab.len() as u32;
        shstrtab.extend_from_slice(n.as_bytes());
        shstrtab.push(0);
        off
    };
    let names = [".rodata", ".dynsym", ".dynstr", ".gnu.version", ".gnu.version_r", ".dynamic", ".shstrtab"].map(&mut name);

    let align8 = |v: usize| (v + 7) & !7;
    let mut off = 64usize;
    let mut place = |len: usize| {
        let at = off;
        off = align8(at + len);
        at
    };
    let rodata_len = rodata.len().max(1024);
    let offs = [
        place(rodata_len),
        place(dynsym.len()),
        place(dynstr.len()),
        place(versym.len()),
        place(verneed.len()),
        place(dynamic.len()),
        place(shstrtab.len()),
    ];
    let shoff = off;

    let mut f = Vec::new();
    f.extend_from_slice(b"\x7fELF");
    f.extend_from_slice(&[2, 1, 1, 0]);
    f.extend_from_slice(&[0u8; 8]);
    f.extend_from_slice(&e_type.to_le_bytes());
    f.extend_from_slice(&62u16.to_le_bytes()); // x86_64
    f.extend_from_slice(&1u32.to_le_bytes());
    f.extend_from_slice(&0u64.to_le_bytes());
    f.extend_from_slice(&0u64.to_le_bytes());
    f.extend_from_slice(&(shoff as u64).to_le_bytes());
    f.extend_from_slice(&0u32.to_le_bytes());
    f.extend_from_slice(&64u16.to_le_bytes());
    f.extend_from_slice(&0u16.to_le_bytes());
    f.extend_from_slice(&0u16.to_le_bytes());
    f.extend_from_slice(&64u16.to_le_bytes());
    f.extend_from_slice(&8u16.to_le_bytes()); // e_shnum
    f.extend_from_slice(&7u16.to_le_bytes()); // e_shstrndx
    let contents: [&[u8]; 7] = [rodata, &dynsym, &dynstr, &versym, &verneed, &dynamic, &shstrtab];
    for (at, bytes) in offs.iter().zip(contents) {
        f.resize(*at, 0);
        f.extend_from_slice(bytes);
    }
    f.resize(shoff, 0);
    #[allow(clippy::too_many_arguments)]
    let mut sh = |name: u32, ty: u32, flags: u64, off: usize, size: usize, link: u32, info: u32, entsize: u64| {
        f.extend_from_slice(&name.to_le_bytes());
        f.extend_from_slice(&ty.to_le_bytes());
        f.extend_from_slice(&flags.to_le_bytes());
        f.extend_from_slice(&0u64.to_le_bytes());
        f.extend_from_slice(&(off as u64).to_le_bytes());
        f.extend_from_slice(&(size as u64).to_le_bytes());
        f.extend_from_slice(&link.to_le_bytes());
        f.extend_from_slice(&info.to_le_bytes());
        f.extend_from_slice(&8u64.to_le_bytes());
        f.extend_from_slice(&entsize.to_le_bytes());
    };
    sh(0, 0, 0, 0, 0, 0, 0, 0);
    sh(names[0], 1, 2, offs[0], rodata_len, 0, 0, 0); // .rodata
    sh(names[1], 11, 2, offs[1], dynsym.len(), 3, 1, 24); // .dynsym → .dynstr
    sh(names[2], 3, 2, offs[2], dynstr.len(), 0, 0, 0); // .dynstr
    sh(names[3], SHT_GNU_VERSYM, 2, offs[3], versym.len(), 2, 0, 2); // → .dynsym
    sh(names[4], SHT_GNU_VERNEED, 2, offs[4], verneed.len(), 3, libs.len() as u32, 0); // → .dynstr
    sh(names[5], SHT_DYNAMIC, 3, offs[5], dynamic.len(), 3, 0, 16); // → .dynstr
    sh(names[6], 3, 0, offs[6], shstrtab.len(), 0, 0, 0); // .shstrtab
    f
}

/// Spec 1685 (research R10): a bundled library's shape. An ELF64 shared
/// library (`ET_DYN`) with `DT_SONAME` `soname`; a `.dynsym` holding
/// `defined` as global functions in `.rodata`, each bound to the private
/// symbol version `private_version` through `.gnu.version` and
/// `.gnu.version_d` (the way projects rename a bundled copy's versions),
/// and `undefined` as `SHN_UNDEF` imports at the global version. `.rodata`
/// is padded to 1024 bytes so the file passes the binary tier's size floor.
pub fn elf_bundled_lib(soname: &str, defined: &[&str], undefined: &[&str], private_version: &str) -> Vec<u8> {
    const SHT_DYNAMIC: u32 = 6;
    const SHT_GNU_VERDEF: u32 = 0x6fff_fffd;
    const SHT_GNU_VERSYM: u32 = 0x6fff_ffff;
    fn elf_hash(name: &str) -> u32 {
        let mut h: u32 = 0;
        for b in name.bytes() {
            h = (h << 4).wrapping_add(u32::from(b));
            let g = h & 0xf000_0000;
            if g != 0 {
                h ^= g >> 24;
            }
            h &= !g;
        }
        h
    }

    let mut dynstr = vec![0u8];
    let mut s = |v: &str| {
        let off = dynstr.len() as u32;
        dynstr.extend_from_slice(v.as_bytes());
        dynstr.push(0);
        off
    };
    let soname_off = s(soname);
    let version_off = s(private_version);
    let mut dynsym = vec![0u8; 24];
    let mut versym = 0u16.to_le_bytes().to_vec();
    for (names, shndx, ver) in [(defined, 1u16, 2u16), (undefined, 0u16, 1u16)] {
        for n in names {
            let st_name = s(n);
            dynsym.extend_from_slice(&st_name.to_le_bytes());
            dynsym.push(0x12); // STB_GLOBAL << 4 | STT_FUNC
            dynsym.push(0);
            dynsym.extend_from_slice(&shndx.to_le_bytes());
            dynsym.extend_from_slice(&0u64.to_le_bytes());
            dynsym.extend_from_slice(&0u64.to_le_bytes());
            versym.extend_from_slice(&ver.to_le_bytes());
        }
    }
    // .gnu.version_d: the base definition (the soname, VER_FLG_BASE, index 1)
    // and the private version (index 2), each with one Verdaux.
    let mut verdef = Vec::new();
    for (i, (flags, name, text)) in [(1u16, soname_off, soname), (0u16, version_off, private_version)].iter().enumerate() {
        verdef.extend_from_slice(&1u16.to_le_bytes()); // vd_version
        verdef.extend_from_slice(&flags.to_le_bytes()); // vd_flags
        verdef.extend_from_slice(&((i + 1) as u16).to_le_bytes()); // vd_ndx
        verdef.extend_from_slice(&1u16.to_le_bytes()); // vd_cnt
        verdef.extend_from_slice(&elf_hash(text).to_le_bytes()); // vd_hash
        verdef.extend_from_slice(&20u32.to_le_bytes()); // vd_aux
        verdef.extend_from_slice(&(if i == 0 { 28u32 } else { 0 }).to_le_bytes()); // vd_next
        verdef.extend_from_slice(&name.to_le_bytes()); // vda_name
        verdef.extend_from_slice(&0u32.to_le_bytes()); // vda_next
    }
    let mut dynamic = Vec::new();
    for (tag, val) in [(14u64, u64::from(soname_off)), (0x6fff_fffc, 0), (0x6fff_fffd, 2), (0, 0)] {
        // DT_SONAME, DT_VERDEF (address unused here), DT_VERDEFNUM, DT_NULL
        dynamic.extend_from_slice(&tag.to_le_bytes());
        dynamic.extend_from_slice(&val.to_le_bytes());
    }

    let mut shstrtab = vec![0u8];
    let mut name = |n: &str| {
        let off = shstrtab.len() as u32;
        shstrtab.extend_from_slice(n.as_bytes());
        shstrtab.push(0);
        off
    };
    let names = [".rodata", ".dynsym", ".dynstr", ".gnu.version", ".gnu.version_d", ".dynamic", ".shstrtab"].map(&mut name);
    let align8 = |v: usize| (v + 7) & !7;
    let mut off = 64usize;
    let mut place = |len: usize| {
        let at = off;
        off = align8(at + len);
        at
    };
    let rodata = [0u8; 1024];
    let offs = [
        place(rodata.len()),
        place(dynsym.len()),
        place(dynstr.len()),
        place(versym.len()),
        place(verdef.len()),
        place(dynamic.len()),
        place(shstrtab.len()),
    ];
    let shoff = off;
    let mut f = Vec::new();
    f.extend_from_slice(b"\x7fELF");
    f.extend_from_slice(&[2, 1, 1, 0]);
    f.extend_from_slice(&[0u8; 8]);
    f.extend_from_slice(&3u16.to_le_bytes()); // ET_DYN
    f.extend_from_slice(&62u16.to_le_bytes()); // x86_64
    f.extend_from_slice(&1u32.to_le_bytes());
    f.extend_from_slice(&0u64.to_le_bytes());
    f.extend_from_slice(&0u64.to_le_bytes());
    f.extend_from_slice(&(shoff as u64).to_le_bytes());
    f.extend_from_slice(&0u32.to_le_bytes());
    f.extend_from_slice(&64u16.to_le_bytes());
    f.extend_from_slice(&0u16.to_le_bytes());
    f.extend_from_slice(&0u16.to_le_bytes());
    f.extend_from_slice(&64u16.to_le_bytes());
    f.extend_from_slice(&8u16.to_le_bytes()); // e_shnum
    f.extend_from_slice(&7u16.to_le_bytes()); // e_shstrndx
    let contents: [&[u8]; 7] = [&rodata, &dynsym, &dynstr, &versym, &verdef, &dynamic, &shstrtab];
    for (at, bytes) in offs.iter().zip(contents) {
        f.resize(*at, 0);
        f.extend_from_slice(bytes);
    }
    f.resize(shoff, 0);
    #[allow(clippy::too_many_arguments)]
    let mut sh = |name: u32, ty: u32, flags: u64, off: usize, size: usize, link: u32, info: u32, entsize: u64| {
        f.extend_from_slice(&name.to_le_bytes());
        f.extend_from_slice(&ty.to_le_bytes());
        f.extend_from_slice(&flags.to_le_bytes());
        f.extend_from_slice(&0u64.to_le_bytes());
        f.extend_from_slice(&(off as u64).to_le_bytes());
        f.extend_from_slice(&(size as u64).to_le_bytes());
        f.extend_from_slice(&link.to_le_bytes());
        f.extend_from_slice(&info.to_le_bytes());
        f.extend_from_slice(&8u64.to_le_bytes());
        f.extend_from_slice(&entsize.to_le_bytes());
    };
    sh(0, 0, 0, 0, 0, 0, 0, 0);
    sh(names[0], 1, 2, offs[0], rodata.len(), 0, 0, 0); // .rodata
    sh(names[1], 11, 2, offs[1], dynsym.len(), 3, 1, 24); // .dynsym → .dynstr
    sh(names[2], 3, 2, offs[2], dynstr.len(), 0, 0, 0); // .dynstr
    sh(names[3], SHT_GNU_VERSYM, 2, offs[3], versym.len(), 2, 0, 2); // → .dynsym
    sh(names[4], SHT_GNU_VERDEF, 2, offs[4], verdef.len(), 3, 2, 0); // → .dynstr, 2 definitions
    sh(names[5], SHT_DYNAMIC, 3, offs[5], dynamic.len(), 3, 0, 16); // → .dynstr
    sh(names[6], 3, 0, offs[6], shstrtab.len(), 0, 0, 0); // .shstrtab
    f
}

/// Spec 1647: an ELF64 file of type `e_type` (2 = `ET_EXEC`, 3 = `ET_DYN`)
/// whose `.rodata` holds `rodata` and whose static symbol table (`.symtab`
/// with `.strtab`) lists `defined` as global functions in `.rodata` and
/// `undefined` as `SHN_UNDEF` entries. No `.dynsym`: the shape of an
/// unstripped static program.
pub fn elf_with_symtab(e_type: u16, rodata: &[u8], defined: &[&str], undefined: &[&str]) -> Vec<u8> {
    elf_with_tables(e_type, rodata, None, (defined, undefined))
}

/// Spec 1965: like [`elf_with_symtab`], but `local` are local functions
/// (`STB_LOCAL`), the binding of a C `static` function: defined, and never
/// a library's API.
pub fn elf_with_local_symtab(e_type: u16, rodata: &[u8], local: &[&str]) -> Vec<u8> {
    elf_with_tables_info(e_type, rodata, None, (local, &[]), 0x02)
}

/// Spec 1647: like [`elf_with_symtab`], plus a `.dynsym` (with `.dynstr`)
/// when `dynsym` is `Some((defined, undefined))`.
pub fn elf_with_tables(
    e_type: u16,
    rodata: &[u8],
    dynsym: Option<(&[&str], &[&str])>,
    symtab: (&[&str], &[&str]),
) -> Vec<u8> {
    elf_with_tables_info(e_type, rodata, dynsym, symtab, 0x12)
}

/// [`elf_with_tables`], with `.symtab`'s entries given `st_info`
/// (`0x12`, `STB_GLOBAL << 4 | STT_FUNC`; `0x02`, local).
fn elf_with_tables_info(
    e_type: u16,
    rodata: &[u8],
    dynsym: Option<(&[&str], &[&str])>,
    symtab: (&[&str], &[&str]),
    symtab_info: u8,
) -> Vec<u8> {
    // One symbol table and its string table, the null symbol first.
    fn table(defined: &[&str], undefined: &[&str], info: u8) -> (Vec<u8>, Vec<u8>) {
        let mut strs = vec![0u8];
        let mut syms = vec![0u8; 24];
        for (names, shndx) in [(defined, 1u16), (undefined, 0u16)] {
            for n in names {
                let st_name = strs.len() as u32;
                strs.extend_from_slice(n.as_bytes());
                strs.push(0);
                syms.extend_from_slice(&st_name.to_le_bytes());
                syms.push(info);
                syms.push(0);
                syms.extend_from_slice(&shndx.to_le_bytes());
                syms.extend_from_slice(&0u64.to_le_bytes());
                syms.extend_from_slice(&0u64.to_le_bytes());
            }
        }
        (syms, strs)
    }

    let mut shstrtab = vec![0u8];
    let mut name = |n: &str| {
        let off = shstrtab.len() as u32;
        shstrtab.extend_from_slice(n.as_bytes());
        shstrtab.push(0);
        off
    };
    let n_rodata = name(".rodata");
    let n_dyn = dynsym.map(|_| (name(".dynsym"), name(".dynstr")));
    let (n_symtab, n_strtab, n_shstr) = (name(".symtab"), name(".strtab"), name(".shstrtab"));

    let dyn_tables = dynsym.map(|(d, u)| table(d, u, 0x12));
    let (symtab_bytes, strtab_bytes) = table(symtab.0, symtab.1, symtab_info);
    // sh_info: the first non-local entry's index.
    let first_global = if symtab_info >> 4 == 0 { (symtab.0.len() + symtab.1.len() + 1) as u32 } else { 1 };

    let align8 = |v: usize| (v + 7) & !7;
    let rodata_off = 64usize;
    let mut off = align8(rodata_off + rodata.len().max(1024));
    let dyn_offs = dyn_tables.as_ref().map(|(s, t)| {
        let so = off;
        let to = so + s.len();
        off = align8(to + t.len());
        (so, to)
    });
    let symtab_off = off;
    let strtab_off = symtab_off + symtab_bytes.len();
    let shstr_off = strtab_off + strtab_bytes.len();
    let shoff = align8(shstr_off + shstrtab.len());
    // null, .rodata, [.dynsym, .dynstr], .symtab, .strtab, .shstrtab
    let shnum: u16 = if dyn_tables.is_some() { 7 } else { 5 };

    let mut f = Vec::new();
    f.extend_from_slice(b"\x7fELF");
    f.extend_from_slice(&[2, 1, 1, 0]);
    f.extend_from_slice(&[0u8; 8]);
    f.extend_from_slice(&e_type.to_le_bytes());
    f.extend_from_slice(&62u16.to_le_bytes()); // x86_64
    f.extend_from_slice(&1u32.to_le_bytes());
    f.extend_from_slice(&0u64.to_le_bytes());
    f.extend_from_slice(&0u64.to_le_bytes());
    f.extend_from_slice(&(shoff as u64).to_le_bytes());
    f.extend_from_slice(&0u32.to_le_bytes());
    f.extend_from_slice(&64u16.to_le_bytes());
    f.extend_from_slice(&0u16.to_le_bytes());
    f.extend_from_slice(&0u16.to_le_bytes());
    f.extend_from_slice(&64u16.to_le_bytes());
    f.extend_from_slice(&shnum.to_le_bytes());
    f.extend_from_slice(&(shnum - 1).to_le_bytes()); // e_shstrndx: last
    f.extend_from_slice(rodata);
    if let (Some((s, t)), Some((so, _))) = (&dyn_tables, dyn_offs) {
        f.resize(so, 0);
        f.extend_from_slice(s);
        f.extend_from_slice(t);
    }
    f.resize(symtab_off, 0);
    f.extend_from_slice(&symtab_bytes);
    f.extend_from_slice(&strtab_bytes);
    f.extend_from_slice(&shstrtab);
    f.resize(shoff, 0);
    #[allow(clippy::too_many_arguments)]
    let mut sh = |name: u32, ty: u32, flags: u64, off: usize, size: usize, link: u32, info: u32, entsize: u64| {
        f.extend_from_slice(&name.to_le_bytes());
        f.extend_from_slice(&ty.to_le_bytes());
        f.extend_from_slice(&flags.to_le_bytes());
        f.extend_from_slice(&0u64.to_le_bytes());
        f.extend_from_slice(&(off as u64).to_le_bytes());
        f.extend_from_slice(&(size as u64).to_le_bytes());
        f.extend_from_slice(&link.to_le_bytes());
        f.extend_from_slice(&info.to_le_bytes());
        f.extend_from_slice(&8u64.to_le_bytes());
        f.extend_from_slice(&entsize.to_le_bytes());
    };
    sh(0, 0, 0, 0, 0, 0, 0, 0);
    sh(n_rodata, 1, 2, rodata_off, rodata.len(), 0, 0, 0); // PROGBITS, SHF_ALLOC
    let symtab_idx: u32 = if let (Some((nd, ns)), Some((s, t)), Some((so, to))) = (n_dyn, &dyn_tables, dyn_offs) {
        sh(nd, 11, 2, so, s.len(), 3, 1, 24); // SHT_DYNSYM, link .dynstr (3)
        sh(ns, 3, 2, to, t.len(), 0, 0, 0);
        4
    } else {
        2
    };
    // SHT_SYMTAB, link .strtab (the next section), sh_info the first
    // non-local entry (1 when every entry after the null symbol is global).
    sh(n_symtab, 2, 0, symtab_off, symtab_bytes.len(), symtab_idx + 1, first_global, 24);
    sh(n_strtab, 3, 0, strtab_off, strtab_bytes.len(), 0, 0, 0);
    sh(n_shstr, 3, 0, shstr_off, shstrtab.len(), 0, 0, 0);
    f
}

/// A 64-bit little-endian Mach-O dylib (`MH_DYLIB`) that loads each of
/// `loads` and whose `__TEXT,__cstring` section holds `cstring`.
///
/// Each `LC_LOAD_DYLIB` gets one undefined symbol bound to its library
/// ordinal, because the `object` crate reports a Mach-O import through a
/// symbol, not through the load command alone (the shape of the `macho`
/// builder in `binary_test_inputs.rs`). `cstring` is where the binary scan
/// reads embedded version strings on Mach-O. Spec 1536 uses this rather than
/// an ELF: an ELF import names its library only through symbol versioning.
pub fn macho_dylib(loads: &[&str], cstring: &[u8]) -> Vec<u8> {
    macho_dylib_impl(loads, cstring, &[], &[])
}

/// Spec 1644: a [`macho_dylib`] with no loads whose symbol table also holds
/// `defined` as external symbols in `__cstring` (`N_SECT | N_EXT`) and
/// `undefined` as `N_UNDF | N_EXT`. Names are given without Mach-O's
/// leading `_`, which is added here.
pub fn macho_dylib_with_symbols(cstring: &[u8], defined: &[&str], undefined: &[&str]) -> Vec<u8> {
    macho_dylib_impl(&[], cstring, defined, undefined)
}

fn macho_dylib_impl(loads: &[&str], cstring: &[u8], defined: &[&str], undefined: &[&str]) -> Vec<u8> {
    let le = |v: u32| v.to_le_bytes();
    let mut cmds: Vec<u8> = Vec::new();
    let mut ncmds = 0u32;

    // Data laid out after the header and commands, at fixed offsets.
    const CSTRING_OFF: u32 = 2048;
    const SYM_OFF: u32 = 3072;

    // LC_SEGMENT_64 __TEXT with one section, __cstring.
    let mut seg = Vec::new();
    seg.extend_from_slice(&le(0x19));
    seg.extend_from_slice(&le(72 + 80));
    let name16 = |s: &str, v: &mut Vec<u8>| {
        let mut n = [0u8; 16];
        n[..s.len()].copy_from_slice(s.as_bytes());
        v.extend_from_slice(&n);
    };
    name16("__TEXT", &mut seg);
    let total = 4096u64;
    for v in [0u64, total, 0, total] {
        seg.extend_from_slice(&v.to_le_bytes()); // vmaddr, vmsize, fileoff, filesize
    }
    for v in [5u32, 5, 1, 0] {
        seg.extend_from_slice(&le(v)); // maxprot, initprot, nsects, flags
    }
    name16("__cstring", &mut seg);
    name16("__TEXT", &mut seg);
    seg.extend_from_slice(&u64::from(CSTRING_OFF).to_le_bytes()); // addr
    seg.extend_from_slice(&(cstring.len() as u64).to_le_bytes()); // size
    for v in [CSTRING_OFF, 0, 0, 0, 0x2, 0, 0, 0] {
        seg.extend_from_slice(&le(v)); // offset, align, reloff, nreloc, S_CSTRING_LITERALS, reserved1-3
    }
    cmds.extend_from_slice(&seg);
    ncmds += 1;

    for dylib in loads {
        let mut name = dylib.as_bytes().to_vec();
        name.push(0);
        let size = (24 + name.len() as u32 + 7) & !7;
        for v in [0x0c, size, 24, 2, 0x1_0000, 0x1_0000] {
            cmds.extend_from_slice(&le(v));
        }
        let start = cmds.len();
        cmds.extend_from_slice(&name);
        cmds.resize(start + size as usize - 24, 0);
        ncmds += 1;
    }

    // Defined externals first (spec 1644), then one undefined symbol per
    // load, bound to its ordinal, then any further undefined symbols. With
    // no `defined` or `undefined` this is `macho_dylib`'s table as before.
    let mut strtab = vec![0u8];
    let mut nlist = Vec::new();
    for n in defined {
        let strx = strtab.len() as u32;
        strtab.extend_from_slice(format!("_{n}\0").as_bytes());
        nlist.extend_from_slice(&le(strx));
        nlist.push(0x0f); // N_SECT | N_EXT
        nlist.push(1); // __cstring
        nlist.extend_from_slice(&0u16.to_le_bytes());
        nlist.extend_from_slice(&u64::from(CSTRING_OFF).to_le_bytes());
    }
    for (i, _) in loads.iter().enumerate() {
        let strx = strtab.len() as u32;
        strtab.extend_from_slice(format!("_waybill_fixture_sym{i}\0").as_bytes());
        nlist.extend_from_slice(&le(strx));
        nlist.push(0x01); // N_UNDF | N_EXT
        nlist.push(0);
        nlist.extend_from_slice(&(((i as u16) + 1) << 8).to_le_bytes());
        nlist.extend_from_slice(&0u64.to_le_bytes());
    }
    for n in undefined {
        let strx = strtab.len() as u32;
        strtab.extend_from_slice(format!("_{n}\0").as_bytes());
        nlist.extend_from_slice(&le(strx));
        nlist.push(0x01); // N_UNDF | N_EXT
        nlist.push(0);
        nlist.extend_from_slice(&0u16.to_le_bytes());
        nlist.extend_from_slice(&0u64.to_le_bytes());
    }
    let nsyms = (defined.len() + loads.len() + undefined.len()) as u32;
    let stroff = SYM_OFF + nlist.len() as u32;
    for v in [0x2, 24, SYM_OFF, nsyms, stroff, strtab.len() as u32] {
        cmds.extend_from_slice(&le(v));
    }
    ncmds += 1;
    let mut dysymtab = [0u32; 20];
    dysymtab[0] = 0x0b;
    dysymtab[1] = 80;
    dysymtab[4] = 0; // iextdefsym
    dysymtab[5] = defined.len() as u32; // nextdefsym
    dysymtab[6] = defined.len() as u32; // iundefsym
    dysymtab[7] = (loads.len() + undefined.len()) as u32; // nundefsym
    for v in dysymtab {
        cmds.extend_from_slice(&le(v));
    }
    ncmds += 1;

    let mut b = Vec::new();
    // mach_header_64: MH_MAGIC_64, x86_64, MH_DYLIB, MH_NOUNDEFS | MH_DYLDLINK | MH_TWOLEVEL.
    for v in [0xfeed_facf, 0x0100_0007, 3, 6, ncmds, cmds.len() as u32, 0x85, 0] {
        b.extend_from_slice(&le(v));
    }
    b.extend_from_slice(&cmds);
    assert!(b.len() <= CSTRING_OFF as usize && cstring.len() <= (SYM_OFF - CSTRING_OFF) as usize);
    b.resize(CSTRING_OFF as usize, 0);
    b.extend_from_slice(cstring);
    b.resize(SYM_OFF as usize, 0);
    b.extend_from_slice(&nlist);
    b.extend_from_slice(&strtab);
    b.resize(total as usize, 0);
    b
}

/// The size floor the binary tier applies before reading magic
/// (`elf::MIN_BINARY_SIZE_BYTES`). Spec 1682 fixtures pad past it, or the
/// size gate would drop them and a test would pass without reaching a
/// parser.
pub const BINARY_SIZE_FLOOR: usize = 1024;

fn pad_to_floor(mut v: Vec<u8>) -> Vec<u8> {
    if v.len() < BINARY_SIZE_FLOOR + 64 {
        v.resize(BINARY_SIZE_FLOOR + 64, 0);
    }
    v
}

/// Spec 1682: a little-endian ELF64 whose header carries `e_type`,
/// `e_machine`, `e_flags`, `EI_OSABI` and `EI_ABIVERSION`, with the given
/// sections and a `.shstrtab`. A section named `.note*` is `SHT_NOTE`, every
/// other one `SHT_PROGBITS`.
pub fn elf_with_sections(e_type: u16, e_machine: u16, e_flags: u32, os_abi: u8, abi_version: u8, sections: &[(&str, &[u8])]) -> Vec<u8> {
    let mut shstrtab = vec![0u8];
    let mut names = Vec::new();
    for (n, _) in sections.iter().map(|(n, b)| (*n, *b)).chain([(".shstrtab", &[][..])]) {
        names.push(shstrtab.len() as u32);
        shstrtab.extend_from_slice(n.as_bytes());
        shstrtab.push(0);
    }
    let align8 = |v: usize| (v + 7) & !7;
    let mut offs = Vec::new();
    let mut off = 64usize;
    for (_, b) in sections {
        offs.push(off);
        off = align8(off + b.len());
    }
    offs.push(off);
    off = align8(off + shstrtab.len());
    let shoff = off;
    let shnum = sections.len() + 2;

    let mut f = Vec::new();
    f.extend_from_slice(b"\x7fELF");
    f.extend_from_slice(&[2, 1, 1, os_abi, abi_version, 0, 0, 0, 0, 0, 0, 0]);
    f.extend_from_slice(&e_type.to_le_bytes());
    f.extend_from_slice(&e_machine.to_le_bytes());
    f.extend_from_slice(&1u32.to_le_bytes());
    f.extend_from_slice(&0u64.to_le_bytes());
    f.extend_from_slice(&0u64.to_le_bytes());
    f.extend_from_slice(&(shoff as u64).to_le_bytes());
    f.extend_from_slice(&e_flags.to_le_bytes());
    f.extend_from_slice(&64u16.to_le_bytes());
    f.extend_from_slice(&0u16.to_le_bytes());
    f.extend_from_slice(&0u16.to_le_bytes());
    f.extend_from_slice(&64u16.to_le_bytes());
    f.extend_from_slice(&(shnum as u16).to_le_bytes());
    f.extend_from_slice(&((shnum - 1) as u16).to_le_bytes());
    for ((_, b), at) in sections.iter().zip(&offs) {
        f.resize(*at, 0);
        f.extend_from_slice(b);
    }
    f.resize(offs[sections.len()], 0);
    f.extend_from_slice(&shstrtab);
    f.resize(shoff, 0);
    f.extend_from_slice(&[0u8; 64]); // the null section
    let mut sh = |name: u32, ty: u32, off: usize, size: usize| {
        f.extend_from_slice(&name.to_le_bytes());
        f.extend_from_slice(&ty.to_le_bytes());
        f.extend_from_slice(&0u64.to_le_bytes());
        f.extend_from_slice(&0u64.to_le_bytes());
        f.extend_from_slice(&(off as u64).to_le_bytes());
        f.extend_from_slice(&(size as u64).to_le_bytes());
        f.extend_from_slice(&0u32.to_le_bytes());
        f.extend_from_slice(&0u32.to_le_bytes());
        f.extend_from_slice(&1u64.to_le_bytes());
        f.extend_from_slice(&0u64.to_le_bytes());
    };
    for (i, (n, b)) in sections.iter().enumerate() {
        sh(names[i], if n.starts_with(".note") { 7 } else { 1 }, offs[i], b.len());
    }
    sh(names[sections.len()], 3, offs[sections.len()], shstrtab.len());
    f
}

/// Spec 1682: an AMDGPU code object (`ET_DYN`, `EM_AMDGPU`, HSA OS ABI).
pub fn amdgpu_code_object(e_flags: u32, abi_version: u8) -> Vec<u8> {
    elf_with_sections(3, 224, e_flags, 64, abi_version, &[(".text", &[0u8; BINARY_SIZE_FLOOR])])
}

/// Spec 1682: an AMDGPU code object whose `NT_AMDGPU_METADATA` note names
/// `target_id` (as `amdgcn-amd-amdhsa--<target_id>`), with `e_flags` beside
/// it, so a test can make the two disagree.
pub fn amdgpu_code_object_with_note(e_flags: u32, target_id: &str) -> Vec<u8> {
    let full = format!("amdgcn-amd-amdhsa--{target_id}");
    let mut meta = vec![0x81, 0xad];
    meta.extend(b"amdhsa.target");
    meta.push(0xd9);
    meta.push(full.len() as u8);
    meta.extend(full.as_bytes());
    let mut note = Vec::new();
    note.extend(7u32.to_le_bytes());
    note.extend((meta.len() as u32).to_le_bytes());
    note.extend(32u32.to_le_bytes());
    note.extend(b"AMDGPU\0\0");
    note.extend(&meta);
    note.resize(note.len().div_ceil(4) * 4, 0);
    elf_with_sections(3, 224, e_flags, 64, 2, &[(".note", &note), (".text", &[0u8; BINARY_SIZE_FLOOR])])
}

/// Spec 1682: an x86_64 shared library carrying `payload` in `.hip_fatbin`.
pub fn host_with_hip_fatbin(payload: &[u8]) -> Vec<u8> {
    elf_with_sections(3, 62, 0, 0, 0, &[(".rodata", &[0u8; BINARY_SIZE_FLOOR]), (".hip_fatbin", payload)])
}

/// Spec 1682: an uncompressed clang offload bundle with `entries`, padded.
pub fn offload_bundle(entries: &[&str]) -> Vec<u8> {
    pad_to_floor(offload_bundle_unpadded(entries))
}

/// [`offload_bundle`] without the padding, for embedding in a section.
pub fn offload_bundle_unpadded(entries: &[&str]) -> Vec<u8> {
    let mut v = b"__CLANG_OFFLOAD_BUNDLE__".to_vec();
    v.extend((entries.len() as u64).to_le_bytes());
    for e in entries {
        v.extend(0u64.to_le_bytes());
        v.extend(0u64.to_le_bytes());
        v.extend((e.len() as u64).to_le_bytes());
        v.extend(e.as_bytes());
    }
    v
}

/// Spec 1682: a version-3 compressed bundle header, padded.
pub fn ccob_header(method: u16, size: u64, uncompressed: u64) -> Vec<u8> {
    let mut v = b"CCOB".to_vec();
    v.extend(3u16.to_le_bytes());
    v.extend(method.to_le_bytes());
    v.extend(size.to_le_bytes());
    v.extend(uncompressed.to_le_bytes());
    v.extend(0u64.to_le_bytes());
    pad_to_floor(v)
}

/// Spec 1684: a valid zstd frame built by hand (RFC 8878), with `Raw`
/// blocks. With only `content_size`, a single-segment header carrying it;
/// otherwise a window descriptor (`window_log`, default 17) and the content
/// size if given. The same layout as `device_code::tests::zstd_frame`, which
/// integration tests cannot reach.
pub fn zstd_frame(data: &[u8], content_size: Option<u64>, window_log: Option<u8>) -> Vec<u8> {
    let mut v = vec![0x28, 0xb5, 0x2f, 0xfd];
    match (content_size, window_log) {
        (Some(n), None) => {
            v.push(0b1110_0000);
            v.extend(n.to_le_bytes());
        }
        (cs, w) => {
            v.push(if cs.is_some() { 0b1100_0000 } else { 0 });
            v.push((w.unwrap_or(17) - 10) << 3);
            if let Some(n) = cs {
                v.extend(n.to_le_bytes());
            }
        }
    }
    let chunks: Vec<&[u8]> = if data.is_empty() { vec![&[][..]] } else { data.chunks(128 * 1024).collect() };
    for (i, chunk) in chunks.iter().enumerate() {
        let last = u32::from(i + 1 == chunks.len());
        v.extend(&(last | ((chunk.len() as u32) << 3)).to_le_bytes()[..3]);
        v.extend(*chunk);
    }
    v
}

/// Spec 1684: a version-3 `CCOB` around `payload`, declaring `uncompressed`
/// and `method`; its total size is exact. Unpadded, for sections.
pub fn ccob_around(payload: &[u8], uncompressed: u64, method: u16) -> Vec<u8> {
    let mut v = b"CCOB".to_vec();
    v.extend(3u16.to_le_bytes());
    v.extend(method.to_le_bytes());
    v.extend((32 + payload.len() as u64).to_le_bytes());
    v.extend(uncompressed.to_le_bytes());
    v.extend(0u64.to_le_bytes());
    v.extend(payload);
    v
}

/// Spec 1684: a `CCOB` whose payload is a correct zstd frame of an
/// uncompressed bundle of `entries`. Unpadded.
pub fn ccob_zstd_unpadded(entries: &[&str]) -> Vec<u8> {
    let plain = offload_bundle_unpadded(entries);
    ccob_around(&zstd_frame(&plain, Some(plain.len() as u64), None), plain.len() as u64, 1)
}

/// [`ccob_zstd_unpadded`], padded past the binary tier's size floor.
pub fn ccob_zstd(entries: &[&str]) -> Vec<u8> {
    pad_to_floor(ccob_zstd_unpadded(entries))
}

/// Spec 1682: minimal LLVM bitcode whose module carries `triple` as an
/// unabbreviated `MODULE_CODE_TRIPLE` record, padded.
pub fn llvm_bitcode(triple: &str) -> Vec<u8> {
    #[derive(Default)]
    struct Bits {
        bytes: Vec<u8>,
        bit: usize,
    }
    impl Bits {
        fn fixed(&mut self, v: u64, width: u32) {
            for i in 0..width {
                if self.bit / 8 == self.bytes.len() {
                    self.bytes.push(0);
                }
                if v >> i & 1 == 1 {
                    let last = self.bytes.len() - 1;
                    self.bytes[last] |= 1 << (self.bit % 8);
                }
                self.bit += 1;
            }
        }
        fn vbr(&mut self, mut v: u64, width: u32) {
            let high = 1u64 << (width - 1);
            while v >= high {
                self.fixed((v & (high - 1)) | high, width);
                v >>= width - 1;
            }
            self.fixed(v, width);
        }
        fn align32(&mut self) {
            while !self.bit.is_multiple_of(32) {
                self.fixed(0, 1);
            }
        }
    }
    let mut b = Bits::default();
    for byte in b"BC\xC0\xDE" {
        b.fixed(u64::from(*byte), 8);
    }
    // ENTER_SUBBLOCK MODULE (8), abbreviation width 3.
    b.fixed(1, 2);
    b.vbr(8, 8);
    b.vbr(3, 4);
    b.align32();
    let len_at = b.bytes.len();
    b.fixed(0, 32);
    // UNABBREV_RECORD MODULE_CODE_TRIPLE (2).
    b.fixed(3, 3);
    b.vbr(2, 6);
    b.vbr(triple.len() as u64, 6);
    for c in triple.bytes() {
        b.vbr(u64::from(c), 6);
    }
    b.fixed(0, 3);
    b.align32();
    let words = ((b.bytes.len() - len_at - 4) / 4) as u32;
    b.bytes[len_at..len_at + 4].copy_from_slice(&words.to_le_bytes());
    pad_to_floor(b.bytes)
}

/// Spec 1688: a minimal PE32+ DLL (x86-64) whose export directory lists
/// `exports`, sorted, each bound to its own function RVA outside the
/// directory (so none reads as a forwarder). One `.rdata` section holds the
/// directory, its three tables and the name strings.
pub fn pe_dll_with_exports(exports: &[&str]) -> Vec<u8> {
    let mut names: Vec<&str> = exports.to_vec();
    names.sort_unstable();
    let n = names.len() as u32;
    const SECTION_RVA: u32 = 0x1000;
    const RAW_OFF: u32 = 0x200;

    // .rdata: IMAGE_EXPORT_DIRECTORY (40 bytes), the address table, the
    // name pointer table, the ordinal table, the DLL name, then the names.
    let eat = 40u32;
    let npt = eat + 4 * n;
    let ord = npt + 4 * n;
    let dll_name = ord + 2 * n;
    let mut strings = b"waybill-fixture.dll\0".to_vec();
    let mut name_rvas = Vec::new();
    for name in &names {
        name_rvas.push(SECTION_RVA + dll_name + strings.len() as u32);
        strings.extend_from_slice(name.as_bytes());
        strings.push(0);
    }
    let dir_size = dll_name + strings.len() as u32;
    let mut data = Vec::new();
    for v in [0u32, 0] {
        data.extend_from_slice(&v.to_le_bytes()); // Characteristics, TimeDateStamp
    }
    data.extend_from_slice(&[0u8; 4]); // Major/MinorVersion
    for v in [SECTION_RVA + dll_name, 1, n, n, SECTION_RVA + eat, SECTION_RVA + npt, SECTION_RVA + ord] {
        data.extend_from_slice(&v.to_le_bytes());
    }
    for i in 0..n {
        data.extend_from_slice(&(0x3000 + 16 * i).to_le_bytes()); // function RVAs, outside the directory
    }
    for rva in &name_rvas {
        data.extend_from_slice(&rva.to_le_bytes());
    }
    for i in 0..n {
        data.extend_from_slice(&(i as u16).to_le_bytes());
    }
    data.extend_from_slice(&strings);
    let raw_size = (data.len() as u32 + 0x1FF) & !0x1FF;

    let mut img = vec![0u8; 0x40];
    img[0..2].copy_from_slice(b"MZ");
    img[0x3C..0x40].copy_from_slice(&0x40u32.to_le_bytes());
    img.extend_from_slice(b"PE\0\0");
    // IMAGE_FILE_HEADER
    img.extend_from_slice(&0x8664u16.to_le_bytes()); // AMD64
    img.extend_from_slice(&1u16.to_le_bytes()); // NumberOfSections
    img.extend_from_slice(&[0u8; 12]); // TimeDateStamp, PointerToSymbolTable, NumberOfSymbols
    img.extend_from_slice(&240u16.to_le_bytes()); // SizeOfOptionalHeader
    img.extend_from_slice(&0x2022u16.to_le_bytes()); // EXECUTABLE_IMAGE | LARGE_ADDRESS_AWARE | DLL
    // IMAGE_OPTIONAL_HEADER64
    img.extend_from_slice(&0x20Bu16.to_le_bytes()); // PE32+
    img.extend_from_slice(&[0u8; 2]); // linker version
    img.extend_from_slice(&[0u8; 20]); // SizeOfCode .. BaseOfCode
    img.extend_from_slice(&0x1_8000_0000u64.to_le_bytes()); // ImageBase
    img.extend_from_slice(&0x1000u32.to_le_bytes()); // SectionAlignment
    img.extend_from_slice(&0x200u32.to_le_bytes()); // FileAlignment
    img.extend_from_slice(&[0u8; 8]); // OS and image versions
    img.extend_from_slice(&6u16.to_le_bytes()); // MajorSubsystemVersion
    img.extend_from_slice(&0u16.to_le_bytes());
    img.extend_from_slice(&0u32.to_le_bytes()); // Win32VersionValue
    img.extend_from_slice(&0x4000u32.to_le_bytes()); // SizeOfImage
    img.extend_from_slice(&RAW_OFF.to_le_bytes()); // SizeOfHeaders
    img.extend_from_slice(&0u32.to_le_bytes()); // CheckSum
    img.extend_from_slice(&2u16.to_le_bytes()); // IMAGE_SUBSYSTEM_WINDOWS_GUI
    img.extend_from_slice(&0u16.to_le_bytes()); // DllCharacteristics
    img.extend_from_slice(&[0u8; 32]); // stack and heap reserve/commit
    img.extend_from_slice(&0u32.to_le_bytes()); // LoaderFlags
    img.extend_from_slice(&16u32.to_le_bytes()); // NumberOfRvaAndSizes
    img.extend_from_slice(&SECTION_RVA.to_le_bytes()); // [0] export table
    img.extend_from_slice(&dir_size.to_le_bytes());
    img.extend_from_slice(&[0u8; 15 * 8]);
    // IMAGE_SECTION_HEADER .rdata
    img.extend_from_slice(b".rdata\0\0");
    img.extend_from_slice(&(data.len() as u32).to_le_bytes()); // VirtualSize
    img.extend_from_slice(&SECTION_RVA.to_le_bytes()); // VirtualAddress
    img.extend_from_slice(&raw_size.to_le_bytes()); // SizeOfRawData
    img.extend_from_slice(&RAW_OFF.to_le_bytes()); // PointerToRawData
    img.extend_from_slice(&[0u8; 12]); // relocations, line numbers
    img.extend_from_slice(&0x4000_0040u32.to_le_bytes()); // INITIALIZED_DATA | MEM_READ
    img.resize(RAW_OFF as usize, 0);
    img.extend_from_slice(&data);
    img.resize((RAW_OFF + raw_size) as usize, 0);
    img
}
