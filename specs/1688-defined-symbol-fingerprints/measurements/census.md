# Census (spec 1688, T001–T004)

**Date:** 2026-12-04. **Run:** `census-defined` 47270533493 (`kusari-sandbox/waybill-fixture-therock-sdk`, commit `6d3500f`), probe only (no waybill refs).

## Inputs

| Input | Source | sha256 |
|---|---|---|
| `defined_symbols.py` | byte-identical to the fixture repository's `census/defined_symbols.py` (`cmp`) | `c50748bc…` |
| `existing7.json` | the 7 built-in fingerprints, copied from `symbol_fingerprint.rs` for spec 1685; re-checked equal to the source on 2026-12-04 | `fee4473e…` |
| `bundled15.json` | spec 1685's 15, symbols and required counts from its `selection.json` | `846c2802…` |
| `census/linux.json` | the linux job: readelf 2.42 (Ubuntu 24.04) | `36e41111…` |
| `census/macos.json` | the macos job: Apple `nm` (llvm-nm) | `968d9f38…` |
| `census/windows.json` | the windows job: `llvm-readobj` (LLVM on the image). Committed with LF line endings (`.gitattributes`); the artifact as written on Windows, with CRLF, is `fae1fec2…` | `3311eb64…` |

**The probe's hash on Windows** is `e4478646…`: the checkout converts line endings to CRLF, and hashing the committed file with CRLF endings gives that exact value.

**The SDK** is the `measure-full` pin, `therock-dist-linux-gfx1150-7.14.0a20260612.tar.gz` (3,317,540,625 bytes). **`postgres:16`** is the corpus harness pin, `sha256:4c9405bd…` (linux/amd64).

## FR-001a / FR-001b: matches on all symbols against defined symbols

| Root | Format | Files read | Match, all symbols | Match, defined only | Lost |
|---|---|---|---|---|---|
| SDK | ELF | 1,708 | 4 | 3 | **1** |
| runner `/usr/lib` | ELF | 3,584 | 26 | 7 | **19** |
| runner `/usr/bin` | ELF | 882 | 9 | 0 | **9** |
| `postgres:16` | ELF | 911 | 7 | 4 | **3** |
| macOS Homebrew Cellar | Mach-O | 1,333 | 26 | 5 | **21** |
| macOS `/usr/bin`, `/usr/lib`, `/usr/libexec` | Mach-O | 28 thin (1,283 universal, not read) | 0 | 0 | 0 |
| Windows System32 DLLs | PE | 3,396 | 3 | 3 | 0 |
| Windows Git `usr/bin` | PE | 321 | 5 | 5 | 0 |
| Windows Strawberry `c/bin` | PE | 160 | 5 | 5 | 0 |

- **No match is gained.** Every defined-only match is also an any-symbol match, on every root.
- **The ELF counts reproduce spec 1685's census exactly:** SDK 1, runner 28, `postgres:16` 3.
- **PE loses nothing**, as expected: an export is defined by construction.
- **Not read:**
  - **Universal Mach-O** (1,283 macOS system files, 30 in Homebrew): waybill does not read their symbols either.
  - **18 PE files under the runner's `/usr/lib`:** the linux job has no PE reader.
  - **37 PE files** where `llvm-readobj` failed: 36 in System32 and Strawberry's `patch.exe`. The PE rule does not change.
- **The Git for Windows `mingw64/bin` directory** is not on the `windows-latest` image; the job lists the roots it found.

### Lost: files that only import the library (all of them)

**SDK:** `lib/librocprof-sys.so.1.7.0` → sqlite.

**Runner `/usr/bin`:** `buildah`, `gpg`, `podman`, `skopeo`, `sqlite3` → sqlite; `curl` → libcurl; `php8.3`, `php-cgi8.3`, `phpdbg8.3` → pcre2.

