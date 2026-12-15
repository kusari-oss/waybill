//! Spec 1685 (#1527): built-in fingerprints for common C libraries that
//! projects bundle as private, renamed copies.
//!
//! A second built-in table beside the 7 in `symbol_fingerprint.rs` (research
//! R4): the external corpus *replaces* those 7 when an operator opts in, and
//! they are documented as identical to that corpus's seed, so new entries
//! there would vanish under `--fingerprints-corpus`. This table is matched on
//! every scan, whether or not the external corpus is in use.
//!
//! Matching counts only symbols the file DEFINES (`BinaryScan::defined_symbols`,
//! ELF `.dynsym` entries that are not undefined): a program that imports a
//! library's API never matches it (FR-012).
//!
//! Every value below comes from `specs/1685-bundled-lib-fingerprints/measurements/`:
//! each symbol is in the library's upstream API at the pinned source
//! (`provenance`, `api-sources.md`) and is defined by every measured copy of
//! the library; `required` is the smallest count (at least 6) at which every
//! copy matched and no other file did (`selection.md`, `precision.md`).

use super::symbol_fingerprint::SymbolFingerprintMatch;

/// Where a fingerprint's symbols came from (research R2). Not emitted: it is
/// here so a reviewer can check every symbol against its source, and so the
/// canonical identity dataset (#1667) can take the entries over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Provenance {
    pub(crate) project: &'static str,
    pub(crate) tag: &'static str,
    pub(crate) file: &'static str,
    pub(crate) sha256: &'static str,
}

/// One library's fingerprint (data-model).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct BundledFingerprint {
    /// The purl name, `pkg:generic/<library>`; a curated library's slug
    /// where one exists (research R6).
    pub(crate) library: &'static str,
    /// Sorted, unique, at most [`MAX_SYMBOLS`].
    pub(crate) symbols: &'static [&'static str],
    /// How many of `symbols` a file must define to match.
    pub(crate) required: usize,
    /// The names an installed-library record may carry for this library
    /// (research R6, R7).
    pub(crate) record_names: &'static [&'static str],
    pub(crate) provenance: Provenance,
}

/// Research R5: at most this many symbols per fingerprint, so matching one
/// file is bounded (FR-006).
#[cfg(test)]
pub(crate) const MAX_SYMBOLS: usize = 12;
/// Research R5: no fingerprint matches on fewer than this many symbols.
#[cfg(test)]
pub(crate) const MIN_REQUIRED: usize = 6;

