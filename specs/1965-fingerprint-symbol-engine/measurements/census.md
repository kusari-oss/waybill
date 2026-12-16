# The census with this branch (T039, SC-001, SC-003)

## Runs

| | waybill | census-1963 run | roots scanned |
|---|---|---|---|
| base | `2f1e01b7` (main) | 49729332976 | 17, every scan exit 0 |
| head | `d3d044ca` (this branch) | 49729343872 | 17, every scan exit 0 |

The roots: the TheRock SDK, the runner's `/usr/lib` and `/usr/bin`, `postgres:16`, Debian bullseye, five Alpine releases with LibreSSL, Ubuntu's BoringSSL package, the static and stripped controls (`static`), the Homebrew Cellar (macOS), System32's DLLs, Git for Windows, Strawberry Perl and the Windows OpenSSL install. Each scan: `--offline sbom scan --no-deep-hash`, CycloneDX.

```
python3 -I -B specs/1965-fingerprint-symbol-engine/measurements/census_compare.py \
    --base <base artifacts> --head <head artifacts> --corpus-repo <corpus clone> [--detail]
```

**Method.** A document cannot say which technique named a library on which file: one component per package URL lists every file of it, so a file named only by its version string shares `pkg:generic/openssl@3.5.10` with files whose symbols matched. (The script's first version counted components carrying C283 per file and reported 3 "disagreements" that were exactly this.) So the comparison is per file, by name: a library is named on a file when a non-file-level `pkg:generic/` component whose name is the library's slug or one of its `names` lists the file. Files are joined with the prediction by SHA-256, from each scan's file-level components.

## Against the prediction (`predicted_census.json`, T005)

- **70 predicted files waybill scanned:** 66 named exactly as predicted, **0 missing a predicted library**, 4 named a library the prediction does not give. The 4 are OpenSSL's own `openssl` program (`openssl@3` and `openssl@4` in the Cellar, `/usr/bin/openssl`, `bin/openssl.exe`): named OpenSSL at base and head by their version string. The prediction is symbols only.
- **175 predicted files not scanned:**
  - in a scanned root but with no file-level component: Alpine (61), bullseye (13), `postgres:16` (18). Their package databases claim them, so the binary tier does not read them (the 1963 known-answer check's first explanation).
  - in roots the census's waybill step does not scan: the seven `boringssl-<release>` extractions, Electron, three grpcio wheels, the static BoringSSL and LibreSSL builds, Ubuntu 16.04 and Debian stretch. The matcher's rule on those files is checked by the prediction itself (T005, known answer 110 of 110) and by `fingerprint_symbol_sets.rs`.

## SC-001: forks

| | files naming a fork | by two forks | a fork's file named another fork |
|---|---|---|---|
| base | 52 (openssl 44, libressl 2, boringssl 4) | 2 | 2: LibreSSL's `ocspcheck` and `openssl` in the Cellar, named OpenSSL by the old shared record |
| head | 66 (openssl 54, libressl 6, boringssl 6) | **0** | **0** |

## Base → head, per file, by name

Every change is one the spec predicted (design section 8); none is removed except LibreSSL's two tools' wrong name.

| Root | Change | Files | Kind |
|---|---|---|---|
| Cellar | `openssl` → `libressl` | `libressl/4.4.1/bin/{ocspcheck,openssl}` | LibreSSL's tools are LibreSSL |
| Cellar | + libressl | `libssl.60.dylib`, `libtls.33.dylib` (4/4) | fork's own sets |
| Cellar | + openssl | `libssl.{3,4}.dylib` (151/151) | OpenSSL's libraries named |
| `/usr/lib` | + openssl | `libssl.so.3` | |
| Git for Windows | + openssl | `libssl-4-x64.dll` ×2, `msys-ssl-4.dll` | |
| OpenSSL install | + openssl | `libssl-3-x64.dll` ×2 | |
| Strawberry Perl | + openssl | `libssl-3-x64__.dll` | |
| `boringssl` | + boringssl | Android `libcrypto.so.0`, `libssl.so.0` (289/289) | |
| Cellar | + liblzma | CMake's `ccmake`, `cmake`, `cpack`, `ctest` (6/12) | Mach-O, bundled set |
| Cellar | + zstd | `libzstd.1.6.0.dylib`, p7zip's `7z.so` (12/12) | Mach-O |
| Git for Windows | + zstd, + mpfr | `libzstd.dll` ×2, `msys-zstd-1.dll`; `msys-mpfr-6.dll` | PE |
| Strawberry Perl | + zstd, + mpfr | `libzstd.dll` ×3; `libmpfr-6.dll` ×2 | PE |
| `static` | + openssl, + zlib | `waybill-fixture-static-sha256` (356/534), `waybill-fixture-static-zlib` | `.symtab`, static code |
| `/usr/lib` | + zstd | GRUB's `i386-pc/zstd.mod`, `x86_64-efi/zstd.mod` (8/12) | `.symtab`: GRUB modules carry zstd's decompressor |
| Cellar | + sqlite (rename) | `sqlite/3.54.1/lib/pkgconfig/sqlite3.pc` | **finding**, below |

Files already named by a version string (Mach-O and PE copies of gmp, mpfr, curl, gnutls, expat, ncurses, and the libraries' `libcrypto`s) now also carry C283 on their component; they are not counted per file, for the reason under Method.

## Finding: sqlite's record renamed

Spec 1685's reconciliation (a fingerprint match joins an installed-library record that lists its file) now applies to every library with symbol sets; before this spec it applied only to the 15 bundled ones. It decides by the library's `names`, and the libraries carried over from the 7 built-in records have only their `libraries/` (banner) names. So:

- **Cellar:** the pkg-config record `pkg:generic/sqlite3@3.54.1` (listing the dylib, `sqlite3.pc` and CMake's `FindSQLite3.cmake` reference) is renamed `pkg:generic/sqlite@3.54.1` with `waybill:record-declared-name: sqlite3` (C253), the rule meant for renamed copies such as `rocm_sysdeps_blkid.pc`. The CMake reference splits off as its own `pkg:generic/sqlite3`. The reconciliation census line: base `merged=0 renamed=0 name_unrelated=0`, head `merged=2 renamed=1 name_unrelated=5`.
- **Not merged** (`name_unrelated`, no document change from base): records `libpcre2-8@10.49`, `libssl@3.5.10`, `libssl@4.1.1`, LibreSSL's `libcrypto@4.4.1`, `libssl@4.4.1`, `libtls@4.4.1` in the Cellar; on the SDK, the CMake package record `sqlite3@3.51.3` listing `librocm_sysdeps_sqlite3.so`.

The names these records carry, measured: `sqlite3` (sqlite), `libssl` (openssl), `libcrypto`, `libssl`, `libtls` (libressl), `libpcre2-8` (pcre2).

## Other runs

- **SDK documents** (`measure-full` run 49729348133, base against head, CycloneDX): 3,989 components each, none differs in any field; dependencies and compositions equal; only C332 and the `waybill-fingerprints` data tool's version differ (`8dad4d6c` → `f7cf3e76`). The binary tier's timing: `symtab-cost.md`.
- **Corpus goldens** (`public-corpus.yml` `regen_goldens`, run 49729352256, scanned commit `d3d044ca`): 88 of 88 regenerated files byte-identical to the committed ones, as research R12 predicted (no committed document holds a fingerprint match; the golden mask drops C332).

## After the names fix: prediction (written before the re-run)

Mike chose to fix the finding in the corpus data (2026-12-16): the names in `contracts/corpus-symbols.md`, "Names for the libraries the old built-in records covered", added by the corpus session, then the snapshot re-pinned. Predicted, against the head run above:

- **Cellar:** the reconciliation line `merged=8 renamed=0 name_unrelated=0` (from `merged=2 renamed=1 name_unrelated=5`). `sqlite3.pc` is no longer renamed: `pkg:generic/sqlite3@3.54.1` lists the dylib, `sqlite3.pc` and `FindSQLite3.cmake` again, as at base, now with C283. The six other records join their fingerprint components (`libssl@3.5.10`, `libssl@4.1.1`, LibreSSL's `libcrypto@4.4.1`, `libssl@4.4.1`, `libtls@4.4.1`, `libpcre2-8@10.49`).
- **SDK:** `merged=10 name_unrelated=0` (from 9 and 1). The fingerprint component `pkg:generic/sqlite` (one file, `librocm_sysdeps_sqlite3.so`, no edges either way) joins the CMake package record `pkg:generic/sqlite3@3.51.3`: 3,989 → 3,988 components, the record gains C283 `10/10`. Nothing else in the document moves.
- **Per file, by name:** no change from the head run (every file stays named by the same libraries; `sqlite3.pc` stays named sqlite through `sqlite3`).
- **Committed documents and corpus goldens:** no change (no committed document holds a fingerprint match).

## After the names fix: result (census run 49760323157, waybill `9d6d489`, snapshot `9aa3669`)

- **As predicted:** Cellar `merged=8 renamed=0 name_unrelated=0`; SDK `merged=10 renamed=2 name_unrelated=0`. `sqlite3@3.54.1` lists the dylib, `sqlite3.pc` and `FindSQLite3.cmake` again, now with C283, and is not renamed.
- **Not predicted:** joining a match into a record keeps the record's name, and `libssl` is OpenSSL's and LibreSSL's. OpenSSL's `libssl.3.dylib` and `libssl.4.dylib` and LibreSSL's `libssl.60.dylib` became `pkg:generic/libssl@<version>` with C283 and lost the `pkg:generic/openssl` / `pkg:generic/libressl` components the first head run gave them. With shared names left unmapped (`--names-commit 9aa3669`), the comparison reports them: 63 of 70 named as predicted, 3 missing a predicted fork.
- **Fix (waybill, no data change):** a record whose name another library also lists joins neither (`IdentityCatalog::shares_name`; reconciliation counts it `ambiguous`). Names one library lists (`sqlite3`, `libpcre2-8`, `libtls`) still join. Tests: `library_identity::tests::s1965_a_shared_name_joins_neither`, `fingerprint_symbol_sets::s1965_census_records_under_installed_names_join` (both fail with the guard disabled).

## After the shared-name guard: prediction (written before the re-run)

Against run 49760323157:
- **Cellar:** `merged=5 renamed=0 name_unrelated=0 ambiguous=3` (the three `libssl` records). `pkg:generic/openssl` lists `libssl.3.dylib` and `libssl.4.dylib` again and `pkg:generic/libressl` lists `libssl.60.dylib`; the `libssl@<version>` records carry no C283. `sqlite3@3.54.1`, `libpcre2-8@10.49` and `libtls@4.4.1` keep their join.
- **SDK:** unchanged from 49760323157.
- **Per file, by name** (names at `9aa3669`, shared ones unmapped): the 70 predicted files as in the first head run, 66 exact, 4 OpenSSL programs by version string, none missing. Forks: none by two forks, none a fork's file named another fork.

## After the shared-name guard: result (census run 49766343244, waybill `807fe27`)

As predicted:
- **Reconciliation:** Cellar `merged=5 renamed=0 name_unrelated=0 ambiguous=3`; SDK `merged=10 renamed=2 name_unrelated=0 ambiguous=0`.
- **Against the prediction** (names at `9aa3669`, shared ones unmapped): 70 predicted files scanned, 66 named exactly as predicted, 0 missing, 4 OpenSSL programs named by their version string at base and head.
- **Forks:** 68 files name a fork (openssl 54, libressl 8, boringssl 6); none by two forks; no fork's file named another fork (base: 2).
- **SDK, against base** (CycloneDX): 3,989 → 3,988 components. `pkg:generic/sqlite` (and its empty dependency entry) is gone; `pkg:generic/sqlite3@3.51.3` gains C283 `10/10` and `binary-analysis` beside `manifest-analysis` in its identity evidence (spec 1685's merge). Nothing else differs.
- **Base → head, per file, by name:** the first head run's changes, less the sqlite rename: boringssl +2; the Cellar's LibreSSL tools `openssl` → `libressl`, LibreSSL's `libssl.60.dylib` +libressl, OpenSSL's `libssl` dylibs +openssl, liblzma +4 (CMake's programs), zstd +2; Git for Windows, Strawberry Perl and the Windows OpenSSL install +openssl, +zstd, +mpfr; `static` +openssl, +zlib; `/usr/lib` +openssl (`libssl.so.3`), +zstd (GRUB's two modules).
