//! Read Go package metadata from compiled binaries' embedded
//! `runtime/debug.BuildInfo` blob.
//!
//! Format (Go 1.18+ "inline" variant — the only shape this milestone
//! implements):
//!
//! ```text
//! offset  size  contents
//!    0    14    magic bytes: b"\xff Go buildinf:"
//!   14     1    pointer size (4 or 8)  ← ignored for inline format
//!   15     1    flags bitmap (bit 0: endianness, bit 1: inline)
//!   16    16    reserved / alignment padding
//!   32    —     two varint-prefixed UTF-8 strings (first: mod info,
//!               second: build info key/value pairs)
//! ```
//!
//! The pre-1.18 pointer-indirection format is detected and flagged as
//! `Unsupported` — the scanner emits a file-level diagnostic component
//! per FR-015 rather than fabricating entries from a format we haven't
//! implemented. Stripped binaries (ELF section name gone but magic
//! still present) work fine because we also fall back to memmem scan.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use waybill_common::types::purl::{encode_purl_segment, Purl};
use object::{Object, ObjectSection};

use waybill_catalog::entry::PackageDbEntry;

// Milestone 664 US4 T057 (2026-08-23): shared-walker migration.
// Two-phase pattern: pilot collects candidate binary paths (files
// matching size + non-intermediate-extension checks); post-pilot
// finalize runs the read_binary probe once `claimed_paths` +
// `claimed_inodes` are available from the OS-package readers.
use waybill_catalog::walk_registry::{
    globset_from_patterns, ReaderId, ReaderRegistration, SharedWalkerContext,
};

/// Magic byte sequence that prefixes every embedded Go BuildInfo blob.
/// `go tool objdump -s runtime.buildInfo` reveals this; the source of
/// truth is Go's `src/debug/buildinfo/buildinfo.go`.
const BUILDINFO_MAGIC: &[u8] = b"\xff Go buildinf:";

/// Size cap on the binaries we probe. 500 MB covers kernel-sized Go
/// artefacts while keeping a bounded memmem search.
const MAX_BINARY_SIZE_BYTES: u64 = 500 * 1024 * 1024;

/// Minimum file size worth probing. Anything below 1 KB is a shell
/// script or an empty placeholder — not a Go binary.
const MIN_BINARY_SIZE_BYTES: u64 = 1024;

/// Outcome of a single-binary BuildInfo extraction. Feeds directly into
/// the `waybill:buildinfo-status` property at serialization time per
/// contract.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BuildInfoStatus {
    /// Everything parsed — use the embedded module list.
    Ok,
    /// The magic bytes weren't found anywhere in the file. Almost
    /// certainly not a Go binary.
    NotGoBinary,
    /// Magic present but the format isn't the 1.18+ inline variant we
    /// implement. Emit a file-level diagnostic component.
    Unsupported,
    /// Magic present and format is the right variant but the payload
    /// bytes are truncated / corrupt. Emit a file-level diagnostic.
    Missing,
}

/// Milestone 025 — VCS state recorded in the binary's BuildInfo. Set
/// when the binary was built with `-buildvcs=true` (the Go default
/// since 1.18) from a VCS-managed source tree. `None` for binaries
/// built with `-buildvcs=false` or outside a VCS worktree.
#[derive(Clone, Debug, Default)]
pub struct GoVcsInfo {
    /// Commit SHA of the source tree at build time. Verbatim from
    /// the `vcs.revision` BuildInfo key — usually a 40-char SHA-1
    /// hex; can also be a short SHA depending on Go's emitter mode.
    /// Drives the `waybill:go-vcs-revision` annotation.
    pub revision: Option<String>,
    /// Commit timestamp in RFC 3339 format (e.g.
    /// `"2026-04-26T12:00:00Z"`). Verbatim from the `vcs.time`
    /// BuildInfo key. Drives the `waybill:go-vcs-time` annotation.
    pub time: Option<String>,
    /// `true` when the worktree had uncommitted changes at build
    /// time, `false` when the build came from a clean checkout.
    /// Parsed from the `vcs.modified` BuildInfo key (which Go writes
    /// as the literal strings `"true"` / `"false"`). `None` when the
    /// key is absent or unparseable. Drives the
    /// `waybill:go-vcs-modified` annotation.
    pub modified: Option<bool>,
}

/// What a successful BuildInfo extraction yields.
#[allow(dead_code)] // main_package is a diagnostic / logging-only field populated by the BuildInfo parser.
#[derive(Clone, Debug)]
pub struct GoBinaryInfo {
    /// Path of the binary we read (absolute, in rootfs coordinates).
    pub path: PathBuf,
    /// `path` line — the main package import path.
    pub main_package: Option<String>,
    /// `mod` line — the main module coordinate: (path, version, h1-hash).
    pub main_module: Option<(String, String, Option<String>)>,
    /// `dep` lines — embedded dependency modules.
    pub deps: Vec<(String, String, Option<String>)>,
    /// The Go release the binary was built with, from the first line of
    /// the BuildInfo blob — e.g. `go1.22.1`, or `go1.25.7 X:jsonv2` with
    /// a GOEXPERIMENT. Drives the binary's `stdlib` component (#1157).
    pub go_version: Option<String>,
    /// Milestone 025 — VCS state at build time, if recorded by Go's
    /// `-buildvcs=true` emitter. `None` when no `vcs.*` keys were
    /// present in the BuildInfo blob.
    pub vcs: Option<GoVcsInfo>,
}

/// Errors the binary reader can produce. The public `read` path
/// swallows these into `BuildInfoStatus` variants — they're only useful
/// to the unit tests.
#[allow(dead_code)] // FileTooLarge / FileTooSmall / NotGoBinary are constructed only inside the parser and reported via Debug formatting in tests; the public API collapses them into a status enum.
#[derive(Debug, thiserror::Error)]
pub enum GoBinaryError {
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("file exceeds {cap}-byte probe limit ({observed} bytes)")]
    FileTooLarge { observed: u64, cap: u64 },
    #[error("file below {min}-byte minimum probe size")]
    FileTooSmall { min: u64 },
    #[error("no BuildInfo magic in file")]
    NotGoBinary,
    #[error("pre-Go-1.18 pointer-indirection BuildInfo not supported")]
    LegacyPointerFormat,
    #[error("truncated or malformed BuildInfo payload")]
    MalformedPayload,
}

// ---------------------------------------------------------------------------
// Detection
// ---------------------------------------------------------------------------

/// Tri-state detection result for a single binary probe.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DetectResult {
    Found { buildinfo_offset: usize },
    NotGoBinary,
    // Only the path-based `detect_is_go` wrapper (test-only since the
    // production path moved to `detect_is_go_bytes`) constructs this.
    #[cfg_attr(not(test), allow(dead_code))]
    AmbiguousError,
}

/// Is `path` a Go binary? First tries the `object` crate's section
/// lookup (fast, precise), then falls back to a memmem scan for the
/// magic bytes (handles stripped binaries where the section name is
/// gone). Size-bounded by [`MAX_BINARY_SIZE_BYTES`].
#[cfg_attr(not(test), allow(dead_code))]
pub fn detect_is_go(path: &Path) -> DetectResult {
    let Ok(meta) = std::fs::metadata(path) else {
        return DetectResult::AmbiguousError;
    };
    let size = meta.len();
    if !(MIN_BINARY_SIZE_BYTES..=MAX_BINARY_SIZE_BYTES).contains(&size) {
        return DetectResult::NotGoBinary;
    }
    let Ok(file) = std::fs::File::open(path) else {
        return DetectResult::AmbiguousError;
    };
    match read_if_maybe_go(file, size) {
        Ok(Some(bytes)) => detect_is_go_bytes(&bytes),
        Ok(None) => DetectResult::NotGoBinary,
        Err(_) => DetectResult::AmbiguousError,
    }
}

/// Issue #781 — magic-byte prefilter. Every real Go binary is ELF, Mach-O,
/// or PE — so gating on "first bytes are a known binary magic" is safe.
/// Fat Mach-O magic (`0xCAFEBABE` etc.) is not included: Go's toolchain
/// doesn't emit fat binaries directly.
fn is_binary_shape(prefix: &[u8]) -> bool {
    matches!(
        prefix.first_chunk::<4>(),
        Some(b"\x7fELF")
            | Some(&[0xCF, 0xFA, 0xED, 0xFE]) // Mach-O 64-le
            | Some(&[0xCE, 0xFA, 0xED, 0xFE]) // Mach-O 32-le
            | Some(&[0xFE, 0xED, 0xFA, 0xCF]) // Mach-O 64-be
            | Some(&[0xFE, 0xED, 0xFA, 0xCE]) // Mach-O 32-be
    ) || matches!(prefix.first_chunk::<2>(), Some(b"MZ"))
}

/// What a file's section table says about Go, read without loading the file.
#[derive(Debug, PartialEq, Eq)]
enum SectionVerdict {
    /// An ELF or Mach-O whose sections parse and include none Go writes
    /// BuildInfo to.
    NoGoSection,
    /// Anything else: a Go section, a PE (Go's PE BuildInfo has no named
    /// section; `debug/buildinfo` searches the data section), no section
    /// table at all (stripped headers, where `debug/buildinfo` falls back to
    /// the first writable segment), or headers that do not parse.
    Unknown,
}

/// #1611: decide from the section table alone, reading only the ranges the
/// parser asks for. Go's linker writes BuildInfo to `.go.buildinfo` (ELF)
/// or `__go_buildinfo` (Mach-O), so a file with a parsed section table and
/// neither section is not Go, and the whole-file search for the magic
/// (Tier 2 of [`detect_is_go_bytes`]) cannot be needed.
fn section_verdict<R: std::io::Read + std::io::Seek>(r: R) -> SectionVerdict {
    let cache = object::ReadCache::new(r);
    let Ok(obj) = object::File::parse(&cache) else {
        return SectionVerdict::Unknown;
    };
    if !matches!(obj.format(), object::BinaryFormat::Elf | object::BinaryFormat::MachO) {
        return SectionVerdict::Unknown;
    }
    let mut any = false;
    for section in obj.sections() {
        let Ok(name) = section.name() else { continue };
        if name.is_empty() {
            continue;
        }
        any = true;
        if name == ".go.buildinfo" || name == "__go_buildinfo" {
            return SectionVerdict::Unknown;
        }
    }
    if any {
        SectionVerdict::NoGoSection
    } else {
        SectionVerdict::Unknown
    }
}