/// The table, in a fixed order (by library). Its length is locked by
/// `s1685_table_count_locked`.
pub(crate) const BUNDLED_LIBRARIES: &[BundledFingerprint] = &[
    BundledFingerprint {
        library: "expat",
        symbols: &[
            "XML_ErrorString",
            "XML_ExpatVersion",
            "XML_GetBuffer",
            "XML_GetCurrentLineNumber",
            "XML_GetErrorCode",
            "XML_Parse",
            "XML_ParseBuffer",
            "XML_ParserCreate",
            "XML_ParserFree",
            "XML_SetCharacterDataHandler",
            "XML_SetElementHandler",
            "XML_SetUserData",
        ],
        required: 6,
        record_names: &["expat"],
        provenance: Provenance {
            project: "libexpat",
            tag: "R_2_7_1",
            file: "expat/lib/libexpat.def.cmake",
            sha256: "f6c882bff8ab40f194c94a69bd237ffd7b58a73cb39dd755910377543e8ed166",
        },
    },
    BundledFingerprint {
        library: "gmp",
        symbols: &[
            "__gmp_version",
            "__gmpf_init",
            "__gmpq_init",
            "__gmpz_add",
            "__gmpz_clear",
            "__gmpz_get_str",
            "__gmpz_init",
            "__gmpz_mul",
            "__gmpz_powm",
            "__gmpz_set_str",
            "__gmpz_tdiv_q",
        ],
        required: 6,
        record_names: &["gmp"],
        provenance: Provenance {
            project: "gmp",
            tag: "6.3.0",
            file: "gmp-h.in",
            sha256: "3e09f57d413e03cbf4c967317748ae83bbae58b9860f150b7c913eaeee0d0542",
        },
    },
    BundledFingerprint {
        library: "libblkid",
        symbols: &[
            "blkid_do_probe",
            "blkid_do_safeprobe",
            "blkid_evaluate_tag",
            "blkid_free_probe",
            "blkid_get_cache",
            "blkid_get_tag_value",
            "blkid_new_probe",
            "blkid_new_probe_from_filename",
            "blkid_probe_enable_superblocks",
            "blkid_probe_lookup_value",
            "blkid_probe_set_device",
            "blkid_put_cache",
        ],
        required: 6,
        record_names: &["blkid"],
        provenance: Provenance {
            project: "util-linux",
            tag: "v2.41",
            file: "libblkid/src/libblkid.sym",
            sha256: "60fcb2499e88decf1d8b13dc48e43555ebb161c76f3e98c232b4a248f0b705d9",
        },
    },
    BundledFingerprint {
        library: "libcap",
        symbols: &[
            "cap_clear",
            "cap_compare",
            "cap_free",
            "cap_from_text",
            "cap_get_flag",
            "cap_get_proc",
            "cap_init",
            "cap_set_flag",
            "cap_set_proc",
            "cap_to_text",
        ],
        required: 6,
        record_names: &["libcap"],
        provenance: Provenance {
            project: "libcap",
            tag: "libcap-2.76",
            file: "libcap/include/sys/capability.h",
            sha256: "fe7151e49efea5c0c1aafbd5d7429656ef1a16d1c2e089d028bdae9fd4ed0a16",
        },
    },
    BundledFingerprint {
        library: "libdrm",
        symbols: &[
            "drmClose",
            "drmCommandWriteRead",
            "drmFreeDevices",
            "drmFreeVersion",
            "drmGetDevices2",
            "drmGetVersion",
            "drmIoctl",
            "drmModeFreeResources",
            "drmModeGetResources",
            "drmOpen",
            "drmPrimeFDToHandle",
            "drmPrimeHandleToFD",
        ],
        required: 6,
        record_names: &["libdrm"],
        provenance: Provenance {
            project: "drm",
            tag: "libdrm-2.4.125",
            file: "core-symbols.txt",
            sha256: "326e75fcc79ecc111f2346d073a84ca75ae2dab2d52ec44d87fa7d72b6b14ade",
        },
    },
    BundledFingerprint {
        library: "libdw",
        symbols: &[
            "dwarf_attr",
            "dwarf_begin",
            "dwarf_diename",
            "dwarf_end",
            "dwarf_formstring",
            "dwarf_nextcu",
            "dwarf_offdie",
            "dwarf_tag",
            "dwfl_begin",
            "dwfl_end",
            "dwfl_errmsg",
            "dwfl_report_elf",
        ],
        required: 6,
        record_names: &["libdw"],
        provenance: Provenance {
            project: "elfutils",
            tag: "elfutils-0.193",
            file: "libdw/libdw.map",
            sha256: "824d33478cfdccccebc0e061aaa6aa40db60e8a08ea419d9555d00f2be9f48c6",
        },
    },
    BundledFingerprint {
        library: "libelf",
        symbols: &[
            "elf_begin",
            "elf_end",
            "elf_errmsg",
            "elf_errno",
            "elf_getdata",
            "elf_getshdrstrndx",
            "elf_kind",
            "elf_nextscn",
            "elf_strptr",
            "elf_version",
            "gelf_getehdr",
            "gelf_getshdr",
        ],
        required: 6,
        record_names: &["libelf"],
        provenance: Provenance {
            project: "elfutils",
            tag: "elfutils-0.193",
            file: "libelf/libelf.map",
            sha256: "4cb6fd8960e72705a700b6cb36bfc2ac00db505777af7cf4a6bc9411f59043cd",
        },
    },
    BundledFingerprint {
        library: "liblzma",
        symbols: &[
            "lzma_alone_decoder",
            "lzma_auto_decoder",
            "lzma_code",
            "lzma_crc32",
            "lzma_crc64",
            "lzma_easy_buffer_encode",
            "lzma_easy_encoder",
            "lzma_end",
            "lzma_stream_buffer_decode",
            "lzma_stream_decoder",
            "lzma_version_number",
            "lzma_version_string",
        ],
        required: 6,
        record_names: &["liblzma"],
        provenance: Provenance {
            project: "xz",
            tag: "v5.8.1",
            file: "src/liblzma/liblzma_linux.map",
            sha256: "455ab61119ca5e219855116df838f749123df365bb1f65f611f381dfe1a8a95a",
        },
    },
    BundledFingerprint {
        library: "libmount",
        symbols: &[
            "mnt_context_mount",
            "mnt_context_umount",
            "mnt_free_context",
            "mnt_free_fs",
            "mnt_free_table",
            "mnt_fs_get_source",
            "mnt_fs_get_target",
            "mnt_new_context",
            "mnt_new_fs",
            "mnt_new_table",
            "mnt_table_find_target",
            "mnt_table_parse_mtab",
        ],
        required: 6,
        record_names: &["mount"],
        provenance: Provenance {
            project: "util-linux",
            tag: "v2.41",
            file: "libmount/src/libmount.sym",
            sha256: "0d482fbb908da0f2c7bd1648792af6c155ba9c176826a9b5cf7012fcec18c36f",
        },
    },
    BundledFingerprint {
        library: "libnl",
        symbols: &[
            "nl_cache_free",
            "nl_close",
            "nl_connect",
            "nl_geterror",
            "nl_recvmsgs_default",
            "nl_send_auto",
            "nl_socket_alloc",
            "nl_socket_free",
            "nla_put",
            "nlmsg_alloc",
            "nlmsg_free",
            "nlmsg_put",
        ],
        required: 6,
        record_names: &["libnl-3.0"],
        provenance: Provenance {
            project: "libnl",
            tag: "libnl3_11_0",
            file: "libnl-3.sym",
            sha256: "0454a00975dc0ccab3df169e9d47059189a039b618c85cd501da085bdc47ad65",
        },
    },
    BundledFingerprint {
        library: "libva",
        symbols: &[
            "vaCreateBuffer",
            "vaCreateConfig",
            "vaCreateContext",
            "vaDestroyBuffer",
            "vaDestroyConfig",
            "vaDestroyContext",
            "vaDestroySurfaces",
            "vaErrorStr",
            "vaInitialize",
            "vaQueryConfigProfiles",
            "vaTerminate",
        ],
        required: 6,
        record_names: &["libva"],
        provenance: Provenance {
            project: "libva",
            tag: "2.22.0",
            file: "va/va.h",
            sha256: "7a3da5d93255b82af5128d473854a169cf811b08a6bfad2bf6d1eadcfbc93370",
        },
    },
    BundledFingerprint {
        library: "mpfr",
        symbols: &[
            "mpfr_add",
            "mpfr_clear",
            "mpfr_div",
            "mpfr_exp",
            "mpfr_get_d",
            "mpfr_get_version",
            "mpfr_init2",
            "mpfr_log",
            "mpfr_mul",
            "mpfr_set_d",
            "mpfr_sqrt",
            "mpfr_strtofr",
        ],
        required: 6,
        record_names: &["mpfr"],
        provenance: Provenance {
            project: "mpfr",
            tag: "4.2.2",
            file: "src/mpfr.h",
            sha256: "588c2bd606cba060afb49cd024f9119e996089a341a99d1dc7e0367622335a13",
        },
    },
    BundledFingerprint {
        library: "ncurses",
        symbols: &[
            "delwin",
            "endwin",
            "init_pair",
            "initscr",
            "newwin",
            "start_color",
            "waddch",
            "waddnstr",
            "wgetch",
            "wmove",
            "wrefresh",
        ],
        required: 6,
        record_names: &["ncurses", "ncursesw", "ncursest", "ncursestw"],
        provenance: Provenance {
            project: "ncurses",
            tag: "v6_5",
            file: "package/ncursesw.map",
            sha256: "a5069526f07e0db38301bc3c16774ecb9bdc18ffe302aafd9bbcbd061c7d269b",
        },
    },
    BundledFingerprint {
        library: "numactl",
        symbols: &[
            "numa_alloc_onnode",
            "numa_available",
            "numa_bitmask_alloc",
            "numa_bitmask_free",
            "numa_free",
            "numa_max_node",
            "numa_node_of_cpu",
            "numa_node_size64",
            "numa_num_configured_nodes",
            "numa_run_on_node",
            "numa_set_membind",
            "numa_set_preferred",
        ],
        required: 6,
        record_names: &["numa"],
        provenance: Provenance {
            project: "numactl",
            tag: "v2.0.19",
            file: "versions.ldscript",
            sha256: "a0bdca8af8d6180e08559188608f5b7e31c43ab4a61d26fae254549d3dafa64c",
        },
    },
    BundledFingerprint {
        library: "zstd",
        symbols: &[
            "ZSTD_compress",
            "ZSTD_compressStream2",
            "ZSTD_createCCtx",
            "ZSTD_createDCtx",
            "ZSTD_decompress",
            "ZSTD_decompressStream",
            "ZSTD_freeCCtx",
            "ZSTD_freeDCtx",
            "ZSTD_getErrorName",
            "ZSTD_getFrameContentSize",
            "ZSTD_isError",
            "ZSTD_versionNumber",
        ],
        required: 6,
        record_names: &["libzstd", "zstd"],
        provenance: Provenance {
            project: "zstd",
            tag: "v1.5.7",
            file: "lib/zstd.h",
            sha256: "9b4bc8245565c98ccfc61c07749928b57e7c0f6fddb0530c4f6aa1971893d88b",
        },
    },

];

