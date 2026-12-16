# Research: Fingerprint records as library evidence, the engine and the migration (spec 1965)

Each entry says whether it was **measured** (with the command or file), **read** (file at `main` `2f1e01b7`), **decided** (by whom), or **predicted**. Predictions are checked at the task that uses them.

## R1. How fingerprints are matched today (read)

Three paths, in `scan_fs/binary/mod.rs` (per binary, after the banner engine):
1. **Built-in 7** (`symbol_fingerprint.rs`, `FINGERPRINTS`): `scan(&scan.symbol_names)`. A record matches when `min_symbols` of its 10 symbols are present. Two hits whose matched symbols overlap get `also_matched` (C242).
2. **Bundled 15** (`bundled_fingerprints.rs`, spec 1685): `match_defined(&scan.defined_symbols)`, at `required` of up to 12. `defined_symbols` is filled for ELF only, so these records never see Mach-O or PE.
3. **Version-2 records**, only under `--fingerprints-corpus`. They are loaded once per scan (`fingerprints::load_corpus`, `multi_source::fetch_and_load_multi_source`) and matched through `v2_bridge`. Milestone 109's attribution registry rewrites a match's package URL to a CMake FetchContent package (`source_binding/`), under the same flag only.

**Common to all three:**
- **Corroboration:** if the banner engine already produced an entry for the same library on the file, keyed by slug (`by_library`), the match adds C283 `waybill:fingerprint-symbols-matched` (`matched/total`) to it instead of a new component.
- **Otherwise:** `entry::symbol_match_to_entry` makes `pkg:generic/<library>` with evidence kind `symbol-fingerprint` and C283.
- **Reconciliation:** `library_identity::reconcile_fingerprints` (spec 1685) merges or renames a bundled match with an installed-library record that lists its file. It reads the bundled table's `record_names`.

**Symbols counted** (`scan.rs`): `symbol_names` holds ELF dynamic definitions, Mach-O defined externals (one leading `_` stripped) and PE exports; `defined_symbols` is its ELF part. `.symtab` is read only behind `.strtab` gates, for liblzma's anchor (spec 1647) and test runners (spec 1706).

## R2. The corpus data at `ada683a` (measured)