/// #1608, #1611: the whole of `r` when it may be a Go binary, else `None`.
///
/// - Not a binary shape by its first 4 bytes: `None` (#1608: #781 checked
///   the magic only after the whole file was in memory, so a source scan
///   read every candidate in full).
/// - An ELF or Mach-O whose section table rules Go out: `None`, having read
///   only the header and section table (#1611: on TheRock's installed SDK
///   the whole-file search over every non-Go ELF was a fifth of the scan).
/// - Otherwise the whole file, for [`detect_is_go_bytes`] to decide.
fn read_if_maybe_go<R: std::io::Read + std::io::Seek>(mut r: R, size: u64) -> std::io::Result<Option<Vec<u8>>> {
    use std::io::SeekFrom;
    let mut prefix = [0u8; 4];
    let mut got = 0;
    while got < prefix.len() {
        match r.read(&mut prefix[got..])? {
            0 => break,
            n => got += n,
        }
    }
    if !is_binary_shape(&prefix[..got]) {
        return Ok(None);
    }
    r.seek(SeekFrom::Start(0))?;
    if section_verdict(&mut r) == SectionVerdict::NoGoSection {
        return Ok(None);
    }
    r.seek(SeekFrom::Start(0))?;
    let mut bytes = Vec::with_capacity(usize::try_from(size).unwrap_or(0));
    r.read_to_end(&mut bytes)?;
    Ok(Some(bytes))
}

/// Bytes-based core of [`detect_is_go`]. Lets callers that already
/// hold the file contents (e.g. [`read_binary`]) avoid a second full
/// read of the same file from disk.
pub fn detect_is_go_bytes(bytes: &[u8]) -> DetectResult {
    // Tier 2 below is a whole-file memmem for the BuildInfo magic; on
    // source-heavy trees (mongo: 55K files, 0 Go binaries) that scan is
    // the dominant cost of the whole binary tier (#781).
    if !is_binary_shape(bytes) {
        return DetectResult::NotGoBinary;
    }

    // Tier 1: named-section lookup via `object`.
    if let Some(offset) = find_buildinfo_section(bytes) {
        return DetectResult::Found {
            buildinfo_offset: offset,
        };
    }

    // Tier 2: memmem scan for the magic prefix. Handles stripped
    // binaries (section header gone) and anything the object crate
    // can't classify.
    if let Some(offset) = memmem(bytes, BUILDINFO_MAGIC) {
        return DetectResult::Found {
            buildinfo_offset: offset,
        };
    }

    DetectResult::NotGoBinary
}

fn find_buildinfo_section(bytes: &[u8]) -> Option<usize> {
    let obj = object::File::parse(bytes).ok()?;
    for section in obj.sections() {
        let Ok(name) = section.name() else {
            continue;
        };
        if name == ".go.buildinfo" || name == "__go_buildinfo" {
            let data = section.data().ok()?;
            // The section's file offset is where the blob lives in the
            // raw file. We resolve it back to an absolute offset by
            // locating the data bytes inside the raw file view.
            if let Some(rel) = memmem(bytes, &data[..BUILDINFO_MAGIC.len().min(data.len())]) {
                return Some(rel);
            }
        }
    }
    None
}

/// First offset of `needle` in `haystack`.
///
/// `memchr::memmem` rather than `windows().position()`: the latter compares
/// the needle at every byte, and the Tier 2 fallback runs it over the whole
/// of every binary that is not Go. A `--nix-closure` scan reads the store
/// outputs of hundreds of closure members (#1415), where that naive search
/// was most of the scan's time (measured on openssh, see the PR).
fn memmem(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || haystack.len() < needle.len() {
        return None;
    }
    memchr::memmem::find(haystack, needle)
}

// ---------------------------------------------------------------------------
// BuildInfo decoder
// ---------------------------------------------------------------------------

/// Parse a BuildInfo blob starting at `offset` inside `bytes`. Returns
/// the structured form. The caller is responsible for emitting SBOM
/// components.
pub fn decode_buildinfo(bytes: &[u8], offset: usize) -> Result<GoBinaryInfo, GoBinaryError> {
    let blob = bytes
        .get(offset..)
        .ok_or(GoBinaryError::MalformedPayload)?;
    if blob.len() < 32 || !blob.starts_with(BUILDINFO_MAGIC) {
        return Err(GoBinaryError::MalformedPayload);
    }
    let _ptr_size = blob[14];
    let flags = blob[15];
    let inline_format = flags & 0x2 != 0;
    if !inline_format {
        return Err(GoBinaryError::LegacyPointerFormat);
    }

    // After the 32-byte header, two varint-length-prefixed byte
    // strings. First is the version / build-settings blob (Go version,
    // compiler flags, VCS metadata). Second is the mod-info block with
    // path / mod / dep / => lines, wrapped in 16-byte sentinel
    // framing. The raw bytes on the second string aren't valid UTF-8
    // — the outer 16 bytes on each side contain opaque framing data
    // — so we do byte-level trimming before attempting UTF-8.
    let mut cursor = &blob[32..];
    let (vers_bytes, rest) = read_uvarint_bytes(cursor)?;
    cursor = rest;
    let (mod_bytes, _) = read_uvarint_bytes(cursor).unwrap_or((&[][..], cursor));

    let vers_info = std::str::from_utf8(vers_bytes)
        .unwrap_or("")
        .to_string();
    let trimmed_mod_bytes = trim_mod_sentinel_bytes(mod_bytes);
    let mod_info = std::str::from_utf8(trimmed_mod_bytes)
        .unwrap_or("")
        .to_string();

    let (main_package, main_module, deps) = parse_mod_info(&mod_info);
    let (go_version, vcs) = parse_vers_info(&vers_info);

    Ok(GoBinaryInfo {
        path: PathBuf::new(), // caller fills in
        main_package,
        main_module,
        deps,
        go_version,
        vcs,
    })
}

/// Read a uvarint length, then that many bytes as a raw slice.
/// Returns the byte slice + the remaining tail. Caller decides whether
/// to UTF-8 decode after any necessary framing removal.
fn read_uvarint_bytes(bytes: &[u8]) -> Result<(&[u8], &[u8]), GoBinaryError> {
    let (len, rest) = read_uvarint(bytes)?;
    let len = len as usize;
    if rest.len() < len {
        return Err(GoBinaryError::MalformedPayload);
    }
    Ok(rest.split_at(len))
}

/// Standard uvarint (Go `encoding/binary`): groups of 7 bits, MSB flag
/// signals continuation. Max 9 bytes.
fn read_uvarint(bytes: &[u8]) -> Result<(u64, &[u8]), GoBinaryError> {
    let mut value: u64 = 0;
    let mut shift: u32 = 0;
    for (i, &b) in bytes.iter().enumerate() {
        if i >= 9 {
            return Err(GoBinaryError::MalformedPayload);
        }
        if b < 0x80 {
            value |= (b as u64) << shift;
            return Ok((value, &bytes[i + 1..]));
        }
        value |= ((b & 0x7f) as u64) << shift;
        shift += 7;
    }
    Err(GoBinaryError::MalformedPayload)
}

/// Decode the `mod` section text. Format (LF-separated):
///
/// ```text
/// path\tMAIN_PACKAGE
/// mod\tMAIN_MODULE\tMAIN_VERSION\tMAIN_HASH
/// dep\tMOD\tVERSION\tHASH
/// dep\tMOD\tVERSION\tHASH
/// =>\tREPLACE_MOD\tREPLACE_VERSION\tREPLACE_HASH   (optional; applies to prior dep)
/// ```
///
/// The Go toolchain also wraps the whole payload between sentinel
/// characters `\n\x30...\x31` — we trim those if present and parse
/// everything between them.
#[allow(clippy::type_complexity)]
fn parse_mod_info(
    s: &str,
) -> (
    Option<String>,
    Option<(String, String, Option<String>)>,
    Vec<(String, String, Option<String>)>,
) {
    // The caller in `decode_buildinfo` already trims at the byte level,
    // but we also accept pre-trimmed text (from unit tests that don't
    // wrap their synthetic blobs in sentinels).
    let body = s;
    let mut main_package = None;
    let mut main_module = None;
    let mut deps: Vec<(String, String, Option<String>)> = Vec::new();
    for line in body.lines() {
        let mut parts = line.splitn(4, '\t');
        match parts.next() {
            Some("path") => {
                if let Some(p) = parts.next() {
                    main_package = Some(p.to_string());
                }
            }
            Some("mod") => {
                let path = parts.next().map(str::to_string);
                let version = parts.next().map(str::to_string);
                let hash = parts.next().map(str::to_string).filter(|h| !h.is_empty());
                if let (Some(p), Some(v)) = (path, version) {
                    main_module = Some((p, v, hash));
                }
            }
            Some("dep") => {
                let path = parts.next().map(str::to_string);
                let version = parts.next().map(str::to_string);
                let hash = parts.next().map(str::to_string).filter(|h| !h.is_empty());
                if let (Some(p), Some(v)) = (path, version) {
                    deps.push((p, v, hash));
                }
            }
            Some("=>") => {
                // Replace directive — overrides the most-recently-pushed
                // dep with the replacement coordinate.
                let path = parts.next().map(str::to_string);
                let version = parts.next().map(str::to_string);
                let hash = parts.next().map(str::to_string).filter(|h| !h.is_empty());
                if let (Some(p), Some(v)) = (path, version) {
                    if let Some(last) = deps.last_mut() {
                        *last = (p, v, hash);
                    }
                }
            }
            _ => {}
        }
    }
    (main_package, main_module, deps)
}

/// Strip the 16-byte sentinel prefix + 16-byte sentinel suffix that
/// Go's `runtime` embeds around the mod-info string. Go source
/// (`debug/buildinfo/buildinfo.go`):
///
/// ```text
/// if len(mod) >= 33 && mod[len(mod)-17] == '\n' {
///     mod = mod[16 : len(mod)-16]
/// }
/// ```
///
/// When the shape doesn't match (synthetic blob, shorter payload, no
/// trailing LF), we fall through to the original bytes so older /
/// test-crafted blobs still parse downstream.
fn trim_mod_sentinel_bytes(bytes: &[u8]) -> &[u8] {
    if bytes.len() >= 33 && bytes[bytes.len() - 17] == b'\n' {
        return &bytes[16..bytes.len() - 16];
    }
    bytes
}

