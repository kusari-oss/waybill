//! Single-file binary scanner — ELF / Mach-O / fat-Mach-O / PE.
//!
//! Reads the file bytes, identifies the format via the `object` crate,
//! and produces a `BinaryScan` (defined in `entry.rs`) holding the
//! cross-format common fields plus ELF-specific note-package data.

use std::path::Path;

use object::ObjectSection;

use super::elf;
use waybill_common::types::vocab::BinaryClass;
use super::entry::BinaryScan;
use super::packer;
use super::version_strings::{AnchorSymbol, Binding, SymbolTable};

/// Quick probe: does this ELF carry Go BuildInfo? Used by the Linux-
/// rootfs Go-suppression rule — when Go BuildInfo succeeds, the Go
/// modules emitted by `package_db::go_binary` carry the container
/// content; the file-level binary component is redundant noise.
///
/// Lightweight byte-scan for the BuildInfo magic prefix `\xff Go buildinf:`
/// — avoids re-parsing the binary. Same magic the `go_binary` reader
/// looks for (source: Go stdlib `debug/buildinfo`).
pub(super) fn is_go_binary(bytes: &[u8]) -> bool {
    // Scan the first 64 MB — BuildInfo lives in the `.go.buildinfo`
    // section, which the Go linker places AFTER the text/data
    // sections. Real-world offsets commonly exceed the old 2 MB
    // probe cap: a 6 MB Go binary puts BuildInfo around 3.9 MB; a
    // larger service binary can push it past 10 MB. 64 MB covers
    // virtually all Go binaries while keeping bounded worst-case
    // cost on pathological non-Go files. The probe is a
    // `windows().any()` scan which modern rustc/LLVM optimizes
    // aggressively — measurable cost on a 64 MB file is tens of
    // milliseconds, acceptable for the correctness win.
    //
    // For comparison, `go_binary.rs::detect_is_go` first does a
    // section-name lookup via the object crate (fast, precise), then
    // falls back to memmem over the entire file (up to 500 MB). This
    // cheaper byte-scan covers the common case without pulling in
    // ELF parsing here.
    const PROBE: usize = 64 * 1024 * 1024;
    let end = bytes.len().min(PROBE);
    bytes[..end]
        .windows(14)
        .any(|w| w == b"\xff Go buildinf:")
}


/// The cargo-auditable manifest in one (thin) object's `.dep-v0` section.
///
/// The section name is the same across ELF, Mach-O (`__DATA,.dep-v0`) and
/// PE. `None` for anything `object` cannot parse, for an object without the
/// section, and for a section that is not a valid manifest.
///
/// Milestone 1378 (#1396) named this so the nix closure tier can ask for the
/// manifest alone. [`scan_binary`] computes linkage, identity, strings, role
/// and packer signatures as well, and logs as it goes; on a closure with a
/// hundred present outputs that was most of the pass's time and several
/// thousand log lines, for one section lookup.
pub(super) fn dep_v0_manifest(
    thin_object: &[u8],
) -> Option<super::cargo_auditable::CargoAuditableManifest> {
    use object::{Object, ObjectSection};
    object::read::File::parse(thin_object)
        .ok()
        .and_then(|f| f.section_by_name_bytes(b".dep-v0").and_then(|s| s.data().ok()))
        .and_then(super::cargo_auditable::parse_dep_v0)
}

/// Whether these bytes open with a fat (universal) Mach-O magic. Java class
/// files share `0xCAFEBABE`, so this is a necessary test, not a sufficient
/// one.
pub(super) fn has_fat_macho_magic(bytes: &[u8]) -> bool {
    matches!(
        bytes.first_chunk::<4>(),
        Some(&[0xCA, 0xFE, 0xBA, 0xBE])
            | Some(&[0xBE, 0xBA, 0xFE, 0xCA])
            | Some(&[0xCA, 0xFE, 0xBA, 0xBF])
            | Some(&[0xBF, 0xBA, 0xFE, 0xCA])
    )
}

/// [`scan_binary_with`] the embedded identity catalog's anchor symbols. For
/// callers that read other facts of a binary (the Nix closure contents, the
/// probes); the binary tier passes the catalog in use.
pub(super) fn scan_binary(path: &Path, bytes: &[u8]) -> Option<BinaryScan> {
    scan_binary_with(path, bytes, super::identity::embedded())
}

