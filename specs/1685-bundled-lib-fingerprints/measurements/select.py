"""Choose each fingerprint's symbols and required count (spec 1685, research R5).

Usage: python3 -I -B select.py <api-dir> <out-dir> <census.json>...

Inputs: the probe outputs (`sdk.json`, `runner.json`, `corpus.json`).

1. **Ground truth.** A file *is* library L when its file name or soname names
   L (`NAME_RE`), or it defines at least half of L's pinned API (a static
   copy that exports it). Every other file is a negative for L.
2. **Candidates.** `PREFERRED[L]`: up to 12 core entry points, each checked to
   be in L's pinned API and to carry L's prefix. A candidate not defined by
   every true copy is dropped, with the copy that lacks it.
3. **Required count.** The smallest r >= MIN_REQUIRED such that every true copy
   defines at least r of the chosen symbols and no negative defines r. A file
   the probe recorded without names defines at most LIST_FLOOR - 1 (2) of the
   whole API, so it can never reach MIN_REQUIRED.
4. **Deferral (FR-008).** No true copy measured, fewer than MIN_REQUIRED
   symbols left, or no r satisfying step 3.

Writes `<out-dir>/selection.json` (consumed by the Rust table), `selection.md`
and `precision.md` (every file defining any chosen symbol, classified).
"""

import json
import os
import re
import sys

MIN_REQUIRED = 6
LIST_FLOOR = 3
TRUE_FRACTION = 0.5

# A file name or soname naming the library: `lib<x>`, or a project prefix
# joined by `_` (`librocm_sysdeps_<x>`), then a `.`/`-` version separator.
NAME_RE = {
    "zstd": r"(^lib|_)zstd[.-]",
    "expat": r"(^lib|_)expatw?[.-]",
    "liblzma": r"(^lib|_)(lib)?lzma[.-]",
    "libelf": r"(^lib|_)elf[.-]",
    "libdw": r"(^lib|_)dw[.-]",
    "libdrm": r"(^lib|_)drm[.-]",
    "numactl": r"(^lib|_)numa[.-]",
    "ncurses": r"(^lib|_)ncurses(w|t|tw)?[.-]",
    "gmp": r"(^lib|_)gmp[.-]",
    "mpfr": r"(^lib|_)mpfr[.-]",
    "libnl": r"(^lib|_)nl[-_]3[.-]",
    "libcap": r"(^lib|_)cap[.-]",
    "libblkid": r"(^lib|_)blkid[.-]",
    "libmount": r"(^lib|_)mount[.-]",
    "libva": r"(^lib|_)va[.-]",
}

# Research R5 step 1: each library's own prefix.
PREFIX = {
    "zstd": ("ZSTD_",), "expat": ("XML_",), "liblzma": ("lzma_",),
    "libelf": ("elf_", "elf32_", "elf64_", "gelf_"), "libdw": ("dwarf_", "dwfl_"),
    "libdrm": ("drm",), "numactl": ("numa_",), "ncurses": ("",), "gmp": ("__gmp",),
    "mpfr": ("mpfr_",), "libnl": ("nl_", "nlmsg_", "nla_"), "libcap": ("cap_",),
    "libblkid": ("blkid_",), "libmount": ("mnt_",), "libva": ("va",),
}