/// Parse the BuildInfo `vers_info` blob into the Go version + the
/// optional VCS metadata. Format (LF-separated):
///
/// ```text
/// go1.22.1
/// vcs<TAB>git
/// vcs.revision<TAB>deadbeef0123
/// vcs.time<TAB>2026-04-26T12:00:00Z
/// vcs.modified<TAB>false
/// build<TAB>... (other build settings — ignored)
/// ```
///
/// The first non-empty line is the Go version. Subsequent lines are
/// `key<TAB>value` pairs; this parser walks them looking for the three
/// `vcs.*` keys per spec FR-005. Other keys (`build` settings, the
/// `vcs` system identifier) are out of scope for milestone 025 and
/// silently ignored.
fn parse_vers_info(s: &str) -> (Option<String>, Option<GoVcsInfo>) {
    let trimmed = s.trim();
    if trimmed.is_empty() {
        return (None, None);
    }
    let mut lines = trimmed.lines();
    let go_version = lines
        .next()
        .map(|l| l.trim())
        .filter(|l| !l.is_empty())
        .map(String::from);

    let mut vcs = GoVcsInfo::default();
    for line in lines {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let mut it = line.splitn(2, '\t');
        let (Some(key), Some(value)) = (it.next(), it.next()) else {
            continue;
        };
        match key {
            "vcs.revision" => vcs.revision = Some(value.to_string()),
            "vcs.time" => vcs.time = Some(value.to_string()),
            "vcs.modified" => vcs.modified = value.parse::<bool>().ok(),
            _ => {}
        }
    }
    let vcs_some = vcs.revision.is_some() || vcs.time.is_some() || vcs.modified.is_some();
    (go_version, if vcs_some { Some(vcs) } else { None })
}

// ---------------------------------------------------------------------------
// Read-one-binary API
// ---------------------------------------------------------------------------

/// Probe a single file for BuildInfo. `(status, info)` — info is only
/// populated when `status == Ok`.
pub fn read_binary(path: &Path) -> (BuildInfoStatus, Option<GoBinaryInfo>) {
    match read_go_bytes(path) {
        Some(bytes) => read_binary_bytes(path, &bytes),
        None => (BuildInfoStatus::NotGoBinary, None),
    }
}

/// The bytes of `path` when it is within the size gate and may be a Go
/// binary; `None` otherwise.
fn read_go_bytes(path: &Path) -> Option<Vec<u8>> {
    let size = std::fs::metadata(path).ok()?.len();
    if !(MIN_BINARY_SIZE_BYTES..=MAX_BINARY_SIZE_BYTES).contains(&size) {
        return None;
    }
    let file = std::fs::File::open(path).ok()?;
    read_if_maybe_go(file, size).ok().flatten()
}

/// [`read_binary`], and under `--cbom` (spec 1961) the public crypto
/// packages a Go binary links, from the same bytes. `None` for the packages
/// when `crypto` is false or the file is not a Go binary.
type LinkedOutcome = Result<std::collections::BTreeSet<String>, crate::go_crypto::pclntab::Unread>;

fn read_binary_and_crypto(path: &Path, crypto: bool) -> (BuildInfoStatus, Option<GoBinaryInfo>, Option<LinkedOutcome>) {
    if !crypto {
        let (status, info) = read_binary(path);
        return (status, info, None);
    }
    let Some(bytes) = read_go_bytes(path) else {
        return (BuildInfoStatus::NotGoBinary, None, None);
    };
    let (status, info) = read_binary_bytes(path, &bytes);
    let linked = (status != BuildInfoStatus::NotGoBinary).then(|| crate::go_crypto::pclntab::linked_crypto(&bytes));
    (status, info, linked)
}

/// [`read_binary`] over a buffer the caller already holds.
///
/// Milestone 1378 (#1396): the nix closure tier reads each binary once and
/// asks both this reader and the cargo-auditable one about the same bytes.
/// Split out of `read_binary` rather than written beside it, so the size
/// gate, detection and decoding are one implementation.
pub fn read_binary_bytes(path: &Path, bytes: &[u8]) -> (BuildInfoStatus, Option<GoBinaryInfo>) {
    let size = bytes.len() as u64;
    if !(MIN_BINARY_SIZE_BYTES..=MAX_BINARY_SIZE_BYTES).contains(&size) {
        return (BuildInfoStatus::NotGoBinary, None);
    }
    // Detection runs over the buffer we already read — calling the
    // path-based `detect_is_go` here would read the whole file from
    // disk a second time, which dominated scan wall-time on large
    // build trees.
    let offset = match detect_is_go_bytes(bytes) {
        DetectResult::Found { buildinfo_offset } => buildinfo_offset,
        DetectResult::NotGoBinary => return (BuildInfoStatus::NotGoBinary, None),
        DetectResult::AmbiguousError => return (BuildInfoStatus::Missing, None),
    };
    match decode_buildinfo(bytes, offset) {
        Ok(mut info) => {
            info.path = path.to_path_buf();
            (BuildInfoStatus::Ok, Some(info))
        }
        Err(GoBinaryError::LegacyPointerFormat) => (BuildInfoStatus::Unsupported, None),
        Err(_) => (BuildInfoStatus::Missing, None),
    }
}

// ---------------------------------------------------------------------------
// scan_fs public entry
// ---------------------------------------------------------------------------

/// Walk `rootfs` for executable files, probe each for BuildInfo, emit
/// analyzed-tier `pkg:golang/...` entries for every module found.
/// Stripped binaries / unsupported formats produce file-level
/// diagnostic entries with `source_type` set to the status string.
///
/// v9 Phase O: `claimed_paths` + `claimed_inodes` (populated by the
/// package-db readers before this call — dpkg/apk/pip/rpm) let us
/// suppress diagnostic emissions for binaries already owned by a
/// package manager. Without this, the Go toolchain's `link`/`compile`
/// tools (shipped by Fedora's `golang` RPM with intentionally
/// unsupported BuildInfo) leak as bare `pkg:generic/link` PURLs and
/// conformance-regress every Fedora-based fixture. Binaries that
/// parse successfully (BuildInfoStatus::Ok) are still emitted
/// regardless of claims — they carry real module information that
/// the package metadata doesn't.
/// Discovered candidate binary paths — files matching size +
/// non-intermediate-extension checks. Populated during the shared-
/// walker pilot phase; consumed post-pilot once `claimed_paths` +
/// `claimed_inodes` are available.
#[derive(Default, Debug)]
pub struct GoBinaryDiscoveredPaths {
    pub candidate_paths: Vec<PathBuf>,
}

/// Legacy-only ancestor-path skip additions (NOT in shared walker
/// default): `_`-prefix, `testdata`, `proc`, `sys`, `go/pkg/mod`.
/// The shared walker's default skip covers `.`-prefix + `vendor` +
/// `node_modules` + `target` + `__pycache__`; the `descend_into: [
/// build, dist, out, coverage, venv]` re-opens the build-output
/// dirs that legacy visited. This helper filters remaining
/// legacy-only skips at callback time.
fn under_legacy_only_skip_dir(path: &Path) -> bool {
    let components: Vec<&str> = path
        .components()
        .filter_map(|c| c.as_os_str().to_str())
        .collect();
    // Skip if any ancestor dir has `_`-prefix or matches testdata/proc/sys.
    for name in &components[..components.len().saturating_sub(1)] {
        if name.starts_with('_') || matches!(*name, "testdata" | "proc" | "sys") {
            return true;
        }
    }
    // Skip if 3-component sliding window matches `go/pkg/mod`.
    for window in components.windows(3) {
        if window == ["go", "pkg", "mod"] {
            return true;
        }
    }
    false
}

fn on_go_binary_file(path: &Path, ctx: &SharedWalkerContext<'_>) {
    // Legacy-only skip additions.
    if under_legacy_only_skip_dir(path) {
        return;
    }
    // Skip compiler/linker intermediate extensions cheaply first —
    // avoids the stat syscall for `.o` / `.a` / `.rlib` / `.rmeta`.
    if matches!(
        path.extension().and_then(|e| e.to_str()),
        Some("o") | Some("a") | Some("rlib") | Some("rmeta")
    ) {
        return;
    }
    // Size gate. Matches legacy `pub fn read` line 539 check.
    let Ok(meta) = std::fs::metadata(path) else {
        return;
    };
    if !meta.is_file()
        || meta.len() < MIN_BINARY_SIZE_BYTES
        || meta.len() > MAX_BINARY_SIZE_BYTES
    {
        return;
    }
    let Some(state) = ctx.state::<Mutex<GoBinaryDiscoveredPaths>>(ReaderId::GO_BINARY)
    else {
        return;
    };
    let mut guard = match state.lock() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    };
    guard.candidate_paths.push(path.to_path_buf());
}

/// Spec 1961: the function table is read only for the Go crypto cataloger,
/// so only under `--cbom` and when it is not deselected; otherwise the
/// reader's work is unchanged.
pub fn reads_function_tables(
    flags: &waybill_catalog::catalog::flags::FlagState,
    deselected: &std::collections::BTreeSet<waybill_catalog::catalog::CatalogerId>,
) -> bool {
    flags.cbom_requested && !deselected.contains(&ReaderId::GO_CRYPTO)
}

/// Spec 1961: one Go binary's linked public crypto packages, or why its
/// function table was not read.
#[derive(Clone, Debug, PartialEq)]
pub struct LinkedCrypto {
    pub path: PathBuf,
    pub linked: LinkedOutcome,
}

/// Spec 1961: every Go binary's [`LinkedCrypto`], sorted by path. Produced
/// only under `--cbom`, for the Go crypto cataloger.
pub static LINKED_CRYPTO: waybill_catalog::facts::FactDecl<Vec<LinkedCrypto>> =
    waybill_catalog::facts::FactDecl {
        id: "go-binary-linked-crypto",
        rule: waybill_catalog::facts::Rule::KeepFirst,
        to_json: None,
    };

/// Spec 1696: the main modules of the Go binaries read (`read_all` uses
/// them for the source-tree scope hint and the Go main-module set).
pub static MAIN_MODULES: waybill_catalog::facts::FactDecl<std::collections::HashSet<String>> =
    waybill_catalog::facts::FactDecl {
        id: "go-binary-main-modules",
        rule: waybill_catalog::facts::Rule::KeepFirst,
        to_json: None,
    };

/// Spec 1696: this reader as a cataloger. The one way a scan runs it.
///
/// It reads the claimed paths of the catalogers before it (v9 Phase O: a
/// Go toolchain binary an OS package owns ships with unreadable build
/// information, and gets no diagnostic entry) and the pip reader's
/// record owners (spec 1536).
pub struct GoBinaryCataloger;

