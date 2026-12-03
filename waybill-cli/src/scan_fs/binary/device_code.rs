//! GPU device code (spec 1682, #1533): AMDGPU code objects, LLVM bitcode
//! with a GPU triple, and clang offload bundles.
//!
//! Every reader here is a pure function over bytes. A reader never looks at
//! a file name, and never fails a scan: anything it cannot read gives `None`,
//! and the caller keeps today's treatment (FR-008).

use serde_json::{json, Map, Value};

/// ELF `e_machine` for AMD GPUs.
pub(crate) const EM_AMDGPU: u16 = 224;
/// ELF `EI_OSABI` of the AMD HSA runtime; feature bits are defined only there.
const ELFOSABI_AMDGPU_HSA: u8 = 64;

const BUNDLE_MAGIC: &[u8; 24] = b"__CLANG_OFFLOAD_BUNDLE__";
const CCOB_MAGIC: &[u8; 4] = b"CCOB";
const BITCODE_MAGIC: &[u8; 4] = b"BC\xC0\xDE";
const BITCODE_WRAPPER_MAGIC: &[u8; 4] = b"\xDE\xC0\x17\x0B";
/// A bundle claiming more entries than this is rejected (FR-008).
const MAX_BUNDLE_ENTRIES: u64 = 4096;

/// Annotation key of row C250: a component that is device code.
pub(crate) const DEVICE_CODE_KEY: &str = "waybill:device-code";
/// Annotation key of row C251: a host binary that embeds device code.
pub(crate) const EMBEDDED_DEVICE_CODE_KEY: &str = "waybill:embedded-device-code";
/// The host-binary section that holds HIP device code.
pub(crate) const HIP_FATBIN_SECTION: &str = ".hip_fatbin";

/// `EF_AMDGPU_MACH` (`e_flags & 0xff`) to processor name.
///
/// Source: the `amdgcn` rows of `AMDGPU_MACH_LIST` in LLVM's
/// `llvm/include/llvm/BinaryFormat/ELF.h` at commit `44c81b66d0fd`
/// (2026-12-01), generated from that file rather than typed. Plus two rows
/// LLVM removed in `8615f9aaffd4` (2025-02-19, "Replace gfx940 and gfx941
/// with gfx942"): `0x40 gfx940` (added in `2e2e64df4a4f`) and `0x4b gfx941`
/// (`1fc70210a6a5`). Machine values are never reused, and code objects built
/// before the removal still carry them: the ROCm SDK fixture ships both
/// (spec 1682 research R3).
const AMDGPU_MACH: &[(u8, &str)] = &[
    (0x20, "gfx600"),
    (0x21, "gfx601"),
    (0x22, "gfx700"),
    (0x23, "gfx701"),
    (0x24, "gfx702"),
    (0x25, "gfx703"),
    (0x26, "gfx704"),
    (0x28, "gfx801"),
    (0x29, "gfx802"),
    (0x2a, "gfx803"),
    (0x2b, "gfx810"),
    (0x2c, "gfx900"),
    (0x2d, "gfx902"),
    (0x2e, "gfx904"),
    (0x2f, "gfx906"),
    (0x30, "gfx908"),
    (0x31, "gfx909"),
    (0x32, "gfx90c"),
    (0x33, "gfx1010"),
    (0x34, "gfx1011"),
    (0x35, "gfx1012"),
    (0x36, "gfx1030"),
    (0x37, "gfx1031"),
    (0x38, "gfx1032"),
    (0x39, "gfx1033"),
    (0x3a, "gfx602"),
    (0x3b, "gfx705"),
    (0x3c, "gfx805"),
    (0x3d, "gfx1035"),
    (0x3e, "gfx1034"),
    (0x3f, "gfx90a"),
    (0x40, "gfx940"),
    (0x41, "gfx1100"),
    (0x42, "gfx1013"),
    (0x43, "gfx1150"),
    (0x44, "gfx1103"),
    (0x45, "gfx1036"),
    (0x46, "gfx1101"),
    (0x47, "gfx1102"),
    (0x48, "gfx1200"),
    (0x49, "gfx1250"),
    (0x4a, "gfx1151"),
    (0x4b, "gfx941"),
    (0x4c, "gfx942"),
    (0x4e, "gfx1201"),
    (0x4f, "gfx950"),
    (0x50, "gfx1310"),
    (0x51, "gfx9-generic"),
    (0x52, "gfx10-1-generic"),
    (0x53, "gfx10-3-generic"),
    (0x54, "gfx11-generic"),
    (0x55, "gfx1152"),
    (0x57, "gfx1154"),
    (0x58, "gfx1153"),
    (0x59, "gfx12-generic"),
    (0x5a, "gfx1251"),
    (0x5b, "gfx12-5-generic"),
    (0x5c, "gfx1172"),
    (0x5d, "gfx1170"),
    (0x5e, "gfx1171"),
    (0x5f, "gfx9-4-generic"),
    (0x62, "gfx11-7-generic"),
    (0x63, "gfx13-generic"),
    (0xeb, "gfx1250-strict"),
];

/// What a file, or an embedded section, holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DeviceCodeKind {
    CodeObject,
    LlvmBitcode,
    OffloadBundle,
}

impl DeviceCodeKind {
    fn as_str(self) -> &'static str {
        match self {
            Self::CodeObject => "code-object",
            Self::LlvmBitcode => "llvm-bitcode",
            Self::OffloadBundle => "offload-bundle",
        }
    }
}

/// `llvm::compression::Format`, in its declaration order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CompressionMethod {
    Zlib,
    Zstd,
    Unknown(u16),
}

impl CompressionMethod {
    fn from_raw(raw: u16) -> Self {
        match raw {
            0 => Self::Zlib,
            1 => Self::Zstd,
            n => Self::Unknown(n),
        }
    }

    fn as_string(self) -> String {
        match self {
            Self::Zlib => "zlib".to_string(),
            Self::Zstd => "zstd".to_string(),
            Self::Unknown(n) => format!("unknown-{n}"),
        }
    }
}

/// A compressed offload bundle's header (clang `RawCompressedBundleHeader`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CompressedHeader {
    pub version: u16,
    pub method: CompressionMethod,
    /// `FileSize`; version 1 has none.
    pub size: Option<u64>,
    pub uncompressed_size: u64,
}

/// What one file, or one embedded section, says about its device code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DeviceCode {
    pub kind: DeviceCodeKind,
    /// Sorted and deduplicated.
    pub targets: Vec<String>,
    pub triple: Option<String>,
    /// Bundle entry IDs in file order, the host entry included.
    pub entries: Vec<String>,
    pub compressed: Option<CompressedHeader>,
}