/// The fingerprint for `library`, if this table has one.
pub(crate) fn by_library(library: &str) -> Option<&'static BundledFingerprint> {
    BUNDLED_LIBRARIES.iter().find(|f| f.library == library)
}

/// Match a file's defined symbols against [`BUNDLED_LIBRARIES`] (FR-012).
/// One match per library that clears its `required` count, in table order.
/// `also_matched` lists the other matches whose matched symbols overlap this
/// one's (the milestone-108 FR-013 rule), sorted. No corpus annotation: this
/// table has nothing to do with the external corpus.
pub(crate) fn match_defined(defined: &[String]) -> Vec<SymbolFingerprintMatch> {
    if defined.is_empty() {
        return Vec::new();
    }
    let have: std::collections::HashSet<&str> = defined.iter().map(String::as_str).collect();
    let mut hits: Vec<(SymbolFingerprintMatch, Vec<&'static str>)> = Vec::new();
    for fp in BUNDLED_LIBRARIES {
        let matched: Vec<&'static str> = fp.symbols.iter().copied().filter(|s| have.contains(s)).collect();
        if matched.len() >= fp.required {
            hits.push((
                SymbolFingerprintMatch {
                    library: fp.library.to_string(),
                    matched_count: matched.len(),
                    total_count: fp.symbols.len(),
                    target_purl: format!("pkg:generic/{}", fp.library),
                    corpus_sha_annotation: None,
                    also_matched: Vec::new(),
                },
                matched,
            ));
        }
    }
    let sets: Vec<Vec<&'static str>> = hits.iter().map(|(_, m)| m.clone()).collect();
    let libs: Vec<String> = hits.iter().map(|(h, _)| h.library.clone()).collect();
    for (i, (hit, _)) in hits.iter_mut().enumerate() {
        let mut others: Vec<String> = (0..libs.len())
            .filter(|&j| j != i && sets[j].iter().any(|s| sets[i].contains(s)))
            .map(|j| libs[j].clone())
            .collect();
        others.sort();
        hit.also_matched = others;
    }
    hits.into_iter().map(|(h, _)| h).collect()
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;
    use crate::scan_fs::binary::identity::embedded;

    fn names(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    /// Spec 1685 guard. DO NOT change this number without what a new entry
    /// needs: an upstream source pinned by tag and sha256 (`Provenance`), a
    /// census of real copies, and a precision measurement showing 0 false
    /// matches at its `required` count (spec 1685 `measurements/`, research
    /// R5). The 7-entry table in `symbol_fingerprint.rs` is a separate thing
    /// with its own guard.
    #[test]
    fn s1685_table_count_locked() {
        assert_eq!(BUNDLED_LIBRARIES.len(), 15);
    }

    #[test]
    fn s1685_table_symbols_sorted_unique_and_bounded() {
        for f in BUNDLED_LIBRARIES {
            assert!(f.symbols.windows(2).all(|w| w[0] < w[1]), "{}: symbols not sorted and unique", f.library);
            assert!(f.symbols.len() <= MAX_SYMBOLS, "{}: more than {MAX_SYMBOLS} symbols", f.library);
            assert!(
                (MIN_REQUIRED..=f.symbols.len()).contains(&f.required),
                "{}: required {} outside {MIN_REQUIRED}..={}",
                f.library,
                f.required,
                f.symbols.len()
            );
            assert!(!f.record_names.is_empty(), "{}: no record names", f.library);
        }
    }

    #[test]
    fn s1685_table_libraries_sorted_and_unique() {
        assert!(BUNDLED_LIBRARIES.windows(2).all(|w| w[0].library < w[1].library));
    }

    /// Research R6: a curated library's fingerprint uses its slug, so the
    /// in-file corroboration joins the two, and its record names.
    #[test]
    fn s1685_table_curated_libraries_share_slug_and_names() {
        for f in BUNDLED_LIBRARIES {
            if let Some(c) = embedded().library(f.library) {
                assert_eq!(c.slug(), f.library);
                assert!(c.names().iter().map(String::as_str).eq(f.record_names.iter().copied()), "{}", f.library);
            }
        }
        for slug in ["expat", "gmp", "liblzma", "ncurses"] {
            assert!(by_library(slug).is_some() && embedded().library(slug).is_some(), "{slug}");
        }
    }

    #[test]
    fn s1685_table_provenance_is_complete() {
        for f in BUNDLED_LIBRARIES {
            let p = f.provenance;
            assert!(!p.project.is_empty() && !p.tag.is_empty() && !p.file.is_empty(), "{}", f.library);
            assert!(
                p.sha256.len() == 64 && p.sha256.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase()),
                "{}: sha256 {:?}",
                f.library,
                p.sha256
            );
        }
    }

    #[test]
    fn s1685_match_at_required_count() {
        let f = by_library("liblzma").unwrap();
        let hits = match_defined(&names(&f.symbols[..f.required]));
        assert_eq!(hits.len(), 1);
        let h = &hits[0];
        assert_eq!(h.library, "liblzma");
        assert_eq!(h.target_purl, "pkg:generic/liblzma");
        assert_eq!((h.matched_count, h.total_count), (f.required, f.symbols.len()));
        assert!(h.corpus_sha_annotation.is_none() && h.also_matched.is_empty());
    }

    #[test]
    fn s1685_match_one_below_required_is_none() {
        let f = by_library("liblzma").unwrap();
        assert!(match_defined(&names(&f.symbols[..f.required - 1])).is_empty());
    }

    #[test]
    fn s1685_match_two_libraries_in_one_file() {
        let mut all = names(by_library("zstd").unwrap().symbols);
        all.extend(names(by_library("expat").unwrap().symbols));
        let libs: Vec<String> = match_defined(&all).into_iter().map(|h| h.library).collect();
        assert_eq!(libs, ["expat", "zstd"]);
    }

    #[test]
    fn s1685_match_does_not_depend_on_symbol_order() {
        let mut all = names(by_library("libcap").unwrap().symbols);
        all.extend(names(by_library("libnl").unwrap().symbols));
        let forward = match_defined(&all);
        all.reverse();
        assert_eq!(forward, match_defined(&all));
    }

    #[test]
    fn s1685_match_every_fingerprint_matches_its_own_symbols() {
        for f in BUNDLED_LIBRARIES {
            let hits = match_defined(&names(f.symbols));
            assert_eq!(hits.len(), 1, "{}", f.library);
            assert_eq!(hits[0].matched_count, f.symbols.len());
        }
    }
}