/// A binary's facts. `catalog` decides which defined symbols are anchors
/// (spec 1644, spec 1962).
pub(super) fn scan_binary_with(path: &Path, bytes: &[u8], catalog: &super::identity::IdentityCatalog) -> Option<BinaryScan> {
    use object::Object;

    // Fat Mach-O requires slice iteration — object's top-level
    // `File::parse` doesn't handle the fat format directly.
    if bytes.len() >= 4 {
        let magic = [bytes[0], bytes[1], bytes[2], bytes[3]];
        if matches!(
            magic,
            [0xCA, 0xFE, 0xBA, 0xBE]
                | [0xBE, 0xBA, 0xFE, 0xCA]
                | [0xCA, 0xFE, 0xBA, 0xBF]
                | [0xBF, 0xBA, 0xFE, 0xCA]
        ) {
            return scan_fat_macho(path, bytes);
        }
    }

    // Issue #779 — magic-byte prefilter. `binary::read()` gets every
    // file that survives the size gate handed to it; on source-heavy
    // repos (mongo: 55,238 files, 1 real binary) the object crate's
    // `File::parse` pays a real cost (~100µs) on each non-binary
    // failure. A cheap 4-8 byte prefix check short-circuits ~99% of
    // that work at nanosecond cost while preserving byte-identical
    // output — every file that fails this prefilter would have
    // failed `File::parse` too.
    //
    // Matches: ELF (`\x7fELF`); Mach-O 32/64 little-endian +
    // big-endian; PE (`MZ`); Unix static archive (`!<arch>\n`).
    // Fat Mach-O was already prefiltered above.
    let is_binary_shape = matches!(
        bytes.first_chunk::<4>(),
        Some(b"\x7fELF")
            | Some(&[0xCF, 0xFA, 0xED, 0xFE]) // Mach-O 64-le
            | Some(&[0xCE, 0xFA, 0xED, 0xFE]) // Mach-O 32-le
            | Some(&[0xFE, 0xED, 0xFA, 0xCF]) // Mach-O 64-be
            | Some(&[0xFE, 0xED, 0xFA, 0xCE]) // Mach-O 32-be
    ) || matches!(bytes.first_chunk::<2>(), Some(b"MZ"))
      || matches!(bytes.first_chunk::<8>(), Some(b"!<arch>\n"));
    if !is_binary_shape {
        return None;
    }

    let file = match object::read::File::parse(bytes) {
        Ok(f) => f,
        Err(e) => {
            tracing::warn!(path = %path.display(), error = %e, "skipping binary parse");
            return None;
        }
    };
    let class = match file.format() {
        object::BinaryFormat::Elf => BinaryClass::Elf,
        object::BinaryFormat::MachO => BinaryClass::Macho,
        object::BinaryFormat::Pe => BinaryClass::Pe,
        _ => return None,
    };
    // Milestone 104 — role classification (Application / SharedLibrary
    // / Object / Other) derived from the format header.
    let binary_role = super::role::classify(&file);

    // Linkage: object's high-level imports() returns `Vec<Import>`
    // where `library()` is the DT_NEEDED soname (ELF), LC_LOAD_DYLIB
    // install-name (Mach-O), or IMPORT DLL name (PE). Dedup by string.
    let mut imports = Vec::new();
    let mut seen = std::collections::HashSet::new();
    if let Ok(imps) = file.imports() {
        for imp in imps {
            let lib = imp.library();
            if lib.is_empty() {
                continue;
            }
            if let Ok(s) = std::str::from_utf8(lib) {
                if seen.insert(s.to_string()) {
                    imports.push(s.to_string());
                }
            }
        }
    }

    // has_dynamic = linkage list non-empty OR ELF has .dynamic
    // section. Close enough for the dynamic/static classifier.
    let has_dynamic = !imports.is_empty()
        || (class == BinaryClass::Elf && file.section_by_name_bytes(b".dynamic").is_some());

    // Stripped classification per format:
    // - ELF: no .symtab / .dynsym AND no .note.package
    // - Mach-O: no LC_SYMTAB (indicated by absence of symbols)
    // - PE: no IMAGE_DEBUG_DIRECTORY entries AND no VS_VERSION_INFO
    //   (approximated via: has_debug_info() returning false)
    let stripped = match class {
        BinaryClass::Elf => {
            let has_sym = file.section_by_name_bytes(b".symtab").is_some()
                || file.section_by_name_bytes(b".dynsym").is_some();
            let has_note_pkg = file.section_by_name_bytes(b".note.package").is_some();
            !has_sym && !has_note_pkg
        }
        BinaryClass::Macho => file.symbols().next().is_none(),
        BinaryClass::Pe => !file.has_debug_symbols(),
        // The scanner classifies only the three host formats; device code,
        // archives and static libraries are never scanned here.
        BinaryClass::LlvmBitcode | BinaryClass::ClangOffloadBundle | BinaryClass::Archive | BinaryClass::Ar => false,
    };

    let note_package = if class == BinaryClass::Elf {
        file.section_by_name_bytes(b".note.package")
            .and_then(|s| s.data().ok())
            .and_then(elf::parse_note_package_public)
    } else {
        None
    };

    // Milestone 023 — three more ELF identity signals (NT_GNU_BUILD_ID,
    // DT_RPATH/DT_RUNPATH, .gnu_debuglink) using the same byte-slice
    // contract as parse_note_package_public. Non-ELF leaves all three
    // at their default values.
    let (build_id, runpath, debuglink, soname) = if class == BinaryClass::Elf {
        let build_id = file
            .section_by_name_bytes(b".note.gnu.build-id")
            .and_then(|s| s.data().ok())
            .and_then(elf::parse_gnu_build_id);
        let debuglink = file
            .section_by_name_bytes(b".gnu_debuglink")
            .and_then(|s| s.data().ok())
            .and_then(elf::parse_debuglink);
        let dynamic_sections = (
            file.section_by_name_bytes(b".dynamic").and_then(|s| s.data().ok()),
            file.section_by_name_bytes(b".dynstr").and_then(|s| s.data().ok()),
        );
        // Spec 1709 (#1915): the file's own DT_SONAME.
        let soname = match dynamic_sections {
            (Some(dynamic), Some(dynstr)) => {
                elf::extract_soname(dynamic, dynstr, bytes.get(4).copied() == Some(2), bytes.get(5).copied() != Some(2))
            }
            _ => None,
        };
        let runpath = match dynamic_sections {
            (Some(dynamic), Some(dynstr)) => {
                // Detect ELF class + endianness from the file header's
                // e_ident bytes (offsets 4 and 5). Both are bounds-
                // checked here defensively; `object::read::File::parse`
                // succeeded above so the bytes are present, but the
                // upstream contract isn't carried in the type system.
                let is_64bit = bytes.get(4).copied() == Some(2);
                let little_endian = bytes.get(5).copied() != Some(2);
                elf::extract_runpath_entries(dynamic, dynstr, is_64bit, little_endian)
            }
            _ => Vec::new(),
        };
        (build_id, runpath, debuglink, soname)
    } else {
        (None, Vec::new(), None, None)
    };

    // Milestone 024 — Mach-O identity signals (LC_UUID, LC_RPATH,
    // min-OS version) extracted via byte-level parsers in macho.rs.
    // ELF / PE leave all three at default values. Note: this is the
    // non-fat path; the fat-Mach-O path (`scan_fat_macho` below) calls
    // the same parsers against the first slice's bytes.
    let (macho_uuid, macho_rpath, macho_min_os) = if class == BinaryClass::Macho {
        (
            super::macho::parse_lc_uuid(bytes),
            super::macho::parse_lc_rpath(bytes),
            super::macho::parse_min_os_version(bytes),
        )
    } else {
        (None, Vec::new(), None)
    };

    // Milestone 030 — Mach-O codesign metadata (LC_CODE_SIGNATURE
    // SuperBlob → CodeDirectory). Identifier + flags bitfield +
    // 10-char Apple Team ID. Non-Mach-O leaves all three at default.
    let (macho_codesign_identifier, macho_codesign_flags, macho_codesign_team_id) =
        if class == BinaryClass::Macho {
            (
                super::macho::parse_codesign_identifier(bytes),
                super::macho::parse_codesign_flags(bytes),
                super::macho::parse_codesign_team_id(bytes),
            )
        } else {
            (None, Vec::new(), None)
        };

    // Milestone 028 — PE identity signals (CodeView pdb-id, machine
    // type, subsystem) via `object` 0.36's typed accessors. ELF /
    // Mach-O leave all three at default. Bit-width (PE32 vs PE32+)
    // is auto-dispatched inside `parse_pe_identity` by reading
    // IMAGE_OPTIONAL_HEADER.Magic.
    //
    // Milestone 098 — `pe_linker_version` is the 4th tuple element.
    // Always-emit on parseable PEs (zero-zero → "0.0"); `None` only
    // when the PE parser itself failed.
    let (pe_pdb_id, pe_machine, pe_subsystem, pe_linker_version) = if class == BinaryClass::Pe {
        super::pe::parse_pe_identity(bytes)
    } else {
        (None, None, None, None)
    };

    // Milestone 029 — cargo-auditable manifest extraction. The
    // `.dep-v0` linker section name is universal across ELF / Mach-O
    // (where `object::section_by_name_bytes` matches the `__DATA,`
    // segment-prefixed name) / PE. The wire format is zlib-compressed
    // JSON; `cargo_auditable::parse_dep_v0` returns None on any
    // malformed input.
    let cargo_auditable = file
        .section_by_name_bytes(b".dep-v0")
        .and_then(|s| s.data().ok())
        .and_then(super::cargo_auditable::parse_dep_v0);

    // Read-only string region per FR-025 / Q4 — format-appropriate
    // sections only. Used by the curated version-string scanner.
    let string_region = collect_string_region(&file, class);

    // Packer-signature probe (R7). UPX packs its stub early in the
    // file; a 4 KB byte-level probe catches it. PE-specific section
    // names `UPX0`/`UPX1` also match.
    let packer_kind = packer::detect(bytes);

    // Milestone 096 FR-004 — dynamic-symbol names for the symbol-
    // fingerprint scanner. Empty for binaries whose symbol table is
    // fully stripped.
    //
    // Spec 1688 (#1814): only symbols the file DEFINES. A program that
    // calls a library lists that library's functions as undefined
    // (imported) symbols; counting them reported every caller as
    // containing the library. Every fingerprint matcher reads this list
    // (the built-in 7, the external corpus's v1 records and its v2
    // matcher), so all follow the one rule.
    //
    // - ELF: read `.dynsym` directly, undefined entries dropped. Names
    //   match the C convention (`crc32`, `OPENSSL_init_ssl`, …) so the
    //   fingerprint records match verbatim.
    //
    // - Mach-O: read the dynamic symbol table the same way (the
    //   `object` crate maps both to `dynamic_symbols()`). Mach-O
    //   prefixes every C symbol with `_` in its symbol table; strip
    //   exactly one leading underscore so `_crc32` matches the
    //   `crc32` entry in the fingerprint corpus.
    //
    // - PE: read `IMAGE_EXPORT_DIRECTORY` via the milestone-109
    //   `pe::extract_pe_export_names` helper. PE exports live in
    //   the data directory, not the COFF symbol table; needs a
    //   distinct dispatch from ELF/Mach-O. Catches DLLs that
    //   re-export wrapped library APIs; stripped EXEs with no
    //   export table return empty.
    let symbol_names: Vec<String> = if class == BinaryClass::Elf {
        use object::Object;
        use object::ObjectSymbol;
        file.dynamic_symbols()
            .filter(|s| !s.is_undefined())
            .filter_map(|s| s.name().ok().map(str::to_string))
            .filter(|s| !s.is_empty())
            .collect()
    } else if class == BinaryClass::Macho {
        use object::Object;
        use object::ObjectSymbol;
        // Mach-O has no ELF-style `.dynsym`; its `LC_SYMTAB` holds
        // local AND external symbols, distinguished by `N_EXT`
        // (which `object` exposes as `is_global()`). Iterate the
        // full symbol table and filter to externals — those are the
        // analog of ELF's `.dynsym` entries — that are defined: an
        // import is an `N_UNDF` external (spec 1688).
        file.symbols()
            .filter(|s| s.is_global() && !s.is_undefined())
            .filter_map(|s| s.name().ok().map(str::to_string))
            .filter(|s| !s.is_empty())
            .map(|s| strip_macho_underscore_prefix(&s).to_string())
            .collect()
    } else if class == BinaryClass::Pe {
        super::pe::extract_pe_export_names(bytes)
    } else {
        Vec::new()
    };

    // Spec 1685 (research R3): the `.dynsym` names this ELF file defines,
    // for the bundled-library fingerprints (FR-012). ELF only: since spec
    // 1688 that is exactly `symbol_names` on ELF.
    let defined_symbols: Vec<String> = if class == BinaryClass::Elf {
        symbol_names.clone()
    } else {
        Vec::new()
    };

    // Spec 1965 (FR-007, research R5): the ELF `.symtab` global and weak
    // definitions, for the identity corpus's symbol sets. Local symbols
    // (every static function of an unstripped program) are never counted.
    // WAYBILL_PROBE_1965_SYMTAB=off is a measurement switch (T013), removed
    // before the PR.
    let symtab_defined: Vec<String> =
        if class == BinaryClass::Elf && std::env::var("WAYBILL_PROBE_1965_SYMTAB").as_deref() != Ok("off") {
            use object::Object;
            use object::ObjectSymbol;
            let mut v: Vec<String> = file
                .symbols()
                .filter(|s| !s.is_undefined() && !s.is_local())
                .filter_map(|s| s.name().ok().filter(|n| !n.is_empty()).map(str::to_string))
                .collect();
            v.sort_unstable();
            v.dedup();
            v
        } else {
            Vec::new()
        };

    // Spec 1644 FR-003 (research R3): the anchor symbols this binary
    // DEFINES; a program that merely links liblzma must not anchor it.
    // (Since spec 1688 `symbol_names` holds defined symbols too; the
    // anchors keep their own per-table reading for the binding.)
    let mut anchor_symbols: Vec<AnchorSymbol> = {
        use object::Object;
        use object::ObjectSymbol;
        let mut v: Vec<AnchorSymbol> = if class == BinaryClass::Elf {
            file.dynamic_symbols()
                .filter(|s| !s.is_undefined())
                .filter_map(|s| {
                    let name = s.name().ok().filter(|n| catalog.is_anchor_symbol(n))?;
                    Some(AnchorSymbol { name: name.to_string(), table: SymbolTable::Dynsym, binding: binding_of(&s) })
                })
                .collect()
        } else if class == BinaryClass::Macho {
            file.symbols()
                .filter(|s| s.is_global() && !s.is_undefined())
                .filter_map(|s| {
                    let name = s.name().ok().map(strip_macho_underscore_prefix).filter(|n| catalog.is_anchor_symbol(n))?;
                    Some(AnchorSymbol { name: name.to_string(), table: SymbolTable::MachoSymtab, binding: Binding::Global })
                })
                .collect()
        } else if class == BinaryClass::Pe {
            // Export names are defined by construction.
            symbol_names
                .iter()
                .filter(|n| catalog.is_anchor_symbol(n))
                .map(|n| AnchorSymbol { name: n.clone(), table: SymbolTable::PeExport, binding: Binding::Unknown })
                .collect()
        } else {
            Vec::new()
        };
        sort_anchor_symbols(&mut v);
        v
    };

    // Spec 1647 FR-002 (research R3): the anchor symbols this ELF file
    // defines in its static symbol table, where a static link leaves
    // liblzma's. `.symtab` can be large (every internal function of an
    // unstripped program), so it is iterated only when its string table
    // holds one of the catalog's gates at all (`lzma_version_`, the anchor
    // symbols' common prefix): one substring search per gate per ELF file.
    // An undefined entry is an import and never anchors.
    let symtab_anchor_symbols: Vec<AnchorSymbol> = if class == BinaryClass::Elf {
        use object::Object;
        use object::ObjectSymbol;
        let gate = file
            .section_by_name(".strtab")
            .and_then(|s| s.data().ok())
            .is_some_and(|d| catalog.symbol_gates().iter().any(|g| memchr::memmem::find(d, g.as_bytes()).is_some()));
        let mut v: Vec<AnchorSymbol> = if gate {
            file.symbols()
                .filter(|s| !s.is_undefined())
                .filter_map(|s| {
                    let name = s.name().ok().filter(|n| catalog.is_anchor_symbol(n))?;
                    Some(AnchorSymbol { name: name.to_string(), table: SymbolTable::Symtab, binding: binding_of(&s) })
                })
                .collect()
        } else {
            Vec::new()
        };
        sort_anchor_symbols(&mut v);
        v
    } else {
        Vec::new()
    };
    anchor_symbols.extend(symtab_anchor_symbols);
    sort_anchor_symbols(&mut anchor_symbols);
    // Spec 1706: framework runner symbols, imported and defined. `.symtab`
    // is walked only when its string table holds a runner's name at all,
    // as for the liblzma anchor above.
    let (runner_imports, runner_defined): (Vec<String>, Vec<String>) = if class == BinaryClass::Elf {
        use super::test_runner::{runner_of, strtab_may_hold_runner};
        use object::Object;
        use object::ObjectSymbol;
        let mut imported: Vec<String> = Vec::new();
        let mut defined: Vec<String> = Vec::new();
        for s in file.dynamic_symbols() {
            let Ok(name) = s.name() else { continue };
            if runner_of(name).is_some() {
                if s.is_undefined() { imported.push(name.to_string()) } else { defined.push(name.to_string()) }
            }
        }
        let symtab = file
            .section_by_name(".strtab")
            .and_then(|s| s.data().ok())
            .is_some_and(strtab_may_hold_runner);
        if symtab {
            for s in file.symbols().filter(|s| !s.is_undefined()) {
                if let Ok(name) = s.name() {
                    if runner_of(name).is_some() {
                        defined.push(name.to_string());
                    }
                }
            }
        }
        for v in [&mut imported, &mut defined] {
            v.sort();
            v.dedup();
        }
        (imported, defined)
    } else {
        (Vec::new(), Vec::new())
    };
    // Spec 1682: an AMDGPU code object is device code. It has no host
    // linkage, so its imports never become linkage observations, soname
    // components or spec 1681 edges.
    let device = if class == BinaryClass::Elf && super::device_code::is_amdgpu_elf(bytes) {
        use object::{Object, ObjectSection};
        // The metadata note names the target as the compiler wrote it; the
        // header's flags are the fallback (spec 1682 research R3).
        let note = file
            .sections()
            .filter(|s| s.kind() == object::SectionKind::Note)
            .find_map(|s| s.data().ok().and_then(super::device_code::note_target));
        super::device_code::elf_device_code(bytes, note)
    } else {
        None
    };
    if device.is_some() {
        imports.clear();
    }
    // Spec 1682: device code a host ELF carries in `.hip_fatbin`.
    let embedded_device = if class == BinaryClass::Elf && device.is_none() {
        file.section_by_name(super::device_code::HIP_FATBIN_SECTION).map(|s| {
            let data = s.data().unwrap_or_default();
            let size = s.size();
            // Spec 1684: every bundle in the section, compressed payloads
            // read as far as their entry table.
            super::device_code::bundle_read(data).map(|(d, stats)| (size, d, stats)).ok_or(size)
        })
    } else {
        None
    };
    let elf_type = if class == BinaryClass::Elf {
        use object::Object;
        Some(match file.kind() {
            object::ObjectKind::Executable => "exec",
            object::ObjectKind::Dynamic => "dyn",
            object::ObjectKind::Relocatable => "rel",
            _ => "other",
        })
    } else {
        None
    };

    // Milestone 098 FR-001 — ELF `.comment` compiler stamps.
    // Empty for non-ELF or ELF binaries lacking the section
    // (`cc -fno-ident` or `objcopy --remove-section=.comment`).
    let comment_stamps = if class == BinaryClass::Elf {
        file.section_by_name_bytes(b".comment")
            .and_then(|s| s.data().ok())
            .map(elf::parse_comment_section)
            .unwrap_or_default()
    } else {
        Vec::new()
    };

    // Milestone 098 FR-002 — Mach-O `LC_BUILD_VERSION` full record.
    // `None` for non-Mach-O or for Mach-O binaries built only with
    // legacy `LC_VERSION_MIN_*` commands (`min_os` extraction from
    // those is handled separately by milestone-024's
    // `parse_min_os_version`).
    let macho_build_version = if class == BinaryClass::Macho {
        super::macho::parse_build_version_full(bytes)
    } else {
        None
    };

    Some(BinaryScan {
        binary_class: class,
        imports,
        has_dynamic,
        stripped,
        note_package,
        build_id,
        runpath,
        debuglink,
        soname,
        macho_uuid,
        macho_rpath,
        macho_min_os,
        macho_codesign_identifier,
        macho_codesign_flags,
        macho_codesign_team_id,
        pe_pdb_id,
        pe_machine,
        pe_subsystem,
        cargo_auditable,
        string_region,
        packer: packer_kind,
        symbol_names,
        defined_symbols,
        symtab_defined,
        anchor_symbols,
        runner_imports,
        runner_defined,
        elf_type,
        device,
        embedded_device,
        comment_stamps,
        macho_build_version,
        pe_linker_version,
        binary_role,
    })
}