impl DeviceCode {
    fn new(kind: DeviceCodeKind) -> Self {
        Self { kind, targets: Vec::new(), triple: None, entries: Vec::new(), compressed: None }
    }

    /// The fields C250 and C251 share, with the contract's rules.
    fn fields(&self) -> Map<String, Value> {
        let mut m = Map::new();
        m.insert("kind".into(), json!(self.kind.as_str()));
        if !self.targets.is_empty() {
            m.insert("targets".into(), json!(self.targets));
        }
        if let Some(t) = &self.triple {
            m.insert("triple".into(), json!(t));
        }
        if !self.entries.is_empty() {
            m.insert("entries".into(), json!(self.entries));
        }
        if let Some(c) = &self.compressed {
            let mut h = Map::new();
            h.insert("method".into(), json!(c.method.as_string()));
            if let Some(size) = c.size {
                h.insert("size".into(), json!(size));
            }
            h.insert("uncompressed-size".into(), json!(c.uncompressed_size));
            h.insert("version".into(), json!(c.version));
            m.insert("compressed".into(), Value::Object(h));
            m.insert("entries-read".into(), json!(false));
        }
        m
    }

    /// Row C250's value.
    pub(crate) fn to_wire(&self) -> Value {
        Value::Object(self.fields())
    }
}

/// Row C251's value: device code in a host binary's `section`.
pub(crate) fn embedded_wire(section: &str, size: u64, code: &DeviceCode) -> Value {
    let mut m = code.fields();
    // C251 describes the section, not a component of a kind.
    m.remove("kind");
    m.insert("section".into(), json!(section));
    m.insert("size".into(), json!(size));
    Value::Object(m)
}

/// The target ID an AMDGPU code object's ELF header names (research R3).
///
/// The processor comes from `EF_AMDGPU_MACH`; an unknown value is written as
/// `unknown-mach-0x<hex>`, never guessed. For the HSA OS ABI, the XNACK and
/// SRAMECC feature bits add `:sramecc±` / `:xnack±` (in LLVM's target-ID
/// order) only when a feature is explicitly on or off.
pub(crate) fn code_object_target(e_flags: u32, os_abi: u8, abi_version: u8) -> String {
    let mach = (e_flags & 0xff) as u8;
    let mut id = match AMDGPU_MACH.binary_search_by_key(&mach, |&(v, _)| v) {
        Ok(i) => AMDGPU_MACH[i].1.to_string(),
        Err(_) => format!("unknown-mach-0x{mach:02x}"),
    };
    if os_abi != ELFOSABI_AMDGPU_HSA {
        return id;
    }
    let (sramecc, xnack) = match abi_version {
        // Code object V2 had no `EF_AMDGPU_MACH` field; its feature bit
        // overlaps the processor byte, so nothing is read from it.
        0 => (None, None),
        // V3: one bit each, meaning on; "off" cannot be expressed.
        1 => ((e_flags & 0x200 != 0).then_some(true), (e_flags & 0x100 != 0).then_some(true)),
        // V4 and later: unsupported / any / off / on.
        _ => (
            match e_flags & 0xc00 {
                0x800 => Some(false),
                0xc00 => Some(true),
                _ => None,
            },
            match e_flags & 0x300 {
                0x200 => Some(false),
                0x300 => Some(true),
                _ => None,
            },
        ),
    };
    for (name, value) in [("sramecc", sramecc), ("xnack", xnack)] {
        if let Some(on) = value {
            id.push(':');
            id.push_str(name);
            id.push(if on { '+' } else { '-' });
        }
    }
    id
}

/// Where a code object's target came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TargetSource {
    /// The `amdhsa.target` string of the `NT_AMDGPU_METADATA` note.
    Note,
    /// `EF_AMDGPU_MACH` looked up in [`AMDGPU_MACH`], because no note named it.
    Flags,
}

/// The target ID an `NT_AMDGPU_METADATA` note names, if any.
///
/// `notes` is the content of an ELF `SHT_NOTE` section. Each note is
/// `namesz`, `descsz`, `type` (little-endian `u32`), the name and the
/// descriptor, each padded to 4 bytes. The AMDGPU metadata note (name
/// `AMDGPU`, type 32) holds a msgpack map whose `amdhsa.target` value is
/// `amdgcn-amd-amdhsa--<target ID>`, the target ID with its feature
/// suffixes (`gfx90a:sramecc+:xnack-`), as LLVM writes it.
pub(crate) fn note_target(notes: &[u8]) -> Option<String> {
    const NT_AMDGPU_METADATA: u32 = 32;
    let pad4 = |n: usize| n.checked_add(3).map(|v| v & !3);
    let mut at = 0usize;
    while at.checked_add(12)? <= notes.len() {
        let namesz = usize::try_from(u32_at(notes, at)?).ok()?;
        let descsz = usize::try_from(u32_at(notes, at + 4)?).ok()?;
        let kind = u32_at(notes, at + 8)?;
        let name_at = at + 12;
        let desc_at = name_at.checked_add(pad4(namesz)?)?;
        let next = desc_at.checked_add(pad4(descsz)?)?;
        let name = notes.get(name_at..name_at.checked_add(namesz)?)?;
        if kind == NT_AMDGPU_METADATA && name.strip_suffix(b"\0").unwrap_or(name) == b"AMDGPU" {
            let desc = notes.get(desc_at..desc_at.checked_add(descsz)?)?;
            let full = msgpack::map_str(desc, b"amdhsa.target")?;
            let (_, id) = full.split_once("--")?;
            return (!id.is_empty()).then(|| id.to_string());
        }
        at = next;
    }
    None
}

/// Just enough msgpack to find one string value in a top-level map.
///
/// Format: <https://github.com/msgpack/msgpack/blob/master/spec.md>. Every
/// other value is skipped by its encoded length; nesting is bounded.
mod msgpack {
    const MAX_DEPTH: u32 = 32;