**Runner `/usr/lib`:**
- → sqlite: `firefox/libxul.so`, `php/20230831/sqlite3.so`, `python3.12/lib-dynload/_sqlite3.cpython-312-x86_64-linux-gnu.so`, `x86_64-linux-gnu/fwupd-2.0.20/libfwupdengine.so`, `x86_64-linux-gnu/fwupd-2.0.20/libfwupdplugin.so`, `x86_64-linux-gnu/librpm.so.9.4.1`;
- → libcurl: `apache2/modules/mod_md.so`, `git-core/git-http-fetch`, `git-core/git-http-push`, `git-core/git-remote-http`, `php/20230831/curl.so`, `x86_64-linux-gnu/libdebuginfod-0.190.so`, `x86_64-linux-gnu/libmediainfo.so.0.0.0`;
- → gnutls: `x86_64-linux-gnu/libaria2.so.0.0.0`, `libcups.so.2`, `libcurl-gnutls.so.4.8.0`, `libldap.so.2.0.200`, `libsybdb.so.5.1.0`;
- → pcre2: `cgi-bin/php8.3`.

**`postgres:16`:** `usr/bin/gpg` → sqlite; `usr/lib/x86_64-linux-gnu/libcrypto.so.3` → zlib; `usr/lib/x86_64-linux-gnu/liblastlog2.so.2.0.0` → sqlite.

**macOS Homebrew Cellar:**
- → zlib: `cmake/4.5.1/bin/{ccmake,cmake,cpack,ctest}`;
- → openssl: `cryptography/50.0.2_2/…/_rust.abi3.so`, `…/_rust.abi3t.so`;
- → libcurl: `curl/8.23.0/bin/curl`, `git/2.56.1/libexec/git-core/{git-http-fetch,git-http-push,git-imap-send,git-remote-http}`, `libpq/19.0/lib/libpq-oauth.dylib`;
- → sqlite: `gnupg/2.5.24_1/bin/gpg`, `node@24/24.22.3_1/lib/libnode.137.dylib`, `python@3.14/…/_sqlite3.cpython-314-darwin.so`, `python@3.15/…/_sqlite3.cpython-315-darwin.so`;
- → gnutls: `gnutls/3.8.14/bin/{gnutls-cli,gnutls-cli-debug,gnutls-serv}`;
- → pcre2: `pcre2/10.49/bin/{pcre2grep,pcre2test}`.

`libcurl-gnutls.so.4.8.0` loses only its gnutls match; it keeps libcurl, which it defines.

### Kept: the real copies (SC-002's list, checked in T016)