impl waybill_catalog::catalog::Cataloger for GoBinaryCataloger {
    fn tags(&self) -> &'static [waybill_catalog::catalog::Tag] {
        use waybill_catalog::catalog::Tag::{Ecosystem, Evidence, Tier};
        &[Ecosystem("golang"), Tier("analyzed"), Evidence("binary")]
    }

    fn id(&self) -> waybill_catalog::catalog::CatalogerId {
        ReaderId::GO_BINARY
    }

    fn covers(&self) -> &'static [&'static str] {
        &["golang"]
    }

    fn reads_claims(&self) -> bool {
        true
    }

    fn inputs(&self) -> &'static [waybill_catalog::catalog::inputs::InputDecl] {
        &[waybill_catalog::catalog::inputs::InputDecl { producer: ReaderId::PIP, fact: "pip-record-owners" }]
    }

    fn registration(
        &self,
        _ctx: &waybill_catalog::catalog::CatalogContext<'_>,
    ) -> anyhow::Result<ReaderRegistration> {
        registration()
    }

    fn finalize(
        &self,
        ctx: &waybill_catalog::catalog::CatalogContext<'_>,
        registration: &ReaderRegistration,
    ) -> Result<waybill_catalog::catalog::CatalogOutput, waybill_catalog::catalog::CatalogError> {
        let no_owners = waybill_catalog::record_owners::RecordOwners::default();
        let record_owners = match ctx.inputs.get(&waybill_catalog::record_owners::RECORD_OWNERS) {
            waybill_catalog::catalog::inputs::Input::Present(owners) => owners,
            _ => &no_owners,
        };
        // Spec 1960 (clarification 5): a binary an import claims is not
        // read.
        let mut paths = extract_paths(registration);
        paths.candidate_paths.retain(|p| !ctx.imported_claims.holds(p));
        let crypto = reads_function_tables(&ctx.flags, ctx.deselected);
        let (entries, main_modules, linked) = finalize(
            paths,
            ctx.root,
            &ctx.claims.paths,
            #[cfg(unix)]
            &ctx.claims.inodes,
            record_owners,
            crypto,
        );
        let out = waybill_catalog::catalog::CatalogOutput::from_entries(entries).with_fact(&MAIN_MODULES, main_modules);
        Ok(if crypto { out.with_fact(&LINKED_CRYPTO, linked) } else { out })
    }
}

/// Build the `ReaderRegistration`. Declares `descend_into: [build,
/// dist, out, coverage, venv]` per contract C10 — Go binaries live
/// in these build-output dirs, which the shared walker skips by
/// default. C10 scoping keeps that visibility go_binary-only.
/// Legacy skips NOT in the shared walker default (`_`-prefix,
/// `testdata`, `proc`, `sys`, `go/pkg/mod`) are enforced in-callback
/// via `under_legacy_only_skip_dir`.
fn registration() -> anyhow::Result<ReaderRegistration> {
    // Match every file — Go binaries have no reliable filename
    // pattern (they're identified by size + content magic). Callback
    // does the actual filtering.
    let patterns = globset_from_patterns(&["**/*"])?;
    let descend_into = globset_from_patterns(&[
        "build",
        "dist",
        "out",
        "coverage",
        "venv",
    ])?;
    Ok(ReaderRegistration {
        reader_id: ReaderId::GO_BINARY,
        state: Some(Arc::new(Mutex::new(GoBinaryDiscoveredPaths::default()))),
        patterns,
        on_file: Some(on_go_binary_file),
        on_dir: None,
        descend_into: Some(descend_into.into()),
    })
}

fn extract_paths(reg: &ReaderRegistration) -> GoBinaryDiscoveredPaths {
    let Some(state_arc) = reg.state.as_ref() else {
        return GoBinaryDiscoveredPaths::default();
    };
    let Some(mutex) = state_arc.downcast_ref::<Mutex<GoBinaryDiscoveredPaths>>() else {
        return GoBinaryDiscoveredPaths::default();
    };
    let mut guard = match mutex.lock() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    };
    std::mem::take(&mut *guard)
}

/// Post-pilot entry — runs the `read_binary` probe over each
/// precomputed candidate path with the claimed-paths / claimed-inodes
/// available. Same emission logic as legacy `pub fn read`; only the
/// path-discovery step differs.
pub fn finalize(
    paths: GoBinaryDiscoveredPaths,
    rootfs: &Path,
    claimed_paths: &std::collections::HashSet<std::path::PathBuf>,
    #[cfg(unix)] claimed_inodes: &std::collections::HashSet<(u64, u64)>,
    // Spec 1536 (research R1): a `RECORD`-owned binary keeps today's
    // diagnostic suppression. The binary scan reports it, nested under its
    // package, so a diagnostic would be a second component for one file.
    record_owners: &waybill_catalog::record_owners::RecordOwners,
    // Spec 1961: also read each Go binary's function table.
    crypto: bool,
) -> (
    Vec<PackageDbEntry>,
    std::collections::HashSet<String>,
    Vec<LinkedCrypto>,
) {
    let mut linked_crypto: Vec<LinkedCrypto> = Vec::new();
    let mut out: Vec<PackageDbEntry> = Vec::new();
    let mut seen_purls: std::collections::HashSet<String> =
        std::collections::HashSet::new();
    let mut main_modules: std::collections::HashSet<String> =
        std::collections::HashSet::new();
    // Sort defensively — safe_walk returned OS-natural order; the
    // shared walker sorts per-dir but not cross-dir. Sort so per-
    // binary WARN emission order is stable across pilot vs legacy paths.
    let mut candidate_paths = paths.candidate_paths;
    candidate_paths.sort();

    for path in &candidate_paths {
        let (status, info, linked) = read_binary_and_crypto(path, crypto);
        if let Some(linked) = linked {
            linked_crypto.push(LinkedCrypto { path: path.clone(), linked });
        }
        match status {
            BuildInfoStatus::Ok => {
                if let Some(info) = info {
                    if let Some((ref main_path, _, _)) = info.main_module {
                        main_modules.insert(main_path.clone());
                    }
                    emit_entries_from_info(&info, &mut out, &mut seen_purls);
                }
            }
            BuildInfoStatus::Unsupported | BuildInfoStatus::Missing => {
                let status_value = match status {
                    BuildInfoStatus::Unsupported => waybill_common::types::vocab::BuildinfoStatus::Unsupported,
                    BuildInfoStatus::Missing => waybill_common::types::vocab::BuildinfoStatus::Missing,
                    _ => unreachable!(),
                };
                let status_str = status_value.as_str();
                if waybill_catalog::catalog::is_path_claimed(
                    path,
                    claimed_paths,
                    #[cfg(unix)]
                    claimed_inodes,
                ) || record_owners.owner_of(path).is_some()
                {
                    tracing::debug!(
                        target: "waybill::scan_fs::package_db::go_binary",
                        binary = %path.display(),
                        status = status_str,
                        "go binary is package-claimed — suppressing diagnostic",
                    );
                    continue;
                }
                tracing::warn!(
                    target: "waybill::scan_fs::package_db::go_binary",
                    binary = %path.display(),
                    status = status_str,
                    "go binary has no readable BuildInfo",
                );
                emit_file_level_diagnostic(path, status_value, &mut out);
            }
            BuildInfoStatus::NotGoBinary => {}
        }
    }
    if !out.is_empty() {
        tracing::info!(
            target: "waybill::scan_fs::package_db::go_binary",
            rootfs = %rootfs.display(),
            entries = out.len(),
            main_modules = main_modules.len(),
            "extracted Go binary BuildInfo components",
        );
    } else {
        tracing::debug!(target: "waybill::scan_fs::package_db::go_binary", rootfs = %rootfs.display(), "no Go binaries found");
    }
    (out, main_modules, linked_crypto)
}

/// Legacy public entry — retained per FR-004 coexistence for test
/// callers + direct API consumers. Production path (read_all) uses
/// the shared-walker pilot + `finalize()` above.
#[allow(dead_code)]
pub fn read(
    rootfs: &Path,
    _include_dev: bool,
    claimed_paths: &std::collections::HashSet<std::path::PathBuf>,
    #[cfg(unix)] claimed_inodes: &std::collections::HashSet<(u64, u64)>,
    exclude_set: &waybill_catalog::exclude_path::ExclusionSet,
) -> (
    Vec<PackageDbEntry>,
    std::collections::HashSet<String>,
) {
    // Discover candidate paths via legacy safe_walk (byte-identity
    // shim), then delegate to finalize() for probe + emit.
    let cfg = waybill_catalog::walk::WalkConfig {
        max_depth: MAX_BINARY_WALK_DEPTH,
        should_skip: &|candidate: &Path, _rootfs: &Path| -> bool {
            should_skip_binary_descent(candidate)
        },
        exclude_set,
    };
    let mut candidate_paths: Vec<PathBuf> = Vec::new();
    // T057 (2026-08-23): legacy safe_walk shim retained for test
    // callers. Production path uses `run_shared_walker_pilot` +
    // `finalize()`.
    waybill_catalog::walk::safe_walk(rootfs, &cfg, |path| {
        let Ok(meta) = std::fs::metadata(path) else { return };
        if !meta.is_file() || meta.len() < MIN_BINARY_SIZE_BYTES {
            return;
        }
        if matches!(
            path.extension().and_then(|e| e.to_str()),
            Some("o") | Some("a") | Some("rlib") | Some("rmeta")
        ) {
            return;
        }
        candidate_paths.push(path.to_path_buf());
    });
    let (entries, main_modules, _) = finalize(
        GoBinaryDiscoveredPaths { candidate_paths },
        rootfs,
        claimed_paths,
        #[cfg(unix)]
        claimed_inodes,
        &waybill_catalog::record_owners::RecordOwners::default(),
        false,
    );
    (entries, main_modules)
}

// Go binaries land under bin/, /usr/local/bin/, ~/.local/bin/, or
// container /app/-style paths; 10 levels covers nested-vendor +
// Bazel-output-like trees. Defense-in-depth backstop for the
// canonicalize-keyed visited-set primary mechanism. Per
// milestone-054 FR-003.
const MAX_BINARY_WALK_DEPTH: usize = 10;