    struct Cursor<'a> {
        b: &'a [u8],
        at: usize,
    }

    impl Cursor<'_> {
        fn byte(&mut self) -> Option<u8> {
            let v = *self.b.get(self.at)?;
            self.at += 1;
            Some(v)
        }
        fn uint(&mut self, n: usize) -> Option<usize> {
            let bytes = self.b.get(self.at..self.at.checked_add(n)?)?;
            self.at += n;
            Some(bytes.iter().fold(0usize, |v, &x| (v << 8) | usize::from(x)))
        }
        fn take(&mut self, n: usize) -> Option<&[u8]> {
            let s = self.b.get(self.at..self.at.checked_add(n)?)?;
            self.at += n;
            Some(s)
        }

        /// A string's bytes, or `None` when the next value is not a string.
        fn str(&mut self) -> Option<&[u8]> {
            let len = match self.byte()? {
                t @ 0xa0..=0xbf => usize::from(t & 0x1f),
                0xd9 => self.uint(1)?,
                0xda => self.uint(2)?,
                0xdb => self.uint(4)?,
                _ => return None,
            };
            self.take(len)
        }

        /// Skips one value of any type.
        fn skip(&mut self, depth: u32) -> Option<()> {
            if depth > MAX_DEPTH {
                return None;
            }
            let (items, bytes) = match self.byte()? {
                0x00..=0x7f | 0xe0..=0xff | 0xc0 | 0xc2 | 0xc3 => (0, 0),
                t @ 0x80..=0x8f => (2 * usize::from(t & 0x0f), 0),
                t @ 0x90..=0x9f => (usize::from(t & 0x0f), 0),
                t @ 0xa0..=0xbf => (0, usize::from(t & 0x1f)),
                0xc4 | 0xd9 => (0, self.uint(1)?),
                0xc5 | 0xda => (0, self.uint(2)?),
                0xc6 | 0xdb => (0, self.uint(4)?),
                0xc7 => (0, self.uint(1)?.checked_add(1)?),
                0xc8 => (0, self.uint(2)?.checked_add(1)?),
                0xc9 => (0, self.uint(4)?.checked_add(1)?),
                0xca => (0, 4),
                0xcb => (0, 8),
                0xcc | 0xd0 => (0, 1),
                0xcd | 0xd1 => (0, 2),
                0xce | 0xd2 => (0, 4),
                0xcf | 0xd3 => (0, 8),
                0xd4 => (0, 2),
                0xd5 => (0, 3),
                0xd6 => (0, 5),
                0xd7 => (0, 9),
                0xd8 => (0, 17),
                0xdc => (self.uint(2)?, 0),
                0xdd => (self.uint(4)?, 0),
                0xde => (2 * self.uint(2)?, 0),
                0xdf => (2usize.checked_mul(self.uint(4)?)?, 0),
                0xc1 => return None,
            };
            self.take(bytes)?;
            if items > self.b.len() {
                return None;
            }
            for _ in 0..items {
                self.skip(depth + 1)?;
            }
            Some(())
        }
    }

    /// The string value of `key` in the top-level map of `b`.
    pub(super) fn map_str(b: &[u8], key: &[u8]) -> Option<String> {
        let mut c = Cursor { b, at: 0 };
        let n = match c.byte()? {
            t @ 0x80..=0x8f => usize::from(t & 0x0f),
            0xde => c.uint(2)?,
            0xdf => c.uint(4)?,
            _ => return None,
        };
        for _ in 0..n {
            let start = c.at;
            match c.str() {
                Some(k) if k == key => return std::str::from_utf8(c.str()?).ok().map(str::to_string),
                Some(_) => {}
                // A key that is not a string: skip it whole.
                None => {
                    c.at = start;
                    c.skip(0)?;
                }
            }
            c.skip(0)?;
        }
        None
    }
}

/// The device code an ELF file *is*: `Some` for an AMDGPU code object.
///
/// Reads `e_machine`, `e_flags`, `EI_OSABI` and `EI_ABIVERSION` from the
/// raw header, in the file's own class and byte order. `note` is the target
/// ID from the file's `NT_AMDGPU_METADATA` note ([`note_target`]); when
/// present it is used as written, and the flags are the fallback.
pub(crate) fn elf_device_code(bytes: &[u8], note: Option<String>) -> Option<(DeviceCode, TargetSource)> {
    let (machine, flags) = elf_machine_flags(bytes)?;
    if machine != EM_AMDGPU {
        return None;
    }
    Some(match note {
        Some(id) => {
            let mut d = DeviceCode::new(DeviceCodeKind::CodeObject);
            d.targets.push(id);
            (d, TargetSource::Note)
        }
        None => (code_object(flags, bytes[7], bytes[8]), TargetSource::Flags),
    })
}

/// Whether an ELF header names an AMD GPU, so its notes are worth reading.
pub(crate) fn is_amdgpu_elf(bytes: &[u8]) -> bool {
    elf_machine_flags(bytes).is_some_and(|(m, _)| m == EM_AMDGPU)
}

/// `e_machine` and `e_flags`, in the file's own class and byte order.
fn elf_machine_flags(bytes: &[u8]) -> Option<(u16, u32)> {
    if !bytes.starts_with(b"\x7fELF") || bytes.len() < 9 {
        return None;
    }
    let (class, data) = (*bytes.get(4)?, *bytes.get(5)?);
    let u16_be = |at: usize| Some(u16::from_be_bytes(bytes.get(at..at + 2)?.try_into().ok()?));
    let u32_be = |at: usize| Some(u32::from_be_bytes(bytes.get(at..at + 4)?.try_into().ok()?));
    let flags_at = match class {
        1 => 36,
        2 => 48,
        _ => return None,
    };
    match data {
        1 => Some((u16_at(bytes, 18)?, u32_at(bytes, flags_at)?)),
        2 => Some((u16_be(18)?, u32_be(flags_at)?)),
        _ => None,
    }
}

/// The device code in an AMDGPU code object's header.
pub(crate) fn code_object(e_flags: u32, os_abi: u8, abi_version: u8) -> DeviceCode {
    let mut d = DeviceCode::new(DeviceCodeKind::CodeObject);
    d.targets.push(code_object_target(e_flags, os_abi, abi_version));
    d
}

fn u16_at(b: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(at..at.checked_add(2)?)?.try_into().ok()?))
}

fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at.checked_add(4)?)?.try_into().ok()?))
}

fn u64_at(b: &[u8], at: usize) -> Option<u64> {
    Some(u64::from_le_bytes(b.get(at..at.checked_add(8)?)?.try_into().ok()?))
}

/// Whether `bytes` start with a magic one of this module's readers takes.
pub(crate) fn has_device_magic(bytes: &[u8]) -> bool {
    bytes.starts_with(BUNDLE_MAGIC)
        || bytes.starts_with(CCOB_MAGIC)
        || bytes.starts_with(BITCODE_MAGIC)
        || bytes.starts_with(BITCODE_WRAPPER_MAGIC)
}

