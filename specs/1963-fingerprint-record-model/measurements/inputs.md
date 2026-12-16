# Census inputs (spec 1963 T003, T008)

Every input the census read, as the runs recorded them. The census workflow and its scripts are in `kusari-sandbox/waybill-fixture-therock-sdk`:
- `.github/workflows/census-1963.yml`;
- `census/fingerprint_records.py`;
- `census/defined_symbols.py` (spec 1688's readers, imported);
- `census/fingerprint_records/` (owner listings, static controls);
- `census/records-1963.json`, a byte-identical copy of `records.json` (SHA-256 `0b67d6691781eb63fa7ea9b4cfe39218def2cd446018599c760c0aa72937feb5` on both sides).

## Runs

| Run | Fixture commit | Jobs | Used for |
|---|---|---|---|
| 49677796700 | `47c2ecf` | linux, macos (windows failed: it assumed Git for Windows' old `mingw64/bin` layout) | Linux and macOS tables |
| 49678606306 | `e1b81a6` | windows only (failed in the root-listing step; it showed the layout had moved) | nothing |
| 49678978983 | `bb863a7` | windows | Windows tables |
| 49681501036 | `bb863a7` | all three | the reproduction (T017, `reproduce.md`) |

Between `47c2ecf` and `bb863a7`, the probe changed only:
- what it writes when a guard fails (now the output, then the failure);
- a per-root `error_paths` field.

Per-file results are computed by the same code at both commits. Every run builds waybill at the spec's base, `5dee7bbc7f1a3081f94c3f9e7bda5c68a88f9110`, for the known-answer scans.

## Tools

| Job | Reader | Version |
|---|---|---|
| linux (`ubuntu-24.04`) | `readelf` | GNU Binutils for Ubuntu 2.42 |
| macos (`macos-latest`, macOS 26.7.3) | `nm`, `otool` | Apple LLVM `nm` |
| windows (`windows-latest`) | `llvm-readobj` | the runner's LLVM |

## Linux

| Root | Source | Pinned by | Contents |
|---|---|---|---|
| `sdk` | `therock-dist-linux-gfx1150-7.14.0a20260612.tar.gz` | S3 version `nC_zQeaccuo2uqpYvvLJV2rismYLhW5t`, SHA-256 `efeb6b07211030d0dea0f89e15017fe269f80c8811e22b61799bfb32b0c8bc5a` | TheRock SDK, 1,708 ELF files |
| `usr-lib`, `usr-bin` | the runner's `/usr/lib`, `/usr/bin` | Ubuntu 24.04 (`ID=ubuntu`, `VERSION_ID=24.04`) | OpenSSL 3.0.13, zlib 1.3 |
| `postgres16` | `postgres:16` | `sha256:4c9405bdf36a7a96c5637acec4b39545681f0d2154a7b1e622890607aad6bf56` | Debian; OpenSSL 3.5.6, zlib 1.3.1 |
| `bullseye` | `debian:bullseye` | `sha256:6f519a81440354a85eb592c5f32109ab80605f6b892455983a6f618bf87fabe9` | OpenSSL 1.1.1w, zlib 1.2.11 |
| `alpine-3.12` | `alpine:3.12` | `sha256:c75ac27b49326926b803b9ed43bf088bc220d22556de1bc5f72d742c91398f69` | OpenSSL 1.1.1n, LibreSSL 3.1.2, zlib 1.2.12 |
| `alpine-3.16` | `alpine:3.16` | `sha256:452e7292acee0ee16c332324d7de05fa2c99f9994ecc9f0779c602916a672ae4` | OpenSSL 1.1.1w, LibreSSL 3.5.3, zlib 1.2.12 |
| `alpine-3.18` | `alpine:3.18` | `sha256:de0eb0b3f2a47ba1eb89389859a9bd88b28e82f5826b6969ad604979713c2d4f` | OpenSSL 3.1.8, LibreSSL 3.7.3, zlib 1.2.13 |
| `alpine-3.20` | `alpine:3.20` | `sha256:d9e853e87e55526f6b2917df91a2115c36dd7c696a35be12163d44e6e2a4b6bc` | OpenSSL 3.3.7, LibreSSL 3.8.4, zlib 1.3.2 |
| `alpine-3.22` | `alpine:3.22` | `sha256:49340b346798875b5592e5d420241f2f9cfba5f47e62ebb1446a1b34734e898f` | OpenSSL 3.5.9, LibreSSL 4.1.2, zlib 1.3.2 |
| `boringssl` | Ubuntu 24.04 `android-libboringssl` 14.0.0+r11-4build1 | `.deb` SHA-256 `5a86010e17484a0e7814d4976d21605fc8d75a4fa76dd8d02afa5aae61442099` | `libcrypto.so.0`, `libssl.so.0` |
| `static` | built in `alpine:3.22` from `census/fingerprint_records/static-*.c` | file SHA-256s in the run's `inputs.txt` | a static zlib and a static OpenSSL TLS program, each also stripped; a copy of Alpine's `libcrypto.so.3` and `libz.so.1.4`, each also put through `strip --strip-all` |

Notes on the inputs:
- **Package versions.** The Alpine versions are what `apk` installed in the image at run time: LibreSSL comes from the release's own repository by its version-named packages (`libressl<v>-libcrypto`, `-libssl`, `-libtls`). Owners and versions come from each package manager's database (`owners-*.tsv` in the run's artifact).
- **The static build upgraded zlib.** It installed `zlib-dev` and `zlib-static`, which moved zlib to 1.4 (`libz.so.1.4`).
- **The static owner listing.** It recorded package descriptions where versions belong, so static versions are unknown (`census.py` drops them).
- **Stripping changed nothing for Alpine's shared libraries.** `strip --strip-all` left them byte-identical (same SHA-256): Alpine ships them stripped already. The static programs carry the stripped control.

## macOS

| Root | Contents |
|---|---|
| `brew-cellar` | the runner's whole Homebrew Cellar, 1,338 thin Mach-O files, after `brew install libressl`: OpenSSL 3.5.10 (`openssl@3`), OpenSSL 4.1.1 (`openssl@4`), LibreSSL 4.4.1, and every other installed formula |

## Windows

Probing whole installations, not one directory, follows from run 49678606306. Git for Windows 2.56.1 ships no DLLs in `mingw64/bin`; it uses `ucrt64/` and `usr/bin`.

| Root | Contents |
|---|---|
| `system32-dlls` | top-level `*.dll` of `C:\Windows\System32` (3,431 PE files, 36 that `llvm-readobj` could not read), including Windows' own LibreSSL 3.8.2 `libcrypto.dll` |
| `git` | `C:\Program Files\Git`, Git for Windows 2.56.1: OpenSSL 4.1.0 (`ucrt64/bin/libcrypto-4-x64.dll`, `usr/bin/msys-crypto-4.dll`), curl, expat, liblzma, pcre2, zlib, zstd, sqlite |
| `strawberry` | `C:\Strawberry`: OpenSSL 3.3.0, curl, expat, liblzma, pcre, zlib, zstd |
| `openssl` | `C:\Program Files\OpenSSL`: OpenSSL 3.6.5 |

On Windows, identity and version come from each file's own banner (`census.py known()`), and the banner is then not counted as a discriminator for that file.

## Local (T006, T007)

| Probe | Inputs |
|---|---|
| `homebrew_overlap.sh` | this host's Homebrew `openssl@3` 3.6.5, `gnutls` 3.8.13_2, `sqlite` 3.54.1, `pcre2` 10.49, with the census probe at fixture commit `e1b81a6` |
| `ledgers.py` | OpenSSL `util/lib{crypto,ssl}.num` at `OpenSSL_1_1_1w`, `openssl-3.0.22`, `-3.1.8`, `-3.2.6`, `-3.3.7`, `-3.4.8`, `-3.5.10`, `-3.6.5`, `-4.0.4`, `-4.1.1`; zlib `zlib.map` at `v1.4`. Commits and SHA-256s are in `ledgers.json` |