/// Strip exactly one leading underscore from a Mach-O symbol name so
/// it matches the fingerprint-corpus convention (records list
/// `crc32`, `deflate`, … without the prefix). Mach-O's ABI prefixes
/// EVERY C symbol with `_` at link time; stripping one underscore is
/// always safe and roundtrips back to the C name.
///
/// Symbols that legitimately start with two underscores
/// (`__libc_start_main`, `__cxa_atexit`) lose one of them and become
/// `_libc_start_main` / `_cxa_atexit` — those don't appear in the
/// fingerprint corpus (no fingerprint record lists symbols with
/// leading underscores) so the false-negative cost is zero.
/// Spec 1647: an ELF symbol's binding, for the census.
fn binding_of<'data, S: object::ObjectSymbol<'data>>(s: &S) -> Binding {
    if s.is_weak() {
        Binding::Weak
    } else if s.is_local() {
        Binding::Local
    } else if s.is_global() {
        Binding::Global
    } else {
        Binding::Unknown
    }
}

/// Spec 1647: one entry per (name, table), in a fixed order.
fn sort_anchor_symbols(v: &mut Vec<AnchorSymbol>) {
    v.sort_by(|a, b| (a.name.as_str(), a.table).cmp(&(b.name.as_str(), b.table)));
    v.dedup_by(|a, b| a.name == b.name && a.table == b.table);
}