/// A clang offload bundle, uncompressed or `CCOB` (research R5).
pub(crate) fn bundle(bytes: &[u8]) -> Option<DeviceCode> {
    if bytes.starts_with(CCOB_MAGIC) {
        return compressed_bundle(bytes);
    }
    if !bytes.starts_with(BUNDLE_MAGIC) {
        return None;
    }
    let count = u64_at(bytes, 24)?;
    if count > MAX_BUNDLE_ENTRIES {
        return None;
    }
    let mut at = 32usize;
    let mut d = DeviceCode::new(DeviceCodeKind::OffloadBundle);
    for _ in 0..count {
        let len = usize::try_from(u64_at(bytes, at.checked_add(16)?)?).ok()?;
        at = at.checked_add(24)?;
        let raw = bytes.get(at..at.checked_add(len)?)?;
        at += len;
        let id = std::str::from_utf8(raw).ok()?.to_string();
        if !id.starts_with("host-") {
            if let Some((_, target)) = id.split_once("--") {
                if !target.is_empty() {
                    d.targets.push(target.to_string());
                }
            }
        }
        d.entries.push(id);
    }
    d.targets.sort();
    d.targets.dedup();
    Some(d)
}

fn compressed_bundle(bytes: &[u8]) -> Option<DeviceCode> {
    let version = u16_at(bytes, 4)?;
    let method = CompressionMethod::from_raw(u16_at(bytes, 6)?);
    let (size, uncompressed_size) = match version {
        1 => (None, u64::from(u32_at(bytes, 8)?)),
        2 => (Some(u64::from(u32_at(bytes, 8)?)), u64::from(u32_at(bytes, 12)?)),
        3 => (Some(u64_at(bytes, 8)?), u64_at(bytes, 16)?),
        _ => return None,
    };
    // The header ends with a 64-bit hash; a header cut short is not read.
    let header_len = match version {
        1 => 20,
        2 => 24,
        _ => 32,
    };
    if bytes.len() < header_len {
        return None;
    }
    let mut d = DeviceCode::new(DeviceCodeKind::OffloadBundle);
    d.compressed = Some(CompressedHeader { version, method, size, uncompressed_size });
    Some(d)
}

/// Why a bitcode file is not recorded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BitcodeSkip {
    /// The module's triple names a host architecture.
    HostTriple,
    /// The bitstream could not be read, or holds no triple.
    Unreadable,
}

/// Architectures whose code runs on a GPU (research R4).
const GPU_ARCHES: &[&str] = &["amdgcn", "r600", "nvptx", "nvptx64", "spirv64"];

/// LLVM bitcode whose module triple names a GPU architecture (research R4).
pub(crate) fn bitcode(bytes: &[u8]) -> Result<DeviceCode, BitcodeSkip> {
    let triple = bitstream::module_triple(bytes).ok_or(BitcodeSkip::Unreadable)?;
    let arch = triple.split('-').next().unwrap_or_default();
    if !GPU_ARCHES.contains(&arch) {
        return Err(BitcodeSkip::HostTriple);
    }
    let mut d = DeviceCode::new(DeviceCodeKind::LlvmBitcode);
    d.triple = Some(triple);
    Ok(d)
}

/// Just enough of the LLVM bitstream format to read a module's triple.
///
/// Format: <https://llvm.org/docs/BitCodeFormat.html>. Bits are read
/// least-significant first. Every read is bounds-checked, and any
/// inconsistency gives `None`.
mod bitstream {
    use super::{u32_at, BITCODE_MAGIC, BITCODE_WRAPPER_MAGIC};
    use std::collections::HashMap;

    const END_BLOCK: u64 = 0;
    const ENTER_SUBBLOCK: u64 = 1;
    const DEFINE_ABBREV: u64 = 2;
    const UNABBREV_RECORD: u64 = 3;
    const BLOCKINFO_BLOCK_ID: u64 = 0;
    const BLOCKINFO_CODE_SETBID: u64 = 1;
    const MODULE_BLOCK_ID: u64 = 8;
    const MODULE_CODE_TRIPLE: u64 = 2;
    /// Records and abbreviations read before giving up.
    const MAX_STEPS: usize = 100_000;
    /// The longest triple accepted.
    const MAX_TRIPLE: u64 = 256;

    #[derive(Clone, Debug)]
    enum Op {
        Literal(u64),
        Fixed(u32),
        Vbr(u32),
        Array,
        Char6,
        Blob,
    }

    type Abbrev = Vec<Op>;