# Core entry points: what a program using the library cannot avoid calling.
PREFERRED = {
    "zstd": ["ZSTD_compress", "ZSTD_decompress", "ZSTD_createCCtx", "ZSTD_freeCCtx", "ZSTD_createDCtx",
             "ZSTD_freeDCtx", "ZSTD_compressStream2", "ZSTD_decompressStream", "ZSTD_getErrorName",
             "ZSTD_isError", "ZSTD_versionNumber", "ZSTD_getFrameContentSize"],
    "expat": ["XML_ParserCreate", "XML_ParserFree", "XML_Parse", "XML_ParseBuffer", "XML_GetBuffer",
              "XML_SetElementHandler", "XML_SetCharacterDataHandler", "XML_SetUserData", "XML_GetErrorCode",
              "XML_ErrorString", "XML_ExpatVersion", "XML_GetCurrentLineNumber"],
    "liblzma": ["lzma_code", "lzma_end", "lzma_easy_encoder", "lzma_stream_decoder", "lzma_auto_decoder",
                "lzma_alone_decoder", "lzma_crc32", "lzma_crc64", "lzma_version_number", "lzma_version_string",
                "lzma_easy_buffer_encode", "lzma_stream_buffer_decode"],
    "libelf": ["elf_begin", "elf_end", "elf_version", "elf_kind", "elf_nextscn", "elf_getdata", "elf_strptr",
               "elf_getshdrstrndx", "elf_errmsg", "elf_errno", "gelf_getehdr", "gelf_getshdr"],
    "libdw": ["dwarf_begin", "dwarf_end", "dwarf_nextcu", "dwarf_offdie", "dwarf_diename", "dwarf_tag",
              "dwarf_attr", "dwarf_formstring", "dwfl_begin", "dwfl_end", "dwfl_report_elf", "dwfl_errmsg"],
    "libdrm": ["drmOpen", "drmClose", "drmIoctl", "drmGetVersion", "drmFreeVersion", "drmGetDevices2",
               "drmFreeDevices", "drmModeGetResources", "drmModeFreeResources", "drmPrimeHandleToFD",
               "drmPrimeFDToHandle", "drmCommandWriteRead"],
    "numactl": ["numa_available", "numa_max_node", "numa_num_configured_nodes", "numa_alloc_onnode", "numa_free",
                "numa_node_of_cpu", "numa_run_on_node", "numa_set_preferred", "numa_bitmask_alloc",
                "numa_bitmask_free", "numa_node_size64", "numa_set_membind"],
    "ncurses": ["initscr", "endwin", "newwin", "delwin", "wrefresh", "wgetch", "waddch", "waddnstr", "wmove",
                "keypad", "start_color", "init_pair"],
    "gmp": ["__gmpz_init", "__gmpz_clear", "__gmpz_set_str", "__gmpz_get_str", "__gmpz_add", "__gmpz_mul",
            "__gmpz_tdiv_q", "__gmpz_powm", "__gmpq_init", "__gmpf_init", "__gmpn_add_n", "__gmp_version"],
    "mpfr": ["mpfr_init2", "mpfr_clear", "mpfr_set_d", "mpfr_get_d", "mpfr_add", "mpfr_mul", "mpfr_div",
             "mpfr_sqrt", "mpfr_exp", "mpfr_log", "mpfr_get_version", "mpfr_strtofr"],
    "libnl": ["nl_socket_alloc", "nl_socket_free", "nl_connect", "nl_close", "nl_send_auto", "nl_recvmsgs_default",
              "nlmsg_alloc", "nlmsg_free", "nlmsg_put", "nla_put", "nl_geterror", "nl_cache_free"],
    "libcap": ["cap_init", "cap_free", "cap_get_proc", "cap_set_proc", "cap_get_flag", "cap_set_flag", "cap_clear",
               "cap_to_text", "cap_from_text", "cap_get_file", "cap_set_file", "cap_compare"],
    "libblkid": ["blkid_new_probe", "blkid_free_probe", "blkid_new_probe_from_filename", "blkid_do_probe",
                 "blkid_do_safeprobe", "blkid_probe_lookup_value", "blkid_get_cache", "blkid_put_cache",
                 "blkid_get_tag_value", "blkid_probe_enable_superblocks", "blkid_probe_set_device",
                 "blkid_evaluate_tag"],
    "libmount": ["mnt_new_context", "mnt_free_context", "mnt_context_mount", "mnt_context_umount", "mnt_new_table",
                 "mnt_free_table", "mnt_table_parse_mtab", "mnt_table_find_target", "mnt_new_fs", "mnt_free_fs",
                 "mnt_fs_get_target", "mnt_fs_get_source"],
    "libva": ["vaInitialize", "vaTerminate", "vaCreateConfig", "vaDestroyConfig", "vaCreateContext",
              "vaDestroyContext", "vaCreateSurfaces", "vaDestroySurfaces", "vaCreateBuffer", "vaDestroyBuffer",
              "vaQueryConfigProfiles", "vaErrorStr"],
}


