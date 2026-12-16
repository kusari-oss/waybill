# Curated parity (T004, FR-009, SC-002)

Measured before any table is deleted. The test is `symbol_fingerprint::tests::s1965_curated_parity`: it reads the pinned snapshot's `symbols/` (corpus commit `f7cf3e7`) from the source tree and compares it with today's two tables. The test is temporary and went with the tables (T030, `33d9253e7`); it runs at any commit from `86b5111dc` to `b6dcba60a`.

```
cargo nextest run -p waybill --bins -E 'test(s1965_curated_parity)' --no-capture
```

**Result: 21 of 21 records** have a curated set in the corpus with:
- the same symbols, sorted;
- the same `required`;
- a `min_share` whose smallest reaching count is exactly that `required`.

| Record (table) | Slug / file | Symbols | `required` | `min_share` |
|---|---|---|---|---|
| zlib (built-in) | zlib / libz | 10 | 8 | 0.8 |
| libcurl (built-in) | **curl** / libcurl | 10 | 8 | 0.8 |
| sqlite (built-in) | sqlite / libsqlite3 | 10 | 8 | 0.8 |
| pcre (built-in) | pcre / libpcre | 10 | 8 | 0.8 |
| pcre2 (built-in) | pcre2 / libpcre2 | 10 | 8 | 0.8 |
| gnutls (built-in) | gnutls / libgnutls | 10 | 8 | 0.8 |
| expat (bundled) | expat / libexpat | 12 | 6 | 0.5 |
| gmp (bundled) | gmp / libgmp | 11 | 6 | 0.5454 |
| libblkid (bundled) | libblkid / libblkid | 12 | 6 | 0.5 |
| libcap (bundled) | libcap / libcap | 10 | 6 | 0.6 |
| libdrm (bundled) | libdrm / libdrm | 12 | 6 | 0.5 |
| libdw (bundled) | libdw / libdw | 12 | 6 | 0.5 |
| libelf (bundled) | libelf / libelf | 12 | 6 | 0.5 |
| liblzma (bundled) | liblzma / liblzma | 12 | 6 | 0.5 |
| libmount (bundled) | libmount / libmount | 12 | 6 | 0.5 |
| libnl (bundled) | libnl / libnl | 12 | 6 | 0.5 |
| libva (bundled) | libva / libva | 11 | 6 | 0.5454 |
| mpfr (bundled) | mpfr / libmpfr | 12 | 6 | 0.5 |
| ncurses (bundled) | ncurses / libncurses | 11 | 6 | 0.5454 |
| numactl (bundled) | numactl / libnuma | 12 | 6 | 0.5 |
| zstd (bundled) | zstd / libzstd | 12 | 6 | 0.5 |

**Why 21, not 22.** The spec's "22 curated records" counted the built-in `openssl` record. Its shared 10 symbols are the defect this work fixes, and OpenSSL's own derived sets replace it (design section 8, row 1), so it has no curated set to match.

**The other 3 curated sets.** The corpus holds 24 curated sets. curl (`libcurl-gnutls`), expat (`libexpatw`) and ncurses (`libncursesw`) each carry a second set for another library file name. Each has the same symbols and `min_share` as its first set, so it matches the same files and changes nothing.