    struct Reader<'a> {
        bytes: &'a [u8],
        bit: usize,
    }

    impl Reader<'_> {
        fn fixed(&mut self, width: u32) -> Option<u64> {
            if width > 64 {
                return None;
            }
            let mut v = 0u64;
            for i in 0..width {
                let byte = *self.bytes.get(self.bit / 8)?;
                if byte >> (self.bit % 8) & 1 == 1 {
                    v |= 1 << i;
                }
                self.bit += 1;
            }
            Some(v)
        }

        fn vbr(&mut self, width: u32) -> Option<u64> {
            if !(2..=32).contains(&width) {
                return None;
            }
            let high = 1u64 << (width - 1);
            let (mut v, mut shift) = (0u64, 0u32);
            loop {
                let chunk = self.fixed(width)?;
                if shift >= 64 {
                    return None;
                }
                v |= (chunk & (high - 1)) << shift;
                if chunk & high == 0 {
                    return Some(v);
                }
                shift += width - 1;
            }
        }

        fn align32(&mut self) {
            self.bit = self.bit.div_ceil(32) * 32;
        }

        fn skip_words(&mut self, words: u64) -> Option<()> {
            let bits = usize::try_from(words).ok()?.checked_mul(32)?;
            self.bit = self.bit.checked_add(bits)?;
            (self.bit <= self.bytes.len() * 8).then_some(())
        }
    }

    fn char6(v: u64) -> Option<u8> {
        Some(match v {
            0..=25 => b'a' + v as u8,
            26..=51 => b'A' + (v - 26) as u8,
            52..=61 => b'0' + (v - 52) as u8,
            62 => b'.',
            63 => b'_',
            _ => return None,
        })
    }

    fn define_abbrev(r: &mut Reader<'_>) -> Option<Abbrev> {
        let n = r.vbr(5)?;
        if n > 64 {
            return None;
        }
        let mut ops = Vec::new();
        for _ in 0..n {
            if r.fixed(1)? == 1 {
                ops.push(Op::Literal(r.vbr(8)?));
                continue;
            }
            ops.push(match r.fixed(3)? {
                1 => Op::Fixed(u32::try_from(r.vbr(5)?).ok()?),
                2 => Op::Vbr(u32::try_from(r.vbr(5)?).ok()?),
                3 => Op::Array,
                4 => Op::Char6,
                5 => Op::Blob,
                _ => return None,
            });
        }
        Some(ops)
    }

    fn scalar(r: &mut Reader<'_>, op: &Op) -> Option<u64> {
        match op {
            Op::Literal(v) => Some(*v),
            Op::Fixed(w) => r.fixed(*w),
            Op::Vbr(w) => r.vbr(*w),
            Op::Char6 => r.fixed(6).and_then(char6).map(u64::from),
            Op::Array | Op::Blob => None,
        }
    }

    /// An abbreviated record's operands, the record code first.
    fn abbreviated(r: &mut Reader<'_>, abbrev: &Abbrev) -> Option<Vec<u64>> {
        let mut out = Vec::new();
        let mut i = 0;
        while i < abbrev.len() {
            match &abbrev[i] {
                Op::Array => {
                    let elt = abbrev.get(i + 1)?;
                    let len = r.vbr(6)?;
                    if len > (r.bytes.len() * 8) as u64 {
                        return None;
                    }
                    for _ in 0..len {
                        out.push(scalar(r, elt)?);
                    }
                    // The element type is the array's last operand.
                    i += 2;
                    continue;
                }
                Op::Blob => {
                    let len = r.vbr(6)?;
                    r.align32();
                    let bits = usize::try_from(len).ok()?.checked_mul(8)?;
                    let start = r.bit / 8;
                    let bytes = r.bytes.get(start..start.checked_add(bits / 8)?)?;
                    out.extend(bytes.iter().map(|&b| u64::from(b)));
                    r.bit = r.bit.checked_add(bits)?;
                    r.align32();
                }
                op => out.push(scalar(r, op)?),
            }
            i += 1;
        }
        Some(out)
    }

    fn unabbreviated(r: &mut Reader<'_>) -> Option<Vec<u64>> {
        let code = r.vbr(6)?;
        let n = r.vbr(6)?;
        if n > (r.bytes.len() * 8) as u64 {
            return None;
        }
        let mut out = vec![code];
        for _ in 0..n {
            out.push(r.vbr(6)?);
        }
        Some(out)
    }

    /// Reads a `BLOCKINFO` block's abbreviations into `info`.
    fn blockinfo(r: &mut Reader<'_>, width: u32, info: &mut HashMap<u64, Vec<Abbrev>>, steps: &mut usize) -> Option<()> {
        let mut current: Option<u64> = None;
        loop {
            *steps += 1;
            if *steps > MAX_STEPS {
                return None;
            }
            match r.fixed(width)? {
                END_BLOCK => {
                    r.align32();
                    return Some(());
                }
                ENTER_SUBBLOCK => skip_block(r)?,
                DEFINE_ABBREV => {
                    let a = define_abbrev(r)?;
                    info.entry(current?).or_default().push(a);
                }
                UNABBREV_RECORD => {
                    let rec = unabbreviated(r)?;
                    if rec.first() == Some(&BLOCKINFO_CODE_SETBID) {
                        current = Some(*rec.get(1)?);
                    }
                }
                _ => return None,
            }
        }
    }

    /// Skips a sub-block whose `ENTER_SUBBLOCK` id was just read.
    fn skip_block(r: &mut Reader<'_>) -> Option<()> {
        r.vbr(8)?;
        r.vbr(4)?;
        r.align32();
        let words = r.fixed(32)?;
        r.skip_words(words)
    }

    /// The triple of the module block, which the reader is inside.
    fn module(r: &mut Reader<'_>, width: u32, info: &mut HashMap<u64, Vec<Abbrev>>, steps: &mut usize) -> Option<String> {
        let mut abbrevs: Vec<Abbrev> = info.get(&MODULE_BLOCK_ID).cloned().unwrap_or_default();
        loop {
            *steps += 1;
            if *steps > MAX_STEPS {
                return None;
            }
            let id = r.fixed(width)?;
            let rec = match id {
                END_BLOCK => return None,
                ENTER_SUBBLOCK => {
                    let block = r.vbr(8)?;
                    let inner = u32::try_from(r.vbr(4)?).ok()?;
                    r.align32();
                    let words = r.fixed(32)?;
                    if block == BLOCKINFO_BLOCK_ID {
                        blockinfo(r, inner, info, steps)?;
                    } else {
                        r.skip_words(words)?;
                    }
                    continue;
                }
                DEFINE_ABBREV => {
                    abbrevs.push(define_abbrev(r)?);
                    continue;
                }
                UNABBREV_RECORD => unabbreviated(r)?,
                n => {
                    let a = abbrevs.get(usize::try_from(n - 4).ok()?)?.clone();
                    abbreviated(r, &a)?
                }
            };
            if rec.first() == Some(&MODULE_CODE_TRIPLE) {
                let chars = rec.get(1..)?;
                if chars.is_empty() || chars.len() as u64 > MAX_TRIPLE {
                    return None;
                }
                let bytes: Option<Vec<u8>> = chars.iter().map(|&c| u8::try_from(c).ok()).collect();
                return String::from_utf8(bytes?).ok();
            }
        }
    }

    /// The module's `MODULE_CODE_TRIPLE`, from raw or wrapped bitcode.
    pub(super) fn module_triple(bytes: &[u8]) -> Option<String> {
        let body = if bytes.starts_with(BITCODE_WRAPPER_MAGIC) {
            let offset = usize::try_from(u32_at(bytes, 8)?).ok()?;
            let size = usize::try_from(u32_at(bytes, 12)?).ok()?;
            bytes.get(offset..offset.checked_add(size)?)?
        } else {
            bytes
        };
        if !body.starts_with(BITCODE_MAGIC) {
            return None;
        }
        let mut r = Reader { bytes: body, bit: 32 };
        let mut info: HashMap<u64, Vec<Abbrev>> = HashMap::new();
        let mut steps = 0usize;
        // Top level: abbreviation width 2, only blocks.
        while r.bit + 2 <= body.len() * 8 {
            steps += 1;
            if steps > MAX_STEPS {
                return None;
            }
            if r.fixed(2)? != ENTER_SUBBLOCK {
                return None;
            }
            let block = r.vbr(8)?;
            let width = u32::try_from(r.vbr(4)?).ok()?;
            r.align32();
            let words = r.fixed(32)?;
            match block {
                MODULE_BLOCK_ID => return module(&mut r, width, &mut info, &mut steps),
                BLOCKINFO_BLOCK_ID => blockinfo(&mut r, width, &mut info, &mut steps)?,
                _ => r.skip_words(words)?,
            }
        }
        None
    }
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
pub(crate) mod tests {
    use super::*;

    /// A little-endian bit writer for hand-assembled bitcode.
    #[derive(Default)]
    pub(crate) struct Bits {
        pub bytes: Vec<u8>,
        bit: usize,
    }

