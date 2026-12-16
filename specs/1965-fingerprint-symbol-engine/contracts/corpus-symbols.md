# Contract: the symbol sets waybill reads from the identity corpus (spec 1965)

This is the corpus format spec 1965 reads, and the change the corpus repository makes first (Decision 10). It is written for the corpus repository's session as much as for waybill.

## Layout

```
symbols/
  index.json          # new: {"version": 1, "entries": [{"slug": "<slug>", "path": "<slug>.json"}, …]}
  <slug>.json         # as at ada683a, plus the optional `names` below
libraries/            # unchanged, except curl's names
```

- **`symbols/index.json`:** the same shape as `libraries/index.json`. It lists every `symbols/<slug>.json` and nothing else. `version` is `1`.
  - **Refusals:** waybill refuses an index it does not know the version of, a listed file that is missing, a file whose `slug` differs from its index line, and an unknown field anywhere.
- **`symbols/<slug>.json`:** `schema/symbol-sets.v1.json` at `ada683a`, plus one optional field:
  - `names`: an array of strings, unique, each matching `^\S+$`. These are the names installed-library records (pkg-config modules, CMake packages) give this library, used to join a fingerprint match with such a record (spec 1685). Required in practice for a library with no `libraries/` entry.
- **`libraries/curl.json`:** `names` becomes `["curl", "libcurl"]` (Decision 4). `libcurl` is pkg-config's module name and the name today's built-in record used.

## The names to add (from waybill's bundled table, `bundled_fingerprints.rs` at `2f1e01b7`)

| `symbols/<slug>.json` | `names` |
|---|---|
| libblkid | `["blkid"]` |
| libcap | `["libcap"]` |
| libdrm | `["libdrm"]` |
| libdw | `["libdw"]` |
| libelf | `["libelf"]` |
| libmount | `["mount"]` |
| libnl | `["libnl-3.0"]` |
| libva | `["libva"]` |
| mpfr | `["mpfr"]` |
| numactl | `["numa"]` |
| zstd | `["libzstd", "zstd"]` |

The other four bundled libraries (expat, gmp, liblzma, ncurses) already list the same names in their `libraries/` entry. waybill takes a library's names from both files, so they need nothing in `symbols/`.

## Names for the libraries the old built-in records covered (census, T039)

waybill joins a fingerprint match with an installed-library record by `names` (spec 1685) for **every** library with symbol sets; before spec 1965 only the 15 bundled ones were joined. A record whose name a library does not list counts as unrelated, and when it lists only the matched file it is renamed `pkg:generic/<slug>@<version>` (C253), the rule meant for renamed copies such as `rocm_sysdeps_blkid.pc`. The census found this on the Homebrew Cellar: `sqlite3.pc` renamed `pkg:generic/sqlite@3.54.1` (`measurements/census.md`). So each such library needs, in `symbols/<slug>.json` `names`, every name it is installed under:

| `symbols/<slug>.json` | `names` | Source |
|---|---|---|
| sqlite | `["sqlite3"]` | measured: Cellar `sqlite3.pc`; SDK CMake package `sqlite3` |
| openssl | `["libcrypto", "libssl"]` | `libssl` measured (Cellar `openssl@3`, `openssl@4`); `libcrypto`, OpenSSL's own `.pc` |
| libressl | `["libcrypto", "libssl", "libtls"]` | measured: Cellar `libressl` |
| pcre2 | `["libpcre2-8", "libpcre2-16", "libpcre2-32", "libpcre2-posix"]` | `libpcre2-8` measured (Cellar); the rest, PCRE2's own `.pc` files (not measured here) |
| pcre | `["libpcre", "libpcre16", "libpcre32", "libpcrecpp", "libpcreposix"]` | PCRE's own `.pc` files (not measured here) |

`openssl`, `curl`/`libcurl`, `zlib`, `gnutls`, `expat`, `gmp`, `liblzma` and `ncurses` are already in `libraries/`. BoringSSL installs no pkg-config module. LibreSSL also installs an `openssl.pc`; no census record under that name listed a LibreSSL file, so it is left out.

**A name two libraries list joins neither** (corrected after the re-run, census.md). `libcrypto` and `libssl` are OpenSSL's and LibreSSL's. Joining a match into a record keeps the record's name, so a match joined into `pkg:generic/libssl@3.5.10` leaves a component that no longer says which fork it is. waybill counts such a record `ambiguous`: it neither takes the match nor is renamed, and the match keeps its library's name. The names stay in the data: they are true, and slice 3's identity candidates can use them.

## What waybill does with it

- **Reads:** `symbols/` from the embedded snapshot, the cache, a fetched commit (`--corpus-rev`, `waybill corpus update`) and a local source's `symbols/` subdirectory.
- **Never reads:** `observations/` and `measurements/`.
- **Refuses at load:** two slugs whose sets share a symbol, naming both and the symbol (FR-004).
- **Matches:** a set is reached when the file defines at least `min_share` of its `defined`, compared exactly to four places. A library is identified when any of its sets is reached (FR-007).
- **Ignores for matching:** `builds` and `curated`, which are review data, and `versions` (kusari-sandbox/waybill-fingerprints#7), which is slice 3's. All three are decoded, so an unknown field in them is still refused.

## Compatibility

- Builds of waybill from spec 1962 on (the 2026-12-16 nightly is the first; no release yet) read only `libraries/`. A commit with these changes stays readable to them: `symbols/` is a new directory they ignore, and `curl`'s extra name is data they already understand.
- The corpus repository's own checks (`derive_symbols.py`, the schema) should accept `names` and validate `symbols/index.json` against the files present.