fn should_skip_binary_descent(path: &Path) -> bool {
    let Some(name) = path.file_name().and_then(|s| s.to_str()) else {
        return true;
    };
    // Mirror the Go source walker's skip rules (`go help packages`:
    // dot- and underscore-prefixed dirs and the literal `testdata`
    // are reserved/ignored by the go tool). Binaries living under
    // those dirs are fixture artifacts, not runtime artifacts.
    if name.starts_with('.') || name.starts_with('_') {
        return true;
    }
    if matches!(
        name,
        "vendor" | "node_modules" | "target" | "__pycache__" | "proc" | "sys" | "testdata"
    ) {
        return true;
    }
    // Skip the Go module cache for the same reason `golang.rs` does
    // (build-time residue, not runtime artifacts). Go binaries
    // rarely live under `pkg/mod/` in practice — `go install` drops
    // them in `go/bin/` — but we match the source-walker's skip
    // rules to keep the two readers' scope consistent.
    let components: Vec<&str> = path
        .components()
        .filter_map(|c| c.as_os_str().to_str())
        .collect();
    for window in components.windows(3) {
        if window == ["go", "pkg", "mod"] {
            return true;
        }
    }
    false
}

/// Milestone 1378 (#1396) — the modules compiled into one binary, without
/// the binary's own main module.
///
/// For a caller that already has a component for the program and wants only
/// what was linked into it: the nix closure tier, whose member *is* the
/// program and carries a version the BuildInfo `mod` line usually lacks
/// (`(devel)`, because nixpkgs builds from a tarball).
///
/// A wrapper over [`emit_entries_from_info`] rather than a second builder, so
/// the dependency and `stdlib` entries are byte-for-byte what a standalone
/// scan of the same binary emits. The main module is withheld by clearing it
/// on a copy; nothing else about the input changes.
pub fn dependency_entries(info: &GoBinaryInfo) -> Vec<PackageDbEntry> {
    let mut without_main = info.clone();
    without_main.main_module = None;
    let mut out = Vec::new();
    let mut seen = std::collections::HashSet::new();
    emit_entries_from_info(&without_main, &mut out, &mut seen);
    out
}

/// The components read from a Go binary's BuildInfo, appended to `out`.
///
/// Spec 1648 census (FR-005, research R3): each one is reported as
/// `binary_derived_kind` `go-buildinfo`, here where it is created, because
/// none of them carries an evidence kind or `detected_go` to count it by
/// later.
fn emit_entries_from_info(
    info: &GoBinaryInfo,
    out: &mut Vec<PackageDbEntry>,
    seen_purls: &mut std::collections::HashSet<String>,
) {
    let start = out.len();
    emit_entries_from_info_inner(info, out, seen_purls);
    if tracing::enabled!(target: "waybill::version_census", tracing::Level::DEBUG) {
        for e in &out[start..] {
            let j = serde_json::json!({
                "evidence_kind": "go-buildinfo",
                "path": e.source_path,
                "purl": e.purl.as_str(),
                "technique": "package-database",
            });
            tracing::debug!(target: "waybill::version_census", binary_derived_kind = %j);
        }
    }
}

fn emit_entries_from_info_inner(
    info: &GoBinaryInfo,
    out: &mut Vec<PackageDbEntry>,
    seen_purls: &mut std::collections::HashSet<String>,
) {
    let source_path = info.path.to_string_lossy().into_owned();
    // #1157 — the standard library is compiled into every Go binary, at
    // the release that built it, but is not a BuildInfo `dep`. Without
    // this the binary's stdlib vulnerabilities went unreported.
    let stdlib_version = info
        .go_version
        .as_deref()
        .and_then(go_release_version)
        .map(|release| format!("v{release}"));
    let mut main_depends: Vec<String> = info
        .deps
        .iter()
        .map(|(p, _, _)| p.clone())
        .collect();
    if let Some(ref version) = stdlib_version {
        // Name and version: the golang `<name> <version>` key (m233), so a
        // scan holding several stdlib releases links each binary to its own.
        main_depends.push(format!("stdlib {version}"));
    }
    if let Some((ref path, ref version, _)) = info.main_module {
        if let Some(purl) = build_golang_purl(path, version) {
            let key = purl.as_str().to_string();
            if seen_purls.insert(key) {
                out.push(PackageDbEntry {
                    extra_source_paths: Vec::new(),
                    depends_ecosystem: None,
                    build_inclusion: None,
                    purl,
                    name: path.clone(),
                    version: version.clone(),
                    arch: None,
                    source_path: source_path.clone(),
                    depends: main_depends.clone(),
                    maintainer: None,
                    licenses: Vec::new(),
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
                    sbom_tier: Some(waybill_common::types::vocab::SbomTier::Analyzed),
                    shade_relocation: None,
                    // Milestone 025 — main-module entries carry the
                    // VCS state recorded in the binary's BuildInfo.
                    // Dep entries (the for-loop below) intentionally
                    // do NOT carry these annotations: their VCS info
                    // isn't in this binary's BuildInfo (their VCS is
                    // their own go.mod / repo).
                    extra_annotations: build_vcs_annotations(info),
                    binary_role: None,
                });
            }
        }
    }
    for (path, version, _hash) in &info.deps {
        if let Some(purl) = build_golang_purl(path, version) {
            let key = purl.as_str().to_string();
            if seen_purls.insert(key) {
                out.push(PackageDbEntry {
                    extra_source_paths: Vec::new(),
                    depends_ecosystem: None,
                    build_inclusion: None,
                    purl,
                    name: path.clone(),
                    version: version.clone(),
                    arch: None,
                    source_path: source_path.clone(),
                    depends: Vec::new(),
                    maintainer: None,
                    licenses: Vec::new(),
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
                    sbom_tier: Some(waybill_common::types::vocab::SbomTier::Analyzed),
                    shade_relocation: None,
                    extra_annotations: Default::default(),
                    binary_role: None,
                });
            }
        }
    }
    if let Some(version) = stdlib_version {
        if let Some(purl) = build_golang_purl("stdlib", &version) {
            if seen_purls.insert(purl.as_str().to_string()) {
                out.push(PackageDbEntry {
                    extra_source_paths: Vec::new(),
                    depends_ecosystem: None,
                    build_inclusion: None,
                    purl,
                    name: "stdlib".to_string(),
                    version,
                    arch: None,
                    source_path,
                    depends: Vec::new(),
                    maintainer: None,
                    licenses: Vec::new(),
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
                    sbom_tier: Some(waybill_common::types::vocab::SbomTier::Analyzed),
                    shade_relocation: None,
                    extra_annotations: Default::default(),
                    binary_role: None,
                });
            }
        }
    }
}

/// #1157 — the release in a Go version string, as the `stdlib` PURL
/// version takes it (without the `v`). BuildInfo writes `go1.25.7`, or
/// with GOEXPERIMENTs `go1.25.7 X:jsonv2` or `go1.26.4-X:jsonv2`;
/// `$GOROOT/VERSION` starts `go1.26.6`. All give the bare release.
/// `None` for a development build (`devel go1.24-abcdef ...`), which
/// names no release.
pub fn go_release_version(raw: &str) -> Option<String> {
    let rest = raw.trim().strip_prefix("go")?;
    let release = rest
        .split(|c: char| c.is_whitespace() || c == '-')
        .next()?;
    let valid = release.starts_with(|c: char| c.is_ascii_digit())
        && release.chars().all(|c| c.is_ascii_alphanumeric() || c == '.');
    valid.then(|| release.to_string())
}

fn emit_file_level_diagnostic(
    path: &Path,
    status: waybill_common::types::vocab::BuildinfoStatus,
    out: &mut Vec<PackageDbEntry>,
) {
    // File-level diagnostic. We emit a generic-ecosystem PURL so dedup
    // doesn't collapse with a real module coord. The
    // `waybill:buildinfo-status` property is driven off `source_type`
    // here, which the CycloneDX builder already understands.
    let file_name = path
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "unknown".to_string());
    // purl-spec: name segment is percent-encoded. File names may
    // carry `+` or other non-allowed chars.
    let purl_str = format!("pkg:generic/{}", encode_purl_segment(&file_name));
    let Ok(purl) = Purl::new(&purl_str) else {
        return;
    };
    out.push(PackageDbEntry {
        extra_source_paths: Vec::new(),
        depends_ecosystem: None,
        build_inclusion: None,
        purl,
        name: file_name,
        version: "unknown".to_string(),
        arch: None,
        source_path: path.to_string_lossy().into_owned(),
        depends: Vec::new(),
        maintainer: None,
        licenses: Vec::new(),
        lifecycle_scope: None,
        requirement_ranges: Vec::new(),
        source_type: None,
        buildinfo_status: Some(status),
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
        sbom_tier: Some(waybill_common::types::vocab::SbomTier::Analyzed),
        shade_relocation: None,
        extra_annotations: Default::default(),
        binary_role: None,
    });
}

/// Milestone 025: translate the BuildInfo VCS metadata into bag
/// annotations on the main-module Go entry. Each annotation is
/// included only when the source field is `Some`, so binaries built
/// with `-buildvcs=false` (or without enough VCS context for a given
/// key) emit no empty annotations. Returns empty `BTreeMap` when no
/// VCS metadata was recovered.
fn build_vcs_annotations(
    info: &GoBinaryInfo,
) -> std::collections::BTreeMap<String, serde_json::Value> {
    let mut bag = std::collections::BTreeMap::new();
    let Some(ref vcs) = info.vcs else {
        return bag;
    };
    if let Some(ref rev) = vcs.revision {
        bag.insert(
            "waybill:go-vcs-revision".to_string(),
            serde_json::Value::String(rev.clone()),
        );
    }
    if let Some(ref t) = vcs.time {
        bag.insert(
            "waybill:go-vcs-time".to_string(),
            serde_json::Value::String(t.clone()),
        );
    }
    if let Some(modified) = vcs.modified {
        // Match Go's wire convention: literal "true" / "false" string.
        bag.insert(
            "waybill:go-vcs-modified".to_string(),
            serde_json::Value::String(if modified { "true" } else { "false" }.to_string()),
        );
    }
    bag
}