    impl Bits {
        pub fn fixed(&mut self, v: u64, width: u32) {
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
        pub fn vbr(&mut self, mut v: u64, width: u32) {
            let high = 1u64 << (width - 1);
            loop {
                if v < high {
                    self.fixed(v, width);
                    return;
                }
                self.fixed((v & (high - 1)) | high, width);
                v >>= width - 1;
            }
        }
        pub fn align32(&mut self) {
            while !self.bit.is_multiple_of(32) {
                self.fixed(0, 1);
            }
        }
        /// Enters a block; returns the byte index of its length word.
        pub fn enter(&mut self, outer_width: u32, id: u64, inner_width: u32) -> usize {
            self.fixed(1, outer_width);
            self.vbr(id, 8);
            self.vbr(u64::from(inner_width), 4);
            self.align32();
            let at = self.bytes.len();
            self.fixed(0, 32);
            at
        }
        /// Ends a block and back-fills its length word.
        pub fn end(&mut self, width: u32, len_at: usize) {
            self.fixed(0, width);
            self.align32();
            let words = ((self.bytes.len() - len_at - 4) / 4) as u32;
            self.bytes[len_at..len_at + 4].copy_from_slice(&words.to_le_bytes());
        }
    }

    /// Triple encodings the reader must handle.
    #[derive(Clone, Copy)]
    pub(crate) enum TripleForm {
        Unabbreviated,
        ArrayOfFixed8,
        ArrayOfChar6,
    }

    /// Minimal bitcode: magic, an identification block, a module with a
    /// version record, a skipped sub-block, then the triple.
    pub(crate) fn bitcode_with_triple(triple: &str, form: TripleForm) -> Vec<u8> {
        let mut b = Bits::default();
        for byte in BITCODE_MAGIC {
            b.fixed(u64::from(*byte), 8);
        }
        // IDENTIFICATION_BLOCK (13), skipped by length.
        let id = b.enter(2, 13, 5);
        b.fixed(3, 5);
        b.vbr(1, 6);
        b.vbr(1, 6);
        b.vbr(7, 6);
        b.end(5, id);
        let m = b.enter(2, 8, 3);
        // MODULE_CODE_VERSION 2, unabbreviated.
        b.fixed(3, 3);
        b.vbr(1, 6);
        b.vbr(1, 6);
        b.vbr(2, 6);
        // A nested block (TYPE_BLOCK_NEW, 17) that must be skipped.
        let t = b.enter(3, 17, 4);
        b.fixed(3, 4);
        b.vbr(1, 6);
        b.vbr(1, 6);
        b.vbr(9, 6);
        b.end(4, t);
        match form {
            TripleForm::Unabbreviated => {
                b.fixed(3, 3);
                b.vbr(2, 6);
                b.vbr(triple.len() as u64, 6);
                for c in triple.bytes() {
                    b.vbr(u64::from(c), 6);
                }
            }
            TripleForm::ArrayOfFixed8 | TripleForm::ArrayOfChar6 => {
                // DEFINE_ABBREV: [literal 2, array, element].
                b.fixed(2, 3);
                b.vbr(3, 5);
                b.fixed(1, 1);
                b.vbr(2, 8);
                b.fixed(0, 1);
                b.fixed(3, 3);
                b.fixed(0, 1);
                match form {
                    TripleForm::ArrayOfFixed8 => {
                        b.fixed(1, 3);
                        b.vbr(8, 5);
                    }
                    _ => b.fixed(4, 3),
                }
                b.fixed(4, 3);
                b.vbr(triple.len() as u64, 6);
                for c in triple.bytes() {
                    match form {
                        TripleForm::ArrayOfFixed8 => b.fixed(u64::from(c), 8),
                        _ => {
                            let v = match c {
                                b'a'..=b'z' => c - b'a',
                                b'A'..=b'Z' => c - b'A' + 26,
                                b'0'..=b'9' => c - b'0' + 52,
                                b'.' => 62,
                                _ => 63,
                            };
                            b.fixed(u64::from(v), 6);
                        }
                    }
                }
            }
        }
        b.end(3, m);
        b.bytes
    }

    pub(crate) fn bundle_bytes(entries: &[&str]) -> Vec<u8> {
        let mut v = BUNDLE_MAGIC.to_vec();
        v.extend((entries.len() as u64).to_le_bytes());
        for e in entries {
            v.extend(0u64.to_le_bytes());
            v.extend(0u64.to_le_bytes());
            v.extend((e.len() as u64).to_le_bytes());
            v.extend(e.as_bytes());
        }
        v
    }

    pub(crate) fn ccob_bytes(version: u16, method: u16, size: u64, uncompressed: u64) -> Vec<u8> {
        let mut v = CCOB_MAGIC.to_vec();
        v.extend(version.to_le_bytes());
        v.extend(method.to_le_bytes());
        match version {
            1 => v.extend((uncompressed as u32).to_le_bytes()),
            2 => {
                v.extend((size as u32).to_le_bytes());
                v.extend((uncompressed as u32).to_le_bytes());
            }
            _ => {
                v.extend(size.to_le_bytes());
                v.extend(uncompressed.to_le_bytes());
            }
        }
        v.extend(0x1234_5678u64.to_le_bytes());
        v
    }

    /// Every (MACH, target) pair the ROCm SDK census observed (research R1).
    const CENSUS_PAIRS: &[(u8, &str)] = &[
        (0x22, "gfx700"), (0x23, "gfx701"), (0x24, "gfx702"), (0x28, "gfx801"),
        (0x29, "gfx802"), (0x2a, "gfx803"), (0x2b, "gfx810"), (0x2c, "gfx900"),
        (0x2d, "gfx902"), (0x2e, "gfx904"), (0x2f, "gfx906"), (0x30, "gfx908"),
        (0x32, "gfx90c"), (0x33, "gfx1010"), (0x34, "gfx1011"), (0x35, "gfx1012"),
        (0x36, "gfx1030"), (0x37, "gfx1031"), (0x38, "gfx1032"), (0x39, "gfx1033"),
        (0x3c, "gfx805"), (0x3d, "gfx1035"), (0x3e, "gfx1034"), (0x3f, "gfx90a"),
        (0x40, "gfx940"), (0x41, "gfx1100"), (0x43, "gfx1150"), (0x44, "gfx1103"),
        (0x45, "gfx1036"), (0x46, "gfx1101"), (0x47, "gfx1102"), (0x48, "gfx1200"),
        (0x4a, "gfx1151"), (0x4b, "gfx941"), (0x4c, "gfx942"), (0x4e, "gfx1201"),
        (0x4f, "gfx950"), (0x55, "gfx1152"), (0x58, "gfx1153"),
    ];

    #[test]
    fn the_table_is_sorted_and_unique() {
        assert!(AMDGPU_MACH.windows(2).all(|w| w[0].0 < w[1].0));
    }

