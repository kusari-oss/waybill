# Census (spec 1685, T001–T007)

**Date:** 2026-12-03. **Reader:** `readelf` only (GNU Binutils 2.42 on Ubuntu 24.04 in CI; 2.40 in `debian:bookworm-slim` locally). **Probe:** `fingerprints.py`, sha256 `26032a8c509dbf95…`; the fixture repository's `census/fingerprints.py` is byte-identical.

## Inputs

| Input | Source | sha256 |
|---|---|---|
| API lists (15) | `extract_api.py`, see `api-sources.md` | per file in `api/sources.json` |
| The existing 7 fingerprints | `existing7.json`, copied from `symbol_fingerprint.rs` (unchanged since `86bce894`) | source `c902a90b…` |
| `sdk.json` | `census-fingerprints` run 47204558058 (`kusari-sandbox/waybill-fixture-therock-sdk`, commit `595a34d`), SDK `therock-dist-linux-gfx1150-7.14.0a20260612.tar.gz` (the `measure-full` pin) | `b8472faf…` |
| `runner.json` | same run: the runner's `/usr/lib` and `/usr/bin` | `3015cf54…` |
| `corpus.json` | `corpus_census.py`, local: 18 cached corpus trees and `image-postgres16` (harness pin `sha256:4c9405bd…`, linux/amd64) | `a476fb2b…` |
| Today's SDK output | `measure-full` run 47189161378, `branch.cdx.json` (spec 1684's head `69e6453c`, the content of main `2e0a8c18`) | — |

## What was measured

| Root | ELF files | Overlapping a pinned API (defined or imported) |
|---|---|---|
| SDK | 1,708 | 85 |
| Runner `/usr/lib` | 3,584 | 204 |
| Runner `/usr/bin` | 882 | 115 |
| `image-postgres16` | 911 | 80 |
| 17 corpus source trees | 0 | 0 |

**Control on the zero:** the corpus trees hold 13,947 files, the same number inside the container as on the host, and none begins with the ELF magic, by `head -c4` on both sides. The trees are source repositories. Precision therefore rests on the runner's distribution and `image-postgres16`, which together hold 5,377 ELF files.

**Probe cost:** the SDK took 9.7 s and 283 MB RSS; the runner 2 min 41 s.

## FR-001a / FR-001b: what the SDK ships and what waybill says today (`join_gap.py`)

Every SDK file defining at least 3 of a library's pinned API is one of 18 private copies under `lib/rocm_sysdeps/lib/`, each with a `librocm_sysdeps_` soname:

| Library | File (soname) | Pinned API defined | Today |
|---|---|---|---|
| libdrm | `librocm_sysdeps_drm.so.2` | 212/212 | pkg-config record `libdrm` |
| libelf | `librocm_sysdeps_elf.so.1` | 111/111 | pkg-config record |
| libdw | `librocm_sysdeps_dw.so.1` | 237/237 | pkg-config record |
| expat | `librocm_sysdeps_expat.so.1` | 67/67 | pkg-config record |
| gmp | `librocm_sysdeps_gmp.so.10` | 296/296 | pkg-config record |
| liblzma | `librocm_sysdeps_liblzma.so.5` | 114/114 | pkg-config record |
| mpfr | `librocm_sysdeps_mpfr.so.6` | 327/345 | pkg-config record |
| ncurses | `librocm_sysdeps_ncursesw.so.6` | 730/953 | pkg-config record |
| numactl | `librocm_sysdeps_numa.so.1` | 92/92 | pkg-config record |
| libva | `librocm_sysdeps_va.so.2` | 63/63 | pkg-config record |
| zstd | `librocm_sysdeps_zstd.so.1` | 67/67 | CMake package-version record |
| **libblkid** | `librocm_sysdeps_blkid.so.1` | 101/101 | **only** `pkg:generic/rocm_sysdeps_blkid@2.42.1`: a renamed `.pc` |
| **libmount** | `librocm_sysdeps_mount.so.1` | 259/259 | **only** `pkg:generic/rocm_sysdeps_mount@2.42.1`: a renamed `.pc` |
| **libcap** | `librocm_sysdeps_cap.so.2` | 64/64 | **nothing** but the file component |
| **libnl** | `librocm_sysdeps_nl_3.so.200` | 331/331 | **nothing** but the file component |
| (ncurses project) | `…_formw.so.6`, `…_menuw.so.6`, `…_panelw.so.6` | 85, 65, 18 of the project map | pkg-config records `formw`, `menuw`, `panelw`: upstream's own names for separate libraries; not counted as a gap |

**SC-001's before count:** 4 copies. Two have no identity (libcap, libnl). Two have only an identity no advisory matches (libblkid, libmount). The Clarification of 2026-12-03 (FR-013) decides the second pair.

**The T004 stop point does not apply:** the gap is not empty.

## FR-012: the existing 7 fingerprints on imports alone

These are files matching an existing fingerprint under today's rule (any `.dynsym` entry) whose **defined** symbols would not match:

| Root | Import-only matches |
|---|---|
| SDK | 1: `lib/librocprof-sys.so.1.7.0` → sqlite |
| Runner | 28: sqlite 11, libcurl 8, gnutls 5, pcre2 4 (for example `/usr/bin/curl` → libcurl, `gpg` → sqlite, `php8.3` → pcre2) |
| `image-postgres16` | 3: `gpg` → sqlite, `libcrypto.so.3` → zlib, `liblastlog2.so.2.0.0` → sqlite |

**In today's SDK output:** `pkg:generic/sqlite` (fingerprint, 9/10) lists `lib/librocprof-sys.so.1.7.0` among its source files beside the real `librocm_sysdeps_sqlite3.so`, because that program *imports* sqlite. This spec leaves the 7 unchanged (Clarification Q1); a follow-up issue is filed at close-out (T022).

## FR-001c: selection and precision (`select.py`)

See `selection.md` and `precision.md`.
- **All 15 libraries get a fingerprint.** None is deferred.
- **Required count:** 6 for every one. Every true copy defines 10–12 of its chosen symbols, and no other file defines more than 2.
- **Matches:** 0 false; no true copy is left unmatched.

**True copies outside the SDK include two static copies that export their library:**
- `python3/dist-packages/zstandard/_cffi…so` defines all 67 zstd API symbols;
- `snapd/snap-confine` defines 54 of libcap's 64.

**Control:** these files define part of ncurses' project-wide map without being ncurses, and each was compared symbol by symbol:
- `libtinfo`, `libform(w)`, `libmenu(w)`, `libpanel(w)` and `libtic`;
- `bash`, `vim.basic`, `pinentry-curses` and `watch`, which define the termcap variables `BC`/`PC`/`UP`.

Each scores 0 on ncurses' chosen core.

**Dropped candidates** (from `selection.md`):
- `__gmpn_add_n` and `vaCreateSurfaces`: not in the parsed API. gmp declares `mpn_*` through a macro, and va.h's declaration spans lines.
- `cap_get_file` and `cap_set_file`: not defined by `snap-confine`.
- `keypad`: not defined by Ubuntu's or Debian's termlib-split `libncurses(w)`.

## FR-001d: golden predictions (`predict_goldens.py`)

**0 of 28 goldens change.**
- **What matches:** 7 corpus files match a selected fingerprint, all in `image-postgres16`: libblkid, libcap, gmp, liblzma, libmount, ncursesw and zstd under `usr/lib/x86_64-linux-gnu/`.
- **Why nothing changes:** no golden names any of them. They are files the dpkg database owns, which waybill never scans as binaries.

**SC-004's prediction:** 84 of 84 golden files byte-identical.