fn build_golang_purl(module: &str, version: &str) -> Option<Purl> {
    // purl-spec § Character encoding: Go versions like
    // `v1.2.3+incompatible` MUST encode `+` → `%2B`.
    let s = format!(
        "pkg:golang/{}@{}",
        encode_purl_segment(module),
        encode_purl_segment(version),
    );
    Purl::new(&s).ok()
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;

    #[test]
    fn s1961_function_tables_are_read_only_for_go_crypto() {
        use waybill_catalog::catalog::flags::FlagState;
        let none = std::collections::BTreeSet::new();
        assert!(!reads_function_tables(&FlagState::DEFAULT, &none), "not without --cbom");
        assert!(reads_function_tables(&FlagState::DEFAULT.with_cbom(true), &none));
        let deselected = [ReaderId::GO_CRYPTO].into();
        assert!(!reads_function_tables(&FlagState::DEFAULT.with_cbom(true), &deselected), "not when go_crypto is deselected");
    }

    /// `memmem` keeps the contract of the naive search it replaced: the
    /// FIRST offset, and `None` for an empty or oversized needle.
    #[test]
    fn memmem_returns_the_first_offset_and_handles_edges() {
        let hay = b"xx\xff Go buildinf:yy\xff Go buildinf:";
        assert_eq!(memmem(hay, BUILDINFO_MAGIC), Some(2));
        assert_eq!(memmem(b"no marker here", BUILDINFO_MAGIC), None);
        assert_eq!(memmem(hay, b""), None);
        assert_eq!(memmem(b"ab", b"abc"), None);
        assert_eq!(memmem(b"abc", b"abc"), Some(0));
        // Across a large haystack, the same answer as the old search.
        let mut big = vec![0u8; 1 << 20];
        big[700_000..700_000 + BUILDINFO_MAGIC.len()].copy_from_slice(BUILDINFO_MAGIC);
        let naive = big
            .windows(BUILDINFO_MAGIC.len())
            .position(|w| w == BUILDINFO_MAGIC);
        assert_eq!(memmem(&big, BUILDINFO_MAGIC), naive);
        assert_eq!(naive, Some(700_000));
    }

    fn encode_uvarint(mut v: u64) -> Vec<u8> {
        let mut out = Vec::new();
        while v >= 0x80 {
            out.push(((v as u8) & 0x7f) | 0x80);
            v >>= 7;
        }
        out.push(v as u8);
        out
    }

    /// Padding buffer that satisfies the issue-#781 magic-byte
    /// prefilter — synthetic Go-binary fixtures need to start with
    /// ELF magic since real Go binaries always do.
    fn synth_padding(size: usize) -> Vec<u8> {
        let mut v = vec![0u8; size];
        v[..4].copy_from_slice(b"\x7fELF");
        v
    }

    fn build_inline_buildinfo(mod_info: &str, build_info: &str) -> Vec<u8> {
        // Order matches Go's debug/buildinfo: first string is the
        // version / build-settings blob, second is the mod info block.
        let mut blob: Vec<u8> = Vec::new();
        blob.extend_from_slice(BUILDINFO_MAGIC);
        blob.push(8); // pointer size (8 = 64-bit)
        blob.push(0x2); // inline format flag
        blob.extend_from_slice(&[0u8; 16]); // padding to 32 bytes
        let build_bytes = build_info.as_bytes();
        blob.extend(encode_uvarint(build_bytes.len() as u64));
        blob.extend_from_slice(build_bytes);
        let mod_bytes = mod_info.as_bytes();
        blob.extend(encode_uvarint(mod_bytes.len() as u64));
        blob.extend_from_slice(mod_bytes);
        blob
    }

    // --- uvarint -----------------------------------------------------------

    #[test]
    fn uvarint_zero() {
        assert_eq!(read_uvarint(&[0]).unwrap().0, 0);
    }

    #[test]
    fn uvarint_round_trip() {
        for v in [1u64, 127, 128, 300, 16384, 1_000_000] {
            let enc = encode_uvarint(v);
            let (dec, _) = read_uvarint(&enc).unwrap();
            assert_eq!(dec, v, "round-trip failed for {v}");
        }
    }

    #[test]
    fn uvarint_rejects_runaway() {
        let bad = vec![0xffu8; 10]; // 10 continuation bytes — past the 9-byte limit
        assert!(read_uvarint(&bad).is_err());
    }

    // --- decode_buildinfo --------------------------------------------------

    #[test]
    fn decodes_inline_buildinfo_three_deps() {
        let mod_info = "path\texample.com/app\n\
                        mod\texample.com/app\tv0.0.0\t\n\
                        dep\tgithub.com/spf13/cobra\tv1.7.0\th1:abc=\n\
                        dep\tgithub.com/sirupsen/logrus\tv1.9.0\th1:def=\n\
                        dep\tgopkg.in/yaml.v3\tv3.0.1\th1:xyz=\n";
        // vers string is just the Go version (optionally followed by
        // LF-separated build-setting lines).
        let build_info = "go1.22.1";
        let blob = build_inline_buildinfo(mod_info, build_info);
        let info = decode_buildinfo(&blob, 0).expect("decode");
        assert_eq!(info.main_package.as_deref(), Some("example.com/app"));
        assert_eq!(
            info.main_module.as_ref().map(|(p, _, _)| p.as_str()),
            Some("example.com/app")
        );
        assert_eq!(info.deps.len(), 3);
        assert_eq!(info.go_version.as_deref(), Some("go1.22.1"));
    }

    #[test]
    fn decodes_empty_deps() {
        let mod_info = "path\tstandalone\nmod\tstandalone\tv0.0.0\t\n";
        let build_info = "";
        let blob = build_inline_buildinfo(mod_info, build_info);
        let info = decode_buildinfo(&blob, 0).expect("decode");
        assert_eq!(info.deps.len(), 0);
    }

    #[test]
    fn truncated_blob_returns_err() {
        let mut blob = build_inline_buildinfo("path\tx\n", "");
        blob.truncate(20);
        assert!(matches!(
            decode_buildinfo(&blob, 0),
            Err(GoBinaryError::MalformedPayload)
        ));
    }

    #[test]
    fn pre_1_18_pointer_format_flagged_as_unsupported() {
        let mut blob: Vec<u8> = Vec::new();
        blob.extend_from_slice(BUILDINFO_MAGIC);
        blob.push(8);
        blob.push(0x0); // no inline flag
        blob.extend_from_slice(&[0u8; 16]);
        blob.extend_from_slice(&[0u8; 16]); // two 8-byte pointers
        assert!(matches!(
            decode_buildinfo(&blob, 0),
            Err(GoBinaryError::LegacyPointerFormat)
        ));
    }

    #[test]
    fn replace_directive_overrides_last_dep() {
        let mod_info = "path\tx\n\
                        mod\tx\tv0.0.0\t\n\
                        dep\tgithub.com/old/lib\tv1.0.0\th1:a=\n\
                        =>\tgithub.com/new/lib\tv2.0.0\th1:b=\n";
        let blob = build_inline_buildinfo(mod_info, "");
        let info = decode_buildinfo(&blob, 0).expect("decode");
        assert_eq!(info.deps.len(), 1);
        assert_eq!(info.deps[0].0, "github.com/new/lib");
        assert_eq!(info.deps[0].1, "v2.0.0");
    }

    // --- milestone 025: VCS metadata extraction ----------------------------

    #[test]
    fn parses_all_three_vcs_keys() {
        // Realistic build_info blob: Go version + system + revision +
        // time + modified.
        let mod_info = "path\texample.com/app\nmod\texample.com/app\tv0.0.0\t\n";
        let build_info = "go1.22.1\n\
                          vcs\tgit\n\
                          vcs.revision\tdeadbeef0123456789abcdef0123456789abcdef\n\
                          vcs.time\t2026-04-26T12:00:00Z\n\
                          vcs.modified\tfalse";
        let blob = build_inline_buildinfo(mod_info, build_info);
        let info = decode_buildinfo(&blob, 0).expect("decode");
        let vcs = info.vcs.expect("vcs metadata extracted");
        assert_eq!(
            vcs.revision.as_deref(),
            Some("deadbeef0123456789abcdef0123456789abcdef")
        );
        assert_eq!(vcs.time.as_deref(), Some("2026-04-26T12:00:00Z"));
        assert_eq!(vcs.modified, Some(false));
        // Go version still parses.
        assert_eq!(info.go_version.as_deref(), Some("go1.22.1"));
    }

    #[test]
    fn parses_only_revision_other_keys_absent() {
        // Build_info with vcs.revision only (some Go toolchain modes
        // omit time/modified when emitter can't determine them).
        let mod_info = "path\tx\nmod\tx\tv0.0.0\t\n";
        let build_info = "go1.22.1\nvcs.revision\tabc123";
        let blob = build_inline_buildinfo(mod_info, build_info);
        let info = decode_buildinfo(&blob, 0).expect("decode");
        let vcs = info.vcs.expect("partial vcs metadata still surfaces");
        assert_eq!(vcs.revision.as_deref(), Some("abc123"));
        assert_eq!(vcs.time, None);
        assert_eq!(vcs.modified, None);
    }

    #[test]
    fn no_vcs_keys_yields_none_vcs() {
        // Build_info with only the Go version — binary built with
        // -buildvcs=false (or outside a VCS worktree).
        let mod_info = "path\tx\nmod\tx\tv0.0.0\t\n";
        let build_info = "go1.22.1";
        let blob = build_inline_buildinfo(mod_info, build_info);
        let info = decode_buildinfo(&blob, 0).expect("decode");
        assert!(info.vcs.is_none(), "no vcs.* keys → vcs field is None");
        assert_eq!(info.go_version.as_deref(), Some("go1.22.1"));
    }

    #[test]
    fn vcs_modified_dirty_tree_parses_true() {
        // Confirms dirty-tree flag round-trips correctly.
        let mod_info = "path\tx\nmod\tx\tv0.0.0\t\n";
        let build_info = "go1.22.1\nvcs.modified\ttrue";
        let blob = build_inline_buildinfo(mod_info, build_info);
        let info = decode_buildinfo(&blob, 0).expect("decode");
        let vcs = info.vcs.expect("vcs metadata present");
        assert_eq!(vcs.modified, Some(true));
    }

    // --- detect / read_binary ----------------------------------------------

    #[test]
    fn detect_on_non_binary_returns_not_go() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("hello.sh");
        // Above the 1 KB minimum so it gets probed.
        std::fs::write(&p, vec![b'a'; 2048]).unwrap();
        assert_eq!(detect_is_go(&p), DetectResult::NotGoBinary);
    }

    /// Counts the bytes handed out, `chunk` at most per `read`.
    struct Counting<'a> {
        data: &'a [u8],
        pos: usize,
        chunk: usize,
        handed: usize,
    }

    impl std::io::Read for Counting<'_> {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            let n = buf.len().min(self.chunk).min(self.data.len().saturating_sub(self.pos));
            buf[..n].copy_from_slice(&self.data[self.pos..self.pos + n]);
            self.pos += n;
            self.handed += n;
            Ok(n)
        }
    }

    impl std::io::Seek for Counting<'_> {
        fn seek(&mut self, to: std::io::SeekFrom) -> std::io::Result<u64> {
            let base = match to {
                std::io::SeekFrom::Start(n) => return Ok({ self.pos = n as usize; n }),
                std::io::SeekFrom::End(d) => self.data.len() as i64 + d,
                std::io::SeekFrom::Current(d) => self.pos as i64 + d,
            };
            self.pos = base.max(0) as usize;
            Ok(self.pos as u64)
        }
    }

    fn counting(data: &[u8], chunk: usize) -> Counting<'_> {
        Counting { data, pos: 0, chunk, handed: 0 }
    }

    #[test]
    fn s1608_a_non_binary_is_not_read_past_its_magic() {
        let text = vec![b'a'; 8 * 1024 * 1024];
        let mut r = counting(&text, usize::MAX);
        assert!(read_if_maybe_go(&mut r, text.len() as u64).unwrap().is_none());
        assert_eq!(r.handed, 4);
    }

    #[test]
    fn s1608_a_binary_shape_is_read_whole_even_one_byte_at_a_time() {
        let mut bin = synth_padding(4096);
        bin.extend_from_slice(&build_inline_buildinfo("path\tx\nmod\tx\tv0.0.0\t\n", ""));
        for chunk in [1, 3, usize::MAX] {
            let mut r = counting(&bin, chunk);
            let got = read_if_maybe_go(&mut r, bin.len() as u64).unwrap().expect("binary shape");
            assert_eq!(got, bin, "chunk {chunk}");
            assert!(matches!(detect_is_go_bytes(&got), DetectResult::Found { .. }));
        }
        let mut pe = b"MZ".to_vec();
        pe.extend(vec![0u8; 2048]);
        let mut r = counting(&pe, 1);
        assert_eq!(read_if_maybe_go(&mut r, pe.len() as u64).unwrap(), Some(pe.clone()));
    }

    #[test]
    fn s1608_a_file_shorter_than_the_magic_is_not_a_binary() {
        let mut r = counting(b"\x7fE", usize::MAX);
        assert!(read_if_maybe_go(&mut r, 2).unwrap().is_none());
    }

    use waybill_catalog::fixtures::elf_with_section;

    /// `elf_with_section` with `extra` zero bytes appended, so the file is
    /// far larger than its header and section table.
    fn big(mut elf: Vec<u8>, extra: usize) -> Vec<u8> {
        elf.extend(std::iter::repeat_n(0u8, extra));
        elf
    }

    #[test]
    fn s1611_an_elf_without_a_go_section_is_ruled_out_from_its_section_table() {
        let elf = big(elf_with_section(".text", &[0x90; 64]), 8 * 1024 * 1024);
        assert_eq!(section_verdict(counting(&elf, usize::MAX)), SectionVerdict::NoGoSection);
        let mut r = counting(&elf, usize::MAX);
        assert!(read_if_maybe_go(&mut r, elf.len() as u64).unwrap().is_none());
        assert!(r.handed < 16 * 1024, "read {} of {} bytes", r.handed, elf.len());
    }

    #[test]
    fn s1611_an_elf_with_a_go_section_is_read_whole_and_found() {
        let blob = build_inline_buildinfo("path\tx\nmod\tx\tv0.0.0\t\n", "");
        let elf = big(elf_with_section(".go.buildinfo", &blob), 64 * 1024);
        assert_eq!(section_verdict(counting(&elf, usize::MAX)), SectionVerdict::Unknown);
        let got = read_if_maybe_go(counting(&elf, usize::MAX), elf.len() as u64).unwrap().expect("read whole");
        assert_eq!(got, elf);
        assert!(matches!(detect_is_go_bytes(&got), DetectResult::Found { .. }));
    }

    /// Stripped section headers: Go's own reader falls back to the first
    /// writable segment, so the magic search must still run.
    #[test]
    fn s1611_an_elf_with_no_section_table_falls_back_to_the_whole_file() {
        let blob = build_inline_buildinfo("path\tx\nmod\tx\tv0.0.0\t\n", "");
        let mut elf = elf_with_section(".data", &blob);
        elf[40..48].copy_from_slice(&0u64.to_le_bytes()); // e_shoff
        elf[60..62].copy_from_slice(&0u16.to_le_bytes()); // e_shnum
        elf[62..64].copy_from_slice(&0u16.to_le_bytes()); // e_shstrndx
        assert_eq!(section_verdict(counting(&elf, usize::MAX)), SectionVerdict::Unknown);
        let got = read_if_maybe_go(counting(&elf, usize::MAX), elf.len() as u64).unwrap().expect("read whole");
        assert!(matches!(detect_is_go_bytes(&got), DetectResult::Found { .. }));
    }

    /// A minimal PE32+ whose headers parse, with one `.text` section and no
    /// Go section.
    fn pe_with_text_section(total: usize) -> Vec<u8> {
        let mut f = vec![0u8; total];
        f[0..2].copy_from_slice(b"MZ");
        f[0x3c..0x40].copy_from_slice(&0x80u32.to_le_bytes()); // e_lfanew
        let nt = 0x80;
        f[nt..nt + 4].copy_from_slice(b"PE\0\0");
        let fh = nt + 4;
        f[fh..fh + 2].copy_from_slice(&0x8664u16.to_le_bytes()); // AMD64
        f[fh + 2..fh + 4].copy_from_slice(&1u16.to_le_bytes()); // sections
        f[fh + 16..fh + 18].copy_from_slice(&240u16.to_le_bytes()); // optional header size
        f[fh + 18..fh + 20].copy_from_slice(&0x22u16.to_le_bytes()); // executable, large-address-aware
        let oh = fh + 20;
        f[oh..oh + 2].copy_from_slice(&0x20bu16.to_le_bytes()); // PE32+
        f[oh + 32..oh + 36].copy_from_slice(&0x1000u32.to_le_bytes()); // section alignment
        f[oh + 36..oh + 40].copy_from_slice(&0x200u32.to_le_bytes()); // file alignment
        f[oh + 56..oh + 60].copy_from_slice(&0x2000u32.to_le_bytes()); // size of image
        f[oh + 60..oh + 64].copy_from_slice(&0x200u32.to_le_bytes()); // size of headers
        f[oh + 108..oh + 112].copy_from_slice(&16u32.to_le_bytes()); // data directories
        let sh = oh + 240;
        f[sh..sh + 5].copy_from_slice(b".text");
        f[sh + 8..sh + 12].copy_from_slice(&0x200u32.to_le_bytes()); // virtual size
        f[sh + 12..sh + 16].copy_from_slice(&0x1000u32.to_le_bytes()); // virtual address
        f[sh + 16..sh + 20].copy_from_slice(&0x200u32.to_le_bytes()); // raw size
        f[sh + 20..sh + 24].copy_from_slice(&0x200u32.to_le_bytes()); // raw offset
        f[sh + 36..sh + 40].copy_from_slice(&0x6000_0020u32.to_le_bytes()); // code, read, execute
        f
    }

    /// Go's PE BuildInfo has no named section (`debug/buildinfo` searches
    /// the data section), so a PE whose sections parse is still read whole.
    #[test]
    fn s1611_a_pe_is_never_ruled_out_by_its_sections() {
        let pe = pe_with_text_section(8192);
        let names: Vec<String> = object::File::parse(&*pe)
            .expect("the fixture parses as PE")
            .sections()
            .filter_map(|s| s.name().ok().map(str::to_string))
            .collect();
        assert_eq!(names, [".text"], "fixture must parse, or this test exercises nothing");
        assert_eq!(section_verdict(counting(&pe, usize::MAX)), SectionVerdict::Unknown);
        assert_eq!(read_if_maybe_go(counting(&pe, usize::MAX), pe.len() as u64).unwrap(), Some(pe.clone()));
    }

    #[test]
    fn detect_on_synthetic_go_binary_finds_offset() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("synth");
        let mut bin = synth_padding(4096);
        let blob = build_inline_buildinfo("path\tx\nmod\tx\tv0.0.0\t\n", "");
        bin.extend_from_slice(&blob);
        std::fs::write(&p, &bin).unwrap();
        match detect_is_go(&p) {
            DetectResult::Found { .. } => (),
            other => panic!("expected Found, got {other:?}"),
        }
    }

    #[test]
    fn read_binary_on_synthetic_file_emits_main_and_deps() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("hello");
        let mut bin = synth_padding(4096);
        let mod_info = "path\texample.com/hello\n\
                        mod\texample.com/hello\tv0.0.0\t\n\
                        dep\tgithub.com/a/b\tv1.2.3\th1:hash=\n";
        bin.extend_from_slice(&build_inline_buildinfo(mod_info, ""));
        std::fs::write(&p, &bin).unwrap();
        let (status, info) = read_binary(&p);
        assert_eq!(status, BuildInfoStatus::Ok);
        let info = info.unwrap();
        assert_eq!(info.deps.len(), 1);
        assert_eq!(info.deps[0].0, "github.com/a/b");
    }

    #[test]
    fn go_release_version_strips_prefix_and_experiments() {
        for (raw, want) in [
            ("go1.22.1", Some("1.22.1")),
            ("go1.25.7 X:jsonv2", Some("1.25.7")),
            ("go1.26.4-X:jsonv2", Some("1.26.4")),
            ("go1.23rc1", Some("1.23rc1")),
            ("devel go1.24-abcdef Tue Jan 1", None),
            ("go", None),
            ("", None),
        ] {
            assert_eq!(go_release_version(raw).as_deref(), want, "{raw:?}");
        }
    }

    fn info_with(go_version: &str, main_module: bool) -> GoBinaryInfo {
        GoBinaryInfo {
            path: PathBuf::from("/usr/local/bin/app"),
            main_package: None,
            main_module: main_module
                .then(|| ("example.com/app".to_string(), "v1.0.0".to_string(), None)),
            deps: vec![("github.com/a/b".to_string(), "v1.2.3".to_string(), None)],
            go_version: Some(go_version.to_string()),
            vcs: None,
        }
    }

    /// #1157 — the standard library a binary was built with is a
    /// component, and the binary's main module depends on it.
    #[test]
    fn binary_emits_its_stdlib_and_links_it() {
        let mut out = Vec::new();
        emit_entries_from_info(&info_with("go1.25.7 X:jsonv2", true), &mut out, &mut Default::default());
        let stdlib = out
            .iter()
            .find(|e| e.name == "stdlib")
            .expect("stdlib emitted");
        assert_eq!(stdlib.purl.as_str(), "pkg:golang/stdlib@v1.25.7");
        assert_eq!(stdlib.sbom_tier, Some(waybill_common::types::vocab::SbomTier::Analyzed));
        let main = out.iter().find(|e| e.name == "example.com/app").unwrap();
        assert!(main.depends.contains(&"stdlib v1.25.7".to_string()), "{:?}", main.depends);
    }

    /// A binary without a main module (the toolchain's own `go`,
    /// `compile`, ...) still carries its stdlib, once per release.
    #[test]
    fn stdlib_is_emitted_once_per_release_without_a_main_module() {
        let mut out = Vec::new();
        let mut seen = Default::default();
        for _ in 0..2 {
            emit_entries_from_info(&info_with("go1.27.1", false), &mut out, &mut seen);
        }
        let stdlib: Vec<&str> = out
            .iter()
            .filter(|e| e.name == "stdlib")
            .map(|e| e.purl.as_str())
            .collect();
        assert_eq!(stdlib, vec!["pkg:golang/stdlib@v1.27.1"]);
    }

    #[test]
    fn read_rootfs_with_one_go_binary_and_one_noise_file() {
        let dir = tempfile::tempdir().unwrap();
        let go_bin = dir.path().join("app");
        let mut bin = synth_padding(4096);
        bin.extend_from_slice(&build_inline_buildinfo(
            "path\texample.com/app\nmod\texample.com/app\tv0.0.0\t\ndep\tgh/x/y\tv1\tok=\n",
            "",
        ));
        std::fs::write(&go_bin, &bin).unwrap();

        let noise = dir.path().join("README.txt");
        std::fs::write(&noise, vec![b'n'; 4096]).unwrap();

        let (entries, _) = read(
            dir.path(),
            false,
            &std::collections::HashSet::new(),
            #[cfg(unix)]
            &std::collections::HashSet::new(),
            &Default::default(),
        );
        assert!(entries.iter().any(|e| e.name == "example.com/app"));
        assert!(entries.iter().any(|e| e.name == "gh/x/y"));
        assert!(entries.iter().all(|e| e.source_type.as_deref() != Some("go-buildinfo-missing")));
    }

    #[test]
    fn build_intermediate_extensions_are_not_probed() {
        // A file whose bytes look exactly like a Go binary but whose
        // extension marks it as a compiler/linker intermediate must be
        // skipped by the walker — Go binaries never ship as
        // .o/.a/.rlib/.rmeta, and probing them dominated scan time on
        // large build trees.
        let dir = tempfile::tempdir().unwrap();
        let mut bin = synth_padding(4096);
        bin.extend_from_slice(&build_inline_buildinfo(
            "path\texample.com/fake\nmod\texample.com/fake\tv0.0.0\t\n",
            "",
        ));
        for name in ["fake.o", "fake.a", "fake.rlib", "fake.rmeta"] {
            std::fs::write(dir.path().join(name), &bin).unwrap();
        }

        let (entries, _) = read(
            dir.path(),
            false,
            &std::collections::HashSet::new(),
            #[cfg(unix)]
            &std::collections::HashSet::new(),
            &Default::default(),
        );
        assert!(entries.is_empty(), "intermediates must not emit entries: {entries:?}");
    }

    #[test]
    fn pre_1_18_binary_emits_diagnostic_entry() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("legacy");
        let mut bin = synth_padding(4096);
        // Legacy pointer-format header.
        let mut blob: Vec<u8> = Vec::new();
        blob.extend_from_slice(BUILDINFO_MAGIC);
        blob.push(8);
        blob.push(0x0);
        blob.extend_from_slice(&[0u8; 30]);
        bin.extend_from_slice(&blob);
        std::fs::write(&p, &bin).unwrap();
        let (entries, _) = read(
            dir.path(),
            false,
            &std::collections::HashSet::new(),
            #[cfg(unix)]
            &std::collections::HashSet::new(),
            &Default::default(),
        );
        assert!(entries
            .iter()
            .any(|e| e.buildinfo_status == Some(waybill_common::types::vocab::BuildinfoStatus::Unsupported)));
    }

    /// v9 Phase O — a Go binary with unsupported BuildInfo MUST NOT
    /// emit a diagnostic when its path is in the shared claim set
    /// (simulating an rpm-owned Go toolchain tool on Fedora). The
    /// corresponding unclaimed control case still emits the
    /// diagnostic to confirm the claim check is the sole reason for
    /// suppression.
    #[test]
    fn claimed_unsupported_binary_suppresses_diagnostic() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("link");
        // Build a synthetic Go binary with legacy pointer-format
        // BuildInfo — triggers BuildInfoStatus::Unsupported.
        let mut bin = synth_padding(4096);
        let mut blob: Vec<u8> = Vec::new();
        blob.extend_from_slice(BUILDINFO_MAGIC);
        blob.push(8);
        blob.push(0x0);
        blob.extend_from_slice(&[0u8; 30]);
        bin.extend_from_slice(&blob);
        std::fs::write(&p, &bin).unwrap();

        // Unclaimed: diagnostic emits.
        let (unclaimed, _) = read(
            dir.path(),
            false,
            &std::collections::HashSet::new(),
            #[cfg(unix)]
            &std::collections::HashSet::new(),
            &Default::default(),
        );
        assert!(
            unclaimed
                .iter()
                .any(|e| e.buildinfo_status == Some(waybill_common::types::vocab::BuildinfoStatus::Unsupported)),
            "unclaimed binary should still emit the diagnostic (control)"
        );

        // Claimed: diagnostic suppressed.
        let mut claimed: std::collections::HashSet<std::path::PathBuf> =
            std::collections::HashSet::new();
        claimed.insert(p.clone());
        #[cfg(unix)]
        let claimed_inodes: std::collections::HashSet<(u64, u64)> =
            std::collections::HashSet::new();
        let (claimed_entries, _) = read(
            dir.path(),
            false,
            &claimed,
            #[cfg(unix)]
            &claimed_inodes,
            &Default::default(),
        );
        assert!(
            !claimed_entries
                .iter()
                .any(|e| e.buildinfo_status == Some(waybill_common::types::vocab::BuildinfoStatus::Unsupported)),
            "claimed binary must NOT emit a diagnostic"
        );
    }

    /// Milestone 054 SC-002 + FR-009: walker terminates promptly on
    /// a synthesized minimal symlink-loop fixture instead of hanging.
    ///
    /// Milestone 100: `#[cfg(unix)]` — POSIX-only symlink API.
    #[cfg(unix)]
    #[test]
    fn walks_symlink_loop_without_hanging() {
        let tmp = tempfile::tempdir().unwrap();
        let loop_dir = tmp.path().join("loop");
        std::fs::create_dir_all(&loop_dir).unwrap();
        std::os::unix::fs::symlink(&loop_dir, loop_dir.join("link")).unwrap();
        let claimed_paths: std::collections::HashSet<std::path::PathBuf> =
            std::collections::HashSet::new();
        #[cfg(unix)]
        let claimed_inodes: std::collections::HashSet<(u64, u64)> =
            std::collections::HashSet::new();
        let (entries, _main) = read(
            tmp.path(),
            false,
            &claimed_paths,
            #[cfg(unix)]
            &claimed_inodes,
            &Default::default(),
        );
        // No binaries in the synthesized fixture; the test only
        // asserts the call returned (didn't hang).
        assert!(entries.is_empty());
    }

    // ----------------------------------------------------------------
    // Issue #781 — magic-byte prefilter. `detect_is_go_bytes` used to
    // memmem over the entire file on every non-binary; the prefilter
    // short-circuits on files whose first bytes can't possibly be a
    // Go binary (ELF/Mach-O/PE only).
    // ----------------------------------------------------------------

    #[test]
    fn prefilter_rejects_shell_script() {
        // A shell script padded above the 1KB size gate — pre-#781
        // this triggered a whole-file memmem for the BuildInfo magic.
        let mut bytes = b"#!/bin/sh\necho hello\n".to_vec();
        bytes.resize(4096, b' ');
        assert_eq!(detect_is_go_bytes(&bytes), DetectResult::NotGoBinary);
    }

    #[test]
    fn prefilter_rejects_json() {
        let mut bytes = br#"{"name": "waybill"}"#.to_vec();
        bytes.resize(4096, b' ');
        assert_eq!(detect_is_go_bytes(&bytes), DetectResult::NotGoBinary);
    }

    #[test]
    fn prefilter_rejects_source_code_with_embedded_magic() {
        // Regression guard — the whole point of the prefilter is that
        // a source file that HAPPENS to contain `\xff Go buildinf:` as
        // a literal (e.g., a Go source string constant or an SBOM
        // referencing another Go binary) doesn't get misidentified as
        // a Go binary itself. Pre-#781 this would return Found.
        let mut bytes = b"# python\n".to_vec();
        bytes.extend_from_slice(BUILDINFO_MAGIC);
        bytes.resize(4096, b' ');
        assert_eq!(detect_is_go_bytes(&bytes), DetectResult::NotGoBinary);
    }

    #[test]
    fn prefilter_admits_elf_shape() {
        // Synthetic ELF-shaped fixture with a valid BuildInfo blob.
        // The prefilter must let ELF-magic buffers proceed to tier 2.
        let mut bin = synth_padding(4096);
        bin.extend_from_slice(&build_inline_buildinfo(
            "path\tx\nmod\tx\tv0.0.0\t\n",
            "",
        ));
        match detect_is_go_bytes(&bin) {
            DetectResult::Found { .. } => (),
            other => panic!("ELF-shaped fixture must reach tier 2, got {other:?}"),
        }
    }

    #[test]
    fn prefilter_admits_macho_shape() {
        // Mach-O 64-le magic. Any of the four Mach-O magics is fine —
        // this test only proves the prefilter admits the shape.
        let mut bin = vec![0u8; 4096];
        bin[..4].copy_from_slice(&[0xCF, 0xFA, 0xED, 0xFE]);
        bin.extend_from_slice(&build_inline_buildinfo(
            "path\tx\nmod\tx\tv0.0.0\t\n",
            "",
        ));
        match detect_is_go_bytes(&bin) {
            DetectResult::Found { .. } => (),
            other => panic!("Mach-O-shaped fixture must reach tier 2, got {other:?}"),
        }
    }

    #[test]
    fn prefilter_admits_pe_shape() {
        // `MZ` — DOS executable stub, PE's outer envelope. Real Go
        // binaries on Windows carry it.
        let mut bin = vec![0u8; 4096];
        bin[..2].copy_from_slice(b"MZ");
        bin.extend_from_slice(&build_inline_buildinfo(
            "path\tx\nmod\tx\tv0.0.0\t\n",
            "",
        ));
        match detect_is_go_bytes(&bin) {
            DetectResult::Found { .. } => (),
            other => panic!("PE-shaped fixture must reach tier 2, got {other:?}"),
        }
    }
}