    #[test]
    fn every_census_pair_maps_to_its_target() {
        assert_eq!(CENSUS_PAIRS.len(), 39);
        for &(mach, name) in CENSUS_PAIRS {
            assert_eq!(code_object_target(u32::from(mach), 64, 2), name, "0x{mach:02x}");
        }
    }

    #[test]
    fn an_unknown_mach_is_not_guessed() {
        assert_eq!(code_object_target(0x00, 64, 2), "unknown-mach-0x00");
        assert_eq!(code_object_target(0xfe, 64, 2), "unknown-mach-0xfe");
    }

    #[test]
    fn v4_features_are_suffixed_only_when_on_or_off() {
        let gfx90a = 0x3f;
        assert_eq!(code_object_target(gfx90a | 0x100 | 0x400, 64, 2), "gfx90a");
        assert_eq!(code_object_target(gfx90a, 64, 2), "gfx90a");
        assert_eq!(code_object_target(gfx90a | 0xc00 | 0x200, 64, 2), "gfx90a:sramecc+:xnack-");
        assert_eq!(code_object_target(gfx90a | 0x800 | 0x300, 64, 4), "gfx90a:sramecc-:xnack+");
    }

    #[test]
    fn v3_features_and_no_v2_features() {
        assert_eq!(code_object_target(0x2f | 0x300, 64, 1), "gfx906:sramecc+:xnack+");
        assert_eq!(code_object_target(0x2f | 0x100, 64, 1), "gfx906:xnack+");
        assert_eq!(code_object_target(0x2c | 0x300, 64, 0), "gfx900");
    }

    #[test]
    fn features_are_read_only_for_the_hsa_abi() {
        assert_eq!(code_object_target(0x3f | 0x300, 65, 2), "gfx90a");
    }

    #[test]
    fn an_uncompressed_bundle_lists_entries_and_device_targets() {
        let d = bundle(&bundle_bytes(&[
            "host-x86_64-unknown-linux-gnu-",
            "hipv4-amdgcn-amd-amdhsa--gfx942",
            "hipv4-amdgcn-amd-amdhsa--gfx90a",
            "hipv4-amdgcn-amd-amdhsa--gfx90a",
        ]))
        .unwrap();
        assert_eq!(d.kind, DeviceCodeKind::OffloadBundle);
        assert_eq!(d.entries.len(), 4);
        assert_eq!(d.targets, ["gfx90a", "gfx942"]);
        assert!(d.compressed.is_none());
    }

    #[test]
    fn an_entry_without_a_processor_adds_no_target() {
        let d = bundle(&bundle_bytes(&["hip-spirv64-amd-amdhsa"])).unwrap();
        assert!(d.targets.is_empty());
        assert_eq!(d.entries, ["hip-spirv64-amd-amdhsa"]);
    }

    #[test]
    fn compressed_headers_of_each_version() {
        let v3 = bundle(&ccob_bytes(3, 1, 1000, 5000)).unwrap();
        assert_eq!(
            v3.compressed,
            Some(CompressedHeader { version: 3, method: CompressionMethod::Zstd, size: Some(1000), uncompressed_size: 5000 })
        );
        let v2 = bundle(&ccob_bytes(2, 0, 10, 20)).unwrap().compressed.unwrap();
        assert_eq!((v2.method, v2.size, v2.uncompressed_size), (CompressionMethod::Zlib, Some(10), 20));
        let v1 = bundle(&ccob_bytes(1, 7, 0, 30)).unwrap().compressed.unwrap();
        assert_eq!((v1.method, v1.size, v1.uncompressed_size), (CompressionMethod::Unknown(7), None, 30));
        assert!(bundle(&ccob_bytes(9, 1, 1, 1)).is_none());
    }

    #[test]
    fn malformed_bundles_are_not_read() {
        let mut short = bundle_bytes(&["hipv4-amdgcn-amd-amdhsa--gfx90a"]);
        short.truncate(short.len() - 3);
        assert!(bundle(&short).is_none(), "triple past the end");
        let mut over = BUNDLE_MAGIC.to_vec();
        over.extend((MAX_BUNDLE_ENTRIES + 1).to_le_bytes());
        assert!(bundle(&over).is_none(), "entry count over the cap");
        assert!(bundle(&BUNDLE_MAGIC[..]).is_none(), "no count");
        assert!(bundle(&ccob_bytes(3, 1, 1, 1)[..20]).is_none(), "header cut short");
        assert!(bundle(b"not a bundle").is_none());
    }

    #[test]
    fn bitcode_triples_in_each_encoding() {
        for form in [TripleForm::Unabbreviated, TripleForm::ArrayOfFixed8] {
            let d = bitcode(&bitcode_with_triple("amdgcn-amd-amdhsa", form)).unwrap();
            assert_eq!(d.kind, DeviceCodeKind::LlvmBitcode);
            assert_eq!(d.triple.as_deref(), Some("amdgcn-amd-amdhsa"));
            assert!(d.targets.is_empty());
        }
        // Char6 cannot spell '-', so this triple is a single word.
        let raw = bitcode_with_triple("nvptx64", TripleForm::ArrayOfChar6);
        assert_eq!(bitstream::module_triple(&raw).as_deref(), Some("nvptx64"));
    }

    #[test]
    fn wrapped_bitcode_is_read() {
        let inner = bitcode_with_triple("amdgcn-amd-amdhsa", TripleForm::Unabbreviated);
        let mut v = BITCODE_WRAPPER_MAGIC.to_vec();
        v.extend(0u32.to_le_bytes());
        v.extend(20u32.to_le_bytes());
        v.extend((inner.len() as u32).to_le_bytes());
        v.extend(0u32.to_le_bytes());
        v.extend(&inner);
        assert_eq!(bitcode(&v).unwrap().triple.as_deref(), Some("amdgcn-amd-amdhsa"));
    }

    #[test]
    fn host_bitcode_is_not_device_code() {
        let v = bitcode_with_triple("x86_64-pc-linux-gnu", TripleForm::Unabbreviated);
        assert_eq!(bitcode(&v), Err(BitcodeSkip::HostTriple));
    }

    #[test]
    fn broken_bitcode_is_unreadable() {
        let full = bitcode_with_triple("amdgcn-amd-amdhsa", TripleForm::Unabbreviated);
        for cut in [4, 12, full.len() / 2, full.len() - 6] {
            assert_eq!(bitcode(&full[..cut]), Err(BitcodeSkip::Unreadable), "cut at {cut}");
        }
        assert_eq!(bitcode(b"BC\xC0\xDE"), Err(BitcodeSkip::Unreadable));
        assert_eq!(bitcode(b"nonsense"), Err(BitcodeSkip::Unreadable));
    }