def main(api_dir, out_dir, *census_paths):
    api = {f[:-4]: {l.strip() for l in open(os.path.join(api_dir, f)) if l.strip()}
           for f in os.listdir(api_dir) if f.endswith(".txt")}
    files = []
    for p in census_paths:
        d = json.load(open(p))
        for r in d["records"]:
            files.append(r)

    def names_lib(r, lib):
        rx = re.compile(NAME_RE[lib])
        cands = [os.path.basename(r["path"]), r.get("soname") or ""]
        return any(rx.search(c) for c in cands if c)

    selection, md, prec = {}, [], []
    for lib in sorted(PREFERRED):
        size = len(api[lib])
        true, neg = [], []
        for r in files:
            e = r["libs"].get(lib)
            defined = e["defined"] if e else 0
            is_true = (defined > 0 and names_lib(r, lib)) or defined >= TRUE_FRACTION * size
            (true if is_true else neg).append(r)
        notes = []
        cand = []
        for s in PREFERRED[lib]:
            if s not in api[lib]:
                notes.append(f"`{s}` dropped: not in the pinned API")
                continue
            if not s.startswith(PREFIX[lib]):
                notes.append(f"`{s}` dropped: lacks the library prefix")
                continue
            lacking = [r["root"] + ":" + r["path"] for r in true
                       if s not in set(r["libs"][lib].get("defined_names", []))]
            if lacking:
                notes.append(f"`{s}` dropped: not defined by {', '.join(lacking)}")
                continue
            cand.append(s)
        cand = sorted(set(cand))
        entry = {"library": lib, "true_copies": [f"{r['root']}:{r['path']}" for r in true]}
        if not true:
            entry["deferred"] = "no measured true copy (FR-008)"
        elif len(cand) < MIN_REQUIRED:
            entry["deferred"] = f"only {len(cand)} candidate symbols survive (< {MIN_REQUIRED})"
        else:
            cs = set(cand)
            def hits(r):
                return len(cs & set(r["libs"].get(lib, {}).get("defined_names", [])))
            true_min = min(hits(r) for r in true)
            neg_max = max([hits(r) for r in neg] + [LIST_FLOOR - 1])
            required = max(MIN_REQUIRED, neg_max + 1)
            if required > true_min:
                entry["deferred"] = f"no count separates copies (min true {true_min}) from others (max {neg_max})"
            else:
                entry.update(symbols=cand, required=required, true_min=true_min, negative_max=neg_max)
            for r in files:
                h = hits(r)
                if h:
                    prec.append((lib, f"{r['root']}:{r['path']}", r.get("soname"), h, len(cand),
                                 r["libs"].get(lib, {}).get("defined", 0), size,
                                 "true" if r in true else "false",
                                 "match" if "required" in entry and h >= entry["required"] else "no match"))
        entry["notes"] = notes
        selection[lib] = entry
        md.append(f"### {lib}\n")
        if "deferred" in entry:
            md.append(f"**Deferred:** {entry['deferred']}.\n")
        else:
            md.append(f"**Symbols ({len(entry['symbols'])}):** {', '.join('`'+s+'`' for s in entry['symbols'])}\n")
            md.append(f"**Required:** {entry['required']} (every true copy defines at least {entry['true_min']}; "
                      f"no other file defines more than {entry['negative_max']}).\n")
        md.append(f"**True copies measured ({len(true)}):** " + ", ".join(f"`{t}`" for t in entry["true_copies"]) + "\n")
        for n in notes:
            md.append(f"- {n}")
        md.append("")

    os.makedirs(out_dir, exist_ok=True)
    with open(os.path.join(out_dir, "selection.json"), "w") as f:
        json.dump(selection, f, indent=1, sort_keys=True)
        f.write("\n")
    with open(os.path.join(out_dir, "selection.md"), "w") as f:
        f.write("# Selection (spec 1685, T006)\n\nGenerated by `select.py` (research R5).\n\n" + "\n".join(md) + "\n")
    with open(os.path.join(out_dir, "precision.md"), "w") as f:
        f.write("# Precision (spec 1685, T006)\n\nGenerated by `select.py`. Every file defining any chosen symbol.\n"
                "`true` means the file is the library (named by its file name or soname, or defining at least half "
                "its pinned API); `false` means it is not.\n\n")
        f.write("| Library | File | Soname | Chosen defined | Pinned API defined | Class | Outcome |\n|---|---|---|---|---|---|---|\n")
        for lib, path, so, h, n, d, size, cls, out in sorted(prec):
            f.write(f"| {lib} | `{path}` | `{so}` | {h}/{n} | {d}/{size} | {cls} | {out} |\n")
        fp = sum(1 for p in prec if p[7] == "false" and p[8] == "match")
        fn = sum(1 for p in prec if p[7] == "true" and p[8] != "match" and "required" in selection[p[0]])
        f.write(f"\n**False matches: {fp}. True copies not matched: {fn}.**\n")
    for lib, e in selection.items():
        print(f"{lib:9} {'DEFERRED: '+e['deferred'] if 'deferred' in e else str(len(e['symbols']))+' symbols, required '+str(e['required'])+', true copies '+str(len(e['true_copies']))+', neg max '+str(e['negative_max'])}")


if __name__ == "__main__":
    main(*sys.argv[1:])