- **SDK:** `lib/rocm_sysdeps/lib/librocm_sysdeps_sqlite3.so` → sqlite; `lib/rocm_sysdeps/lib/librocm_sysdeps_z.so.1.3.2` and `lib/rdc/grpc/lib/rocm_sysdeps/lib/librocm_sysdeps_z.so.1.3.2` → zlib.
- **Runner `/usr/lib`:** `firefox/libmozsqlite3.so`, `x86_64-linux-gnu/libsqlite3.so.0.8.6` → sqlite; `libcurl.so.4.8.0`, `libcurl-gnutls.so.4.8.0` → libcurl; `libgnutls.so.30.37.1` → gnutls; `libpcre2-8.so.0.11.2` → pcre2; `libz.so.1.3` → zlib.
- **`postgres:16`:** `libgnutls.so.30.40.3`, `libpcre2-8.so.0.14.0`, `libsqlite3.so.0.8.6`, `libz.so.1.3.1` (all under `usr/lib/x86_64-linux-gnu/`).
- **macOS Homebrew:** `curl/8.23.0/lib/libcurl.4.dylib`, `gnutls/3.8.14/lib/libgnutls.30.dylib`, `pcre2/10.49/lib/libpcre2-8.0.dylib`, `sqlite/3.54.1/lib/libsqlite3.3.54.1.dylib`, and `sqlite/3.54.1/bin/sqlite3` (it defines sqlite's API: a static copy).
- **Windows System32:** `winsqlite3.dll`, `SearchIndexerCore.dll`, `StateRepository.Core.dll` → sqlite.
- **Windows Git `usr/bin`:** `msys-gnutls-30.dll`, `msys-pcre-1.dll`, `msys-pcre2-8-0.dll`, `msys-sqlite3-0.dll`, `msys-z.dll`.
- **Windows Strawberry `c/bin`:** `libcurl-4.dll`, `libgnutls-30.dll`, `libpcre-1.dll`, `zlib1.dll`, `zlib1__.dll`.

## FR-007: spec 1685's 15 on Mach-O and PE defined symbols

Recorded only, as the spec decided; the 15 stay ELF-only.

| Root | Files | Matches |
|---|---|---|
| macOS Homebrew | 9 | `liblzma` (`xz/5.8.4/lib/liblzma.5.dylib`, and `cmake/4.5.1/bin/{ccmake,cmake,cpack,ctest}`, which embed it), `gmp`, `mpfr`, `zstd` (`libzstd.1.5.7.dylib`, `p7zip/17.06/lib/p7zip/7z.so`) |
| Windows Git `usr/bin` | 6 | `msys-expat-1.dll`, `msys-gmp-10.dll`, `msys-lzma-5.dll`, `msys-mpfr-6.dll`, `msys-ncursesw6.dll`, `msys-zstd-1.dll` |
| Windows Strawberry `c/bin` | 8 | `libexpat-1.dll`, `libexpat-1__.dll`, `libgmp-10.dll`, `liblzma-5.dll`, `liblzma-5__.dll`, `libmpfr-6.dll`, `libncursesw6.dll`, `libzstd.dll` |

All 23 are the libraries themselves, or programs embedding them. Extending the 15 beyond ELF is a follow-up (T018).

## FR-001d: the external corpus

At the pin (`tests/fingerprints.rev` = `fff39c6a…`), `kusari-sandbox/mikebom-fingerprints` holds 7 v1 records in `corpus/*.json`. Their `symbols` and `min_symbols` equal `existing7.json` for all 7 libraries (compared 2026-12-04), and there are no v2 records. The corpus's census is therefore the table above. (The default source URL names a repository that does not exist: #1825.)

## FR-001c / T004: the predictions

**The SDK** (`join_before.py census/linux.json <branch.cdx.json>`; `measure-full` run 47270562726, both refs `main` = `a3002a67`):

| File | Library | Any | Defined | Today | Predicted |
|---|---|---|---|---|---|
| `lib/librocprof-sys.so.1.7.0` | sqlite | 9 | 0 | fingerprint: `pkg:generic/sqlite` | the file leaves the component (1 file remains) |

The 3 other SDK pairs (one sqlite, two zlib) define all 10 symbols and do not change.

**What that means for the document, in full:**
- `pkg:generic/sqlite`'s `waybill:source-files` becomes `["lib/rocm_sysdeps/lib/librocm_sysdeps_sqlite3.so"]`, and `librocprof-sys.so.1.7.0` leaves its evidence.
- Its `waybill:fingerprint-symbols-matched` changes from `9/10` (today taken from `librocprof-sys`, the first file) to `10/10`.
- It keeps its single relationship (the SDK root depends on it) and its two `compositions` entries.
- Nothing else changes.
- Spec 1685's annotations (`12/12`, `11/11`, …) read `defined_symbols`, which is unchanged.

**The goldens:** 0 changes. No golden carries `waybill:fingerprint-symbols-matched`, `-confidence`, `-corpus-sha`, `-also-matched` or the `symbol-fingerprint` technique (87 files). The names searched for are the ones `waybill-cli/src` emits, and `tests/bundled_fingerprints.rs` and `tests/merged_binary_evidence.rs` contain them (positive control).

## T006: tests affected

- **Literal symbol names:** no existing test passes a built-in fingerprint symbol in the `undefined` list of `elf_shared_lib_with_dynsym`, `elf_bundled_lib` or `macho_dylib_with_symbols` (scripted search of `waybill-cli/tests/` and `binary/`).
- **What that search cannot see:** symbol lists passed through constants or variables.
- **Expected:** none. The full gate after T007 is the decisive check, and any test whose result changes is listed in `after.md`.