    /// A msgpack string.
    fn mp_str(out: &mut Vec<u8>, s: &str) {
        let n = s.len();
        if n < 32 {
            out.push(0xa0 | n as u8);
        } else {
            out.push(0xd9);
            out.push(n as u8);
        }
        out.extend(s.as_bytes());
    }

    /// The msgpack LLVM writes for a code object's metadata: the keys in
    /// sorted order, so `amdhsa.kernels` (with assorted value types) comes
    /// before `amdhsa.target`.
    pub(crate) fn amdgpu_metadata(target: &str) -> Vec<u8> {
        let mut m = vec![0x83];
        mp_str(&mut m, "amdhsa.kernels");
        m.push(0x91); // one kernel
        m.push(0x84); // a map of four
        mp_str(&mut m, ".name");
        mp_str(&mut m, "waybill_fixture_kernel");
        mp_str(&mut m, ".sgpr_count");
        m.extend([0xcd, 0x01, 0x2c]); // uint16 300
        mp_str(&mut m, ".uses_dynamic_stack");
        m.push(0xc2); // false
        mp_str(&mut m, ".args");
        m.extend([0x92, 0x81]); // [ {".size": 8}, nil ]
        mp_str(&mut m, ".size");
        m.push(0x08);
        m.push(0xc0);
        mp_str(&mut m, "amdhsa.target");
        mp_str(&mut m, target);
        mp_str(&mut m, "amdhsa.version");
        m.extend([0x92, 0x01, 0x02]);
        m
    }

    /// One ELF note record.
    pub(crate) fn note(name: &[u8], kind: u32, desc: &[u8]) -> Vec<u8> {
        let mut v = Vec::new();
        v.extend((name.len() as u32).to_le_bytes());
        v.extend((desc.len() as u32).to_le_bytes());
        v.extend(kind.to_le_bytes());
        v.extend(name);
        v.resize(v.len().div_ceil(4) * 4, 0);
        v.extend(desc);
        v.resize(v.len().div_ceil(4) * 4, 0);
        v
    }

    #[test]
    fn the_metadata_note_names_the_target_with_its_features() {
        let mut notes = note(b"GNU\0", 3, &[0xab; 20]); // a build-id note first
        notes.extend(note(b"AMDGPU\0", 32, &amdgpu_metadata("amdgcn-amd-amdhsa--gfx90a:sramecc+:xnack-")));
        assert_eq!(note_target(&notes).as_deref(), Some("gfx90a:sramecc+:xnack-"));
    }

    #[test]
    fn a_note_that_names_no_target_gives_none() {
        let wrong_owner = note(b"AMD\0", 32, &amdgpu_metadata("amdgcn-amd-amdhsa--gfx90a"));
        assert_eq!(note_target(&wrong_owner), None);
        let wrong_type = note(b"AMDGPU\0", 11, &amdgpu_metadata("amdgcn-amd-amdhsa--gfx90a"));
        assert_eq!(note_target(&wrong_type), None);
        let no_id = note(b"AMDGPU\0", 32, &amdgpu_metadata("amdgcn-amd-amdhsa"));
        assert_eq!(note_target(&no_id), None);
        let mut cut = amdgpu_metadata("amdgcn-amd-amdhsa--gfx90a");
        cut.truncate(40);
        assert_eq!(note_target(&note(b"AMDGPU\0", 32, &cut)), None, "truncated msgpack");
        assert_eq!(note_target(&[1, 2, 3]), None);
    }

    #[test]
    fn deep_msgpack_nesting_is_bounded() {
        let mut m = vec![0x81];
        mp_str(&mut m, "amdhsa.kernels");
        m.extend(std::iter::repeat_n(0x91, 10_000)); // arrays nested 10,000 deep
        m.push(0xc0);
        assert_eq!(note_target(&note(b"AMDGPU\0", 32, &m)), None);
    }

    fn header(e_flags: u32) -> Vec<u8> {
        let mut h = vec![0u8; 64];
        h[..4].copy_from_slice(b"\x7fELF");
        h[4] = 2;
        h[5] = 1;
        h[7] = 64;
        h[8] = 2;
        h[18..20].copy_from_slice(&EM_AMDGPU.to_le_bytes());
        h[48..52].copy_from_slice(&e_flags.to_le_bytes());
        h
    }

    #[test]
    fn the_note_is_preferred_and_the_flags_are_the_fallback() {
        // Flags say gfx1150; the note says gfx942. The note is used as written.
        let (d, src) = elf_device_code(&header(0x43), Some("gfx942".into())).unwrap();
        assert_eq!((d.targets, src), (vec!["gfx942".to_string()], TargetSource::Note));
        let (d, src) = elf_device_code(&header(0x43), None).unwrap();
        assert_eq!((d.targets, src), (vec!["gfx1150".to_string()], TargetSource::Flags));
        let mut x86 = header(0);
        x86[18..20].copy_from_slice(&62u16.to_le_bytes());
        assert!(elf_device_code(&x86, None).is_none());
        assert!(!is_amdgpu_elf(&x86));
    }

    #[test]
    fn wire_shapes_match_the_contract() {
        assert_eq!(code_object(0x43, 64, 2).to_wire().to_string(), r#"{"kind":"code-object","targets":["gfx1150"]}"#);
        let b = bundle(&bundle_bytes(&[
            "host-x86_64-unknown-linux-gnu-",
            "hipv4-amdgcn-amd-amdhsa--gfx90a",
            "hipv4-amdgcn-amd-amdhsa--gfx942",
        ]))
        .unwrap();
        assert_eq!(
            b.to_wire().to_string(),
            r#"{"entries":["host-x86_64-unknown-linux-gnu-","hipv4-amdgcn-amd-amdhsa--gfx90a","hipv4-amdgcn-amd-amdhsa--gfx942"],"kind":"offload-bundle","targets":["gfx90a","gfx942"]}"#
        );
        let c = bundle(&ccob_bytes(3, 1, 1000, 5000)).unwrap();
        assert_eq!(
            c.to_wire().to_string(),
            r#"{"compressed":{"method":"zstd","size":1000,"uncompressed-size":5000,"version":3},"entries-read":false,"kind":"offload-bundle"}"#
        );
        assert_eq!(
            embedded_wire(HIP_FATBIN_SECTION, 75913, &c).to_string(),
            r#"{"compressed":{"method":"zstd","size":1000,"uncompressed-size":5000,"version":3},"entries-read":false,"section":".hip_fatbin","size":75913}"#
        );
        let d = bitcode(&bitcode_with_triple("amdgcn-amd-amdhsa", TripleForm::Unabbreviated)).unwrap();
        assert_eq!(d.to_wire().to_string(), r#"{"kind":"llvm-bitcode","triple":"amdgcn-amd-amdhsa"}"#);
    }
}