Measured on `~/Projects/waybill-fingerprints` at `ada683a` with Python (`json`, set arithmetic):
- **`symbols/`:** 24 files, 31 sets, 1,544 distinct symbols, 84,092 bytes at `ada683a`. No `index.json`, so no format version. Every figure in this entry is read from the commits' git objects (`git show`), not from a working tree.
- **`versions` (`4bfd0d1`, kusari-sandbox/waybill-fingerprints#7):** `symbols/openssl.json` gained `versions` (`libcrypto`, 10 series 1.1 to 4.1, each with `added`/`removed` symbols and its ledger's SHA-256), and the schema a `versions` definition. The sets are unchanged (same counts, no overlap, the same margins file). `symbols/` is 273,075 bytes there; `openssl.json` alone is 215,254.
- **A measuring mistake, corrected.** The first figures were read from the working tree of `~/Projects/waybill-fingerprints`, which the corpus session shares; it merged #7 there while this research ran. The 273,075 bytes first quoted as `ada683a`'s were `4bfd0d1`'s, and the 144 KB before that was `du`'s disk usage. The #1999 comment now gives `ada683a`'s 84,092 bytes. Every other figure here was re-measured from both commits' objects and is unchanged.
- **No symbol is in two libraries' sets** (0 shared across slugs), so the load-time overlap check (FR-004) passes on this data.
- **The curated sets are today's tables.**
  - 24 sets carry a `curated` block: 7 from `symbol_fingerprint.rs` and 17 from `bundled_fingerprints.rs`.
  - Each records its source file's SHA-256, which equals both files at `03e7381b` and at the branch point (`6d9d4e09…`, `e2a1ca17…`).
  - OpenSSL's shared record is not carried over: OpenSSL, LibreSSL and BoringSSL have derived sets instead.
- **`min_share` reproduces `required` exactly** for every curated set: the smallest count `k` with `k/len ≥ min_share` equals `required` (0 of 24 differ).
- **Record names are missing for 11 libraries.** The 4 bundled libraries with a `libraries/` entry (expat, gmp, liblzma, ncurses) already list their record names there. The 11 symbols-only ones (libblkid `blkid`, libcap, libdrm, libdw, libelf, libmount `mount`, libnl `libnl-3.0`, libva, mpfr, numactl `numa`, zstd `libzstd`/`zstd`) have nowhere to carry them.
- **`libraries/curl.json` names only `curl`.** Decision 4 needs `libcurl` too.

**Decided (Decision 10):** the corpus session makes these additions before the pin (`contracts/corpus-symbols.md`).

**At the pin, C = `f7cf3e7689e12da04d296e4d64a2a32ec61623f3`** (kusari-sandbox/waybill-fingerprints#9, which includes #8). Measured from git objects in this session's own clone (T001):
- **The index:** `symbols/index.json` is version 1 and lists exactly the 24 files.
- **Names:** on the 11 symbols-only libraries, equal to `contracts/corpus-symbols.md`; curl's are `["curl", "libcurl"]`.
- **The sets:** unchanged from `ada683a` (`file`, `defined`, `min_share`): 31 sets, 1,544 distinct symbols, 0 shared across slugs. OpenSSL's `versions` are present.
- **Size:** `symbols/` is 278,114 bytes.
- **Compatibility (FR-005):** a build with no source change since `main` `2f1e01b7` was given C's `libraries/` as `--corpus-source` on an empty root. It exited 0, loaded all 18 entries (C332 `overrides` 18, `skipped` none), and logged no WARN or ERROR.

## R3. Layout and compatibility (decided: Decisions 6 and 10)

- **Layout:** `symbols/index.json` (`{"version": 1, "entries": [{"slug", "path"}]}`, the same shape as `libraries/index.json`) and `symbols/<slug>.json`. waybill decodes the index with the existing `decode::decode_index` and each file with its own `deny_unknown_fields` types.
- **Who reads what:** no release contains the identity corpus. The 2026-12-15 nightly's tag predates spec 1962 (`git ls-tree` shows no `identity/` files at it), so the first build that reads it is the 2026-12-16 nightly. Builds from spec 1962 on read only `libraries/` (`identity/fetch.rs` test: "only libraries/ is read") and ignore `symbols/`.
- **Cache:** `<commit>/libraries/` becomes `<commit>/{libraries,symbols}/`. This slice always creates `symbols/`, empty when the commit has none.
  - **An older entry** (written by a spec 1962 build, no `symbols/`) is not taken as "this commit has no sets". It is fetched again when online. Offline it is used with no sets and one WARN naming `waybill corpus update`.
  - **`meta.json`** stays as it is: spec 1962's reader refuses unknown fields.
- **Fetch:** `libraries_from_tarball` becomes one function taking the directory names to keep (`libraries/`, `symbols/`). A commit with no `symbols/` gives no sets (`8dad4d6c`, spec 1962's pin).
- **Local sources:** a `--corpus-source` directory may hold a `symbols/` subdirectory with its own `index.json`. Its digest (`local:<12-hex>`) covers those files too, under names prefixed `symbols/`.
- **Snapshot:** `identity/snapshot/symbols/` is embedded by `build.rs`, byte-inverted like `libraries/`. `scripts/refresh-identity-snapshot.sh` and `scripts/check-identity-snapshot.sh` cover both directories. `observations/` is never fetched into the snapshot.

## R4. The matching rule (design section 2; measured where stated)

- **Count:** for each library and each of its sets, the set's symbols the file defines.
- **Reach:** a set is reached when `count / len ≥ min_share`, compared in integers as `count × 10000 ≥ ⌈min_share × 10000⌉ × len`, because `min_share` is stored to four places. For the curated sets this is exactly `count ≥ required` (R2).
- **Identify:** a library is identified on the file when any of its sets is reached. C283 reports the reached set with the highest share; a tie goes to the first set in file order.
- **Several libraries on one file** are each identified (Decision 7). Own sets are disjoint (R2, FR-004), so two reached libraries are two libraries present.
- **Defined symbols:** ELF dynamic definitions (as today), ELF `.symtab` global and weak definitions (new; R5), Mach-O defined externals, PE exports.
- **The bundled sets now see Mach-O and PE files**, as the built-in ones already did. Predicted (design section 8): about 35 more files across the census's Homebrew, Git for Windows and Strawberry Perl roots.

## R5. The cost of reading `.symtab` (to be measured at T-measure)

- **Today:** `.symtab` is walked only when `.strtab` holds a gate string: one `memmem` per gate per ELF file (spec 1647, 1706). Walking every symbol of an unstripped program can be large.
- **Options:**
  - (a) walk `.symtab` whenever present;
  - (b) a gate: one probe symbol per library set, searched in `.strtab` (31 `memmem` calls per ELF), walking only when one is present.
- **Measure:**
  - the binary tier's `symbols` time (the existing INFO timing line), N ≥ 3 per arm, on a local root of ELF files that have a `.symtab` and no package database: the Go toolchain's binaries (`/usr/local/go` copied out of a pinned `golang` image). Not `postgres:16`: its binaries are OS-owned, so the binary tier never reads them (discovery skips claimed paths), and Debian's packaged binaries are stripped. Each arm reports how many files had a `.symtab` read; 0 means the arm measured nothing;
  - on the TheRock SDK through the fixture repository's `measure-full` workflow at a branch commit.
- **Decide (b)** if (a) adds more than the run-to-run spread. The decision and both arms' numbers go in `measurements/symtab-cost.md`.

## R6. The overlap check (FR-004; decided)

- **When:** at `IdentityCatalog::build`, after layering. A local source's set for a slug replaces the corpus's set for that slug.
- **What it refuses:** two different slugs whose sets share a symbol. The error names both slugs, the symbol and the layer that made the overlap, as the banner prefix check does.
- **Scope:** curated and derived sets alike (Assumption). Measured 0 overlaps on the data (R2).

## R7. Record names and reconciliation (decided)

- **A library's names** are its `libraries/` entry's `names` together with its `symbols/` file's `names`.
- **Reconciliation:** `reconcile_fingerprints` (spec 1685) looks names up in the catalog instead of `BUNDLED_LIBRARIES`. It therefore applies to every symbol-identified library, the built-in 7's successors included, where today it applies to the bundled 15 only.
- **Predicted:** few changes. zlib, sqlite, pcre, pcre2, gnutls and curl usually carry a banner, so their match corroborates the banner's entry and never reaches reconciliation as a separate component. To be checked by the masked diff (R12).

## R8. curl (decided: Decisions 4 and 8)

- **The rename is data:** the corpus slug is `curl`, and its sets are `libcurl` and `libcurl-gnutls`.
- **Same file:** corroboration is keyed by slug (R1). Where the banner engine already made `pkg:generic/curl@<version>` on the file, the fingerprint now corroborates it (adds C283) instead of making a versionless `pkg:generic/libcurl`. Decision 8 needs no further code.
- **Other files:** `libcurl` in curl's names lets spec 1645's reconciliation join records named `libcurl` (pkg-config's module name).
- **Committed documents:** none contains `pkg:generic/libcurl` (spec 1963, re-checked: 0).

## R9. What is retired (read; decided: Decisions 2, 9)

| Code | Lines | Outcome |
|---|---|---|
| `scan_fs/binary/fingerprints/` (all files) | 5,515 | retired. `build_client`, `get_with_retry` and the tarball reader move to `identity/fetch.rs`. |
| `scan_fs/binary/source_binding/` (milestone 109) | 758 | retired (Decision 9) |
| `scan_fs/binary/symbol_fingerprint.rs` | the table, `scan`, `scan_with_corpus`, `bundled_records` | retired; the match type moves to the new matcher |
| `scan_fs/binary/bundled_fingerprints.rs` | 15 records, `match_defined`, `by_library` | retired |
| `entry::v2_match_to_entry` and the C58/C59/C242 writes | | retired |
| `cli/fingerprints_cmd.rs` | | becomes the deprecation shims (contracts/cli-deprecations.md) |
| `build.rs` fingerprint pin, `tests/fingerprints.rev` | | retired |
| `xtask` bench `fingerprints-corpus` mode, its `docs/perf/baseline.json` rows and `docs/perf/numbers.md` mention | | retired. The mode would measure the default scan once the flag is a no-op. |

- **The `Confidence` newtype** (`fingerprints/confidence.rs`) has no user outside the retired module (`grep`). Design section 7 kept it for slice 3, but keeping it means carrying unused code until then. It goes, and slice 3 adds the confidence type it uses.
- **Test suites retired or rewritten:**
  - `fingerprints_v1_regression`, `fingerprints_v2_e2e`, `fingerprints_env_flags`, `fingerprints_fetch_cmd`, `fingerprints_list_cmd`, `fingerprints_cache_clear_cmd`, `scan_fingerprint_corpus_external`, `scan_fingerprint_corpus_annotation_provenance`, `airgapped_fingerprint_roundtrip`, `hermetic_build_pin`: retired, or reduced to the deprecation behaviour.
  - `binary_source_binding_cmake` and `binary_source_binding_regression`: retired with milestone 109. All 7 tests skip today; they need `../waybill-cmake-demo/build/crc-demo`.
  - `bundled_fingerprints` and `defined_symbol_fingerprints` (22 tests): kept, and read the corpus data.
- **The golden suites** only `env_remove("WAYBILL_FINGERPRINTS_CORPUS")` and are unaffected.

## R10. Catalog rows (decided)

- **C58 `waybill:fingerprint-corpus-sha` and C59 `waybill:fingerprint-confidence`** were written only under `--fingerprints-corpus`.
- **C242 `waybill:fingerprint-also-matched`** needs two matches whose matched symbols overlap, which disjoint own sets rule out.
- **Those three rows stay,** marked "not written since spec 1965" (C242: "superseded by slice 3's candidate row"). Their keys stay in `COMPONENT_KEYS`, so a cataloger document carrying them still imports (spec 1955).
- **C283 stays** as it is.
- **C333** (`waybill:identity-source`) also appears on a fingerprint identification made by a local source's set: the same field on another kind of identification, not a new row.

## R11. Flags, commands, environment (design section 8; decided)

See `contracts/cli-deprecations.md`. The environment variables follow their flags:
- `WAYBILL_FINGERPRINTS_REV` is an alias of `WAYBILL_CORPUS_REV`;
- `WAYBILL_FINGERPRINTS_CORPUS`, `_SOURCES` and `_NO_DEFAULT` warn as their flags do;
- `WAYBILL_FINGERPRINTS_CACHE_DIR`, `_CORPUS_SHA` and `_NETWORK_TESTS` are no longer read.

## R12. Predictions and how they are checked (measured, then predicted)

- **No committed document holds a fingerprint match today.** Over every tracked fixture JSON: 0 components with `waybill:evidence-kind` `symbol-fingerprint`, and 0 files containing any `waybill:fingerprint-*` key.
  - **Positive control:** the same filter finds `embedded-version-string` on `version_string_boundary/b1-golden`'s expat.
  - **So:** the identity changes are observed on new synthetic fixtures and on census roots, not as golden churn.
- **Committed fixtures:**
  - the masked diff against the base must show no change, except where a committed fixture binary reaches a set through `.symtab` or through Mach-O/PE (predicted 0, measured at T-predict);
  - the pin moves C332's commit only where C332 is recorded, and the golden mask drops it (spec 1962 R11).
- **Census roots (the strongest check):**
  - `measurements/predict_census.py` reads the corpus's `observations/` lists and `index.json` and predicts, per file, the libraries reached;
  - `census-1963` runs waybill at `main` and at the branch on the same roots;
  - every fingerprint identification that differs must be in the prediction, and every predicted one present.
- **Corpus goldens:** refreshed through `public-corpus.yml` `regen_goldens`. Any change is compared with a prediction made from the same rule before it is committed.

## R13. Self-scan (read)

- **The guard exists:** `tests/self_scan_guards.rs` already has `guard_no_spurious_symbol_fingerprints`, and waybill defines none of these functions.
- **Why the risk is low anyway:** symbol matching counts defined symbols, not strings, so names stored as data cannot match.
- **Inverted storage still matters:** it keeps the names out of the string region, where a banner or text anchor could see them (FR-003).
