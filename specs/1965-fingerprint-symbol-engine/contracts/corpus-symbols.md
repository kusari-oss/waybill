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

## What waybill does with it

- **Reads:** `symbols/` from the embedded snapshot, the cache, a fetched commit (`--corpus-rev`, `waybill corpus update`) and a local source's `symbols/` subdirectory.
- **Never reads:** `observations/` and `measurements/`.
- **Refuses at load:** two slugs whose sets share a symbol, naming both and the symbol (FR-004).
- **Matches:** a set is reached when the file defines at least `min_share` of its `defined`, compared exactly to four places. A library is identified when any of its sets is reached (FR-007).
- **Ignores for matching:** `builds` and `curated`, which are review data, and `versions` (kusari-sandbox/waybill-fingerprints#7), which is slice 3's. All three are decoded, so an unknown field in them is still refused.

## Compatibility

- Builds of waybill from spec 1962 on (the 2026-12-16 nightly is the first; no release yet) read only `libraries/`. A commit with these changes stays readable to them: `symbols/` is a new directory they ignore, and `curl`'s extra name is data they already understand.
- The corpus repository's own checks (`derive_symbols.py`, the schema) should accept `names` and validate `symbols/index.json` against the files present.