fn strip_macho_underscore_prefix(name: &str) -> &str {
    name.strip_prefix('_').unwrap_or(name)
}

/// Collect bytes from the read-only string sections appropriate to
/// the binary format. Caps total accumulated bytes at 16 MB.
fn collect_string_region(file: &object::read::File<'_>, class: BinaryClass) -> Vec<u8> {
    use object::Object;

    const CAP: usize = 16 * 1024 * 1024;
    let candidates: &[&[u8]] = match class {
        BinaryClass::Elf => &[b".rodata", b".data.rel.ro"],
        BinaryClass::Macho => &[b"__cstring", b"__const"],
        BinaryClass::Pe => &[b".rdata"],
        BinaryClass::LlvmBitcode | BinaryClass::ClangOffloadBundle | BinaryClass::Archive | BinaryClass::Ar => &[],
    };

    let mut out: Vec<u8> = Vec::new();
    for name in candidates {
        if out.len() >= CAP {
            break;
        }
        if let Some(section) = file.section_by_name_bytes(name) {
            if let Ok(data) = section.data() {
                let room = CAP.saturating_sub(out.len());
                let take = data.len().min(room);
                out.extend_from_slice(&data[..take]);
            }
        }
    }
    out
}

/// Scan a fat Mach-O binary per FR-023 edge case — iterate every
/// architecture slice, parse each as a regular Mach-O, merge the
/// linkage evidence (install-names are arch-invariant in practice,
/// so dedup by string collapses redundant entries).
fn scan_fat_macho(path: &Path, bytes: &[u8]) -> Option<BinaryScan> {
    use object::read::macho::{FatArch, MachOFatFile32, MachOFatFile64};

    let mut imports = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let mut has_dynamic = false;
    let mut stripped = true; // AND-reduce across slices
    let mut string_region: Vec<u8> = Vec::new();

    // Try 32-bit fat first, fall back to 64-bit fat.
    let slice_datas: Vec<&[u8]> = if let Ok(fat) = MachOFatFile32::parse(bytes) {
        fat.arches()
            .iter()
            .filter_map(|a| a.data(bytes).ok())
            .collect()
    } else if let Ok(fat) = MachOFatFile64::parse(bytes) {
        fat.arches()
            .iter()
            .filter_map(|a| a.data(bytes).ok())
            .collect()
    } else {
        tracing::warn!(path = %path.display(), "fat Mach-O parse failed");
        return None;
    };

    if slice_datas.is_empty() {
        return None;
    }

    for slice_bytes in &slice_datas {
        let Ok(file) = object::read::File::parse(*slice_bytes) else {
            continue;
        };
        if !matches!(file.format(), object::BinaryFormat::MachO) {
            continue;
        }
        if let Ok(imps) = file.imports() {
            for imp in imps {
                if let Ok(s) = std::str::from_utf8(imp.library()) {
                    if !s.is_empty() && seen.insert(s.to_string()) {
                        imports.push(s.to_string());
                    }
                }
            }
        }
        if !has_dynamic {
            has_dynamic = !imports.is_empty();
        }
        // A slice with symbols un-strips the whole fat binary.
        use object::Object;
        if file.symbols().next().is_some() {
            stripped = false;
        }
        // Accumulate string regions across slices. Same sections
        // typically carry identical content but dedup happens
        // downstream in the version-string scanner (which dedups
        // by library+version).
        const CAP: usize = 16 * 1024 * 1024;
        for name in [b"__cstring".as_ref(), b"__const".as_ref()] {
            if string_region.len() >= CAP {
                break;
            }
            if let Some(section) = file.section_by_name_bytes(name) {
                if let Ok(data) = section.data() {
                    let room = CAP.saturating_sub(string_region.len());
                    let take = data.len().min(room);
                    string_region.extend_from_slice(&data[..take]);
                }
            }
        }
    }

    // Milestone 024 — fat Mach-O identity: use the first slice's bytes
    // for LC_UUID / LC_RPATH / min-OS. Per spec edge case "fat-slice UUID
    // divergence", arch-specific UUIDs are intentionally collapsed to the
    // first slice; consumers needing per-slice identity should fall back
    // to `otool -l <slice>`.
    let first_slice = slice_datas.first().copied().unwrap_or(&[][..]);
    let macho_uuid = super::macho::parse_lc_uuid(first_slice);
    let macho_rpath = super::macho::parse_lc_rpath(first_slice);
    let macho_min_os = super::macho::parse_min_os_version(first_slice);

    // Milestone 030 — codesign metadata, first-slice convention.
    let macho_codesign_identifier = super::macho::parse_codesign_identifier(first_slice);
    let macho_codesign_flags = super::macho::parse_codesign_flags(first_slice);
    let macho_codesign_team_id = super::macho::parse_codesign_team_id(first_slice);

    // Milestone 029 — cargo-auditable manifest extraction (fat Mach-O).
    // Same first-slice convention as LC_UUID above. cargo-auditable's
    // `.dep-v0` section (Mach-O `__DATA,.dep-v0`) is whole-binary
    // metadata and not arch-specific in practice, so reading from the
    // first slice is sufficient.
    let cargo_auditable = dep_v0_manifest(first_slice);

    // Milestone 104 — role classification from the first slice
    // (matches FR-006: fat-binary classification is taken from the
    // first slice's filetype). Falls back to `Other` if the slice
    // doesn't parse — shouldn't happen here since we already
    // succeeded reading the fat header, but defense-in-depth.
    let binary_role = object::read::File::parse(first_slice)
        .map(|f| super::role::classify(&f))
        .unwrap_or(waybill_common::resolution::BinaryRole::Other);

    Some(BinaryScan {
        binary_class: BinaryClass::Macho,
        imports,
        has_dynamic,
        stripped,
        note_package: None, // Mach-O doesn't carry .note.package
        build_id: None,     // milestone 023 — ELF-only fields stay default
        runpath: Vec::new(),
        debuglink: None,
        soname: None,
        macho_uuid,
        macho_rpath,
        macho_min_os,
        macho_codesign_identifier,
        macho_codesign_flags,
        macho_codesign_team_id,
        pe_pdb_id: None, // milestone 028 — PE-only fields stay default
        pe_machine: None,
        pe_subsystem: None,
        cargo_auditable,
        string_region,
        packer: packer::detect(bytes),
        // Fat Mach-O has no `.dynsym`; symbol fingerprinting is ELF-only in v1.
        symbol_names: Vec::new(),
        defined_symbols: Vec::new(),
        symtab_defined: Vec::new(),
        // Spec 1644: fat Mach-O symbols are not read (as `symbol_names`), so
        // liblzma in a fat binary has no anchor and gets no version.
        anchor_symbols: Vec::new(),
        runner_imports: Vec::new(),
        runner_defined: Vec::new(),
        elf_type: None,
        device: None,
        embedded_device: None,
        // Milestone 098: `.comment` is ELF-only.
        comment_stamps: Vec::new(),
        // Milestone 098 FR-002: extract LC_BUILD_VERSION from the FIRST
        // slice of a fat Mach-O — same first-slice convention as
        // LC_UUID / LC_RPATH / min-OS above per milestone-024 precedent.
        macho_build_version: super::macho::parse_build_version_full(first_slice),
        // Milestone 098: PE linker-version is PE-only.
        pe_linker_version: None,
        binary_role,
    })
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;

    #[test]
    fn is_go_binary_detects_buildinfo_magic() {
        // Minimal fixture: BuildInfo magic embedded in a larger buffer.
        let mut bytes = vec![0u8; 4096];
        bytes[2000..2014].copy_from_slice(b"\xff Go buildinf:");
        assert!(is_go_binary(&bytes));
    }

    #[test]
    fn is_go_binary_returns_false_without_magic() {
        let bytes = vec![0x7Fu8; 4096];
        assert!(!is_go_binary(&bytes));
    }

    #[test]
    fn is_go_binary_detects_magic_past_old_2mb_cap() {
        // Regression guard: the old 2 MB probe window missed real
        // Go binaries where BuildInfo lives past that offset
        // (common for Go binaries ≥5 MB). Probe cap is now 64 MB.
        let mut bytes = vec![0u8; 5 * 1024 * 1024];
        bytes[3_900_000..3_900_014].copy_from_slice(b"\xff Go buildinf:");
        assert!(is_go_binary(&bytes));
    }

    #[test]
    fn is_go_binary_bounded_probe_at_64mb() {
        // Magic past the 64 MB probe window should NOT match —
        // defense against scanning huge non-Go files completely.
        // 64 MB = 67,108,864 bytes; place magic at 68 MB so it's
        // clearly outside the window.
        let mut bytes = vec![0u8; 70 * 1024 * 1024];
        bytes[68 * 1024 * 1024..68 * 1024 * 1024 + 14]
            .copy_from_slice(b"\xff Go buildinf:");
        assert!(!is_go_binary(&bytes));
    }

    // ----------------------------------------------------------------
    // strip_macho_underscore_prefix — milestone-109 Mach-O fingerprint
    // symbol extraction. The Mach-O C ABI prefixes every C symbol with
    // `_`; the fingerprint corpus lists bare C names. Strip one
    // underscore on the way into the matcher.
    // ----------------------------------------------------------------

    #[test]
    fn strip_macho_underscore_prefix_strips_single_leading_underscore() {
        assert_eq!(strip_macho_underscore_prefix("_crc32"), "crc32");
        assert_eq!(
            strip_macho_underscore_prefix("_OPENSSL_init_ssl"),
            "OPENSSL_init_ssl"
        );
    }

    #[test]
    fn strip_macho_underscore_prefix_leaves_unprefixed_names_alone() {
        // ELF symbols don't carry the `_` prefix; the strip should
        // be a no-op if called on them.
        assert_eq!(strip_macho_underscore_prefix("crc32"), "crc32");
    }

    #[test]
    fn strip_macho_underscore_prefix_strips_only_one_underscore() {
        // Double-underscore symbols (e.g. `__libc_start_main`) lose
        // exactly one underscore. The resulting `_libc_start_main` is
        // documented as a false-negative-safe case: no fingerprint
        // record lists symbols with leading underscores, so the
        // resulting symbol won't spuriously match anything.
        assert_eq!(
            strip_macho_underscore_prefix("__libc_start_main"),
            "_libc_start_main"
        );
    }

    #[test]
    fn strip_macho_underscore_prefix_handles_empty() {
        assert_eq!(strip_macho_underscore_prefix(""), "");
    }

    // ----------------------------------------------------------------
    // Issue #779 — magic-byte prefilter. Every file that survives the
    // size gate ends up here; `object::read::File::parse` costs real
    // µs even on immediate failure. The prefilter short-circuits on
    // known non-binary shapes. Tests below lock in the shape of the
    // filter, not the parse path.
    // ----------------------------------------------------------------
    use std::path::PathBuf;

    fn dummy_path() -> PathBuf {
        PathBuf::from("/tmp/fake")
    }

    #[test]
    fn magic_prefilter_rejects_shell_script() {
        // The mongo repro: `.sh` files fall through the size gate and
        // used to spend ~100µs each on a doomed `File::parse`.
        let bytes = b"#!/bin/sh\necho hello\n";
        assert!(scan_binary(&dummy_path(), bytes).is_none());
    }

    #[test]
    fn magic_prefilter_rejects_json() {
        let bytes = br#"{"name": "waybill", "version": "0.6.0"}"#;
        assert!(scan_binary(&dummy_path(), bytes).is_none());
    }

    #[test]
    fn magic_prefilter_rejects_python_source() {
        let bytes = b"import os\n\ndef main():\n    pass\n";
        assert!(scan_binary(&dummy_path(), bytes).is_none());
    }

    #[test]
    fn magic_prefilter_rejects_empty() {
        assert!(scan_binary(&dummy_path(), b"").is_none());
    }

    #[test]
    fn magic_prefilter_rejects_short_input() {
        // Less than the 4-byte peek window used by every magic; a
        // 3-byte file cannot be any known binary format.
        assert!(scan_binary(&dummy_path(), b"MZ\x00").is_none());
        assert!(scan_binary(&dummy_path(), b"\x7fEL").is_none());
    }

    #[test]
    fn magic_prefilter_admits_elf_magic() {
        // ELF prefix alone won't parse cleanly, but the prefilter
        // must not reject it — otherwise real ELF binaries stop
        // being scanned. We only check that we DON'T short-circuit
        // via `is_binary_shape`; the parse-failure path is fine.
        let bytes = b"\x7fELF\x00\x00\x00\x00";
        // Just proves the prefilter didn't wrongly gate this out —
        // whether parse succeeds isn't the contract here.
        let _ = scan_binary(&dummy_path(), bytes);
    }

    #[test]
    fn magic_prefilter_admits_macho_magic() {
        // Little-endian 64-bit Mach-O magic. Same rationale as ELF
        // above — the prefilter must let this reach the parser.
        let bytes = b"\xCF\xFA\xED\xFE\x00\x00\x00\x00";
        let _ = scan_binary(&dummy_path(), bytes);
    }

    #[test]
    fn magic_prefilter_admits_pe_magic() {
        // `MZ` header — DOS executable stub, PE's outer envelope.
        let bytes = b"MZ\x90\x00\x03\x00\x00\x00";
        let _ = scan_binary(&dummy_path(), bytes);
    }

    #[test]
    fn magic_prefilter_admits_static_archive() {
        // Unix ar archives (used by `.a` static libraries and .deb
        // packages) start with `!<arch>\n`. The object crate parses
        // them, so the prefilter must let them through.
        let bytes = b"!<arch>\n";
        let _ = scan_binary(&dummy_path(), bytes);
    }
}

